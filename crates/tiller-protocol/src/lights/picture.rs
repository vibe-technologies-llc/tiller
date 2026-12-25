use std::collections::BTreeMap;

use super::{Look, Rgbw, Shows, StageLooks, StageNow, StripSettings};

pub const WHOLE_STRIP: &str = "";

const STEPS_OF_A_BAR: usize = 40;
const MOST_LEVELS_OF_ONE_LIGHT: usize = 10;
const CHASED_EVERY: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct ShownPart {
    pub name: Option<String>,
    pub first: usize,
    pub count: usize,
    pub is_reversed: bool,
    pub brightness: f64,
    pub look: Look,
    pub progress: f64,
}

pub fn picture_of(
    settings: &StripSettings,
    looks: &StageLooks,
    held: &BTreeMap<String, Look>,
    now: StageNow,
    leds: u32,
) -> Vec<ShownPart> {
    let whole = f64::from(settings.brightness) / 100.0;

    if settings.parts.is_empty() {
        return (leds > 0)
            .then(|| ShownPart {
                name: None,
                first: 0,
                count: leds as usize,
                is_reversed: settings.is_reversed,
                brightness: whole,
                look: held
                    .get(WHOLE_STRIP)
                    .copied()
                    .unwrap_or_else(|| looks.of(now.stage)),
                progress: now.progress,
            })
            .into_iter()
            .collect();
    }

    let mut shown = settings
        .parts
        .iter()
        .filter(|part| part.first <= leds)
        .map(|part| {
            let last = part.last.min(leds);

            ShownPart {
                name: Some(part.name.clone()),
                first: part.first as usize - 1,
                count: (last - part.first) as usize + 1,
                is_reversed: part.is_reversed != settings.is_reversed,
                brightness: whole * f64::from(part.brightness) / 100.0,
                look: held
                    .get(&part.name)
                    .copied()
                    .or(part.always)
                    .unwrap_or_else(|| part.looks.as_ref().unwrap_or(looks).of(now.stage)),
                progress: now.progress,
            }
        })
        .collect::<Vec<_>>();

    shown.sort_by_key(|part| part.first);

    shown
}

impl ShownPart {
    pub fn is_dark(&self) -> bool {
        let Look {
            shows,
            color,
            background,
        } = self.look;

        match shows {
            Shows::Dark => true,
            Shows::Rainbow => false,
            Shows::Still => color.is_dark(),

            Shows::Bar | Shows::Breathe | Shows::Blink | Shows::Chase => {
                color.is_dark() && background.is_dark()
            }
        }
    }

