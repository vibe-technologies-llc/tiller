use tiller_mobile::{MobileError, Pressed, PrinterConnection, PrinterCredential};

use crate::bench::{Bench, Phone};

const USER: &str = "anna";
const PASSWORD: &str = "a long enough password";

fn walled() -> (Bench, Phone) {
    let bench = Bench::with_logins(true);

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
