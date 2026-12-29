mod arranger;
mod chart;
mod extrude_and_tune;
mod filament;
mod leave_out;
mod lights;
mod macros;
mod moves;
mod outputs;
mod print;
mod sensors;
mod setup_hint;
mod spool;
mod strides;
mod temperatures;

use gpui::{
    AnyElement, Context, Div, Entity, FocusHandle, IntoElement, Point, Render, ScrollHandle,
    Window, div, prelude::*, px, relative,
};
use tiller_client::{Arranging, ColumnWidth, DashboardCard, Icon, ShownDashboard};

use self::{
    arranger::Arranger, extrude_and_tune::ExtrudeAndTuneCard, lights::LightsCard,
    macros::MacrosCard, moves::MoveCard, outputs::OutputsCard, print::PrintCard,
    setup_hint::SetupHintCard, spool::SpoolCardView, temperatures::TemperaturesCard,
};
pub use self::{
    arranger::arranged_card,
    filament::filament_line,
    leave_out::part_line,
    print::what_follows,
    sensors::sensor_line,
    spool::{spool_face, spool_row},
};
use crate::{
    connection::{Feed, Watch},
    desk::Desk,
    ui::{
        controls::Controls,
        pages::{cameras::FirstCamera, viewer::ViewerDesk},
        parts::{
            button::{Button, Look},
            kept::Kept,
        },
        pressed::spend_the_key_down,
        skin::Skin,
    },
};

const TWO_COLUMNS_FROM: f32 = 1200.0;
const GAP: f32 = 16.0;
const BUTTON_INSET: f32 = 15.0;
const ONE_LINE_FROM: f32 = 320.0;

pub struct Dashboard {
    setup_hint: Kept<SetupHintCard>,
    print: Kept<PrintCard>,
    camera: Kept<FirstCamera>,
    tuning: Kept<ExtrudeAndTuneCard>,
    spool: Kept<SpoolCardView>,
    temperatures: Entity<TemperaturesCard>,
    moves: Kept<MoveCard>,
    outputs: Kept<OutputsCard>,
    lights: Kept<LightsCard>,
    macros: Kept<MacrosCard>,
    shown: Watch<ShownDashboard>,
    arranger: Option<Entity<Arranger>>,
    controls: Controls,
    scroll: ScrollHandle,
    arrange: FocusHandle,
}

impl Dashboard {
    pub fn new(
        controls: &Controls,
        desk: &Entity<Desk>,
        viewer: &ViewerDesk,
        scroll: ScrollHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let setup_hint = cx.new(|cx| SetupHintCard::new(controls, desk, cx));
        let print = cx.new(|cx| PrintCard::new(controls, viewer.clone(), cx));

        let camera = cx.new(|cx| FirstCamera::new(controls, desk, window, cx));
        let tuning = cx.new(|cx| ExtrudeAndTuneCard::new(controls, window, cx));
        let spool = cx.new(|cx| SpoolCardView::new(controls.clone(), cx));
        let moves = cx.new(|cx| MoveCard::new(controls, window, cx));
        let outputs = cx.new(|cx| OutputsCard::new(controls.clone(), cx));
        let lights = cx.new(|cx| LightsCard::new(controls.clone(), desk, cx));
        let macros = cx.new(|cx| MacrosCard::new(controls.clone(), desk.clone(), cx));

        Self {
            setup_hint: Kept::inside(setup_hint, cx),
            print: Kept::new(print, cx),
            camera: Kept::new(camera, cx),
            tuning: Kept::new(tuning, cx),
            spool: Kept::new(spool, cx),
            moves: Kept::new(moves, cx),
            outputs: Kept::new(outputs, cx),
            lights: Kept::new(lights, cx),
            macros: Kept::new(macros, cx),
            shown: Watch::new(&controls.connection, Feed::Printer, cx, ShownDashboard::of),
            temperatures: cx.new(|cx| TemperaturesCard::new(controls.clone(), cx)),
            arranger: None,
            controls: controls.clone(),
            scroll,
            arrange: cx.focus_handle().tab_stop(true),
        }
    }

