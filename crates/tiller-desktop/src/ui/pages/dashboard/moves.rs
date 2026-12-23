use gpui::{
    Context, Entity, IntoElement, Render, Role, SharedString, StyleRefinement, Window, div,
    prelude::*, px,
};
use tiller_client::{Action, Axis, Homing, Readiness, ShownAxis, Strides};

use super::{old_tag, strides::StepButtons};
use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        fonts::MONO,
        parts::{button::Look, card::Card, choice::Choice},
        skin::Skin,
    },
};

const ROW: f32 = 36.0;
const STEP: f32 = 64.0;
const HOME: f32 = 72.0;

pub struct MoveCard {
    readiness: Watch<SharedString>,
    is_old: Watch<bool>,
    across_the_bed: Group,
    up_and_down: Group,
    home_all: Entity<ActionButton>,
    #[cfg(test)]
    pub times_drawn: usize,
}

struct Group {
    id: &'static str,
    strides: Strides,
    chosen: usize,
    rows: Vec<Entity<AxisRow>>,
}

pub struct AxisRow {
    axis: Axis,
    shown: Watch<ShownAxis>,
    steps: StepButtons,
    home: Entity<ActionButton>,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl MoveCard {
    pub fn new(controls: &Controls, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;

        Self {
            readiness: Watch::new(connection, Feed::Printer, cx, |session| {
                Readiness::to_move(session).to_string().into()
            }),
            is_old: Watch::new(connection, Feed::Printer, cx, |session| {
                session.known().old_since.is_some()
            }),
            across_the_bed: Group::of("across-the-bed", &[Axis::X, Axis::Y], controls, cx),
            up_and_down: Group::of("up-and-down", &[Axis::Z], controls, cx),
            home_all: cx.new(|cx| {
                ActionButton::new(controls.clone(), Action::Home(Homing::All), Look::Plain, cx)
            }),
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    #[cfg(test)]
    pub fn rows(&self) -> impl Iterator<Item = &Entity<AxisRow>> {
        self.across_the_bed
            .rows
            .iter()
            .chain(&self.up_and_down.rows)
    }
}

impl Group {
    fn of(
        id: &'static str,
        axes: &[Axis],
        controls: &Controls,
        cx: &mut Context<MoveCard>,
    ) -> Self {
        let strides = Strides::along(axes[0]);

        Self {
            id,
            chosen: strides.usual,
            strides,
            rows: axes
                .iter()
                .map(|&axis| cx.new(|cx| AxisRow::new(controls, axis, cx)))
                .collect(),
        }
    }

    fn choose(&mut self, chosen: usize, cx: &mut Context<MoveCard>) {
        for row in &self.rows {
            row.update(cx, |row, cx| {
                row.steps.choose(chosen, cx);
                cx.notify();
            });
        }

        self.chosen = chosen;
        cx.notify();
    }

    fn show(
        &self,
        card: Entity<MoveCard>,
        this_one: fn(&mut MoveCard) -> &mut Self,
    ) -> impl IntoIterator<Item = gpui::AnyElement> {
        let choice = Choice::new(
            self.id,
            self.strides.label,
            self.strides.sizes(),
            self.chosen,
            move |chosen, _, cx| {
                card.update(cx, |card, cx| this_one(card).choose(chosen, cx));
            },
        );
        let rows = self.rows.iter().map(|row| {
            row.clone()
                .cached(StyleRefinement::default().w_full().h(px(ROW)))
                .into_any_element()
        });

        std::iter::once(choice.into_any_element()).chain(rows)
    }
}

impl Render for MoveCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);

        Card::new("Move")
            .when(*self.is_old.get(), |card| card.tool(old_tag(skin)))
            .children(
                self.across_the_bed
                    .show(cx.entity(), |card| &mut card.across_the_bed),
            )
            .children(
                self.up_and_down
                    .show(cx.entity(), |card| &mut card.up_and_down),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .min_w_0()
                            .text_color(skin.muted)
                            .child(self.readiness.get().clone()),
                    )
                    .child(self.home_all.clone()),
            )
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
            steps: StepButtons::new(controls, Strides::along(axis), cx),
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
        let button = |width: f32, button: &Entity<ActionButton>| {
            div().flex_none().w(px(width)).child(button.clone())
        };

        div()
            .id("axis")
            .role(Role::Group)
            .aria_label(format!("{}: {}", self.axis, shown.position))
            .size_full()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .flex_none()
                    .w(px(20.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(self.axis.to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_family(MONO)
                    .text_size(px(18.0))
                    .when(!is_certain, |position| position.text_color(skin.muted))
                    .child(shown.position.clone()),
            )
            .child(button(STEP, &self.steps.back).font_family(MONO))
            .child(button(STEP, &self.steps.forth).font_family(MONO))
            .child(button(HOME, &self.home))
    }
}
