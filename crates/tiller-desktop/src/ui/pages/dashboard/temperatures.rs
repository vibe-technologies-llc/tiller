use gpui::{
    Context, Entity, IntoElement, Pixels, Render, Role, SharedString, StyleRefinement, Window, div,
    prelude::*, px,
};
use tiller_client::{
    Blank, DashboardCard, Preset, PresetRow, Session, ShownTemperature, Thermal, Units,
};

use super::{
    chart::{self, TemperatureChart},
    old_tag,
    sensors::SensorList,
};
use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls, refusal_of},
        fonts::MONO,
        parts::{
            button::Look, card::Card, empty::Empty, icon::Icon, room::follow_the_width,
            target_field::TargetField, tooltip::Tooltip,
        },
        skin::Skin,
    },
};

const SETTABLE_ROW: f32 = 48.0;
const SETTABLE_IN_TWO_LINES: f32 = 92.0;
const WATCHED_ROW: f32 = 36.0;
const NARROW: f32 = 480.0;
const PROBLEM: f32 = 24.0;
const GAP: f32 = 12.0;
const SWATCH: f32 = 12.0;
const OFF: f32 = 56.0;

pub struct TemperaturesCard {
    controls: Controls,
    thermals: Watch<Vec<Thermal>>,
    blank: Watch<Blank>,
    is_old: Watch<bool>,
    presets: Watch<Vec<PresetRow>>,
    pub preset_buttons: Vec<(PresetRow, Entity<ActionButton>)>,
    pub chart: Entity<TemperatureChart>,
    pub rows: Vec<Entity<ThermalRow>>,
    pub sensors: Entity<SensorList>,
    sensors_height: Pixels,
    is_narrow: bool,
}

pub struct ThermalRow {
    thermal: Thermal,
    units: Watch<Units>,
    shown: Watch<ShownTemperature>,
    setting: Option<Setting>,
    is_narrow: bool,
    #[cfg(test)]
    pub times_drawn: usize,
}

struct Setting {
    field: Entity<TargetField>,
    off: Entity<ActionButton>,
    refused: Watch<Option<SharedString>>,
}

impl TemperaturesCard {
    pub fn new(controls: Controls, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;
        let sensors = cx.new(|cx| SensorList::new(connection, cx));

        cx.observe(&sensors, |card, sensors, cx| {
            let height = sensors.read(cx).height();

            if card.sensors_height != height {
                card.sensors_height = height;
                cx.notify();
            }
        })
        .detach();

        Self {
            thermals: Watch::new(connection, Feed::Printer, cx, Thermal::all),
            blank: Watch::new(connection, Feed::Printer, cx, Blank::without_temperatures),
            is_old: Watch::new(connection, Feed::Printer, cx, |session| {
                session.known().old_since.is_some()
            }),
            presets: Watch::new(connection, Feed::Printer, cx, PresetRow::all),
            preset_buttons: Vec::new(),
            chart: cx.new(|cx| TemperatureChart::new(connection.clone(), cx)),
            rows: Vec::new(),
            sensors_height: sensors.read(cx).height(),
            sensors,
            is_narrow: false,
            controls,
        }
    }

    fn follow_the_thermals(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let thermals = self.thermals.get();
        let is_the_same = self
            .rows
            .iter()
            .map(|row| &row.read(cx).thermal)
            .eq(thermals.iter());

        if is_the_same {
            return;
        }

        let mut kept = std::mem::take(&mut self.rows);

        self.rows = thermals
            .iter()
            .map(|thermal| {
                let known = kept.iter().position(|row| row.read(cx).thermal == *thermal);

                match known {
                    Some(index) => kept.swap_remove(index),

                    None => cx.new(|cx| {
                        ThermalRow::new(&self.controls, thermal.clone(), self.is_narrow, window, cx)
                    }),
                }
            })
            .collect();
    }
}

