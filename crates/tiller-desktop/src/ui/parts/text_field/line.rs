use std::{ops::Range, panic::Location};

use gpui::{
    App, Bounds, ContentMask, DispatchPhase, Element, ElementId, ElementInputHandler, Entity, Font,
    GlobalElementId, Hsla, InspectorElementId, LayoutId, MouseButton, MouseMoveEvent, MouseUpEvent,
    PaintQuad, Pixels, Point, ShapedLine, Style, TextAlign, TextRun, UnderlineStyle, Window, fill,
    point, px, relative, size,
};

use super::{Lettering, Painted, TextField};
use crate::ui::skin::Skin;

const CARET_WIDTH: Pixels = px(2.0);
const ROOM_AT_THE_END: Pixels = px(3.0);

pub struct Line {
    field: Entity<TextField>,
}

pub struct Drawing {
    line: ShapedLine,
    origin: Point<Pixels>,
    selection: Option<PaintQuad>,
    caret: Option<PaintQuad>,
    scrolled_by: Pixels,
}

impl Line {
    pub fn of(field: Entity<TextField>) -> Self {
        Self { field }
    }

    fn follow_the_pointer(&self, window: &mut Window) {
        let field = self.field.clone();

        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && field.read(cx).is_dragging {
                field.update(cx, |field, cx| {
                    if event.pressed_button == Some(MouseButton::Left) {
                        field.drag(event.position, window, cx);
                    } else {
                        field.is_dragging = false;
                    }
                });
            }
        });

        let field = self.field.clone();

        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                field.update(cx, |field, _| field.is_dragging = false);
            }
        });
    }
}

impl Element for Line {
    type RequestLayoutState = ();
    type PrepaintState = Option<Drawing>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();

        style.size.width = relative(1.0).into();
        style.size.height = window.line_height().into();

        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Drawing> {
        let skin = Skin::of(cx);
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());

        let field = self.field.read(cx);
        let is_empty = field.edit.content().is_empty();

        let (text, colour) = if is_empty {
            (field.placeholder.clone(), skin.muted.into())
        } else {
            (field.shown(), style.color)
        };

        let marked = field
            .marked
            .as_ref()
            .filter(|_| !is_empty)
            .map(|marked| field.as_shown(marked.start)..field.as_shown(marked.end));
        let runs = runs(text.len(), &style.font(), colour, marked.as_ref());
        let line = window
            .text_system()
            .shape_line(text, font_size, &runs, None);

        let caret_at = line.x_for_index(field.as_shown(field.edit.cursor()));
        let room = bounds.size.width - ROOM_AT_THE_END;

        let scrolled_by = scrolled_to_show(caret_at, line.width, room, field.scrolled_by);
        let inset = inset_for(field.lettering, line.width, bounds.size.width);

        let origin = point(bounds.left() + inset - scrolled_by, bounds.top());

        let selected = field.edit.selection();
        let selection = (!selected.is_empty()).then(|| {
            fill(
                Bounds::from_corners(
                    point(
                        origin.x + line.x_for_index(field.as_shown(selected.start)),
                        bounds.top(),
                    ),
                    point(
                        origin.x + line.x_for_index(field.as_shown(selected.end)),
                        bounds.bottom(),
                    ),
                ),
                skin.selection(),
            )
        });
        let caret_x = if is_empty { px(0.0) } else { caret_at };
        let caret = (field.is_caret_lit && !field.is_fixed).then(|| {
            fill(
                Bounds::new(
                    point(origin.x + caret_x, bounds.top()),
                    size(CARET_WIDTH, bounds.size.height),
                ),
                skin.accent,
            )
        });

        Some(Drawing {
            line,
            origin,
            selection,
            caret,
            scrolled_by,
        })
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        drawing: &mut Option<Drawing>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.field.read(cx).focus.clone();
        let input = ElementInputHandler::new(bounds, self.field.clone());

