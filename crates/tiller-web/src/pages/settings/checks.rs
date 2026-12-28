use leptos::prelude::*;
use tiller_client::{Check, CheckRow, OwnTestForm, OwnTestKind, OwnTestRow};

use super::{
    desk::{FormButtons, FormDesk},
    units::why_nothing_is_kept,
};
use crate::{
    controls::Controls,
    link::{Feed, Link, Sent, expect_link},
    parts::{
        button::{Button, IconButton},
        card::Card,
        choice::Choice,
        dialog::Dialog,
        icon::Icon,
        switch::HeldSwitch,
        text_field::TextField,
    },
};

pub fn follow_the_checks(link: Link) -> Memo<Vec<CheckRow>> {
    link.follow(Feed::Printer, CheckRow::all)
}

pub fn follow_the_tests(link: Link) -> Memo<Vec<OwnTestRow>> {
    link.follow(Feed::Printer, OwnTestRow::all)
}

pub fn turn(link: Link, check: Check, is_on: bool) -> Option<Sent> {
    let press = link.read(|session| {
        CheckRow::all(session)
            .into_iter()
            .find(|row| row.check == check && row.is_on != is_on)
            .map(|row| row.press)
    })?;

    link.press(&press)
}

#[component]
pub fn ChecksCard() -> impl IntoView {
    let link = expect_link();
    let rows = follow_the_checks(link);
    let refused = why_nothing_is_kept(link);

    let lines = link
        .read(CheckRow::all)
        .into_iter()
        .map(|row| {
            let check = row.check;
            let is_on = Memo::new(move |_| {
                rows.read()
                    .iter()
                    .any(|row| row.check == check && row.is_on)
            });

            view! {
                <CheckLine
                    title=row.title
                    about=row.about
                    is_on
                    refused
                    on_turn=move |is_on| turn(link, check, is_on)
                />
            }
        })
        .collect_view();

    view! {
        <Card title=CheckRow::TITLE>
            <p class="quiet">{CheckRow::ABOUT}</p>
            <p class="field-problem">{refused}</p>
            <ul class="checks">{lines}</ul>
        </Card>
    }
}

#[component]
pub fn CheckLine(
    title: &'static str,
    about: &'static str,
    #[prop(into)] is_on: Signal<bool>,
    #[prop(optional, into)] refused: Signal<Option<String>>,
    #[prop(into)] on_turn: Callback<bool, Option<Sent>>,
) -> impl IntoView {
    view! {
        <li>
            <HeldSwitch label=title is_on refused on_turn />
            <p class="quiet">{about}</p>
        </li>
    }
}

#[component]
pub fn OwnTestsCard() -> impl IntoView {
    let link = expect_link();
    let controls = expect_context::<Controls>();
    let desk = FormDesk::<OwnTestForm>::new(link);
    let rows = follow_the_tests(link);
    let refused = why_nothing_is_kept(link);
    let is_empty = Memo::new(move |_| rows.read().is_empty());
    let is_open = desk.is_open();

    Effect::new(move |_| desk.close_once_kept());

    let shown = move |row: OwnTestRow| {
        let deletion = row.deletion;

        view! {
            <OwnTestLine
                title=row.title
                refused
                on_delete=move |()| controls.press(&deletion, RwSignal::new(None))
            />
        }
    };

    view! {
        <Card title=OwnTestRow::TITLE>
            <Show
                when=move || !is_empty.get()
                fallback=|| view! { <p class="quiet">{OwnTestRow::NONE}</p> }
            >
                <ul class="machine-rows">
                    <For each=move || rows.get() key=|row| format!("{row:?}") children=shown />
                </ul>
            </Show>
            <div class="cluster">
                <Button
                    label=OwnTestForm::NEW
                    icon=Icon::Plus
                    refused
                    on_press=move |()| desk.open(|_| OwnTestForm::default())
                />
            </div>
        </Card>
        <Show when=move || is_open.get()>
            <Dialog title=OwnTestForm::NEW on_close=move |()| desk.close()>
                <Fields desk />
            </Dialog>
        </Show>
    }
}

#[component]
pub fn OwnTestLine(
    title: String,
    #[prop(optional, into)] refused: Signal<Option<String>>,
    #[prop(into)] on_delete: Callback<()>,
) -> impl IntoView {
    let delete = format!("Delete {title}");

    view! {
        <li>
            <span class="machine-row-text">
                <span class="machine-row-name">{title}</span>
            </span>
            <span class="machine-row-deeds">
                <IconButton label=delete icon=Icon::Bin refused on_press=on_delete />
            </span>
        </li>
    }
}

#[component]
fn Fields(desk: FormDesk<OwnTestForm>) -> impl IntoView {
    let kind = desk.read(OwnTestForm::kind);
    let chosen = Memo::new(move |_| {
        OwnTestKind::ALL
            .iter()
            .position(|one| *one == kind.get())
            .unwrap_or_default()
    });
    let choose = move |index: usize| {
        if let Some(kind) = OwnTestKind::ALL.get(index) {
            desk.change(|form| form.choose(*kind));
        }
    };
    let field = move || {
        let kind = kind.get();
        let unit = kind.unit();

        let label = if unit.is_empty() {
            kind.label().to_owned()
        } else {
            format!("{}, {unit}", kind.label())
        };

        view! {
            <TextField
                label
                placeholder=kind.example()
                value=desk.read(|form| form.text().to_owned())
                problem=desk.problem(OwnTestForm::problem)
                on_type=move |text| desk.change(|form| form.type_text(text))
                on_enter=move |()| desk.save(OwnTestForm::enter)
                is_number=!unit.is_empty()
                is_code=true
            />
        }
    };

    view! {
        <div class="test-kinds">
            <Choice
                label=OwnTestForm::KIND
                names=OwnTestKind::ALL.map(|kind| kind.label().to_owned()).to_vec()
                chosen
                on_choose=choose
            />
        </div>
        {field}
        <FormButtons
            desk
            back=OwnTestForm::BACK
            save=OwnTestForm::SAVE
            enter=OwnTestForm::enter
        />
    }
}
