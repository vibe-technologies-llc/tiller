use gpui::{
    AnyElement, Bounds, Context, DispatchPhase, Entity, FocusHandle, FontWeight, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels,
    Point, Render, Rgba, Role, Window, canvas, div, point, prelude::*, px,
};
use tiller_client::{
    BedShape, DrawnSurface, Extreme, Flatness, Nudge, Piece, Probed, SideName, Stroke, SurfaceView,
    Turn,
};

use super::legend::{LINE_HEIGHT, readout};
use crate::ui::{
    parts::{
        button::{Button, Look},
        choice::Choice,
        icon::Icon,
        sight::KeepsInSight as _,
        viewport::pixels,
    },
    skin::{HeightColours, Skin},
};

const TALLER_BY: f64 = 0.72;
const LOWEST: f64 = 260.0;
const HIGHEST: f64 = 420.0;
const WIDTH_BEFORE_IT_IS_MEASURED: f64 = 560.0;
const ROOM_FOR_A_NAME: f32 = 104.0;
const DOT: f32 = 10.0;
const RING: f32 = 16.0;
const LINES_SEEN_THROUGH: f32 = 0.35;
const NAMES_SEEN_THROUGH: f32 = 0.8;

pub struct BedSurface {
    shape: BedShape,
    looked_at: SurfaceView,
    area: Bounds<Pixels>,
    pointed: Option<Probed>,
    held_at: Option<Point<Pixels>>,
    focus: FocusHandle,
}

impl BedSurface {
    pub fn new(shape: BedShape, cx: &mut Context<Self>) -> Self {
        Self {
            shape,
            looked_at: SurfaceView::default(),
            area: Bounds::default(),
            pointed: None,
            held_at: None,
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    pub fn show(&mut self, shape: BedShape, cx: &mut Context<Self>) {
        if self.shape != shape {
            self.shape = shape;
            self.pointed = None;
            cx.notify();
        }
    }

    #[cfg(test)]
    pub fn looked_at(&self) -> SurfaceView {
        self.looked_at
    }

    fn look(&mut self, looked_at: SurfaceView, cx: &mut Context<Self>) {
        if self.looked_at != looked_at {
            self.looked_at = looked_at;
            self.pointed = None;
            cx.notify();
        }
    }

    fn room(&self) -> [f64; 2] {
        let width = match f64::from(self.area.size.width) {
            width if width >= 1.0 => width,
            _ => WIDTH_BEFORE_IT_IS_MEASURED,
        };

        [width, (width * TALLER_BY).clamp(LOWEST, HIGHEST).round()]
    }

    fn drawn(&self) -> DrawnSurface {
        let [width, height] = self.room();

        self.shape.surface(self.looked_at, width, height)
    }

    fn measured(&mut self, area: Bounds<Pixels>, cx: &mut Context<Self>) {
        let is_wider_or_narrower = self.area.size.width != area.size.width;

        self.area = area;

        if is_wider_or_narrower {
            cx.notify();
        }
    }

    fn move_the_pointer(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(held_at) = self.held_at {
            let by = at - held_at;

            self.held_at = Some(at);
            self.look(
                self.looked_at.dragged([f64::from(by.x), f64::from(by.y)]),
                cx,
            );
            return;
        }

        let inside = at - self.area.origin;
        let pointed = self
            .area
            .contains(&at)
            .then(|| {
                self.drawn()
                    .point_under([f64::from(inside.x), f64::from(inside.y)])
            })
            .flatten();

        if self.pointed != pointed {
            self.pointed = pointed;
            cx.notify();
        }
    }

    fn take(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.held_at = Some(event.position);
        cx.notify();
    }

    fn let_go(&mut self, cx: &mut Context<Self>) {
        if self.held_at.take().is_some() {
            cx.notify();
        }
    }

    fn press_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(turned) = turned_by(&event.keystroke.key, self.looked_at) else {
            return;
        };

        cx.stop_propagation();
        self.look(turned, cx);
    }

    fn follow_the_pointer(surface: &Entity<Self>, window: &mut Window) {
        let moved = surface.clone();

        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble && moved.read(cx).held_at.is_some() {
                moved.update(cx, |surface, cx| {
                    surface.move_the_pointer(event.position, cx);
                });
            }
        });