impl TemperaturesCard {
    fn fit_into(&mut self, width: Pixels, cx: &mut Context<Self>) {
        let is_narrow = width < px(NARROW);

        if self.is_narrow == is_narrow {
            return;
        }

        self.is_narrow = is_narrow;
        self.chart
            .update(cx, |chart, cx| chart.squeeze(is_narrow, cx));

        for row in &self.rows {
            row.update(cx, |row, cx| {
                row.is_narrow = is_narrow;
                cx.notify();
            });
        }

        cx.notify();
    }

    fn follow_the_presets(&mut self, cx: &mut Context<Self>) {
        let mut kept = std::mem::take(&mut self.preset_buttons);

        self.preset_buttons = self
            .presets
            .get()
            .iter()
            .map(|preset| {
                if let Some(index) = kept.iter().position(|(known, _)| known == preset) {
                    return kept.swap_remove(index);
                }

                let button = cx.new(|cx| {
                    let press = preset.press.clone();

                    ActionButton::new(self.controls.clone(), press, Look::Plain, cx)
                        .named(preset.name.clone(), preset.spoken.clone())
                });

                (preset.clone(), button)
            })
            .collect();
    }

    fn shown_presets(&self) -> Option<impl IntoElement + use<>> {
        let buttons: Vec<_> = self
            .preset_buttons
            .iter()
            .map(|(_, button)| button.clone())
            .collect();

        (!buttons.is_empty()).then(|| {
            div()
                .id("presets")
                .role(Role::Group)
                .aria_label(Preset::TITLE)
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .children(buttons)
        })
    }
}

impl Render for TemperaturesCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_the_thermals(window, cx);
        self.follow_the_presets(cx);

        let skin = Skin::of(cx);

        if self.rows.is_empty() && self.sensors.read(cx).is_empty() {
            let blank = *self.blank.get();

            return Card::new(DashboardCard::Temperatures.title())
                .child(Empty::new(Icon::Waiting, blank.title, blank.words).in_a_card());
        }

        let is_old = *self.is_old.get();
        let rows = self.rows.iter().enumerate().map(|(index, row)| {
            let height = row.read(cx).height(cx);

            div()
                .when(index > 0, |line| {
                    line.border_t_1().border_color(skin.border)
                })
                .child(
                    row.clone()
                        .cached(StyleRefinement::default().w_full().h(height)),
                )
        });
        let chart = self.chart.clone().cached(
            StyleRefinement::default()
                .w_full()
                .h(px(chart::WHOLE_HEIGHT)),
        );

        Card::new(DashboardCard::Temperatures.title())
            .when(is_old, |card| card.tool(old_tag(skin)))
            .child(chart)
            .children(self.shown_presets())
            .child(
                div()
                    .id("thermals")
                    .role(Role::List)
                    .aria_label("Heaters and sensors")
                    .relative()
                    .child(follow_the_width(Self::fit_into, cx))
                    .flex()
                    .flex_col()
                    .children(rows),
            )
            .when(!self.sensors.read(cx).is_empty(), |card| {
                card.child(
                    self.sensors.clone().cached(
                        StyleRefinement::default()
                            .w_full()
                            .h(self.sensors.read(cx).height()),
                    ),
                )
            })
    }
}

impl ThermalRow {
    fn new(
        controls: &Controls,
        thermal: Thermal,
        is_narrow: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let object = thermal.object.clone();
        let shown = Watch::new(
            &controls.connection,
            Feed::Object(object.clone()),
            cx,
            move |session| ShownTemperature::of(session, &object),
        );
        let setting = Setting::of(controls, &thermal, shown.get().target, window, cx);

        cx.observe_self(Self::pass_on).detach();

        let mut row = Self {
            thermal,
            units: Watch::new(&controls.connection, Feed::Printer, cx, Session::units),
            shown,
            setting,
            is_narrow,
            #[cfg(test)]
            times_drawn: 0,
        };

        row.pass_on(cx);
        row
    }

    fn pass_on(&mut self, cx: &mut Context<Self>) {
        let Some(Setting {
            field,
            off,
            refused,
        }) = &self.setting
        else {
            return;
        };
        let (target, is_on) = {
            let shown = self.shown.get();

            (shown.target, shown.is_on)
        };
        let refused = refused.get().clone();
        let degrees = self.units.get().degrees;

        field.update(cx, |field, cx| {
            field.measure_in(degrees, cx);
            field.report(target, cx);
            field.refuse(refused, cx);
        });
        off.update(cx, |off, cx| {
            off.dress(if is_on { Look::Plain } else { Look::Bare }, cx);
        });
    }

