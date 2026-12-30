use leptos::prelude::*;
use tiller_client::{
    DashboardCard, FileDeed, Icon, Macro, MacroForm, MacroList, MacroParameter, Subject,
};
use tiller_protocol::objects;

use super::OldTag;
use crate::{
    controls::{ActionButton, Controls},
    link::{Feed, Link, Outcome, Sent, expect_link},
    parts::{
        button::{Button, IconButton, Look},
        card::Card,
        long_name::LongName,
        search_field::SearchField,
        text_field::TextField,
    },
    routes::{Route, Router},
};

#[component]
pub fn MacrosCard() -> impl IntoView {
    let link = expect_link();
    let macros = follow_the_macros(link);
    let is_old = link.is_old();
    let has_any = Memo::new(move |_| !macros.read().is_empty());

    view! {
        <Show when=move || has_any.get()>
            <Card title=DashboardCard::Macros.title() tools=move || view! { <OldTag is_old /> }>
                <Macros macros />
            </Card>
        </Show>
    }
}

pub fn follow_the_macros(link: Link) -> Memo<Vec<Macro>> {
    link.follow(Feed::Object(objects::CONFIGFILE.to_owned()), MacroList::all)
}

#[component]
fn Macros(macros: Memo<Vec<Macro>>) -> impl IntoView {
    let list = RwSignal::new(MacroList::default());
    let search = RwSignal::new(String::new());

    let are_many = Memo::new(move |_| MacroList::are_many(&macros.read()));
    let fold = Memo::new(move |_| list.read().fold(&macros.read()));
    let nothing = Memo::new(move |_| list.read().found_nothing(&macros.read()));
    let shown = Memo::new(move |_| {
        list.read()
            .shown(&macros.read())
            .into_iter()
            .map(|known| known.object)
            .collect::<Vec<_>>()
    });

    let type_in = move |text: String| {
        search.set(text.clone());
        list.update(|list| list.search_for(text));
    };

    view! {
        <Show when=move || are_many.get()>
            <SearchField label=MacroList::SEARCH value=search on_type=type_in />
        </Show>
        <ul class="macros">
            <For each=move || macros.get() key=|known| format!("{known:?}") let(known)>
                <MacroRow known shown />
            </For>
        </ul>
        {move || nothing.get().map(|words| view! { <p class="quiet">{words}</p> })}
        <Show when=move || fold.read().is_some()>
            <div class="fold">
                <Button
                    label=move || fold.get().unwrap_or_default()
                    look=Look::Bare
                    expanded=move || Some(list.read().is_unfolded())
                    on_press=move |()| list.update(MacroList::turn_over)
                />
            </div>
        </Show>
    }
}

#[component]
fn MacroRow(known: Macro, shown: Memo<Vec<String>>) -> impl IntoView {
    let entry = MacroEntry::new(expect_link(), expect_context::<Controls>(), &known);
    let object = known.object.clone();
    let router = expect_context::<Router>();
    let address = Route::path_to_edit(&Subject::Macro {
        name: known.name.clone(),
    });

    let parameters = known.takes_parameters().then(|| {
        view! {
            <IconButton
                label=format!("Parameters of {}", known.name)
                icon=Icon::Settings
                expanded=move || Some(entry.is_open())
                on_press=move |()| entry.turn_over()
            />
        }
    });

    view! {
        <li class="macro" hidden=move || !shown.read().contains(&object)>
            <div class="macro-about">
                <p class="macro-name">
                    <LongName name=known.name.clone() />
                </p>
                {known
                    .description
                    .clone()
                    .map(|words| {
                        let title = words.clone();

                        view! {
                            <p class="macro-words" title=title>
                                {words}
                            </p>
                        }
                    })}
            </div>
            <span class="macro-deeds">
                {parameters}
                <IconButton
                    label=format!("{} {}", FileDeed::Edit.label(), known.name)
                    icon=FileDeed::Edit.icon()
                    on_press=move |()| {
                        if let Some(address) = &address {
                            router.go(address);
                        }
                    }
                />
                <ActionButton
                    action=Signal::derive(move || entry.form.read().run_as_seen())
                    label=Signal::stored("Run".to_owned())
                    spoken=format!("Run {}", known.name)
                    look=Signal::derive(move || {
                        if entry.is_open() { Look::Primary } else { Look::Plain }
                    })
                    sent=entry.sent
                />
            </span>
            <Show when=move || entry.is_open()>
                <Parameters entry parameters=known.parameters.clone() name=known.name.clone() />
            </Show>
        </li>
    }
}

#[derive(Clone, Copy)]
pub struct MacroEntry {
    controls: Controls,
    form: RwSignal<MacroForm>,
    sent: RwSignal<Option<Sent>>,
    outcome: Memo<Outcome>,
}

impl MacroEntry {
    pub fn new(link: Link, controls: Controls, known: &Macro) -> Self {
        let sent = RwSignal::new(None);

        Self {
            controls,
            form: RwSignal::new(MacroForm::of(known)),
            sent,
            outcome: link.outcome(sent.into()),
        }
    }

    pub fn is_open(self) -> bool {
        self.form.read().is_open()
    }

    pub fn turn_over(self) {
        self.form.update(MacroForm::turn_over);
    }

    pub fn take(self, index: usize, text: String) {
        self.form.update(|form| form.typed(index, text));
    }

    pub fn enter(self) {
        let form = self.form.get_untracked();

        if self.outcome.get_untracked() != Outcome::Waiting && !form.has_a_problem() {
            self.controls.press(&form.run(), self.sent);
        }
    }
}

#[component]
fn Parameters(entry: MacroEntry, parameters: Vec<MacroParameter>, name: String) -> impl IntoView {
    let fields = parameters
        .into_iter()
        .enumerate()
        .map(|(index, parameter)| {
            view! {
                <TextField
                    label=parameter.name.clone()
                    placeholder=parameter.placeholder()
                    value=move || entry.form.read().text(index).to_owned()
                    problem=move || entry.form.read().problem(index)
                    on_type=move |text| entry.take(index, text)
                    on_enter=move |()| entry.enter()
                />
            }
        })
        .collect_view();

    view! {
        <div class="macro-form" role="group" aria-label=format!("Parameters of {name}")>
            {fields}
        </div>
    }
}
