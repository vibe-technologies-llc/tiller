use tiller_theme::Colour;

const MOST_COLOURS: usize = 8;
const SEE_THROUGH_BELOW: u8 = 0x80;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Dye {
    pub colour: Colour,
    pub name: &'static str,
}

pub(super) fn dyes(single: Option<&str>, several: Option<&str>) -> Vec<Dye> {
    let several: Vec<_> = several
        .into_iter()
        .flat_map(|list| list.split(','))
        .filter_map(dye)
        .take(MOST_COLOURS)
        .collect();

    if several.is_empty() {
        single.and_then(dye).into_iter().collect()
    } else {
        several
    }
}

fn dye(text: &str) -> Option<Dye> {
    let digits = text.trim();
    let digits = digits.strip_prefix('#').unwrap_or(digits);

    if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }

    let colour = Colour::hex(u32::from_str_radix(&digits[..6], 16).ok()?);
    let is_see_through =
        digits.len() == 8 && u8::from_str_radix(&digits[6..], 16).ok()? < SEE_THROUGH_BELOW;

    Some(Dye {
        colour,
        name: if is_see_through {
            "clear"
        } else {
            named(colour)
        },
    })
}

pub(crate) fn named(colour: Colour) -> &'static str {
    let [red, green, blue] =
        [colour.red, colour.green, colour.blue].map(|channel| f64::from(channel) / 255.0);

    let brightest = red.max(green).max(blue);
    let darkest = red.min(green).min(blue);

    let spread = brightest - darkest;
    let lightness = f64::midpoint(brightest, darkest);

    if brightest < 0.16 {
        return "black";
    }

    if darkest > 0.85 {
        return "white";
    }

    if spread < 0.12 {
        return match lightness {
            light if light < 0.2 => "black",
            light if light > 0.85 => "white",
            _ => "grey",
        };
    }

    let sixths = if red >= brightest {
        ((green - blue) / spread).rem_euclid(6.0)
    } else if green >= brightest {
        (blue - red) / spread + 2.0
    } else {
        (red - green) / spread + 4.0
    };
    let hue = sixths * 60.0;
    let is_dark = lightness < 0.4;

    match hue {
        turned if !(15.0..345.0).contains(&turned) => {
            if lightness > 0.72 {
                "pink"
            } else {
                "red"
            }
        }

        turned if turned < 45.0 => {
            if is_dark {
                "brown"
            } else {
                "orange"
            }
        }

        turned if turned < 70.0 => {
            if is_dark {
                "brown"
            } else {
                "yellow"
            }
        }

        turned if turned < 165.0 => "green",
        turned if turned < 195.0 => "turquoise",
        turned if turned < 255.0 => "blue",
        turned if turned < 290.0 => "purple",
        _ => "pink",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(single: &str) -> Vec<&'static str> {
        dyes(Some(single), None)
            .into_iter()
            .map(|dye| dye.name)
            .collect()
    }

    #[test]
    fn a_colour_has_the_word_a_person_would_search_for() {
        let asked = [
            ("000000", "black"),
            ("#FFFFFF", "white"),
            ("808080", "grey"),
            ("E53935", "red"),
            ("FF8800", "orange"),
            ("FFE000", "yellow"),
            ("7B4A1F", "brown"),
            ("2E7D32", "green"),
            ("00BCD4", "turquoise"),
            ("1565C0", "blue"),
            ("7B1FA2", "purple"),
            ("FF80AB", "pink"),
            ("FFFFFF20", "clear"),
        ];

        for (hex, word) in asked {
            assert_eq!(names(hex), [word], "{hex}");
        }
    }

    #[test]
    fn what_is_no_colour_is_left_out() {
        let several = dyes(Some("000000"), Some("FF0000, nothing,0000FF"));
        let none = dyes(Some("red"), Some(""));

        assert_eq!(several.len(), 2);
        assert_eq!(none, []);
        assert_eq!(names("12345"), [""; 0]);
    }
}
