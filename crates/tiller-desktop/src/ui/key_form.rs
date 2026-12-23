use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Window, div,
    prelude::*, px,
};
use tiller_client::{Credential, SigningIn};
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Way {
    #[default]
    ApiKey,
    User,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Missing {
    ApiKey,
    Username,
    Password,
}

pub struct KeyForm {
    way: Way,
    api_key: Entity<TextField>,
    username: Entity<TextField>,
    password: Entity<TextField>,
    missing: Option<Missing>,
    is_protected_on_the_way: bool,
}

impl EventEmitter<KeyFormEvent> for KeyForm {}

impl Focusable for KeyForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.way {
            Way::ApiKey => self.api_key.focus_handle(cx),
            Way::User => self.username.focus_handle(cx),
        }
    }
}

impl Way {
    const ALL: [Self; 2] = [Self::ApiKey, Self::User];

    fn label(self) -> &'static str {
        match self {
            Self::ApiKey => SigningIn::API_KEY,
            Self::User => SigningIn::USER,
        }
    }
}

impl Missing {
    fn words(self) -> &'static str {
        match self {
            Self::ApiKey => SigningIn::API_KEY_MISSING,
            Self::Username => SigningIn::USERNAME_MISSING,
            Self::Password => SigningIn::PASSWORD_MISSING,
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
            way: Way::default(),
            api_key,
            username,
            password,
            missing: None,
            is_protected_on_the_way: address.is_protected_on_the_way(),
        }
    }

    pub fn credential(&mut self, cx: &mut Context<Self>) -> Option<Credential> {
        let read = match self.way {
            Way::ApiKey => self.read_the_api_key(cx),
            Way::User => self.read_the_user(cx),
        };

        self.missing = read.as_ref().err().copied();
        cx.notify();
        read.ok()
    }

    fn read_the_api_key(&self, cx: &App) -> Result<Credential, Missing> {
        let key = self.api_key.read(cx).text().trim();

        if key.is_empty() {
            Err(Missing::ApiKey)
        } else {
            Ok(Credential::ApiKey(key.to_owned()))
        }
    }

    fn read_the_user(&self, cx: &App) -> Result<Credential, Missing> {
        let username = self.username.read(cx).text().trim();
        let password = self.password.read(cx).text();

        if username.is_empty() {
            Err(Missing::Username)
        } else if password.is_empty() {
            Err(Missing::Password)
        } else {
            Ok(Credential::Password {
                username: username.to_owned(),
                password: password.to_owned(),
            })
        }
    }

    fn choose(&mut self, way: Way, cx: &mut Context<Self>) {
        self.way = way;
        self.missing = None;
        cx.emit(KeyFormEvent::Changed);
        cx.notify();
    }

    fn problem_of(&self, fields: Missing) -> Option<&'static str> {
        self.missing
            .filter(|missing| *missing == fields)
            .map(Missing::words)
    }
}

impl Render for KeyForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let form = cx.entity();
        let selected = Way::ALL.iter().position(|way| *way == self.way);

        let fields = match self.way {
            Way::ApiKey => vec![
                Labelled::new(SigningIn::API_KEY, &self.api_key)
                    .problem(self.problem_of(Missing::ApiKey))
                    .help(SigningIn::API_KEY_HELP),
            ],

            Way::User => vec![
                Labelled::new(SigningIn::USERNAME, &self.username)
                    .problem(self.problem_of(Missing::Username)),
                Labelled::new(SigningIn::PASSWORD, &self.password)
                    .problem(self.problem_of(Missing::Password))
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
                Way::ALL.map(Way::label),
                selected.unwrap_or_default(),
                move |index, _, cx| {
                    if let Some(way) = Way::ALL.get(index) {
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
