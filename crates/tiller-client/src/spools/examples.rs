use tiller_theme::Colour;

use super::{ShownSpool, SpoolCard, SpoolChoice, SpoolDeed};

fn spool(id: i64, title: &str, colours: &[u32], words: &str) -> ShownSpool {
    ShownSpool {
        id,
        number: format!("#{id}"),
        title: title.to_owned(),
        material: Some("PLA".to_owned()),
        location: Some("Shelf 2".to_owned()),
        colours: colours.iter().copied().map(Colour::hex).collect(),
        colour_words: (!words.is_empty()).then(|| words.to_owned()),
        left: Some("620.0 g left".to_owned()),
        share: Some(0.62),
    }
}

impl SpoolCard {
    pub fn examples() -> [Self; 3] {
        let chosen = Self {
            spool: Some(spool(3, "Prusament Galaxy Black", &[0x1b_1b1f], "black")),
            words: None,
            away: None,
            unreported: Some("1.20 m not reported yet".to_owned()),
            can_try_again: false,
            change_refused: None,
        };
        let away = Self {
            spool: Some(spool(
                12,
                "Polymaker Dual Silk",
                &[0xc0_392b, 0x29_6fd6],
                "red and blue",
            )),
            away: Some("Spoolman is away. This is what was known last."),
            unreported: None,
            change_refused: Some("Spoolman is away".to_owned()),
            ..chosen.clone()
        };
        let none = Self {
            spool: None,
            words: Some("No spool is chosen, so nothing is counted.".to_owned()),
            unreported: None,
            ..chosen.clone()
        };

        [chosen, away, none]
    }
}

impl SpoolChoice {
    pub fn examples() -> [Self; 3] {
        let choice = |spool: Option<ShownSpool>, is_active| Self {
            action: spool
                .as_ref()
                .map_or(SpoolDeed::TakeAway, |spool| SpoolDeed::Choose {
                    id: spool.id,
                    name: spool.title.clone(),
                })
                .into(),
            spool,
            is_active,
        };

        [
            choice(None, false),
            choice(
                Some(spool(3, "Prusament Galaxy Black", &[0x1b_1b1f], "black")),
                true,
            ),
            choice(Some(spool(7, "Spool #7", &[], "")), false),
        ]
    }
}
