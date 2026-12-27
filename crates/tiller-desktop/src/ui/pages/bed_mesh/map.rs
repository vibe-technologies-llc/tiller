use gpui::{
    AnyElement, Bounds, Context, FocusHandle, IntoElement, KeyDownEvent, MouseMoveEvent, Pixels,
    Render, Role, Window, canvas, div, prelude::*, px,
};
use tiller_client::{
    BedShape, DrawnMap, FlatMap, Flatness, MapCell, MapName, MapSide, Neighbour, Probed,
};

use super::legend::{LINE_HEIGHT, readout};
use crate::ui::{
    fonts::EvenFigures as _,
    parts::{sight::KeepsInSight as _, viewport::pixels},
    skin::{HeightColours, Skin},
};

const TALLEST: f64 = 460.0;
const WIDTH_BEFORE_IT_IS_MEASURED: f64 = 560.0;
const ROOM_FOR_A_NAME: f32 = 56.0;
const ROUND_FROM: f64 = 12.0;
const ROUNDING: f32 = 3.0;
const LABEL: &str = "The bed from above. The arrow keys read its points.";

pub struct BedMap {
    shape: BedShape,
    area: Bounds<Pixels>,
    pointed: Option<Probed>,
    focus: FocusHandle,
}

impl BedMap {
    pub fn new(shape: BedShape, cx: &mut Context<Self>) -> Self {
        Self {
            shape,
            area: Bounds::default(),
            pointed: None,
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

    fn width(&self) -> f64 {
        match f64::from(self.area.size.width) {
            width if width >= 1.0 => width,
            _ => WIDTH_BEFORE_IT_IS_MEASURED,
        }
    }

    fn drawn(&self) -> DrawnMap {
        let map = FlatMap {
            width: self.width(),
            tallest: TALLEST,
        };

        map.draw(&self.shape)
    }

    fn measured(&mut self, area: Bounds<Pixels>, cx: &mut Context<Self>) {
        let is_wider_or_narrower = self.area.size.width != area.size.width;

        self.area = area;

        if is_wider_or_narrower {
            cx.notify();
        }
    }

    fn point(&mut self, pointed: Option<Probed>, cx: &mut Context<Self>) {
        if self.pointed != pointed {
            self.pointed = pointed;
            cx.notify();
        }
    }

    fn follow_the_pointer(
        &mut self,
        event: &MouseMoveEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let inside = event.position - self.area.origin;
        let pointed = self
            .drawn()
            .point_under([f64::from(inside.x), f64::from(inside.y)]);

        self.point(pointed, cx);
    }

    fn press_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let way = match event.keystroke.key.as_str() {
            "left" => Neighbour::Left,
            "right" => Neighbour::Right,
            "up" => Neighbour::Back,
            "down" => Neighbour::Front,
            "home" => Neighbour::First,
            "end" => Neighbour::Last,

            "escape" if self.pointed.is_some() => {
                cx.stop_propagation();
                self.point(None, cx);
                return;
            }

            _ => return,
        };

        cx.stop_propagation();
        self.point(self.shape.stepped(self.pointed, way), cx);
    }

    fn measuring(cx: &Context<Self>) -> impl IntoElement + use<> {
        let map = cx.weak_entity();

        canvas(
            move |bounds, window, cx| {
                window.defer(cx, move |_, cx| {
                    let _the_map_may_be_gone = map.update(cx, |map, cx| map.measured(bounds, cx));
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full()
    }
}

fn square(cell: &MapCell, is_pointed: bool, colours: HeightColours, skin: Skin) -> AnyElement {
    let rim = if is_pointed {
        Some((px(3.0), skin.accent))
    } else if cell.is_extreme {
        Some((px(2.0), skin.text))
    } else {
        None
    };

    div()
        .absolute()
        .left(pixels(cell.left))
        .top(pixels(cell.top))
        .w(pixels(cell.width))
        .h(pixels(cell.height))
        .flex()
        .items_center()
        .justify_center()
        .when(cell.width >= ROUND_FROM, |square| {
            square.rounded(px(ROUNDING))
        })
        .bg(colours.shade(cell.shade))
        .text_color(colours.ink())
        .even_figures()
        .children(cell.number.clone())
        .children(rim.map(|(width, colour)| {
            div()
                .absolute()
                .inset_0()
                .rounded(px(ROUNDING))
                .border(width)
                .border_color(colour)
        }))
        .into_any_element()
}

fn name(name: &MapName, skin: Skin) -> AnyElement {
    let [x, y] = name.at;
    let label = div()
        .absolute()
        .top(pixels(y) - px(LINE_HEIGHT / 2.0))
        .w(px(ROOM_FOR_A_NAME))
        .text_color(skin.muted);

    match name.side {
        MapSide::Beside => label.left(pixels(x) - px(ROOM_FOR_A_NAME)).text_right(),
        MapSide::Under => label
            .left(pixels(x) - px(ROOM_FOR_A_NAME / 2.0))
            .text_center(),
    }
    .child(name.name.clone())
    .into_any_element()
}

impl Render for BedMap {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let colours = HeightColours::of(cx);
        let drawn = self.drawn();

        let told = self.pointed.and_then(|point| {
            let cell = drawn.cell_of(point)?;
            let is_to_the_left = cell.width.mul_add(0.5, cell.left) * 2.0 > self.width();

            Some(readout(&self.shape.reading(point)?, is_to_the_left, skin))
        });
        let in_words = Flatness::of(&self.shape).map(|flatness| flatness.in_words());
        let cells = drawn
            .cells
            .iter()
            .map(|cell| square(cell, self.pointed == Some(cell.point), colours, skin));

        div()
            .id("bed-map")
            .debug_selector(|| "bed-map".to_owned())
            .keeps_in_sight(&self.focus)
            .role(Role::Image)
            .aria_label(LABEL)
            .when_some(in_words, gpui::Stateful::aria_description)
            .relative()
            .w_full()
            .h(pixels(drawn.height))
            .rounded(px(2.0))
            .bg(skin.panel)
            .text_size(px(12.0))
            .line_height(px(LINE_HEIGHT))
            .whitespace_nowrap()
            .focus_visible(|area| skin.ring(area))
            .on_mouse_move(cx.listener(Self::follow_the_pointer))
            .on_hover(cx.listener(|map, is_over: &bool, _, cx| {
                if !is_over {
                    map.point(None, cx);
                }
            }))
            .on_key_down(cx.listener(Self::press_key))
            .child(Self::measuring(cx))
            .children(cells)
            .children(drawn.names.iter().map(|found| name(found, skin)))
            .children(told)
    }
}
