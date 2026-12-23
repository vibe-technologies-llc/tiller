use base64::{
    Engine as _, alphabet,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
};
use serde::{Deserialize, Serialize};

use crate::{image, number};

const MOST_THUMBNAILS: usize = 16;
const LONGEST_ENCODED: usize = 3 * 1024 * 1024;
const LONGEST_ENCODED_TOGETHER: usize = 6 * 1024 * 1024;
const COMMENT_AND_NEWLINE: usize = 4;
const ENCODED_PER_LINE: usize = 78;

pub const LARGEST_PICTURE_IN_COMMENTS: usize = LONGEST_ENCODED / 4 * 3;

const BASE64: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageFormat {
    Png,
    #[serde(rename = "jpg")]
    Jpeg,
    Qoi,
}

impl ImageFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Qoi => "qoi",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thumbnail {
    pub format: ImageFormat,
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

pub fn thumbnail_comments(png: Vec<u8>) -> Option<String> {
    if png.len() > LARGEST_PICTURE_IN_COMMENTS || !png.starts_with(image::PNG_SIGNATURE) {
        return None;
    }

    let Thumbnail {
        width,
        height,
        bytes,
        ..
    } = image::validate(png)?;
    let encoded = BASE64.encode(bytes);

    let mut comments = format!(";\n; thumbnail begin {width}x{height} {}\n", encoded.len());

    for line in encoded.as_bytes().chunks(ENCODED_PER_LINE) {
        comments.push_str("; ");
        comments.extend(line.iter().copied().map(char::from));
        comments.push('\n');
    }

    comments.push_str("; thumbnail end\n;\n");

    Some(comments)
}

#[derive(Debug)]
struct Block {
    label: String,
    declared_length: usize,
    encoded: Vec<u8>,
}

impl Block {
    fn begin(comment: &str) -> Option<Self> {
        let (label, declared) = comment.split_once(" begin ")?;
        let is_a_thumbnail = label
            .strip_prefix("thumbnail")
            .is_some_and(|format| format.is_empty() || format.starts_with('_'));

        let numbers: Vec<usize> = declared
            .split(|character: char| !character.is_ascii_digit())
            .filter_map(number::leading_integer)
            .collect();
        let [_, _, declared_length] = numbers[..] else {
            return None;
        };

        is_a_thumbnail.then(|| Self {
            label: label.to_owned(),
            declared_length,
            encoded: Vec::new(),
        })
    }

    fn is_ended_by(&self, comment: &str) -> bool {
        comment
            .strip_prefix(&self.label)
            .is_some_and(|rest| rest.trim() == "end")
    }

    fn has_room_for(&self, text: &str) -> bool {
        !text.is_empty() && self.encoded.len() + text.len() <= self.declared_length
    }

    fn finish(self) -> Option<Thumbnail> {
        if self.encoded.len() != self.declared_length {
            return None;
        }

        image::validate(BASE64.decode(&self.encoded).ok()?)
    }
}

#[derive(Debug, Default)]
pub struct Thumbnails {
    open: Option<Block>,
    begun: usize,
    declared_together: usize,
    pub found: Vec<Thumbnail>,
}

impl Thumbnails {
    pub fn is_inside(&self) -> bool {
        self.open.is_some()
    }

    pub fn abandon(&mut self) {
        self.open = None;
    }

    pub fn read(&mut self, comment: &str) -> usize {
        let Some(block) = &mut self.open else {
            self.open = self.begin(comment);

            return 0;
        };

        if block.has_room_for(comment) {
            block.encoded.extend_from_slice(comment.as_bytes());

            return comment.len() + COMMENT_AND_NEWLINE;
        }

        if let Some(block) = self.open.take_if(|block| block.is_ended_by(comment)) {
            self.found.extend(block.finish());
        }

        self.abandon();

        0
    }

    fn begin(&mut self, comment: &str) -> Option<Block> {
        let block = Block::begin(comment)?;
        let together = self.declared_together.checked_add(block.declared_length)?;

        if self.begun == MOST_THUMBNAILS
            || block.declared_length > LONGEST_ENCODED
            || together > LONGEST_ENCODED_TOGETHER
        {
            return None;
        }

        self.begun += 1;
        self.declared_together = together;

        Some(block)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(label: &str, image: &[u8]) -> Vec<String> {
        let encoded = BASE64.encode(image);
        let mut lines = vec![format!("{label} begin 2x2 {}", encoded.len())];

        lines.extend(
            encoded
                .as_bytes()
                .chunks(78)
                .map(|chunk| str::from_utf8(chunk).unwrap().to_owned()),
        );
        lines.push(format!("{label} end"));

        lines
    }

    fn read(lines: &[String]) -> Thumbnails {
        let mut thumbnails = Thumbnails::default();

        for line in lines {
            thumbnails.read(line);
        }

        thumbnails
    }

    #[test]
    fn an_image_comes_out_as_it_went_in() {
        let png = image::encode_png(2, 2, png::ColorType::Rgb, &[7; 12]).unwrap();

        let thumbnails = read(&block("thumbnail_PNG", &png));

        assert_eq!(
            thumbnails.found,
            [Thumbnail {
                format: ImageFormat::Png,
                width: 2,
                height: 2,
                bytes: png,
            }]
        );
    }

    #[test]
    fn a_png_written_as_comments_is_read_back_from_the_head_of_a_file() {
        let png = image::encode_png(3, 2, png::ColorType::Rgb, &[7; 18]).unwrap();
        let comments = thumbnail_comments(png.clone()).unwrap();

        let summary =
            crate::read_metadata(std::io::Cursor::new(format!("{comments}G28\n"))).unwrap();

        assert_eq!(
            summary.thumbnails,
            [Thumbnail {
                format: ImageFormat::Png,
                width: 3,
                height: 2,
                bytes: png,
            }]
        );
    }

    #[test]
    fn only_a_whole_png_of_a_bounded_length_is_written() {
        let png = image::encode_png(2, 2, png::ColorType::Rgb, &[7; 12]).unwrap();
        let qoi = qoi::encode_to_vec([7; 12], 2, 2).unwrap();
        let mut long = png.clone();

        long.resize(LARGEST_PICTURE_IN_COMMENTS + 1, 0);

        for refused in [long, qoi, png[..png.len() - 12].to_vec(), Vec::new()] {
            assert_eq!(thumbnail_comments(refused), None);
        }
    }

    #[test]
    fn a_length_that_was_not_kept_drops_the_image() {
        let png = image::encode_png(2, 2, png::ColorType::Rgb, &[7; 12]).unwrap();
        let mut short = block("thumbnail", &png);
        let mut long = block("thumbnail", &png);

        short.remove(1);
        long.insert(1, "AAAA".into());

        assert_eq!(read(&short).found, []);
        assert_eq!(read(&long).found, []);
        assert!(!read(&long).is_inside());
    }

    #[test]
    fn a_huge_declared_size_is_never_begun() {
        for declared in ["4294967295", "99999999999999999999999", "3145729"] {
            let thumbnails = read(&[format!("thumbnail begin 32x32 {declared}")]);

            assert!(!thumbnails.is_inside(), "{declared}");
        }
    }

    #[test]
    fn blocks_that_are_begun_again_and_again_run_out() {
        let mut thumbnails = Thumbnails::default();
        let mut begun = 0;

        for _ in 0..1000 {
            thumbnails.read("thumbnail begin 32x32 3000000");
            begun += usize::from(thumbnails.is_inside());
            thumbnails.abandon();
        }

        assert_eq!(begun, 2);
    }
}
