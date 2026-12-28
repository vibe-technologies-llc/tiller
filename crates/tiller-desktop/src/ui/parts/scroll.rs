use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    App, Bounds, Context, DispatchPhase, ElementId, Empty, Entity, Hitbox, HitboxBehavior,
    IntoElement, ListState, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    RenderOnce, ScrollHandle, Task, Window, canvas, fill, point, prelude::*, px, size,
};

use crate::{preferences::Scrollbars, ui::skin::Skin};

const WIDTH: Pixels = px(10.0);
const THUMB: Pixels = px(6.0);
const SHORTEST: Pixels = px(24.0);
const GAP: Pixels = px(2.0);
const STAYS_IN_SIGHT: Duration = Duration::from_millis(1200);

#[derive(IntoElement)]
pub struct Scrollbar {
    id: ElementId,
    paper: Paper,
}

#[derive(Clone)]
pub enum Paper {
    Whole(ScrollHandle),
    Rows(ListState),
}

impl From<&ScrollHandle> for Paper {
    fn from(handle: &ScrollHandle) -> Self {
        Self::Whole(handle.clone())
    }
}

impl From<&ListState> for Paper {
    fn from(rows: &ListState) -> Self {
        Self::Rows(rows.clone())
    }
}

impl Paper {
    fn visible(&self) -> Pixels {
        match self {
            Self::Whole(handle) => handle.bounds().size.height,
            Self::Rows(rows) => rows.viewport_bounds().size.height,
        }
    }

    fn travel(&self) -> Pixels {
        match self {
            Self::Whole(handle) => handle.max_offset().y,
            Self::Rows(rows) => rows.max_offset_for_scrollbar().y,
        }
    }

    fn travelled(&self) -> Pixels {
        match self {
            Self::Whole(handle) => -handle.offset().y,
            Self::Rows(rows) => -rows.scroll_px_offset_for_scrollbar().y,
        }
    }

    fn travel_to(&self, travelled: Pixels) {
        match self {
            Self::Whole(handle) => handle.set_offset(point(handle.offset().x, -travelled)),
            Self::Rows(rows) => rows.set_offset_from_scrollbar(point(px(0.0), -travelled)),
        }
    }

    fn grabbed(&self) {
        if let Self::Rows(rows) = self {
            rows.scrollbar_drag_started();
        }
    }

