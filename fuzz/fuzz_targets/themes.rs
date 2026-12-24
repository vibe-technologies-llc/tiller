#![no_main]

use libfuzzer_sys::fuzz_target;
use tiller_theme::{Colour, Theme};

const SIGNS_OF_CSS: &[u8] = b"#-:;";
const SHORTEST_NAME_TOO_LONG_TO_WRITE: usize = 2048;

fuzz_target!(|text: &str| {
    if let Ok(colour) = text.parse::<Colour>() {
        assert_eq!(colour.to_string(), text.to_ascii_lowercase());
    }

    let Ok(theme) = Theme::from_toml(text) else {
        return;
    };

    let written = match theme.to_toml() {
        Ok(written) => written,

        Err(error) => {
            assert!(
                theme.name.len() > SHORTEST_NAME_TOO_LONG_TO_WRITE,
                "{error}"
            );

            return;
        }
    };
    let css = theme.css_variables();

    assert_eq!(Theme::from_toml(&written).unwrap(), theme);
    assert!(css.bytes().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || SIGNS_OF_CSS.contains(&byte)
    }));

    let faint = theme.palette.faint();

    assert!(faint.iter().all(|faint| faint.contrast.is_finite()));

    let _ = (
        theme.palette.shows_the_stop(),
        theme.palette.reads_on_every_height(),
    );
});
