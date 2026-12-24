use std::{ops::Range, panic::Location, rc::Rc};

use gpui::{
    App, AvailableSpace, Bounds, ContentMask, CursorStyle, Element, ElementId, ElementInputHandler,
    Entity, Font, GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId, LayoutId,
    MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Rgba, ShapedLine, SharedString, Style,
    TextAlign, TextRun, UnderlineStyle, Window, fill, point, px, relative, size,
};
use tiller_client::{RowPart, ShownRow};

use super::{
    code::{Code, place_of_the_suggestions, width_of_the_suggestions},
    painted::{Painted, PaintedRow, ROW, TRACK, Written, length, thumb_within, times, track_of},
    pointer::Grip,
};
use crate::ui::skin::{CodeColours, Skin};

const CARET: Pixels = px(2.0);
const AROUND_THE_NUMBERS: Pixels = px(12.0);
const BEFORE_THE_WORDS: Pixels = px(8.0);
const BESIDE_THE_CARET: Pixels = px(24.0);
const FEWEST_NUMBERED: usize = 100;
const LONG: usize = 1024;
const SHAPED_AT_ONCE: usize = 256;
const ABOVE_THE_PAGE: usize = 15;
const FOUND: f32 = 0.28;
const USUAL_STRIDE: f32 = 0.6;
const BEFORE_THE_CUT: f32 = 2.0;

pub struct Lines {
    code: Entity<Code>,
}

struct Lettered<'a> {
    font: Font,
    size: Pixels,
    stride: Pixels,
    skin: Skin,
    colours: CodeColours,
    window: &'a Window,
}

struct DrawnRow {
    painted: PaintedRow,
    number: ShapedLine,
    is_here: bool,
    marked: Vec<PaintQuad>,
    cut: Option<ShapedLine>,
    caret: Option<Bounds<Pixels>>,
    composed: Option<Bounds<Pixels>>,
}

#[derive(Clone, Copy)]
struct Sheet {
    bounds: Bounds<Pixels>,
    words: Bounds<Pixels>,
    top: f64,
    aside: Pixels,
}

pub struct Drawing {
    rows: Vec<DrawnRow>,
    sheet: Sheet,
    caret: Option<Bounds<Pixels>>,
    composed: Option<Bounds<Pixels>>,
    thumb: Option<tiller_client::Thumb>,
    track: Hitbox,
}

impl Lines {
    pub fn of(code: Entity<Code>) -> Self {
        Self { code }
    }

    fn follow_the_pointer(&self, window: &mut Window) {
        let code = self.code.clone();

        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase.bubble() && code.read(cx).grip != Grip::Nothing {
                code.update(cx, |code, cx| code.drag(event, window, cx));
            }
        });

        let code = self.code.clone();

        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase.bubble() && code.read(cx).grip != Grip::Nothing {
                code.update(cx, Code::let_go);
            }
        });
    }
}

