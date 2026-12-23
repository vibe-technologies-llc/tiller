mod chart;
mod print;
mod temperatures;

use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px, relative};

use self::{print::PrintCard, temperatures::TemperaturesCard};
use crate::ui::{controls::Controls, parts::kept::Kept, skin::Skin};

const TWO_COLUMNS_FROM: f32 = 1200.0;
const GAP: f32 = 20.0;

pub struct Dashboard {
    print: Kept<PrintCard>,
    temperatures: Entity<TemperaturesCard>,
}

impl Dashboard {
    pub fn new(controls: &Controls, cx: &mut Context<Self>) -> Self {
        let print = cx.new(|cx| PrintCard::new(controls, cx));

        Self {
            print: Kept::new(print, cx),
            temperatures: cx.new(|cx| TemperaturesCard::new(controls.clone(), cx)),
        }
    }

    #[cfg(test)]
    pub fn draws(&self, cx: &gpui::App) -> Draws {
        let temperatures = self.temperatures.read(cx);

        Draws {
            print: self.print.view().read(cx).times_drawn,
            chart: temperatures.chart.read(cx).times_drawn,
            rows: temperatures
                .rows
                .iter()
                .map(|row| row.read(cx).times_drawn)
                .collect(),
        }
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
    pub chart: usize,
    pub rows: Vec<usize>,
}

impl Render for Dashboard {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let is_wide = window.viewport_size().width >= px(TWO_COLUMNS_FROM);
        let print = div().min_w_0().child(self.print.show(window));
        let temperatures = div().min_w_0().child(self.temperatures.clone());

        div().flex().gap(px(GAP)).map(|page| {
            if is_wide {
                page.items_start()
                    .child(print.flex_none().w(relative(0.41)))
                    .child(temperatures.flex_1())
            } else {
                page.flex_col()
                    .child(print.w_full())
                    .child(temperatures.w_full())
            }
        })
    }
}

fn old_tag(skin: Skin) -> impl IntoElement {
    div()
        .pr(px(8.0))
        .text_size(px(13.0))
        .text_color(skin.warning)
        .child("Not up to date")
}
