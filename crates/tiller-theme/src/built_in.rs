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
        ground: Colour::hex(0x000a_0a0a),
        panel: Colour::hex(0x0016_1616),
        raised: Colour::hex(0x0020_2020),
        hover: Colour::hex(0x002a_2a2a),
        border: Colour::hex(0x002a_2a2a),
        text: Colour::hex(0x00ed_eded),
        muted: Colour::hex(0x00a3_a3a3),
        accent: Colour::hex(0x004c_9dff),
        accent_ink: Colour::hex(0x000a_0a0a),
        good: Colour::hex(0x004f_c79a),
        warning: Colour::hex(0x00e5_b454),
        danger: Colour::hex(0x00ff_6b70),
        heat: Colour::hex(0x00ff_8a5c),
        cool: Colour::hex(0x0058_c7e8),
        low: Colour::hex(0x00b7_9bff),
        level: Colour::hex(0x007d_7d7d),
        high: Colour::hex(0x00ff_ab3d),
        movement: Colour::hex(0x00ad_eca3),
        extrusion: Colour::hex(0x00c2_8096),
        macros: Colour::hex(0x00b2_7aee),
        numbers: Colour::hex(0x00e5_cb44),
        texts: Colour::hex(0x006b_ba7b),
        marks: Colour::hex(0x0067_e6c8),
        templates: Colour::hex(0x00e3_74d1),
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
        panel: Colour::hex(0x000f_0f0f),
        raised: Colour::hex(0x0017_1717),
        hover: Colour::hex(0x001e_1e1e),
        border: Colour::hex(0x0024_2424),
        text: Colour::hex(0x00f0_f0f0),
        muted: Colour::hex(0x0099_9999),
        accent: Colour::hex(0x003d_8bfd),
        accent_ink: Colour::hex(0x0000_0000),
        good: Colour::hex(0x0045_c08f),
        warning: Colour::hex(0x00e0_ad4a),
        danger: Colour::hex(0x00fa_6269),
        heat: Colour::hex(0x00ff_8351),
        cool: Colour::hex(0x004c_bfe2),
        low: Colour::hex(0x00b0_93ff),
        level: Colour::hex(0x0076_7676),
        high: Colour::hex(0x00f9_a335),
        movement: Colour::hex(0x00ab_f09a),
        extrusion: Colour::hex(0x00bd_7388),
        macros: Colour::hex(0x009f_69eb),
        numbers: Colour::hex(0x00e3_c22d),
        texts: Colour::hex(0x0054_c158),
        marks: Colour::hex(0x0062_e2c4),
        templates: Colour::hex(0x00e6_68d5),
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
        low: Colour::hex(0x00cc_b4ff),
        level: Colour::hex(0x0084_959c),
        high: Colour::hex(0x00ff_b65c),
        movement: Colour::hex(0x0090_c73d),
        extrusion: Colour::hex(0x00d7_9cac),
        macros: Colour::hex(0x00bc_a0f2),
        numbers: Colour::hex(0x00e3_c921),
        texts: Colour::hex(0x0096_e78b),
        marks: Colour::hex(0x0063_e4c5),
        templates: Colour::hex(0x00ce_9fd3),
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
        ground: Colour::hex(0x00e9_eef5),
        panel: Colour::hex(0x00ff_ffff),
        raised: Colour::hex(0x00ed_f2f8),
        hover: Colour::hex(0x00df_e7f1),
        border: Colour::hex(0x00d3_dce8),
        text: Colour::hex(0x0014_2030),
        muted: Colour::hex(0x004d_5f75),
        accent: Colour::hex(0x001b_62c4),
        accent_ink: Colour::hex(0x00ff_ffff),
        good: Colour::hex(0x0014_704d),
        warning: Colour::hex(0x0086_5a05),
        danger: Colour::hex(0x00b8_2633),
        heat: Colour::hex(0x00a9_4312),
        cool: Colour::hex(0x000c_6a86),
        low: Colour::hex(0x00a4_8ade),
        level: Colour::hex(0x00d3_dbe5),
        high: Colour::hex(0x00e3_9234),
        movement: Colour::hex(0x0036_461c),
        extrusion: Colour::hex(0x0088_1761),
        macros: Colour::hex(0x0070_0acc),
        numbers: Colour::hex(0x0030_260e),
        texts: Colour::hex(0x0020_7403),
        marks: Colour::hex(0x0005_4234),
        templates: Colour::hex(0x007a_0696),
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
    use crate::{HEIGHTS, ThemeError, Token};

    const SIGHTS: [(&str, [[f64; 3]; 3]); 4] = [
        (
            "full sight",
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        ),
        (
            "without red",
            [
                [0.152_286, 1.052_583, -0.204_868],
                [0.114_503, 0.786_281, 0.099_216],
                [-0.003_882, -0.048_116, 1.051_998],
            ],
        ),
        (
            "without green",
            [
                [0.367_322, 0.860_646, -0.227_968],
                [0.280_085, 0.672_501, 0.047_413],
                [-0.011_820, 0.042_940, 0.968_881],
            ],
        ),
        (
            "without blue",
            [
                [1.255_528, -0.076_749, -0.178_779],
                [-0.078_411, 0.930_809, 0.147_602],
                [0.004_733, 0.691_367, 0.303_900],
            ],
        ),
    ];

    #[test]
    fn every_ink_reads_on_every_surface_it_is_drawn_on() {
        for theme in BUILT_IN {
            assert_eq!(theme.palette.faint(), [], "{}", theme.name);
        }
    }

    #[test]
    fn nothing_but_the_colours_that_mean_something_tints_a_black_theme() {
        for theme in [&GLACIER, &MIDNIGHT] {
            let palette = &theme.palette;
            let plain = [
                palette.ground,
                palette.panel,
                palette.raised,
                palette.hover,
                palette.border,
                palette.text,
                palette.muted,
                palette.accent_ink,
            ];

            for colour in plain {
                let written = colour.to_string();
                let [red, green, blue] = [1..3, 3..5, 5..7].map(|channel| &written[channel]);

                assert!(red == green && green == blue, "{}: {colour}", theme.name);
            }
        }
    }

    #[test]
    fn a_number_reads_on_every_height_of_a_bed() {
        for theme in BUILT_IN {
            assert!(theme.palette.reads_on_every_height(), "{}", theme.name);
        }
    }

    #[test]
    fn low_level_and_high_are_told_apart_also_when_colour_blind() {
        for theme in BUILT_IN {
            let Palette {
                low, level, high, ..
            } = theme.palette;

            for (one, other, least) in [(low, high, 30.0), (low, level, 20.0), (level, high, 20.0)]
            {
                for (sight, matrix) in SIGHTS {
                    let distance = distance(seen(one, matrix), seen(other, matrix));

                    assert!(
                        distance >= least,
                        "{}, {sight}: {one} and {other} are {distance:.1} apart",
                        theme.name
                    );
                }
            }
        }
    }

    #[test]
    fn what_stands_side_by_side_in_code_is_told_apart_also_when_colour_blind() {
        const NAMES: [Token; 6] = [
            Token::Movement,
            Token::Extrusion,
            Token::Macros,
            Token::Heat,
            Token::Cool,
            Token::Text,
        ];
        const VALUES: [Token; 4] = [Token::Numbers, Token::Texts, Token::Templates, Token::Text];
        const COMMENTS: [Token; 2] = [Token::Marks, Token::Muted];

        for theme in BUILT_IN {
            for beside_each_other in [&NAMES[..], &VALUES, &COMMENTS] {
                for (index, one) in beside_each_other.iter().enumerate() {
                    for other in &beside_each_other[..index] {
                        for (sight, matrix) in SIGHTS {
                            let [first, second] = [one, other]
                                .map(|token| seen(theme.palette.colour(*token), matrix));

                            let distance = distance(first, second);

                            assert!(
                                distance >= 14.0,
                                "{}, {sight}: {one:?} and {other:?} are {distance:.1} apart",
                                theme.name
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn nothing_in_code_looks_like_what_can_be_pressed() {
        for theme in BUILT_IN {
            for token in [
                Token::Movement,
                Token::Extrusion,
                Token::Macros,
                Token::Numbers,
                Token::Texts,
                Token::Marks,
                Token::Templates,
            ] {
                let [ink, accent] = [token, Token::Accent]
                    .map(|token| seen(theme.palette.colour(token), SIGHTS[0].1));

                assert!(distance(ink, accent) >= 25.0, "{}, {token:?}", theme.name);
            }
        }
    }

    #[test]
    fn a_theme_from_before_there_was_an_editor_gets_colours_for_code_that_read() {
        const FOR_CODE: [&str; 7] = [
            "movement =",
            "extrusion =",
            "macros =",
            "numbers =",
            "texts =",
            "marks =",
            "templates =",
        ];

        for theme in BUILT_IN {
            let written = theme.theme().to_toml().unwrap();
            let is_for_code = |line: &&str| FOR_CODE.iter().any(|token| line.starts_with(token));

            let older: Vec<&str> = written.lines().filter(|line| !is_for_code(line)).collect();

            let older = Theme::from_toml(&older.join("\n")).unwrap();

            assert_eq!(written.lines().filter(is_for_code).count(), FOR_CODE.len());
            assert_eq!(older.palette.movement, theme.palette.good);
            assert_eq!(older.palette.faint(), [], "{}", theme.name);
        }
    }

    fn linear(colour: Colour) -> [f64; 3] {
        [colour.red, colour.green, colour.blue].map(|channel| {
            let share = f64::from(channel) / 255.0;

            if share <= 0.040_45 {
                share / 12.92
            } else {
                ((share + 0.055) / 1.055).powf(2.4)
            }
        })
    }

    fn times(matrix: [[f64; 3]; 3], vector: [f64; 3]) -> [f64; 3] {
        matrix.map(|row| {
            row.iter()
                .zip(vector)
                .map(|(factor, value)| factor * value)
                .sum()
        })
    }

    fn seen(colour: Colour, sight: [[f64; 3]; 3]) -> [f64; 3] {
        let to_xyz = [
            [0.4124, 0.3576, 0.1805],
            [0.2126, 0.7152, 0.0722],
            [0.0193, 0.1192, 0.9505],
        ];
        let white = [0.9505, 1.0, 1.089];
        let light = times(sight, linear(colour)).map(|channel| channel.clamp(0.0, 1.0));

        let xyz = times(to_xyz, light);
        let [x, y, z] = std::array::from_fn(|axis| (xyz[axis] / white[axis]).cbrt());

        [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
    }

    fn distance(one: [f64; 3], other: [f64; 3]) -> f64 {
        one.iter()
            .zip(other)
            .map(|(one, other)| (one - other).powi(2))
            .sum::<f64>()
            .sqrt()
    }

    #[test]
    fn a_theme_from_before_beds_had_heights_gets_them_from_its_heat_and_its_cold() {
        let theme = default_theme();
        let written = theme.to_toml().unwrap();
        let is_a_height = |line: &&str| {
            ["low =", "level =", "high ="]
                .iter()
                .any(|token| line.starts_with(token))
        };

        let older: Vec<&str> = written.lines().filter(|line| !is_a_height(line)).collect();

        let older = Theme::from_toml(&older.join("\n")).unwrap();

        assert_eq!(written.lines().filter(is_a_height).count(), 3);
        assert_eq!(older.palette.low, theme.palette.cool);
        assert_eq!(older.palette.level, theme.palette.muted);
        assert_eq!(older.palette.high, theme.palette.heat);
        assert_eq!(older.palette.heights()[0], older.palette.low);
        assert_eq!(older.palette.heights()[HEIGHTS / 2], older.palette.level);
        assert_eq!(older.palette.heights()[HEIGHTS - 1], older.palette.high);
    }

    #[test]
    fn a_theme_from_before_charts_had_colours_still_loads() {
        let theme = default_theme();
        let written = theme.to_toml().unwrap();
        let start = written.find("lines").unwrap();

        let older = Theme::from_toml(&written[..start]).unwrap();

        assert_eq!(older.palette.accent, theme.palette.accent);
        assert_eq!(older.palette.lines[0], theme.palette.heat);
        assert!(written.contains("lines"));
    }

    #[test]
    fn a_theme_written_as_toml_reads_back_the_same() {
        let theme = default_theme();
        let written = theme.to_toml().unwrap();

        assert_eq!(Theme::from_toml(&written).unwrap(), theme);
    }

    #[test]
    fn a_file_too_large_to_be_a_theme_is_not_even_read() {
        let written = default_theme().to_toml().unwrap();
        let padded = format!("{written}{}", "\n".repeat(Theme::LARGEST_FILE));

        assert!(matches!(
            Theme::from_toml(&padded),
            Err(ThemeError::TooLarge { .. })
        ));
    }

    #[test]
    fn a_theme_whose_file_could_not_be_read_again_is_not_written() {
        let theme = Theme {
            name: "\u{1}".repeat(Theme::LARGEST_FILE / 2),
            ..default_theme()
        };

        assert!(matches!(theme.to_toml(), Err(ThemeError::TooLarge { .. })));
    }

    #[test]
    fn a_colour_that_is_not_one_is_refused() {
        for text in ["4c9dff", "#4c9df", "#+c9dff", "#4c9dfff", ""] {
            assert!(text.parse::<Colour>().is_err(), "{text}");
        }
    }

    #[test]
    fn what_is_chosen_is_lifted_to_the_lighter_of_panel_and_hover_and_reads() {
        for built_in in BUILT_IN {
            let palette = built_in.theme().palette;

            let lifted = palette.lifted();

            let expected = if built_in.theme().scheme == crate::Scheme::Light {
                palette.panel
            } else {
                palette.hover
            };

            assert_eq!(lifted, expected, "{}", built_in.theme().name);
            assert!(
                palette.text.contrast(lifted) >= 4.5,
                "{}",
                built_in.theme().name
            );

            let css = built_in.theme().css_variables();

            assert!(css.contains(&format!("--lifted:{lifted};")));
            assert!(css.contains("--shadow:0 10px 15px -3px"));
        }
    }

    #[test]
    fn what_is_held_down_differs_from_what_is_pointed_at_and_reads() {
        for built_in in BUILT_IN {
            let palette = built_in.theme().palette;
            let css = built_in.theme().css_variables();

            let (pressed, accent) = (palette.pressed(), palette.accent_pressed());

            for (held, resting, ink) in [
                (pressed, palette.hover, palette.text),
                (accent, palette.accent, palette.accent_ink),
            ] {
                assert!(held.contrast(resting) >= 1.15, "{}", built_in.name);
                assert!(ink.contrast(held) >= 4.5, "{}", built_in.name);
            }

            assert!(css.contains(&format!("--pressed:{pressed};")));
            assert!(css.contains(&format!("--accent-pressed:{accent};")));
        }
    }
}
