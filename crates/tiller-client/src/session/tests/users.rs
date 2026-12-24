use super::*;
use crate::{ShownKey, UserForm, UserReason, UsersCard};

const OLD: &str = "the first password";
const NEW: &str = "a different password";
const KEY: &str = "old-api-key";
const RENEWED: &str = "renewed-api-key";

fn receive(session: &mut Session, reply: &Value) {
    session.received(START, &reply.to_string()).unwrap();
}

fn answer(session: &mut Session, method: &str, result: &Value) -> Value {
    let frame = session.next_frame().unwrap();
    let request: Value = serde_json::from_str(&frame).unwrap();

    assert_eq!(request["method"], method);

    receive(
        session,
        &json!({"jsonrpc":"2.0","id":request["id"],"result":result}),
    );
    request["params"].clone()
}

fn list(session: &mut Session, names: &[&str]) {
    let users = names
        .iter()
        .map(|name| json!({"username":name,"source":"moonraker","created_on":1_700_000_000}))
        .collect::<Vec<_>>();

    answer(session, "access.users.list", &json!({"users":users}));
}

fn managing(name: &str, source: &str) -> Session {
    let mut session = live_session();

    session
        .server
        .as_mut()
        .unwrap()
        .components
        .push("authorization".to_owned());
    session.press(START, &UsersCard::read(), None).unwrap();
    answer(
        &mut session,
        "access.get_user",
        &json!({"username":name,"source":source,"created_on":null}),
    );
    list(&mut session, &["anna"]);
    session.take_changes();
    session
}

fn card(session: &Session) -> UsersCard {
    UsersCard::of(session, |_| 0).unwrap()
}

fn agreed(session: &mut Session, action: &Action) -> Ticket<Acknowledged> {
    let Err(SessionError::NotAgreedTo(question)) = session.press(START, action, None) else {
        panic!("no question");
    };

    assert!(!session.has_unsent());
    session.press(START, action, Some(&question)).unwrap()
}

#[test]
fn users_are_listed_and_adding_one_never_takes_their_login() {
    let mut session = managing("anna", "moonraker");
    let pass = Credential::RefreshToken {
        username: "anna".to_owned(),
        token: "original-token".to_owned(),
    };

    session.introduction = Introduction::with(Some(pass.clone()));

    let shown = card(&session);

    assert_eq!(shown.rows[0].title, "anna (you)");
    assert!(shown.rows[0].created.as_ref().unwrap().contains("2023"));
    assert!(shown.rows[0].refusal.is_some());
    assert!(matches!(
        session.press(START, &UsersCard::remove("anna"), None),
        Err(SessionError::NotOffered(Reason::Users(
            UserReason::Yourself
        )))
    ));

    let add = UserForm::Add.enter(" bob ", NEW, NEW).unwrap();
    let ticket = session.press(START, &add, None).unwrap();
    let sent = answer(
        &mut session,
        "access.post_user",
        &json!({"username":"bob","source":"moonraker","token":"bob-token","refresh_token":"bob-pass","action":"user_created"}),
    );

    assert_eq!(sent, json!({"username":"bob","password":NEW}));
    assert_eq!(session.credential(), Some(&pass));
    assert!(
        !format!("{add:?}{session:?}{ticket:?}{:?}", session.take_changes()).contains("bob-token")
    );
    assert!(!format!("{add:?}").contains(NEW));

    list(&mut session, &["anna", "bob"]);

    let change = UserForm::Password.enter(OLD, NEW, NEW).unwrap();

    assert!(!format!("{change:?}").contains(OLD));
    assert!(!format!("{change:?}").contains(NEW));

    session.press(START, &change, None).unwrap();

    let sent = answer(
        &mut session,
        "access.user.password",
        &json!({"username":"anna","action":"user_password_reset"}),
    );

    assert_eq!(sent, json!({"password":OLD,"new_password":NEW}));
    assert_eq!(session.credential(), Some(&pass));

    let remove = UsersCard::remove("bob");
    let question = session.offer(&remove).question().unwrap().clone();

    assert!(question.title.contains("bob"));
    assert!(question.consequence.contains("sessions"));

    agreed(&mut session, &remove);

    let removed = answer(
        &mut session,
        "access.delete_user",
        &json!({"username":"bob","action":"user_deleted"}),
    );

    assert_eq!(removed, json!({"username":"bob"}));

    list(&mut session, &["anna"]);

    assert_eq!(card(&session).rows.len(), 1);
}

