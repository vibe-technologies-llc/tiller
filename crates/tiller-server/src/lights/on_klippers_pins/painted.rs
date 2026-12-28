use tiller_protocol::lights::{Rgbw, ShownPart, Stage};

use super::script::{Change, changes_between};
use crate::lights::state::Wanted;

#[derive(Clone, Debug)]
pub struct Seen {
    pub pixels: Vec<Rgbw>,
    pub has_white: bool,
    pub wanted: Wanted,
    pub stage: Option<Stage>,
    pub is_settled: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Painted {
    pub stage: Option<Stage>,
    lit: Option<Vec<Rgbw>>,
    ours: Vec<bool>,
    before_the_preview: Option<Vec<Rgbw>>,
}

impl Painted {
    pub fn was_painted_over_by(&self, shown: &[Rgbw]) -> bool {
        self.lit.as_ref().is_some_and(|lit| {
            lit.iter()
                .zip(&self.ours)
                .zip(shown)
                .any(|((lit, is_ours), shown)| *is_ours && lit != shown)
        })
    }

    pub fn changes_to(&mut self, seen: &Seen) -> Vec<Change> {
        self.follow_what_is_not_ours(seen);
        self.remember_what_a_preview_covers(seen);

        let target = self.target(seen);

        changes_between(self.lit.as_deref().unwrap_or(&seen.pixels), &target)
    }

    pub fn take(&mut self, changes: &[Change]) {
        let Some(lit) = &mut self.lit else {
            return;
        };

        self.ours.resize(lit.len(), false);

        for change in changes {
            match *change {
                Change::Every(colour) => {
                    lit.fill(colour);
                    self.ours.fill(true);
                }

                Change::One { light, colour } => {
                    if let Some(shown) = lit.get_mut(light) {
                        *shown = colour;
                        self.ours[light] = true;
                    }
                }
            }
        }
    }

    pub fn is_as_wanted(&mut self, seen: &Seen) {
        match &seen.wanted {
            Wanted::Shown { parts, .. } => {
                self.ours = colours_of(parts, seen)
                    .iter()
                    .map(Option::is_some)
                    .collect();
                self.stage = seen.stage;
            }

            Wanted::NotOurs | Wanted::LeftAlone => {
                self.ours.clear();
                self.stage = None;
                self.before_the_preview = None;

                if seen.is_settled {
                    self.lit = None;
                }
            }
        }
    }

    fn remember_what_a_preview_covers(&mut self, seen: &Seen) {
        match &seen.wanted {
            Wanted::Shown {
                is_preview: true, ..
            } => {
                if self.before_the_preview.is_none() && !self.ours.iter().any(|is_ours| *is_ours) {
                    self.before_the_preview =
                        Some(self.lit.clone().unwrap_or_else(|| seen.pixels.clone()));
                }
            }

            Wanted::Shown { .. } => self.before_the_preview = None,
            Wanted::NotOurs | Wanted::LeftAlone => {}
        }
    }

    fn follow_what_is_not_ours(&mut self, seen: &Seen) {
        let lit = self.lit.get_or_insert_with(|| seen.pixels.clone());

        lit.resize(seen.pixels.len(), Rgbw::DARK);
        self.ours.resize(seen.pixels.len(), false);

        if !seen.is_settled {
            return;
        }

        for ((lit, is_ours), shown) in lit.iter_mut().zip(&self.ours).zip(&seen.pixels) {
            if !is_ours {
                *lit = *shown;
            }
        }
    }

    fn target(&self, seen: &Seen) -> Vec<Option<Rgbw>> {
        let given_back = |light: usize| {
            let before = self
                .before_the_preview
                .as_ref()
                .and_then(|before| before.get(light).copied());

            self.ours[light].then(|| before.unwrap_or(Rgbw::DARK))
        };

        match &seen.wanted {
            Wanted::Shown { parts, .. } => colours_of(parts, seen)
                .into_iter()
                .enumerate()
                .map(|(light, colour)| colour.or_else(|| given_back(light)))
                .collect(),

            Wanted::LeftAlone if self.before_the_preview.is_none() => {
                vec![None; seen.pixels.len()]
            }

            Wanted::NotOurs | Wanted::LeftAlone => (0..seen.pixels.len()).map(given_back).collect(),
        }
    }
}

fn colours_of(parts: &[ShownPart], seen: &Seen) -> Vec<Option<Rgbw>> {
    let mut colours = vec![None; seen.pixels.len()];

    for part in parts {
        for (light, colour) in part.pixels().into_iter().enumerate() {
            if let Some(shown) = colours.get_mut(part.first + light) {
                *shown = Some(if seen.has_white {
                    colour
                } else {
                    colour.on_a_strip_without_white()
                });
            }
        }
    }

    colours
}

#[cfg(test)]
mod tests {
    use tiller_protocol::lights::{Look, Shows};

    use super::*;

    const RED: Rgbw = Rgbw::rgb(255, 0, 0);
    const BLUE: Rgbw = Rgbw::rgb(0, 0, 255);

    fn part(first: usize, count: usize, colour: Rgbw) -> ShownPart {
        ShownPart {
            name: None,
            first,
            count,
            is_reversed: false,
            brightness: 1.0,
            look: Look::in_one_colour(Shows::Still, colour),
            progress: 0.0,
        }
    }

    fn seen(pixels: &[Rgbw], wanted: Wanted) -> Seen {
        Seen {
            pixels: pixels.to_vec(),
            has_white: false,
            wanted,
            stage: Some(Stage::Printing),
            is_settled: true,
        }
    }