        window.handle_input(&focus, input, cx);
        self.follow_the_pointer(window);

        let Some(drawing) = drawing.take() else {
            return;
        };
        let line_height = window.line_height();

        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if let Some(selection) = drawing.selection {
                window.paint_quad(selection);
            }

            let painted = drawing.line.paint(
                drawing.origin,
                line_height,
                TextAlign::Left,
                None,
                window,
                cx,
            );

            if let Err(problem) = painted {
                eprintln!("tiller: a field's text could not be painted: {problem:#}");
            }

            if let Some(caret) = drawing.caret {
                window.paint_quad(caret);
            }
        });

        self.field.update(cx, |field, _| {
            field.scrolled_by = drawing.scrolled_by;
            field.painted = Some(Painted {
                line: drawing.line,
                bounds,
                starts_at: drawing.origin.x - bounds.left(),
            });
        });
    }
}

fn runs(length: usize, font: &Font, colour: Hsla, marked: Option<&Range<usize>>) -> Vec<TextRun> {
    let run = |length, underline| TextRun {
        len: length,
        font: font.clone(),
        color: colour,
        background_color: None,
        underline,
        strikethrough: None,
    };
    let Some(marked) = marked else {
        return vec![run(length, None)];
    };

    let underline = UnderlineStyle {
        thickness: px(1.0),
        color: Some(colour),
        wavy: false,
    };

    [
        run(marked.start, None),
        run(marked.len(), Some(underline)),
        run(length.saturating_sub(marked.end), None),
    ]
    .into_iter()
    .filter(|run| run.len > 0)
    .collect()
}

fn inset_for(lettering: Lettering, width: Pixels, bounds_width: Pixels) -> Pixels {
    let room = bounds_width - ROOM_AT_THE_END;

    match lettering {
        Lettering::Words | Lettering::Code => px(0.0),
        Lettering::Figures => (room - width).max(px(0.0)),
        Lettering::FiguresInTheMiddle => ((bounds_width - width) / 2.0)
            .min(room - width)
            .max(px(0.0)),
    }
}

fn scrolled_to_show(caret: Pixels, width: Pixels, room: Pixels, scrolled: Pixels) -> Pixels {
    let furthest = (width - room).max(px(0.0));

    scrolled
        .max(caret - room)
        .min(caret)
        .clamp(px(0.0), furthest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_text_scrolls_only_as_far_as_the_caret_needs() {
        let scrolled = |caret: f32, held: f32| {
            f32::from(scrolled_to_show(px(caret), px(300.0), px(100.0), px(held)))
        };

        assert!((scrolled(300.0, 0.0) - 200.0).abs() < f32::EPSILON);
        assert!((scrolled(250.0, 200.0) - 200.0).abs() < f32::EPSILON);
        assert!((scrolled(120.0, 200.0) - 120.0).abs() < f32::EPSILON);
        assert!(scrolled(0.0, 200.0).abs() < f32::EPSILON);
    }

    #[test]
    fn centred_figures_sit_in_the_whole_box_until_the_caret_needs_room() {
        let box_width = px(40.0);
        let room = box_width - ROOM_AT_THE_END;

        let origin_x = |width: f32, caret: f32| {
            let inset = inset_for(Lettering::FiguresInTheMiddle, px(width), box_width);
            let scrolled = scrolled_to_show(px(caret), px(width), room, px(0.0));

            f32::from(inset - scrolled)
        };

        assert!((origin_x(16.0, 16.0) - 12.0).abs() < f32::EPSILON);
        assert!((origin_x(36.0, 36.0) - 1.0).abs() < f32::EPSILON);
        assert!((origin_x(37.0, 37.0) - 0.0).abs() < f32::EPSILON);
        assert!((origin_x(60.0, 0.0) - 0.0).abs() < f32::EPSILON);
        assert!((origin_x(60.0, 60.0) - -23.0).abs() < f32::EPSILON);
    }
}
