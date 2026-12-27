use gpui::{
    Context, Entity, IntoElement, Pixels, Render, Role, SharedString, Window, div, prelude::*, px,
    relative,
};
use tiller_client::{SensorRow, SensorTrace, Topic};

use super::temperatures::swatch;
use crate::{
    connection::{Connection, Feed, Watch},
    ui::{
        fonts::EvenFigures as _,
        parts::{spark::spark, tooltip::Tooltip},
        skin::Skin,
    },
};

const ROW: f32 = 36.0;
const TRACE: f32 = 32.0;
const GAP: f32 = 12.0;
const A_DIGIT: f32 = 8.4;
const MOST_OF_A_LINE: f32 = 0.6;

pub struct SensorList {
    rows: Watch<Vec<SensorRow>>,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl SensorList {
    pub fn new(connection: &Entity<Connection>, cx: &mut Context<Self>) -> Self {
        Self {
            rows: Watch::new(connection, Feed::Topic(Topic::Sensors), cx, SensorRow::all),
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.rows.get().is_empty()
    }

    pub fn height(&self) -> Pixels {
        let rows = self.rows.get();

        rows.iter()
            .map(height_of)
            .fold(px(0.0), |all, row| all + row)
    }
}

fn height_of(row: &SensorRow) -> Pixels {
    let trace = if row.trace.is_some() { TRACE } else { 0.0 };

    px(ROW + trace)
}

#[allow(clippy::cast_precision_loss)]
fn room_for(characters: usize) -> Pixels {
    px(characters as f32 * A_DIGIT)
}

fn trace_line(
    key: &str,
    trace: &SensorTrace,
    is_old: bool,
    skin: Skin,
) -> impl IntoElement + use<> {
    let ink = if is_old { skin.muted } else { skin.accent };
    let selector = format!("trace {key}");

    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(|| selector)
        .role(Role::Image)
        .aria_label(trace.words.clone())
        .h(px(TRACE))
        .pl(px(2.0 * GAP))
        .pb(px(8.0))
        .flex()
        .items_center()
        .gap(px(GAP))
        .child(div().flex_1().min_w_0().h(px(24.0)).child(spark(
            trace.strokes.clone(),
            SensorRow::TRACE,
            ink,
        )))
        .child(
            div()
                .flex_none()
                .max_w(relative(MOST_OF_A_LINE))
                .truncate()
                .even_figures()
                .text_size(px(12.0))
                .text_color(skin.muted)
                .child(trace.range.clone()),
        )
}

pub fn sensor_line(index: usize, row: &SensorRow, skin: Skin) -> impl IntoElement + use<> {
    let name = SharedString::from(row.name.clone());
    let is_muted = row.is_old || row.is_silent;
    let selector = format!("sensor {}", row.name);

    let read = div()
        .h(px(ROW))
        .w_full()
        .flex()
        .items_center()
        .gap(px(GAP))
        .child(swatch(row.line, skin))
        .child(
            div()
                .id(("sensor-name", index))
                .flex_1()
                .min_w_0()
                .truncate()
                .tooltip(Tooltip::build(name.clone(), None))
                .when(row.is_old, |name| name.text_color(skin.muted))
                .child(name.clone()),
        )
        .child(
            div()
                .flex_none()
                .min_w(room_for(row.room))
                .max_w(relative(MOST_OF_A_LINE))
                .truncate()
                .text_right()
                .even_figures()
                .when(is_muted, |value| value.text_color(skin.muted))
                .child(row.value.clone()),
        );

    div()
        .id(("sensor", index))
        .debug_selector(|| selector)
        .role(Role::ListItem)
        .aria_label(format!("{name}: {}", row.value))
        .w_full()
        .h(height_of(row))
        .flex()
        .flex_col()
        .border_t_1()
        .border_color(skin.border)
        .whitespace_nowrap()
        .child(read)
        .children(
            row.trace
                .as_ref()
                .map(|trace| trace_line(&row.name, trace, row.is_old, skin)),
        )
}

impl Render for SensorList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let rows = self.rows.get();

        div()
            .id("sensors")
            .role(Role::List)
            .aria_label(SensorRow::TITLE)
            .w_full()
            .flex()
            .flex_col()
            .children(
                rows.iter()
                    .enumerate()
                    .map(|(index, row)| sensor_line(index, row, skin)),
            )
    }
}
