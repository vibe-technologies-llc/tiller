use crate::{Colour, Palette, Scheme, Theme};

pub struct BuiltIn {
    pub name: &'static str,
    pub scheme: Scheme,
    pub palette: Palette,
}

impl BuiltIn {
    pub fn theme(&self) -> Theme {
        Theme {
            name: self.name.to_owned(),
            scheme: self.scheme,
            palette: self.palette,
        }
    }
}

pub const GLACIER: BuiltIn = BuiltIn {
    name: "Glacier",
    scheme: Scheme::Dark,
    palette: Palette {
        ground: Colour::hex(0x000b_1017),
        panel: Colour::hex(0x0011_1822),
        raised: Colour::hex(0x0018_2130),
        hover: Colour::hex(0x001f_2b3d),
        border: Colour::hex(0x0024_3246),
        text: Colour::hex(0x00dc_e6f2),
        muted: Colour::hex(0x008f_a1b8),
        accent: Colour::hex(0x004c_9dff),
        accent_ink: Colour::hex(0x0006_121f),
        good: Colour::hex(0x004f_c79a),
        warning: Colour::hex(0x00e5_b454),
        danger: Colour::hex(0x00f0_6a75),
        heat: Colour::hex(0x00ff_8a5c),
        cool: Colour::hex(0x0058_c7e8),
        lines: [
            Colour::hex(0x00e7_6624),
            Colour::hex(0x0000_a888),
            Colour::hex(0x00d2_8e05),
            Colour::hex(0x00e2_4d8b),
            Colour::hex(0x000a_ac23),
            Colour::hex(0x0098_87ef),
        ],
    },
};

pub const MIDNIGHT: BuiltIn = BuiltIn {
    name: "Midnight",
    scheme: Scheme::Dark,
    palette: Palette {
        ground: Colour::hex(0x0000_0000),
        panel: Colour::hex(0x0008_0c12),
        raised: Colour::hex(0x000f_151e),
        hover: Colour::hex(0x0017_202d),
        border: Colour::hex(0x001c_2736),
        text: Colour::hex(0x00e3_ebf5),
        muted: Colour::hex(0x0089_9ab0),
        accent: Colour::hex(0x003d_8bfd),
        accent_ink: Colour::hex(0x0000_0b1c),
        good: Colour::hex(0x0045_c08f),
        warning: Colour::hex(0x00e0_ad4a),
        danger: Colour::hex(0x00ee_606c),
        heat: Colour::hex(0x00ff_8351),
        cool: Colour::hex(0x004c_bfe2),
        lines: [
            Colour::hex(0x00e7_6624),
            Colour::hex(0x0000_a888),
            Colour::hex(0x00d2_8e05),
            Colour::hex(0x00e2_4d8b),
            Colour::hex(0x000a_ac23),
            Colour::hex(0x0098_87ef),
        ],
    },
};

pub const FJORD: BuiltIn = BuiltIn {
    name: "Fjord",
    scheme: Scheme::Dark,
    palette: Palette {
        ground: Colour::hex(0x001a_212c),
        panel: Colour::hex(0x0021_2a37),
        raised: Colour::hex(0x002a_3545),
        hover: Colour::hex(0x0033_4054),
        border: Colour::hex(0x003a_485d),
        text: Colour::hex(0x00e4_ebf3),
        muted: Colour::hex(0x00a4_b3c6),
        accent: Colour::hex(0x007c_b2f5),
        accent_ink: Colour::hex(0x000c_1826),
        good: Colour::hex(0x0084_cdb0),
        warning: Colour::hex(0x00eb_c37b),
        danger: Colour::hex(0x00f4_8f97),
        heat: Colour::hex(0x00f5_a27f),
        cool: Colour::hex(0x0083_d0e4),
        lines: [
            Colour::hex(0x00ee_7034),
            Colour::hex(0x0000_ac8c),
            Colour::hex(0x00d2_8e05),
            Colour::hex(0x00e4_5c93),
            Colour::hex(0x002a_ae3f),
            Colour::hex(0x0098_87ef),
        ],
    },
};

