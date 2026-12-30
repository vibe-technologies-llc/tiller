use gpui::{
    Context, Entity, FontWeight, IntoElement, Pixels, Render, Role, SharedString, StyleRefinement,
    Window, div, prelude::*, px,
};
use tiller_client::{
    Blank, DashboardCard, FilamentSensor, Preset, PresetRow, Session, ShownTemperature, Thermal,
    Units,
};

use super::{
    chart::{self, TemperatureChart},
    filament::{self, FilamentRow},
    grid, old_tag,
    sensors::SensorList,
};
use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls, refusal_of},
        fonts::EvenFigures as _,
        parts::{
            button::Look, card::Card, empty::Empty, icon::Icon, room::follow_the_width,
            target_field::TargetField, tooltip::Tooltip,
        },
        skin::Skin,
    },
};

const SETTABLE: f32 = 66.0;
const WATCHED_ROW: f32 = 36.0;
const TARGET: f32 = 104.0;
const LEAST_TARGET: f32 = 97.0;
const NARROW: f32 = 480.0;
const PROBLEM: f32 = 24.0;
const GAP: f32 = 12.0;
const SWATCH: f32 = 12.0;

pub struct TemperaturesCard {
    controls: Controls,
    thermals: Watch<Vec<Thermal>>,
    blank: Watch<Blank>,
    is_old: Watch<bool>,
    presets: Watch<Vec<PresetRow>>,
    filament_objects: Watch<Vec<String>>,
    pub preset_buttons: Vec<(PresetRow, Entity<ActionButton>)>,
    pub chart: Entity<TemperatureChart>,
    pub rows: Vec<Entity<ThermalRow>>,
    pub sensors: Entity<SensorList>,
    pub filaments: Vec<Entity<FilamentRow>>,
    sensors_height: Pixels,
    is_narrow: bool,
}

pub struct ThermalRow {
    thermal: Thermal,
    units: Watch<Units>,
    shown: Watch<ShownTemperature>,
    setting: Option<Setting>,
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
            filament_objects: Watch::new(connection, Feed::Printer, cx, |session| {
                FilamentSensor::all(session)
                    .into_iter()
                    .map(|sensor| sensor.object)
                    .collect()
            }),
            preset_buttons: Vec::new(),
            chart: cx.new(|cx| TemperatureChart::new(connection.clone(), cx)),
            rows: Vec::new(),
            sensors_height: sensors.read(cx).height(),
            sensors,
            filaments: Vec::new(),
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

