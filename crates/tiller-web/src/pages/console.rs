use leptos::prelude::*;
use tiller_client::{
    Blank, CommandLine, ConsoleFilter, ConsoleFilters, Page, Reason, Topic, Vocabulary,
};

use crate::{
    link::{Feed, Link, expect_link},
    parts::{
        command_line::{CommandField, Prompt},
        empty::Empty,
        icon::Icon,
        log::Log,
        toggle::Toggle,
    },
};

#[derive(Clone, Copy, Default)]
pub struct Desk {
    line: RwSignal<CommandLine>,
    filters: RwSignal<ConsoleFilters>,
}

impl Desk {
    fn prompt(self, link: Link) -> Prompt {
        Prompt::new(
            self.line,
            move || link.read(Vocabulary::of),
            move |script: String| link.send_typed(&script).is_some(),
        )
    }
}

fn follow_the_lines(link: Link, filters: Signal<ConsoleFilters>) -> Memo<Vec<u64>> {
    link.follow(Feed::Topic(Topic::Console), move |session| {
        let filters = filters.get();

        session
            .console()
            .entries()
            .filter(|entry| filters.show(entry))
            .map(|entry| entry.serial)
            .collect()
    })
}

#[component]
pub fn Console() -> impl IntoView {
    let link = expect_link();
    let desk = expect_context::<Desk>();

    let prompt = desk.prompt(link);

    let shown = follow_the_lines(link, desk.filters.into());
    let is_empty = Memo::new(move |_| shown.read().is_empty());
    let refused = link.follow(Feed::Printer, |session| {
        session
            .refuses_what_is_typed()
            .as_ref()
            .map(Reason::to_string)
    });

    view! {
        <div class="console">
            <div class="console-head">
                <h1>{Page::Console.title()}</h1>
                <Filters filters=desk.filters />
            </div>
            <Show when=move || !is_empty.get() fallback=move || view! { <NoLines shown /> }>
                <Log
                    label=Page::Console.title()
                    shown
                    entry=move |serial| {
                        link.read(|session| session.console().entry(serial).cloned())
                    }
                    on_reuse=move |text: String| prompt.reuse(&text)
                />
            </Show>
            <CommandField prompt refused />
        </div>
    }
}

#[component]
fn NoLines(shown: Memo<Vec<u64>>) -> impl IntoView {
    let link = expect_link();
    let on_the_console = link.follow(Feed::Topic(Topic::Console), Blank::without_lines);
    let on_the_printer = link.follow(Feed::Printer, Blank::without_lines);

    let blank = Memo::new(move |_| {
        shown.with(|_| ());
        on_the_console.with(|_| ());
        on_the_printer.with(|_| ());
        link.read(Blank::without_lines)
    });

    view! {
        <div class="console-empty">
            <Empty
                icon=Icon::Console
                title=move || blank.read().title
                words=move || blank.read().words
            />
        </div>
    }
}

#[component]
fn Filters(filters: RwSignal<ConsoleFilters>) -> impl IntoView {
    let toggles = ConsoleFilter::ALL
        .map(|filter| {
            view! {
                <Toggle
                    label=filter.label()
                    is_on=move || filters.get().is_on(filter)
                    on_turn=move |is_on| filters.update(|filters| filters.turn(filter, is_on))
                />
            }
        })
        .collect_view();

    view! {
        <div class="toggles" role="group" aria-label=ConsoleFilter::TITLE>
            {toggles}
        </div>
    }
}

#[cfg(test)]
mod tests;