        let released = surface.clone();

        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                released.update(cx, Self::let_go);
            }
        });
    }

    fn drawing(drawn: &DrawnSurface, skin: Skin, cx: &mut Context<Self>) -> AnyElement {
        let colours = HeightColours::of(cx);
        let surface = cx.entity();
        let measured = surface.downgrade();
        let (floor, posts, pieces) = (
            drawn.floor.clone(),
            drawn.posts.clone(),
            drawn.pieces.clone(),
        );
        let ink = Rgba {
            a: LINES_SEEN_THROUGH,
            ..colours.ink()
        };

        canvas(
            move |bounds, window, cx| {
                window.defer(cx, move |_, cx| {
                    let _the_surface_may_be_gone =
                        measured.update(cx, |surface, cx| surface.measured(bounds, cx));
                });
            },
            move |area, (), window, _| {
                Self::follow_the_pointer(&surface, window);

                let line = || PathBuilder::stroke(px(1.0));

                draw(&floor, area, line(), skin.border, window);

                for post in &posts {
                    let dashed = line().dash_array(&[px(2.0), px(4.0)]);

                    draw(post, area, dashed, skin.muted, window);
                }

                for piece in &pieces {
                    match piece {
                        Piece::Patch { corners, shade } => {
                            let colour = colours.shade(*shade);

                            draw(corners, area, PathBuilder::fill(), colour, window);
                        }

                        Piece::Line { from, to } => {
                            draw(&vec![*from, *to], area, line(), ink, window);
                        }
                    }
                }
            },
        )
        .absolute()
        .size_full()
        .into_any_element()
    }

    fn controls(&self, skin: Skin, cx: &Context<Self>) -> AnyElement {
        let turned = |label: &'static str, turn: fn(SurfaceView) -> SurfaceView| {
            let surface = cx.entity();

            Button::new(label, label)
                .look(Look::Bare)
                .on_press(move |_, cx| {
                    surface.update(cx, |surface, cx| surface.look(turn(surface.looked_at), cx));
                })
        };
        let nudges = Nudge::ALL.map(|nudge| {
            let surface = cx.entity();

            Button::icon_only(nudge.label(), nudge.label(), Icon::from(nudge)).on_press(
                move |_, cx| {
                    surface.update(cx, |surface, cx| {
                        surface.look(surface.looked_at.nudged(nudge), cx);
                    });
                },
            )
        });
        let chosen = cx.entity();
        let exaggeration = Choice::new(
            "exaggeration",
            SurfaceView::EXAGGERATED,
            SurfaceView::EXAGGERATIONS,
            self.looked_at.exaggeration,
            move |index, _, cx| {
                chosen.update(cx, |surface, cx| {
                    surface.look(surface.looked_at.exaggerated(index), cx);
                });
            },
        );

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .text_color(skin.text)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .children(nudges)
                    .child(turned(Turn::BACK, SurfaceView::turned_back)),
            )
            .child(exaggeration)
            .into_any_element()
    }
}

fn turned_by(key: &str, view: SurfaceView) -> Option<SurfaceView> {
    let nudge = match key {
        "left" => Nudge::Left,
        "right" => Nudge::Right,
        "up" => Nudge::Higher,
        "down" => Nudge::Lower,
        "home" => return Some(view.turned_back()),
        _ => return None,
    };

    Some(view.nudged(nudge))
}

