use std::{
    collections::HashSet,
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    slice,
    sync::atomic::{AtomicBool, Ordering},
    thread,
};

use tempfile::TempDir;
use tiller_files::{
    Access, Address, FilesError, Linked, Permissions, RelativePath, Reserved, Root,
};

use crate::{
    house::{House, address, destination},
    klipper::install,
};

type Attempt = fn(&House, &Address) -> Result<(), FilesError>;

const CHANGES: [(&str, Attempt); 8] = [
    ("upload over", |house, at| upload(house, at)),
    ("copy over", |house, at| {
        house.files.copy_item(&address("config/own"), at).map(drop)
    }),
    ("move onto", |house, at| {
        house.files.move_item(&address("config/own"), at).map(drop)
    }),
    ("take", |house, at| {
        house
            .files
            .move_item(at, &address("config/taken"))
            .map(drop)
    }),
    ("pack over", |house, at| {
        house
            .files
            .archive(&[address("config/own")], at, false)
            .map(drop)
    }),
    ("make a folder", |house, at| {
        house.files.create_folder(at).map(drop)
    }),
    ("delete", |house, at| house.files.delete_file(at).map(drop)),
    ("clear", |house, at| {
        house.files.delete_folder(at, true).map(drop)
    }),
];

fn upload(house: &House, at: &Address) -> Result<(), FilesError> {
    let mut upload = house.files.receive(&at.root, &RelativePath::default())?;

    upload.write(b"uploaded")?;

    upload.finish(&destination(&at.to_string())).map(drop)
}

fn read(house: &House, path: &str) -> Result<String, FilesError> {
    let file = house.files.open_file(&address(path))?;
    let bytes = file.read_at(0, usize::try_from(file.size()).unwrap());

    Ok(String::from_utf8(bytes.unwrap()).unwrap())
}

fn is_read_only(refused: &Result<(), FilesError>) -> bool {
    matches!(
        refused,
        Err(FilesError::DestinationReadOnly(_)
            | FilesError::SourceReadOnly(_)
            | FilesError::FolderReadOnly
            | FilesError::NotDeletable(_))
    )
}

fn as_installed() -> House {
    let house = House::following_links_into(&["mainsail-config", "kamp"]);

    house.put("config/own", "own");
    house.put("mainsail-config/mainsail.cfg", "[pause_resume]");
    house.put("mainsail-config/.git/config", "[core]");
    house.put("kamp/Configuration/Line_Purge.cfg", "[gcode_macro]");
    house.put("kamp/Configuration/deep/more.cfg", "more");

    symlink(
        house.at("mainsail-config/mainsail.cfg"),
        house.at("config/mainsail.cfg"),
    )
    .unwrap();
    symlink(house.at("kamp/Configuration"), house.at("config/KAMP")).unwrap();

    house
}

#[test]
fn a_link_into_a_listed_folder_is_read_and_listed_as_read_only() {
    let house = as_installed();

    let listing = house.files.list_folder(&address("config")).unwrap();
    let below = house.files.list_folder(&address("config/KAMP")).unwrap();
    let everything = house.files.list_root("config").unwrap();

    let shown = |name: &str| {
        listing
            .files
            .iter()
            .chain(&listing.folders)
            .find(|entry| entry.name == name)
            .map(|entry| entry.info.permissions)
    };
    let paths = everything
        .iter()
        .map(|file| file.path.to_string())
        .collect::<Vec<_>>();

    assert_eq!(
        read(&house, "config/mainsail.cfg").unwrap(),
        "[pause_resume]"
    );
    assert_eq!(read(&house, "config/KAMP/deep/more.cfg").unwrap(), "more");
    assert_eq!(shown("mainsail.cfg"), Some(Permissions::Read));
    assert_eq!(shown("KAMP"), Some(Permissions::Read));
    assert_eq!(shown("own"), Some(Permissions::ReadWrite));
    assert_eq!(below.files[0].info.permissions, Permissions::Read);
    assert_eq!(below.folders[0].info.permissions, Permissions::Read);
    assert_eq!(
        paths,
        [
            "KAMP/deep/more.cfg",
            "KAMP/Line_Purge.cfg",
            "mainsail.cfg",
            "own"
        ]
    );
}

