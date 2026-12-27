use gpui::{Context, Entity, IntoElement, Render, Role, Window, div, prelude::*, px};
use tiller_client::{Load, LoadCurve, Plot, Topic};

use super::{quiet, with_room_below};
use crate::{
    connection::{Connection, Feed, Watch},
    ui::{
        fonts::EvenFigures as _,
        parts::{card::Card, spark::spark},
        skin::Skin,
    },
};

const PLOT: Plot = Plot {
    width: 300.0,
    height: 48.0,
    span: Load::SPAN,
};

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
                        .even_figures()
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
                .child(spark(strokes, PLOT, ink)),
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
