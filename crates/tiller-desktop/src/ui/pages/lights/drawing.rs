use gpui::{
    Bounds, Context, IntoElement, Pixels, Render, Role, Window, canvas, div, point, prelude::*, px,
    quad, rgb, size,
};
use tiller_client::{DrawnMark, DrawnStrip, StripPicture};

use super::quiet;
use crate::ui::{parts::room::follow_the_width, skin::Skin};

const ROUNDING: f32 = 0.25;

pub struct StripDrawing {
    picture: Option<StripPicture>,
    drawn: DrawnStrip,
    width: Pixels,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl StripDrawing {
    pub fn new(picture: Option<StripPicture>) -> Self {
        Self {
            picture,
            drawn: DrawnStrip::default(),
            width: px(0.0),
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    pub fn show(&mut self, picture: Option<&StripPicture>, cx: &mut Context<Self>) {
        if self.picture.as_ref() != picture {
            self.picture = picture.cloned();
            self.lay_out(cx);
        }
    }

    fn follow(&mut self, width: Pixels, cx: &mut Context<Self>) {
        if (self.width - width).abs() > px(0.5) {
            self.width = width;
            self.lay_out(cx);
        }
    }

    fn lay_out(&mut self, cx: &mut Context<Self>) {
        self.drawn = self
            .picture
            .as_ref()
            .map_or_default(|picture| picture.laid_out(f64::from(f32::from(self.width))));
        cx.notify();
    }

    fn lights(&self, skin: Skin) -> impl IntoElement + use<> {
        let cells = self.drawn.cells.clone();
        let side = pixels(self.drawn.side);

        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                for cell in &cells {
                    let [red, green, blue] = cell.colour;
                    let corner = bounds.origin + point(pixels(cell.x), pixels(cell.y));

                    window.paint_quad(quad(
                        Bounds::new(corner, size(side, side)),
                        side * ROUNDING,
                        rgb(u32::from_be_bytes([0, red, green, blue])),
                        px(1.0),
                        skin.muted,
                        gpui::BorderStyle::default(),
                    ));
                }
            },
        )
        .absolute()
        .size_full()
    }
}

#[allow(clippy::cast_possible_truncation)]
fn pixels(length: f64) -> Pixels {
    px(length as f32)
}

fn mark(mark: &DrawnMark, skin: Skin) -> impl IntoElement + use<> {
    div()
        .absolute()
        .left(pixels(mark.x))
        .top(pixels(mark.y))
        .w(pixels(mark.width))
        .h(px(20.0))
        .pt(px(2.0))
        .border_t_2()
        .border_color(skin.muted)
        .overflow_hidden()
        .flex()
        .justify_center()
        .text_size(px(12.0))
        .line_height(px(16.0))
        .whitespace_nowrap()
        .children(mark.label.clone())
}

impl Render for StripDrawing {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let picture = self.picture.clone().unwrap_or_default();

        let parts = picture.parts.into_iter().map(|part| {
            div()
                .flex()
                .flex_wrap()
                .items_baseline()
                .gap_x(px(8.0))
                .child(quiet(part.number, skin))
                .child(part.name)
                .child(quiet(format!("{}: {}", part.range, part.shows), skin))
        });

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .id("strip")
                    .role(Role::Image)
                    .aria_label(picture.in_words)
                    .relative()
                    .w_full()
                    .h(pixels(self.drawn.height))
                    .child(follow_the_width(Self::follow, cx))
                    .child(self.lights(skin))
                    .children(self.drawn.marks.iter().map(|marked| mark(marked, skin))),
            )
            .children(parts)
            .children(picture.note.map(|note| quiet(note, skin)))
    }
}
