use std::ops::Range;

use leptos::{
    ev::{ClipboardEvent, CompositionEvent, InputEvent, KeyboardEvent},
    html,
    prelude::*,
};
use tiller_client::{CaretStep, Editor, EditorDeed, Removal, Search};
use wasm_bindgen::JsCast as _;
use web_sys::{FocusOptions, HtmlTextAreaElement};

use super::{
    desk::EditorDesk,
    pointer::Spot,
    typed::{Change, Field, Held, Meant, Stroke, meant_by, stroke_of, units_in},
};
use crate::browser::is_a_mac;

const PLAIN_TEXT: &str = "text/plain";
const NOBODY_KNOWS_THE_KEY: &str = "Process";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Menu {
    #[default]
    Shut,

    AtTheCaret,
    UnderThePointer(Spot),
}

#[derive(Clone, Copy)]
pub struct Typing {
    pub desk: EditorDesk,
    pub node: NodeRef<html::Textarea>,
    pub menu: RwSignal<Menu>,
    shown: StoredValue<Field>,
    composed: StoredValue<Option<String>>,
    on_find: Callback<()>,
}

impl Typing {
    pub fn new(desk: EditorDesk, on_find: Callback<()>) -> Self {
        Self {
            desk,
            node: NodeRef::new(),
            menu: RwSignal::default(),
            shown: StoredValue::default(),
            composed: StoredValue::default(),
            on_find,
        }
    }

    pub fn take_the_focus(self) {
        if let Some(node) = self.node.get_untracked() {
            let without_scrolling = FocusOptions::new();

            without_scrolling.set_prevent_scroll(true);

            let _it_is_only_focus = node.focus_with_options(&without_scrolling);
        }

        self.show();
    }

    pub fn lie_under(self, pointer: Spot) {
        self.menu.set(Menu::UnderThePointer(pointer));
        self.take_the_focus();
    }

    pub fn offer_the_menu(self) {
        if self.menu.get_untracked() == Menu::Shut {
            self.menu.set(Menu::AtTheCaret);
        }
    }

    pub fn put_the_menu_away(self) {
        if self
            .menu
            .try_get_untracked()
            .is_some_and(|menu| menu != Menu::Shut)
        {
            self.menu.set(Menu::Shut);
        }
    }

    pub fn take_what_the_menu_chose(self) {
        let Some(node) = self.node.get_untracked() else {
            return;
        };

        let is_all = self.menu.get_untracked() != Menu::Shut
            && self
                .shown
                .with_value(|shown| shown.is_chosen_as_a_whole(&node.value(), &selected_in(&node)));

        if is_all {
            self.change(Editor::select_all);
        }
    }

    pub fn has_the_focus(self) -> bool {
        let focused = document().active_element();

        self.node
            .get_untracked()
            .is_some_and(|node| focused.as_ref() == Some(node.unchecked_ref()))
    }

    pub fn show(self) {
        let (window, has_a_selection) = self
            .desk
            .read(|editor| (editor.input_window(), editor.caret().has_a_selection()));

        if self.is_composing() && window.composed.is_some() {
            return;
        }

        let field = Field::showing(&window, has_a_selection);

        if let Some(node) = self.node.get_untracked() {
            if node.value() != field.text {
                node.set_value(&field.text);
            }

            if self.has_the_focus() && selected_in(&node) != field.selected {
                select_in(&node, &field);
            }
        }

        self.shown.set_value(field);
    }

    fn is_composing(self) -> bool {
        self.composed.with_value(Option::is_some)
    }

    fn change(self, change: impl FnOnce(&mut Editor)) {
        self.desk.turn(change);
        self.show();
    }