    fn height(&self, cx: &gpui::App) -> Pixels {
        let Some(setting) = &self.setting else {
            return px(WATCHED_ROW);
        };
        let problem = if setting.field.read(cx).has_a_problem() {
            PROBLEM
        } else {
            0.0
        };

        let lines = if self.is_narrow {
            SETTABLE_IN_TWO_LINES
        } else {
            SETTABLE_ROW
        };

        px(lines + problem)
    }
}

impl Setting {
    fn of(
        controls: &Controls,
        thermal: &Thermal,
        target: f64,
        window: &mut Window,
        cx: &mut Context<ThermalRow>,
    ) -> Option<Self> {
        let scale = thermal.scale?;
        let off = thermal.set_to(0.0);
        let connection = controls.connection.clone();
        let entered = thermal.clone();
        let enter = move |celsius, cx: &mut gpui::App| {
            connection.update(cx, |connection, cx| {
                connection.press(&entered.set_to(celsius), cx)
            })
        };

        Some(Self {
            refused: refusal_of(&controls.connection, off.clone(), cx),
            field: cx
                .new(|cx| TargetField::new(thermal.name.clone(), target, scale, enter, window, cx)),
            off: cx.new(|cx| {
                ActionButton::new(controls.clone(), off, Look::Bare, cx)
                    .named("Off", format!("Turn {} off", thermal.name))
            }),
        })
    }
}

impl Render for ThermalRow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let shown = self.shown.get();
        let name = SharedString::from(self.thermal.name.clone());

        let ink = match (shown.is_old, shown.is_on) {
            (true, _) => skin.muted,
            (false, true) => skin.heat,
            (false, false) => skin.text,
        };
        let (field, off) = self
            .setting
            .as_ref()
            .map(|setting| (setting.field.clone(), setting.off.clone()))
            .unzip();

        let is_in_two_lines = self.is_narrow && field.is_some();
        let line = || div().w_full().flex().items_center().gap(px(GAP));

        let read = [
            swatch(self.thermal.line, skin).into_any_element(),
            div()
                .id("thermal-name")
                .flex_1()
                .min_w_0()
                .truncate()
                .tooltip(Tooltip::build(name.clone(), None))
                .when(shown.is_old, |name| name.text_color(skin.muted))
                .child(name.clone())
                .into_any_element(),
            div()
                .flex_none()
                .w(px(76.0))
                .text_right()
                .font_family(MONO)
                .text_color(ink)
                .child(shown.temperature.clone())
                .into_any_element(),
            div()
                .flex_none()
                .w(px(if self.is_narrow { OFF } else { 44.0 }))
                .text_right()
                .font_family(MONO)
                .text_size(px(12.0))
                .text_color(skin.muted)
                .children(shown.power.clone())
                .into_any_element(),
        ];
        let off = div()
            .flex_none()
            .w(px(OFF))
            .flex()
            .justify_end()
            .children(off);

        let row = div()
            .id("thermal")
            .role(Role::ListItem)
            .aria_label(format!("{name}: {}", shown.temperature))
            .size_full()
            .whitespace_nowrap();

        if is_in_two_lines {
            return row
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(6.0))
                .child(line().children(read))
                .child(
                    line()
                        .pl(px(SWATCH + GAP))
                        .child(div().flex_1().min_w_0().children(field))
                        .child(off),
                );
        }

        row.flex()
            .items_center()
            .gap(px(GAP))
            .children(read)
            .when(!self.is_narrow, |row| {
                row.child(div().flex_none().w(px(148.0)).children(field))
                    .child(off)
            })
    }
}

pub fn swatch(line: Option<usize>, skin: Skin) -> impl IntoElement {
    div()
        .flex_none()
        .w(px(SWATCH))
        .h(px(4.0))
        .rounded(px(2.0))
        .when_some(line, |mark, colour| mark.bg(skin.line(colour)))
}
