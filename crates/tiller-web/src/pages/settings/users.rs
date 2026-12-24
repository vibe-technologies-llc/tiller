use leptos::{ev::SubmitEvent, html, prelude::*};
use tiller_client::{Notice, ShownKey, SigningIn, UserForm, UserRow, UsersCard};

use crate::{
    browser::{copy, is_protected_on_the_way, seconds_east},
    controls::ActionButton,
    link::{Feed, Link, Outcome, Sent, expect_link},
    pages::sign_in::SignInForm,
    parts::{
        button::{Button, Look},
        card::Card,
        dialog::Dialog,
        icon::{Glyph, Icon},
    },
};

#[component]
pub fn Users() -> impl IntoView {
    let link = expect_link();
    let available = link.follow(Feed::Printer, UsersCard::available);

    let form = RwSignal::new(None::<UserForm>);

    view! {
        <Show when=move || available.get()><Panel form /></Show>
        {move || form.get().map(|which| view! { <Fields which form /> })}
    }
}

#[component]
fn Panel(form: RwSignal<Option<UserForm>>) -> impl IntoView {
    let link = expect_link();

    link.press(&UsersCard::read());

    let card = link.follow(Feed::Printer, |session| {
        UsersCard::of(session, seconds_east)
    });
    let signing_in = RwSignal::new(false);
    let can_sign_in = link.follow(Feed::Printer, |session| session.credential().is_none());

    let rows = move || {
        card.get().map(|card| {
            let empty = card.rows.is_empty();
            let lines = card.rows.into_iter().map(user_row).collect_view();

            view! {
                {empty.then(|| view! { <p class="quiet">{UsersCard::EMPTY}</p> })}
                <ul class="machine-rows">{lines}</ul>
                {card.password.err().map(|words| view! { <p class="quiet">{words}</p> })}
                <div class="cluster">
                    <Button label=UserForm::Add.label() icon=Icon::Plus is_busy=card.changing
                        on_press=move |()| form.set(Some(UserForm::Add)) />
                    <Show when=move || can_sign_in.get()>
                        <Button label=SigningIn::SIGN_IN on_press=move |()| signing_in.set(true) />
                    </Show>
                    {card.password.is_ok().then(|| view! {
                        <Button label=UserForm::Password.label() is_busy=card.changing
                            on_press=move |()| form.set(Some(UserForm::Password)) />
                    })}
                </div>
            }
        })
    };
    let revision =
        Memo::new(move |_| card.with(|card| card.as_ref().map(|card| card.key_revision)));
    let key = move || revision.get().map(|_| view! { <Key /> });

    view! {
        <Show when=move || card.read().is_some()>
            <Card title=UsersCard::TITLE>
                {rows}
                {key}
                <Warning />
            </Card>
        </Show>
        <Show when=move || signing_in.get() && can_sign_in.get()>
            <Dialog title=SigningIn::SIGN_IN on_close=move |()| signing_in.set(false)>
                <SignInForm required=false />
                <div class="dialog-buttons">
                    <Button label=UserForm::BACK on_press=move |()| signing_in.set(false) />
                </div>
            </Dialog>
        </Show>
    }
}

fn user_row(row: UserRow) -> impl IntoView {
    let action = UsersCard::remove(&row.name);
    let name = format!("{} {}", UsersCard::REMOVE, row.name);

    view! {
        <li>
            <span class="machine-row-text">
                <span class="machine-row-name">{row.title}</span>
                {row.created.map(|words| view! { <span class="row-words">{words}</span> })}
            </span>
            <span class="machine-row-deeds">
                <ActionButton action spoken=Some(name) />
            </span>
        </li>
    }
}

#[component]
fn Warning() -> impl IntoView {
    (!is_protected_on_the_way()).then(|| view! {
        <p class="sign-in-warning"><Glyph icon=Icon::Warning /><span>{SigningIn::UNPROTECTED}</span></p>
    })
}

