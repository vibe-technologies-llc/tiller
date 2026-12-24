use tiller_gcode::Simplified;

use super::ViewerRoom;
use crate::format;

pub fn in_words(simplified: Simplified, room: ViewerRoom) -> Option<String> {
    let within = simplified.joined_within?;

    let mut words = format!(
        "{}, so this file is drawn simpler: corners closer than {} mm to a line are left out",
        room.keeps(),
        format::position(within),
    );

    if simplified.joins_travels {
        words.push_str(", and moves without printing go straight from print to print");
    }

    words.push('.');

    if simplified.ends_early {
        words.push_str(" Even so it did not fit, and the layers at the top are missing.");
    }

    Some(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_left_out_to_fit_is_told_and_a_phone_named_as_the_reason() {
        let told = |joins_travels, ends_early| {
            in_words(
                Simplified {
                    joined_within: Some(0.2),
                    joins_travels,
                    ends_early,
                },
                ViewerRoom::Phone,
            )
            .unwrap()
        };

        assert_eq!(
            told(false, false),
            "A phone or tablet keeps 25 MB of toolpaths, less than a computer, so this file is drawn \
             simpler: corners closer than 0.20 mm to a line are left out."
        );
        assert!(told(true, false).contains("moves without printing go straight"));
        assert!(told(true, true).ends_with("the layers at the top are missing."));
        assert_eq!(in_words(Simplified::default(), ViewerRoom::Phone), None);
    }
}
