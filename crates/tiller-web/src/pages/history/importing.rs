use leptos::{html, prelude::*};
use tiller_client::{PrintImport, Ticket, format};
use tiller_protocol::calls::history::HistoryImported;
use wasm_bindgen::JsCast as _;
use web_sys::HtmlElement;

use crate::{
    link::{Feed, Link, expect_link},
    parts::{
        button::{Button, Look},
        dialog::Dialog,
        text_field::TextField,
    },
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Answer {
    #[default]
    NotAsked,
    Waiting,
    Came(Vec<String>),
    Refused(String),
}

#[derive(Clone, Copy)]
pub struct ImportDesk {
    link: Link,
    pub entered: RwSignal<Option<PrintImport>>,
    not_sent: RwSignal<Option<String>>,
    sent: RwSignal<Option<Ticket<HistoryImported>>>,
    pub answer: Memo<Answer>,
}

impl ImportDesk {
    pub fn new(link: Link) -> Self {
        let sent = RwSignal::new(None::<Ticket<HistoryImported>>);

        Self {
            link,
            entered: RwSignal::new(None),
            not_sent: RwSignal::new(None),
            sent,
            answer: link.follow(Feed::Answers, move |_| answer_to(sent.read().as_ref())),
        }
    }

    pub fn open(self) {
        self.forget_the_answer();
        self.entered.set(Some(PrintImport::default()));
    }

    pub fn close(self) {
        self.entered.set(None);
        self.forget_the_answer();
    }

    pub fn change(self, change: impl FnOnce(&mut PrintImport)) {
        self.entered.update(|entered| {
            if let Some(entered) = entered {
                change(entered);
            }
        });
        self.not_sent.set(None);

        if matches!(self.answer.get_untracked(), Answer::Refused(_)) {
            self.sent.set(None);
        }
    }

    pub fn send(self) {
        if self.answer.get_untracked() == Answer::Waiting {
            return;
        }

        let Some(call) = self
            .entered
            .with_untracked(|entered| entered.as_ref().map(PrintImport::call))
        else {
            return;
        };

        self.forget_the_answer();

        let Some(call) = call else {
            self.not_sent.set(Some(PrintImport::NO_ADDRESS.to_owned()));
            return;
        };

        match self.link.ask(&call) {
            Ok(ticket) => self.sent.set(Some(ticket)),
            Err(problem) => self
                .not_sent
                .set(Some(format::sentence(&problem.to_string()))),
        }
    }

    pub fn problem(self) -> Option<String> {
        self.not_sent.get().or_else(|| match self.answer.get() {
            Answer::Refused(problem) => Some(problem),
            Answer::NotAsked | Answer::Waiting | Answer::Came(_) => None,
        })
    }

    fn forget_the_answer(self) {
        self.not_sent.set(None);
        self.sent.set(None);
    }
}

fn answer_to(sent: Option<&Ticket<HistoryImported>>) -> Answer {
    match sent.map(Ticket::outcome) {
        None => Answer::NotAsked,
        Some(None) => Answer::Waiting,
        Some(Some(Ok(imported))) => Answer::Came(PrintImport::what_came(imported)),
        Some(Some(Err(problem))) => Answer::Refused(PrintImport::problem(problem)),
    }
}

fn focus_the_first(container: NodeRef<html::Div>, selector: &str) {
    let first = container
        .get_untracked()
        .and_then(|container| container.query_selector(selector).ok().flatten())
        .and_then(|first| first.dyn_into::<HtmlElement>().ok());

    if let Some(element) = first {
        let _it_is_only_focus = element.focus();
    }
}

#[component]
pub fn ImportButton() -> impl IntoView {
    let link = expect_link();
    let desk = ImportDesk::new(link);
    let is_offered = link.follow(Feed::Printer, PrintImport::is_offered);
    let is_open = Memo::new(move |_| desk.entered.read().is_some());

    view! {
        <Show when=move || is_offered.get()>
            <Button label=PrintImport::OPEN look=Look::Bare on_press=move |()| desk.open() />
        </Show>
        <Show when=move || is_open.get()>
            <Dialog title=PrintImport::TITLE on_close=move |()| desk.close()>
                <Contents desk />
            </Dialog>
        </Show>
    }
}

#[component]
fn Contents(desk: ImportDesk) -> impl IntoView {
    let came = Memo::new(move |_| match desk.answer.get() {
        Answer::Came(lines) => Some(lines),
        Answer::NotAsked | Answer::Waiting | Answer::Refused(_) => None,
    });

    move || match came.get() {
        Some(lines) => view! { <WhatCame desk lines /> }.into_any(),
        None => view! { <Fields desk /> }.into_any(),
    }
}

#[component]
fn WhatCame(desk: ImportDesk, lines: Vec<String>) -> impl IntoView {
    let buttons = NodeRef::<html::Div>::new();

    buttons.on_load(move |_| focus_the_first(buttons, "button"));

    view! {
        {lines.into_iter().map(|line| view! { <p>{line}</p> }).collect_view()}
        <div class="dialog-buttons" node_ref=buttons>
            <Button label=PrintImport::CLOSE look=Look::Primary on_press=move |()| desk.close() />
        </div>
    }
}

#[component]
fn Fields(desk: ImportDesk) -> impl IntoView {
    let address = NodeRef::<html::Div>::new();
    let problem = Memo::new(move |_| desk.problem());

    Effect::new(move |_| {
        if problem.read().is_some() {
            focus_the_first(address, "input");
        }
    });

    let typed = move |look: fn(&PrintImport) -> &String| {
        Signal::derive(move || {
            desk.entered
                .read()
                .as_ref()
                .map_or_default(|entered| look(entered).clone())
        })
    };

    view! {
        <p>{PrintImport::ABOUT}</p>
        <div node_ref=address>
            <TextField
                label=PrintImport::ADDRESS
                placeholder=PrintImport::ADDRESS_EXAMPLE
                help=PrintImport::ADDRESS_HELP
                value=typed(|entered| &entered.address)
                problem
                on_type=move |text| desk.change(|entered| entered.address = text)
                on_enter=move |()| desk.send()
            />
        </div>
        <TextField
            label=PrintImport::API_KEY
            help=PrintImport::API_KEY_HELP
            value=typed(|entered| &entered.api_key)
            on_type=move |text| desk.change(|entered| entered.api_key = text)
            on_enter=move |()| desk.send()
            is_secret=true
        />
        <div class="dialog-buttons">
            <Button label=PrintImport::BACK on_press=move |()| desk.close() />
            <Button
                label=PrintImport::SEND
                look=Look::Primary
                is_busy=Signal::derive(move || desk.answer.get() == Answer::Waiting)
                on_press=move |()| desk.send()
            />
        </div>
    }
}