                    None => {
                        cx.new(|cx| ThermalRow::new(&self.controls, thermal.clone(), window, cx))
                    }
                }
            })
            .collect();
    }

    fn follow_the_filament_sensors(&mut self, cx: &mut Context<Self>) {
        let objects = self.filament_objects.get();
        let is_the_same = self
            .filaments
            .iter()
            .map(|row| row.read(cx).object())
            .eq(objects.iter().map(String::as_str));

        if is_the_same {
            return;
        }

        let mut kept = std::mem::take(&mut self.filaments);

        self.filaments = objects
            .iter()
            .map(|object| {
                let known = kept
                    .iter()
                    .position(|row| row.read(cx).object() == object.as_str());

                match known {
                    Some(index) => kept.swap_remove(index),
                    None => cx.new(|cx| FilamentRow::new(&self.controls, object.clone(), cx)),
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
        self.follow_the_filament_sensors(cx);

        let skin = Skin::of(cx);
        let has_readings = !self.rows.is_empty() || !self.sensors.read(cx).is_empty();
        let has_filaments = !self.filaments.is_empty();

        if !has_readings && !has_filaments {
            let blank = *self.blank.get();

            return Card::new(DashboardCard::Temperatures.title())
                .child(Empty::new(Icon::Waiting, blank.title, blank.words).in_a_card());
        }

        let is_old = *self.is_old.get();
        let (set, watched): (Vec<_>, Vec<_>) = self
            .rows
            .iter()
            .partition(|row| row.read(cx).setting.is_some());
        let group = |label: &'static str, rows: Vec<&Entity<ThermalRow>>, columns: u16| {
            let cells = rows.into_iter().map(|row| {
                let height = row.read(cx).height(cx);

                row.clone()
                    .cached(StyleRefinement::default().w_full().h(height))
            });

            grid(columns, cells)
                .id(label)
                .role(Role::List)
                .aria_label(label)
                .gap_x(px(20.0))
        };
        let has_watched_ones = !watched.is_empty();
        let abreast = readings_abreast(watched.len(), self.is_narrow);

        let heaters = group("Heaters", set, if self.is_narrow { 1 } else { 2 }).gap_y(px(12.0));
        let watched = group("Sensors", watched, abreast);

        let chart = self.chart.clone().cached(
            StyleRefinement::default()
                .w_full()
                .h(px(chart::WHOLE_HEIGHT)),
        );
        let has_others = !self.sensors.read(cx).is_empty();
        let others = self.sensors.clone().cached(
            StyleRefinement::default()
                .w_full()
                .h(self.sensors.read(cx).height()),
        );
        let filaments = self.filaments.iter().map(|row| {
            row.clone()
                .cached(StyleRefinement::default().w_full().h(px(filament::ROW)))
        });

        Card::new(DashboardCard::Temperatures.title())
            .when(is_old, |card| card.tool(old_tag(skin)))
            .when(has_readings, |card| {
                card.child(
                    div()
                        .relative()
                        .child(follow_the_width(Self::fit_into, cx))
                        .child(heaters),
                )
                .children(self.shown_presets())
                .child(chart)
                .when(has_watched_ones || has_others, |card| {
                    card.child(
                        div()
                            .flex()
                            .flex_col()
                            .when(has_watched_ones, |readings| readings.child(watched))
                            .when(has_others, |readings| readings.child(others)),
                    )
                })
            })
            .when(has_filaments, |card| {
                card.child(
                    div()
                        .id("filament-sensors")
                        .debug_selector(|| "filament-sensors".to_owned())
                        .role(Role::List)
                        .aria_label(FilamentSensor::TITLE)
                        .w_full()
                        .flex()
                        .flex_col()
                        .children(filaments),
                )
            })
    }
}

impl ThermalRow {
    fn new(
        controls: &Controls,
        thermal: Thermal,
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

        px(SETTABLE + problem)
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
        let is_settable = self.setting.is_some();
        let row = div()
            .id("thermal")
            .role(Role::ListItem)
            .aria_label(format!("{name}: {}", shown.temperature))
            .size_full()
            .whitespace_nowrap();
        let named = div()
            .flex()
            .items_center()
            .gap(px(GAP))
            .child(swatch(self.thermal.line, skin))
            .child(
                div()
                    .id("thermal-name")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .tooltip(Tooltip::build(name.clone(), None))
                    .when(is_settable, |name| {
                        name.text_size(px(13.0)).text_color(skin.muted)
                    })
                    .when(shown.is_old, |name| name.text_color(skin.muted))
                    .child(name.clone()),
            );

        let temperature = div()
            .even_figures()
            .whitespace_nowrap()
            .when(is_settable, |now| now.font_weight(FontWeight::SEMIBOLD))
            .text_color(ink)
            .child(shown.temperature.clone());

        let Some(Setting { field, off, .. }) = &self.setting else {
            return row
                .flex()
                .items_center()
                .border_t_1()
                .border_color(skin.border)
                .child(named.flex_1().min_w_0().child(temperature.flex_none()));
        };

        row.flex()
            .flex_col()
            .gap(px(4.0))
            .child(named.h(px(20.0)).children(shown.power.clone().map(|power| {
                div()
                    .flex_none()
                    .even_figures()
                    .text_size(px(12.0))
                    .text_color(skin.muted)
                    .child(power)
            })))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(4.0))
                    .child(
                        temperature
                            .flex_grow(1.0)
                            .flex_shrink_0()
                            .text_size(px(24.0))
                            .line_height(px(36.0)),
                    )
                    .child(
                        div()
                            .flex_shrink(1.0)
                            .min_w(px(LEAST_TARGET))
                            .w(px(TARGET))
                            .child(field.clone()),
                    )
                    .child(off.clone()),
            )
    }
}

fn readings_abreast(count: usize, is_narrow: bool) -> u16 {
    match (count, is_narrow) {
        (0 | 1, _) => 1,
        (2, _) | (_, true) => 2,
        (_, false) => 3,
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

#[cfg(test)]
mod tests {
    use super::readings_abreast;

    #[test]
    fn a_reading_alone_has_the_whole_width_and_more_share_it() {
        let wide = [1, 2, 3, 7].map(|count| readings_abreast(count, false));
        let narrow = [1, 2, 3, 7].map(|count| readings_abreast(count, true));

        assert_eq!(wide, [1, 2, 3, 3]);
        assert_eq!(narrow, [1, 2, 2, 2]);
    }
}
