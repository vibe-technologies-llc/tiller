use std::{
    fs,
    sync::{
        Arc, OnceLock, Weak,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{RecvTimeoutError, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use tiller_mobile::{
    MobileError, Pressed, PrinterAction, PrinterArea, PrinterAxis, PrinterConnection,
    PrinterListener,
};

use crate::bench::{Bench, PATIENCE, Phone};

const A_WHILE: Duration = Duration::from_millis(300);
const A_MOMENT: Duration = Duration::from_millis(5);

struct Deaf;

struct Panicking(Sender<()>);

#[derive(Default)]
struct Slow {
    begun: AtomicUsize,
    is_inside: AtomicBool,
}

struct SharedWith(Arc<Slow>);

#[derive(Clone, Default)]
struct CallingBack {
    printer: Arc<OnceLock<Weak<PrinterConnection>>>,
    calls: Arc<AtomicUsize>,
}

impl PrinterListener for Deaf {
    fn changed(&self, _: Vec<PrinterArea>) {}
}

impl PrinterListener for Panicking {
    fn changed(&self, _: Vec<PrinterArea>) {
        self.0.send(()).unwrap();

        panic!("the front end is broken");
    }
}

impl PrinterListener for SharedWith {
    fn changed(&self, _: Vec<PrinterArea>) {
        self.0.is_inside.store(true, Ordering::SeqCst);
        self.0.begun.fetch_add(1, Ordering::SeqCst);
        thread::sleep(A_WHILE);
        self.0.is_inside.store(false, Ordering::SeqCst);
    }
}

impl PrinterListener for CallingBack {
    fn changed(&self, _: Vec<PrinterArea>) {
        let Some(printer) = self.printer.get().and_then(Weak::upgrade) else {
            return;
        };

        let is_ready = printer.standing().headline == "Ready";

        printer.temperatures();
        printer.movement();
        printer.console(10);
        printer.notices();

        if is_ready {
            printer.disconnect();
            self.calls.fetch_add(1, Ordering::SeqCst);
        }
    }
}

fn until(what: &str, holds: impl Fn() -> bool) {
    let end = Instant::now() + PATIENCE;

    while !holds() {
        assert!(Instant::now() < end, "never came: {what}");

        thread::sleep(A_MOMENT);
    }
}

fn threads_of_ours() -> usize {
    fs::read_dir("/proc/self/task")
        .unwrap()
        .filter_map(|task| fs::read_to_string(task.ok()?.path().join("comm")).ok())
        .filter(|name| name.starts_with("tiller-"))
        .count()
}

#[test]
fn what_cannot_be_an_address_is_a_typed_error_that_repeats_no_password() {
    for typed in ["", "https://owner:hunter2@voron", "ftp://voron"] {
        let made = PrinterConnection::new(
            String::new(),
            typed.to_owned(),
            None,
            None,
            None,
            None,
            Box::new(Deaf),
        );

        let Err(problem) = made else {
            panic!("{typed:?} was taken");
        };

        assert!(matches!(problem, MobileError::NotAnAddress));
        assert!(!format!("{problem} {problem:?}").contains("hunter2"));
    }
}

#[test]
fn a_printer_without_a_name_goes_by_its_address() {
    let printer = PrinterConnection::new(
        " ".to_owned(),
        "voron.local".to_owned(),
        None,
        None,
        None,
        None,
        Box::new(Deaf),
    )
    .unwrap();

    assert_eq!(printer.name(), "voron.local");
    assert_eq!(printer.address(), "voron.local:7125");
    assert_eq!(printer.standing().headline, "Not connected");
    assert!(matches!(printer.emergency_stop(), Pressed::Refused { .. }));
}

#[test]
fn a_stranger_at_the_address_is_told_and_one_press_takes_it_as_the_same_printer() {
    let bench = Bench::start();
    let known = r#"{"hostname":"a-printer-that-is-gone"}"#.to_owned();

    let phone = bench.phone_that_knows(Some(known.clone()));
    let printer = &phone.printer;

    printer.connect().unwrap();
    phone.hears("a stranger", |printer| {
        printer
            .standing()
            .banner
            .is_some_and(|banner| banner.same_printer.is_some())
    });

    assert_eq!(printer.likeness(), Some(known.clone()));
    assert!(matches!(printer.emergency_stop(), Pressed::Refused { .. }));

    printer.it_is_the_same_printer();
    phone.hears("the printer", |printer| {
        printer.standing().headline == "Ready"
    });

    let taken = printer.likeness().unwrap();

    assert_ne!(taken, known);

    printer.disconnect();

    assert_eq!(printer.likeness().as_ref(), Some(&taken));

    let another_start = bench.phone_that_knows(Some(taken));

    another_start.printer.connect().unwrap();
    another_start.hears("the printer it knows", |printer| {
        printer.standing().headline == "Ready"
    });
}

#[test]
fn a_likeness_is_told_once_the_printer_is_met_and_one_that_cannot_be_read_is_an_error() {
    let bench = Bench::start();
    let phone = bench.phone();

    assert_eq!(phone.printer.likeness(), None);

    phone.printer.connect().unwrap();
    phone.hears("what the printer is like", |printer| {
        printer.likeness().is_some()
    });

    let made = PrinterConnection::new(
        String::new(),
        "voron.local".to_owned(),
        None,
        None,
        None,
        Some("voron".to_owned()),
        Box::new(Deaf),
    );

    assert!(matches!(made, Err(MobileError::LikenessNotUnderstood)));
}

#[test]
fn a_number_that_is_none_is_an_error_and_nothing_is_sent() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);

    let jog = PrinterAction::Jog {
        axis: PrinterAxis::X,
        millimetres: f64::NAN,
        speed: 100.0,
    };

    assert!(matches!(
        phone.printer.press(jog.clone(), None),
        Err(MobileError::NotANumber)
    ));
    assert!(matches!(
        phone.printer.offer(jog),
        Err(MobileError::NotANumber)
    ));
    assert_eq!(bench.klipper.scripts(), [""; 0]);
}

#[test]
fn nothing_is_told_after_disconnecting_and_what_was_known_is_there_on_the_way_back() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    printer.disconnect();

    while phone.heard.try_recv().is_ok() {}

    let heaters = printer.temperatures();

    assert_eq!(heaters.heaters.len(), 2);
    assert!(heaters.is_old);
    assert_eq!(printer.standing().banner, None);
    assert!(matches!(
        printer.press(PrinterAction::HomeAll, None).unwrap(),
        Pressed::Refused { .. }
    ));
    assert_eq!(
        phone.heard.recv_timeout(A_WHILE),
        Err(RecvTimeoutError::Timeout)
    );

    printer.connect().unwrap();
    printer.connect().unwrap();

    assert_eq!(printer.temperatures().heaters.len(), 2);

    phone.hears("the printer again", |printer| {
        printer.standing().headline == "Ready" && !printer.temperatures().is_old
    });
}

