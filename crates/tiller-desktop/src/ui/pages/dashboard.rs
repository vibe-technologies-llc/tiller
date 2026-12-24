mod chart;
mod extrude_and_tune;
mod lights;
mod macros;
mod moves;
mod outputs;
mod print;
mod setup_hint;
mod strides;
mod temperatures;

use gpui::{Context, Div, Entity, IntoElement, Render, Window, div, prelude::*, px, relative};
use tiller_client::{Lamp, MacroList, Output};

pub use self::print::what_follows;
use self::{
    extrude_and_tune::ExtrudeAndTuneCard, lights::LightsCard, macros::MacrosCard, moves::MoveCard,
    outputs::OutputsCard, print::PrintCard, setup_hint::SetupHintCard,
    temperatures::TemperaturesCard,
};
use crate::{
    connection::{Feed, Watch},
    desk::Desk,
    ui::{
        controls::Controls,
        pages::viewer::ViewerDesk,
        parts::{
            button::{Button, Look},
            kept::Kept,
        },
        skin::Skin,
    },
};

const TWO_COLUMNS_FROM: f32 = 1200.0;
const GAP: f32 = 20.0;
const BUTTON_INSET: f32 = 15.0;

pub struct Dashboard {
    setup_hint: Kept<SetupHintCard>,
    print: Kept<PrintCard>,
    tuning: Kept<ExtrudeAndTuneCard>,
    temperatures: Entity<TemperaturesCard>,
    moves: Kept<MoveCard>,
    outputs: Kept<OutputsCard>,
    lights: Kept<LightsCard>,
    macros: Kept<MacrosCard>,
    has: Watch<Has>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Has {
    outputs: bool,
    lights: bool,
    macros: bool,
}

impl Dashboard {
    pub fn new(
        controls: &Controls,
        desk: &Entity<Desk>,
        viewer: &ViewerDesk,
        cx: &mut Context<Self>,
    ) -> Self {
        let setup_hint = cx.new(|cx| SetupHintCard::new(controls, desk, cx));
        let print = cx.new(|cx| PrintCard::new(controls, viewer.clone(), cx));

        let tuning = cx.new(|cx| ExtrudeAndTuneCard::new(controls, cx));
        let moves = cx.new(|cx| MoveCard::new(controls, cx));
        let outputs = cx.new(|cx| OutputsCard::new(controls.clone(), cx));
        let lights = cx.new(|cx| LightsCard::new(controls.clone(), cx));
        let macros = cx.new(|cx| MacrosCard::new(controls.clone(), cx));

        Self {
            setup_hint: Kept::inside(setup_hint, cx),
            print: Kept::new(print, cx),
            tuning: Kept::new(tuning, cx),
            moves: Kept::new(moves, cx),
            outputs: Kept::new(outputs, cx),
            lights: Kept::new(lights, cx),
            macros: Kept::new(macros, cx),
            has: Watch::new(&controls.connection, Feed::Printer, cx, |session| Has {
                outputs: !Output::all(session).is_empty(),
                lights: !Lamp::all(session).is_empty(),
                macros: !MacroList::all(session).is_empty(),
            }),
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
            outputs: drawn(
                &self.outputs.view().read(cx).rows,
                |row| row.times_drawn,
                cx,
            ),
            lights: drawn(&self.lights.view().read(cx).rows, |row| row.times_drawn, cx),
            macros: drawn(&self.macros.view().read(cx).rows, |row| row.times_drawn, cx),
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
fn drawn<Row: Render>(rows: &[Kept<Row>], times: fn(&Row) -> usize, cx: &gpui::App) -> Vec<usize> {
    rows.iter().map(|row| times(row.view().read(cx))).collect()
}

#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draws {
    pub print: usize,
    pub tuning: usize,
    pub axes: Vec<usize>,
    pub chart: usize,
    pub rows: Vec<usize>,
    pub outputs: Vec<usize>,
    pub lights: Vec<usize>,
    pub macros: Vec<usize>,
}

impl Render for Dashboard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hint = self
            .setup_hint
            .view()
            .read(cx)
            .has_something_to_say()
            .then(|| self.setup_hint.show(window));
        let is_wide = is_wide(window);
        let has = *self.has.get();
        let the_print = column()
            .child(self.print.show(window))
            .child(self.tuning.show(window))
            .when(has.outputs, |column| {
                column.child(self.outputs.show(window))
            })
            .when(has.lights, |column| column.child(self.lights.show(window)));
        let the_machine = column()
            .child(self.temperatures.clone())
            .child(self.moves.show(window))
            .when(has.macros, |column| column.child(self.macros.show(window)));

        let cards = div().flex().gap(px(GAP)).map(|page| {
            if is_wide {
                page.items_start()
                    .child(the_print.flex_none().w(relative(0.41)))
                    .child(the_machine.flex_1())
            } else {
                page.flex_col()
                    .child(the_print.w_full())
                    .child(the_machine.w_full())
            }
        });

        column().children(hint).child(cards)
    }
}

fn is_wide(window: &Window) -> bool {
    window.viewport_size().width >= px(TWO_COLUMNS_FROM)
}

pub fn follow_what_there_is<Card: 'static, Row: Render, Known: Clone + PartialEq>(
    rows: &mut Vec<Kept<Row>>,
    all: &[Known],
    known_by: fn(&Row) -> &Known,
    mut make: impl FnMut(Known, &mut Context<Row>) -> Row,
    cx: &mut Context<Card>,
) {
    let is_the_same = rows
        .iter()
        .map(|row| known_by(row.view().read(cx)))
        .eq(all.iter());

    if is_the_same {
        return;
    }

    let mut kept = std::mem::take(rows);

    rows.extend(all.iter().map(|wanted| {
        let place = kept
            .iter()
            .position(|row| known_by(row.view().read(cx)) == wanted);

        if let Some(index) = place {
            return kept.swap_remove(index);
        }

        let row = cx.new(|cx| make(wanted.clone(), cx));

        Kept::inside(row, cx)
    }));
}

fn grid(columns: u16, cells: impl IntoIterator<Item = impl IntoElement>) -> Div {
    div()
        .grid()
        .grid_cols(columns)
        .children(cells.into_iter().map(|cell| div().min_w_0().child(cell)))
}

fn fold(button: Button) -> impl IntoElement {
    div()
        .flex()
        .ml(px(-BUTTON_INSET))
        .child(button.look(Look::Bare))
}

fn column() -> Div {
    div().flex().flex_col().min_w_0().gap(px(GAP))
}

pub fn old_tag(skin: Skin) -> impl IntoElement {
    div()
        .pr(px(8.0))
        .text_size(px(13.0))
        .text_color(skin.warning)
        .child("Not up to date")
}
