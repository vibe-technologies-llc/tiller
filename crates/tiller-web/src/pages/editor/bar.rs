use leptos::{ev::KeyboardEvent, html, prelude::*};
use tiller_client::{Direction, EditorDeed, FoundInstruction, Search};

use super::{Panel, Paper};
use crate::{
    link::Feed,
    parts::{
        button::{Button, IconButton, Look},
        icon::Icon,
        toggle::Toggle,
    },
};

#[component]
pub fn Tools(paper: Paper) -> impl IntoView {
    let deeds = paper
        .desk()
        .follow(Feed::Printer, |session, editor| editor.deeds(session));

    let button = move |deed: EditorDeed| {
        let label = Memo::new(move |_| {
            deeds
                .read()
                .iter()
                .find(|one| one.deed == deed)
                .map_or_default(|one| one.label.to_owned())
        });
        let refused = Memo::new(move |_| {
            deeds
                .read()
                .iter()
                .find(|one| one.deed == deed)
                .and_then(|one| one.refused.clone())
        });
        let look = if deed == EditorDeed::Save {
            Look::Primary
        } else {
            Look::Plain
        };

        view! { <Button label look refused on_press=move |()| paper.typing.does(deed) /> }
    };

    view! {
        <div
            class="editor-tools"
            role="group"
            aria-label="What can be done with the text"
            on:mousedown=move |event| event.prevent_default()
        >
            {EditorDeed::ALL.map(button).collect_view()}
            <Button
                label=Search::LABEL
                expanded=move || Some(paper.is_finding.get())
                on_press=move |()| paper.is_finding.update(|is_open| *is_open = !*is_open)
            />
            <span class="editor-look-up">
                <Button
                    label=FoundInstruction::LABEL
                    expanded=move || Some(paper.panel.get() == Some(Panel::LookUp))
                    on_press=move |()| paper.turn_over(Panel::LookUp)
                />
            </span>
        </div>
    }
}

#[component]
pub fn FindBar(paper: Paper) -> impl IntoView {
    let desk = paper.desk();
    let field = NodeRef::<html::Input>::new();

    let words = desk.follow_the_text(|editor| editor.search().words().to_owned());
    let minds_case = desk.follow_the_text(|editor| editor.search().minds_case());
    let found = desk.follow_the_text(|editor| editor.search_in_words());

    let close = move || {
        paper.is_finding.set(false);
        desk.turn(|editor| editor.look_for("", false));
        paper.typing.take_the_focus();
    };
    let go = move |direction| desk.turn(|editor| editor.go_to_a_match(direction));
    let look_for = move |event| {
        let words = event_target_value(&event);

        desk.turn(|editor| {
            let minds_case = editor.search().minds_case();

            editor.look_for(&words, minds_case);
        });
    };
    let mind = move |is_on| {
        desk.turn(|editor| {
            let words = editor.search().words().to_owned();

            editor.look_for(&words, is_on);
        });
    };

    let take_key = move |event: KeyboardEvent| match event.key().as_str() {
        "Enter" if !event.is_composing() => {
            event.prevent_default();
            go(if event.shift_key() {
                Direction::Backward
            } else {
                Direction::Forward
            });
        }

        "Escape" => {
            event.prevent_default();
            close();
        }

        _ => {}
    };

    field.on_load(|field| {
        request_animation_frame(move || {
            let _it_is_only_focus = field.focus();
        });
    });

    view! {
        <div class="editor-find" role="search">
            <input
                class="search"
                type="search"
                aria-label=Search::LABEL
                placeholder=Search::LABEL
                autocomplete="off"
                autocapitalize="off"
                spellcheck="false"
                enterkeyhint="search"
                prop:value=words
                node_ref=field
                on:input=look_for
                on:keydown=take_key
            />
            <p class="figures quiet" role="status">{found}</p>
            <IconButton
                label=Search::PREVIOUS
                icon=Icon::Up
                on_press=move |()| go(Direction::Backward)
            />
            <IconButton
                label=Search::NEXT
                icon=Icon::Down
                on_press=move |()| go(Direction::Forward)
            />
            <Toggle label=Search::MINDS_CASE is_on=minds_case on_turn=mind />
            <IconButton label="Put away" icon=Icon::Close on_press=move |()| close() />
        </div>
    }
}
