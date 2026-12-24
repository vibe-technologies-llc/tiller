mod fan_out;
mod run;

use std::{
    collections::{BTreeSet, VecDeque},
    sync::Arc,
    time::Duration,
};

use parking_lot::Mutex;
use tiller_protocol::calls::cameras::{
    CameraPhase, CameraSettings, CameraStanding, NetworkCamera, RunningCamera,
};
use tokio::{
    select,
    sync::{
        Notify,
        broadcast::{Receiver, error::RecvError},
        watch,
    },
    task::AbortHandle,
    time::{Instant, sleep, timeout_at},
};

use self::fan_out::VideoNow;
use crate::{
    Bounds, CameraError, Finder, NetworkStream, Programs, Trials,
    demand::{Demand, Kind, Wanted},
    pictures::Picture,
    video::VideoPiece,
};

const FRESH: Duration = Duration::from_secs(2);

pub struct Surroundings {
    pub programs: Programs,
    pub finder: Arc<dyn Finder>,
    pub trials: Arc<Trials>,
    pub bounds: Bounds,
    pub cores: usize,
    pub is_printing: watch::Sender<bool>,
    pub changes: watch::Sender<()>,
}

#[derive(Debug, Default)]
struct Told {
    phase: CameraPhase,
    trouble: Option<String>,
    running: Option<RunningCamera>,
}

struct Shared {
    around: Arc<Surroundings>,
    settings: watch::Sender<Arc<CameraSettings>>,
    demand: Mutex<Demand>,
    demand_changed: Notify,
    pictures: watch::Sender<Option<Picture>>,
    video: Mutex<VideoNow>,
    told: Mutex<Told>,
    is_gone: watch::Sender<bool>,
}

#[derive(Default)]
struct Memory {
    looked_at: Option<(NetworkCamera, NetworkStream)>,
    controls_set: BTreeSet<String>,
    video_trouble: Option<String>,
}

enum Ending {
    NobodyWatches,
    Anew,
    Failed(CameraError),
}

pub struct Camera {
    shared: Arc<Shared>,
    supervisor: AbortHandle,
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.shared.is_gone.send_replace(true);
        self.supervisor.abort();
    }
}

impl Camera {
    pub fn new(around: Arc<Surroundings>, settings: CameraSettings) -> Self {
        let shared = Arc::new(Shared {
            settings: watch::Sender::new(Arc::new(settings)),
            demand: Mutex::default(),
            demand_changed: Notify::new(),
            pictures: watch::Sender::default(),
            video: Mutex::new(VideoNow::new(&around.bounds)),
            told: Mutex::default(),
            is_gone: watch::Sender::default(),
            around,
        });

        Self {
            supervisor: tokio::spawn(supervise(Arc::clone(&shared))).abort_handle(),
            shared,
        }
    }

    pub fn settings(&self) -> Arc<CameraSettings> {
        self.shared.settings.borrow().clone()
    }

    pub fn change(&self, settings: CameraSettings) {
        self.shared.settings.send_if_modified(|now| {
            let is_new = **now != settings;

            if is_new {
                *now = Arc::new(settings);
            }

            is_new
        });
    }

    pub fn standing(&self) -> CameraStanding {
        let told = self.shared.told.lock();

        CameraStanding {
            phase: told.phase,
            trouble: told.trouble.clone(),
            viewers: self.shared.demand.lock().viewers(),
            is_on_trial: false,
            running: told.running.clone(),
        }
    }

    pub fn pictures(&self) -> Result<PictureViewer, CameraError> {
        let interest = Interest::of(&self.shared, Kind::Pictures)?;
        let mut pictures = self.shared.pictures.subscribe();

        pictures.mark_changed();

        Ok(PictureViewer {
            pictures,
            is_gone: self.shared.is_gone.subscribe(),
            _interest: interest,
        })
    }

    pub fn video(&self) -> Result<VideoViewer, CameraError> {
        let interest = Interest::of(&self.shared, Kind::Video)?;
        let (epoch, waiting, news) = self.shared.video.lock().join();

        Ok(VideoViewer {
            epoch,
            waiting,
            news,
            waits_for_a_keyframe: false,
            is_gone: self.shared.is_gone.subscribe(),
            interest,
        })
    }

