use gpui::Rgba;
use tiller_client::{OverviewRow, Phase, Tone, format};
use tiller_link::Address;
use tiller_tray::{Badge, EntryId, Face, Mark, MenuLine, Pigment};

use crate::ui::Skin;

const NAME: &str = "tiller";
const OPEN: &str = "Open tiller";
const QUIT: &str = "Quit";
const LINES_IN_THE_WORDS: usize = 5;
const LONGEST_NAME: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deed {
    Raise,
    Quit,
    Open(Address),
    Stop(Address),
}

#[derive(Default)]
pub struct Deeds(Vec<Deed>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Standing {
    Quiet,
    Printing(u8),
    Paused(u8),
    InTrouble,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub address: Address,
    pub name: String,
    pub state: String,
    pub standing: Standing,
    pub can_be_stopped: bool,
}

impl Deeds {
    pub fn named(&self, EntryId(entry): EntryId) -> Option<&Deed> {
        self.0.get(usize::from(entry).checked_sub(1)?)
    }

    fn entry_for(&mut self, deed: Deed) -> EntryId {
        let index = self
            .0
            .iter()
            .position(|known| *known == deed)
            .unwrap_or_else(|| {
                self.0.push(deed);
                self.0.len() - 1
            });

        EntryId(u16::try_from(index + 1).unwrap_or(u16::MAX))
    }
}

impl Line {
    pub fn of(address: Address, name: String, row: Option<OverviewRow>) -> Self {
        let Some(row) = row else {
            return Self {
                address,
                name,
                state: Phase::Offline.headline().to_owned(),
                standing: Standing::Quiet,
                can_be_stopped: false,
            };
        };
        let standing = match &row.job {
            Some(job) if job.tone == Tone::Warning => Standing::Paused(percent(job.progress)),
            Some(job) => Standing::Printing(percent(job.progress)),
            None if row.tone == Tone::Danger => Standing::InTrouble,
            None => Standing::Quiet,
        };

        Self {
            address,
            name,
            state: row.in_short(),
            standing,
            can_be_stopped: row.stop_refused.is_none(),
        }
    }

    fn words(&self) -> String {
        format!("{}: {}", self.short_name(), self.state)
    }

    fn short_name(&self) -> String {
        if self.name.chars().count() <= LONGEST_NAME {
            return self.name.clone();
        }

        let kept = self.name.chars().take(LONGEST_NAME - 1).collect::<String>();

        format!("{kept}…")
    }
}

pub fn face_of(lines: &[Line], deeds: &mut Deeds, skin: Skin) -> Face {
    let leading = lines
        .iter()
        .map(|line| line.standing)
        .max()
        .unwrap_or(Standing::Quiet);
    let printed = lines
        .iter()
        .filter_map(|line| line.standing.percent())
        .max();

    Face {
        badge: Badge {
            percent: printed,
            mark: leading.mark(),
            ground: pigment(skin.ground),
            ink: pigment(skin.text),
            arc: pigment(leading.colour(skin)),
        },
        headline: NAME.to_owned(),
        words: words_of(lines),
        beside: printed
            .map_or_default(|percent| format::whole_progress(f64::from(percent) / 100.0)),
        menu: menu_of(lines, deeds),
    }
}

impl Standing {
    fn percent(self) -> Option<u8> {
        match self {
            Self::Printing(percent) | Self::Paused(percent) => Some(percent),
            Self::Quiet | Self::InTrouble => None,
        }
    }

    fn mark(self) -> Mark {
        match self {
            Self::Quiet | Self::Printing(_) => Mark::Nozzle,
            Self::Paused(_) => Mark::Bars,
            Self::InTrouble => Mark::Alarm,
        }
    }

    fn colour(self, skin: Skin) -> Rgba {
        match self {
            Self::Quiet | Self::Printing(_) => skin.accent,
            Self::Paused(_) => skin.warning,
            Self::InTrouble => skin.danger,
        }
    }
}

fn words_of(lines: &[Line]) -> String {
    let shown = lines.iter().take(LINES_IN_THE_WORDS).map(Line::words);
    let others = lines.len().saturating_sub(LINES_IN_THE_WORDS);
    let more = (others > 0).then(|| format!("and {others} more"));

    shown.chain(more).collect::<Vec<_>>().join("\n")
}

fn menu_of(lines: &[Line], deeds: &mut Deeds) -> Vec<MenuLine> {
    let mut entry = |label: String, is_enabled: bool, deed: Deed| MenuLine::Entry {
        id: deeds.entry_for(deed),
        label,
        is_enabled,
    };
    let mut menu = Vec::with_capacity(lines.len() * 2 + 4);

    for line in lines {
        menu.push(entry(line.words(), true, Deed::Open(line.address.clone())));
    }

    if !lines.is_empty() {
        menu.push(MenuLine::Separator);
    }

    for line in lines {
        menu.push(entry(
            OverviewRow::stop(&line.short_name()),
            line.can_be_stopped,
            Deed::Stop(line.address.clone()),
        ));
    }

    if !lines.is_empty() {
        menu.push(MenuLine::Separator);
    }

    menu.push(entry(OPEN.to_owned(), true, Deed::Raise));
    menu.push(entry(QUIT.to_owned(), true, Deed::Quit));
    menu
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn percent(progress: f64) -> u8 {
    (progress * 100.0).floor().clamp(0.0, 100.0) as u8
}

fn pigment(colour: Rgba) -> Pigment {
    let [red, green, blue] = [colour.r, colour.g, colour.b].map(byte);

    Pigment { red, green, blue }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn byte(share: f32) -> u8 {
    (share * 255.0).round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(name: &str, standing: Standing, can_be_stopped: bool) -> Line {
        Line {
            address: format!("{name}.local:7125").parse().unwrap(),
            name: name.to_owned(),
            state: "State".to_owned(),
            standing,
            can_be_stopped,
        }
    }

    fn labels(menu: &[MenuLine]) -> Vec<(&str, bool)> {
        menu.iter()
            .map(|line| match line {
                MenuLine::Separator => ("-", false),

                MenuLine::Entry {
                    label, is_enabled, ..
                } => (&**label, *is_enabled),
            })
            .collect()
    }

    #[test]
    fn each_printer_is_named_with_its_state_and_has_a_stop_of_its_own() {
        let lines = [
            line("bench", Standing::Printing(12), true),
            line("shed", Standing::Quiet, false),
        ];

        let menu = menu_of(&lines, &mut Deeds::default());

        assert_eq!(
            labels(&menu),
            [
                ("bench: State", true),
                ("shed: State", true),
                ("-", false),
                ("Stop bench", true),
                ("Stop shed", false),
                ("-", false),
                ("Open tiller", true),
                ("Quit", true),
            ]
        );
    }

    #[test]
    fn a_menu_seen_before_a_printer_was_removed_still_names_what_it_named() {
        let both = [
            line("bench", Standing::Quiet, true),
            line("shed", Standing::Quiet, true),
        ];
        let mut deeds = Deeds::default();

        let before = menu_of(&both, &mut deeds);
        let after = menu_of(&both[1..], &mut deeds);

        let stop_in = |menu: &[MenuLine], wanted: &str| {
            menu.iter().find_map(|line| match line {
                MenuLine::Entry { id, label, .. } if label == wanted => Some(*id),
                _ => None,
            })
        };
        let bench = stop_in(&before, "Stop bench").unwrap();

        assert_eq!(stop_in(&after, "Stop bench"), None);
        assert_eq!(stop_in(&before, "Stop shed"), stop_in(&after, "Stop shed"));
        assert_eq!(
            deeds.named(bench),
            Some(&Deed::Stop(both[0].address.clone()))
        );
        assert_eq!(deeds.named(EntryId(0)), None);
        assert_eq!(deeds.named(EntryId(999)), None);
    }

    #[test]
    fn what_needs_a_person_leads_over_what_goes_well() {
        let leading = |standings: &[Standing]| standings.iter().copied().max().unwrap().mark();

        assert_eq!(
            leading(&[Standing::Printing(80), Standing::Paused(10)]),
            Mark::Bars
        );
        assert_eq!(
            leading(&[Standing::InTrouble, Standing::Paused(10)]),
            Mark::Alarm
        );
        assert_eq!(
            leading(&[Standing::Quiet, Standing::Printing(1)]),
            Mark::Nozzle
        );
    }

    #[test]
    fn many_printers_and_long_names_stay_short() {
        let lines = (0..8)
            .map(|index| line(&format!("{index}{}", "x".repeat(60)), Standing::Quiet, true))
            .collect::<Vec<_>>();

        let words = words_of(&lines);

        assert!(words.ends_with("\nand 3 more"));
        assert!(words.lines().all(|line| line.chars().count() <= 60));
    }
}
