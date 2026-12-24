use leptos::prelude::*;
use tiller_client::{
    Phone, ReceiverCode, ReceiverForm, ReceiverRow, ReceiverText, ShownReceivers, ShownTest, Topic,
};

use super::desk::{FormButtons, FormDesk};
use crate::{
    browser::copy,
    controls::Controls,
    link::{Feed, Link, expect_link},
    parts::{
        button::{Button, IconButton, Look},
        card::Card,
        choice::Choice,
        dialog::Dialog,
        icon::Icon,
        qr::QrPicture,
        switch::HeldSwitch,
        text_field::TextField,
        tick::Tick,
    },
};

pub fn follow_the_receivers(link: Link) -> Memo<Option<ShownReceivers>> {
    link.follow(Feed::Printer, ShownReceivers::of)
}

pub fn follow_the_code(link: Link) -> Memo<Option<ReceiverCode>> {
    link.follow(Feed::Topic(Topic::Receivers), |session| {
        session.receivers().code().cloned()
    })
}

#[component]
pub fn NoticesCard() -> impl IntoView {
    let link = expect_link();
    let controls = expect_context::<Controls>();
    let desk = FormDesk::<ReceiverForm>::new(link);

    let shown = follow_the_receivers(link);
    let code = follow_the_code(link);
    let is_served = Memo::new(move |_| shown.read().is_some());
    let is_open = desk.is_open();
    let title = desk.read(ReceiverForm::title);

    Effect::new(move |_| desk.close_once_kept());
    on_cleanup(move || link.forget_the_code());

    view! {
        <Show when=move || is_served.get()>
            <Card title=ShownReceivers::TITLE>
                <List shown controls desk />
            </Card>
        </Show>
        <Show when=move || is_open.get()>
            <Dialog title=move || title.get() on_close=move |()| desk.close()>
                <Fields desk />
            </Dialog>
        </Show>
        {move || code.get().map(|code| view! { <CodeDialog code controls /> })}
    }
}

#[component]
fn List(
    shown: Memo<Option<ShownReceivers>>,
    controls: Controls,
    desk: FormDesk<ReceiverForm>,
) -> impl IntoView {
    let link = desk.link;
    let rows = Memo::new(move |_| {
        shown
            .read()
            .as_ref()
            .map_or_default(|shown| shown.rows.clone())
    });
    let ids = Memo::new(move |_| {
        rows.read()
            .iter()
            .map(|row| row.id.clone())
            .collect::<Vec<_>>()
    });
    let nothing = Memo::new(move |_| shown.read().as_ref().and_then(|shown| shown.nothing));
    let problem = Memo::new(move |_| {
        shown
            .read()
            .as_ref()
            .and_then(|shown| shown.problem.clone())
    });
    let refused = Signal::derive(move || {
        shown
            .read()
            .as_ref()
            .and_then(|shown| shown.refused.clone())
    });

    let set_up = move |()| {
        if let Some(shown) = shown.get_untracked() {
            controls.press(&shown.set_up, RwSignal::new(None));
        }
    };

    let line = move |id: String| {
        let row = Memo::new(move |before: Option<&ReceiverRow>| {
            rows.read()
                .iter()
                .find(|row| row.id == id)
                .or(before)
                .cloned()
                .unwrap_or_else(ReceiverRow::example)
        });

        view! {
            <ReceiverLine
                row=row
                on_switch=Callback::new(move |_| link.press(&row.read_untracked().switch))
                on_test=move |()| {
                    controls.press(&row.read_untracked().test, RwSignal::new(None));
                }
                on_change=move |()| {
                    let receiver = row.read_untracked().receiver.clone();

                    desk.open(move |session| ReceiverForm::of(session, &receiver));
                }
                on_remove=move |()| {
                    controls.press(&row.read_untracked().removal, RwSignal::new(None));
                }
            />
        }
    };

    view! {
        <p class="quiet">{ShownReceivers::ABOUT}</p>
        <p class="field-problem">{problem}</p>
        <Show when=move || problem.read().is_some()>
            <div class="cluster">
                <Button
                    label=ShownReceivers::TRY_AGAIN
                    on_press=move |()| link.read_receivers_again()
                />
            </div>
        </Show>
        <p>{nothing}</p>
        <ul class="machine-rows receivers">
            <For each=move || ids.get() key=Clone::clone children=line />
        </ul>
        <div class="cluster">
            <Show when=move || nothing.get().is_some()>
                <Button
                    label=ShownReceivers::SET_UP
                    look=Look::Primary
                    icon=Icon::Plus
                    refused
                    on_press=set_up
                />
            </Show>
            <Button
                label=ShownReceivers::ANOTHER
                refused
                on_press=move |()| desk.open(ReceiverForm::new)
            />
        </div>
    }
}

