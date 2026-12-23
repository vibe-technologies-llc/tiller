use std::{cell::Cell, rc::Rc};

use gpui::{
    App, Bounds, DispatchPhase, ElementId, Hitbox, HitboxBehavior, IntoElement, ListState,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, RenderOnce, ScrollHandle,
    Window, canvas, fill, point, prelude::*, px, size,
};

use crate::ui::skin::Skin;

const WIDTH: Pixels = px(10.0);
const THUMB: Pixels = px(6.0);
const SHORTEST: Pixels = px(24.0);
const GAP: Pixels = px(2.0);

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
        let skin = Skin::of(cx);
        let paper = self.paper;
        let grabbed = window
            .use_keyed_state(self.id, cx, |_, _| Rc::new(Cell::new(None::<Pixels>)))
            .read(cx)
            .clone();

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
            move |track, found, window, _| {
                let Some((thumb, hitbox)) = found else {
                    return;
                };
                let is_reached = grabbed.get().is_some() || hitbox.is_hovered(window);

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
                follow_the_pointer(track, thumb, hitbox, &grabbed, &paper, window);
            },
        );

        bar.absolute().top_0().bottom_0().right_0().w(WIDTH)
    }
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
    use super::*;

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