    pub fn snapshot(&self) -> Result<Snapshot, CameraError> {
        Ok(Snapshot {
            interest: Interest::of(&self.shared, Kind::Snapshots)?,
        })
    }

    pub fn stay_ready(&self) -> Result<StandsReady, CameraError> {
        Ok(StandsReady {
            _interest: Interest::of(&self.shared, Kind::Snapshots)?,
        })
    }
}

struct Interest {
    shared: Arc<Shared>,
    kind: Kind,
}

impl Interest {
    fn of(shared: &Arc<Shared>, kind: Kind) -> Result<Self, CameraError> {
        let most = shared.around.bounds.viewers;
        let mut demand = shared.demand.lock();

        if demand.everybody() >= most {
            return Err(CameraError::TooManyViewers(most));
        }

        demand.enter(kind);
        drop(demand);
        shared.demand_changed.notify_one();
        shared.tell_of_viewers(kind);

        Ok(Self {
            shared: Arc::clone(shared),
            kind,
        })
    }
}

impl Drop for Interest {
    fn drop(&mut self) {
        self.shared.demand.lock().leave(self.kind, Instant::now());
        self.shared.demand_changed.notify_one();
        self.shared.tell_of_viewers(self.kind);
    }
}

async fn until_gone(is_gone: &mut watch::Receiver<bool>) {
    let _ = is_gone.wait_for(|is_gone| *is_gone).await;
}

pub struct PictureViewer {
    pictures: watch::Receiver<Option<Picture>>,
    is_gone: watch::Receiver<bool>,
    _interest: Interest,
}

impl PictureViewer {
    pub async fn next(&mut self) -> Option<Picture> {
        loop {
            select! {
                () = until_gone(&mut self.is_gone) => return None,
                changed = self.pictures.changed() => changed.ok()?,
            }

            if let Some(picture) = self.pictures.borrow_and_update().clone() {
                return Some(picture);
            }
        }
    }
}

pub struct VideoViewer {
    epoch: u64,
    waiting: VecDeque<VideoPiece>,
    news: Receiver<VideoPiece>,
    waits_for_a_keyframe: bool,
    is_gone: watch::Receiver<bool>,
    interest: Interest,
}

impl VideoViewer {
    pub async fn next(&mut self) -> Option<VideoPiece> {
        loop {
            if let Some(piece) = self.waiting.pop_front() {
                return Some(piece);
            }

            let news = select! {
                () = until_gone(&mut self.is_gone) => return None,
                news = self.news.recv() => news,
            };

            match news {
                Ok(piece) => {
                    if let Some(piece) = self.take(piece) {
                        return Some(piece);
                    }
                }

                Err(RecvError::Lagged(_)) => self.catch_up(),
                Err(RecvError::Closed) => return None,
            }
        }
    }

    fn take(&mut self, piece: VideoPiece) -> Option<VideoPiece> {
        match &piece {
            VideoPiece::Begins { .. } => {
                self.epoch += 1;
                self.waits_for_a_keyframe = true;
            }

            VideoPiece::Fragment { is_keyframe, .. } => {
                if self.waits_for_a_keyframe && !is_keyframe {
                    return None;
                }

                self.waits_for_a_keyframe = false;
            }
        }

        Some(piece)
    }

    fn catch_up(&mut self) {
        let (epoch, waiting, news) = self.interest.shared.video.lock().join();

        self.news = news;

        if epoch == self.epoch {
            self.waits_for_a_keyframe = true;
        } else {
            self.epoch = epoch;
            self.waiting = waiting;
            self.waits_for_a_keyframe = false;
        }
    }
}

pub struct StandsReady {
    _interest: Interest,
}

pub struct Snapshot {
    interest: Interest,
}

