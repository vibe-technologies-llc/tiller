use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::channel,
    },
    thread,
    time::{Duration, Instant},
};

use tiller_mobile::{MobileError, Pressed, PrinterConnection, PrinterCredential, ShownAddress};

use crate::bench::{Bench, Kind, Phone, Telling};

const USER: &str = "anna";
const PASSWORD: &str = "a long enough password";
const LONG_ENOUGH_TO_LOG_IN: Duration = Duration::from_millis(150);
const PICTURE: &str = "/server/files/gcodes/print.png";
const FILM: &str = "/server/files/timelapse/print.mp4";
const WRONG_KEY: &str = "0123456789abcdef0123456789abcdef";
const LONG_ENOUGH_TO_WAIT_FOR_A_TOKEN: Duration = Duration::from_millis(300);
const AT_ONCE: Duration = Duration::from_secs(2);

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
        None,
        Some(PrinterCredential::from_what_was_kept(kept).unwrap()),
        None,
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
fn signing_out_of_an_api_key_brings_the_wall_back_at_once() {
    let bench = locked();
    let key = api_key_of(&bench);

    bench.add_user(USER, PASSWORD);

    let phone = bench.phone();
    let printer = &phone.printer;

    printer.connect().unwrap();
    phone.hears("the wall", |printer| printer.signing_in().is_asked);
    printer.sign_in_with_api_key(key).unwrap();
    phone.hears("a printer that is ready", is_ready);

    assert_eq!(printer.sign_out(), Pressed::Sent);

    phone.hears("the wall again", |printer| printer.signing_in().is_asked);

    phone.hears("why the wall is there", |printer| {
        printer.standing().banner.is_some()
    });

    let explanation = printer.standing().banner.unwrap().explanation;

    assert_eq!(printer.credential_to_be_kept(), None);
    assert_eq!(
        explanation.as_deref(),
        Some("It lets in only who shows its API key or signs in as a user.")
    );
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
fn a_protected_picture_gets_a_fresh_one_shot_token_and_an_external_picture_gets_none() {
    let (_bench, phone) = walled();
    let printer = &phone.printer;

    printer
        .sign_in(USER.to_owned(), PASSWORD.to_owned(), None)
        .unwrap();
    phone.hears("a printer that is ready", is_ready);

    let protected = ShownAddress {
        address: "/server/files/gcodes/print.png".to_owned(),
        is_at_the_printer: true,
    };
    let first = printer.url_for_picture(protected.clone()).unwrap();
    let second = printer.url_for_picture(protected).unwrap();

    assert!(first.starts_with("http://"));
    assert!(first.contains("?token="));
    assert!(second.contains("?token="));
    assert_ne!(first, second);

    let external = ShownAddress {
        address: "https://pictures.example/print.png".to_owned(),
        is_at_the_printer: false,
    };

    assert_eq!(
        printer.url_for_picture(external),
        Some("https://pictures.example/print.png".to_owned())
    );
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

fn at_the_printer(path: &str) -> ShownAddress {
    ShownAddress {
        address: path.to_owned(),
        is_at_the_printer: true,
    }
}

fn path_of<'a>(printer: &PrinterConnection, url: &'a str) -> &'a str {
    url.strip_prefix(&printer.url_of(at_the_printer("")))
        .unwrap()
}

fn signed_in() -> (Bench, Phone) {
    let (bench, phone) = walled();

    phone
        .printer
        .sign_in(USER.to_owned(), PASSWORD.to_owned(), None)
        .unwrap();
    phone.hears("a printer that is ready", is_ready);

    (bench, phone)
}

fn api_key_of(bench: &Bench) -> String {
    let answer = bench.get("/access/api_key");
    let (_head, body) = answer.split_once("\r\n\r\n").unwrap();
    let body: serde_json::Value = serde_json::from_str(body).unwrap();

    body["result"].as_str().unwrap().to_owned()
}

#[test]
fn a_wrong_api_key_is_refused_and_the_right_one_lets_in_and_is_kept() {
    let bench = locked();
    let key = api_key_of(&bench);

    bench.add_user(USER, PASSWORD);

    let phone = bench.phone();
    let printer = &phone.printer;

    printer.connect().unwrap();
    phone.hears("the wall", |printer| printer.signing_in().is_asked);

    printer.sign_in_with_api_key(WRONG_KEY.to_owned()).unwrap();
    phone.hears("a refusal", |printer| {
        printer.signing_in().refused.is_some()
    });

    bench.until("nothing to keep", || {
        printer.credential_to_be_kept().is_none()
    });

    printer.sign_in_with_api_key(key.clone()).unwrap();
    phone.hears("a printer that is ready", is_ready);
    phone.hears("a key to keep", |printer| {
        printer.credential_to_be_kept().is_some()
    });

    assert!(printer.credential_to_be_kept().unwrap().contains(&key));
    assert!(printer.signing_in().sign_out.is_some());
    assert!(matches!(
        printer.sign_in_with_api_key("  ".to_owned()),
        Err(MobileError::ApiKeyMissing)
    ));
}

#[test]
fn a_kept_sign_in_the_server_rejects_leads_to_the_wall_and_is_forgotten() {
    let bench = locked();

    bench.add_user(USER, PASSWORD);

    let phone = bench.phone_with(PrinterCredential::api_key(WRONG_KEY.to_owned()).unwrap());

    phone.printer.connect().unwrap();
    phone.hears("the wall", |printer| {
        printer.signing_in().is_asked && printer.signing_in().refused.is_some()
    });
    bench.until("nothing to keep", || {
        phone.printer.credential_to_be_kept().is_none()
    });
}

