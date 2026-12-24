use leptos::{ev::SubmitEvent, html, prelude::*};
use tiller_client::{Rejection, SigningIn, SigningWay, Unfilled};

use crate::{
    browser::{is_held_in_a_hand, is_protected_on_the_way},
    link::{Feed, Lasts, Link, Standing, expect_link},
    parts::{
        choice::Choice,
        icon::{Glyph, Icon},
        tick::Tick,
    },
};

const WAYS: [SigningWay; 2] = [SigningWay::User, SigningWay::ApiKey];

#[derive(Clone, Copy)]
struct Typed {
    link: Link,
    way: RwSignal<usize>,
    api_key: RwSignal<String>,
    username: RwSignal<String>,
    password: RwSignal<String>,
    keeps: RwSignal<bool>,
    missing: RwSignal<Option<Unfilled>>,
    was_sent: RwSignal<bool>,
}

impl Typed {
    fn new(link: Link) -> Self {
        Self {
            link,
            way: RwSignal::new(0),
            api_key: RwSignal::default(),
            username: RwSignal::default(),
            password: RwSignal::default(),
            keeps: RwSignal::new(true),
            missing: RwSignal::new(None),
            was_sent: RwSignal::new(false),
        }
    }

    fn way_chosen(self) -> SigningWay {
        WAYS.get(self.way.get()).copied().unwrap_or_default()
    }

    fn submit(self) {
        let way = WAYS
            .get(self.way.get_untracked())
            .copied()
            .unwrap_or_default();
        let read = way.credential(
            &self.api_key.read_untracked(),
            &self.username.read_untracked(),
            &self.password.read_untracked(),
        );

        self.missing.set(read.as_ref().err().copied());

        if let Ok(credential) = read {
            let lasts = if self.keeps.get_untracked() {
                Lasts::OnThisDevice
            } else {
                Lasts::UntilTheTabCloses
            };

            self.was_sent.set(true);
            self.link.sign_in(credential, lasts);
        }
    }

    fn problem_of(self, field: Unfilled) -> Signal<Option<&'static str>> {
        Signal::derive(move || {
            self.missing
                .get()
                .filter(|missing| *missing == field)
                .map(Unfilled::words)
        })
    }
}

#[component]
pub fn SignInPage(printer_name: Signal<String>) -> impl IntoView {
    view! {
        <section class="sign-in card">
            <h1>{move || SigningIn::to(&printer_name.read())}</h1>
            <SignInForm required=true />
        </section>
    }
}

#[component]
pub fn SignInForm(required: bool) -> impl IntoView {
    let link = expect_link();
    let typed = Typed::new(link);
    let standing = link.standing();

    let answer = link.follow(Feed::Printer, |session| {
        (
            session.rejection().map(Rejection::sentence),
            session.wants_a_key(),
        )
    });
    let is_connected = Memo::new(move |_| standing.get() == Standing::Connected);

    let is_busy = Memo::new(move |_| {
        typed.was_sent.get() && is_connected.get() && !answer.with(|(_, is_refused)| *is_refused)
    });

    let submit = move |event: SubmitEvent| {
        event.prevent_default();

        if is_connected.get_untracked() && !is_busy.get_untracked() {
            typed.submit();
        }
    };
    let words = move || {
        answer.with(|(rejected, _)| {
            rejected
                .clone()
                .or_else(|| required.then(|| SigningIn::WANTED.to_owned()))
        })
    };
    let fields = move || match typed.way_chosen() {
        SigningWay::User => view! { <UserFields typed /> }.into_any(),
        SigningWay::ApiKey => view! { <KeyField typed /> }.into_any(),
    };

    view! {
            <p role="status">{words}</p>
            {(!is_protected_on_the_way())
                .then(|| {
                    view! {
                        <p class="sign-in-warning">
                            <Glyph icon=Icon::Warning />
                            <span>{SigningIn::UNPROTECTED}</span>
                        </p>
                    }
                })}
            <Choice
                label=SigningIn::SIGN_IN
                names=WAYS.map(|way| way.label().to_owned()).to_vec()
                chosen=typed.way
                on_choose=move |index| {
                    typed.missing.set(None);
                    typed.way.set(index);
                }
                is_segmented=true
            />
            <form class="sign-in-form" on:submit=submit>
                {fields}
                <Tick
                    label=SigningIn::KEEP_ON_THIS_DEVICE
                    note=SigningIn::NOT_KEPT.to_owned()
                    is_on=typed.keeps
                    on_tick=move |keeps| typed.keeps.set(keeps)
                />
                <button
                    type="submit"
                    class="button primary"
                    aria-disabled=move || (!is_connected.get()).then_some("true")
                    aria-busy=move || is_busy.get().then_some("true")
                >
                    <span>
                        {move || {
                            if is_busy.get() { SigningIn::SIGNING_IN } else { SigningIn::SIGN_IN }
                        }}
                    </span>
                </button>
                <p class="field-problem" aria-live="polite">
                    {move || (!is_connected.get()).then_some(SigningIn::NOT_CONNECTED)}
                </p>
            </form>
    }
}

#[component]
fn UserFields(typed: Typed) -> impl IntoView {
    let first = NodeRef::<html::Input>::new();

    first.on_load(|field| {
        if !is_held_in_a_hand() {
            request_animation_frame(move || {
                let _it_is_only_focus = field.focus();
            });
        }
    });

    view! {
        <Field
            label=SigningIn::USERNAME
            name="username"
            kind="text"
            autocomplete="username"
            value=typed.username
            problem=typed.problem_of(Unfilled::Username)
            node=first
        />
        <Field
            label=SigningIn::PASSWORD
            name="password"
            kind="password"
            autocomplete="current-password"
            value=typed.password
            problem=typed.problem_of(Unfilled::Password)
        />
        <p class="quiet">{SigningIn::PASSWORD_HELP}</p>
    }
}

#[component]
fn KeyField(typed: Typed) -> impl IntoView {
    view! {
        <Field
            label=SigningIn::API_KEY
            name="api-key"
            kind="password"
            autocomplete="off"
            value=typed.api_key
            problem=typed.problem_of(Unfilled::ApiKey)
        />
        <p class="quiet">{SigningIn::API_KEY_HELP}</p>
    }
}

#[component]
fn Field(
    label: &'static str,
    name: &'static str,
    kind: &'static str,
    autocomplete: &'static str,
    value: RwSignal<String>,
    problem: Signal<Option<&'static str>>,
    #[prop(optional)] node: NodeRef<html::Input>,
) -> impl IntoView {
    let field_id = format!("sign-in-{name}");
    let problem_id = format!("{field_id}-problem");
    let described_by = problem_id.clone();

    view! {
        <div class="field">
            <label for=field_id.clone()>{label}</label>
            <input
                id=field_id
                class="text-field"
                name=name
                type=kind
                autocomplete=autocomplete
                autocapitalize="off"
                spellcheck="false"
                aria-invalid=move || problem.get().is_some().then_some("true")
                aria-describedby=described_by
                node_ref=node
                prop:value=value
                on:input=move |event| value.set(event_target_value(&event))
            />
            <p class="field-problem" id=problem_id aria-live="polite">
                {problem}
            </p>
        </div>
    }
}