impl Lettered<'_> {
    fn run(&self, length: usize, colour: Hsla, underline: Option<UnderlineStyle>) -> TextRun {
        TextRun {
            len: length,
            font: self.font.clone(),
            color: colour,
            background_color: None,
            underline,
            strikethrough: None,
        }
    }

    fn plain(&self, text: impl Into<SharedString>, colour: Rgba) -> ShapedLine {
        let text = text.into();
        let run = self.run(text.len(), colour.into(), None);

        self.window
            .text_system()
            .shape_line(text, self.size, &[run], None)
    }

    fn underlined(&self, part: &RowPart) -> Option<UnderlineStyle> {
        match part.mistake {
            Some(tone) => Some(UnderlineStyle {
                thickness: px(1.0),
                color: Some(self.skin.tone(tone).into()),
                wavy: true,
            }),

            None => part.is_composed.then(|| UnderlineStyle {
                thickness: px(1.0),
                color: Some(self.skin.text.into()),
                wavy: false,
            }),
        }
    }

    fn written(&self, row: &ShownRow, parts: &[RowPart], in_sight: &Range<Pixels>) -> Written {
        let is_even = row.text.len() > LONG && row.text.is_ascii();
        let shaped = if is_even {
            in_columns(in_sight, self.stride, row.text.len())
        } else {
            0..row.text.len()
        };

        let runs: Vec<_> = parts
            .iter()
            .filter_map(|part| {
                let start = part.range.start.max(shaped.start);
                let length = part.range.end.min(shaped.end).checked_sub(start)?;

                (length > 0).then(|| {
                    self.run(
                        length,
                        self.colours.ink(part.ink).into(),
                        self.underlined(part),
                    )
                })
            })
            .collect();

        let line = self.window.text_system().shape_line(
            row.text[shaped.clone()].to_owned().into(),
            self.size,
            &runs,
            None,
        );

        Written {
            begins: times(self.stride, if is_even { shaped.start } else { 0 }),
            whole: if is_even {
                times(self.stride, row.text.len())
            } else {
                line.width
            },
            starts_at: shaped.start,
            stride: is_even.then_some(self.stride),
            line,
        }
    }

    fn marks(
        &self,
        row: &ShownRow,
        parts: &[RowPart],
        written: &Written,
        left: Pixels,
        top: Pixels,
    ) -> Vec<PaintQuad> {
        let mark = |range: &Range<usize>, colour: Rgba| {
            let (from, to) = (written.x_of(range.start), written.x_of(range.end));

            fill(
                Bounds::new(point(left + from, top), size(to - from, ROW)),
                colour,
            )
        };
        let found = Rgba {
            a: FOUND,
            ..self.skin.warning
        };

        let mut marks: Vec<_> = parts
            .iter()
            .filter(|part| part.is_found && !part.is_selected)
            .map(|part| mark(&part.range, found))
            .collect();

        marks.extend(
            row.selected
                .as_ref()
                .map(|selected| mark(selected, self.skin.selection())),
        );
        marks.extend(row.is_selected_to_the_edge.then(|| {
            fill(
                Bounds::new(point(left + written.whole, top), size(self.stride, ROW)),
                self.skin.selection(),
            )
        }));
        marks
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn in_columns(in_sight: &Range<Pixels>, stride: Pixels, length: usize) -> Range<usize> {
    let first = (in_sight.start / stride).max(0.0) as usize / SHAPED_AT_ONCE * SHAPED_AT_ONCE;
    let last = ((in_sight.end / stride).max(0.0) as usize).next_multiple_of(SHAPED_AT_ONCE);

    first.min(length)..(last + SHAPED_AT_ONCE).min(length)
}

fn brought_aside(caret: Pixels, room: Pixels, aside: Pixels) -> Pixels {
    let (first, last) = (caret - BESIDE_THE_CARET, caret + BESIDE_THE_CARET - room);

    if first < aside {
        first.max(px(0.0))
    } else {
        aside.max(last)
    }
}

impl Element for Lines {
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
        style.size.height = relative(1.0).into();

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
        let track = window.insert_hitbox(track_of(bounds), HitboxBehavior::Normal);
        let drawing = self.draw(bounds, track, window, cx);

        self.offer_the_suggestions(&drawing, window, cx);
        Some(drawing)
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
        let focus = self.code.read(cx).focus.clone();
        let input = ElementInputHandler::new(bounds, self.code.clone());

        window.handle_input(&focus, input, cx);
        self.follow_the_pointer(window);

        let Some(drawing) = drawing.take() else {
            return;
        };

        window.set_cursor_style(CursorStyle::Arrow, &drawing.track);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            self.paint_the_rows(&drawing, window, cx);
        });
        self.keep(drawing, cx);
    }
}

impl<'a> Lettered<'a> {
    fn of(window: &'a Window, cx: &App) -> Self {
        let style = window.text_style();
        let size = style.font_size.to_pixels(window.rem_size());
        let font = style.font();

        let text_system = window.text_system();
        let stride = text_system.ch_advance(text_system.resolve_font(&font), size);

        Self {
            stride: stride.unwrap_or(size * USUAL_STRIDE),
            font,
            size,
            skin: Skin::of(cx),
            colours: CodeColours::of(cx),
            window,
        }
    }

    fn drawn(&self, row: &ShownRow, parts: &[RowPart], sheet: &Sheet) -> DrawnRow {
        let written = self.written(row, parts, &sheet.in_sight());
        let (left, top) = (sheet.left(), sheet.top_of(row.index));
        let number = if row.has_the_caret {
            self.skin.text
        } else {
            self.skin.muted
        };

        DrawnRow {
            marked: self.marks(row, parts, &written, left, top),
            number: self.plain(row.number.to_string(), number),
            is_here: row.has_the_caret,
            cut: row
                .is_cut
                .then(|| self.plain(ShownRow::CUT, self.skin.muted)),
            caret: row
                .caret
                .map(|byte| Bounds::new(point(left + written.x_of(byte), top), size(CARET, ROW))),
            composed: row.composed.as_ref().map(|range| {
                Bounds::from_corners(
                    point(left + written.x_of(range.start), top),
                    point(left + written.x_of(range.end), top + ROW),
                )
            }),
            painted: PaintedRow {
                index: row.index,
                top,
                written,
            },
        }
    }
}