    fn let_go(&self) {
        if let Self::Rows(rows) = self {
            rows.scrollbar_drag_ended();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Thumb {
    top: Pixels,
    height: Pixels,
}

impl Thumb {
    fn of(track: Pixels, visible: Pixels, travel: Pixels, travelled: Pixels) -> Option<Self> {
        if travel < px(1.0) || track <= SHORTEST || visible <= px(0.0) {
            return None;
        }

        let height = (track * (visible / (visible + travel))).max(SHORTEST);
        let share = (travelled / travel).clamp(0.0, 1.0);

        Some(Self {
            top: (track - height) * share,
            height,
        })
    }

    fn travelled_at(self, top: Pixels, track: Pixels, travel: Pixels) -> Pixels {
        travel * (top / (track - self.height)).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Reading {
    travelled: Pixels,
    travel: Pixels,
}

impl Reading {
    fn of(paper: &Paper) -> Self {
        Self {
            travelled: paper.travelled(),
            travel: paper.travel(),
        }
    }

    fn is_at_the_end(self) -> bool {
        self.travel - self.travelled < px(1.0)
    }

    fn was_scrolled_since(self, before: Self) -> bool {
        let only_grew = self.is_at_the_end() && before.is_at_the_end();

        self.travelled != before.travelled && !only_grew
    }
}

#[derive(Default)]
struct Bar {
    grabbed: Rc<Cell<Option<Pixels>>>,
    last: Option<Reading>,
    is_reached: bool,
    is_in_sight: bool,
    hiding: Option<Task<()>>,
}

impl Bar {
    fn read(&mut self, reading: Reading, is_reached: bool, cx: &mut Context<Self>) {
        let was_scrolled = self
            .last
            .replace(reading)
            .is_some_and(|before| reading.was_scrolled_since(before));

        self.is_reached = is_reached;

        if is_reached {
            self.is_in_sight = true;
            self.hiding = None;
        } else if was_scrolled || (self.is_in_sight && self.hiding.is_none()) {
            self.is_in_sight = true;
            self.hiding = Some(Self::hide_after_a_while(cx));
        }
    }

    fn hide_after_a_while(cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |bar, cx| {
            cx.background_executor().timer(STAYS_IN_SIGHT).await;

            let _the_bar_may_be_gone = bar.update(cx, |bar, cx| {
                bar.is_in_sight = false;
                cx.notify();
            });
        })
    }
}

impl Scrollbar {
    pub fn new(id: impl Into<ElementId>, paper: impl Into<Paper>) -> Self {
        Self {
            id: id.into(),
            paper: paper.into(),
        }
    }
}

impl RenderOnce for Scrollbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scrollbars = Scrollbars::of(cx);

        if scrollbars == Scrollbars::Off {
            return Empty.into_any_element();
        }

        let skin = Skin::of(cx);
        let paper = self.paper;
        let bar_state = window.use_keyed_state(self.id, cx, |_, _| Bar::default());
        let grabbed = Rc::clone(&bar_state.read(cx).grabbed);

        let measured = paper.clone();
        let bar = canvas(
            move |track, window, _| {
                let thumb = Thumb::of(
                    track.size.height,
                    measured.visible(),
                    measured.travel(),
                    measured.travelled(),
                )?;

                Some((
                    thumb,
                    window.insert_hitbox(track, HitboxBehavior::BlockMouseExceptScroll),
                ))
            },
            move |track, found, window, cx| {
                let Some((thumb, hitbox)) = found else {
                    return;
                };
                let is_reached = grabbed.get().is_some() || is_pointed_at(&hitbox, window);
                let is_in_sight = bar_state.update(cx, |bar, cx| {
                    bar.read(Reading::of(&paper), is_reached, cx);
                    bar.is_in_sight
                });

                if scrollbars == Scrollbars::On || is_in_sight {
                    window.paint_quad(
                        fill(
                            Bounds::new(
                                point(track.right() - THUMB - GAP, track.top() + thumb.top + GAP),
                                size(THUMB, thumb.height - GAP * 2.0),
                            ),
                            if is_reached { skin.muted } else { skin.border },
                        )
                        .corner_radii(THUMB / 2.0),
                    );
                }

                draw_again_once_reached_or_left(bar_state, hitbox.clone(), window);
                follow_the_pointer(track, thumb, hitbox, &grabbed, &paper, window);
            },
        );

        bar.absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .w(WIDTH)
            .into_any_element()
    }
}

fn is_pointed_at(hitbox: &Hitbox, window: &Window) -> bool {
    hitbox.is_hovered(window) && window.is_window_hovered()
}

fn draw_again_once_reached_or_left(bar: Entity<Bar>, hitbox: Hitbox, window: &mut Window) {
    window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Capture {
            return;
        }

        let drawn = bar.read(cx);
        let is_reached = drawn.grabbed.get().is_some() || is_pointed_at(&hitbox, window);

        if drawn.is_reached != is_reached {
            bar.update(cx, |_, cx| cx.notify());
        }
    });
}

