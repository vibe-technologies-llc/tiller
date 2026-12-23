use tiller_files::{Address, RelativePath};
use tiller_protocol::calls::files::ThumbnailInfo;

use crate::{
    ApiError, App,
    files::{GCODES, Pace},
    gcodes::record::Record,
    webcams,
};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG: &[u8] = b"\xff\xd8\xff";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Png,
    Jpeg,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Picture {
    format: Format,
    bytes: Vec<u8>,
}

impl Picture {
    pub fn read(bytes: Vec<u8>) -> Option<Self> {
        let format = if bytes.starts_with(PNG) {
            Format::Png
        } else if bytes.starts_with(JPEG) {
            Format::Jpeg
        } else {
            return None;
        };

        Some(Self { format, bytes })
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn name(&self) -> &'static str {
        match self.format {
            Format::Png => "print.png",
            Format::Jpeg => "print.jpg",
        }
    }

    pub fn kind(&self) -> &'static str {
        match self.format {
            Format::Png => "image/png",
            Format::Jpeg => "image/jpeg",
        }
    }
}

pub async fn from_the_camera(app: &App) -> Option<Picture> {
    let bytes = webcams::snapshot(app, app.limits().notice_picture_bytes).await?;

    Picture::read(bytes)
}

pub async fn out_of_the_file(app: &App, name: &str) -> Option<Picture> {
    let largest = app.limits().notice_picture_bytes;

    let read = read_out_of_the_file(app, name, largest).await;

    read.inspect_err(|error| tracing::warn!(%error, "the preview for a notice was not read"))
        .ok()
        .flatten()
        .and_then(Picture::read)
}

async fn read_out_of_the_file(
    app: &App,
    name: &str,
    largest: usize,
) -> Result<Option<Vec<u8>>, ApiError> {
    let path = RelativePath::parse(name)?;
    let files = app.files().all().clone();

    let wanted = path.clone();
    let record = app
        .store()
        .read(move |store| Record::find(store, &files, &wanted))
        .await?;

    let Some(record) = record else {
        return Ok(None);
    };
    let thumbnails = record.metadata()?.details.thumbnails;

    let Some(preview) = largest_that_fits(&thumbnails, largest) else {
        return Ok(None);
    };
    let beside = path
        .to_string()
        .rsplit_once('/')
        .map_or_default(|(folder, _)| format!("{folder}/"));
    let address = Address::new(
        GCODES,
        RelativePath::parse(&format!("{beside}{}", preview.relative_path))?,
    );

    app.files()
        .run(Pace::Quick, move |files| {
            let file = files.open_file(&address)?;

            let length = usize::try_from(file.size())
                .ok()
                .filter(|length| *length <= largest);

            Ok(length.and_then(|length| file.read_at(0, length).ok()))
        })
        .await
}

fn largest_that_fits(thumbnails: &[ThumbnailInfo], largest: usize) -> Option<&ThumbnailInfo> {
    thumbnails
        .iter()
        .filter(|thumbnail| usize::try_from(thumbnail.size).is_ok_and(|size| size <= largest))
        .max_by_key(|thumbnail| u64::from(thumbnail.width) * u64::from(thumbnail.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_a_picture_leaves_the_house_as_one() {
        let png = Picture::read(b"\x89PNG\r\n\x1a\nrest".to_vec()).unwrap();
        let jpeg = Picture::read(b"\xff\xd8\xff\xe0rest".to_vec()).unwrap();

        assert_eq!((png.name(), png.kind()), ("print.png", "image/png"));
        assert_eq!((jpeg.name(), jpeg.kind()), ("print.jpg", "image/jpeg"));
        assert_eq!(Picture::read(b"<html>login</html>".to_vec()), None);
        assert_eq!(Picture::read(Vec::new()), None);
    }
}
