use std::{
    future::pending,
    process::{ExitStatus, Stdio},
    sync::Arc,
    time::Duration,
};

use parking_lot::Mutex;
use tiller_protocol::calls::cameras::{
    CameraPhase, CameraSettings, CameraSource, EncoderOffer, InputFormat,
};
use tokio::{
    net::unix::pipe::Receiver,
    process::{Child, ChildStderr},
    select,
    sync::watch,
    time::{Instant, sleep},
};

use super::{Ending, Memory, Shared, until};
use crate::{
    CameraError,
    arguments::to_stream,
    child::{Outlet, Start, start, stop},
    choice::{Located, Question, answer},
    demand::Wanted,
    network,
    pictures::{Pace, PictureReader},
    plan::{Input, Pictures, Plan},
    programs::{FFMPEG, RPICAM_VID},
    raspberry_pi,
    video::VideoReader,
    words::{Secrets, Words},
};

const LAST_WORDS: Duration = Duration::from_millis(50);

struct Running {
    ffmpeg: Child,
    rpicam: Option<Child>,
    pictures: Option<Receiver>,
    video: Option<Receiver>,
    secrets: Secrets,
}

impl Shared {
    pub(super) async fn run(
        &self,
        memory: &mut Memory,
        settings: &mut watch::Receiver<Arc<CameraSettings>>,
    ) -> Ending {
        match self.try_to_run(memory, settings).await {
            Ok(ending) => ending,
            Err(error) => self.without_video_if_that_helps(error, memory),
        }
    }

    fn without_video_if_that_helps(&self, error: CameraError, memory: &mut Memory) -> Ending {
        let wanted = self.wanted(memory);
        let is_about_video = matches!(
            error,
            CameraError::EncoderDoesNotWork { .. } | CameraError::NoEncoder
        );

        if is_about_video && wanted.video && (wanted.pictures || wanted.snapshots) {
            memory.video_trouble = Some(error.to_string());

            Ending::Anew
        } else {
            Ending::Failed(error)
        }
    }

    async fn try_to_run(
        &self,
        memory: &mut Memory,
        settings: &mut watch::Receiver<Arc<CameraSettings>>,
    ) -> Result<Ending, CameraError> {
        let now = settings.borrow_and_update().clone();

        self.tell(|told| {
            told.phase = CameraPhase::Starting;
            told.trouble.clone_from(&memory.video_trouble);
        });

        let camera = self.locate(&now, memory).await?;
        let wanted = self.wanted(memory);

        self.try_encoders_if_needed(&now, &camera, wanted).await?;

        let plan = self.plan(&now, &camera, wanted)?;

        self.adjust(&now, memory).await;

        let running = self.start(&plan)?;

        tracing::info!(camera = now.name.as_str(), ?wanted, "a camera is on");

        Ok(self.follow(running, &plan, &camera, memory, settings).await)
    }

    async fn locate(
        &self,
        settings: &CameraSettings,
        memory: &mut Memory,
    ) -> Result<Located, CameraError> {
        Ok(match &settings.source {
            CameraSource::Device(name) => Located::Device(
                self.around
                    .finder
                    .find(name)
                    .await
                    .ok_or(CameraError::Unplugged)?,
            ),

            CameraSource::Network(camera) => {
                let known = memory
                    .looked_at
                    .as_ref()
                    .filter(|(looked_at, _)| looked_at == camera)
                    .map(|(_, stream)| *stream);

                let stream = match known {
                    Some(stream) => stream,
                    None => network::look_at(&self.around.programs, camera).await?,
                };

                memory.looked_at = Some((camera.clone(), stream));

                Located::Network(camera.clone(), stream)
            }

            CameraSource::RaspberryPi(index) => Located::RaspberryPi(*index),
            CameraSource::TestPicture => Located::TestPicture,
        })
    }

    async fn try_encoders_if_needed(
        &self,
        settings: &CameraSettings,
        camera: &Located,
        wanted: Wanted,
    ) -> Result<(), CameraError> {
        let comes_encoded = settings.video.encoder.is_none()
            && match camera {
                Located::Network(_, stream) => stream.format == Some(InputFormat::H264),
                _ => settings.format == Some(InputFormat::H264),
            };

        let is_needed = wanted.video
            && !comes_encoded
            && !*self.around.is_printing.borrow()
            && self.encoders_known_for(settings).is_none();

        if is_needed {
            match settings.video.encoder {
                Some(chosen) => {
                    self.around.trials.about(chosen).await?;
                }

                None => {
                    self.around.trials.find_out(false).await?;
                }
            }
        }

        Ok(())
    }

    fn encoders_known_for(&self, settings: &CameraSettings) -> Option<Vec<EncoderOffer>> {
        match settings.video.encoder {
            Some(chosen) => self
                .around
                .trials
                .known_about(chosen)
                .map(|offer| vec![offer]),
            None => self.around.trials.known(),
        }
    }

