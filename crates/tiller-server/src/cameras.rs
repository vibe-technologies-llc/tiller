pub mod address;
mod devices;
pub mod kept;
pub mod outcomes;
pub mod playlist;
pub mod streamers;

use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
    thread::available_parallelism,
};

use parking_lot::{Mutex, RwLock};
use tiller_camera::{Cameras, OnTrial, RaspberryPiModule, Trials, best_shown_as};
use tiller_config::CamerasSection;
use tiller_protocol::calls::cameras::{
    Camera, CameraSettings, CameraSource, snapshot_path, stream_path, video_path,
};
use tiller_store::{Store, StoreError};
use tokio::sync::{OnceCell, OwnedSemaphorePermit, Semaphore};

pub use self::devices::PluggedIn;
use self::kept::KeptCamera;
use crate::{App, Host, Limits};

struct Trial {
    trial: OnTrial,
    is_new: bool,
}

impl Trial {
    fn uid(&self) -> &str {
        self.trial.uid()
    }
}

pub struct CameraWork {
    engine: Cameras,
    plugged_in: Arc<PluggedIn>,
    kept: RwLock<BTreeMap<String, KeptCamera>>,
    on_trial: Mutex<HashMap<u64, Trial>>,
    raspberry_pi_modules: OnceCell<Vec<RaspberryPiModule>>,
    places_at_streamers: Arc<Semaphore>,
}

impl CameraWork {
    pub fn new(
        section: &CamerasSection,
        host: &Host,
        store: &Store,
        limits: &Limits,
    ) -> Result<Self, StoreError> {
        let machine = host.machine();
        let programs = host.programs(section.programs.as_deref());
        let plugged_in = Arc::new(PluggedIn(machine.clone()));

        let trials = Trials::new(
            programs.clone(),
            machine.root(),
            limits.cameras.encoder_trial,
            outcomes::remembered(store),
        );

        let work = Self {
            engine: Cameras::new(
                programs,
                plugged_in.clone(),
                trials,
                limits.cameras.clone(),
                available_parallelism().map_or(1, usize::from),
            ),
            plugged_in,
            kept: RwLock::default(),
            on_trial: Mutex::default(),
            raspberry_pi_modules: OnceCell::new(),
            places_at_streamers: Arc::new(Semaphore::new(limits.streams_passed_on)),
        };

        work.follow(store)?;

        Ok(work)
    }

    pub fn engine(&self) -> &Cameras {
        &self.engine
    }

    pub fn plugged_in(&self) -> &PluggedIn {
        &self.plugged_in
    }

    pub async fn raspberry_pi_modules(&self) -> &[RaspberryPiModule] {
        self.raspberry_pi_modules
            .get_or_init(|| self.engine.raspberry_pi_modules())
            .await
    }

    pub fn place_at_a_streamer(&self) -> Option<OwnedSemaphorePermit> {
        self.places_at_streamers.clone().try_acquire_owned().ok()
    }

    pub fn follow(&self, store: &Store) -> Result<(), StoreError> {
        let kept = kept::all(store)?;

        let settings = kept
            .iter()
            .map(|(uid, camera)| (uid.clone(), camera.settings.clone()))
            .collect();

        let ended: Vec<_> = {
            let mut current = self.kept.write();
            let mut on_trial = self.on_trial.lock();

            *current = kept;

            let gone: Vec<_> = on_trial
                .iter()
                .filter(|(_, trial)| !trial.is_new && !current.contains_key(trial.uid()))
                .map(|(connection, _)| *connection)
                .collect();

            gone.into_iter()
                .filter_map(|connection| on_trial.remove(&connection))
                .collect()
        };

        drop(ended);
        self.engine.keep(settings);

        Ok(())
    }

    pub fn kept(&self, uid: &str) -> Option<KeptCamera> {
        self.kept.read().get(uid).cloned()
    }

    pub fn user_of(&self, source: &CameraSource) -> Option<String> {
        self.kept
            .read()
            .iter()
            .find(|(_, camera)| camera.is_the_same_camera_as(source))
            .map(|(uid, _)| uid.clone())
    }