impl DrawnRow {
    fn width(&self, stride: Pixels) -> Pixels {
        let beyond = self
            .cut
            .as_ref()
            .map_or(stride, |cut| cut.width + stride * (BEFORE_THE_CUT + 1.0));

        self.painted.written.whole + beyond
    }
}

impl Sheet {
    fn within(bounds: Bounds<Pixels>, lines: usize, top: f64, stride: Pixels) -> Self {
        let digits = lines.max(FEWEST_NUMBERED).to_string().len();
        let gutter = times(stride, digits) + AROUND_THE_NUMBERS * 2.0 + BEFORE_THE_WORDS;

        Self {
            bounds,
            words: Bounds::from_corners(
                point(bounds.left() + gutter, bounds.top()),
                bounds.bottom_right(),
            ),
            top,
            aside: px(0.0),
        }
    }

    fn room(&self) -> Pixels {
        self.words.size.width - TRACK
    }

    fn left(&self) -> Pixels {
        self.words.left() - self.aside
    }

    fn in_sight(&self) -> Range<Pixels> {
        self.aside..self.aside + self.room()
    }

    #[allow(clippy::cast_precision_loss)]
    fn top_of(&self, row: usize) -> Pixels {
        self.bounds.top() + ROW * length(row as f64 - self.top).as_f32()
    }
}

impl Lines {
    fn draw(
        &self,
        bounds: Bounds<Pixels>,
        track: Hitbox,
        window: &Window,
        cx: &mut App,
    ) -> Drawing {
        let lettered = Lettered::of(window, cx);
        let editing = self.code.read(cx).editing.clone();
        let rows = editing.update(cx, |editing, _| {
            editing.rows_within(f64::from(bounds.size.height / ROW))
        });

        let editor = editing.read(cx).editor();
        let (caret, thumb) = (editor.caret(), editor.thumb());
        let mut sheet = Sheet::within(
            bounds,
            editor.lines(),
            editor.scroll().top(),
            lettered.stride,
        );

        let rows: Vec<_> = rows.iter().map(|row| (row, row.parts())).collect();
        let code = self.code.read(cx);
        let is_followed = code.brought == Some(caret);
        let widest = code.widest;

        sheet.aside = code.aside;

        let caret_at = rows.iter().find_map(|(row, parts)| {
            let written = lettered.written(row, parts, &sheet.in_sight());

            Some(written.x_of(row.caret?))
        });

        if let Some(caret_at) = caret_at.filter(|_| !is_followed) {
            sheet.aside = brought_aside(caret_at, sheet.room(), sheet.aside);
        }

        let draw = |sheet: &Sheet| -> Vec<_> {
            rows.iter()
                .map(|(row, parts)| lettered.drawn(row, parts, sheet))
                .collect()
        };
        let mut drawn = draw(&sheet);

        let widest = drawn
            .iter()
            .map(|row| row.width(lettered.stride))
            .chain(caret_at.map(|caret_at| caret_at + BESIDE_THE_CARET))
            .fold(widest, Pixels::max);
        let furthest = (widest - sheet.room()).max(px(0.0));

        if sheet.aside > furthest {
            sheet.aside = furthest;
            drawn = draw(&sheet);
        }

        self.code.update(cx, |code, _| {
            code.aside = sheet.aside;
            code.widest = widest;

            if caret_at.is_some() {
                code.brought = Some(caret);
            }
        });

        Drawing {
            caret: drawn.iter().find_map(|row| row.caret),
            composed: drawn.iter().find_map(|row| row.composed),
            rows: drawn,
            sheet,
            thumb,
            track,
        }
    }

    fn offer_the_suggestions(&self, drawing: &Drawing, window: &mut Window, cx: &mut App) {
        let suggestions = self.code.update(cx, |code, cx| code.suggestions(cx));
        let (Some(mut suggestions), Some(caret)) = (suggestions, drawing.caret) else {
            return;
        };

        let width = width_of_the_suggestions(drawing.sheet.bounds);
        let space = size(AvailableSpace::Definite(width), AvailableSpace::MinContent);
        let height = suggestions.layout_as_root(space, window, cx).height;
        let place = place_of_the_suggestions(caret, drawing.sheet.bounds, height, window);

        window.defer_draw(suggestions, place, ABOVE_THE_PAGE, None);
    }

