use leptos::prelude::*;
use tiller_client::{Action, JobCard, MachineBlank, MachineDeed, Section};

use crate::{
    browser::seconds_east,
    controls::ActionButton,
    link::{Feed, expect_link},
    parts::{
        button::{Button, Look},
        card::Card,
        empty::Empty,
        icon::Icon,
        say_once::SayOnce,
    },
};

fn facts(section: Section) -> impl IntoView {
    let lines = section
        .facts
        .into_iter()
        .map(|(label, value)| {
            view! {
                <div>
                    <dt>{label}</dt>
                    <dd>{value}</dd>
                </div>
            }
        })
        .collect_view();

    view! { <dl class="told">{lines}</dl> }
}

fn look_of(action: &Action) -> Look {
    if *action == MachineDeed::ShutDown.action() {
        Look::Danger
    } else {
        Look::Plain
    }
}

#[component]
pub fn ComputerCard() -> impl IntoView {
    let link = expect_link();
    let blank = link.follow(Feed::Printer, MachineBlank::of);
    let section = link.follow(Feed::Printer, |session| {
        Section::about_the_computer(session, seconds_east)
    });
    let actions = link.follow(Feed::Printer, MachineDeed::over_the_computer);
    let shared = link.follow(Feed::Printer, MachineDeed::shared_refusal);
    let afterwards = link.follow(Feed::Printer, |session| {
        JobCard::of(session, seconds_east)?.afterwards
    });

    let buttons = move || {
        actions
            .get()
            .into_iter()
            .map(|action| {
                let look = look_of(&action);

                view! { <ActionButton action look /> }
            })
            .collect_view()
    };
    let nothing = move || {
        blank.get().map(|blank| {
            view! {
                <Empty icon=Icon::Machine title=blank.title words=blank.words>
                    {blank
                        .can_try_again
                        .then(|| {
                            view! {
                                <Button
                                    label="Try again"
                                    on_press=move |()| link.read_computer_again()
                                />
                            }
                        })}
                </Empty>
            }
        })
    };
    let waiting = move || {
        afterwards.get().map(|afterwards| {
            view! {
                <div class="print-afterwards">
                    <p>{afterwards.words}</p>
                    <ActionButton action=afterwards.deed.action label=afterwards.deed.label />
                </div>
            }
        })
    };

    view! {
        <Card title="This computer">
            {nothing} {move || section.get().map(facts)} {waiting} <SayOnce reason=shared>
                <div class="cluster">{buttons}</div>
            </SayOnce>
        </Card>
    }
}

#[component]
pub fn Versions() -> impl IntoView {
    let section = expect_link().follow(Feed::Printer, Section::about_the_versions);

    view! {
        <Card title=move || {
            section.read().title.to_owned()
        }>{move || facts(section.get())}</Card>
    }
}
