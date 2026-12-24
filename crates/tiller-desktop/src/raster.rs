use gpui::{ImageDecodeLimits, ImageDecoder, ImageFormat, RenderImage};
use tiller_client::LONGEST_SIDE;

const BYTES_A_PIXEL: u64 = 4;
const LARGEST_WHEN_DRAWN: u64 = LONGEST_SIDE as u64 * LONGEST_SIDE as u64 * BYTES_A_PIXEL;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG: &[u8] = b"\xff\xd8\xff";

pub fn decoded(bytes: &[u8], decoder: &dyn ImageDecoder) -> Option<RenderImage> {
    let limits = ImageDecodeLimits {
        max_image_bytes: LARGEST_WHEN_DRAWN,
        max_frame_bytes: LARGEST_WHEN_DRAWN,
    };

    decoder
        .decode(bytes, Some(&format_of(bytes)?), limits)
        .ok()
        .flatten()
}

fn format_of(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(PNG) {
        Some(ImageFormat::PNG)
    } else if bytes.starts_with(JPEG) {
        Some(ImageFormat::JPEG)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_png_and_a_jpeg_are_taken_for_a_picture() {
        assert_eq!(format_of(b"\x89PNG\r\n\x1a\n..."), Some(ImageFormat::PNG));
        assert_eq!(format_of(b"\xff\xd8\xff\xe0..."), Some(ImageFormat::JPEG));
        assert_eq!(format_of(b"<svg onload=\"...\">"), None);
        assert_eq!(format_of(b""), None);
    }
}
