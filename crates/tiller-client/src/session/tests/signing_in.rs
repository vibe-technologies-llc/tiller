use super::*;
use crate::{LoginWall, Rejection, SigningIn};

const KEY: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";
const PASSWORD: &str = "correct horse";
const PASS: &str = "refresh-1";
const RENEWALS: &str = "access.refresh_jwt";
const LOGINS: &str = "access.login";
const LOGOUTS: &str = "access.logout";

#[derive(PartialEq)]
enum Office {
    Works,
    TakesNoPass,
    OutOfOrder,
}

struct Gate {
    is_at_home: bool,
    office: Office,
    lets_in: bool,
    klipper: Server,
    asked: Vec<Request>,
}

impl Gate {
    fn new() -> Self {
        Self {
            is_at_home: false,
            office: Office::Works,
            lets_in: false,
            klipper: Server::new(),
            asked: Vec::new(),
        }
    }

    fn open(&mut self, session: &mut Session, now: Duration) {
        self.lets_in = self.is_at_home;
        session.opened(now);
        self.converse(session, now);
    }

    fn converse(&mut self, session: &mut Session, now: Duration) {
        while let Some(frame) = session.next_frame() {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let mut answer = self.answer(&request);

            answer["jsonrpc"] = json!("2.0");
            answer["id"] = serde_json::to_value(&request.id).unwrap();
            self.asked.push(request);
            session.received(now, &answer.to_string()).unwrap();
        }
    }

    fn answer(&mut self, request: &Request) -> Value {
        let refused =
            |code: i64, message: &str| json!({"error": {"code": code, "message": message}});
        let params = &request.params;

        match request.method.as_str() {
            LOGINS | RENEWALS if self.office == Office::OutOfOrder => {
                refused(500, "Internal Server Error")
            }

            LOGINS if params["password"] == PASSWORD => {
                self.lets_in = true;
                json!({"result": {
                    "username": params["username"],
                    "token": "token-1",
                    "refresh_token": PASS,
                    "action": "user_logged_in",
                    "source": "moonraker"
                }})
            }

            LOGINS => refused(400, "Invalid Password"),

            RENEWALS if self.office == Office::Works && params["refresh_token"] == PASS => {
                json!({"result": {
                    "username": "anna",
                    "token": "token-1",
                    "action": "user_jwt_refresh",
                    "source": "moonraker"
                }})
            }

            RENEWALS => refused(-32602, "Invalid Refresh Token"),

            LOGOUTS => {
                self.lets_in = self.is_at_home;
                json!({"result": {"username": "anna", "action": "user_logged_out"}})
            }

            "server.connection.identify" => {
                let shown = [&params["api_key"], &params["access_token"]];
                let is_right = params["api_key"] == KEY || params["access_token"] == "token-1";

                if shown.iter().any(|shown| !shown.is_null()) && !is_right {
                    return refused(-32602, "Invalid API Key");
                }

                self.lets_in |= is_right;

                if self.lets_in {
                    json!({"result": {"connection_id": 1}})
                } else {
                    refused(-32602, "Unauthorized")
                }
            }

            method if self.lets_in => json!({"result": self.klipper.result(method)}),
            _ => refused(-32602, "Unauthorized"),
        }
    }

    fn times(&self, method: &str) -> usize {
        self.asked
            .iter()
            .filter(|request| request.method == method)
            .count()
    }
}

fn session_showing(credential: Credential) -> Session {
    let mut options = SessionOptions::new("tiller-test", "0.1.0", ClientKind::Other);

    options.credential = Some(credential);
    Session::new(options)
}

fn anna_with(password: &str) -> Credential {
    Credential::Password {
        username: "anna".to_owned(),
        password: password.to_owned(),
    }
}

fn annas_pass() -> Credential {
    Credential::RefreshToken {
        username: "anna".to_owned(),
        token: PASS.to_owned(),
    }
}

#[test]
fn a_printer_that_wants_a_key_says_so_and_is_followed_once_it_is_given() {
    for credential in [Credential::ApiKey(KEY.to_owned()), anna_with(PASSWORD)] {
        let mut session = session();
        let mut gate = Gate::new();

        gate.open(&mut session, START);

        assert!(session.wants_a_key());
        assert_eq!(session.summary().headline, SigningIn::HEADLINE);
        assert_eq!(session.summary().advice, SigningIn::WANTED);

        session.sign_in(START, credential);

        assert!(!session.wants_a_key());

        gate.converse(&mut session, START);

        assert_eq!(session.phase(), Phase::Live);
        assert_eq!(session.rejection(), None);
    }
}