    fn before_input(self, event: &InputEvent) {
        self.put_the_menu_away();

        let Some(meant) = meant_by(&event.input_type()).filter(|_| event.cancelable()) else {
            return;
        };

        event.prevent_default();

        let written = event.data().or_else(|| {
            event
                .data_transfer()
                .and_then(|board| board.get_data(PLAIN_TEXT).ok())
        });
        let chosen_anew = self.node.get_untracked().and_then(|node| {
            self.shown
                .with_value(|shown| shown.chosen_anew(&selected_in(&node)))
        });

        self.change(|editor| match meant {
            Meant::Write => editor.input(chosen_anew, &written.unwrap_or_default()),
            Meant::Break => editor.enter(),
            Meant::Undo => editor.undo(),
            Meant::Redo => editor.redo(),
            Meant::Remove(removal) => remove(editor, removal, chosen_anew),
        });
    }

    fn after_input(self) {
        let Some(node) = self.node.get_untracked() else {
            return;
        };

        let now = node.value();
        let caret = selected_in(&node);
        let shown = self.shown.get_value();

        if now == shown.text {
            return;
        }

        let composed = self
            .composed
            .get_value()
            .filter(|data| !data.is_empty())
            .and_then(|data| shown.composed_into(&now, &data, caret.end));
        let is_composed = composed.is_some();
        let Some(change) = composed.or_else(|| shown.change_to(&now)) else {
            return;
        };

        let removal = shown.removal_of_a_pad(&change);
        let start = change.replaced.start;
        let Change { replaced, by } = shown.in_the_line(change);

        if is_composed {
            let within = |unit: usize| unit.saturating_sub(start).min(units_in(&by));
            let chosen = within(caret.start)..within(caret.end);

            self.desk
                .turn(|editor| editor.compose(Some(replaced), &by, Some(chosen)));
            self.shown.set_value(Field {
                text: now,
                selected: caret,
                is_reversed: false,
            });
            return;
        }

        self.change(|editor| match removal {
            Some(removal) => editor.remove(removal),
            None => editor.input(Some(replaced), &by),
        });
    }

    fn compose(self, event: &CompositionEvent) {
        self.composed
            .set_value(Some(event.data().unwrap_or_default()));
    }

    fn compose_no_more(self) {
        self.after_input();
        self.composed.set_value(None);
        self.change(Editor::compose_no_more);
    }

    fn copy(self, event: &ClipboardEvent) {
        self.put_the_menu_away();

        if let Some(copied) = self.desk.read(Editor::copied) {
            put_on_the_board(event, &copied);
        }
    }

    fn cut(self, event: &ClipboardEvent) {
        self.put_the_menu_away();

        if let Some(copied) = self.desk.read(Editor::copied) {
            put_on_the_board(event, &copied);
            self.change(|editor| {
                editor.cut();
            });
        }
    }

    fn paste(self, event: &ClipboardEvent) {
        self.put_the_menu_away();

        let pasted = event
            .clipboard_data()
            .and_then(|board| board.get_data(PLAIN_TEXT).ok());

        event.prevent_default();

        if let Some(pasted) = pasted.filter(|pasted| !pasted.is_empty()) {
            self.change(|editor| editor.paste(&pasted));
        }
    }

    fn take_key(self, event: &KeyboardEvent) {
        self.put_the_menu_away();

        let key = event.key();

        if event.is_composing() || key == NOBODY_KNOWS_THE_KEY {
            return;
        }

        let held = Held {
            ctrl: event.ctrl_key(),
            alt: event.alt_key(),
            meta: event.meta_key(),
            shift: event.shift_key(),
        };

        if stroke_of(&key, held, is_a_mac()).is_some_and(|stroke| self.press(stroke)) {
            event.prevent_default();
        }
    }

    pub fn press(self, stroke: Stroke) -> bool {
        match stroke {
            Stroke::Go(step, selects) => {
                self.change(|editor| editor.go(step, selects));
                true
            }

            Stroke::SelectAll => {
                self.change(Editor::select_all);
                true
            }

            Stroke::Complete => {
                let is_taken = self
                    .desk
                    .change(|editor, _| editor.take_the_reached_suggestion());

                self.show();
                is_taken
            }

            Stroke::Escape => {
                let has_let_go = self.desk.change(|editor, _| editor.escape());

                self.show();
                has_let_go
            }

            Stroke::Chord(Search::LETTER, false) => {
                self.on_find.run(());
                true
            }

            Stroke::Chord(letter, needs_shift) => {
                let deed = self.desk.look(|session, editor| {
                    editor
                        .deeds(session)
                        .into_iter()
                        .find(|deed| deed.letter == Some(letter) && deed.needs_shift == needs_shift)
                        .map(|shown| shown.deed)
                });

                if let Some(deed) = deed {
                    self.does(deed);
                }

                deed.is_some()
            }
        }
    }