    fn paint_the_rows(&self, drawing: &Drawing, window: &mut Window, cx: &mut App) {
        let skin = Skin::of(cx);
        let bounds = drawing.sheet.bounds;
        let numbers_end = drawing.sheet.words.left() - BEFORE_THE_WORDS - AROUND_THE_NUMBERS;

        for row in drawing.rows.iter().filter(|row| row.is_here) {
            window.paint_quad(fill(
                Bounds::new(
                    point(bounds.left(), row.painted.top),
                    size(bounds.size.width, ROW),
                ),
                skin.hover,
            ));
        }

        let words = ContentMask {
            bounds: Bounds::from_corners(
                point(drawing.sheet.words.left() - CARET, bounds.top()),
                bounds.bottom_right(),
            ),
        };

        window.with_content_mask(Some(words), |window| {
            let left = drawing.sheet.left();

            for row in &drawing.rows {
                let PaintedRow { top, written, .. } = &row.painted;

                for mark in &row.marked {
                    window.paint_quad(mark.clone());
                }

                paint(&written.line, left + written.begins, *top, window, cx);

                if let Some(cut) = &row.cut {
                    let gap = cut.width / count_of(ShownRow::CUT) * BEFORE_THE_CUT;

                    paint(cut, left + written.whole + gap, *top, window, cx);
                }
            }

            self.paint_the_caret(drawing, skin, window, cx);
        });

        for row in &drawing.rows {
            let left = numbers_end - row.number.width;

            paint(&row.number, left, row.painted.top, window, cx);
        }

        if let Some(thumb) = drawing.thumb {
            let is_reached = drawing.track.is_hovered(window)
                || matches!(self.code.read(cx).grip, Grip::Thumb { .. });
            let thumb = thumb_within(track_of(bounds), thumb);

            window.paint_quad(
                fill(thumb, if is_reached { skin.muted } else { skin.border })
                    .corner_radii(thumb.size.width / 2.0),
            );
        }
    }

    fn paint_the_caret(&self, drawing: &Drawing, skin: Skin, window: &mut Window, cx: &App) {
        let code = self.code.read(cx);
        let is_focused = code.focus.is_focused(window);

        if let Some(caret) = drawing.caret.filter(|_| code.shows_the_caret(window)) {
            window.paint_quad(fill(
                caret,
                if is_focused { skin.accent } else { skin.muted },
            ));
        }
    }

    fn keep(&self, drawing: Drawing, cx: &mut App) {
        let Drawing {
            rows,
            sheet,
            caret,
            composed,
            thumb,
            ..
        } = drawing;

        let painted = Painted {
            bounds: sheet.bounds,
            left: sheet.left(),
            rows: rows.into_iter().map(|row| row.painted).collect(),
            caret,
            composed,
            thumb,
        };

        self.code
            .update(cx, |code, _| code.painted = Some(Rc::new(painted)));
    }
}

#[allow(clippy::cast_precision_loss)]
fn count_of(text: &str) -> f32 {
    text.chars().count() as f32
}

fn paint(line: &ShapedLine, left: Pixels, top: Pixels, window: &mut Window, cx: &mut App) {
    let painted = line.paint(point(left, top), ROW, TextAlign::Left, None, window, cx);

    if let Err(problem) = painted {
        eprintln!("tiller: a line of code could not be painted: {problem:#}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_moves_aside_only_as_far_as_the_caret_needs() {
        let brought =
            |caret: f32, aside: f32| f32::from(brought_aside(px(caret), px(300.0), px(aside)));

        assert!(brought(100.0, 0.0).abs() < f32::EPSILON);
        assert!((brought(500.0, 0.0) - 224.0).abs() < f32::EPSILON);
        assert!((brought(500.0, 300.0) - 300.0).abs() < f32::EPSILON);
        assert!((brought(200.0, 300.0) - 176.0).abs() < f32::EPSILON);
        assert!(brought(10.0, 300.0).abs() < f32::EPSILON);
    }

    #[test]
    fn of_a_very_long_line_only_what_is_near_the_window_is_shaped() {
        let seen = |from: f32, to: f32| in_columns(&(px(from)..px(to)), px(10.0), 16_000);

        assert_eq!(seen(0.0, 800.0), 0..512);
        assert_eq!(seen(30_000.0, 30_800.0), 2816..3584);
        assert_eq!(seen(159_000.0, 160_000.0), 15_872..16_000);
    }
}