    fn plan(
        &self,
        settings: &CameraSettings,
        camera: &Located,
        wanted: Wanted,
    ) -> Result<Plan, CameraError> {
        let encoders = self.encoders_known_for(settings);

        answer(&Question {
            settings,
            camera,
            wanted,
            is_printing: *self.around.is_printing.borrow(),
            encoders: encoders.as_deref(),
            cores: self.around.cores,
        })
    }

    async fn adjust(&self, settings: &CameraSettings, memory: &mut Memory) {
        let CameraSource::Device(name) = &settings.source else {
            return;
        };

        let to_default = memory
            .controls_set
            .iter()
            .filter(|control| !settings.controls.contains_key(*control))
            .cloned()
            .collect();

        memory.controls_set = settings.controls.keys().cloned().collect();
        self.around
            .finder
            .adjust(name, settings.controls.clone(), to_default)
            .await;
    }

    fn start(&self, plan: &Plan) -> Result<Running, CameraError> {
        let programs = &self.around.programs;
        let ffmpeg = programs.ffmpeg()?;
        let not_started = |source| CameraError::NotStarted {
            program: FFMPEG,
            source,
        };

        let mut rpicam = raspberry_pi::arguments(&plan.input)
            .map(|arguments| {
                start(Start {
                    name: RPICAM_VID,
                    path: &programs.rpicam()?,
                    priority: programs.priority(),
                    arguments,
                    input: Stdio::null(),
                    output: Stdio::piped(),
                    outlets: Vec::new(),
                })
            })
            .transpose()?;

        let input = match rpicam.as_mut().and_then(|rpicam| rpicam.stdout.take()) {
            Some(frames) => frames.try_into().map_err(not_started)?,
            None => Stdio::null(),
        };

        let (to_pictures, pictures) = opened_if(plan.pictures.is_some())?;
        let (to_video, video) = opened_if(plan.video.is_some())?;

        let arguments = to_stream(
            plan,
            to_pictures.as_ref().map(Outlet::address),
            to_video.as_ref().map(Outlet::address),
        );

        let secrets = match &plan.input {
            Input::Network(camera) => network::secrets_of(camera),
            _ => Secrets::default(),
        };

        Ok(Running {
            ffmpeg: start(Start {
                name: FFMPEG,
                path: &ffmpeg,
                priority: programs.priority(),
                arguments,
                input,
                output: Stdio::null(),
                outlets: to_pictures.into_iter().chain(to_video).collect(),
            })?,
            rpicam,
            pictures,
            video,
            secrets,
        })
    }

    async fn follow(
        &self,
        running: Running,
        plan: &Plan,
        camera: &Located,
        memory: &mut Memory,
        settings: &mut watch::Receiver<Arc<CameraSettings>>,
    ) -> Ending {
        let Running {
            mut ffmpeg,
            mut rpicam,
            pictures,
            video,
            secrets,
        } = running;

        let started = Instant::now();
        let has_to_settle = matches!(camera, Located::Device(_) | Located::RaspberryPi(_));

        let life = Life {
            has_shown: Mutex::new(None),
            started,
            settling: if has_to_settle {
                self.around.bounds.settling
            } else {
                Duration::ZERO
            },
        };

        let words = Words::without(secrets);
        let words_of_rpicam = Words::default();
        let spoken = ffmpeg.stderr.take();
        let spoken_by_rpicam = rpicam.as_mut().and_then(|rpicam| rpicam.stderr.take());

        let ending = select! {
            error = self.pass_pictures_on(pictures, plan, &life) => Ending::Failed(error),
            error = self.pass_video_on(video, plan, &life) => Ending::Failed(error),
            () = listen(&words, spoken) => Ending::Anew,
            () = listen(&words_of_rpicam, spoken_by_rpicam) => Ending::Anew,
            ending = self.watch_over(plan, camera, &life, memory, settings) => ending,

            status = ended(&mut ffmpeg) => {
                let of_rpicam = rpicam
                    .as_mut()
                    .and_then(|rpicam| rpicam.try_wait().ok().flatten())
                    .filter(|status| !status.success());

                Ending::Failed(CameraError::Ended(match of_rpicam {
                    Some(status) => words_of_rpicam.why_it_ended(RPICAM_VID, Some(status)),
                    None => words.why_it_ended(FFMPEG, status),
                }))
            }
        };

        stop(&mut ffmpeg, self.around.bounds.farewell).await;

        if let Some(rpicam) = &mut rpicam {
            stop(rpicam, self.around.bounds.farewell).await;
        }

        let never_gave_a_picture_with_video = plan.video.is_some() && !life.is_live();

        match ending {
            Ending::Failed(error) if never_gave_a_picture_with_video => {
                let wanted = self.wanted(memory);

                if wanted.pictures || wanted.snapshots {
                    memory.video_trouble = Some(error.to_string());
                    Ending::Anew
                } else {
                    Ending::Failed(error)
                }
            }

            ending => ending,
        }
    }