impl Snapshot {
    pub async fn take(self, not_before: Option<Instant>) -> Result<Picture, CameraError> {
        let shared = &self.interest.shared;
        let longest = shared.around.bounds.snapshot;
        let deadline = Instant::now() + longest;

        let mut pictures = shared.pictures.subscribe();
        let mut changes = shared.around.changes.subscribe();
        let mut is_gone = shared.is_gone.subscribe();

        loop {
            let newest = pictures
                .borrow_and_update()
                .clone()
                .filter(|picture| not_before.is_none_or(|not_before| picture.taken >= not_before));

            if let Some(picture) = &newest
                && picture.is_settled
                && picture.taken.elapsed() < FRESH
            {
                return Ok(picture.clone());
            }

            if let Some(trouble) = shared.trouble_while_down() {
                return Err(CameraError::Ended(trouble));
            }

            let something_new = async {
                select! {
                    _ = pictures.changed() => true,
                    _ = changes.changed() => true,
                    () = until_gone(&mut is_gone) => false,
                }
            };

            match timeout_at(deadline, something_new).await {
                Ok(true) => {}
                Ok(false) => return Err(CameraError::NotOn),
                Err(_) => return newest.ok_or(CameraError::NoPicture(longest.as_secs())),
            }
        }
    }
}

impl Shared {
    fn tell(&self, change: impl FnOnce(&mut Told)) {
        change(&mut self.told.lock());
        self.around.changes.send_replace(());
    }

    fn tell_of_viewers(&self, kind: Kind) {
        if kind != Kind::Snapshots {
            self.around.changes.send_replace(());
        }
    }

    fn trouble_while_down(&self) -> Option<String> {
        let told = self.told.lock();

        (told.phase == CameraPhase::TryingAgain)
            .then(|| told.trouble.clone())
            .flatten()
    }

    fn wanted(&self, memory: &mut Memory) -> Wanted {
        let wanted = self
            .demand
            .lock()
            .wanted(Instant::now(), self.around.bounds.linger);

        if !wanted.video {
            memory.video_trouble = None;
        }

        Wanted {
            video: wanted.video && memory.video_trouble.is_none(),
            ..wanted
        }
    }

    async fn somebody_watches(&self, memory: &mut Memory) {
        while self.wanted(memory).is_nothing() {
            self.demand_changed.notified().await;
        }
    }

    async fn nobody_watches(&self, memory: &mut Memory) {
        while !self.wanted(memory).is_nothing() {
            let changes_at = self
                .demand
                .lock()
                .changes_at(Instant::now(), self.around.bounds.linger);

            select! {
                () = self.demand_changed.notified() => {}
                () = until(changes_at) => {}
            }
        }
    }
}

async fn until(moment: Option<Instant>) {
    match moment {
        Some(moment) => tokio::time::sleep_until(moment).await,
        None => std::future::pending().await,
    }
}

async fn supervise(shared: Arc<Shared>) {
    let bounds = shared.around.bounds.clone();
    let mut settings = shared.settings.subscribe();
    let mut memory = Memory::default();
    let mut pause = bounds.first_pause;

    loop {
        shared.somebody_watches(&mut memory).await;
        settings.mark_unchanged();

        let started = Instant::now();
        let ending = shared.run(&mut memory, &mut settings).await;

        shared.forget_what_was_seen();

        match ending {
            Ending::NobodyWatches => {
                pause = bounds.first_pause;
                shared.tell(|told| *told = Told::default());
            }

            Ending::Anew => {}

            Ending::Failed(error) => {
                memory.looked_at = None;
                memory.video_trouble = None;

                if started.elapsed() >= bounds.ran_well {
                    pause = bounds.first_pause;
                }

                let trouble = in_full(&error);

                tracing::warn!(
                    camera = settings.borrow().name.as_str(),
                    trouble,
                    "a camera is tried again"
                );
                shared.tell(|told| {
                    *told = Told {
                        phase: CameraPhase::TryingAgain,
                        trouble: Some(trouble),
                        running: None,
                    };
                });

                select! {
                    () = sleep(pause) => {}
                    _ = settings.changed() => {}
                    () = shared.nobody_watches(&mut memory) => {
                        shared.tell(|told| told.phase = CameraPhase::Resting);
                    }
                }

                pause = (pause * 2).min(bounds.longest_pause);
            }
        }
    }
}

pub fn in_full(error: &CameraError) -> String {
    match std::error::Error::source(error) {
        Some(cause) => format!("{error}: {cause}"),
        None => error.to_string(),
    }
}