#[test]
fn a_password_is_sent_once_and_what_the_server_gives_for_it_takes_its_place() {
    let mut session = session_showing(anna_with(PASSWORD));
    let mut gate = Gate::new();

    gate.open(&mut session, START);

    assert_eq!(session.phase(), Phase::Live);
    assert_eq!(session.credential(), Some(&annas_pass()));
    assert_eq!(session.signed_in_as(), Some("anna"));

    session.closed();
    gate.open(&mut session, START + seconds(7200));

    assert_eq!(session.phase(), Phase::Live);
    assert_eq!(gate.times(LOGINS), 1);
    assert_eq!(gate.times(RENEWALS), 1);
}

#[test]
fn a_wrong_password_is_told_in_the_servers_words_and_never_tried_again() {
    let mut session = session_showing(anna_with("wrong"));
    let mut gate = Gate::new();

    gate.open(&mut session, START);

    for turn in 1..5 {
        session.tick(START + POLL * turn);
        gate.converse(&mut session, START + POLL * turn);
    }

    assert!(session.wants_a_key());
    assert_eq!(gate.times(LOGINS), 1);
    assert_eq!(
        session.rejection().unwrap().sentence(),
        "The printer did not let you in: Invalid Password"
    );
}

#[test]
fn a_password_whose_answer_was_lost_is_not_sent_again() {
    let mut session = session_showing(anna_with(PASSWORD));
    let mut gate = Gate::new();

    session.opened(START);

    assert!(session.next_frame().unwrap().contains(PASSWORD));

    session.closed();
    gate.open(&mut session, START);

    assert!(session.wants_a_key());
    assert_eq!(gate.times(LOGINS), 0);
}

#[test]
fn a_key_that_is_refused_is_dropped_and_asked_for_in_words() {
    let shown = [
        (Credential::ApiKey("old".to_owned()), Rejection::ApiKey),
        (annas_pass(), Rejection::SignIn),
        (Credential::AccessToken("old".to_owned()), Rejection::SignIn),
    ];

    for (credential, rejection) in shown {
        let mut session = session_showing(credential);
        let mut gate = Gate::new();

        gate.office = Office::TakesNoPass;
        gate.open(&mut session, START);

        let asked_at_first = gate.times(RENEWALS) + gate.times("server.connection.identify");

        session.tick(START + POLL);
        gate.converse(&mut session, START + POLL);

        assert!(session.wants_a_key());
        assert_eq!(session.credential(), None);
        assert_eq!(session.rejection(), Some(&rejection));
        assert_eq!(session.summary().advice, rejection.advice());
        assert_eq!(
            gate.times(RENEWALS) + gate.times("server.connection.identify"),
            asked_at_first
        );
    }
}

#[test]
fn a_wrong_key_does_not_keep_a_trusted_computer_out() {
    let mut session = session_showing(Credential::ApiKey("old".to_owned()));
    let mut gate = Gate::new();

    gate.is_at_home = true;
    gate.open(&mut session, START);

    assert_eq!(session.phase(), Phase::Live);
    assert_eq!(session.rejection(), Some(&Rejection::ApiKey));
}

#[test]
fn a_server_that_cannot_renew_just_now_is_asked_again_with_the_same_pass() {
    let mut session = session_showing(annas_pass());
    let mut gate = Gate::new();

    gate.office = Office::OutOfOrder;
    gate.open(&mut session, START);

    assert_eq!(session.phase(), Phase::Refused);
    assert!(!session.wants_a_key());

    gate.office = Office::Works;
    session.tick(START + POLL);
    gate.converse(&mut session, START + POLL);

    assert_eq!(session.phase(), Phase::Live);
    assert_eq!(session.credential(), Some(&annas_pass()));
}

#[test]
fn a_user_signed_out_elsewhere_is_asked_to_sign_in_again() {
    for overview_only in [false, true] {
        let mut session = session_showing(annas_pass());
        let mut gate = Gate::new();
        let left = |name: &str| {
            json!({
                "jsonrpc": "2.0",
                "method": "notify_user_logged_out",
                "params": [{"username": name}]
            })
            .to_string()
        };

        session.options.overview_only = overview_only;
        gate.open(&mut session, START);
        session.received(START, &left("bert")).unwrap();

        assert_eq!(session.phase(), Phase::Live);

        gate.lets_in = false;
        session.received(START, &left("anna")).unwrap();
        gate.converse(&mut session, START);

        assert!(session.wants_a_key());
        assert_eq!(session.rejection(), Some(&Rejection::SignIn));
    }
}

