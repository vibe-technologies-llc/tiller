#![no_main]

use std::{
    fs,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
    sync::LazyLock,
};

use libfuzzer_sys::fuzz_target;
use serde_json::json;
use tiller_config::{Config, ConfigFile, Network};
use tiller_fuzz::Scratch;
use tiller_server::{ImportError, Order, Report, import};
use tokio::runtime::{Builder, Runtime};

const BETWEEN_FILES: u8 = 0;
const MOST_FILES: usize = 4;
const SECRET: &str = "Sesame-7f3a9c";
const ELSEWHERE: [&str; 6] = [
    "/proc",
    "/dev",
    "/sys",
    "include /",
    "include ~",
    "include ..",
];
const THIS_COMPUTER: [&str; 2] = ["127.0.0.0/8", "::1"];

static SCRATCH: LazyLock<Scratch> = LazyLock::new(Scratch::new);

static RUNTIME: LazyLock<Runtime> =
    LazyLock::new(|| Builder::new_current_thread().build().unwrap());

fn lay_out(data: &Path, files: &[&[u8]]) -> PathBuf {
    let _ = fs::remove_dir_all(data);
    let config = data.join("config");

    fs::create_dir_all(&config).unwrap();
    fs::create_dir_all(data.join("program/.git")).unwrap();
    fs::write(
        data.join("moonraker.secrets"),
        format!("[some]\npassword: {SECRET}\n"),
    )
    .unwrap();
    fs::write(data.join("moonraker.asvc"), "klipper\nprogram\n").unwrap();

    for (number, contents) in files.iter().enumerate().skip(1) {
        fs::write(config.join(format!("extra{number}.conf")), contents).unwrap();
    }

    let first = config.join("moonraker.conf");

    fs::write(&first, files[0]).unwrap();
    first
}

fn imported(conf: &Path, ours: &ConfigFile) -> Result<Report, ImportError> {
    let order = Order {
        conf: Some(conf.to_owned()),
        ..Order::default()
    };

    RUNTIME.block_on(import(order, ours))
}

fn written_in(data: &Path) -> Vec<PathBuf> {
    fs::read_dir(data)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ending| ending == "toml"))
        .collect()
}

fn assert_nobody_new_is_let_in(written: &ConfigFile) {
    let this_computer = serde_json::from_value::<Vec<Network>>(json!(THIS_COMPUTER)).unwrap();

    assert_eq!(written.config.access.trusted_networks, this_computer);
}

fuzz_target!(|sent: &[u8]| {
    let files = sent
        .splitn(MOST_FILES, |byte| *byte == BETWEEN_FILES)
        .collect::<Vec<_>>();
    let said = String::from_utf8_lossy(sent).to_lowercase();

    if ELSEWHERE.iter().any(|place| said.contains(place)) || said.contains(&SECRET.to_lowercase()) {
        return;
    }

    let data = SCRATCH.path().join("printer");
    let conf = lay_out(&data, &files);
    let mut config = Config::default();

    config.files.data = Some(data.clone());

    let ours = ConfigFile::from(config);

    match imported(&conf, &ours) {
        Ok(report) => {
            let told = format!("{report}\n{report:?}");
            let written = report.written.clone().unwrap();
            let text = fs::read_to_string(&written.path).unwrap();
            let mode = fs::metadata(&written.path).unwrap().permissions().mode();
            let read = ConfigFile::read(&written.path, &text).unwrap();

            assert!(!told.contains(SECRET), "{told}");
            assert_eq!(mode & 0o777, 0o600);
            assert_eq!(written_in(&data), std::slice::from_ref(&written.path));

            if !said.contains("trusted_clients") {
                assert_nobody_new_is_let_in(&read);
            }

            let again = imported(&conf, &ours).unwrap();
            let written_again = again.written.unwrap();

            assert_eq!(written_again.path, written.path);
            assert!(written_again.was_there);
            assert_eq!(again.carried, report.carried);
            assert_eq!(again.left_out, report.left_out);
        }

        Err(refusal) => {
            let told = format!("{refusal}\n{refusal:?}");

            assert!(!told.contains(SECRET), "{told}");
            assert_eq!(written_in(&data), Vec::<PathBuf>::new());
        }
    }
});