#[component]
pub fn ReceiverLine(
    #[prop(into)] row: Signal<ReceiverRow>,
    on_switch: Callback<bool, Option<crate::link::Sent>>,
    #[prop(into)] on_test: Callback<()>,
    #[prop(into)] on_change: Callback<()>,
    #[prop(into)] on_remove: Callback<()>,
) -> impl IntoView {
    let tested = Memo::new(move |_| row.read().tested.clone());
    let is_testing =
        Signal::derive(move || tested.read().as_ref().is_some_and(|test| test.is_under_way));

    view! {
        <li>
            <span class="machine-row-text">
                <span class="machine-row-name">{move || row.read().name.clone()}</span>
                <span class="row-words">
                    {move || {
                        let row = row.read();

                        format!("{}, {}", row.service, row.leads_to)
                    }}
                </span>
                <span class="row-words">{move || row.read().words.clone()}</span>
            </span>
            <span class="machine-row-deeds">
                <Button
                    label=ReceiverRow::TEST
                    spoken=Signal::derive(move || {
                        Some(format!("Send a test to {}", row.read().name))
                    })
                    refused=Signal::derive(move || row.read().test_refused.clone())
                    is_busy=is_testing
                    on_press=on_test
                />
                <IconButton
                    label=Signal::derive(move || format!("{} {}", ReceiverRow::CHANGE, row.read().name))
                    icon=Icon::Pencil
                    on_press=on_change
                />
                <IconButton
                    label=Signal::derive(move || format!("{} {}", ReceiverRow::REMOVE, row.read().name))
                    icon=Icon::Bin
                    on_press=on_remove
                />
            </span>
            <HeldSwitch
                label=Signal::derive(move || format!("Tell {}", row.read().name))
                is_on=Signal::derive(move || row.read().is_on)
                refused=Signal::derive(move || row.read().switch_refused.clone())
                on_turn=on_switch
            />
            <Tested tested />
        </li>
    }
}

#[component]
fn Tested(tested: Memo<Option<ShownTest>>) -> impl IntoView {
    view! {
        <p
            class="tested"
            role="status"
            class:quiet=move || !tested.read().as_ref().is_some_and(|test| test.is_trouble)
            class:field-problem=move || tested.read().as_ref().is_some_and(|test| test.is_trouble)
        >
            {move || tested.get().map(|test| test.words)}
        </p>
    }
}

#[component]
fn CodeDialog(code: ReceiverCode, controls: Controls) -> impl IntoView {
    let link = expect_link();
    let phone = RwSignal::new(Phone::default());
    let copied = RwSignal::new(None::<bool>);
    let code = StoredValue::new(code);

    let row = link.follow(Feed::Printer, move |session| {
        code.with_value(|code| {
            ReceiverRow::all(session)
                .into_iter()
                .find(|row| row.id == code.id)
        })
    });
    let tested = Memo::new(move |_| row.read().as_ref().and_then(|row| row.tested.clone()));
    let close = move |()| link.forget_the_code();

    let picture = move || {
        let phone = phone.get();

        code.with_value(|code| code.qr(phone).cloned())
            .map(|code| view! { <QrPicture code label=ReceiverCode::PICTURE /> })
    };
    let copy_words = move || match copied.get() {
        None => ReceiverCode::COPY,
        Some(true) => ReceiverCode::COPIED,
        Some(false) => ReceiverCode::NOT_COPIED,
    };

    view! {
        <Dialog title=ReceiverCode::TITLE.to_owned() on_close=close>
            <p>{ReceiverCode::INSTALL}</p>
            <Choice
                label=Phone::CHOICE
                names=Phone::ALL.iter().map(|phone| phone.name().to_owned()).collect()
                chosen=Signal::derive(move || {
                    Phone::ALL.iter().position(|one| *one == phone.get()).unwrap_or_default()
                })
                on_choose=move |index: usize| {
                    if let Some(chosen) = Phone::ALL.get(index) {
                        phone.set(*chosen);
                    }
                }
                is_segmented=true
            />
            <p>{move || phone.get().words()}</p>
            {picture}
            <div class="address-line">
                <span aria-label=ReceiverCode::ADDRESS>{code.with_value(|code| code.address().to_owned())}</span>
                <Button
                    label=Signal::derive(move || copy_words().to_owned())
                    on_press=move |()| {
                        copied.set(Some(code.with_value(|code| copy(code.address()))));
                    }
                />
            </div>
            <p>{code.with_value(ReceiverCode::own_server)}</p>
            <p>{code.with_value(|code| code.warnings.join("\n"))}</p>
            <div class="cluster">
                <Button
                    label=ReceiverRow::TEST
                    refused=Signal::derive(move || {
                        row.read().as_ref().and_then(|row| row.test_refused.clone())
                    })
                    is_busy=Signal::derive(move || {
                        tested.read().as_ref().is_some_and(|test| test.is_under_way)
                    })
                    on_press=move |()| {
                        if let Some(row) = row.get_untracked() {
                            controls.press(&row.test, RwSignal::new(None));
                        }
                    }
                />
            </div>
            <Tested tested />
            <p>{ReceiverCode::ONLY_NOW}</p>
            <div class="dialog-buttons">
                <Button label=ReceiverCode::CLOSE on_press=close />
            </div>
        </Dialog>
    }
}

