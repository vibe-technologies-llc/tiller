use leptos::{
    attr::custom::custom_attribute,
    ev::{ClipboardEvent, KeyboardEvent, MouseEvent},
    html,
    prelude::*,
};
use tiller_client::{CommandLine, Completion, Vocabulary};
use web_sys::{HtmlInputElement, ScrollIntoViewOptions, ScrollLogicalPosition};

use super::{
    button::{Button, Look},
    fresh_id,
};

#[derive(Clone, Copy)]
pub struct Prompt {
    line: RwSignal<CommandLine>,
    vocabulary: Callback<(), Vocabulary>,
    on_send: Callback<String, bool>,
    field: NodeRef<html::Input>,
}

impl Prompt {
    pub fn new(
        line: RwSignal<CommandLine>,
        vocabulary: impl Fn() -> Vocabulary + Send + Sync + 'static,
        on_send: impl Fn(String) -> bool + Send + Sync + 'static,
    ) -> Self {
        Self {
            line,
            vocabulary: Callback::new(move |()| vocabulary()),
            on_send: Callback::new(on_send),
            field: NodeRef::new(),
        }
    }

    pub fn typed(self, text: &str, cursor: usize) {
        let vocabulary = self.vocabulary.run(());

        self.line
            .update(|line| line.typed(text, cursor, &vocabulary));
    }

    pub fn reuse(self, text: &str) {
        self.line.update(|line| line.put(text));

        if let Some(field) = self.field.get_untracked() {
            let _it_is_only_focus = field.focus();
        }
    }

    pub fn press(self, key: &str, is_held: bool) -> bool {
        match key {
            "ArrowUp" => self.change(|line, vocabulary| {
                line.up(vocabulary);
                true
            }),

            "ArrowDown" => self.change(|line, vocabulary| {
                line.down(vocabulary);
                true
            }),

            "Tab" => self.change(CommandLine::complete),
            "Escape" => self.change(|line, _| line.close()),

            "Enter" => {
                if !is_held {
                    self.enter();
                }

                true
            }

            _ => false,
        }
    }

    pub fn enter(self) {
        let vocabulary = self.vocabulary.run(());
        let script = self
            .line
            .try_update(|line| line.enter(&vocabulary))
            .flatten();

        if script.is_some_and(|script| self.on_send.run(script)) {
            self.line.update(CommandLine::sent);
        }
    }

    fn send(self) {
        self.line.update(|line| {
            line.close();
        });
        self.enter();
    }

    fn take(self, index: usize) {
        self.change(|line, vocabulary| line.take(index, vocabulary));
    }

    fn change(self, change: impl FnOnce(&mut CommandLine, &Vocabulary) -> bool) -> bool {
        let vocabulary = self.vocabulary.run(());

        self.line
            .try_update(|line| change(line, &vocabulary))
            .unwrap_or_default()
    }

    fn leave(self) {
        if !self.line.read_untracked().completions().is_empty() {
            self.line.update(|line| {
                line.close();
            });
        }
    }

    fn take_key(self, event: &KeyboardEvent) {
        let is_a_chord = event.ctrl_key() || event.alt_key() || event.meta_key();
        let is_a_way_back = event.shift_key() && event.key() == "Tab";

        if event.is_composing() || is_a_chord || is_a_way_back {
            return;
        }

        if self.press(&event.key(), event.repeat()) {
            event.prevent_default();
        }
    }

    fn take_input(self) {
        if let Some(field) = self.field.get_untracked() {
            let text = field.value();
            let cursor = bytes_before(&text, marked(&field).1);

            self.typed(&text, cursor);
        }
    }

    fn take_pasted(self, event: &ClipboardEvent) {
        let pasted = event
            .clipboard_data()
            .and_then(|board| board.get_data("text").ok())
            .unwrap_or_default();
        let field = self
            .field
            .get_untracked()
            .filter(|_| pasted.contains(['\r', '\n']));

        if let Some(field) = field {
            let text = field.value();
            let (from, to) = marked(&field);

            let before = &text[..bytes_before(&text, from)];
            let after = &text[bytes_before(&text, to)..];
            let up_to_the_cursor = format!("{before}{}", CommandLine::in_one_line(&pasted));

            event.prevent_default();
            self.typed(
                &format!("{up_to_the_cursor}{after}"),
                up_to_the_cursor.len(),
            );
        }
    }

    fn show(self) {
        let line = self.line.read();
        let Some(field) = self.field.get() else {
            return;
        };

        if field.value() != line.text() {
            let cursor = units_before(line.text(), line.cursor());

            field.set_value(line.text());

            let _a_text_field_has_a_cursor = field.set_selection_range(cursor, cursor);
        }
    }
}