    pub fn pixels(&self) -> Vec<Rgbw> {
        let Look {
            shows,
            color,
            background,
        } = self.look;

        let mut pixels = match shows {
            Shows::Dark => vec![Rgbw::DARK; self.count],
            Shows::Still | Shows::Breathe | Shows::Blink => vec![color; self.count],
            Shows::Bar => bar(color, background, self.count, self.progress),

            Shows::Chase => (0..self.count)
                .map(|light| {
                    if light % CHASED_EVERY == 0 {
                        color
                    } else {
                        background
                    }
                })
                .collect(),

            Shows::Rainbow => rainbow(self.count),
        };

        if self.is_reversed {
            pixels.reverse();
        }

        for pixel in &mut pixels {
            *pixel = pixel.dimmed_to(self.brightness);
        }

        pixels
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn bar(color: Rgbw, background: Rgbw, count: usize, progress: f64) -> Vec<Rgbw> {
    let levels = (STEPS_OF_A_BAR / count.max(1)).clamp(1, MOST_LEVELS_OF_ONE_LIGHT);
    let steps = count * levels;
    let done = if progress.is_nan() {
        0
    } else {
        (progress.clamp(0.0, 1.0) * steps as f64 + 1e-9).floor() as usize
    };

    (0..count)
        .map(|light| {
            let lit = done.saturating_sub(light * levels).min(levels);

            background.towards(color, lit as f64 / levels as f64)
        })
        .collect()
}

#[allow(clippy::cast_precision_loss)]
fn rainbow(count: usize) -> Vec<Rgbw> {
    (0..count)
        .map(|light| Rgbw::of_hue(light as f64 / count as f64))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::{LightPart, Stage};

    const RED: Rgbw = Rgbw::rgb(255, 0, 0);
    const BLUE: Rgbw = Rgbw::rgb(0, 0, 255);
    const WHITE: Rgbw = Rgbw::rgb(255, 255, 255);

    fn at(stage: Stage, progress: f64) -> StageNow {
        StageNow { stage, progress }
    }

    fn looks() -> StageLooks {
        let bar = |color| Look {
            shows: Shows::Bar,
            color,
            background: Rgbw::DARK,
        };

        StageLooks {
            heating: bar(RED),
            printing: bar(BLUE),
            ..StageLooks::default()
        }
    }

    fn part(name: &str, first: u32, last: u32) -> LightPart {
        LightPart {
            name: name.to_owned(),
            first,
            last,
            is_reversed: false,
            brightness: 100,
            always: None,
            looks: None,
        }
    }

    fn strip_of(parts: Vec<LightPart>) -> StripSettings {
        StripSettings {
            is_used: true,
            parts,
            ..StripSettings::default()
        }
    }

    fn seen(settings: &StripSettings, now: StageNow, leds: u32) -> Vec<Vec<Rgbw>> {
        picture_of(settings, &looks(), &BTreeMap::new(), now, leds)
            .iter()
            .map(ShownPart::pixels)
            .collect()
    }

    fn whole(now: StageNow, leds: u32) -> Vec<Rgbw> {
        seen(&strip_of(vec![]), now, leds).concat()
    }

    #[test]
    fn heating_and_a_print_fill_the_strip_light_by_light() {
        assert_eq!(
            whole(at(Stage::Heating, 0.5), 4),
            [RED, RED, Rgbw::DARK, Rgbw::DARK]
        );
        assert_eq!(whole(at(Stage::Printing, 0.0), 2), [Rgbw::DARK; 2]);
        assert_eq!(whole(at(Stage::Printing, 1.0), 2), [BLUE; 2]);
        assert_eq!(
            whole(at(Stage::Printing, 0.375), 4),
            [BLUE, BLUE.dimmed_to(0.5), Rgbw::DARK, Rgbw::DARK]
        );
    }

    #[test]
    fn paused_failed_done_and_idle_look_as_they_were_chosen() {
        let defaults = StageLooks::default();

        assert_eq!(whole(at(Stage::Paused, 0.5), 2), [defaults.paused.color; 2]);
        assert_eq!(whole(at(Stage::Failed, 0.5), 2), [defaults.failed.color; 2]);
        assert_eq!(whole(at(Stage::Done, 1.0), 2), [defaults.done.color; 2]);
        assert_eq!(whole(at(Stage::Idle, 0.0), 2), [Rgbw::DARK; 2]);
    }

    #[test]
    fn a_strip_of_one_light_grows_brighter_and_one_of_none_shows_nothing() {
        assert_eq!(whole(at(Stage::Printing, 0.0), 1), [Rgbw::DARK]);
        assert_eq!(whole(at(Stage::Printing, 0.55), 1), [BLUE.dimmed_to(0.5)]);
        assert_eq!(whole(at(Stage::Printing, 1.0), 1), [BLUE]);
        assert_eq!(whole(at(Stage::Printing, 1.0), 0).len(), 0);
    }

    #[test]
    fn a_whole_print_changes_a_strip_only_so_often() {
        let settings = strip_of(vec![]);
        let looks = looks();
        let held = BTreeMap::new();

        for (leds, most) in [(1, 10), (3, 30), (8, 40), (60, 60), (166, 166)] {
            let mut changes = 0usize;
            let mut previous = None;

            for step in 0..=10_000 {
                let shown = picture_of(
                    &settings,
                    &looks,
                    &held,
                    at(Stage::Printing, f64::from(step) / 10_000.0),
                    leds,
                )
                .into_iter()
                .next()
                .unwrap()
                .pixels();

                if previous.as_ref() != Some(&shown) {
                    if previous.is_some() {
                        changes += 1;
                    }

                    previous = Some(shown);
                }
            }

            assert_eq!(changes, most, "{leds}");
        }
    }

    #[test]
    fn one_part_is_white_while_another_shows_the_print() {
        let mut chamber = part("chamber", 3, 4);
        let mut nozzle = part("nozzle", 5, 5);

        chamber.always = Some(Look::in_one_colour(Shows::Still, WHITE));
        nozzle.looks = Some(StageLooks {
            printing: Look::in_one_colour(Shows::Still, RED),
            ..StageLooks::default()
        });

        let strip = strip_of(vec![chamber, part("logo", 1, 1), nozzle]);

        assert_eq!(
            seen(&strip, at(Stage::Printing, 0.5), 5),
            [vec![BLUE.dimmed_to(0.5)], vec![WHITE; 2], vec![RED]]
        );
        assert_eq!(
            seen(&strip, at(Stage::Idle, 0.0), 5),
            [vec![Rgbw::DARK], vec![WHITE; 2], vec![Rgbw::DARK]]
        );
    }

    #[test]
    fn a_part_beyond_the_end_is_cut_short_or_left_out() {
        let strip = strip_of(vec![part("chamber", 1, 4), part("logo", 5, 6)]);
        let done = at(Stage::Printing, 1.0);

        assert_eq!(seen(&strip, done, 3), [vec![BLUE; 3]]);
        assert_eq!(seen(&strip, done, 5), [vec![BLUE; 4], vec![BLUE]]);
    }

    #[test]
    fn a_strip_put_in_the_other_way_round_fills_from_its_other_end() {
        let mut strip = strip_of(vec![part("chamber", 1, 2)]);
        let half = at(Stage::Printing, 0.5);

        strip.is_reversed = true;

        assert_eq!(seen(&strip, half, 2), [vec![Rgbw::DARK, BLUE]]);

        strip.parts[0].is_reversed = true;

        assert_eq!(seen(&strip, half, 2), [vec![BLUE, Rgbw::DARK]]);
    }

    #[test]
    fn what_a_person_chose_for_a_part_comes_before_everything_else() {
        let mut strip = strip_of(vec![part("logo", 1, 1), part("chamber", 2, 2)]);
        let held = BTreeMap::from([("chamber".to_owned(), Look::in_one_colour(Shows::Still, RED))]);

        strip.parts[1].always = Some(Look::in_one_colour(Shows::Still, WHITE));

        let shown = picture_of(&strip, &looks(), &held, at(Stage::Printing, 1.0), 2);

        assert_eq!(shown[0].pixels(), [BLUE]);
        assert_eq!(shown[1].pixels(), [RED]);
    }

    #[test]
    fn brightness_of_the_strip_and_of_the_part_go_together() {
        let mut strip = strip_of(vec![part("logo", 1, 1)]);

        strip.brightness = 50;
        strip.parts[0].brightness = 50;

        assert_eq!(
            seen(&strip, at(Stage::Printing, 1.0), 1),
            [vec![BLUE.dimmed_to(0.25)]]
        );
    }
}
