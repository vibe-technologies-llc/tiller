use std::{path::Path, sync::Arc};

use tiller_config::ConfigFile;
use tokio::{sync::watch, task::spawn_blocking, time::timeout};

use crate::{
    ApiError, App, Context, cameras::streamers::refuse_unfit_paths, files::linked_folders,
};

#[derive(Debug)]
pub enum Ended {
    Stopped,
    ToStartAgain {
        file: Arc<ConfigFile>,
        release: Release,
    },
}

#[derive(Debug, Default)]
pub(crate) struct InUse(watch::Sender<()>);

#[derive(Debug)]
pub struct Release(watch::Receiver<()>);

impl Release {
    pub async fn wait(mut self) {
        while self.0.changed().await.is_ok() {}
    }
}

#[derive(Debug, Default)]
pub(crate) struct Restart(watch::Sender<Option<Arc<ConfigFile>>>);

impl Restart {
    pub(crate) async fn is_wanted(&self) {
        let mut wanted = self.0.subscribe();

        let _ = wanted.wait_for(Option::is_some).await;
    }

    pub(crate) fn how_it_ended(&self, in_use: &InUse) -> Ended {
        self.0
            .borrow()
            .clone()
            .map_or(Ended::Stopped, |file| Ended::ToStartAgain {
                file,
                release: Release(in_use.0.subscribe()),
            })
    }

    fn with(&self, file: Arc<ConfigFile>) {
        self.0.send_replace(Some(file));
    }
}

pub(crate) async fn start_again(context: Context) -> Result<(), ApiError> {
    let Context {
        app,
        connection,
        answered,
        ..
    } = context;

    app.updates().refuse_while_something_changes()?;

    let file = Arc::new(read_again(&app).await?);
    let asking = connection.map(|connection| connection.id());

    tracing::info!("starting again, as a client asked");
    app.connections()
        .have_everybody_connect_again(asking, answered.clone());

    tokio::spawn(async move {
        answered.wait().await;

        let _ = timeout(app.limits().farewell, app.connections().all_closed()).await;

        app.restart().with(file);
    });

    Ok(())
}

async fn read_again(app: &App) -> Result<ConfigFile, ApiError> {
    let ConfigFile {
        path, overrides, ..
    } = app.config_file().clone();

    let Some(path) = path else {
        return Ok(app.config_file().clone());
    };

    let shared = app.clone();
    let home = app.host().home().map(Path::to_owned);

    spawn_blocking(move || {
        let file = ConfigFile::load_under(&path, overrides).map_err(ApiError::ConfigUnusable)?;

        linked_folders(&file, home.as_deref()).map_err(ApiError::LinkedUnusable)?;
        refuse_unfit_paths(&file.config, shared.registry()).map_err(ApiError::PathsUnusable)?;

        Ok(file)
    })
    .await
    .map_err(|_| ApiError::HandlerPanicked)?
}
