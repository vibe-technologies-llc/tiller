mod chart;
mod extrude_and_tune;
mod moves;
mod print;
mod strides;
mod temperatures;

use gpui::{Context, Div, Entity, IntoElement, Render, Window, div, prelude::*, px, relative};

use self::{
    extrude_and_tune::ExtrudeAndTuneCard, moves::MoveCard, print::PrintCard,
    temperatures::TemperaturesCard,
};
use crate::ui::{controls::Controls, parts::kept::Kept, skin::Skin};

const TWO_COLUMNS_FROM: f32 = 1200.0;
const GAP: f32 = 20.0;

pub struct Dashboard {
    print: Kept<PrintCard>,
    tuning: Kept<ExtrudeAndTuneCard>,
    temperatures: Entity<TemperaturesCard>,
    moves: Kept<MoveCard>,
}

impl Dashboard {
    pub fn new(controls: &Controls, cx: &mut Context<Self>) -> Self {
        let print = cx.new(|cx| PrintCard::new(controls, cx));

        let tuning = cx.new(|cx| ExtrudeAndTuneCard::new(controls, cx));
        let moves = cx.new(|cx| MoveCard::new(controls, cx));

        Self {
            print: Kept::new(print, cx),
            tuning: Kept::new(tuning, cx),
            moves: Kept::new(moves, cx),
            temperatures: cx.new(|cx| TemperaturesCard::new(controls.clone(), cx)),
        }
    }

    #[cfg(test)]
    pub fn draws(&self, cx: &gpui::App) -> Draws {
        let temperatures = self.temperatures.read(cx);

        Draws {
            print: self.print.view().read(cx).times_drawn,
            tuning: self.tuning.view().read(cx).times_drawn,
            axes: self.axes(cx).map(|row| row.read(cx).times_drawn).collect(),
            chart: temperatures.chart.read(cx).times_drawn,
            rows: temperatures
                .rows
                .iter()
                .map(|row| row.read(cx).times_drawn)
                .collect(),
        }
    }

    #[cfg(test)]
    fn axes<'a>(&'a self, cx: &'a gpui::App) -> impl Iterator<Item = &'a Entity<moves::AxisRow>> {
        self.moves.view().read(cx).rows()
    }

    #[cfg(test)]
    pub fn positions(&self, cx: &gpui::App) -> Vec<String> {
        self.axes(cx).map(|row| row.read(cx).position()).collect()
    }

    #[cfg(test)]
    pub fn z_offset(&self, cx: &gpui::App) -> String {
        self.tuning.view().read(cx).z_offset()
    }

    #[cfg(test)]
    pub fn shows_a_picture(&self, cx: &gpui::App) -> bool {
        self.print.view().read(cx).picture.read(cx).is_shown()
    }
}

#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draws {
    pub print: usize,
    pub tuning: usize,
    pub axes: Vec<usize>,
    pub chart: usize,
    pub rows: Vec<usize>,
}

impl Render for Dashboard {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let is_wide = window.viewport_size().width >= px(TWO_COLUMNS_FROM);
        let the_print = column()
            .child(self.print.show(window))
            .child(self.tuning.show(window));
        let the_machine = column()
            .child(self.temperatures.clone())
            .child(self.moves.show(window));

        div().flex().gap(px(GAP)).map(|page| {
            if is_wide {
                page.items_start()
                    .child(the_print.flex_none().w(relative(0.41)))
                    .child(the_machine.flex_1())
            } else {
                page.flex_col()
                    .child(the_print.w_full())
                    .child(the_machine.w_full())
            }
        })
    }
}

fn column() -> Div {
    div().flex().flex_col().min_w_0().gap(px(GAP))
}

fn old_tag(skin: Skin) -> impl IntoElement {
    div()
        .pr(px(8.0))
        .text_size(px(13.0))
        .text_color(skin.warning)
        .child("Not up to date")
}