    pub fn does(self, deed: EditorDeed) {
        self.desk
            .try_to(|editor, session| editor.press(deed, session));
        self.show();
    }

    fn leave(self) {
        self.composed.set_value(None);
        self.put_the_menu_away();

        if self.desk.read(|editor| editor.suggestions().is_open()) {
            self.change(|editor| {
                editor.close_the_suggestions();
            });
        }
    }
}

fn remove(editor: &mut Editor, removal: Removal, chosen_anew: Option<Range<usize>>) {
    match chosen_anew {
        None => editor.remove(removal),
        Some(range) if !range.is_empty() => editor.input(Some(range), ""),

        Some(place) => {
            let last = units_in(&editor.input_window().text);

            match removal {
                Removal::CharacterAfter if place.start < last => {
                    editor.input(Some(place.start..place.start + 1), "");
                }

                Removal::CharacterBefore if place.start > 0 => {
                    editor.input(Some(place.start - 1..place.start), "");
                }

                Removal::CharacterBefore => {
                    editor.go(CaretStep::LineStart, false);
                    editor.remove(removal);
                }

                _ => editor.remove(removal),
            }
        }
    }
}

fn put_on_the_board(event: &ClipboardEvent, text: &str) {
    event.prevent_default();

    if let Some(board) = event.clipboard_data() {
        let _the_browser_decides = board.set_data(PLAIN_TEXT, text);
    }
}

fn selected_in(node: &HtmlTextAreaElement) -> Range<usize> {
    let place = |place: Result<Option<u32>, _>| place.ok().flatten().unwrap_or_default() as usize;
    let start = place(node.selection_start());

    start..place(node.selection_end()).max(start)
}

fn select_in(node: &HtmlTextAreaElement, field: &Field) {
    let place = |unit: usize| u32::try_from(unit).unwrap_or(u32::MAX);
    let direction = if field.is_reversed {
        "backward"
    } else {
        "forward"
    };

    let _a_text_field_has_a_selection = node.set_selection_range_with_direction(
        place(field.selected.start),
        place(field.selected.end),
        direction,
    );
}

#[component]
pub fn TypingField(
    typing: Typing,
    #[prop(into)] label: Signal<String>,
    #[prop(into)] is_open: Signal<bool>,
    #[prop(into)] is_suggesting: Signal<bool>,
    list_id: String,
    #[prop(into)] reached_id: Signal<Option<String>>,
    #[prop(into)] style: Signal<String>,
) -> impl IntoView {
    view! {
        <textarea
            class="code-field"
            node_ref=typing.node
            style=style
            data-under-the-pointer=move || {
                matches!(typing.menu.get(), Menu::UnderThePointer(_))
            }
            aria-label=label
            aria-autocomplete="list"
            aria-controls=move || is_suggesting.get().then(|| list_id.clone())
            aria-activedescendant=reached_id
            readonly=move || !is_open.get()
            rows="1"
            wrap="off"
            autocapitalize="off"
            autocomplete="off"
            {..leptos::attr::custom::custom_attribute("autocorrect", "off")}
            spellcheck="false"
            on:beforeinput=move |event| typing.before_input(&event)
            on:input=move |_| typing.after_input()
            on:compositionstart=move |event| typing.compose(&event)
            on:compositionupdate=move |event| typing.compose(&event)
            on:compositionend=move |_| typing.compose_no_more()
            on:keydown=move |event| typing.take_key(&event)
            on:copy=move |event| typing.copy(&event)
            on:cut=move |event| typing.cut(&event)
            on:paste=move |event| typing.paste(&event)
            on:focus=move |_| typing.show()
            on:blur=move |_| typing.leave()
        ></textarea>
    }
}
