use std::{
    collections::BTreeSet,
    ffi::OsStr,
    fs,
    os::unix::ffi::OsStrExt as _,
    path::{Path, PathBuf},
};

use crate::{tree::Tree, user};

const KLIPPERS_PROGRAM: [&str; 2] = ["klippy.py", "klippy"];
const API_SOCKET: &str = "--api-server";
const API_SOCKET_IN_SHORT: &str = "-a";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RunningKlipper {
    pub unit: String,
    pub socket: Option<PathBuf>,
}

pub fn running(tree: &Tree) -> BTreeSet<RunningKlipper> {
    tree.names("proc")
        .into_iter()
        .filter(|name| name.bytes().all(|sign| sign.is_ascii_digit()))
        .filter_map(|process| {
            let line = fs::read(tree.path(format!("proc/{process}/cmdline"))).ok()?;
            let arguments = arguments_of_klipper(&line)?;

            Some(RunningKlipper {
                unit: user::unit_of(tree, &process)?,
                socket: socket_named_in(&arguments),
            })
        })
        .collect()
}

fn arguments_of_klipper(line: &[u8]) -> Option<Vec<&OsStr>> {
    let mut words = line.split(|byte| *byte == 0).map(OsStr::from_bytes);

    words.find(|word| {
        Path::new(word)
            .file_name()
            .is_some_and(|name| KLIPPERS_PROGRAM.iter().any(|program| name == *program))
    })?;

    Some(words.collect())
}

fn socket_named_in(arguments: &[&OsStr]) -> Option<PathBuf> {
    let following = arguments.iter().skip(1).map(Some).chain([None]);

    arguments
        .iter()
        .zip(following)
        .filter_map(|(argument, next)| {
            if *argument == API_SOCKET || *argument == API_SOCKET_IN_SHORT {
                return next.copied();
            }

            let bytes = argument.as_bytes();

            bytes
                .strip_prefix(API_SOCKET.as_bytes())
                .and_then(|rest| rest.strip_prefix(b"="))
                .or_else(|| bytes.strip_prefix(API_SOCKET_IN_SHORT.as_bytes()))
                .map(OsStr::from_bytes)
        })
        .last()
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    const KLIPPY: &str = "/home/pi/klippy-env/bin/python /home/pi/klipper/klippy/klippy.py";

    struct Host(TempDir);

    impl Host {
        fn new() -> Self {
            Self(tempfile::tempdir().unwrap())
        }

        fn runs(self, process: u32, group: &str, line: &str) -> Self {
            let folder = self.0.path().join(format!("proc/{process}"));

            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("cgroup"), format!("0::{group}\n")).unwrap();
            fs::write(folder.join("cmdline"), line.replace(' ', "\0") + "\0").unwrap();

            self
        }

        fn klippers(&self) -> Vec<(String, Option<PathBuf>)> {
            running(&Tree::at(self.0.path()))
                .into_iter()
                .map(|klipper| (klipper.unit, klipper.socket))
                .collect()
        }
    }

    fn socket_of(options: &str) -> Option<PathBuf> {
        let host = Host::new().runs(
            812,
            "/system.slice/klipper.service",
            &format!("{KLIPPY} {options}"),
        );

        host.klippers().remove(0).1
    }

    #[test]
    fn every_klipper_a_unit_runs_is_found_once_with_its_socket() {
        let second = format!("{KLIPPY} printer_2.cfg -l klippy.log -a /tmp/klippy_2.sock");
        let host = Host::new()
            .runs(1, "/init.scope", "/sbin/init")
            .runs(812, "/system.slice/klipper.service", KLIPPY)
            .runs(900, "/system.slice/klipper-2.service", &second)
            .runs(901, "/system.slice/klipper-2.service", &second)
            .runs(
                950,
                "/system.slice/klipper_mcu.service",
                "/usr/local/bin/klipper_mcu -r",
            )
            .runs(
                951,
                "/system.slice/logger.service",
                "tail -f /tmp/klippy.log",
            )
            .runs(952, "/user.slice/user-1000.slice/session-3.scope", KLIPPY);

        assert_eq!(
            host.klippers(),
            [
                ("klipper".to_owned(), None),
                (
                    "klipper-2".to_owned(),
                    Some(PathBuf::from("/tmp/klippy_2.sock"))
                ),
            ]
        );
    }

    #[test]
    fn the_socket_is_read_in_every_way_klipper_takes_it() {
        for options in [
            "printer.cfg -a /tmp/uds",
            "-a /tmp/uds printer.cfg",
            "-a/tmp/uds printer.cfg",
            "--api-server /tmp/uds printer.cfg",
            "--api-server=/tmp/uds printer.cfg",
            "-a /tmp/before -l klippy.log -a /tmp/uds",
        ] {
            assert_eq!(
                socket_of(options),
                Some(PathBuf::from("/tmp/uds")),
                "{options}"
            );
        }

        for options in [
            "printer.cfg",
            "printer.cfg -a",
            "printer.cfg -a klippy.sock",
        ] {
            assert_eq!(socket_of(options), None, "{options}");
        }
    }
}
