use std::time::Duration;

use gpui::{Context, MouseDownEvent, MouseMoveEvent, Pixels, Point, ScrollEvent, Task, Window, px};
use tiller_client::{Editor, Thumb, pull_at_an_edge};

use super::{
    code::Code,
    painted::{Hit, ROW, length},
};

const A_MOVE: f64 = 4.0;
const FRAME: Duration = Duration::from_millis(16);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Grip {
    #[default]
    Nothing,

    Selecting {
        began: Point<Pixels>,
        now: Point<Pixels>,
        has_moved: bool,
    },

    Thumb {
        held_at: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chosen {
    Place,
    Word,
    Line,
}

impl Chosen {
    fn by(presses: usize) -> Self {
        match presses.saturating_sub(1) % 3 {
            0 => Self::Place,
            1 => Self::Word,
            _ => Self::Line,
        }
    }

    fn at(self, hit: Hit, selects: bool, editor: &mut Editor) {
        match self {
            Self::Place => editor.press_at(hit.row, hit.byte, selects),
            Self::Word => editor.select_the_word_at(hit.row, hit.byte),
            Self::Line => editor.select_the_line_at(hit.row),
        }
    }
}

fn held_at(thumb: Thumb, share: f64) -> f64 {
    let within = share - thumb.from;

    if (0.0..=thumb.length).contains(&within) {
        within
    } else {
        thumb.length / 2.0
    }
}

impl Code {
    fn hit(&self, at: Point<Pixels>) -> Option<Hit> {
        self.painted.as_ref()?.hit(at)
    }

    pub(super) fn press(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        window.prevent_default();

        let at = event.position;
        let Some(painted) = self.painted.clone() else {
            return;
        };

        if let Some(thumb) = painted.thumb.filter(|_| painted.is_on_the_track(at)) {
            let share = painted.share_of_the_track(at);

            self.grip = Grip::Thumb {
                held_at: held_at(thumb, share),
            };
            self.drag_the_thumb(at, cx);
            return;
        }

        let chosen = Chosen::by(event.click_count);
        let selects = event.modifiers.shift;

        if chosen == Chosen::Place {
            self.grip = Grip::Selecting {
                began: at,
                now: at,
                has_moved: false,
            };
        }

        if let Some(hit) = painted.hit(at) {
            self.write(window, cx, |editor| chosen.at(hit, selects, editor));
        }
    }

    pub(super) fn press_for_the_menu(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        window.prevent_default();

        let at = event.position;

        if let Some(hit) = self.hit(at) {
            self.write(window, cx, |editor| {
                editor.press_for_a_menu(hit.row, hit.byte);
            });
        }

        self.open_the_menu(at, window, cx);
    }

    pub(super) fn drag(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !event.dragging() {
            self.let_go(cx);
            return;
        }

        let at = event.position;

        match &mut self.grip {
            Grip::Nothing => {}
            Grip::Thumb { .. } => self.drag_the_thumb(at, cx),

            Grip::Selecting {
                began,
                now,
                has_moved,
            } => {
                *now = at;
                *has_moved |= (at - *began).magnitude() > A_MOVE;

                if *has_moved {
                    self.select_up_to(at, window, cx);
                    self.pull_along(window, cx);
                }
            }
        }
    }

    pub(super) fn let_go(&mut self, cx: &mut Context<Self>) {
        self.grip = Grip::Nothing;
        self.pulling = None;
        cx.notify();
    }

    fn drag_the_thumb(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Grip::Thumb { held_at } = self.grip else {
            return;
        };
        let Some(share) = self
            .painted
            .as_ref()
            .map(|painted| painted.share_of_the_track(at))
        else {
            return;
        };

        self.turn(cx, |editor| editor.drag_the_thumb_to(share - held_at));
        cx.notify();
    }

    fn select_up_to(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(hit) = self.hit(at) {
            self.write(window, cx, |editor| Chosen::Place.at(hit, true, editor));
        }
    }

    fn pull_along(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pulling.as_ref().is_some_and(|task| !task.is_ready()) {
            return;
        }

        self.pulling = Some(Self::pull_until_let_go(window, cx));
    }

    fn pull_until_let_go(window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let goes_on = this.update_in(cx, Self::pull_once);

                if !goes_on.unwrap_or_default() {
                    return;
                }

                cx.background_executor().timer(FRAME).await;
            }
        })
    }

    fn pull_once(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Grip::Selecting { now, .. } = self.grip else {
            return false;
        };
        let Some(bounds) = self.painted.as_ref().map(|painted| painted.bounds) else {
            return false;
        };

        let pull = |at: Pixels, from: Pixels, to: Pixels| {
            pull_at_an_edge(f64::from(at), f64::from(from), f64::from(to))
        };
        let down = pull(now.y, bounds.top(), bounds.bottom());
        let is_beside = now.x < bounds.left() || now.x > bounds.right();

        let across = if is_beside {
            pull(now.x, bounds.left(), bounds.right())
        } else {
            0.0
        };

        if down == 0.0 && across == 0.0 {
            return false;
        }

        self.turn(cx, |editor| editor.scroll_by(down / f64::from(ROW)));
        self.aside = (self.aside + length(across)).max(px(0.0));
        self.select_up_to(now, window, cx);
        true
    }

    pub(super) fn roll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let by = event.delta.pixel_delta(ROW);
        let is_turned_aside = event.modifiers.shift && by.x == px(0.0);

        let (across, down) = if is_turned_aside {
            (by.y, px(0.0))
        } else {
            (by.x, by.y)
        };

        cx.stop_propagation();
        self.aside = (self.aside - across).max(px(0.0));

        if down != px(0.0) {
            self.turn(cx, |editor| editor.scroll_by(-f64::from(down / ROW)));
        }

        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_press_takes_the_word_a_third_the_line_and_a_fourth_begins_anew() {
        let chosen = [1, 2, 3, 4].map(Chosen::by);

        assert_eq!(
            chosen,
            [Chosen::Place, Chosen::Word, Chosen::Line, Chosen::Place]
        );
    }

    #[test]
    fn a_thumb_is_held_where_it_was_taken_and_in_the_middle_when_the_track_was_pressed() {
        let thumb = Thumb {
            from: 0.5,
            length: 0.25,
        };

        assert!((held_at(thumb, 0.625) - 0.125).abs() < f64::EPSILON);
        assert!((held_at(thumb, 0.5) - 0.0).abs() < f64::EPSILON);
        assert!((held_at(thumb, 0.0) - 0.125).abs() < f64::EPSILON);
    }
}