fn marked(field: &HtmlInputElement) -> (u32, u32) {
    let place = |place: Result<Option<u32>, _>| place.ok().flatten().unwrap_or(u32::MAX);

    (place(field.selection_start()), place(field.selection_end()))
}

fn bytes_before(text: &str, units: u32) -> usize {
    let mut left = units as usize;

    text.chars()
        .take_while(|character| {
            let fits = left >= character.len_utf16();

            left = left.saturating_sub(character.len_utf16());
            fits
        })
        .map(char::len_utf8)
        .sum()
}

fn units_before(text: &str, bytes: usize) -> u32 {
    u32::try_from(text[..bytes].encode_utf16().count()).unwrap_or(u32::MAX)
}

fn keep_the_focus(event: &MouseEvent) {
    event.prevent_default();
}

#[component]
pub fn CommandField(
    prompt: Prompt,
    #[prop(optional, into)] refused: Signal<Option<String>>,
) -> impl IntoView {
    let line = prompt.line;
    let list_id = fresh_id("suggestions");
    let controls = list_id.clone();
    let reached_id = {
        let list_id = list_id.clone();

        move || Some(id_of(&list_id, line.read().reached()?))
    };

    let completions = Memo::new(move |_| line.read().completions().to_vec());
    let is_open = Memo::new(move |_| !completions.read().is_empty());

    Effect::new(move |_| prompt.show());

    let suggestions = move || {
        is_open.get().then(|| {
            let options = completions
                .get()
                .into_iter()
                .enumerate()
                .map(|(index, completion)| {
                    let id = id_of(&list_id, index);

                    view! { <Suggestion prompt id index completion /> }
                })
                .collect_view();

            view! {
                <ul
                    class="suggestions"
                    role="listbox"
                    id=list_id.clone()
                    aria-label=CommandLine::SUGGESTIONS
                    on:mousedown=move |event| keep_the_focus(&event)
                >
                    {options}
                </ul>
            }
        })
    };

    view! {
        <div class="command-line">
            {suggestions}
            <input
                class="command-field"
                type="text"
                role="combobox"
                aria-label=CommandLine::LABEL
                aria-autocomplete="list"
                aria-expanded=move || if is_open.get() { "true" } else { "false" }
                aria-controls=controls
                aria-activedescendant=reached_id
                placeholder=CommandLine::PLACEHOLDER
                autocapitalize="none"
                autocomplete="off"
                {..custom_attribute("autocorrect", "off")}
                spellcheck="false"
                enterkeyhint="send"
                node_ref=prompt.field
                on:input=move |_| prompt.take_input()
                on:keydown=move |event| prompt.take_key(&event)
                on:paste=move |event| prompt.take_pasted(&event)
                on:blur=move |_| prompt.leave()
            />
            <span class="command-send" on:mousedown=move |event| keep_the_focus(&event)>
                <Button
                    label=CommandLine::SEND
                    look=Look::Primary
                    refused
                    on_press=move |()| prompt.send()
                />
            </span>
            <span class="unseen" role="status">
                {move || line.read().in_words()}
            </span>
        </div>
    }
}

fn id_of(list: &str, index: usize) -> String {
    format!("{list}-{index}")
}

#[component]
fn Suggestion(prompt: Prompt, id: String, index: usize, completion: Completion) -> impl IntoView {
    let option = NodeRef::<html::Li>::new();
    let is_reached = Memo::new(move |_| prompt.line.read().reached() == Some(index));
    let [before, found, after] = completion.around_the_found().map(str::to_owned);

    Effect::new(move |_| {
        if let Some(option) = option.get().filter(|_| is_reached.get()) {
            let nearest = ScrollIntoViewOptions::new();

            nearest.set_block(ScrollLogicalPosition::Nearest);
            option.scroll_into_view_with_scroll_into_view_options(&nearest);
        }
    });

    view! {
        <li
            class="suggestion"
            role="option"
            id=id
            aria-selected=move || if is_reached.get() { "true" } else { "false" }
            node_ref=option
            on:click=move |_| prompt.take(index)
        >
            <span class="suggestion-name">{before} <b>{found}</b> {after}</span>
            <span class="suggestion-words">{completion.words}</span>
        </li>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_counts_the_cursor_in_other_units_than_we_do() {
        let text = "M117 é😀x";

        assert_eq!(bytes_before(text, 8), "M117 é😀".len());
        assert_eq!(units_before(text, "M117 é😀".len()), 8);
        assert_eq!(bytes_before(text, u32::MAX), text.len());
    }
}
