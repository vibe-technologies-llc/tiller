use std::{
    fs,
    io::{Read as _, Write as _},
    net::TcpStream,
    path::Path,
    process::{Child, Command, Output},
    thread::sleep,
    time::{Duration, Instant},
};

use rustix::process::{Pid, Signal, kill_process};

use crate::held_port::HeldPort;

const PATIENCE: Duration = Duration::from_secs(20);
const RESTARTS_IN_A_ROW: u32 = 20;
const BETWEEN_LOOKS: Duration = Duration::from_millis(20);

struct Program(Child);

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn configure(folder: &Path, port: u16) {
    configure_linking_to(folder, port, &[]);
}

fn configure_linking_to(folder: &Path, port: u16, linked: &[&Path]) {
    let folder_name = folder.display();

    fs::write(
        folder.join("tiller.toml"),
        format!(
            "[server]\naddress = \"127.0.0.1\"\nport = {port}\n\
             [klippy]\nsocket = \"{folder_name}/klippy.sock\"\n\
             [files]\ndata = \"{folder_name}/data\"\nklipper = \"{folder_name}/klipper\"\n\
             linked = {linked:?}\n"
        ),
    )
    .unwrap();
}

fn status_of(port: u16, request: &str) -> Option<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).ok()?;
    let mut answer = String::new();

    write!(
        stream,
        "{request} HTTP/1.1\r\nhost: 127.0.0.1\r\nconnection: close\r\ncontent-length: 0\r\n\r\n"
    )
    .ok()?;
    stream.read_to_string(&mut answer).ok()?;

    answer.split(' ').nth(1).map(str::to_owned)
}

fn until<T>(what: &str, look: impl Fn() -> Option<T>) -> T {
    let started = Instant::now();

    loop {
        if let Some(seen) = look() {
            return seen;
        }

        assert!(started.elapsed() < PATIENCE, "never saw {what}");

        sleep(BETWEEN_LOOKS);
    }
}

#[test]
fn a_restart_reads_the_configuration_again_in_the_same_process_and_a_signal_still_ends_it() {
    let folder = tempfile::tempdir().unwrap();
    let ports = [HeldPort::take(), HeldPort::take()];
    let [before, after] = ports.each_ref().map(|port| port.number);

    configure(folder.path(), before);

    let mut program = Program(
        Command::new(env!("CARGO_BIN_EXE_tillerd"))
            .arg("--config")
            .arg(folder.path().join("tiller.toml"))
            .spawn()
            .unwrap(),
    );

    let first = until("the server", || status_of(before, "GET /server/info"));

    configure(folder.path(), after);

    let asked = status_of(before, "POST /server/restart");
    let second = until("the server on its new port", || {
        status_of(after, "GET /server/info")
    });

    assert_eq!(first, "200");
    assert_eq!(asked.as_deref(), Some("200"));
    assert_eq!(second, "200");
    assert_eq!(status_of(before, "GET /server/info"), None);

    for _ in 0..RESTARTS_IN_A_ROW {
        until("another restart", || {
            status_of(after, "POST /server/restart").filter(|status| status == "200")
        });
    }

    until("the server after them all", || {
        status_of(after, "GET /server/info")
    });

    let pid = Pid::from_child(&program.0);

    kill_process(pid, Signal::TERM).unwrap();

    let started = Instant::now();
    let exit = loop {
        if let Some(exit) = program.0.try_wait().unwrap() {
            break exit;
        }

        assert!(started.elapsed() < PATIENCE, "the signal was not heeded");

        sleep(BETWEEN_LOOKS);
    };

    assert!(exit.success());
}

#[test]
fn a_link_that_would_open_too_much_keeps_it_from_starting_and_says_why() {
    let folder = tempfile::tempdir().unwrap();
    let data = folder.path().join("data");
    let port = HeldPort::take();

    fs::create_dir(&data).unwrap();

    for (listed, reason) in [
        (folder.path(), "holds"),
        (&data, "holds"),
        (&data.join("database"), "reserved path 'database'"),
    ] {
        configure_linking_to(folder.path(), port.number, &[listed]);

        let ended = Command::new(env!("CARGO_BIN_EXE_tillerd"))
            .arg("--config")
            .arg(folder.path().join("tiller.toml"))
            .output()
            .unwrap();
        let said = String::from_utf8(ended.stderr).unwrap();

        assert!(!ended.status.success());
        assert!(
            said.contains(&format!(
                "{} cannot be in `[files] linked`",
                listed.display()
            )),
            "{said}"
        );
        assert!(said.contains(reason), "{said}");
    }
}

fn import(folder: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tillerd"))
        .arg("--config")
        .arg(folder.join("tiller.toml"))
        .arg("--data")
        .arg(folder.join("data"))
        .args(["import", "--config"])
        .arg(folder.join("data/config/moonraker.conf"))
        .env_remove("MOONRAKER_API_KEY")
        .output()
        .unwrap()
}

#[test]
fn a_tillerd_starts_with_what_was_imported_and_is_not_imported_into_while_it_runs() {
    let folder = tempfile::tempdir().unwrap();
    let port = HeldPort::take();
    let at = |name: &str| folder.path().join(name);

    fs::create_dir_all(at("data/config")).unwrap();
    fs::write(
        at("data/config/moonraker.conf"),
        format!(
            "[server]\nhost: localhost\nport: {}\nklippy_uds_address: {}\n\
             [authorization]\ntrusted_clients: 127.0.0.0/8\n\
             [notifier phone]\nurl: ntfy://voron\nevents: complete\n",
            port.number,
            at("klippy.sock").display()
        ),
    )
    .unwrap();

    let imported = import(folder.path());

    fs::copy(at("data/tiller.toml"), at("tiller.toml")).unwrap();

    let _program = Program(
        Command::new(env!("CARGO_BIN_EXE_tillerd"))
            .arg("--config")
            .arg(at("tiller.toml"))
            .env("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/nonexistent")
            .spawn()
            .unwrap(),
    );

    let served = until("the server", || {
        status_of(port.number, "GET /server/notifiers/list")
    });
    let refused = import(folder.path());
    let words = String::from_utf8_lossy(&refused.stderr).into_owned();

    assert!(imported.status.success(), "{imported:?}");
    assert_eq!(served, "200");
    assert!(!refused.status.success());
    assert!(words.contains("tillerd is running"), "{words}");
}