#[component]
fn Key() -> impl IntoView {
    let link = expect_link();
    let key = RwSignal::new(None::<ShownKey>);
    let copied = RwSignal::new(None::<&'static str>);
    let sent = RwSignal::new(None);

    let outcome = link.outcome(sent.into());
    let visible = move || outcome.get() == Outcome::Done && key.read().is_some();
    let toggle = move |()| {
        copied.set(None);
        if key.get_untracked().is_some() && outcome.get_untracked() == Outcome::Done {
            key.set(None);
        } else {
            let shown = ShownKey::default();

            sent.set(link.press(&shown.show()));
            key.set(Some(shown));
        }
    };
    let copy_key = move |()| {
        let worked =
            key.with_untracked(|key| key.as_ref().and_then(ShownKey::revealed).is_some_and(copy));

        copied.set(Some(if worked {
            UsersCard::COPIED
        } else {
            UsersCard::COPY_FAILED
        }));
    };

    view! {
        <Show when=visible>
            <code class="shown-api-key">{move || key.with(|key| key.as_ref().and_then(ShownKey::revealed).map(str::to_owned))}</code>
        </Show>
        <div class="cluster">
            <Button label=move || if visible() { UsersCard::HIDE.to_owned() } else { UsersCard::SHOW.to_owned() }
                is_busy=move || outcome.get() == Outcome::Waiting on_press=toggle />
            <Show when=visible>
                <Button label=UsersCard::COPY on_press=copy_key />
                <span role="status">{copied}</span>
            </Show>
            <ActionButton action=UsersCard::renew() />
        </div>
    }
}

#[derive(Clone, Copy)]
struct Entry {
    link: Link,
    which: UserForm,
    sent: RwSignal<Option<Sent>>,
    outcome: Memo<Outcome>,
    problem: RwSignal<Option<String>>,
}

impl Entry {
    fn new(link: Link, which: UserForm) -> Self {
        let sent = RwSignal::new(None);

        Self {
            link,
            which,
            sent,
            outcome: link.outcome(sent.into()),
            problem: RwSignal::new(None),
        }
    }

    fn send(self, first: &str, new: &str, again: &str) {
        if self.outcome.get_untracked() == Outcome::Waiting {
            return;
        }

        match self.which.enter(first, new, again) {
            Ok(action) => {
                let refusal = self
                    .link
                    .read(|session| session.offer(&action).reason().map(ToString::to_string));

                if refusal.is_none() {
                    self.sent.set(self.link.press(&action));
                }

                self.problem.set(refusal);
            }

            Err(reason) => self.problem.set(Some(reason.to_string())),
        }
    }

    fn answered(self, form: RwSignal<Option<UserForm>>) {
        match self.outcome.get() {
            Outcome::Done => form.set(None),

            Outcome::Refused => {
                let words = self.sent.with_untracked(|sent| {
                    let error = sent.as_ref()?.outcome()?.as_ref().err()?;

                    Some(Notice::of_a_problem(self.which.label(), error).words)
                });

                self.problem.set(words);
            }

            Outcome::Nothing | Outcome::Waiting => {}
        }
    }
}

#[component]
fn Fields(which: UserForm, form: RwSignal<Option<UserForm>>) -> impl IntoView {
    let link = expect_link();
    let fields = [
        NodeRef::<html::Input>::new(),
        NodeRef::new(),
        NodeRef::new(),
    ];
    let entry = Entry::new(link, which);
    let is_password = which == UserForm::Password;
    let close = move |()| form.set(None);
    let busy = move || entry.outcome.get() == Outcome::Waiting;

    Effect::new(move |_| entry.answered(form));

    let submit = move |event: SubmitEvent| {
        event.prevent_default();

        let [Some(first), Some(new), Some(again)] = fields.map(|field| field.get_untracked())
        else {
            return;
        };

        entry.send(&first.value(), &new.value(), &again.value());
    };

    view! {
        <Dialog title=which.label() on_close=close>
            <form class="sign-in-form" on:submit=submit on:input=move |_| entry.problem.set(None)>
                <label class="field">{which.first()}
                    <input class="text-field" readonly=busy node_ref=fields[0] type=if is_password {"password"} else {"text"}
                        autocomplete=if is_password {"current-password"} else {"username"}
                        autocapitalize="off" spellcheck="false" />
                </label>
                <label class="field">{UserForm::NEW}
                    <input class="text-field" readonly=busy node_ref=fields[1] type="password" autocomplete="new-password" />
                </label>
                <label class="field">{UserForm::AGAIN}
                    <input class="text-field" readonly=busy node_ref=fields[2] type="password" autocomplete="new-password" />
                </label>
                <p class="field-problem" aria-live="polite">{entry.problem}</p>
                {is_password.then(|| view! { <p class="quiet">{UserForm::STAYS}</p> })}
                <Warning />
                <div class="dialog-buttons">
                    <Button label=UserForm::BACK look=Look::Plain on_press=close />
                    <button class="button primary" type="submit" disabled=busy aria-busy=busy>
                        <span>{which.label()}</span>
                    </button>
                </div>
            </form>
        </Dialog>
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use tiller_client::{Credential, Session};

    use super::*;
    use crate::{
        bench::Bench,
        browser::{pass_as_kept, since_the_epoch},
        controls::Controls,
        link::Lasts,
    };

    fn printer() -> Bench {
        let mut bench = Bench::beside(
            json!({
                "klippy_connected":true,"klippy_state":"ready","moonraker_version":"v0.9.3",
                "components":["authorization"]
            }),
            json!({}),
        );

        bench.answers(
            "access.get_user",
            json!({"username":"anna","source":"moonraker"}),
        );
        bench.answers(
            "access.users.list",
            json!({"users":[{"username":"anna","source":"moonraker"}]}),
        );
        bench.answers("access.get_api_key", json!("old"));
        bench.answers("access.post_api_key", json!("renewed"));
        bench
    }

    #[test]
    fn a_user_form_waits_for_its_answer_and_stays_open_with_the_servers_words() {
        for (which, words) in [
            (UserForm::Add, "User anna already exists"),
            (UserForm::Password, "Invalid Password"),
        ] {
            let bench = printer();
            let link = bench.link;

            link.press(&UsersCard::read());
            bench.answer_everything();

            let form = RwSignal::new(Some(which));
            let entry = Entry::new(link, which);

            entry.send("anna", "new", "new");
            entry.send("anna", "new", "new");
            entry.answered(form);

            assert_eq!(entry.outcome.get_untracked(), Outcome::Waiting);
            assert_eq!(form.get_untracked(), Some(which));

            let request: Value =
                serde_json::from_str(&link.change(Session::next_frame).unwrap()).unwrap();

            assert!(link.change(Session::next_frame).is_none());

            bench.hear(
                &json!({"jsonrpc":"2.0","id":request["id"],"error":{"code":400,"message":words}}),
            );
            entry.answered(form);

            assert_eq!(entry.problem.get_untracked().as_deref(), Some(words));
            assert_eq!(form.get_untracked(), Some(which));

            entry.send("bob", "new", "new");
            bench.answer_everything();
            entry.answered(form);

            assert_eq!(entry.problem.get_untracked(), None);
            assert_eq!(form.get_untracked(), None);
        }
    }

    #[test]
    fn a_lost_answer_is_told_in_the_open_form() {
        let bench = printer();
        let link = bench.link;

        link.press(&UsersCard::read());
        bench.answer_everything();

        let form = RwSignal::new(Some(UserForm::Add));
        let entry = Entry::new(link, UserForm::Add);

        entry.send("bob", "new", "new");
        link.change(Session::next_frame).unwrap();
        link.change(Session::closed);
        entry.answered(form);

        assert_eq!(form.get_untracked(), Some(UserForm::Add));
        assert!(
            entry
                .problem
                .get_untracked()
                .unwrap()
                .contains("connection was lost")
        );
    }

    #[test]
    fn managing_users_in_settings_asks_before_removing_or_renewing() {
        let mut bench = printer();

        let link = bench.link;
        let controls = Controls::new(link);
        let sent = RwSignal::new(None);

        link.press(&UsersCard::read());
        bench.answer_everything();
        bench.answers("access.post_user",json!({"username":"bob","token":"bob-token","refresh_token":"bob-pass","action":"user_created","source":"moonraker"}));
        bench.answers("access.users.list",json!({"users":[{"username":"anna","source":"moonraker"},{"username":"bob","source":"moonraker"}]}));
        link.press(&UserForm::Add.enter("bob", "added", "added").unwrap());

        let asked = bench.answer_everything();

        assert_eq!(
            asked[0],
            (
                "access.post_user".to_owned(),
                json!({"username":"bob","password":"added"})
            )
        );
        assert_eq!(
            link.read(|session| UsersCard::of(session, seconds_east).unwrap().rows.len()),
            2
        );

        bench.answers(
            "access.user.password",
            json!({"username":"anna","action":"user_password_reset"}),
        );
        link.press(&UserForm::Password.enter("old", "new", "new").unwrap());

        assert_eq!(
            bench.answer_everything()[0],
            (
                "access.user.password".to_owned(),
                json!({"password":"old","new_password":"new"})
            )
        );

        bench.answers(
            "access.delete_user",
            json!({"username":"bob","action":"user_deleted"}),
        );
        controls.press(&UsersCard::remove("bob"), sent);

        assert_eq!(bench.answer_everything(), []);
        assert_eq!(controls.question().unwrap().title, "Remove bob?");

        controls.answer_yes();

        assert_eq!(bench.answer_everything()[0].0, "access.delete_user");

        let key = ShownKey::default();

        link.press(&key.show());
        bench.answer_everything();

        assert_eq!(key.revealed(), Some("old"));

        controls.press(&UsersCard::renew(), sent);

        assert_eq!(bench.answer_everything(), []);
        assert!(controls.question().is_some());

        controls.answer_yes();

        assert_eq!(bench.answer_everything()[0].0, "access.post_api_key");
        assert!(link.read(|session| session.credential().is_none()));
        assert!(pass_as_kept(Lasts::OnThisDevice).is_none());
    }

    #[test]
    fn renewing_the_key_in_a_tab_keeps_it_for_the_same_length_as_before() {
        for lasts in Lasts::ALL {
            let mut bench = printer();

            let link = bench.link;
            let controls = Controls::new(link);

            bench.answers(
                "access.get_user",
                json!({"username":"_API_KEY_USER_","source":"moonraker"}),
            );
            link.sign_in(Credential::ApiKey("old".to_owned()), lasts);
            link.change(|session| session.opened(since_the_epoch()));
            bench.answer_everything();
            link.press(&UsersCard::read());
            bench.answer_everything();
            controls.press(&UsersCard::renew(), RwSignal::new(None));
            controls.answer_yes();
            bench.answer_everything();

            assert_eq!(
                pass_as_kept(lasts),
                Credential::ApiKey("renewed".to_owned()).to_be_kept()
            );

            link.sign_out();
        }
    }
}