    async fn pass_pictures_on(
        &self,
        source: Option<Receiver>,
        plan: &Plan,
        life: &Life,
    ) -> CameraError {
        let Some(source) = source else {
            return pending().await;
        };

        let mut reader = PictureReader::new(source, self.around.bounds.picture_bytes);
        let mut pace =
            (plan.pictures == Some(Pictures::Untouched)).then(|| Pace::new(plan.frame_rate));

        loop {
            match reader.next().await {
                Ok(Some(jpeg)) => {
                    let now = Instant::now();

                    self.is_live(plan, life);

                    if pace.as_mut().is_none_or(|pace| pace.takes(now)) {
                        self.publish_picture(jpeg, life.settles_at());
                    }
                }

                Ok(None) => return pending().await,
                Err(error) => return error,
            }
        }
    }

    async fn pass_video_on(
        &self,
        source: Option<Receiver>,
        plan: &Plan,
        life: &Life,
    ) -> CameraError {
        let Some(source) = source else {
            return pending().await;
        };

        let mut reader = VideoReader::new(source, self.around.bounds.fragment_bytes);

        loop {
            match reader.next().await {
                Ok(Some(piece)) => {
                    self.is_live(plan, life);
                    self.video.lock().publish(piece);
                }

                Ok(None) => return pending().await,
                Err(error) => return error,
            }
        }
    }

    fn is_live(&self, plan: &Plan, life: &Life) {
        if life.shows_something(Instant::now()) {
            self.tell(|told| {
                told.phase = CameraPhase::Live;
                told.running = Some(plan.described());
            });
        }
    }

    async fn watch_over(
        &self,
        plan: &Plan,
        camera: &Located,
        life: &Life,
        memory: &mut Memory,
        settings: &mut watch::Receiver<Arc<CameraSettings>>,
    ) -> Ending {
        let bounds = &self.around.bounds;
        let mut is_printing = self.around.is_printing.subscribe();
        let mut now = settings.borrow_and_update().clone();

        loop {
            let wanted = self.wanted(memory);

            if wanted.is_nothing() {
                return Ending::NobodyWatches;
            }

            if let Err(error) = self.try_encoders_if_needed(&now, camera, wanted).await {
                return self.without_video_if_that_helps(error, memory);
            }

            match self.plan(&now, camera, wanted) {
                Ok(next) if next == *plan => {}
                Ok(_) => return Ending::Anew,

                Err(error) => match self.without_video_if_that_helps(error, memory) {
                    Ending::Anew => {
                        self.tell(|told| told.trouble.clone_from(&memory.video_trouble));
                        continue;
                    }

                    ending => return ending,
                },
            }

            let now_is = Instant::now();
            let silent_too_long = life.expects_the_next_by(bounds.first_frame, bounds.next_frame);

            let looks_again_at = silent_too_long.min(now_is + bounds.next_frame);

            if silent_too_long <= now_is {
                return Ending::Failed(CameraError::Stuck);
            }

            let wanted_until = self.demand.lock().changes_at(Instant::now(), bounds.linger);

            select! {
                () = self.demand_changed.notified() => {}
                _ = is_printing.changed() => {}
                () = until(wanted_until) => {}
                () = until(Some(looks_again_at)) => {}

                _ = settings.changed() => {
                    let next = settings.borrow_and_update().clone();

                    if next.source != now.source {
                        memory.video_trouble = None;
                        return Ending::Anew;
                    }

                    if next.video != now.video {
                        memory.video_trouble = None;
                    }

                    if next.controls != now.controls {
                        self.adjust(&next, memory).await;
                    }

                    now = next;
                }
            }
        }
    }
}

struct Life {
    has_shown: Mutex<Option<(Instant, Instant)>>,
    started: Instant,
    settling: Duration,
}

impl Life {
    fn shows_something(&self, now: Instant) -> bool {
        let mut shown = self.has_shown.lock();

        let is_the_first = shown.is_none();

        *shown = Some((shown.map_or(now, |(first, _)| first), now));
        is_the_first
    }

    fn is_live(&self) -> bool {
        self.has_shown.lock().is_some()
    }

    fn settles_at(&self) -> Instant {
        let first = self.has_shown.lock().map(|(first, _)| first);

        first.unwrap_or(self.started) + self.settling
    }

    fn expects_the_next_by(&self, first: Duration, next: Duration) -> Instant {
        match *self.has_shown.lock() {
            Some((_, last)) => last + next,
            None => self.started + first,
        }
    }
}

fn opened_if(is_wanted: bool) -> Result<(Option<Outlet>, Option<Receiver>), CameraError> {
    if !is_wanted {
        return Ok((None, None));
    }

    Outlet::open()
        .map(|(outlet, source)| (Some(outlet), Some(source)))
        .map_err(|source| CameraError::NotStarted {
            program: FFMPEG,
            source,
        })
}

async fn listen(words: &Words, spoken: Option<ChildStderr>) {
    if let Some(spoken) = spoken {
        words.hear(spoken).await;
    }

    pending::<()>().await;
}

async fn ended(ffmpeg: &mut Child) -> Option<ExitStatus> {
    let status = ffmpeg.wait().await.ok();

    sleep(LAST_WORDS).await;

    status
}