fn follow_the_pointer(
    track: Bounds<Pixels>,
    thumb: Thumb,
    hitbox: Hitbox,
    grabbed: &Rc<Cell<Option<Pixels>>>,
    paper: &Paper,
    window: &mut Window,
) {
    let move_to = {
        let paper = paper.clone();

        move |top: Pixels, window: &mut Window| {
            let travelled = thumb.travelled_at(top, track.size.height, paper.travel());

            paper.travel_to(travelled);
            window.refresh();
        }
    };

    window.on_mouse_event({
        let grabbed = Rc::clone(grabbed);
        let move_to = move_to.clone();
        let paper = paper.clone();

        move |event: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble
                || event.button != MouseButton::Left
                || !hitbox.is_hovered(window)
            {
                return;
            }

            let at = event.position.y - track.top();
            let within = at - thumb.top;
            let is_on_the_thumb = within >= px(0.0) && within <= thumb.height;

            let held_at = if is_on_the_thumb {
                within
            } else {
                thumb.height / 2.0
            };

            paper.grabbed();
            grabbed.set(Some(held_at));
            move_to(at - held_at, window);
            cx.stop_propagation();
        }
    });

    window.on_mouse_event({
        let grabbed = Rc::clone(grabbed);

        move |event: &MouseMoveEvent, _, window, _| {
            if let Some(held_at) = grabbed.get() {
                move_to(event.position.y - track.top() - held_at, window);
            }
        }
    });

    window.on_mouse_event({
        let grabbed = Rc::clone(grabbed);
        let paper = paper.clone();

        move |_: &MouseUpEvent, _, window, _| {
            if grabbed.take().is_some() {
                paper.let_go();
                window.refresh();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;

    fn at(travelled: f32, travel: f32) -> Reading {
        Reading {
            travelled: px(travelled),
            travel: px(travel),
        }
    }

    fn is_in_sight(bar: &Entity<Bar>, cx: &TestAppContext) -> bool {
        bar.read_with(cx, |bar, _| bar.is_in_sight)
    }

    #[gpui::test]
    fn a_bar_that_hides_comes_with_scrolling_and_goes_a_while_after(cx: &mut TestAppContext) {
        let bar = cx.new(|_| Bar::default());
        let read = |reading, cx: &mut TestAppContext| {
            bar.update(cx, |bar, cx| bar.read(reading, false, cx));
        };

        read(at(0.0, 500.0), cx);

        assert!(!is_in_sight(&bar, cx));

        read(at(40.0, 500.0), cx);
        cx.executor().advance_clock(STAYS_IN_SIGHT / 2);
        read(at(80.0, 500.0), cx);
        cx.executor().advance_clock(STAYS_IN_SIGHT * 3 / 4);

        assert!(is_in_sight(&bar, cx));

        cx.executor().advance_clock(STAYS_IN_SIGHT);

        assert!(!is_in_sight(&bar, cx));
    }

    #[gpui::test]
    fn a_bar_that_hides_stays_while_it_is_pointed_at(cx: &mut TestAppContext) {
        let bar = cx.new(|_| Bar::default());

        bar.update(cx, |bar, cx| bar.read(at(0.0, 500.0), true, cx));
        cx.executor().advance_clock(STAYS_IN_SIGHT * 3);

        assert!(is_in_sight(&bar, cx));

        bar.update(cx, |bar, cx| bar.read(at(0.0, 500.0), false, cx));
        cx.executor().advance_clock(STAYS_IN_SIGHT * 2);

        assert!(!is_in_sight(&bar, cx));
    }

    #[test]
    fn a_log_that_grows_at_its_end_is_not_taken_for_scrolling() {
        assert!(!at(520.0, 520.0).was_scrolled_since(at(500.0, 500.0)));
        assert!(at(480.0, 520.0).was_scrolled_since(at(500.0, 500.0)));
        assert!(at(500.0, 500.0).was_scrolled_since(at(0.0, 500.0)));
    }

    #[test]
    fn the_thumb_shows_how_much_is_seen_and_where() {
        let thumb = Thumb::of(px(200.0), px(200.0), px(200.0), px(100.0)).unwrap();

        assert_eq!(
            thumb,
            Thumb {
                top: px(50.0),
                height: px(100.0)
            }
        );
        assert_eq!(
            thumb.travelled_at(px(100.0), px(200.0), px(200.0)),
            px(200.0)
        );
        assert_eq!(thumb.travelled_at(px(-9.0), px(200.0), px(200.0)), px(0.0));
    }

    #[test]
    fn nothing_to_scroll_draws_no_bar_and_a_long_list_keeps_one_that_can_be_grabbed() {
        let long = Thumb::of(px(200.0), px(200.0), px(90_000.0), px(90_000.0)).unwrap();

        assert_eq!(Thumb::of(px(200.0), px(200.0), px(0.0), px(0.0)), None);
        assert_eq!(long.height, SHORTEST);
        assert_eq!(long.top + long.height, px(200.0));
    }
}
