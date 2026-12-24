use std::time::SystemTime;

use tiller_files::{Address, RelativePath};
use tiller_protocol::calls::timelapse::{Finished, SavedFrames};

use super::{ROOT, Recording, Timelapse, frames, naming};
use crate::{ApiError, App, components::announce, files::Pace};

pub const ENDING: &str = "_frames.zip";
const NOTHING_PACKED: SavedFrames = SavedFrames {
    status: None,
    zipfile: None,
};

struct Packing<'a>(&'a Timelapse);

impl<'a> Packing<'a> {
    fn begin(work: &'a Timelapse) -> Option<(Self, Recording)> {
        let mut state = work.state.lock();

        let recording = state
            .recordings
            .last()
            .filter(|recording| recording.frames > 0)?
            .clone();

        if state.is_packing {
            return None;
        }

        state.is_packing = true;

        Some((Self(work), recording))
    }
}

impl Drop for Packing<'_> {
    fn drop(&mut self) {
        self.0.state.lock().is_packing = false;
    }
}

pub async fn pack(app: &App) -> Result<SavedFrames, ApiError> {
    let work = app.timelapse();

    let Some((_packing, recording)) = Packing::begin(work) else {
        return Ok(NOTHING_PACKED);
    };

    let moment = naming::local(SystemTime::now());
    let wanted = naming::name_of(recording.file_name(), &work.settings(), &moment);

    let free = app
        .files()
        .run(Pace::Quick, move |files| {
            naming::free_name(files, &wanted, &[ENDING])
        })
        .await?;
    let zipfile = format!("{free}{ENDING}");

    pack_frames_of(app, recording.id, &zipfile).await?;

    Ok(SavedFrames {
        status: Some(Finished::Finished),
        zipfile: Some(zipfile),
    })
}

pub async fn pack_frames_of(app: &App, recording: u64, zipfile: &str) -> Result<(), ApiError> {
    let destination = Address::new(ROOT, RelativePath::parse(zipfile)?);

    let change = app
        .files()
        .run(Pace::Long, move |files| {
            files.archive(&[frames::folder_of(recording)?], &destination, true)
        })
        .await?;

    announce(app, change);

    Ok(())
}
