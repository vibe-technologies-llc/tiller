use leptos::prelude::*;
use tiller_client::{NetworkCameraForm, OfferedCamera};

use crate::{
    controls::ActionButton,
    link::{Feed, expect_link},
    pages::settings::{FormButtons, FormDesk},
    parts::{
        button::{Button, Look},
        card::Card,
        dialog::Dialog,
        icon::Icon,
        text_field::TextField,
    },
};

#[component]
pub fn Adding() -> impl IntoView {
    let can_be_added = expect_link().follow(Feed::Printer, OfferedCamera::can_be_added);

    view! {
        <Show when=move || can_be_added.get()>
            <Offers />
        </Show>
    }
}

#[component]
fn Offers() -> impl IntoView {
    let link = expect_link();
    let desk = FormDesk::<NetworkCameraForm>::new(link);
    let is_open = desk.is_open();
    let missing = link.follow(Feed::Printer, OfferedCamera::missing_program);
    let found = link.follow(Feed::Printer, OfferedCamera::all);
    let is_nothing_found = Memo::new(move |_| found.read().is_empty());

    Effect::new(move |_| desk.close_once_kept());

    view! {
        <Card title=OfferedCamera::TITLE>
            {move || {
                missing.get().map(|words| view! {
                    <p class="camera-trouble" role="status">{words}</p>
                })
            }}
            <Show when=move || is_nothing_found.get()>
                <p class="quiet">{OfferedCamera::NONE}</p>
            </Show>
            <ul class="machine-rows">
                <For each=move || found.get() key=|one| format!("{one:?}") let(offered)>
                    <OfferedLine offered />
                </For>
                <OfferedLine offered=OfferedCamera::test_picture() />
            </ul>
            <div class="cluster">
                <Button
                    label=NetworkCameraForm::OPEN
                    icon=Icon::Plus
                    refused=missing
                    on_press=move |()| desk.open(NetworkCameraForm::new)
                />
                <Button
                    label=OfferedCamera::LOOK_AGAIN
                    look=Look::Bare
                    icon=Icon::Restart
                    on_press=move |()| link.read_cameras_again()
                />
            </div>
        </Card>
        <Show when=move || is_open.get()>
            <Dialog title=NetworkCameraForm::TITLE on_close=move |()| desk.close()>
                <Fields desk />
            </Dialog>
        </Show>
    }
}

#[component]
pub fn OfferedLine(offered: OfferedCamera) -> impl IntoView {
    let spoken = format!("Put on {}", offered.name);

    view! {
        <li>
            <span class="machine-row-text">
                <span class="machine-row-name">{offered.name}</span>
                <span class="row-words">{offered.words}</span>
            </span>
            <span class="machine-row-deeds">
                <ActionButton action=Signal::stored(offered.action) spoken=Some(spoken) />
            </span>
        </li>
    }
}

#[component]
fn Fields(desk: FormDesk<NetworkCameraForm>) -> impl IntoView {
    let save = move |()| desk.save(NetworkCameraForm::enter);

    view! {
        <p class="quiet">{NetworkCameraForm::ABOUT}</p>
        <TextField
            label=NetworkCameraForm::ADDRESS
            placeholder=NetworkCameraForm::ADDRESS_EXAMPLE
            value=desk.read(|form| form.address().to_owned())
            problem=desk.problem(|form, _| form.address_problem())
            on_type=move |text| desk.change(|form| form.type_address(text))
            on_enter=save
        />
        <TextField
            label=NetworkCameraForm::NAME
            placeholder=NetworkCameraForm::NAME_EXAMPLE
            value=desk.read(|form| form.name().to_owned())
            problem=desk.problem(|form, _| form.name_problem())
            on_type=move |text| desk.change(|form| form.type_name(text))
            on_enter=save
        />
        <TextField
            label=NetworkCameraForm::USER
            value=desk.read(|form| form.user().to_owned())
            on_type=move |text| desk.change(|form| form.type_user(text))
            on_enter=save
        />
        <TextField
            label=NetworkCameraForm::PASSWORD
            value=desk.read(|form| form.password().to_owned())
            is_secret=true
            on_type=move |text| desk.change(|form| form.type_password(text))
            on_enter=save
        />
        <FormButtons
            desk
            back=NetworkCameraForm::BACK
            save=NetworkCameraForm::SAVE
            enter=NetworkCameraForm::enter
        />
    }
}