#[test]
fn a_single_source_of_users_is_not_offered() {
    let (bench, phone) = walled();

    bench.until("the answer about the sources", || {
        phone.printer.signing_in().is_asked
    });
    thread::sleep(LONG_ENOUGH_TO_LOG_IN);

    assert_eq!(phone.printer.signing_in().sources, Vec::<String>::new());
}

#[test]
fn an_address_shown_never_carries_a_token_and_an_open_printer_gives_none() {
    let (_bench, phone) = signed_in();

    let shown = phone.printer.url_of(at_the_printer(PICTURE));

    assert!(shown.ends_with(PICTURE), "{shown}");
    assert!(!shown.contains("token"), "{shown}");

    let open = Bench::start();
    let open_phone = open.phone();

    open_phone.printer.connect().unwrap();
    open_phone.hears("a printer that is ready", is_ready);

    assert_eq!(
        open_phone.printer.url_for_picture(at_the_printer(PICTURE)),
        Some(open_phone.printer.url_of(at_the_printer(PICTURE)))
    );
}

#[test]
fn a_film_of_a_protected_printer_comes_with_a_token_of_its_own() {
    let (bench, phone) = signed_in();
    let printer = &phone.printer;

    bench.write_film("print.mp4");

    let url = printer.url_for_picture(at_the_printer(FILM)).unwrap();

    assert!(bench.get(path_of(printer, &url)).ends_with("a film"));
}

#[test]
fn an_upload_to_a_protected_printer_is_taken_with_a_token() {
    let (bench, phone) = signed_in();
    let printer = &phone.printer;

    let url = printer
        .url_to_carry(printer.url_of(at_the_printer("/server/files/upload")))
        .unwrap();
    let body = "--edge\r\nContent-Disposition: form-data; name=\"file\"; filename=\"boat.gcode\"\r\n\r\n\
                G28\n\r\n--edge--\r\n";
    let mut stream = TcpStream::connect(bench.address()).unwrap();
    let mut answer = String::new();

    write!(
        stream,
        "POST {} HTTP/1.1\r\nHost: {}\r\nContent-Type: multipart/form-data; boundary=edge\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        path_of(printer, &url),
        bench.address(),
        body.len()
    )
    .unwrap();
    stream.read_to_string(&mut answer).unwrap();

    assert!(answer.starts_with("HTTP/1.1 201"), "{answer}");
}

#[test]
fn an_address_asked_for_while_the_link_is_down_comes_once_it_is_back() {
    let (_bench, phone) = signed_in();
    let printer = Arc::clone(&phone.printer);

    printer.disconnect();

    let asking = Arc::clone(&printer);
    let waiting = thread::spawn(move || asking.url_for_picture(at_the_printer(PICTURE)));

    thread::sleep(LONG_ENOUGH_TO_WAIT_FOR_A_TOKEN);

    assert!(!waiting.is_finished());

    printer.connect().unwrap();

    let url = waiting.join().unwrap().unwrap();

    assert!(url.contains("?token="), "{url}");
}

fn forwarded(mut from: TcpStream, mut to: TcpStream, held_back: Option<Arc<AtomicBool>>) {
    let mut piece = [0; 4096];

    while let Ok(count @ 1..) = from.read(&mut piece) {
        while held_back
            .as_ref()
            .is_some_and(|held| held.load(Ordering::SeqCst))
        {
            thread::sleep(Duration::from_millis(10));
        }

        if to.write_all(&piece[..count]).is_err() {
            break;
        }
    }
}

fn a_way_that_can_hold_answers_back(server: SocketAddr) -> (SocketAddr, Arc<AtomicBool>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let held = Arc::new(AtomicBool::new(false));
    let holds = Arc::clone(&held);

    thread::spawn(move || {
        for from_phone in listener.incoming().flatten() {
            let to_server = TcpStream::connect(server).unwrap();
            let (asks, asked) = (
                from_phone.try_clone().unwrap(),
                to_server.try_clone().unwrap(),
            );
            let holds = Arc::clone(&holds);

            thread::spawn(move || forwarded(asks, asked, None));
            thread::spawn(move || forwarded(to_server, from_phone, Some(holds)));
        }
    });

    (address, held)
}

#[test]
fn a_closing_connection_ends_the_wait_for_a_picture_address_at_once() {
    let bench = locked();

    bench.add_user(USER, PASSWORD);

    let (address, held) = a_way_that_can_hold_answers_back(bench.address());
    let (tell, heard) = channel();

    let phone = Phone {
        printer: PrinterConnection::new(
            "Shed".to_owned(),
            address.to_string(),
            None,
            None,
            None,
            None,
            Box::new(Telling::new(tell)),
        )
        .unwrap(),
        heard,
    };
    let printer = Arc::clone(&phone.printer);

    printer.connect().unwrap();
    phone.hears("the wall", |printer| printer.signing_in().is_asked);
    printer
        .sign_in(USER.to_owned(), PASSWORD.to_owned(), None)
        .unwrap();
    phone.hears("a printer that is ready", is_ready);
    held.store(true, Ordering::SeqCst);

    let asking = Arc::clone(&printer);
    let waiting = thread::spawn(move || {
        let url = asking.url_for_picture(at_the_printer(PICTURE));

        (url, Instant::now())
    });

    thread::sleep(LONG_ENOUGH_TO_WAIT_FOR_A_TOKEN);

    assert!(!waiting.is_finished());

    let closed = Instant::now();
    let closing = thread::spawn(move || printer.disconnect());
    let (url, ended) = waiting.join().unwrap();

    held.store(false, Ordering::SeqCst);
    closing.join().unwrap();

    assert_eq!(url, None);
    assert!(ended.duration_since(closed) < AT_ONCE);
}
