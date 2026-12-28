use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, IntoElement, Pixels, Render, Role, SharedString,
    StyleRefinement, Window, div, prelude::*, px, size,
};
use tiller_client::{Action, Axis, DashboardCard, Homing, Readiness, ShownAxis, Strides};

use super::{
    old_tag, quiet_note,
    strides::{StepButtons, StrideField, problem_of},
};
use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        fonts::EvenFigures as _,
        parts::{
            button::Look, card::Card, icon::Icon, room::follow_the_width, text_field::Lettering,
        },
        skin::Skin,
    },
};

const ROW: f32 = 36.0;
const KEY: f32 = 48.0;
const GAP: f32 = 6.0;
const UNDER_PAD: f32 = 8.0;
const PAD: f32 = KEY * 3.0 + GAP * 2.0;
const PAD_GAP: f32 = 20.0;
const HALF_GAP: f32 = 32.0;
const MIN_PLACES: f32 = 212.0;
const NARROW: f32 = PAD * 2.0 + PAD_GAP + HALF_GAP + MIN_PLACES;

pub struct MoveCard {
    readiness: Watch<SharedString>,
    is_old: Watch<bool>,
    x: StepButtons,
    y: StepButtons,
    z: StepButtons,
    across_the_bed: Entity<StrideField>,
    up_and_down: Entity<StrideField>,
    rows: Vec<Entity<AxisRow>>,
    home_all: Entity<ActionButton>,
    is_narrow: bool,
    #[cfg(test)]
    pub times_drawn: usize,
}

pub struct AxisRow {
    axis: Axis,
    shown: Watch<ShownAxis>,
    home: Entity<ActionButton>,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl MoveCard {
    pub fn new(controls: &Controls, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;
        let [x, y, z] = Axis::ALL.map(|axis| {
            let strides = Strides::along(axis);
            let (back, forth) = match axis {
                Axis::X => (Icon::TurnLeft, Icon::TurnRight),
                Axis::Y | Axis::Z => (Icon::Down, Icon::Up),
            };

            StepButtons::new(controls, &strides.all[strides.usual], cx).drawn_as(back, forth, cx)
        });
        let field = |id, axis, window: &mut Window, cx: &mut Context<Self>| {
            let field = cx.new(|cx| {
                StrideField::new(
                    id,
                    Strides::along(axis),
                    Lettering::FiguresInTheMiddle,
                    controls,
                    window,
                    cx,
                )
            });

            cx.subscribe(&field, |card, _, _, cx| card.follow_the_strides(cx))
                .detach();
            field
        };

        Self {
            readiness: Watch::new(connection, Feed::Printer, cx, |session| {
                Readiness::to_move(session).to_string().into()
            }),
            is_old: Watch::new(connection, Feed::Printer, cx, |session| {
                session.known().old_since.is_some()
            }),
            x,
            y,
            z,
            across_the_bed: field("across-the-bed", Axis::X, window, cx),
            up_and_down: field("up-and-down", Axis::Z, window, cx),
            rows: Axis::ALL
                .map(|axis| cx.new(|cx| AxisRow::new(controls, axis, cx)))
                .into(),
            home_all: cx.new(|cx| {
                ActionButton::new(controls.clone(), Action::Home(Homing::All), Look::Plain, cx)
                    .filling()
            }),
            is_narrow: false,
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    #[cfg(test)]
    pub fn rows(&self) -> impl Iterator<Item = &Entity<AxisRow>> {
        self.rows.iter()
    }

    fn follow_the_strides(&mut self, cx: &mut Context<Self>) {
        for (axis, buttons, field) in [
            (Axis::X, &self.x, &self.across_the_bed),
            (Axis::Y, &self.y, &self.across_the_bed),
            (Axis::Z, &self.z, &self.up_and_down),
        ] {
            let field = field.read(cx);
            let stride = Strides::along(axis).of_size(field.stride().millimetres);
            let problem = field.problem().map(str::to_owned);

            buttons.follow(&stride, problem.as_deref(), cx);
        }

        cx.notify();
    }

    fn fit_into(&mut self, width: Pixels, cx: &mut Context<Self>) {
        let is_narrow = width < px(NARROW);

        if self.is_narrow != is_narrow {
            self.is_narrow = is_narrow;
            cx.notify();
        }
    }

    fn pads(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let press = |button: &Entity<ActionButton>| key().child(button.clone());
        let [across, up_and_down] = [&self.across_the_bed, &self.up_and_down].map(|field| {
            field.update(cx, |field, cx| {
                (
                    field.entry(size(px(KEY), px(KEY)), window, cx),
                    field.ready_ones(cx),
                )
            })
        });

        let across_the_bed = column()
            .items_center()
            .child(press(&self.y.forth))
            .child(
                line()
                    .child(press(&self.x.back))
                    .child(across.0)
                    .child(press(&self.x.forth)),
            )
            .child(press(&self.y.back));
        let up_and_down_it = column()
            .items_center()
            .child(press(&self.z.forth))
            .child(up_and_down.0)
            .child(press(&self.z.back));

        div()
            .flex()
            .flex_none()
            .gap(px(PAD_GAP))
            .child(named("X and Y, mm", across_the_bed, across.1, Skin::of(cx)))
            .child(named("Z, mm", up_and_down_it, up_and_down.1, Skin::of(cx)))
    }

    fn places(&self) -> Div {
        let row_height = if self.is_narrow { ROW } else { KEY };
        let rows: Vec<_> = self
            .rows
            .iter()
            .map(|row| {
                row.clone()
                    .cached(StyleRefinement::default().w_full().h(px(row_height)))
                    .into_any_element()
            })
            .collect();

        if self.is_narrow {
            div()
                .flex()
                .flex_col()
                .w_full()
                .gap(px(UNDER_PAD))
                .children(rows)
                .child(self.home_all.clone())
        } else {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(UNDER_PAD))
                .child(column().children(rows))
                .child(self.home_all.clone())
        }
    }
}

fn column() -> Div {
    div().flex().flex_col().gap(px(GAP))
}

fn line() -> Div {
    div().flex().gap(px(GAP))
}

fn key() -> Div {
    div().flex_none().size(px(KEY))
}

fn named(name: &'static str, pad: Div, ready_ones: AnyElement, skin: Skin) -> Div {
    div()
        .flex()
        .flex_col()
        .w(px(PAD))
        .gap(px(UNDER_PAD))
        .child(pad)
        .child(div().flex().items_center().h(px(ROW)).child(ready_ones))
        .child(
            div()
                .text_center()
                .text_size(px(12.0))
                .line_height(px(16.0))
                .text_color(skin.muted)
                .child(name),
        )
}

impl Render for MoveCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let places = self.places();
        let pad = self.pads(window, cx);

        let together = div().relative().w_full().flex().map(|together| {
            if self.is_narrow {
                together
                    .flex_col()
                    .gap(px(16.0))
                    .child(div().flex().justify_center().child(pad))
                    .child(places)
            } else {
                together
                    .items_start()
                    .gap(px(HALF_GAP))
                    .child(pad)
                    .child(places)
            }
        });

        Card::new(DashboardCard::Moves.title())
            .tool(quiet_note(self.readiness.get().clone(), skin))
            .when(*self.is_old.get(), |card| card.tool(old_tag(skin)))
            .child(together.child(follow_the_width(Self::fit_into, cx)))
            .children(problem_of(&self.across_the_bed, cx))
            .children(problem_of(&self.up_and_down, cx))
    }
}

