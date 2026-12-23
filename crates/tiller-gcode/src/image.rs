use png::{BitDepth, ColorType, Encoder};
use qoi::Channels;

use crate::{ImageFormat, Thumbnail};

pub const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG_SIGNATURE: &[u8] = b"\xff\xd8\xff";
const QOI_SIGNATURE: &[u8] = b"qoif";
const LONGEST_SIDE: u32 = 4096;
pub const MOST_CONVERTED_PIXELS: u32 = 1024 * 1024;

pub fn validate(bytes: Vec<u8>) -> Option<Thumbnail> {
    let (format, size) = if bytes.starts_with(PNG_SIGNATURE) {
        (ImageFormat::Png, png_size(&bytes)?)
    } else if bytes.starts_with(JPEG_SIGNATURE) {
        (ImageFormat::Jpeg, jpeg_size(&bytes)?)
    } else if bytes.starts_with(QOI_SIGNATURE) {
        let header = qoi::decode_header(&bytes).ok()?;

        (ImageFormat::Qoi, [header.width, header.height])
    } else {
        return None;
    };

    let [width, height] = size;

    if size.iter().any(|side| !(1..=LONGEST_SIDE).contains(side)) {
        return None;
    }

    if format == ImageFormat::Qoi && width * height <= MOST_CONVERTED_PIXELS {
        return Some(Thumbnail {
            format: ImageFormat::Png,
            width,
            height,
            bytes: qoi_to_png(&bytes)?,
        });
    }

    Some(Thumbnail {
        format,
        width,
        height,
        bytes,
    })
}

pub fn encode_png(width: u32, height: u32, colours: ColorType, pixels: &[u8]) -> Option<Vec<u8>> {
    let mut png = Vec::new();

    let mut encoder = Encoder::new(&mut png, width, height);

    encoder.set_color(colours);
    encoder.set_depth(BitDepth::Eight);

    let mut writer = encoder.write_header().ok()?;

    writer.write_image_data(pixels).ok()?;
    writer.finish().ok()?;

    Some(png)
}

fn qoi_to_png(image: &[u8]) -> Option<Vec<u8>> {
    let (header, pixels) = qoi::decode_to_vec(image).ok()?;

    let colours = match header.channels {
        Channels::Rgb => ColorType::Rgb,
        Channels::Rgba => ColorType::Rgba,
    };

    encode_png(header.width, header.height, colours, &pixels)
}

fn png_size(image: &[u8]) -> Option<[u32; 2]> {
    let mut rest = image.strip_prefix(PNG_SIGNATURE)?;
    let mut size = None;

    loop {
        let (length, after) = rest.split_first_chunk()?;
        let (kind, after) = after.split_first_chunk::<4>()?;

        let data = after.get(..usize::try_from(u32::from_be_bytes(*length)).ok()?)?;
        let checksum_and_next = &after[data.len()..];

        match (kind, size) {
            (b"IHDR", None) => {
                let (width, height) = data.split_first_chunk()?;

                size = Some([
                    u32::from_be_bytes(*width),
                    u32::from_be_bytes(*height.first_chunk()?),
                ]);
            }

            (b"IEND", Some(_)) => return size,
            (_, None) => return None,
            _ => {}
        }

        rest = checksum_and_next.get(4..)?;
    }
}

fn jpeg_size(image: &[u8]) -> Option<[u32; 2]> {
    let mut rest = image.get(2..)?;

    loop {
        let [0xff, marker, after @ ..] = rest else {
            return None;
        };

        if *marker == 0xff {
            rest = &rest[1..];
            continue;
        }

        let (length, _) = after.split_first_chunk()?;
        let segment = after.get(..usize::from(u16::from_be_bytes(*length)))?;

        if matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
            let side = |start: usize| {
                let bytes = segment.get(start..start + 2)?.try_into().ok()?;

                Some(u32::from(u16::from_be_bytes(bytes)))
            };

            return Some([side(5)?, side(3)?]);
        }

        if segment.len() < 2 {
            return None;
        }

        rest = &after[segment.len()..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JPEG: &[u8] = b"\xff\xd8\xff\xe0\x00\x04ab\xff\xc0\x00\x0b\x08\x00\x10\x00\x20\x01\x01\x11\x00\xff\xda\xff\xd9";

    #[test]
    fn a_jpeg_is_measured_and_kept() {
        let thumbnail = validate(JPEG.to_vec()).unwrap();

        assert_eq!(
            (thumbnail.format, thumbnail.width, thumbnail.height),
            (ImageFormat::Jpeg, 32, 16)
        );
        assert_eq!(thumbnail.bytes, JPEG);
    }

    #[test]
    fn a_qoi_becomes_a_png_of_the_same_pixels() {
        let pixels: Vec<u8> = (0..4 * 3 * 4).collect();
        let qoi = qoi::encode_to_vec(&pixels, 4, 3).unwrap();

        let thumbnail = validate(qoi).unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(&thumbnail.bytes))
            .read_info()
            .unwrap();

        let mut decoded = vec![0; reader.output_buffer_size().unwrap()];

        reader.next_frame(&mut decoded).unwrap();

        assert_eq!(
            (thumbnail.format, thumbnail.width, thumbnail.height),
            (ImageFormat::Png, 4, 3)
        );
        assert_eq!(decoded, pixels);
    }

    #[test]
    fn an_image_that_lies_about_itself_is_dropped() {
        let png = encode_png(2, 2, ColorType::Rgb, &[7; 12]).unwrap();
        let huge = [
            PNG_SIGNATURE,
            b"\x00\x00\x00\x08IHDR\xff\xff\xff\xff\xff\xff\xff\xff0000",
            b"\x00\x00\x00\x00IEND0000",
        ]
        .concat();
        let endless_qoi = b"qoif\xff\xff\xff\xff\xff\xff\xff\xff\x04\x00".to_vec();

        assert_eq!(validate(png[..png.len() - 12].to_vec()), None);
        assert_eq!(validate(huge), None);
        assert_eq!(validate(endless_qoi), None);
        assert_eq!(validate(JPEG[..14].to_vec()), None);
        assert_eq!(
            validate(b"\xff\xd8\xff\xe0\x00\x00\xff\xe0\x00\x00".to_vec()),
            None
        );
        assert_eq!(validate(b"GIF89a".to_vec()), None);
    }
}
