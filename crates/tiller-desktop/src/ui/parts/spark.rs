use gpui::{Bounds, IntoElement, PathBuilder, Pixels, Rgba, Window, canvas, point, prelude::*, px};
use tiller_client::{Plot, Stroke};

const THICK: f32 = 1.5;

#[allow(clippy::cast_possible_truncation)]
fn place([x, y]: [f64; 2], plot: Plot, area: Bounds<Pixels>) -> gpui::Point<Pixels> {
    let along = area.size.width * (x / plot.width) as f32;
    let down = area.size.height * (y / plot.height) as f32;

    area.origin + point(along, down)
}

fn draw(stroke: &Stroke, plot: Plot, area: Bounds<Pixels>, ink: Rgba, window: &mut Window) {
    let Some((first, others)) = stroke.split_first() else {
        return;
    };
    let mut path = PathBuilder::stroke(px(THICK));
    let begin = place(*first, plot, area);

    path.move_to(begin);

    for next in others {
        path.line_to(place(*next, plot, area));
    }

    if others.is_empty() {
        path.line_to(begin - point(px(THICK), px(0.0)));
    }

    if let Ok(path) = path.build() {
        window.paint_path(path, ink);
    }
}

pub fn spark(strokes: Vec<Stroke>, plot: Plot, ink: Rgba) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |area, (), window, _| {
            for stroke in &strokes {
                draw(stroke, plot, area, ink, window);
            }
        },
    )
    .size_full()
}