impl AxisRow {
    fn new(controls: &Controls, axis: Axis, cx: &mut Context<Self>) -> Self {
        let home = Action::Home(Homing::One(axis));

        Self {
            axis,
            shown: Watch::new(&controls.connection, Feed::Printer, cx, move |session| {
                ShownAxis::of(session, axis)
            }),
            home: cx.new(|cx| {
                let spoken = home.label();

                ActionButton::new(controls.clone(), home, Look::Plain, cx)
                    .named("Home", spoken)
                    .filling()
            }),
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    #[cfg(test)]
    pub fn position(&self) -> String {
        self.shown.get().position.clone()
    }
}

impl Render for AxisRow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let shown = self.shown.get();
        let is_certain = shown.is_homed && !shown.is_old;

        let axis_selector = format!("axis {}", self.axis);
        let position_selector = format!("position {}", self.axis);

        div()
            .id("axis")
            .debug_selector(move || axis_selector.clone())
            .role(Role::Group)
            .aria_label(format!("{}: {}", self.axis, shown.position))
            .size_full()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(
                div()
                    .flex_none()
                    .w(px(12.0))
                    .text_color(skin.muted)
                    .child(self.axis.to_string()),
            )
            .child(
                div()
                    .debug_selector(move || position_selector.clone())
                    .flex_1()
                    .min_w_0()
                    .even_figures()
                    .whitespace_nowrap()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(18.0))
                    .when(!is_certain, |position| position.text_color(skin.muted))
                    .child(shown.position.clone()),
            )
            .child(div().flex_none().w(px(72.0)).child(self.home.clone()))
    }
}