#[test]
fn a_front_end_that_panics_is_told_again() {
    let bench = Bench::start();
    let (tell, told) = channel();

    let printer = bench.connection(Box::new(Panicking(tell)));

    printer.connect().unwrap();
    until("a ready printer", || printer.standing().headline == "Ready");
    told.recv_timeout(PATIENCE).unwrap();
    told.recv_timeout(PATIENCE).unwrap();
    printer.disconnect();
}

#[test]
fn a_slow_front_end_holds_up_nothing_but_is_waited_for_when_disconnecting() {
    let bench = Bench::start();
    let slow = Arc::new(Slow::default());

    let printer = bench.connection(Box::new(SharedWith(Arc::clone(&slow))));

    printer.connect().unwrap();
    until("the first call", || slow.is_inside.load(Ordering::SeqCst));
    until("a ready printer", || printer.standing().headline == "Ready");
    until("a call to be under way", || {
        slow.is_inside.load(Ordering::SeqCst)
    });

    let pressed_at = Instant::now();

    assert_eq!(printer.emergency_stop(), Pressed::Sent);
    assert!(pressed_at.elapsed() < A_WHILE);

    printer.disconnect();

    let begun = slow.begun.load(Ordering::SeqCst);

    assert!(!slow.is_inside.load(Ordering::SeqCst));

    thread::sleep(A_WHILE);

    assert_eq!(slow.begun.load(Ordering::SeqCst), begun);
}

#[test]
fn a_front_end_may_ask_for_everything_and_disconnect_from_inside_the_call() {
    let bench = Bench::start();
    let listener = CallingBack::default();

    let printer = bench.connection(Box::new(listener.clone()));

    listener.printer.set(Arc::downgrade(&printer)).unwrap();
    printer.connect().unwrap();
    until("the disconnecting", || {
        listener.calls.load(Ordering::SeqCst) == 1
    });
    printer.disconnect();

    assert_eq!(printer.standing().headline, "Not connected");
}

#[test]
fn a_connection_that_is_let_go_of_leaves_no_thread_behind() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let never_connected = bench.connection(Box::new(Deaf));

    until("every thread to have its name", || threads_of_ours() == 4);

    drop((phone, never_connected));
    until("the end of every thread", || threads_of_ours() == 0);
}
