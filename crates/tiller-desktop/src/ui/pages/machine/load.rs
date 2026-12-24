use gpui::{
    Bounds, Context, Entity, IntoElement, PathBuilder, Pixels, Render, Rgba, Role, Window, canvas,
    div, point, prelude::*, px,
};
use tiller_client::{Load, LoadCurve, Plot, Stroke, Topic};

use super::{quiet, with_room_below};
use crate::{
    connection::{Connection, Feed, Watch},
    ui::{fonts::MONO, parts::card::Card, skin::Skin},
};

const PLOT: Plot = Plot {
    width: 300.0,
    height: 48.0,
    span: Load::SPAN,
};
const THICK: f32 = 1.5;

pub struct LoadCard {
    load: Watch<Option<Load>>,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl LoadCard {
    pub fn new(connection: &Entity<Connection>, cx: &mut Context<Self>) -> Self {
        Self {
            load: Watch::new(connection, Feed::Topic(Topic::Load), cx, |session| {
                Load::of(session, PLOT)
            }),
            #[cfg(test)]
            times_drawn: 0,
        }
    }
}

#[allow(clippy::cast_possible_truncation)]
fn place([x, y]: [f64; 2], area: Bounds<Pixels>) -> gpui::Point<Pixels> {
    let along = area.size.width * (x / PLOT.width) as f32;
    let down = area.size.height * (y / PLOT.height) as f32;

    area.origin + point(along, down)
}

fn draw(stroke: &Stroke, area: Bounds<Pixels>, colour: Rgba, window: &mut Window) {
    let Some((first, others)) = stroke.split_first() else {
        return;
    };
    let mut path = PathBuilder::stroke(px(THICK));
    let begin = place(*first, area);

    path.move_to(begin);

    for next in others {
        path.line_to(place(*next, area));
    }

    if others.is_empty() {
        path.line_to(begin - point(px(THICK), px(0.0)));
    }

    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

#[allow(clippy::cast_possible_truncation)]
fn curve(curve: &LoadCurve, is_old: bool, skin: Skin) -> impl IntoElement + use<> {
    let ink = if is_old { skin.muted } else { skin.accent };
    let strokes = curve.strokes.clone();
    let selector = format!("curve {}", curve.name);

    div()
        .id(curve.name)
        .debug_selector(|| selector)
        .role(Role::Image)
        .aria_label(curve.words.clone())
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(200.0))
        .justify_end()
        .gap(px(2.0))
        .child(quiet(curve.name, skin))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_baseline()
                .gap_x(px(8.0))
                .child(
                    div()
                        .font_family(MONO)
                        .text_size(px(18.0))
                        .when(is_old, |now| now.text_color(skin.muted))
                        .child(curve.now.clone()),
                )
                .child(quiet(curve.beside.clone(), skin)),
        )
        .child(
            div()
                .h(px(PLOT.height as f32))
                .border_b_1()
                .border_color(skin.border)
                .child(
                    canvas(
                        |_, _, _| {},
                        move |area, (), window, _| {
                            for stroke in &strokes {
                                draw(stroke, area, ink, window);
                            }
                        },
                    )
                    .size_full(),
                ),
        )
}

pub fn curves(load: &Load, skin: Skin) -> impl IntoElement + use<> {
    let curves: Vec<_> = load
        .curves
        .iter()
        .map(|shown| curve(shown, load.is_old, skin))
        .collect();

    div()
        .grid()
        .grid_cols(2)
        .gap_x(px(20.0))
        .gap_y(px(16.0))
        .children(curves)
}

impl Render for LoadCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let card = self.load.get().as_ref().map(|load| {
            Card::new(Load::TITLE)
                .tool(quiet(Load::SPAN_IN_WORDS, skin).pr(px(8.0)))
                .child(curves(load, skin))
        });

        with_room_below(card)
    }
}
