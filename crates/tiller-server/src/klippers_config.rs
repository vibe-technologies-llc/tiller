use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Duration,
};

use tiller_macros::LoadedConfig;
use tiller_protocol::objects::CONFIGFILE;
use tokio::time::timeout;

use crate::App;

const AS_WRITTEN: &str = "config";

#[derive(Clone, Debug, Default)]
pub struct ToldOfTheConfig {
    pub file: Option<PathBuf>,
    pub klipper: Option<PathBuf>,
    pub loaded: Option<LoadedConfig>,
}

pub async fn told(app: &App, within: Duration) -> ToldOfTheConfig {
    let (file, klipper) = app.firmware().read(|snapshot| {
        let info = snapshot.info.as_ref();
        let named = |path: &String| (!path.is_empty()).then(|| PathBuf::from(path));

        (
            info.and_then(|info| named(&info.config_file)),
            info.and_then(|info| named(&info.klipper_path)),
        )
    });

    ToldOfTheConfig {
        file,
        klipper,
        loaded: loaded(app, within).await,
    }
}

pub async fn loaded(app: &App, within: Duration) -> Option<LoadedConfig> {
    let wanted = BTreeMap::from([(CONFIGFILE.to_owned(), Some(vec![AS_WRITTEN.to_owned()]))]);

    let answer = timeout(within, app.firmware().query(wanted))
        .await
        .ok()?
        .ok()?;
    let config = answer.status.raw(CONFIGFILE)?.get(AS_WRITTEN)?.clone();

    serde_json::from_value(config).ok().map(LoadedConfig::new)
}

pub fn lacks_module(klipper: &Path, name: &str) -> bool {
    let klippy = klipper.join("klippy");
    let extras = klippy.join("extras");

    klippy.join("klippy.py").is_file()
        && !extras.join(name).with_extension("py").is_file()
        && !extras.join(name).is_dir()
}
