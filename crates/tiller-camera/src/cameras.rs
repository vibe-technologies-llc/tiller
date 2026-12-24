use std::{collections::BTreeMap, sync::Arc};

use parking_lot::Mutex;
use tiller_protocol::calls::cameras::{
    CameraPhase, CameraSettings, CameraSource, CameraStanding, EncoderOffer,
};
use tokio::{sync::watch, time::Instant};

use crate::{
    CameraError, Finder, PictureViewer, Programs, StandsReady, Trials, VideoViewer,
    bounds::Bounds,
    camera::{Camera, Surroundings},
    pictures::Picture,
    raspberry_pi::modules,
};

#[derive(Default)]
struct Known {
    saved: BTreeMap<String, CameraSettings>,
    on_trial: BTreeMap<String, (u64, CameraSettings)>,
    last_trial: u64,
    on: BTreeMap<String, Camera>,
}

impl Known {
    fn settle(&mut self, around: &Arc<Surroundings>) {
        let mut meant = self.saved.clone();

        meant.retain(|_, settings| settings.enabled);
        meant.extend(
            self.on_trial
                .iter()
                .map(|(uid, (_, settings))| (uid.clone(), settings.clone())),
        );
        self.on.retain(|uid, _| meant.contains_key(uid));

        for (uid, settings) in meant {
            match self.on.get(&uid) {
                Some(camera) => camera.change(settings),

                None => {
                    self.on
                        .insert(uid, Camera::new(Arc::clone(around), settings));
                }
            }
        }
    }
}

struct Shared {
    around: Arc<Surroundings>,
    known: Mutex<Known>,
}

#[derive(Clone)]
pub struct Cameras(Arc<Shared>);

impl Cameras {
    pub fn new(
        programs: Programs,
        finder: Arc<dyn Finder>,
        trials: Trials,
        bounds: Bounds,
        cores: usize,
    ) -> Self {
        Self(Arc::new(Shared {
            around: Arc::new(Surroundings {
                programs,
                finder,
                trials: Arc::new(trials),
                bounds,
                cores,
                is_printing: watch::Sender::default(),
                changes: watch::Sender::default(),
            }),
            known: Mutex::default(),
        }))
    }

    pub fn keep(&self, saved: BTreeMap<String, CameraSettings>) {
        let mut known = self.0.known.lock();

        known.saved = saved;
        known.settle(&self.0.around);
        drop(known);
        self.0.around.changes.send_replace(());
    }

    pub fn try_out(&self, uid: &str, settings: CameraSettings) -> OnTrial {
        let mut known = self.0.known.lock();

        known.last_trial += 1;

        let trial = known.last_trial;

        known.on_trial.insert(uid.to_owned(), (trial, settings));
        known.settle(&self.0.around);
        drop(known);
        self.0.around.changes.send_replace(());

        OnTrial {
            cameras: self.clone(),
            uid: uid.to_owned(),
            trial,
        }
    }

    pub fn refuse_if_taken(&self, source: &CameraSource, by: &str) -> Result<(), CameraError> {
        let known = self.0.known.lock();

        let on_trial = known
            .on_trial
            .iter()
            .map(|(uid, (_, settings))| (uid, settings));
        let holder =
            known.saved.iter().chain(on_trial).find(|(uid, settings)| {
                *uid != by && settings.source.is_the_same_camera_as(source)
            });

        match holder {
            Some((_, settings)) => Err(CameraError::SourceTaken(settings.name.as_str().to_owned())),
            None => Ok(()),
        }
    }

    pub fn pictures(&self, uid: &str) -> Result<PictureViewer, CameraError> {
        self.with(uid, Camera::pictures)
    }

    pub fn video(&self, uid: &str) -> Result<VideoViewer, CameraError> {
        self.with(uid, Camera::video)
    }

    pub async fn snapshot(&self, uid: &str) -> Result<Picture, CameraError> {
        self.with(uid, Camera::snapshot)?.take(None).await
    }

    pub async fn snapshot_after(&self, uid: &str, moment: Instant) -> Result<Picture, CameraError> {
        self.with(uid, Camera::snapshot)?.take(Some(moment)).await
    }

    pub fn stay_ready(&self, uid: &str) -> Result<StandsReady, CameraError> {
        self.with(uid, Camera::stay_ready)
    }

    fn with<T>(
        &self,
        uid: &str,
        look: impl FnOnce(&Camera) -> Result<T, CameraError>,
    ) -> Result<T, CameraError> {
        self.0.around.programs.ffmpeg()?;

        look(self.0.known.lock().on.get(uid).ok_or(CameraError::NotOn)?)
    }

    pub fn standing(&self, uid: &str) -> CameraStanding {
        let known = self.0.known.lock();

        known.on.get(uid).map_or_else(
            || CameraStanding {
                phase: CameraPhase::Off,
                ..CameraStanding::default()
            },
            |camera| CameraStanding {
                is_on_trial: known.on_trial.contains_key(uid),
                ..camera.standing()
            },
        )
    }

    pub fn settings_in_use(&self, uid: &str) -> Option<Arc<CameraSettings>> {
        self.0.known.lock().on.get(uid).map(Camera::settings)
    }

    pub fn a_print_is_on(&self, is_on: bool) {
        self.0
            .around
            .is_printing
            .send_if_modified(|now| std::mem::replace(now, is_on) != is_on);
    }

    pub fn changes(&self) -> watch::Receiver<()> {
        self.0.around.changes.subscribe()
    }

    pub fn trials(&self) -> &Trials {
        &self.0.around.trials
    }

    pub fn encoders(&self) -> Option<Vec<EncoderOffer>> {
        self.trials().known()
    }

    pub fn programs(&self) -> &Programs {
        &self.0.around.programs
    }

    pub async fn raspberry_pi_modules(&self) -> Vec<(u8, String)> {
        modules(self.programs())
            .await
            .into_iter()
            .map(|module| (module.index, module.sensor))
            .collect()
    }
}

pub struct OnTrial {
    cameras: Cameras,
    uid: String,
    trial: u64,
}

impl OnTrial {
    pub fn uid(&self) -> &str {
        &self.uid
    }
}

impl Drop for OnTrial {
    fn drop(&mut self) {
        let shared = &self.cameras.0;
        let mut known = shared.known.lock();

        let is_still_ours = known
            .on_trial
            .get(&self.uid)
            .is_some_and(|(trial, _)| *trial == self.trial);

        if is_still_ours {
            known.on_trial.remove(&self.uid);
            known.settle(&shared.around);
        }

        drop(known);
        shared.around.changes.send_replace(());
    }
}