#[test]
fn nothing_in_a_listed_folder_can_be_changed_through_a_link() {
    let house = as_installed();

    for path in [
        "config/KAMP/Line_Purge.cfg",
        "config/KAMP/deep",
        "config/KAMP/deep/more.cfg",
        "config/KAMP/new",
    ] {
        for (what, attempt) in CHANGES {
            let refused = attempt(&house, &address(path));

            assert!(is_read_only(&refused), "{what} {path} {refused:?}");
        }
    }

    for (what, attempt) in [CHANGES[0], CHANGES[1], CHANGES[4]] {
        let refused = attempt(&house, &address("config/mainsail.cfg"));

        assert!(is_read_only(&refused), "{what} {refused:?}");
    }

    let into_it = house
        .files
        .move_item(&address("config/own"), &address("config/KAMP"))
        .map(drop);

    assert!(is_read_only(&into_it));
    assert_eq!(house.text("config/own"), "own");
    assert_eq!(house.text("mainsail-config/mainsail.cfg"), "[pause_resume]");
    assert_eq!(
        house.everything_in("kamp/Configuration"),
        ["Line_Purge.cfg", "deep"]
    );
    assert_eq!(
        house.text("kamp/Configuration/Line_Purge.cfg"),
        "[gcode_macro]"
    );
    assert_eq!(house.everything_in("kamp/Configuration/deep"), ["more.cfg"]);
    assert_eq!(house.text("kamp/Configuration/deep/more.cfg"), "more");
    assert_eq!(
        house.everything_in("config"),
        ["KAMP", "mainsail.cfg", "own"]
    );
}

#[test]
fn the_link_itself_is_moved_replaced_and_deleted_like_one_into_a_read_only_root() {
    let house = as_installed();

    house.put("docs/Features.md", "features");
    house.put("config/other", "other");
    symlink(house.at("docs/Features.md"), house.at("config/features")).unwrap();

    for (link, target, contents) in [
        ("features", "docs/Features.md", "features"),
        (
            "mainsail.cfg",
            "mainsail-config/mainsail.cfg",
            "[pause_resume]",
        ),
    ] {
        let from = address(&format!("config/{link}"));
        let to = address(&format!("config/moved-{link}"));

        let moved = house.files.move_item(&from, &to).unwrap();

        assert_eq!(moved.info.permissions, Permissions::Read);
        assert!(house.at(&to.to_string()).is_symlink());

        house
            .files
            .copy_item(&address("config/own"), &from)
            .unwrap();
        house.files.move_item(&from, &to).unwrap();

        assert_eq!(house.text(&to.to_string()), "own");
        assert_eq!(house.text(target), contents);

        fs::remove_file(house.at(&to.to_string())).unwrap();
        symlink(house.at(target), house.at(&to.to_string())).unwrap();
        house.files.delete_file(&to).unwrap();

        assert_eq!(house.text(target), contents);
    }

    assert_eq!(house.everything_in("config"), ["KAMP", "other", "own"]);
}

#[test]
fn a_copy_and_an_archive_take_a_listed_folder_as_they_take_another_root() {
    let house = as_installed();

    house.put("docs/Features.md", "features");
    fs::create_dir(house.at("config/set")).unwrap();
    symlink(house.at("docs"), house.at("config/set/docs")).unwrap();
    symlink(house.at("kamp"), house.at("config/set/kamp")).unwrap();

    house
        .files
        .copy_item(&address("config/set"), &address("gcodes/set"))
        .unwrap();
    house
        .files
        .copy_item(&address("config/KAMP"), &address("config/mine"))
        .unwrap();
    house
        .files
        .archive(
            slice::from_ref(&address("config/set")),
            &address("config/set.zip"),
            true,
        )
        .unwrap();

    let packed = zip::ZipArchive::new(fs::File::open(house.at("config/set.zip")).unwrap()).unwrap();
    let packed = packed
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect::<HashSet<_>>();

    assert!(house.at("gcodes/set/docs").is_symlink());
    assert!(house.at("gcodes/set/kamp").is_symlink());
    assert_eq!(house.text("config/mine/deep/more.cfg"), "more");
    assert!(
        house
            .files
            .delete_file(&address("config/mine/deep/more.cfg"))
            .is_ok()
    );
    assert_eq!(
        packed,
        HashSet::from(
            [
                "config/set/docs/Features.md",
                "config/set/kamp/Configuration/Line_Purge.cfg",
                "config/set/kamp/Configuration/deep/more.cfg",
            ]
            .map(str::to_owned)
        )
    );
}

#[test]
fn what_is_reserved_stays_closed_in_a_listed_folder() {
    let house = House::following_links_into(&["beside"]);

    install(&house, "beside/klipper");
    house.put("beside/.git/config", "[core]");
    house.put("beside/shared.cfg", "shared");
    symlink(house.at("beside"), house.at("config/beside")).unwrap();
    symlink(house.at("beside/.git/config"), house.at("config/history")).unwrap();

    house
        .files
        .serve_klipper_where_it_says(&house.at("beside/klipper"), None)
        .unwrap();

    let listing = house.files.list_folder(&address("config/beside")).unwrap();
    let shown = listing
        .folders
        .iter()
        .map(|entry| (entry.name.as_str(), entry.info.permissions))
        .collect::<Vec<_>>();

    assert_eq!(read(&house, "config/beside/shared.cfg").unwrap(), "shared");
    assert_eq!(
        shown,
        [
            (".git", Permissions::Nothing),
            ("klipper", Permissions::Nothing)
        ]
    );
    assert!(matches!(
        read(&house, "config/beside/klipper/klippy/klippy.py"),
        Err(FilesError::Reserved { reserved, .. }) if reserved == "klipper"
    ));
    assert!(read(&house, "config/beside/klipper/docs/Features.md").is_ok());

    for path in ["config/beside/.git/config", "config/history"] {
        assert!(matches!(read(&house, path), Err(FilesError::Git)), "{path}");
    }
}

