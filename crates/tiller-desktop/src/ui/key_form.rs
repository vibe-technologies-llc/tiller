use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Window, div,
    prelude::*, px,
};
use tiller_client::{Credential, SigningIn, SigningWay, Unfilled};
use tiller_link::Address;

use crate::ui::{
    parts::{
        icon::{Glyph, Icon},
        labelled::Labelled,
        tabs::Tabs,
        text_field::{TextField, TextFieldEvent},
    },
    skin::Skin,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyFormEvent {
    Changed,
    Submitted,
}

const WAYS: [SigningWay; 2] = [SigningWay::ApiKey, SigningWay::User];

pub struct KeyForm {
    way: SigningWay,
    api_key: Entity<TextField>,
    username: Entity<TextField>,
    password: Entity<TextField>,
    missing: Option<Unfilled>,
    is_protected_on_the_way: bool,
}

impl EventEmitter<KeyFormEvent> for KeyForm {}

impl Focusable for KeyForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.way {
            SigningWay::ApiKey => self.api_key.focus_handle(cx),
            SigningWay::User => self.username.focus_handle(cx),
        }
    }
}

impl KeyForm {
    pub fn new(address: &Address, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let api_key = cx.new(|cx| TextField::new(SigningIn::API_KEY, "", window, cx).masked());
        let username = cx.new(|cx| TextField::new(SigningIn::USERNAME, "", window, cx));
        let password = cx.new(|cx| TextField::new(SigningIn::PASSWORD, "", window, cx).masked());

        for field in [&api_key, &username, &password] {
            cx.subscribe(field, |form, _, event, cx| match event {
                TextFieldEvent::Submitted => cx.emit(KeyFormEvent::Submitted),
                TextFieldEvent::Left => {}

                TextFieldEvent::Changed => {
                    form.missing = None;
                    cx.emit(KeyFormEvent::Changed);
                    cx.notify();
                }
            })
            .detach();
        }

        Self {
            way: SigningWay::default(),
            api_key,
            username,
            password,
            missing: None,
            is_protected_on_the_way: address.is_protected_on_the_way(),
        }
    }

    pub fn credential(&mut self, cx: &mut Context<Self>) -> Option<Credential> {
        let read = self.way.credential(
            self.api_key.read(cx).text(),
            self.username.read(cx).text(),
            self.password.read(cx).text(),
        );

        self.missing = read.as_ref().err().copied();
        cx.notify();
        read.ok()
    }

    fn choose(&mut self, way: SigningWay, cx: &mut Context<Self>) {
        self.way = way;
        self.missing = None;
        cx.emit(KeyFormEvent::Changed);
        cx.notify();
    }

    fn problem_of(&self, fields: Unfilled) -> Option<&'static str> {
        self.missing
            .filter(|missing| *missing == fields)
            .map(Unfilled::words)
    }
}

impl Render for KeyForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let form = cx.entity();
        let selected = WAYS.iter().position(|way| *way == self.way);

        let fields = match self.way {
            SigningWay::ApiKey => vec![
                Labelled::new(SigningIn::API_KEY, &self.api_key)
                    .problem(self.problem_of(Unfilled::ApiKey))
                    .help(SigningIn::API_KEY_HELP),
            ],

            SigningWay::User => vec![
                Labelled::new(SigningIn::USERNAME, &self.username)
                    .problem(self.problem_of(Unfilled::Username)),
                Labelled::new(SigningIn::PASSWORD, &self.password)
                    .problem(self.problem_of(Unfilled::Password))
                    .help(SigningIn::PASSWORD_HELP),
            ],
        };

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(Tabs::new(
                "ways",
                SigningIn::SIGN_IN,
                WAYS.map(SigningWay::label),
                selected.unwrap_or_default(),
                move |index, _, cx| {
                    if let Some(way) = WAYS.get(index) {
                        form.update(cx, |form, cx| form.choose(*way, cx));
                    }
                },
            ))
            .children(fields)
            .when(!self.is_protected_on_the_way, |form| {
                form.child(
                    div()
                        .id("unprotected")
                        .debug_selector(|| "unprotected".to_owned())
                        .flex()
                        .gap(px(12.0))
                        .text_size(px(13.0))
                        .line_height(px(19.0))
                        .child(Glyph::new(Icon::Warning).colour(skin.warning))
                        .child(div().flex_1().min_w_0().child(SigningIn::UNPROTECTED)),
                )
            })
    }
}
