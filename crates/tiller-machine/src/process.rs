use std::{fs, io, path::PathBuf};

use crate::tree::Tree;

const BOOT_ID: &str = "proc/sys/kernel/random/boot_id";
const STATE: usize = 0;
const STARTED: usize = 19;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Process {
    pub id: u32,
    pub started: u64,
    pub boot: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sighting {
    Alive,
    Gone,
    OutOfSight,
}

struct Stat {
    is_dead: bool,
    started: u64,
}

pub fn this_boot(tree: &Tree) -> Option<String> {
    tree.line(BOOT_ID)
}

pub fn identify(tree: &Tree, id: u32) -> Option<Process> {
    let boot = this_boot(tree)?;
    let stat = Stat::read(&fs::read(path_of(tree, id)).ok()?)?;

    (!stat.is_dead).then_some(Process {
        id,
        started: stat.started,
        boot,
    })
}

pub fn look_for(tree: &Tree, process: &Process) -> Sighting {
    let Some(boot) = this_boot(tree) else {
        return Sighting::OutOfSight;
    };

    if boot != process.boot {
        return Sighting::Gone;
    }

    match fs::read(path_of(tree, process.id)) {
        Ok(text) => match Stat::read(&text) {
            Some(stat) if stat.is_dead || stat.started != process.started => Sighting::Gone,
            Some(_) => Sighting::Alive,
            None => Sighting::OutOfSight,
        },

        Err(error) if error.kind() == io::ErrorKind::NotFound => Sighting::Gone,
        Err(_) => Sighting::OutOfSight,
    }
}

impl Stat {
    fn read(text: &[u8]) -> Option<Self> {
        let text = String::from_utf8_lossy(text);
        let (_, after_the_name) = text.rsplit_once(')')?;
        let fields = after_the_name.split_ascii_whitespace().collect::<Vec<_>>();

        Some(Self {
            is_dead: matches!(*fields.get(STATE)?, "Z" | "X" | "x"),
            started: fields.get(STARTED)?.parse().ok()?,
        })
    }
}

fn path_of(tree: &Tree, id: u32) -> PathBuf {
    tree.path(format!("proc/{id}/stat"))
}

#[cfg(test)]
mod tests {
    use std::{path::Path, process};

    use tempfile::TempDir;

    use super::*;

    const BOOT: &str = "7c9f0c3e-0d6c-4b8e-9d4b-1f2a3b4c5d6e\n";

    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn stat(state: &str, started: u64) -> String {
        format!(
            "812 (python) klippy) {state} 1 812 812 0 -1 4194560 9 0 0 0 5 6 0 0 20 0 4 0 {started} \
             99 100 18446744073709551615\n"
        )
    }

    fn with_klipper() -> (TempDir, Tree) {
        let root = tempfile::tempdir().unwrap();
        let tree = Tree::at(root.path());

        write(root.path(), BOOT_ID, BOOT);
        write(root.path(), "proc/812/stat", &stat("S", 4711));

        (root, tree)
    }

    #[test]
    fn a_process_is_told_from_a_later_one_with_its_number() {
        let (root, tree) = with_klipper();
        let klipper = identify(&tree, 812).unwrap();

        assert_eq!(klipper.started, 4711);
        assert_eq!(look_for(&tree, &klipper), Sighting::Alive);

        write(root.path(), "proc/812/stat", &stat("S", 4712));

        assert_eq!(look_for(&tree, &klipper), Sighting::Gone);

        write(root.path(), "proc/812/stat", &stat("S", 4711));
        write(root.path(), BOOT_ID, "another boot\n");

        assert_eq!(look_for(&tree, &klipper), Sighting::Gone);
    }

    #[test]
    fn a_process_that_ended_is_gone_even_before_its_parent_took_note() {
        let (root, tree) = with_klipper();
        let klipper = identify(&tree, 812).unwrap();

        write(root.path(), "proc/812/stat", &stat("Z", 4711));

        assert_eq!(look_for(&tree, &klipper), Sighting::Gone);
        assert_eq!(identify(&tree, 812), None);

        fs::remove_file(root.path().join("proc/812/stat")).unwrap();

        assert_eq!(look_for(&tree, &klipper), Sighting::Gone);
        assert_eq!(identify(&tree, 812), None);
    }

    #[test]
    fn what_cannot_be_read_is_out_of_sight_and_not_gone() {
        let (root, tree) = with_klipper();
        let klipper = identify(&tree, 812).unwrap();

        write(root.path(), "proc/812/stat", "812 (klippy) S 1\n");

        assert_eq!(look_for(&tree, &klipper), Sighting::OutOfSight);

        fs::remove_dir_all(root.path().join("proc")).unwrap();

        assert_eq!(look_for(&tree, &klipper), Sighting::OutOfSight);
        assert_eq!(identify(&tree, 812), None);
    }

    #[test]
    fn this_very_process_is_alive() {
        let tree = Tree::at("/");
        let ourselves = identify(&tree, process::id()).unwrap();

        assert_eq!(look_for(&tree, &ourselves), Sighting::Alive);
    }
}
