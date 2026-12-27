use gpui::{
    AnyElement, Bounds, Context, Corners, FocusHandle, IntoElement, KeyDownEvent, MouseMoveEvent,
    Pixels, Render, Role, SharedString, Window, canvas, div, fill, point, prelude::*, px, relative,
    size,
};
use tiller_client::{Bar, BarSeries, Bars, Column, Mark};

use crate::ui::{fonts::EvenFigures as _, parts::sight::KeepsInSight as _, skin::Skin};

const TOP: f32 = 10.0;
const HEIGHT: f32 = 180.0;
const NAMES: f32 = 20.0;
const LEVELS: f32 = 56.0;
const LINE_HEIGHT: f32 = 16.0;
const LABEL_WIDTH: f32 = 60.0;
const ROUNDING: f32 = 4.0;
const RIM: f32 = 1.5;
const WIDTH_BEFORE_IT_IS_MEASURED: f32 = 480.0;

pub struct BarChart {
    label: SharedString,
    line: usize,
    series: BarSeries,
    area: Bounds<Pixels>,
    pointed: Option<usize>,
    focus: FocusHandle,
}

impl BarChart {
    pub fn new(
        label: impl Into<SharedString>,
        line: usize,
        series: BarSeries,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            label: label.into(),
            line,
            series,
            area: Bounds::default(),
            pointed: None,
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    pub fn show(&mut self, series: BarSeries, cx: &mut Context<Self>) {
        if self.series != series {
            self.series = series;
            self.pointed = None;
            cx.notify();
        }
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

    fn point(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        if self.pointed != index {
            self.pointed = index;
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

        self.point(self.series.index_at(share), cx);
    }

    fn press_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let index = match event.keystroke.key.as_str() {
            "left" => self.series.stepped(self.pointed, false),
            "right" => self.series.stepped(self.pointed, true),
            "home" => self.series.index_at(0.0),
            "end" => self.series.index_at(1.0),
            "escape" if self.pointed.is_some() => None,
            _ => return,
        };

        cx.stop_propagation();
        self.point(index, cx);
    }

    fn drawing(&self, drawn: &Bars, skin: Skin, cx: &mut Context<Self>) -> AnyElement {
        let chart = cx.weak_entity();
        let colour = skin.line(self.line);
        let levels: Vec<_> = drawn.levels.iter().map(|level| pixels(level.at)).collect();
        let bars = drawn.bars.clone();
        let pointed = self.pointed;

        canvas(
            move |bounds, window, cx| {
                let chart = chart.clone();

                window.defer(cx, move |_, cx| {
                    let _the_chart_may_be_gone =
                        chart.update(cx, |chart, cx| chart.measured(bounds, cx));
                });
            },
            move |area, (), window, _| {
                for level in &levels {
                    let line = Bounds::new(
                        point(area.left(), area.top() + *level),
                        size(area.size.width, px(1.0)),
                    );

                    window.paint_quad(fill(line, skin.border));
                }

                for (index, bar) in bars.iter().enumerate().filter(|(_, bar)| bar.height > 0.0) {
                    let quad = fill(place_of(*bar, area), colour).corner_radii(Corners {
                        top_left: px(ROUNDING),
                        top_right: px(ROUNDING),
                        ..Corners::default()
                    });

                    window.paint_quad(if pointed == Some(index) {
                        quad.border_widths(px(RIM)).border_color(skin.text)
                    } else {
                        quad
                    });
                }
            },
        )
        .size_full()
        .into_any_element()
    }
}

fn place_of(bar: Bar, area: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds::new(
        area.origin + point(pixels(bar.left), pixels(bar.top)),
        size(pixels(bar.width), pixels(bar.height)),
    )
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

fn name(mark: &Mark) -> AnyElement {
    div()
        .absolute()
        .top(px(4.0))
        .left(pixels(mark.at) - px(LABEL_WIDTH / 2.0))
        .w(px(LABEL_WIDTH))
        .text_center()
        .child(mark.label.clone())
        .into_any_element()
}

fn readout(column: &Column, is_late: bool, skin: Skin) -> AnyElement {
    div()
        .id("bar-readout")
        .debug_selector(|| "bar-readout".to_owned())
        .role(Role::Status)
        .aria_label(column.in_words())
        .absolute()
        .top(px(8.0))
        .map(|readout| {
            if is_late {
                readout.left(px(8.0))
            } else {
                readout.right(px(8.0))
            }
        })
        .max_w(relative(0.48))
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(skin.border)
        .bg(skin.raised)
        .child(column.when.clone())
        .child(
            div()
                .even_figures()
                .text_size(px(15.0))
                .line_height(px(22.0))
                .text_color(skin.text)
                .child(column.shown.clone()),
        )
        .child(column.note.clone())
        .into_any_element()
}

impl Render for BarChart {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let width = f64::from(self.width());
        let drawn = self.series.draw(width, f64::from(HEIGHT));

        let selector = format!("chart {}", self.label);
        let told = self.pointed.and_then(|index| {
            let is_late = drawn.bars.get(index)?.middle > width / 2.0;

            Some(readout(self.series.columns.get(index)?, is_late, skin))
        });

        let area = div()
            .id("bars")
            .debug_selector(|| selector)
            .keeps_in_sight(&self.focus)
            .role(Role::Image)
            .aria_label(format!(
                "{}. One bar for each {}. The arrow keys read them.",
                self.label, self.series.grain
            ))
            .aria_description(self.series.in_words())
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
            .child(self.drawing(&drawn, skin, cx))
            .children(told);

        div()
            .w_full()
            .h(px(TOP + HEIGHT + NAMES))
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
                            .children(drawn.levels.iter().map(level)),
                    )
                    .child(area),
            )
            .child(
                div()
                    .relative()
                    .ml(px(LEVELS))
                    .h(px(NAMES))
                    .children(drawn.names.iter().map(name)),
            )
    }
}