    pub fn first_that_is_on(&self) -> Option<String> {
        self.saved()
            .into_iter()
            .find(|camera| camera.settings.enabled)
            .map(|camera| camera.uid)
    }

    pub fn camera(&self, uid: &str) -> Option<Camera> {
        if let Some(kept) = self.kept(uid) {
            return Some(self.described(uid, &kept.settings, true));
        }

        let settings = self.engine.settings_in_use(uid)?;

        Some(self.described(uid, &settings, false))
    }

    pub fn all(&self) -> Vec<Camera> {
        let (mut cameras, new_trials) = {
            let kept = self.kept.read();
            let on_trial = self.on_trial.lock();

            let mut cameras: Vec<_> = kept
                .iter()
                .map(|(uid, kept)| self.described(uid, &kept.settings, true))
                .collect();

            cameras.sort_by_cached_key(|camera| camera.settings.name.as_str().to_lowercase());

            let new_trials: Vec<_> = on_trial
                .values()
                .filter(|trial| trial.is_new && !kept.contains_key(trial.uid()))
                .map(|trial| trial.uid().to_owned())
                .collect();

            (cameras, new_trials)
        };

        cameras.extend(new_trials.iter().filter_map(|uid| self.camera(uid)));
        cameras
    }

    fn saved(&self) -> Vec<Camera> {
        let mut cameras = self
            .kept
            .read()
            .iter()
            .map(|(uid, kept)| self.described(uid, &kept.settings, true))
            .collect::<Vec<_>>();

        cameras.sort_by_cached_key(|camera| camera.settings.name.as_str().to_lowercase());
        cameras
    }

    fn described(&self, uid: &str, settings: &CameraSettings, is_saved: bool) -> Camera {
        Camera {
            uid: uid.to_owned(),
            is_saved,
            standing: self.engine.standing(uid),
            best_shown_as: best_shown_as(settings, self.engine.encoders().as_deref()),
            stream_url: stream_path(uid),
            snapshot_url: snapshot_path(uid),
            video_url: video_path(uid),
            settings: CameraSettings {
                source: settings.source.without_password(),
                ..settings.clone()
            },
        }
    }

    pub fn uid_on_trial_by(&self, connection: u64) -> Option<String> {
        self.on_trial
            .lock()
            .get(&connection)
            .map(|trial| trial.uid().to_owned())
    }

    pub fn new_uid_on_trial_by(&self, connection: u64) -> Option<String> {
        self.on_trial
            .lock()
            .get(&connection)
            .filter(|trial| trial.is_new)
            .map(|trial| trial.uid().to_owned())
    }

    pub fn settings_on_trial(&self, uid: &str) -> Option<CameraSettings> {
        self.engine
            .settings_in_use(uid)
            .map(|settings| CameraSettings::clone(&settings))
    }

    pub fn try_out(
        &self,
        connection: u64,
        uid: &str,
        is_new: bool,
        settings: CameraSettings,
    ) -> bool {
        let before = {
            let kept = self.kept.read();
            let mut on_trial = self.on_trial.lock();

            if !is_new && !kept.contains_key(uid) {
                return false;
            }

            let trial = Trial {
                trial: self.engine.try_out(uid, settings),
                is_new,
            };

            on_trial.insert(connection, trial)
        };

        drop(before);
        true
    }

    pub fn end_trial_of(&self, connection: u64) {
        let ended = self.on_trial.lock().remove(&connection);

        drop(ended);
    }
}

pub struct CameraTrials {
    app: App,
    connection: Option<u64>,
}

impl CameraTrials {
    pub fn of(app: &App) -> Self {
        Self {
            app: app.clone(),
            connection: None,
        }
    }

    pub fn begin_with(&mut self, connection: u64) {
        self.connection = Some(connection);
    }
}

impl Drop for CameraTrials {
    fn drop(&mut self) {
        if let Some(connection) = self.connection {
            self.app.cameras().end_trial_of(connection);
        }
    }
}