    fn shown(parts: Vec<ShownPart>, is_preview: bool) -> Wanted {
        Wanted::Shown { parts, is_preview }
    }

    fn paint(painted: &mut Painted, pixels: &mut [Rgbw], wanted: &Wanted) {
        let now = seen(pixels, wanted.clone());
        let changes = painted.changes_to(&now);

        painted.take(&changes);

        for change in changes {
            match change {
                Change::Every(colour) => pixels.fill(colour),
                Change::One { light, colour } => pixels[light] = colour,
            }
        }

        let now = seen(pixels, wanted.clone());

        assert_eq!(painted.changes_to(&now), []);

        painted.is_as_wanted(&now);
    }

    #[test]
    fn a_light_that_belongs_to_no_part_any_more_goes_dark_and_others_are_left_alone() {
        let mut painted = Painted::default();
        let mut pixels = vec![RED; 4];

        paint(
            &mut painted,
            &mut pixels,
            &shown(vec![part(0, 3, BLUE)], false),
        );

        assert_eq!(pixels, [BLUE, BLUE, BLUE, RED]);

        paint(
            &mut painted,
            &mut pixels,
            &shown(vec![part(0, 1, BLUE)], false),
        );

        assert_eq!(pixels, [BLUE, Rgbw::DARK, Rgbw::DARK, RED]);

        paint(&mut painted, &mut pixels, &Wanted::NotOurs);

        assert_eq!(pixels, [Rgbw::DARK, Rgbw::DARK, Rgbw::DARK, RED]);
    }

    #[test]
    fn a_strip_that_was_never_ours_gets_no_colour() {
        let mut painted = Painted::default();
        let mut pixels = vec![RED; 2];

        paint(&mut painted, &mut pixels, &Wanted::NotOurs);
        paint(&mut painted, &mut pixels, &Wanted::LeftAlone);

        assert_eq!(pixels, [RED; 2]);
    }

    #[test]
    fn a_preview_gives_back_what_was_there_before_it() {
        for afterwards in [Wanted::NotOurs, Wanted::LeftAlone] {
            let mut painted = Painted::default();
            let mut pixels = vec![RED, BLUE, RED];

            paint(
                &mut painted,
                &mut pixels,
                &shown(vec![part(0, 3, BLUE)], true),
            );

            assert_eq!(pixels, [BLUE; 3]);

            paint(
                &mut painted,
                &mut pixels,
                &shown(vec![part(0, 1, BLUE)], true),
            );

            assert_eq!(pixels, [BLUE, BLUE, RED]);

            paint(&mut painted, &mut pixels, &afterwards);

            assert_eq!(pixels, [RED, BLUE, RED]);
        }
    }

    #[test]
    fn a_colour_set_by_somebody_else_is_noticed_only_where_it_covers_ours() {
        let mut painted = Painted::default();
        let mut pixels = vec![RED; 3];

        paint(
            &mut painted,
            &mut pixels,
            &shown(vec![part(0, 2, BLUE)], false),
        );

        assert!(!painted.was_painted_over_by(&[BLUE, BLUE, BLUE]));
        assert!(painted.was_painted_over_by(&[BLUE, RED, RED]));
    }

    #[test]
    fn a_preview_begun_again_before_klipper_settles_uses_what_was_sent() {
        let green = Rgbw::rgb(0, 255, 0);
        let mut painted = Painted::default();
        let mut pins = vec![BLUE; 3];
        let preview_one = shown(vec![part(0, 3, green)], true);
        let preview_two = shown(vec![part(0, 3, RED)], true);

        paint(&mut painted, &mut pins, &preview_one);

        assert_eq!(pins, [green; 3]);

        let lagging = [green; 3];
        let end = Seen {
            is_settled: false,
            ..seen(&lagging, Wanted::NotOurs)
        };
        let restore = painted.changes_to(&end);

        painted.take(&restore);

        for change in restore {
            match change {
                Change::Every(colour) => pins.fill(colour),
                Change::One { light, colour } => pins[light] = colour,
            }
        }

        assert_eq!(pins, [BLUE; 3]);
        assert_eq!(painted.changes_to(&end), []);

        painted.is_as_wanted(&end);

        let same_again = Seen {
            is_settled: false,
            ..seen(&lagging, preview_one)
        };
        let changes = painted.changes_to(&same_again);

        assert_eq!(changes, [Change::Every(green)]);

        painted.take(&changes);
        painted.is_as_wanted(&same_again);

        assert!(!painted.was_painted_over_by(&[green; 3]));

        let end_again = Seen {
            is_settled: false,
            ..seen(&lagging, Wanted::NotOurs)
        };
        let restore_again = painted.changes_to(&end_again);

        assert_eq!(restore_again, [Change::Every(BLUE)]);

        painted.take(&restore_again);
        painted.is_as_wanted(&end_again);

        let other = Seen {
            is_settled: false,
            ..seen(&lagging, preview_two)
        };
        let other_changes = painted.changes_to(&other);

        assert_eq!(other_changes, [Change::Every(RED)]);

        painted.take(&other_changes);
        painted.is_as_wanted(&other);

        let end_other = Seen {
            is_settled: false,
            ..seen(&lagging, Wanted::NotOurs)
        };

        assert_eq!(painted.changes_to(&end_other), [Change::Every(BLUE)]);
    }
}
