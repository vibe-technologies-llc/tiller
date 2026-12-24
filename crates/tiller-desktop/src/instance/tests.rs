use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use parking_lot::Mutex;
use tempfile::TempDir;

use super::*;

const QUICK: Timing = Timing {
    patience: Duration::from_secs(5),
    between_looks: Duration::from_millis(2),
    a_caller_speaks_within: Duration::from_millis(100),
    the_window_answers_within: Duration::from_millis(500),
};
const SHORT_PATIENCE: Timing = Timing {
    patience: Duration::from_millis(100),
    ..QUICK
};
const STARTS_AT_ONCE: usize = 8;

type Heard = Arc<Mutex<Vec<Arrival>>>;

struct Window {
    heard: Heard,
    closing: mpsc::Sender<()>,
    thread: thread::JoinHandle<()>,
}

impl Window {
    fn open(door: Door) -> Self {
        let knocks = door.open();
        let heard = Heard::default();
        let (closing, closed) = mpsc::channel();

        let noted = Arc::clone(&heard);
        let thread = thread::spawn(move || answer_all(&knocks, &noted, &closed));

        Self {
            heard,
            closing,
            thread,
        }
    }

    fn close(self) {
        self.closing.send(()).unwrap();
        self.thread.join().unwrap();
    }
}

fn answer_all(knocks: &Knocks, heard: &Heard, closed: &mpsc::Receiver<()>) {
    while closed.try_recv() == Err(mpsc::TryRecvError::Empty) {
        match knocks.knocks.try_recv() {
            Ok(Knock::Raise(knock)) => {
                heard.lock().push(Arrival::Raise(knock.page));
                knock.answer();
            }

            Ok(Knock::Stay(knock)) => {
                heard.lock().push(Arrival::InTheTray);
                knock.answer();
            }

            Ok(Knock::Assistant(mut visitor)) => {
                visitor.write_all(b"welcome\n").unwrap();
            }

            Err(_) => thread::sleep(QUICK.between_looks),
        }
    }
}

fn folder() -> TempDir {
    tempfile::tempdir().unwrap()
}

fn door(folder: &TempDir) -> Door {
    match claim(folder.path(), Arrival::Raise(None), QUICK).unwrap() {
        Claim::Ours(door) => door,
        Claim::AlreadyOpen => panic!("somebody else has the folder"),
    }
}

fn is_already_open(folder: &TempDir, arrival: Arrival) -> bool {
    matches!(
        claim(folder.path(), arrival, QUICK).unwrap(),
        Claim::AlreadyOpen
    )
}

fn say(address: &Address, words: &str) -> io::Result<String> {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, address.port))?;

    stream.write_all(words.as_bytes())?;
    read_line(&mut stream, Instant::now() + QUICK.patience)
}

#[test]
fn a_second_start_raises_the_first_and_hands_it_the_page() {
    let folder = folder();
    let window = Window::open(door(&folder));

    assert!(is_already_open(&folder, Arrival::Raise(None)));
    assert!(is_already_open(
        &folder,
        Arrival::Raise(Some(Page::Console))
    ));
    assert!(is_already_open(&folder, Arrival::InTheTray));
    assert_eq!(
        *window.heard.lock(),
        [
            Arrival::Raise(None),
            Arrival::Raise(Some(Page::Console)),
            Arrival::InTheTray,
        ]
    );

    window.close();

    let _ours_again = door(&folder);
}

#[test]
fn another_folder_is_another_tiller() {
    let (one, other) = (folder(), folder());

    let first = Window::open(door(&one));
    let second = Window::open(door(&other));

    assert!(is_already_open(&other, Arrival::Raise(None)));
    assert_eq!(first.heard.lock().len(), 0);
    assert_eq!(second.heard.lock().len(), 1);
}

#[test]
fn what_a_crash_left_behind_is_taken_over() {
    let folder = folder();
    let port_of_somebody_else = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();

    let left_behind = Address {
        port: port_of_somebody_else.local_addr().unwrap().port(),
        process: 1,
        key: "old".to_owned(),
    };

    left_behind.write(folder.path()).unwrap();
    fs::write(folder.path().join(LOCK_FILE), "").unwrap();
    fs::write(folder.path().join(UNFINISHED_DOOR_FILE), "half").unwrap();

    let _window = Window::open(door(&folder));

    assert!(is_already_open(&folder, Arrival::Raise(None)));
}

