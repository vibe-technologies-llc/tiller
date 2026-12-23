use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use tiller_protocol::calls::server::FileMetadata;

use crate::Printer;

pub const LARGEST_PICTURE: usize = 4 * 1024 * 1024;
pub const LONGEST_SIDE: u32 = 2048;

const SERVED_AT: &str = "/server/files/gcodes";
const NOT_IN_A_SEGMENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

impl Printer {
    pub fn picture(&self, pixels: u32) -> Option<String> {
        let file = &self.job().file;
        let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);

        choose(self.metadata()?, folder, pixels)
    }
}

fn choose(metadata: &FileMetadata, folder: &str, pixels: u32) -> Option<String> {
    let fits = |side: u32| (1..=LONGEST_SIDE).contains(&side);
    let usable: Vec<_> = metadata
        .thumbnails
        .iter()
        .filter(|picture| {
            fits(picture.width)
                && fits(picture.height)
                && usize::try_from(picture.size).is_ok_and(|size| size <= LARGEST_PICTURE)
        })
        .collect();

    let longer_side = |picture: &&&_| longer(picture);
    let best = usable
        .iter()
        .filter(|picture| longer(picture) >= pixels)
        .min_by_key(longer_side)
        .or_else(|| usable.iter().max_by_key(longer_side))?;

    let path = served_at(folder, &best.relative_path)?;

    Some(match metadata.modified {
        Some(modified) if modified.is_finite() => format!("{path}?modified={modified:.0}"),
        _ => path,
    })
}

fn longer(picture: &tiller_protocol::calls::files::ThumbnailInfo) -> u32 {
    picture.width.max(picture.height)
}

fn served_at(folder: &str, relative: &str) -> Option<String> {
    let segments = folder
        .split('/')
        .chain(relative.split('/'))
        .filter(|segment| !segment.is_empty());
    let mut path = SERVED_AT.to_owned();

    for segment in segments {
        if matches!(segment, "." | "..") {
            return None;
        }

        path.push('/');
        path.extend(utf8_percent_encode(segment, NOT_IN_A_SEGMENT));
    }

    Some(path)
}

#[cfg(test)]
mod tests {
    use tiller_protocol::calls::files::ThumbnailInfo;

    use super::*;

    fn picture(side: u32, relative_path: &str) -> ThumbnailInfo {
        ThumbnailInfo {
            width: side,
            height: side,
            size: 1000,
            relative_path: relative_path.to_owned(),
        }
    }

    fn with(thumbnails: Vec<ThumbnailInfo>) -> FileMetadata {
        FileMetadata {
            thumbnails,
            ..FileMetadata::default()
        }
    }

    #[test]
    fn the_smallest_picture_that_fills_its_room_is_taken_or_else_the_largest() {
        let metadata = with(vec![
            picture(32, "small.png"),
            picture(400, "large.png"),
            picture(300, "middle.png"),
        ]);

        for (pixels, name) in [
            (24, "small"),
            (100, "middle"),
            (301, "large"),
            (999, "large"),
        ] {
            assert_eq!(
                choose(&metadata, "", pixels),
                Some(format!("/server/files/gcodes/{name}.png"))
            );
        }

        assert_eq!(choose(&with(Vec::new()), "", 100), None);
    }

    #[test]
    fn a_path_is_encoded_segment_by_segment_and_renewed_with_its_file() {
        let metadata = FileMetadata {
            modified: Some(1_706_359_465.49),
            ..with(vec![picture(300, ".thumbs/50% ł#?-300x300.png")])
        };

        assert_eq!(
            choose(&metadata, "my parts/new", 100).unwrap(),
            "/server/files/gcodes/my%20parts/new/.thumbs/50%25%20%C5%82%23%3F-300x300.png\
             ?modified=1706359465"
        );
    }

    #[test]
    fn a_picture_outside_the_files_or_too_large_to_draw_is_no_picture() {
        let huge = ThumbnailInfo {
            size: u64::MAX,
            ..picture(300, "huge.png")
        };
        let hostile = [
            picture(300, "../../../config/secret.png"),
            picture(300, "a/./b.png"),
            picture(100_000, "bomb.png"),
            picture(0, "nothing.png"),
            huge,
        ];

        for picture in hostile {
            let path = picture.relative_path.clone();

            assert_eq!(choose(&with(vec![picture]), "", 100), None, "{path}");
        }
    }
}
