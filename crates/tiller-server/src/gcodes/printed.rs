use tiller_files::RelativePath;
use tiller_protocol::{calls::files::GcodeDetails, objects::VirtualSdcard};

use super::record::Record;
use crate::App;

pub async fn details_of(app: &App, file: &str) -> Option<GcodeDetails> {
    let path = RelativePath::parse(file).ok()?;
    let files = app.files().all().clone();

    app.store()
        .read(move |store| {
            let record = Record::find(store, &files, &path)?;

            Ok(record.map(|record| record.metadata()).transpose()?)
        })
        .await
        .ok()
        .flatten()
        .map(|metadata| metadata.details)
}

#[expect(clippy::cast_precision_loss)]
pub fn progress_of(card: &VirtualSdcard, details: Option<&GcodeDetails>) -> f64 {
    let printed_part =
        details.and_then(|details| details.gcode_start_byte.zip(details.gcode_end_byte));

    match printed_part {
        Some((start, end)) if start < end => {
            let position = card.file_position.clamp(start, end);

            (position - start) as f64 / (end - start) as f64
        }

        _ => card.progress.clamp(0.0, 1.0),
    }
}
