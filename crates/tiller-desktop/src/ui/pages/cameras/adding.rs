use gpui::{
    AnyElement, Context, Entity, IntoElement, Render, Role, SharedString, Window, div, prelude::*,
    px,
};
use tiller_client::{Action, NetworkCameraForm, OfferedCamera, Session};

use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        pages::settings::form_dialog::{self, FieldOf, Form, FormDialog},
        parts::{
            button::{Button, Look},
            card::Card,
            icon::Icon,
            labelled::Labelled,
            text_field::Lettering,
        },
        skin::Skin,
    },
};

const GAP: f32 = 16.0;

pub struct Adding {
    controls: Controls,
    missing: Watch<Option<String>>,
    found: Watch<Vec<OfferedCamera>>,
    rows: Vec<(OfferedCamera, Entity<ActionButton>)>,
    test_picture: (OfferedCamera, Entity<ActionButton>),
}

impl Adding {
    pub fn new(controls: &Controls, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;
        let button = put_on(controls, &OfferedCamera::test_picture(), cx);

        cx.observe_self(Self::follow_what_was_found).detach();

        let mut adding = Self {
            missing: Watch::new(
                connection,
                Feed::Printer,
                cx,
                OfferedCamera::missing_program,
            ),
            found: Watch::new(connection, Feed::Printer, cx, OfferedCamera::all),
            controls: controls.clone(),
            rows: Vec::new(),
            test_picture: (OfferedCamera::test_picture(), button),
        };

        adding.follow_what_was_found(cx);
        adding
    }

    fn follow_what_was_found(&mut self, cx: &mut Context<Self>) {
        let found = self.found.get().clone();

        if self.rows.iter().map(|(offered, _)| offered).eq(&found) {
            return;
        }

        self.rows = found
            .into_iter()
            .map(|offered| {
                let button = put_on(&self.controls, &offered, cx);

                (offered, button)
            })
            .collect();
        cx.notify();
    }
}

fn put_on(
    controls: &Controls,
    offered: &OfferedCamera,
    cx: &mut Context<Adding>,
) -> Entity<ActionButton> {
    let button = cx.new(|cx| {
        ActionButton::new(controls.clone(), offered.action.clone(), Look::Plain, cx)
            .named(offered.action.label(), offered.in_words())
    });

    cx.observe(&button, |_, _, cx| cx.notify()).detach();
    button
}

pub fn offer_line(offered: &OfferedCamera, deed: impl IntoElement, skin: Skin) -> AnyElement {
    let name = SharedString::from(offered.name.clone());

    div()
        .id(name.clone())
        .role(Role::ListItem)
        .aria_label(format!("{name}. {}", offered.words))
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex_1()
                .min_w(px(200.0))
                .child(div().child(name))
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(skin.muted)
                        .child(offered.words),
                ),
        )
        .child(deed)
        .into_any_element()
}

impl Render for Adding {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let missing = self.missing.get().clone();
        let controls = self.controls.clone();
        let connection = self.controls.connection.clone();

        let rows = self
            .rows
            .iter()
            .chain([&self.test_picture])
            .map(|(offered, button)| offer_line(offered, button.clone(), skin));

        let network = Button::new("network camera", NetworkCameraForm::OPEN)
            .icon(Icon::Plus)
            .refused(missing.clone())
            .on_press(move |window, cx| {
                let form = controls.connection.read(cx).read(NetworkCameraForm::new);

                form_dialog::open(&controls, form, window, cx);
            });
        let look_again = Button::new("look again", OfferedCamera::LOOK_AGAIN)
            .icon(Icon::Restart)
            .look(Look::Bare)
            .on_press(move |_, cx| connection.read(cx).read_cameras_again());

        Card::new(OfferedCamera::TITLE)
            .children(missing.map(|words| {
                div()
                    .id("missing program")
                    .role(Role::Status)
                    .aria_label(words.clone())
                    .text_color(skin.warning)
                    .child(words)
            }))
            .when(self.rows.is_empty(), |card| {
                card.child(div().text_color(skin.muted).child(OfferedCamera::NONE))
            })
            .child(
                div()
                    .id("offered cameras")
                    .role(Role::List)
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .children(rows),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .child(network)
                    .child(look_again),
            )
    }
}

impl Form for NetworkCameraForm {
    const BACK: &'static str = Self::BACK;
    const SAVE: &'static str = Self::SAVE;

    fn title(&self) -> &'static str {
        Self::TITLE
    }

    fn fields(&self) -> Vec<FieldOf<Self>> {
        let field = |label: &'static str, example, take: fn(&mut Self, String)| FieldOf {
            label: label.into(),
            example,
            text: String::new(),
            lettering: Lettering::Words,
            is_masked: label == Self::PASSWORD,
            take: Box::new(take),
        };

        vec![
            field(Self::ADDRESS, Self::ADDRESS_EXAMPLE, Self::type_address),
            field(Self::NAME, Self::NAME_EXAMPLE, Self::type_name),
            field(Self::USER, "", Self::type_user),
            field(Self::PASSWORD, "", Self::type_password),
        ]
    }

    fn enter(&mut self, session: &Session) -> Option<Action> {
        self.enter(session)
    }

    fn draw(dialog: &FormDialog<Self>, cx: &mut Context<FormDialog<Self>>) -> AnyElement {
        let [address, name, user, password] = &dialog.fields[..] else {
            return gpui::Empty.into_any_element();
        };

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(div().text_color(Skin::of(cx).muted).child(Self::ABOUT))
            .child(
                Labelled::new(Self::ADDRESS, address)
                    .problem(dialog.problem(|form, _| form.address_problem(), cx)),
            )
            .child(
                Labelled::new(Self::NAME, name)
                    .problem(dialog.problem(|form, _| form.name_problem(), cx)),
            )
            .child(Labelled::new(Self::USER, user))
            .child(Labelled::new(Self::PASSWORD, password))
            .into_any_element()
    }
}