#[test]
fn of_starts_at_the_same_moment_one_opens_and_the_rest_raise_it() {
    let folder = folder();
    let opened = AtomicUsize::new(0);
    let windows = Mutex::new(Vec::new());

    thread::scope(|starts| {
        for _ in 0..STARTS_AT_ONCE {
            starts.spawn(
                || match claim(folder.path(), Arrival::Raise(None), QUICK).unwrap() {
                    Claim::Ours(door) => windows.lock().push(Window::open(door)),

                    Claim::AlreadyOpen => {
                        opened.fetch_add(1, Ordering::Relaxed);
                    }
                },
            );
        }
    });

    assert_eq!(windows.lock().len(), 1);
    assert_eq!(opened.into_inner(), STARTS_AT_ONCE - 1);
}

#[test]
fn a_window_that_does_not_answer_keeps_nobody_from_starting() {
    let folder = folder();
    let _frozen = door(&folder).open();

    let claimed = claim(folder.path(), Arrival::Raise(None), SHORT_PATIENCE);

    assert!(matches!(
        claimed,
        Err(DesktopError::OpenWindowSilent { .. })
    ));
}

#[test]
fn a_folder_that_cannot_be_used_is_told_apart_from_an_open_window() {
    let folder = folder();
    let file = folder.path().join("a file");

    fs::write(&file, "").unwrap();

    assert!(matches!(
        claim(&file, Arrival::Raise(None), QUICK),
        Err(DesktopError::LockUnusable { .. })
    ));
}

#[test]
fn a_stranger_is_neither_heard_nor_answered() {
    let folder = folder();
    let window = Window::open(door(&folder));
    let address = Address::read(folder.path()).unwrap();
    let key = &address.key;

    for words in [
        "raise\n".to_owned(),
        "0123456789abcdef0123456789abcdef raise\n".to_owned(),
        format!("{key}\n"),
        format!("{key} \n"),
        format!("{key} quit\n"),
        format!("{key} raise nowhere\n"),
        format!("{key} raise console more\n"),
        format!("{key} stay more\n"),
        format!("{key} raise{}", "e".repeat(10_000)),
        format!("{key} raise"),
        "GET / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n".to_owned(),
    ] {
        assert!(say(&address, &words).is_err(), "{words}");
    }

    assert_eq!(window.heard.lock().len(), 0);
    assert_eq!(say(&address, &format!("{key} raise\n")).unwrap(), RAISED);
}

#[test]
fn a_caller_that_dawdles_does_not_hold_the_door() {
    let folder = folder();
    let _window = Window::open(door(&folder));
    let address = Address::read(folder.path()).unwrap();

    let silent = TcpStream::connect((Ipv4Addr::LOCALHOST, address.port)).unwrap();

    assert!(is_already_open(&folder, Arrival::Raise(None)));

    drop(silent);
}

#[cfg(unix)]
#[test]
fn only_its_owner_reads_the_key() {
    use std::os::unix::fs::PermissionsExt as _;

    let folder = folder();
    let _door = door(&folder);

    let mode = fs::metadata(folder.path().join(DOOR_FILE))
        .unwrap()
        .permissions()
        .mode();

    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn an_assistant_comes_in_only_with_the_key_of_this_very_app() {
    let folder = folder();

    assert!(matches!(
        visit(folder.path(), QUICK),
        Err(NotLetIn::NobodyThere)
    ));

    let window = Window::open(door(&folder));
    let address = Address::read(folder.path()).unwrap();
    let strangers = [
        format!("{} assistant\n", "0".repeat(address.key.len())),
        "assistant\n".to_owned(),
        format!("{} assistant now\n", address.key),
        "GET / HTTP/1.1\r\nHost: localhost\r\n\r\n".to_owned(),
        format!("POST /{} assistant HTTP/1.1\r\n", address.key),
    ];

    assert!(visit(folder.path(), QUICK).is_ok());

    for words in strangers {
        assert!(say(&address, &words).is_err(), "{words}");
    }

    window.close();
}

#[test]
fn an_assistant_does_not_show_the_key_to_whoever_took_an_old_port() {
    let folder = folder();
    let stranger = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let left_behind = Address {
        port: stranger.local_addr().unwrap().port(),
        process: 1,
        key: "key".to_owned(),
    };

    drop(door(&folder));
    left_behind.write(folder.path()).unwrap();
    stranger.set_nonblocking(true).unwrap();

    assert!(matches!(
        visit(folder.path(), QUICK),
        Err(NotLetIn::NobodyThere)
    ));
    assert_eq!(
        stranger.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
}
