use std::{fs, os::unix::fs::PermissionsExt as _, path::Path, time::Duration};

use tiller_machine::{Machine, Moment, NoKernel, NoServiceManager};
use tiller_server::{Host, Limits, RecentLog};
use tracing_subscriber::{fmt::layer, layer::SubscriberExt as _, registry};

use crate::files::printer::{Printer, no_computer};

const PATH: &str = "/server/files/moonraker.log";

fn log_of_a_run() -> RecentLog {
    let log = RecentLog::default();
    let subscriber = registry().with(layer().with_ansi(false).with_writer(log.clone()));

    tracing::subscriber::with_default(subscriber, || {
        tracing::info!(port = 7125, "listening");
        tracing::warn!("klipper was not heard");
    });

    log
}

async fn printer_on(host: Host) -> Printer {
    let home = tempfile::tempdir().unwrap();
    let klipper = home.path().join("klipper");

    fs::create_dir_all(home.path().join("data/logs")).unwrap();

    Printer::start_on(host, home, Some(klipper), Limits::default()).await
}

fn computer_with_a_journal(root: &Path, program: &str) -> Machine {
    let journalctl = root.join("usr/bin/journalctl");

    fs::create_dir_all(root.join("usr/bin")).unwrap();
    fs::create_dir_all(root.join("proc/self")).unwrap();
    fs::write(
        root.join("proc/self/cgroup"),
        "0::/system.slice/tillerd@pi.service\n",
    )
    .unwrap();
    fs::write(&journalctl, program).unwrap();
    fs::set_permissions(&journalctl, fs::Permissions::from_mode(0o755)).unwrap();

    let start = Moment {
        unix: 0.0,
        since_start: Duration::ZERO,
    };

    Machine::new(root, NoKernel, NoServiceManager, Vec::new(), start)
}

#[tokio::test]
async fn without_a_journal_the_last_lines_kept_in_memory_are_the_log() {
    let printer = printer_on(no_computer().with_log(log_of_a_run())).await;

    printer.put("logs/moonraker.log", "of the moonraker before us");

    let reply = printer.get(PATH).await;
    let text = String::from_utf8(reply.body.clone()).unwrap();
    let lines = text.lines().collect::<Vec<_>>();

    assert_eq!(reply.status, 200);
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("INFO") && lines[0].ends_with("listening port=7125"));
    assert!(lines[1].contains("WARN") && lines[1].ends_with("klipper was not heard"));
    assert_eq!(
        reply.header("content-type"),
        Some("text/plain; charset=utf-8")
    );
    assert_eq!(reply.header("x-content-type-options"), Some("nosniff"));
    assert!(
        reply
            .header("content-disposition")
            .unwrap()
            .starts_with("attachment; filename=\"moonraker.log\"")
    );
}

#[tokio::test]
async fn the_journal_of_our_own_service_comes_before_what_is_in_memory() {
    let root = tempfile::tempdir().unwrap();
    let machine = computer_with_a_journal(root.path(), "#!/bin/sh\necho \"journal: $*\"\n");
    let printer = printer_on(Host::new(machine).with_log(log_of_a_run())).await;

    let reply = printer.get(PATH).await;

    assert_eq!(
        String::from_utf8(reply.body).unwrap(),
        "journal: --unit tillerd@pi.service --lines=5000 --output=short-iso --no-pager --quiet\n"
    );
}

#[tokio::test]
async fn a_journal_that_cannot_be_read_gives_way_to_what_is_in_memory() {
    for program in ["#!/bin/sh\n", "#!/bin/sh\necho half\nexit 1\n"] {
        let root = tempfile::tempdir().unwrap();
        let machine = computer_with_a_journal(root.path(), program);
        let printer = printer_on(Host::new(machine).with_log(log_of_a_run())).await;

        let reply = printer.get(PATH).await;

        assert!(String::from_utf8(reply.body).unwrap().contains("listening"));
    }
}