#[test]
fn a_link_out_of_a_listed_folder_leads_nowhere_but_to_a_root_or_another_listed_one() {
    let house = as_installed();
    let inside = |name: &str| house.at("kamp/Configuration").join(name);

    house.put("gcodes/part.gcode", "G28");
    symlink(house.at("outside"), inside("out")).unwrap();
    symlink(house.at("outside/secret"), inside("leak")).unwrap();
    symlink(house.at("mainsail-config/mainsail.cfg"), inside("twice")).unwrap();
    symlink(house.at("gcodes/part.gcode"), inside("part")).unwrap();

    for (path, link) in [
        ("config/KAMP/out/secret", "config/KAMP/out"),
        ("config/KAMP/out/absent", "config/KAMP/out"),
        ("config/KAMP/leak", "config/KAMP/leak"),
    ] {
        assert!(
            matches!(read(&house, path), Err(FilesError::LeadsOut(named)) if named == link),
            "{path}"
        );
    }

    assert_eq!(read(&house, "config/KAMP/twice").unwrap(), "[pause_resume]");
    assert_eq!(read(&house, "config/KAMP/part").unwrap(), "G28");
}

#[test]
fn without_the_setting_the_refusal_names_the_link_and_the_setting_and_not_the_target() {
    let house = House::build();

    house.put("mainsail-config/mainsail.cfg", "[pause_resume]");
    symlink(
        house.at("mainsail-config/mainsail.cfg"),
        house.at("config/mainsail.cfg"),
    )
    .unwrap();

    let refused = read(&house, "config/mainsail.cfg").unwrap_err().to_string();

    assert!(refused.contains("config/mainsail.cfg"), "{refused}");
    assert!(refused.contains("[files] linked"), "{refused}");
    assert!(!refused.contains("mainsail-config"), "{refused}");
}

#[test]
fn a_listed_folder_is_reached_through_a_link_and_in_no_other_way() {
    let house = as_installed();
    let whole = house.at("kamp/Configuration/Line_Purge.cfg");

    let names = house
        .files
        .roots()
        .iter()
        .map(|root| root.name().to_owned())
        .collect::<Vec<_>>();

    assert_eq!(names, ["gcodes", "config", "logs", "docs"]);

    for root in ["kamp", "mainsail-config", "linked"] {
        assert!(matches!(
            house
                .files
                .open_file(&Address::new(root, RelativePath::default())),
            Err(FilesError::UnknownRoot(_))
        ));
    }

    assert!(matches!(
        RelativePath::parse("../kamp/Configuration/Line_Purge.cfg"),
        Err(FilesError::Escapes(_))
    ));
    assert!(read(&house, &format!("config/{}", whole.display())).is_err());
}

#[test]
fn a_folder_swapped_for_a_link_in_between_neither_lets_anything_out_nor_changes_a_listed_one() {
    let house = as_installed();
    let stop = AtomicBool::new(false);

    house.put("kamp/Configuration/deep/secret", "public");
    symlink(house.at("outside"), house.at("kamp/Configuration/evil")).unwrap();
    house.put("config/a/secret", "public");
    symlink(house.at("kamp/Configuration/deep"), house.at("config/evil")).unwrap();

    let swap = |folder: PathBuf, evil: PathBuf| {
        let aside = evil.with_extension("aside");

        while !stop.load(Ordering::Relaxed) {
            fs::rename(&folder, &aside).unwrap();
            fs::rename(&evil, &folder).unwrap();
            fs::rename(&folder, &evil).unwrap();
            fs::rename(&aside, &folder).unwrap();
        }
    };

    let (read, refused) = thread::scope(|scope| {
        scope.spawn(|| {
            swap(
                house.at("kamp/Configuration/deep"),
                house.at("kamp/Configuration/evil"),
            );
        });
        scope.spawn(|| swap(house.at("config/a"), house.at("config/evil")));

        let mut seen = HashSet::new();
        let mut refused = 0;

        for _ in 0..10_000 {
            match read(&house, "config/KAMP/deep/secret") {
                Ok(text) => drop(seen.insert(text)),
                Err(_) => refused += 1,
            }

            let _ = house.files.delete_file(&address("config/a/more.cfg"));
            let _ = house.files.create_folder(&address("config/a/made"));
        }

        stop.store(true, Ordering::Relaxed);

        (seen, refused)
    });

    assert_eq!(read, HashSet::from(["public".to_owned()]));
    assert!(refused > 0);
    assert_eq!(house.everything_in("outside"), ["secret"]);
    assert_eq!(
        house.everything_in("kamp/Configuration/deep"),
        ["more.cfg", "secret"]
    );
}