#[test]
fn signing_out_tells_the_server_and_forgets_the_pass() {
    let mut session = session_showing(annas_pass());
    let mut gate = Gate::new();

    gate.open(&mut session, START);
    session.sign_out(START).unwrap();
    gate.converse(&mut session, START);

    assert_eq!(gate.times(LOGOUTS), 1);
    assert!(session.wants_a_key());
    assert_eq!(session.rejection(), None);

    let mut away = session_showing(annas_pass());

    assert!(matches!(
        away.sign_out(START),
        Err(SessionError::NotConnected)
    ));
    assert_eq!(away.credential(), None);
}

#[test]
fn klipper_coming_back_does_not_interrupt_a_login() {
    let mut session = session_showing(anna_with(PASSWORD));
    let mut gate = Gate::new();

    session.opened(START);

    for news in ["notify_klippy_ready", "notify_klippy_disconnected"] {
        let news = json!({"jsonrpc": "2.0", "method": news}).to_string();

        session.received(START, &news).unwrap();
    }

    gate.converse(&mut session, START);

    assert_eq!(session.phase(), Phase::Live);
}

#[test]
fn the_stop_goes_out_ahead_of_a_login() {
    let mut session = session_showing(anna_with(PASSWORD));

    session.opened(START);
    session.emergency_stop().unwrap();

    assert_eq!(
        method(&session.next_frame().unwrap()),
        "printer.emergency_stop"
    );
}

#[test]
fn a_key_that_waits_to_be_asked_for_is_shown_only_to_a_server_that_asks() {
    for is_let_in in [true, false] {
        let mut gate = Gate::new();
        let mut session = session_showing(Credential::ApiKey(KEY.to_owned()));

        gate.lets_in = is_let_in;
        session.opened_without_showing_a_key(seconds(1));
        gate.converse(&mut session, seconds(1));

        let shown = gate
            .asked
            .iter()
            .filter(|request| request.params["api_key"] == KEY)
            .count();

        assert_eq!(session.phase(), Phase::Live);
        assert_eq!(shown, usize::from(!is_let_in));
    }
}

#[test]
fn a_wrong_key_that_waited_is_refused_once_and_a_person_is_asked() {
    let mut gate = Gate::new();
    let mut session = session_showing(Credential::ApiKey("wrong".to_owned()));

    session.opened_without_showing_a_key(seconds(1));
    gate.converse(&mut session, seconds(1));

    assert!(session.wants_a_key());
    assert_eq!(session.rejection(), Some(&Rejection::ApiKey));
}

#[test]
fn a_token_to_fetch_with_is_needed_only_by_a_session_that_holds_a_credential() {
    let mut gate = Gate::new();
    let mut trusted = session();

    gate.is_at_home = true;
    gate.open(&mut trusted, seconds(1));

    assert_eq!(trusted.phase(), Phase::Live);
    assert!(!trusted.needs_a_token());

    for credential in [
        Credential::ApiKey(KEY.to_owned()),
        Credential::Password {
            username: "anna".to_owned(),
            password: PASSWORD.to_owned(),
        },
    ] {
        let mut gate = Gate::new();
        let mut session = session_showing(credential);

        gate.open(&mut session, seconds(1));

        assert_eq!(session.phase(), Phase::Live);
        assert!(session.needs_a_token());

        session.closed();

        assert!(session.needs_a_token());
    }
}

#[test]
fn the_login_stands_until_the_printer_lets_somebody_in() {
    let mut session = session();
    let mut gate = Gate::new();
    let mut wall = LoginWall::default();

    assert!(!wall.look(&session, None));

    gate.open(&mut session, START);

    assert!(wall.look(&session, None));

    session.sign_in(START, anna_with("wrong"));

    assert!(wall.look(&session, None));

    gate.converse(&mut session, START);

    assert!(wall.look(&session, None));

    session.closed();

    assert!(wall.look(&session, None));

    gate.open(&mut session, START + seconds(1));
    session.sign_in(START, anna_with(PASSWORD));
    gate.converse(&mut session, START + seconds(1));

    assert!(!wall.look(&session, None));
}

#[test]
fn a_server_that_is_away_is_no_login_and_one_that_says_so_is() {
    let session = session();
    let mut wall = LoginWall::default();

    let away = wall.look(&session, None);
    let trusting = wall.look(&session, Some(false));
    let asking = wall.look(&session, Some(true));
    let with_a_pass = LoginWall::default().look(&session_showing(annas_pass()), Some(true));

    assert_eq!(
        [away, trusting, asking, with_a_pass],
        [false, false, true, false]
    );
}

#[test]
fn a_credential_forgotten_here_is_not_told_to_the_server() {
    let mut session = session_showing(annas_pass());
    let mut gate = Gate::new();

    gate.open(&mut session, START);
    session.forget_credential(START);
    gate.converse(&mut session, START);

    assert_eq!(session.credential(), None);
    assert_eq!(gate.times(LOGOUTS), 0);
}
