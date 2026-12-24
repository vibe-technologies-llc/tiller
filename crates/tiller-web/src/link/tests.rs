use serde_json::{Value, json};
use tiller_client::{Credential, Rejection, Session};
use tiller_protocol::Request;

use super::*;
use crate::browser::{keep_the_pass, pass_as_kept, since_the_epoch};

const PASSWORD: &str = "correct horse";
const PASS: &str = "refresh-1";

struct Gate {
    link: Link,
    lets_in: bool,
    _owner: Owner,
}

impl Gate {
    fn new() -> Self {
        let owner = Owner::new();

        owner.set();

        let mut options = options_of_the_page();

        options.credential = Pass::as_kept().credential();

        let mut gate = Self {
            link: Link::over(Session::new(options)),
            lets_in: false,
            _owner: owner,
        };

        gate.connect();
        gate
    }

    fn connect(&mut self) {
        self.lets_in = false;
        self.link
            .change(|session| session.opened(since_the_epoch()));
        self.converse();
    }

    fn converse(&mut self) {
        while let Some(frame) = self.link.change(Session::next_frame) {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let mut answer = self.answer(&request);

            answer["jsonrpc"] = json!("2.0");
            answer["id"] = serde_json::to_value(&request.id).unwrap();
            self.link.change(|session| {
                session
                    .received(since_the_epoch(), &answer.to_string())
                    .unwrap();
            });
        }
    }

    fn answer(&mut self, request: &Request) -> Value {
        let refused =
            |code: i64, message: &str| json!({"error": {"code": code, "message": message}});
        let renewed = json!({"result": {
            "username": "anna", "token": "token-1",
            "action": "user_jwt_refresh", "source": "moonraker"
        }});
        let params = &request.params;

        match request.method.as_str() {
            "access.login" if params["password"] == PASSWORD => json!({"result": {
                "username": "anna", "token": "token-1", "refresh_token": PASS,
                "action": "user_logged_in", "source": "moonraker"
            }}),

            "access.login" => refused(401, "Invalid Password"),
            "access.refresh_jwt" if params["refresh_token"] == PASS => renewed,
            "access.refresh_jwt" => refused(401, "Invalid Refresh Token"),

            "access.logout" => {
                self.lets_in = false;
                json!({"result": {"username": "anna", "action": "user_logged_out"}})
            }

            "server.connection.identify" => {
                self.lets_in |= params["access_token"] == "token-1";

                if self.lets_in {
                    json!({"result": {"connection_id": 1}})
                } else {
                    refused(401, "Unauthorized")
                }
            }

            "server.info" if self.lets_in => {
                json!({"result": {"klippy_connected": true, "klippy_state": "ready"}})
            }

            _ if self.lets_in => json!({"result": {}}),
            _ => refused(401, "Unauthorized"),
        }
    }

    fn sign_in_as_anna(&mut self, password: &str, lasts: Lasts) {
        let credential = Credential::Password {
            username: "anna".to_owned(),
            password: password.to_owned(),
        };

        self.link.sign_in(credential, lasts);
        self.converse();
    }

    fn asks(&self) -> bool {
        self.link.asks_for_a_login().get_untracked()
    }
}

fn kept() -> [Option<String>; 2] {
    Lasts::ALL.map(pass_as_kept)
}

fn annas_kept() -> String {
    Credential::RefreshToken {
        username: "anna".to_owned(),
        token: PASS.to_owned(),
    }
    .to_be_kept()
    .unwrap()
}

#[test]
fn a_wrong_password_is_told_and_a_right_one_leads_in_and_keeps_only_the_pass() {
    let mut gate = Gate::new();

    assert!(gate.asks());

    gate.sign_in_as_anna("wrong", Lasts::OnThisDevice);

    assert!(gate.asks());
    assert!(matches!(
        gate.link.read(|session| session.rejection().cloned()),
        Some(Rejection::Password { .. })
    ));
    assert_eq!(kept(), [None, None]);

    gate.sign_in_as_anna(PASSWORD, Lasts::OnThisDevice);

    assert!(!gate.asks());
    assert_eq!(kept(), [None, Some(annas_kept())]);
    assert!(!annas_kept().contains(PASSWORD));
}

#[test]
fn a_sign_in_that_is_not_to_be_kept_lasts_as_long_as_the_tab() {
    let mut gate = Gate::new();

    gate.sign_in_as_anna(PASSWORD, Lasts::UntilTheTabCloses);

    assert_eq!(kept(), [Some(annas_kept()), None]);
}

#[test]
fn a_page_loaded_again_is_still_signed_in() {
    keep_the_pass(Lasts::OnThisDevice, Some(&annas_kept()));

    let gate = Gate::new();

    assert!(!gate.asks());
    assert_eq!(kept(), [None, Some(annas_kept())]);
}

#[test]
fn a_pass_the_printer_no_longer_takes_is_thrown_away() {
    keep_the_pass(
        Lasts::OnThisDevice,
        Some(r#"{"user":{"username":"anna","refresh_token":"old"}}"#),
    );

    let gate = Gate::new();

    assert!(gate.asks());
    assert_eq!(kept(), [None, None]);
}

#[test]
fn signing_out_forgets_the_pass_and_asks_again() {
    let mut gate = Gate::new();

    gate.sign_in_as_anna(PASSWORD, Lasts::OnThisDevice);
    gate.link.sign_out();
    gate.converse();

    assert!(gate.asks());
    assert_eq!(kept(), [None, None]);
}

#[test]
fn another_tab_that_signs_out_takes_this_one_with_it() {
    let mut gate = Gate::new();

    gate.sign_in_as_anna(PASSWORD, Lasts::OnThisDevice);
    keep_the_pass(Lasts::OnThisDevice, None);
    gate.link.follow_the_other_tabs();
    gate.connect();

    assert!(gate.asks());
    assert_eq!(
        gate.link.read(|session| session.credential().cloned()),
        None
    );
}

#[test]
fn another_tab_that_signs_in_lets_this_one_in() {
    let mut gate = Gate::new();

    keep_the_pass(Lasts::OnThisDevice, Some(&annas_kept()));
    gate.link.follow_the_other_tabs();
    gate.converse();

    assert!(!gate.asks());
}

#[test]
fn a_tab_that_signed_in_for_itself_alone_does_not_follow_the_others() {
    let mut gate = Gate::new();

    gate.sign_in_as_anna(PASSWORD, Lasts::UntilTheTabCloses);
    keep_the_pass(Lasts::OnThisDevice, None);
    gate.link.follow_the_other_tabs();

    assert!(!gate.asks());
    assert_eq!(kept(), [Some(annas_kept()), None]);
}

#[test]
fn overview_never_introduces_another_printer_with_the_pass_of_this_page() {
    keep_the_pass(Lasts::OnThisDevice, Some(&annas_kept()));

    let (options, pass) = for_another_printer();

    assert!(pass.credential().is_none());
    assert!(options.credential.is_none());
    assert!(options.overview_only);
    assert!(!options.reads_the_settings);
    assert_eq!(kept(), [None, Some(annas_kept())]);
}