    fn begin_to_arrange(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dashboard = cx.weak_entity();
        let on_done = move |window: &mut Window, cx: &mut gpui::App| {
            let _it_may_be_gone =
                dashboard.update(cx, |dashboard, cx| dashboard.has_arranged(window, cx));
        };
        let arranger = cx.new(|cx| Arranger::new(&self.controls, self.scroll.clone(), on_done, cx));

        self.controls.connection.read(cx).read_settings();
        self.scroll.set_offset(Point::default());
        spend_the_key_down(window, cx);
        arranger.update(cx, |arranger, cx| arranger.take_the_focus(window, cx));
        self.arranger = Some(arranger);
        cx.notify();
    }

    fn has_arranged(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.arranger = None;
        self.scroll.set_offset(Point::default());
        spend_the_key_down(window, cx);
        window.focus(&self.arrange, cx);
        cx.notify();
    }

    fn way_to_arrange(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let dashboard = cx.weak_entity();
        let arrange = Button::new("arrange", Arranging::OPEN)
            .spoken(Some(Arranging::TITLE.into()))
            .icon(Icon::Pencil)
            .look(Look::Bare)
            .focus(&self.arrange)
            .on_press(move |window, cx| {
                let _it_may_be_gone = dashboard.update(cx, |dashboard, cx| {
                    dashboard.begin_to_arrange(window, cx);
                });
            });

        div().flex().justify_end().child(arrange)
    }

    fn card(&self, card: DashboardCard, window: &Window) -> AnyElement {
        match card {
            DashboardCard::Print => self.print.show(window),
            DashboardCard::Camera => self.camera.show(window),
            DashboardCard::ExtrudeAndTune => self.tuning.show(window),
            DashboardCard::Spool => self.spool.show(window),
            DashboardCard::Outputs => self.outputs.show(window),
            DashboardCard::Lights => self.lights.show(window),
            DashboardCard::Temperatures => self.temperatures.clone().into_any_element(),
            DashboardCard::Moves => self.moves.show(window),
            DashboardCard::Macros => self.macros.show(window),
        }
    }

    #[cfg(test)]
    pub fn camera(&self) -> &Entity<FirstCamera> {
        self.camera.view()
    }

    #[cfg(test)]
    pub fn arranger(&self) -> Option<&Entity<Arranger>> {
        self.arranger.as_ref()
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
            filaments: temperatures
                .filaments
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

    #[cfg(test)]
    pub fn filament_entities(&self, cx: &gpui::App) -> Vec<gpui::EntityId> {
        self.temperatures
            .read(cx)
            .filaments
            .iter()
            .map(Entity::entity_id)
            .collect()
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
    pub filaments: Vec<usize>,
    pub outputs: Vec<usize>,
    pub lights: Vec<usize>,
    pub macros: Vec<usize>,
}

impl Render for Dashboard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(arranger) = &self.arranger {
            return arranger.clone().into_any_element();
        }

        let hint = self
            .setup_hint
            .view()
            .read(cx)
            .has_something_to_say()
            .then(|| self.setup_hint.show(window));

        let shown = self.shown.get();
        let is_beside = is_wide(window) && shown.is_in_two_columns();
        let share = f32::from(shown.width.twelfths()) / f32::from(ColumnWidth::WHOLE);

        let (leading, first) = match shown.first.split_first() {
            Some((DashboardCard::Print, rest)) if is_beside => {
                (Some(self.card(DashboardCard::Print, window)), rest)
            }

            _ => (None, &shown.first[..]),
        };
        let [first, second] = [first, &shown.second].map(|cards| {
            (!cards.is_empty())
                .then(|| column().children(cards.iter().map(|card| self.card(*card, window))))
        });
        let is_beside = is_beside && first.is_some();

        let cards = div().flex().gap(px(GAP)).map(|page| {
            if is_beside {
                page.items_start()
                    .children(first.map(|first| first.flex_none().w(relative(share))))
                    .children(second.map(Styled::flex_1))
            } else {
                page.flex_col()
                    .children(first.map(Styled::w_full))
                    .children(second.map(Styled::w_full))
            }
        });

        column()
            .children(hint)
            .children(leading)
            .child(cards)
            .child(self.way_to_arrange(cx))
            .into_any_element()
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

fn quiet_note(words: impl Into<gpui::SharedString>, skin: Skin) -> Div {
    div()
        .pr(px(8.0))
        .text_size(px(13.0))
        .text_color(skin.muted)
        .child(words.into())
}
