use std::time::Duration;

use gpui::{
    AnyElement, Bounds, Context, Entity, FocusHandle, IntoElement, KeyDownEvent, MouseMoveEvent,
    PathBuilder, Pixels, Render, Rgba, Role, Window, canvas, div, point, prelude::*, px, relative,
};
use tiller_client::{Chart, ChartLine, ChartMoment, Mark, Plot, Stroke, Topic};

use super::temperatures::swatch;
use crate::{
    connection::{Connection, Feed, Watch},
    ui::{fonts::MONO, parts::sight::KeepsInSight as _, skin::Skin},
};

pub const WHOLE_HEIGHT: f32 = 216.0;

const TOP: f32 = 10.0;
const HEIGHT: f32 = 180.0;
const LEVELS: f32 = 40.0;
const NAMES: f32 = 128.0;
const HALF_A_LABEL: f32 = 12.0;
const LINE_HEIGHT: f32 = 16.0;
const LABEL_WIDTH: f32 = 60.0;
const WIDTH_BEFORE_IT_IS_MEASURED: f32 = 480.0;
const MIDDLE: f64 = 0.5;
const LABEL: &str = "Temperatures of the last 20 minutes. The arrow keys read the curve.";

pub struct TemperatureChart {
    connection: Entity<Connection>,
    _newest: Watch<(Option<Duration>, u64)>,
    _is_old: Watch<bool>,
    area: Bounds<Pixels>,
    pointed: Option<f64>,
    focus: FocusHandle,
    is_narrow: bool,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl TemperatureChart {
    pub fn new(connection: Entity<Connection>, cx: &mut Context<Self>) -> Self {
        Self {
            _newest: Watch::new(
                &connection,
                Feed::Topic(Topic::Temperatures),
                cx,
                |session| {
                    (
                        session.temperatures().newest_at(),
                        session.sensors().revision(),
                    )
                },
            ),
            _is_old: Watch::new(&connection, Feed::Printer, cx, |session| {
                session.known().old_since.is_some()
            }),
            connection,
            area: Bounds::default(),
            pointed: None,
            focus: cx.focus_handle().tab_stop(true),
            is_narrow: false,
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    pub fn squeeze(&mut self, is_narrow: bool, cx: &mut Context<Self>) {
        self.is_narrow = is_narrow;
        cx.notify();
    }

    fn width(&self) -> f32 {
        match f32::from(self.area.size.width) {
            width if width >= 1.0 => width,
            _ => WIDTH_BEFORE_IT_IS_MEASURED,
        }
    }

    fn measured(&mut self, area: Bounds<Pixels>, cx: &mut Context<Self>) {
        let is_wider_or_narrower = self.area.size.width != area.size.width;

        self.area = area;

        if is_wider_or_narrower {
            cx.notify();
        }
    }

    fn point(&mut self, share: Option<f64>, cx: &mut Context<Self>) {
        if self.pointed != share {
            self.pointed = share;
            cx.notify();
        }
    }

    fn follow_the_pointer(
        &mut self,
        event: &MouseMoveEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let share = f64::from((event.position.x - self.area.left()) / self.area.size.width);

        self.point(share.is_finite().then(|| share.clamp(0.0, 1.0)), cx);
    }

    fn press_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let share = match event.keystroke.key.as_str() {
            "left" => Some(ChartMoment::stepped(self.pointed, -1.0)),
            "right" => Some(ChartMoment::stepped(self.pointed, 1.0)),
            "home" => Some(0.0),
            "end" => Some(1.0),
            "escape" if self.pointed.is_some() => None,
            _ => return,
        };

        cx.stop_propagation();
        self.point(share, cx);
    }

    fn curves(&self, chart: &Chart, skin: Skin, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.weak_entity();
        let grid = lines_of_the_grid(chart, self.width());
        let lines = chart.lines.clone();

        canvas(
            move |bounds, window, cx| {
                let view = view.clone();

                window.defer(cx, move |_, cx| {
                    let _the_chart_may_be_gone =
                        view.update(cx, |chart, cx| chart.measured(bounds, cx));
                });
            },
            move |bounds, (), window, _| {
                for stroke in &grid {
                    draw(
                        stroke,
                        bounds,
                        PathBuilder::stroke(px(1.0)),
                        skin.border,
                        window,
                    );
                }

                for line in &lines {
                    let colour = colour_of(line, skin);

                    for target in &line.targets {
                        let dashed = PathBuilder::stroke(px(1.0)).dash_array(&[px(4.0), px(4.0)]);

                        draw(target, bounds, dashed, colour, window);
                    }

                    for reading in &line.readings {
                        draw(
                            reading,
                            bounds,
                            PathBuilder::stroke(px(2.0)),
                            colour,
                            window,
                        );
                    }
                }
            },
        )
        .size_full()
        .into_any_element()
    }
}

fn colour_of(line: &ChartLine, skin: Skin) -> Rgba {
    skin.line(line.colour)
}

fn lines_of_the_grid(chart: &Chart, width: f32) -> Vec<Stroke> {
    let levels = chart
        .levels
        .iter()
        .map(|level| vec![[0.0, level.at], [f64::from(width), level.at]]);
    let moments = chart
        .moments
        .iter()
        .map(|moment| vec![[moment.at, 0.0], [moment.at, f64::from(HEIGHT)]]);

    levels.chain(moments).collect()
}

fn draw(
    stroke: &Stroke,
    bounds: Bounds<Pixels>,
    mut path: PathBuilder,
    colour: Rgba,
    window: &mut Window,
) {
    let place = |[x, y]: [f64; 2]| bounds.origin + point(pixels(x), pixels(y));

    let mut points = stroke.iter().copied().map(place);

    let Some(first) = points.next() else {
        return;
    };

    path.move_to(first);

    for next in points {
        path.line_to(next);
    }

    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

#[allow(clippy::cast_possible_truncation)]
fn pixels(length: f64) -> Pixels {
    px(length as f32)
}

fn level(mark: &Mark) -> AnyElement {
    div()
        .absolute()
        .right(px(8.0))
        .top(pixels(mark.at) - px(LINE_HEIGHT / 2.0))
        .child(mark.label.clone())
        .into_any_element()
}

fn moment(mark: &Mark) -> AnyElement {
    div()
        .absolute()
        .top(px(4.0))
        .left(pixels(mark.at) - px(LABEL_WIDTH / 2.0))
        .w(px(LABEL_WIDTH))
        .text_center()
        .child(mark.label.clone())
        .into_any_element()
}

fn name(line: &ChartLine, skin: Skin) -> AnyElement {
    div()
        .absolute()
        .left(px(8.0))
        .right_0()
        .top(pixels(line.name_at) - px(LINE_HEIGHT / 2.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_color(skin.text)
        .child(swatch(Some(line.colour), skin))
        .child(div().min_w_0().truncate().child(line.name.clone()))
        .into_any_element()
}

#[allow(clippy::cast_possible_truncation)]
fn hair(moment: &ChartMoment, skin: Skin) -> AnyElement {
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .left(relative(moment.share as f32))
        .w(px(1.0))
        .bg(skin.muted)
        .into_any_element()
}

fn readout(moment: &ChartMoment, skin: Skin) -> AnyElement {
    let values = moment.values.iter().map(|value| {
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(swatch(Some(value.colour), skin))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(value.name.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .font_family(MONO)
                    .child(value.temperature.clone()),
            )
    });

    div()
        .id("readout")
        .debug_selector(|| "readout".to_owned())
        .role(Role::Status)
        .aria_label(moment.in_words())
        .absolute()
        .top(px(8.0))
        .map(|readout| {
            if moment.share > MIDDLE {
                readout.left(px(8.0))
            } else {
                readout.right(px(8.0))
            }
        })
        .w(px(190.0))
        .max_w(relative(0.48))
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(skin.border)
        .bg(skin.raised)
        .text_color(skin.text)
        .child(div().text_color(skin.muted).child(moment.when.clone()))
        .children(values)
        .into_any_element()
}

impl Render for TemperatureChart {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let plot = Plot {
            width: f64::from(self.width()),
            height: f64::from(HEIGHT),
            span: Chart::SPAN,
        };
        let (chart, pointed) = self.connection.read(cx).read(|session| {
            let pointed = self
                .pointed
                .and_then(|share| ChartMoment::of(session, Chart::SPAN, share));

            (Chart::of(session, plot), pointed)
        });

        let area = div()
            .id("chart")
            .debug_selector(|| "chart".to_owned())
            .keeps_in_sight(&self.focus)
            .role(Role::Image)
            .aria_label(LABEL)
            .aria_description(chart.in_words())
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .rounded(px(2.0))
            .focus_visible(|area| skin.ring(area))
            .on_mouse_move(cx.listener(Self::follow_the_pointer))
            .on_hover(cx.listener(|chart, is_over: &bool, _, cx| {
                if !is_over {
                    chart.point(None, cx);
                }
            }))
            .on_key_down(cx.listener(Self::press_key))
            .child(self.curves(&chart, skin, cx))
            .children(pointed.as_ref().map(|moment| hair(moment, skin)))
            .children(pointed.as_ref().map(|moment| readout(moment, skin)));

        let names = div().relative().flex_none();
        let names = if self.is_narrow {
            names.w(px(HALF_A_LABEL))
        } else {
            names
                .w(px(NAMES))
                .children(chart.lines.iter().map(|line| name(line, skin)))
        };

        div()
            .size_full()
            .pt(px(TOP))
            .flex()
            .flex_col()
            .text_size(px(12.0))
            .line_height(px(LINE_HEIGHT))
            .text_color(skin.muted)
            .whitespace_nowrap()
            .child(
                div()
                    .flex()
                    .h(px(HEIGHT))
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .w(px(LEVELS))
                            .children(chart.levels.iter().map(level)),
                    )
                    .child(area)
                    .child(names),
            )
            .child(
                div()
                    .relative()
                    .ml(px(LEVELS))
                    .h(px(20.0))
                    .children(chart.moments.iter().map(moment)),
            )
    }
}