fn draw(
    stroke: &Stroke,
    area: Bounds<Pixels>,
    mut path: PathBuilder,
    colour: Rgba,
    window: &mut Window,
) {
    let mut corners = stroke
        .iter()
        .map(|[x, y]| area.origin + point(pixels(*x), pixels(*y)));

    let Some(first) = corners.next() else {
        return;
    };

    path.move_to(first);

    for corner in corners {
        path.line_to(corner);
    }

    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

fn centred_at([x, y]: [f64; 2]) -> gpui::Div {
    div()
        .absolute()
        .left(pixels(x) - px(ROOM_FOR_A_NAME / 2.0))
        .top(pixels(y) - px(LINE_HEIGHT / 2.0))
        .w(px(ROOM_FOR_A_NAME))
        .flex()
        .justify_center()
        .text_size(px(12.0))
        .line_height(px(LINE_HEIGHT))
        .whitespace_nowrap()
}

fn side_name(side: &SideName, skin: Skin) -> AnyElement {
    centred_at(side.at)
        .text_color(skin.muted)
        .child(side.name)
        .into_any_element()
}

fn dot([x, y]: [f64; 2], across: f32) -> gpui::Div {
    div()
        .absolute()
        .left(pixels(x) - px(across / 2.0))
        .top(pixels(y) - px(across / 2.0))
        .size(px(across))
        .rounded_full()
}

fn extreme(extreme: &Extreme, skin: Skin) -> [AnyElement; 2] {
    let selector = extreme.name.clone();
    let behind = Rgba {
        a: NAMES_SEEN_THROUGH,
        ..skin.panel
    };

    [
        dot(extreme.at, DOT)
            .bg(skin.text)
            .border_2()
            .border_color(skin.panel)
            .into_any_element(),
        centred_at(extreme.name_at)
            .font_weight(FontWeight::SEMIBOLD)
            .child(
                div()
                    .debug_selector(|| selector)
                    .px(px(4.0))
                    .rounded(px(4.0))
                    .bg(behind)
                    .child(extreme.name.clone()),
            )
            .into_any_element(),
    ]
}

impl Render for BedSurface {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let [width, height] = self.room();
        let drawn = self.drawn();

        let under = self.pointed.and_then(|point| {
            let place = drawn.place_of(point)?;
            let reading = self.shape.reading(point)?;

            Some([
                dot(place, RING)
                    .border_2()
                    .border_color(skin.accent)
                    .into_any_element(),
                readout(&reading, place[0] * 2.0 > width, skin),
            ])
        });
        let in_words = Flatness::of(&self.shape).map(|flatness| flatness.in_words());

        let area = div()
            .id("bed-surface")
            .debug_selector(|| "bed-surface".to_owned())
            .keeps_in_sight(&self.focus)
            .role(Role::Image)
            .aria_label(format!(
                "{}. {}. The arrow keys turn it.",
                BedShape::TITLE,
                self.looked_at.turn.in_words()
            ))
            .when_some(in_words, gpui::Stateful::aria_description)
            .relative()
            .w_full()
            .h(pixels(height))
            .rounded(px(2.0))
            .bg(skin.panel)
            .map(|area| {
                if self.held_at.is_some() {
                    area.cursor_grabbing()
                } else {
                    area.cursor_grab()
                }
            })
            .focus_visible(|area| skin.ring(area))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::take))
            .on_mouse_move(cx.listener(|surface, event: &MouseMoveEvent, _, cx| {
                if surface.held_at.is_none() {
                    surface.move_the_pointer(event.position, cx);
                }
            }))
            .on_hover(cx.listener(|surface, is_over: &bool, _, cx| {
                if !is_over && surface.pointed.take().is_some() {
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(Self::press_key))
            .children(drawn.sides.iter().map(|side| side_name(side, skin)))
            .child(Self::drawing(&drawn, skin, cx))
            .children(drawn.extremes.iter().flat_map(|found| extreme(found, skin)))
            .children(under.into_iter().flatten());

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(area)
            .child(self.controls(skin, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_turn_the_bed_and_other_keys_stay_with_the_page() {
        let first = SurfaceView::default();

        let turned = turned_by("left", first).unwrap();

        assert_ne!(turned, first);
        assert_eq!(turned_by("right", turned), Some(first));
        assert_eq!(turned_by("home", turned), Some(first));
        assert_eq!(turned_by("tab", first), None);
    }
}
