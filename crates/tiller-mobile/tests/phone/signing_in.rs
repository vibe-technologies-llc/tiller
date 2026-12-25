use std::time::Duration;

use tiller_mobile::{MobileError, Pressed, PrinterConnection, PrinterCredential};

use crate::bench::{Bench, Kind, Phone};

const USER: &str = "anna";
const PASSWORD: &str = "a long enough password";
const LONG_ENOUGH_TO_LOG_IN: Duration = Duration::from_millis(150);

fn locked() -> Bench {
    Bench::of(Kind {
        forces_logins: true,
        ..Kind::default()
    })
}

fn walled() -> (Bench, Phone) {
    let bench = locked();

    bench.add_user(USER, PASSWORD);

    let phone = bench.phone();

    phone.printer.connect().unwrap();
    phone.hears("the wall", |printer| printer.signing_in().is_asked);
    (bench, phone)
}

fn is_ready(printer: &PrinterConnection) -> bool {
    printer.standing().headline == "Ready"
}

#[test]
fn a_printer_that_asks_for_a_login_is_followed_by_name_and_password() {
    let (bench, phone) = walled();
    let printer = &phone.printer;

    printer
        .sign_in(USER.to_owned(), "wrong password".to_owned(), None)
        .unwrap();
    phone.hears("a refusal in words", |printer| {
        printer.signing_in().refused.is_some()
    });

    let refused = printer.signing_in().refused.unwrap();

    assert!(
        refused.starts_with("The printer did not let you in: "),
        "{refused}"
    );
    assert_eq!(printer.credential_to_be_kept(), None);

    printer
        .sign_in(USER.to_owned(), PASSWORD.to_owned(), None)
        .unwrap();
    phone.hears("a printer that is ready", is_ready);
    phone.hears("a sign-in to keep", |printer| {
        printer.credential_to_be_kept().is_some()
    });

    let signed_in = printer.signing_in();
    let kept = printer.credential_to_be_kept().unwrap();

    assert_eq!(signed_in.signed_in_as.as_deref(), Some(USER));
    assert!(!signed_in.is_asked);
    assert!(signed_in.sign_out.is_some());
    assert!(!kept.contains(PASSWORD));

    let next = PrinterConnection::new(
        "Shed".to_owned(),
        printer.address(),
        Some(PrinterCredential::from_what_was_kept(kept).unwrap()),
        None,
        Box::new(crate::bench::Deaf),
    )
    .unwrap();

    next.connect().unwrap();
    bench.until("the kept sign-in opening the printer", || is_ready(&next));
    next.disconnect();

    assert_eq!(printer.sign_out(), Pressed::Sent);

    phone.hears("the wall again", |printer| printer.signing_in().is_asked);

    assert_eq!(printer.credential_to_be_kept(), None);
}

fn is_still_shut_out(bench: &Bench, printer: &PrinterConnection) {
    printer.connect().unwrap();
    bench.until("the wall", || printer.signing_in().is_asked);

    std::thread::sleep(LONG_ENOUGH_TO_LOG_IN);

    assert!(printer.signing_in().is_asked);
    assert_eq!(printer.signing_in().signed_in_as, None);
    assert_eq!(printer.credential_to_be_kept(), None);
}

#[test]
fn a_refused_password_is_never_sent_again() {
    let (bench, phone) = walled();
    let printer = &phone.printer;

    printer
        .sign_in("bert".to_owned(), PASSWORD.to_owned(), None)
        .unwrap();
    phone.hears("a refusal", |printer| {
        printer.signing_in().refused.is_some()
    });
    printer.disconnect();

    bench.add_another_user((USER, PASSWORD), "bert", PASSWORD);

    is_still_shut_out(&bench, printer);
}

#[test]
fn a_password_still_waiting_is_dropped_by_disconnecting() {
    let (mut bench, phone) = walled();

    bench.server_leaves();
    phone.hears("the server gone", |printer| !is_ready(printer));
    phone
        .printer
        .sign_in(USER.to_owned(), PASSWORD.to_owned(), None)
        .unwrap();
    phone.printer.disconnect();
    bench.server_returns();

    is_still_shut_out(&bench, &phone.printer);

    let never_connected = bench.phone().printer;

    never_connected
        .sign_in(USER.to_owned(), PASSWORD.to_owned(), None)
        .unwrap();
    never_connected.disconnect();

    is_still_shut_out(&bench, &never_connected);
}

#[test]
fn a_password_given_before_connecting_is_sent_once_the_link_is_open() {
    let bench = locked();

    bench.add_user(USER, PASSWORD);

    let printer = bench.phone().printer;

    printer
        .sign_in(USER.to_owned(), PASSWORD.to_owned(), None)
        .unwrap();
    printer.connect().unwrap();

    bench.until("a printer that is ready", || is_ready(&printer));
}

#[test]
fn where_the_user_is_known_reaches_the_server() {
    let (_bench, phone) = walled();
    let printer = &phone.printer;

    printer
        .sign_in(
            USER.to_owned(),
            PASSWORD.to_owned(),
            Some("ldap".to_owned()),
        )
        .unwrap();
    phone.hears("a refusal", |printer| {
        printer.signing_in().refused.is_some()
    });

    let refused = printer.signing_in().refused.unwrap();

    assert!(refused.to_lowercase().contains("ldap"), "{refused}");
}

#[test]
fn a_name_or_password_left_empty_is_said_before_anything_is_sent() {
    let bench = Bench::start();
    let phone = bench.phone();

    assert!(matches!(
        phone.printer.sign_in(" ".to_owned(), "x".to_owned(), None),
        Err(MobileError::UsernameMissing)
    ));
    assert!(matches!(
        phone.printer.sign_in(USER.to_owned(), String::new(), None),
        Err(MobileError::PasswordMissing)
    ));
    assert!(matches!(
        PrinterCredential::from_what_was_kept("hunter2".to_owned()),
        Err(MobileError::SignInNotUnderstood)
    ));
}
