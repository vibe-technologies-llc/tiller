use std::ops::Range;

use gpui::{Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window};
use tiller_client::Editor;

use super::code::Code;

fn within(text: &str, units: &Range<usize>) -> (String, Range<usize>) {
    let all: Vec<u16> = text.encode_utf16().collect();
    let start = units.start.min(all.len());

    let end = units.end.clamp(start, all.len());

    (String::from_utf16_lossy(&all[start..end]), start..end)
}

impl EntityInputHandler for Code {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        let near = self.editing.read(cx).editor().input_window();
        let (text, there) = within(&near.text, &range);

        adjusted.replace(there);
        Some(text)
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let near = self.editing.read(cx).editor().input_window();

        Some(UTF16Selection {
            range: near.selected,
            reversed: near.is_reversed,
        })
    }

    fn marked_text_range(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<Range<usize>> {
        self.editing.read(cx).editor().input_window().composed
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.turn(cx, Editor::compose_no_more);
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.write(window, cx, |editor| editor.input(range, text));
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.write(window, cx, |editor| editor.compose(range, text, selected));
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let painted = self.painted.as_ref()?;

        painted.composed.or(painted.caret)
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }

    fn accepts_text_input(&self, _: &mut Window, cx: &mut Context<Self>) -> bool {
        self.editing.read(cx).editor().is_open()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_input_method_that_asks_beyond_the_line_is_given_what_there_is() {
        assert_eq!(within("G1 😀", &(3..5)), ("😀".to_owned(), 3..5));
        assert_eq!(within("G1", &(1..9)), ("1".to_owned(), 1..2));
        assert_eq!(within("G1", &(7..9)), (String::new(), 2..2));
    }
}