pub const SNOWFIELD: BuiltIn = BuiltIn {
    name: "Snowfield",
    scheme: Scheme::Light,
    palette: Palette {
        ground: Colour::hex(0x00ee_f2f7),
        panel: Colour::hex(0x00f8_fafc),
        raised: Colour::hex(0x00ff_ffff),
        hover: Colour::hex(0x00e2_e9f2),
        border: Colour::hex(0x00cb_d6e3),
        text: Colour::hex(0x0014_2030),
        muted: Colour::hex(0x004d_5f75),
        accent: Colour::hex(0x001b_62c4),
        accent_ink: Colour::hex(0x00ff_ffff),
        good: Colour::hex(0x0014_704d),
        warning: Colour::hex(0x0086_5a05),
        danger: Colour::hex(0x00b8_2633),
        heat: Colour::hex(0x00a9_4312),
        cool: Colour::hex(0x000c_6a86),
        lines: [
            Colour::hex(0x00d9_541a),
            Colour::hex(0x0000_907a),
            Colour::hex(0x00b0_7a00),
            Colour::hex(0x00d4_508a),
            Colour::hex(0x0000_8a17),
            Colour::hex(0x006a_4ce2),
        ],
    },
};

pub const BUILT_IN: [&BuiltIn; 4] = [&GLACIER, &MIDNIGHT, &FJORD, &SNOWFIELD];

pub fn default_theme() -> Theme {
    GLACIER.theme()
}

pub fn built_in(name: &str) -> Option<Theme> {
    BUILT_IN
        .into_iter()
        .find(|theme| theme.name.eq_ignore_ascii_case(name))
        .map(BuiltIn::theme)
}

#[cfg(test)]
mod tests {
    use super::*;

    const READABLE: f64 = 4.5;
    const SEEN: f64 = 3.0;

    #[test]
    fn every_ink_reads_on_every_surface_it_is_drawn_on() {
        for theme in BUILT_IN {
            let palette = &theme.palette;
            let surfaces = [palette.ground, palette.panel, palette.raised, palette.hover];
            let inks = [
                palette.text,
                palette.muted,
                palette.accent,
                palette.good,
                palette.warning,
                palette.danger,
                palette.heat,
                palette.cool,
            ];

            for ink in inks {
                for surface in surfaces {
                    let contrast = ink.contrast(surface);

                    assert!(
                        contrast >= READABLE,
                        "{}: {ink} on {surface} is {contrast:.2}",
                        theme.name
                    );
                }
            }

            assert!(palette.accent_ink.contrast(palette.accent) >= READABLE);
        }
    }

    #[test]
    fn every_line_of_a_chart_is_seen_on_a_card() {
        for theme in BUILT_IN {
            for line in theme.palette.lines {
                let contrast = line.contrast(theme.palette.panel);

                assert!(contrast >= SEEN, "{}: {line} is {contrast:.2}", theme.name);
            }
        }
    }

    #[test]
    fn a_theme_from_before_charts_had_colours_still_loads() {
        let theme = default_theme();
        let written = toml::to_string(&theme).unwrap();
        let start = written.find("lines").unwrap();

        let older = Theme::from_toml(&written[..start]).unwrap();

        assert_eq!(older.palette.accent, theme.palette.accent);
        assert_eq!(older.palette.lines[0], theme.palette.heat);
        assert!(written.contains("lines"));
    }

    #[test]
    fn a_theme_written_as_toml_reads_back_the_same() {
        let theme = default_theme();
        let written = toml::to_string(&theme).unwrap();

        assert_eq!(Theme::from_toml(&written).unwrap(), theme);
    }

    #[test]
    fn a_colour_that_is_not_one_is_refused() {
        for text in ["4c9dff", "#4c9df", "#+c9dff", "#4c9dfff", ""] {
            assert!(text.parse::<Colour>().is_err(), "{text}");
        }
    }
}