#[component]
fn ReceiverInput(desk: FormDesk<ReceiverForm>, which: ReceiverText) -> impl IntoView {
    let field = desk
        .form
        .with_untracked(|form| form.as_ref().map(|form| form.field(which)))?;

    Some(view! {
        <TextField
            label=field.label.to_owned()
            placeholder=field.example
            value=desk.read(move |form| form.text(which).to_owned())
            problem=desk.read(move |form| form.problem(which))
            on_type=move |text| desk.change(|form| form.type_text(which, text))
            on_enter=move |()| desk.save(ReceiverForm::enter)
            is_secret=field.is_secret
        />
        {field.help.map(|help| view! { <p class="quiet">{help}</p> })}
    })
}

#[component]
fn Fields(desk: FormDesk<ReceiverForm>) -> impl IntoView {
    let services = desk
        .form
        .with_untracked(|form| form.as_ref().and_then(ReceiverForm::services));
    let save = desk.form.with_untracked(|form| {
        form.as_ref()
            .map_or(ReceiverForm::SAVE, ReceiverForm::save_words)
    });

    let service = desk.read(ReceiverForm::service);
    let texts = desk.read(ReceiverForm::service_texts);
    let tells_shares = desk.read(ReceiverForm::tells_shares);
    let is_quiet = desk.read(ReceiverForm::is_quiet);
    let picture = desk.read(ReceiverForm::picture);

    let ticks = desk.form.with_untracked(|form| {
        form.as_ref().map_or_default(|form| {
            form.events()
                .into_iter()
                .enumerate()
                .map(|(index, (name, _))| {
                    view! {
                        <Tick
                            label=name.to_owned()
                            is_on=desk.read(move |form| {
                                form.events().get(index).is_some_and(|event| event.1)
                            })
                            on_tick=move |is_on| desk.change(|form| form.tick_event(index, is_on))
                        />
                    }
                })
                .collect_view()
        })
    });

    view! {
        {services.map(|names| {
            view! {
                <Choice
                    label=ReceiverForm::SERVICE
                    names=names.into_iter().map(str::to_owned).collect()
                    chosen=service
                    on_choose=move |index| desk.change(|form| form.choose_service(index))
                />
            }
        })}
        {move || {
            service.track();
            [ReceiverText::Name]
                .into_iter()
                .chain(texts.get())
                .map(|which| view! { <ReceiverInput desk which /> })
                .collect_view()
        }}
        <div class="ticks" role="group" aria-label=ReceiverForm::EVENTS>
            <span class="choice-label">{ReceiverForm::EVENTS}</span>
            {ticks}
        </div>
        <Show when=move || tells_shares.get()>
            <ReceiverInput desk which=ReceiverText::Shares />
        </Show>
        <HeldSwitch
            label=ReceiverForm::QUIET.to_owned()
            is_on=is_quiet
            on_turn=Callback::new(move |is_on| {
                desk.change(|form| form.set_quiet(is_on));
                None
            })
        />
        <Show when=move || is_quiet.get()>
            <ReceiverInput desk which=ReceiverText::From />
            <ReceiverInput desk which=ReceiverText::Until />
            <p class="quiet">{ReceiverForm::QUIET_HELP}</p>
        </Show>
        <Choice
            label=ReceiverForm::PICTURE
            names=ReceiverForm::pictures().into_iter().map(str::to_owned).collect()
            chosen=picture
            on_choose=move |index| desk.change(|form| form.choose_picture(index))
        />
        <p class="quiet">{ReceiverForm::PICTURE_HELP}</p>
        <ReceiverInput desk which=ReceiverText::Opens />
        <FormButtons desk back=ReceiverForm::BACK save enter=ReceiverForm::enter />
    }
}

#[cfg(test)]
mod tests;
