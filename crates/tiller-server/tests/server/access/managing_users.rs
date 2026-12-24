use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{
    Action, Credential, Phase, Session, SessionOptions, ShownKey, UserForm, UsersCard,
};
use tiller_config::Config;
use tiller_protocol::calls::server::ClientKind;
use tiller_server::Limits;

use super::bench::{Client, KEY, PASSWORD, Printer};

const NOW: Duration = Duration::from_hours(500_000);
const NEW: &str = "the changed password";

struct App {
    session: Box<Session>,
    socket: Client,
}

impl App {
    async fn signed_in(printer: &Printer, name: &str) -> Self {
        let mut options = SessionOptions::new("test", "1", ClientKind::Other);

        options.credential = Some(Credential::Password {
            username: name.to_owned(),
            password: PASSWORD.to_owned(),
        });

        let mut app = Self {
            session: Box::new(Session::new(options)),
            socket: printer.connect().await,
        };

        app.session.opened(NOW);
        app.converse().await;

        assert_eq!(app.session.phase(), Phase::Live);

        app.press(UsersCard::read()).await;
        app
    }

    async fn converse(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            let mut sent: Value = serde_json::from_str(&frame).unwrap();

            let params = sent["params"].take();
            let answer = self
                .socket
                .ask(sent["method"].as_str().unwrap(), params)
                .await;
            let response = match answer {
                Ok(result) => json!({"jsonrpc":"2.0","id":sent["id"],"result":result}),

                Err((code, message)) => {
                    json!({"jsonrpc":"2.0","id":sent["id"],"error":{"code":code,"message":message}})
                }
            };

            self.session.received(NOW, &response.to_string()).unwrap();
        }
    }

    async fn press(&mut self, action: Action) {
        let question = self.session.offer(&action).question().cloned();
        let ticket = self.session.press(NOW, &action, question.as_ref()).unwrap();

        self.converse().await;
        ticket.outcome().unwrap().as_ref().unwrap();
    }

    fn card(&self) -> UsersCard {
        UsersCard::of(&self.session, |_| 0).unwrap()
    }
}

#[tokio::test]
async fn managing_users_on_a_printer_that_forces_logins() {
    let mut config = Config::default();

    config.access.force_logins = true;

    let printer = Printer::start(config, Limits::default()).await;

    printer.create("anna").await;

    assert_eq!(printer.send("GET /server/info", &[], "").await.0, 401);

    let mut anna = App::signed_in(&printer, "anna").await;

    anna.press(UserForm::Add.enter("bob", PASSWORD, PASSWORD).unwrap())
        .await;

    assert_eq!(anna.card().rows.len(), 2);
    assert_eq!(
        anna.socket.ask("access.get_user", json!({})).await.unwrap()["username"],
        "anna"
    );

    let mut bob = App::signed_in(&printer, "bob").await;

    let before = bob.session.credential().cloned();

    bob.press(UserForm::Password.enter(PASSWORD, NEW, NEW).unwrap())
        .await;

    assert_eq!(bob.session.credential(), before.as_ref());
    assert!(bob.socket.ask("access.users.list", json!({})).await.is_ok());

    for (password, status) in [(PASSWORD, 401), (NEW, 200)] {
        let login = json!({"username":"bob","password":password});

        assert_eq!(
            printer.ask("POST /access/login", &[], login).await.0,
            status
        );
    }

    anna.press(UsersCard::remove("bob")).await;

    assert_eq!(anna.card().rows.len(), 1);
    assert!(
        bob.socket
            .ask("access.users.list", json!({}))
            .await
            .is_err()
    );

    anna.press(UsersCard::renew()).await;

    let key = ShownKey::default();

    anna.press(key.show()).await;

    assert_ne!(key.revealed(), Some(KEY));
    assert_eq!(
        printer
            .send("GET /server/info", &[("x-api-key", KEY)], "")
            .await
            .0,
        401
    );
    assert_eq!(
        printer
            .send(
                "GET /server/info",
                &[("x-api-key", key.revealed().unwrap())],
                ""
            )
            .await
            .0,
        200
    );
}