#[test]
fn a_listed_folder_that_comes_later_is_followed_from_then_on() {
    let house = House::following_links_into(&["not/yet/there"]);

    symlink(
        house.at("not/yet/there/late.cfg"),
        house.at("config/late.cfg"),
    )
    .unwrap();

    let before = read(&house, "config/late.cfg");

    house.put("not/yet/there/late.cfg", "late");

    assert!(matches!(before, Err(FilesError::Missing(_))));
    assert_eq!(read(&house, "config/late.cfg").unwrap(), "late");
}

struct Computer(TempDir);

impl Computer {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();

        for name in [
            "home/pi/printer_data/config/macros",
            "home/pi/printer_data/database",
            "home/pi/mainsail-config/.git",
            "etc/tiller",
            "mnt/gcodes",
        ] {
            fs::create_dir_all(folder.path().join(name)).unwrap();
        }

        symlink(
            folder.path().join("mnt/gcodes"),
            folder.path().join("home/pi/printer_data/gcodes"),
        )
        .unwrap();
        symlink(folder.path(), folder.path().join("mnt/everything")).unwrap();
        fs::write(folder.path().join("home/pi/a-file"), "").unwrap();

        Self(folder)
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.path().join(path)
    }

    fn links_into(&self, folder: &Path) -> Result<Linked, FilesError> {
        let data = self.at("home/pi/printer_data");

        Linked::apart_from(
            &[folder.to_owned()],
            &[
                Root::new("gcodes", data.join("gcodes"), Access::ReadWrite),
                Root::new("config", data.join("config"), Access::ReadWrite),
            ],
            &[
                Reserved::new("database", data.join("database")),
                Reserved::new("secrets", data.join("moonraker.secrets")),
            ],
            &[&self.at("home/pi"), &self.at("etc/tiller/tiller.toml")],
        )
    }
}

#[test]
fn a_folder_that_holds_more_than_can_be_meant_is_never_listed() {
    let computer = Computer::new();

    for (listed, held) in [
        ("home", "home/pi"),
        ("home/pi", "home/pi"),
        ("home/pi/../../home", "home/pi"),
        ("mnt/everything", "home/pi"),
        ("mnt/gcodes", "home/pi/printer_data/gcodes"),
        ("home/pi/printer_data", "home/pi/printer_data/config"),
        ("home/pi/printer_data/config", "home/pi/printer_data/config"),
        ("etc", "etc/tiller/tiller.toml"),
        ("etc/tiller", "etc/tiller/tiller.toml"),
    ] {
        let refused = computer.links_into(&computer.at(listed));

        assert!(
            matches!(
                &refused,
                Err(FilesError::LinkedHoldsTooMuch { folder, holds })
                    if *folder == computer.at(listed) && *holds == computer.at(held)
            ),
            "{listed} {refused:?}"
        );
    }

    assert!(matches!(
        computer.links_into(Path::new("/")),
        Err(FilesError::LinkedHoldsTooMuch { .. })
    ));
    assert!(matches!(
        Linked::apart_from(&["/".into()], &[], &[], &[]),
        Err(FilesError::LinkedHoldsTooMuch { .. })
    ));
}

#[test]
fn what_is_reserved_is_never_listed() {
    let computer = Computer::new();

    for (listed, name) in [
        ("home/pi/printer_data/database", "database"),
        ("home/pi/printer_data/database/deep", "database"),
        ("home/pi/printer_data/moonraker.secrets", "secrets"),
        ("home/pi/mainsail-config/.git", ".git"),
        ("home/pi/mainsail-config/.git/hooks", ".git"),
    ] {
        let refused = computer.links_into(&computer.at(listed));

        assert!(
            matches!(
                &refused,
                Err(FilesError::LinkedIsReserved { reserved, .. }) if reserved == name
            ),
            "{listed} {refused:?}"
        );
    }
}

#[test]
fn a_folder_that_is_not_there_is_told_and_refuses_nothing() {
    let computer = Computer::new();

    for (listed, is_missing) in [
        ("home/pi/mainsail-config", false),
        ("home/pi/printer_data/config/macros", false),
        ("home/pi/kamp", true),
        ("home/pi/a-file", true),
    ] {
        let linked = computer.links_into(&computer.at(listed)).unwrap();
        let told = linked.missing().map(|error| error.to_string());

        assert_eq!(
            told.collect::<Vec<_>>().concat().contains(listed),
            is_missing,
            "{listed}"
        );
    }
}