#[test]
fn names_and_passwords_are_checked_here_and_refusals_arrive_in_the_servers_words() {
    let mut session = managing("anna", "moonraker");

    assert_eq!(
        UserForm::Add.enter(" ", NEW, NEW),
        Err(UserReason::NameMissing)
    );
    assert_eq!(
        UserForm::Password.enter("", NEW, NEW),
        Err(UserReason::OldMissing)
    );

    for form in [UserForm::Add, UserForm::Password] {
        assert_eq!(form.enter("anna", "", ""), Err(UserReason::PasswordMissing));
        assert_eq!(form.enter("anna", NEW, ""), Err(UserReason::RepeatMissing));
        assert_eq!(form.enter("anna", NEW, OLD), Err(UserReason::Different));
    }

    for (action, words) in [
        (
            UserForm::Add.enter("anna", NEW, NEW).unwrap(),
            "User anna already exists",
        ),
        (
            UserForm::Password.enter("wrong", NEW, NEW).unwrap(),
            "Invalid Password",
        ),
    ] {
        let ticket = session.press(START, &action, None).unwrap();
        let request: Value = serde_json::from_str(&session.next_frame().unwrap()).unwrap();

        receive(
            &mut session,
            &json!({"jsonrpc":"2.0","id":request["id"],"error":{"code":400,"message":words}}),
        );

        assert_eq!(
            ticket.outcome().unwrap().as_ref().unwrap_err().to_string(),
            words
        );
    }
}

#[test]
fn a_changed_list_changes_the_question_and_a_visitor_has_no_password() {
    for (name, source) in [
        ("_TRUSTED_USER_", "moonraker"),
        ("_API_KEY_USER_", "moonraker"),
        ("somebody", "cloudflare"),
    ] {
        let mut session = managing(name, source);
        let action = UsersCard::remove("anna");

        let question = session.offer(&action).question().unwrap().clone();

        assert!(card(&session).password.is_err());
        assert!(question.consequence.contains("last user"));
        assert!(
            !session
                .offer(&UserForm::Password.enter(OLD, NEW, NEW).unwrap())
                .is_offered()
        );

        receive(
            &mut session,
            &json!({"jsonrpc":"2.0","method":"notify_user_created","params":[{"username":"bob"}]}),
        );
        list(&mut session, &["anna", "bob"]);

        assert_eq!(card(&session).rows.len(), 2);
        assert!(matches!(
            session.press(START, &action, Some(&question)),
            Err(SessionError::NotAgreedTo(_))
        ));

        receive(
            &mut session,
            &json!({"jsonrpc":"2.0","method":"notify_user_deleted","params":[{"username":"bob"}]}),
        );
        list(&mut session, &["anna"]);

        assert_eq!(card(&session).rows.len(), 1);
    }
}

#[test]
fn only_the_open_view_receives_the_key_and_renewal_replaces_only_a_key_credential() {
    for credential in [None, Some(Credential::ApiKey(KEY.to_owned()))] {
        let mut session = managing("_API_KEY_USER_", "moonraker");

        session.introduction = Introduction::with(credential.clone());

        let shown = ShownKey::default();
        let ticket = session.press(START, &shown.show(), None).unwrap();

        assert_eq!(shown.revealed(), None);

        answer(&mut session, "access.get_api_key", &json!(KEY));

        assert_eq!(shown.revealed(), Some(KEY));
        assert!(
            !format!(
                "{shown:?}{ticket:?}{session:?}{:?}{:?}",
                card(&session),
                session.take_changes()
            )
            .contains(KEY)
        );

        let gone = shown.while_open();

        drop(shown);

        assert!(gone.upgrade().is_none());

        let renewal = agreed(&mut session, &UsersCard::renew());

        answer(&mut session, "access.post_api_key", &json!(RENEWED));

        let changes = session.take_changes();

        assert_eq!(changes.is_about(Topic::ApiKey), credential.is_some());
        assert_eq!(
            session.credential().cloned(),
            credential.map(|_| Credential::ApiKey(RENEWED.to_owned()))
        );
        assert!(
            !format!("{changes:?}{renewal:?}{session:?}{:?}", card(&session)).contains(RENEWED)
        );
    }
}

#[test]
fn lost_renewals_say_what_may_have_happened_and_nothing_is_replayed() {
    let mut session = managing("_API_KEY_USER_", "moonraker");

    session.introduction = Introduction::with(Some(Credential::ApiKey(KEY.to_owned())));

    let ticket = agreed(&mut session, &UsersCard::renew());

    session.next_frame().unwrap();
    session.closed();

    assert!(matches!(ticket.outcome(), Some(Err(CallError::Lost))));
    assert!(
        session
            .take_changes()
            .told
            .iter()
            .any(|notice| notice.title.contains("may have changed"))
    );

    let mut server = Server::new();

    session.opened(START);
    server.converse(&mut session, START);

    assert!(
        !server
            .asked
            .iter()
            .any(|name| name == "access.post_api_key")
    );
    assert!(!UsersCard::available(&session));
}

#[test]
fn leaving_while_the_key_is_on_its_way_leaves_nowhere_to_put_it() {
    let mut session = managing("anna", "moonraker");
    let shown = ShownKey::default();
    let gone = shown.while_open();

    let ticket = session.press(START, &shown.show(), None).unwrap();

    drop(shown);

    assert!(gone.upgrade().is_none());

    answer(&mut session, "access.get_api_key", &json!(KEY));

    assert!(!format!("{ticket:?}{session:?}{:?}", session.take_changes()).contains(KEY));
}
