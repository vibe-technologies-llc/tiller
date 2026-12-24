mod faults;

use std::{collections::BTreeSet, fs, thread};

use redb::TableHandle as _;
use serde_json::json;
use tempfile::TempDir;

use super::*;
use crate::{
    Ending, FollowedExtruders, FollowedPrint, GcodeCheck, GcodeFile, GcodeStamp, Job, JobEnd,
    JobOrder, JobQuery, JobTotals, KnownProcess, LastPrint, Measured, MeasuredTotal, OwedLength,
    QueuedJob, SCHEMA, SentLength, SpoolUse, StoppedKlipper, Tally, Totals,
    schema::{
        GCODE_CHECKS, GCODE_FILES, JOB_DETAILS, JOB_QUEUE, JOB_TOTALS, LAST_JOB, LAST_PRINT,
        LIGHTS, NEWEST_JOB_OF_FILE, PRINTER_SEED, SPOOL_USE, STOPPED_KLIPPER,
    },
};

struct Bench {
    store: Store,
    home: TempDir,
}

impl Bench {
    fn new() -> Self {
        Self::bounded(Bounds::default())
    }

    fn bounded(bounds: Bounds) -> Self {
        let home = tempfile::tempdir().unwrap();
        let store = Store::open(home.path(), bounds).unwrap();

        Self { store, home }
    }

    fn put(&self, namespace: &str, key: &str, value: impl Into<Value>) -> Result<(), StoreError> {
        self.store
            .insert(&named(namespace), &KeyPath::dotted(key)?, &value.into())
    }

    fn get(&self, namespace: &str, key: &str) -> Result<Value, StoreError> {
        self.store.get(&named(namespace), &KeyPath::dotted(key)?)
    }

    fn remove(&self, namespace: &str, key: &str) -> Result<Value, StoreError> {
        self.store.remove(&named(namespace), &KeyPath::dotted(key)?)
    }

    fn whole(&self, namespace: &str) -> Value {
        Value::Object(self.store.whole(&named(namespace)).unwrap())
    }

    fn backup_path(&self, name: &str) -> PathBuf {
        self.home.path().join(BACKUPS).join(name)
    }

    fn leftovers(&self) -> Vec<String> {
        let in_folder = |folder: PathBuf| {
            fs::read_dir(folder)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        };

        in_folder(self.home.path().to_owned())
            .chain(in_folder(self.home.path().join(BACKUPS)))
            .filter(|name| name.contains("restoring") || name.contains("part"))
            .collect()
    }
}

fn named(namespace: &str) -> Namespace {
    Namespace::parse(namespace).unwrap()
}

fn backup(name: &str) -> BackupName {
    BackupName::parse(name).unwrap()
}

fn tables_of(database: &Database) -> BTreeSet<String> {
    database
        .begin_read()
        .unwrap()
        .list_tables()
        .unwrap()
        .map(|table| table.name().to_owned())
        .collect()
}

fn mark_as_newer(folder: &Path) {
    let database = Database::create(folder.join(FILE)).unwrap();
    let write = database.begin_write().unwrap();

    write
        .open_table(ABOUT)
        .unwrap()
        .insert(SCHEMA_KEY, SCHEMA + 1)
        .unwrap();
    write.commit().unwrap();
}

fn gcode_file(uuid: u128) -> GcodeFile {
    GcodeFile {
        stamp: GcodeStamp {
            reader: 1,
            size: 5,
            modified: 1_706_359_465.494_722_8,
        },
        uuid,
        json: br#"{"slicer":"Cura"}"#.to_vec(),
    }
}

#[test]
fn a_store_and_a_backup_from_before_gcode_files_were_kept_are_brought_along() {
    let home = tempfile::tempdir().unwrap();
    let theme = KeyPath::dotted("theme").unwrap();

    write_as_schema_1(&home.path().join(FILE));
    fs::create_dir_all(home.path().join(BACKUPS)).unwrap();
    write_as_schema_1(&home.path().join(BACKUPS).join("old.db"));

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    let schema = |store: &Store| {
        let about = store.database.begin_read().unwrap().open_table(ABOUT);

        about.unwrap().get(SCHEMA_KEY).unwrap().unwrap().value()
    };

    assert_eq!(schema(&store), SCHEMA);
    assert_eq!(store.get(&named("mainsail"), &theme).unwrap(), "dark");
    assert_eq!(store.gcode_stamps().unwrap(), []);

    store
        .keep_gcode_files(&[("a.gcode".to_owned(), Some(gcode_file(1)))])
        .unwrap();
    store.restore(&backup("old.db")).unwrap();

    assert_eq!(schema(&store), SCHEMA);
    assert_eq!(store.get(&named("mainsail"), &theme).unwrap(), "dark");
    assert_eq!(store.gcode_stamps().unwrap(), []);
}

#[test]
fn gcode_files_are_found_by_path_and_by_folder_and_go_into_backups() {
    let bench = Bench::new();
    let paths = ["a", "a/b.gcode", "a/b/c.gcode", "a-b.gcode", "a0", "ab/c"];

    let kept = paths
        .iter()
        .zip(0..)
        .map(|(path, uuid)| ((*path).to_owned(), Some(gcode_file(uuid))))
        .collect::<Vec<_>>();

    bench.store.keep_gcode_files(&kept).unwrap();
    bench.store.back_up(&backup("one.db")).unwrap();

    let below = |path: &str| {
        bench
            .store
            .gcode_files_at_or_below(path)
            .unwrap()
            .into_iter()
            .map(|(path, _)| path)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        bench.store.gcode_files(["a0", "none", "a"]).unwrap(),
        [Some(gcode_file(4)), None, Some(gcode_file(0))]
    );
    assert_eq!(below("a"), ["a", "a/b.gcode", "a/b/c.gcode"]);
    assert_eq!(below("a/b"), ["a/b/c.gcode"]);
    assert_eq!(bench.store.gcode_stamps().unwrap().len(), paths.len());

    bench
        .store
        .keep_gcode_files(&[
            ("a".to_owned(), None),
            ("none".to_owned(), None),
            ("a0".to_owned(), Some(gcode_file(9))),
        ])
        .unwrap();

    assert_eq!(
        bench.store.gcode_files(["a", "a0"]).unwrap(),
        [None, Some(gcode_file(9))]
    );

    bench.store.restore(&backup("one.db")).unwrap();

    assert_eq!(
        bench.store.gcode_files(["a", "a0"]).unwrap(),
        [Some(gcode_file(0)), Some(gcode_file(4))]
    );
}

#[test]
fn what_was_put_is_there_after_reopening() {
    let Bench { store, home } = Bench::new();
    let key = KeyPath::dotted("view.theme").unwrap();

    store
        .insert(&named("tiller"), &key, &json!("Glacier"))
        .unwrap();
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(store.get(&named("tiller"), &key).unwrap(), "Glacier");
}

#[test]
fn a_store_from_a_newer_tiller_is_refused_untouched() {
    let Bench { store, home } = Bench::new();

    drop(store);
    mark_as_newer(home.path());

    assert!(matches!(
        Store::open(home.path(), Bounds::default()),
        Err(StoreError::NewerSchema { found, .. }) if found == SCHEMA + 1
    ));
    assert!(matches!(
        Store::open(home.path(), Bounds::default()),
        Err(StoreError::NewerSchema { found, .. }) if found == SCHEMA + 1
    ));
}

#[test]
fn a_damaged_store_is_refused_and_left_as_it_is() {
    let bench = Bench::new();

    for index in 0..200 {
        bench
            .put("a", &format!("key{index}"), json!("x".repeat(300)))
            .unwrap();
    }

    let Bench { store, home } = bench;
    let path = home.path().join(FILE);

    drop(store);

    let sound = fs::read(&path).unwrap();
    let mut scribbled = sound.clone();

    for byte in scribbled.iter_mut().skip(4096) {
        *byte ^= 0x5a;
    }

    for damaged in [b"not a store at all".to_vec(), scribbled] {
        fs::write(&path, &damaged).unwrap();

        assert!(matches!(
            Store::open(home.path(), Bounds::default()),
            Err(StoreError::Open { .. })
        ));
        assert_eq!(fs::read(&path).unwrap(), damaged);
    }

    fs::write(&path, sound).unwrap();

    assert!(Store::open(home.path(), Bounds::default()).is_ok());
}

#[test]
fn a_nested_key_reaches_into_the_record() {
    let bench = Bench::new();

    bench
        .put(
            "client",
            "settings.console.enable_autocomplete",
            json!(true),
        )
        .unwrap();
    bench
        .put("client", "settings.console.height", json!(300))
        .unwrap();
    bench
        .put("client", "theme", json!({"background_color": "black"}))
        .unwrap();

    assert_eq!(
        bench
            .get("client", "settings.console.enable_autocomplete")
            .unwrap(),
        true
    );
    assert_eq!(
        bench.get("client", "settings").unwrap(),
        json!({"console": {"enable_autocomplete": true, "height": 300}})
    );
    assert_eq!(
        bench.whole("client"),
        json!({
            "settings": {"console": {"enable_autocomplete": true, "height": 300}},
            "theme": {"background_color": "black"}
        })
    );
}

#[test]
fn what_is_missing_is_named() {
    let bench = Bench::new();

    bench.put("client", "list", json!([1, 2])).unwrap();
    bench.put("client", "a.b", json!(null)).unwrap();

    for key in ["other", "list.0", "a.c", "a.b.c"] {
        assert!(
            matches!(
                bench.get("client", key),
                Err(StoreError::KeyMissing { key: named, .. }) if named == key
            ),
            "{key}"
        );
        assert!(
            matches!(
                bench.remove("client", key),
                Err(StoreError::KeyMissing { .. })
            ),
            "{key}"
        );
    }

    assert!(matches!(
        bench.store.whole(&named("nobody")),
        Err(StoreError::NamespaceMissing(name)) if name == "nobody"
    ));
    assert_eq!(bench.get("client", "a.b").unwrap(), Value::Null);
}

#[test]
fn a_field_is_only_put_into_an_object() {
    let bench = Bench::new();

    bench.put("client", "a", json!({"b": 5})).unwrap();
    bench.put("client", "plain", json!("text")).unwrap();

    let refused = bench.put("client", "a.b.c.d", json!(1)).unwrap_err();

    assert!(matches!(refused, StoreError::NotAnObject { key, .. } if key == "a.b"));
    assert_eq!(bench.get("client", "a").unwrap(), json!({"b": 5}));

    bench.put("client", "plain.field", json!(1)).unwrap();

    assert_eq!(bench.get("client", "plain").unwrap(), json!({"field": 1}));
}

#[test]
fn a_record_goes_with_its_last_field_and_a_namespace_with_its_last_record() {
    let bench = Bench::new();

    bench.put("client", "a.b", json!(1)).unwrap();
    bench.put("client", "a.c.d", json!(2)).unwrap();

    assert_eq!(bench.remove("client", "a.b").unwrap(), 1);
    assert_eq!(bench.get("client", "a").unwrap(), json!({"c": {"d": 2}}));
    assert_eq!(bench.remove("client", "a.c.d").unwrap(), 2);
    assert_eq!(bench.get("client", "a").unwrap(), json!({"c": {}}));
    assert_eq!(bench.remove("client", "a.c").unwrap(), json!({}));
    assert_eq!(bench.store.namespaces().unwrap(), Vec::<String>::new());
}

#[test]
fn namespaces_are_told_apart_whatever_they_are_called() {
    let bench = Bench::new();
    let names = ["../x", "a", "a\0", "a\0b", "ab", "b", "ä", "\u{10ffff}"];

    for name in names {
        bench.put(name, "one", json!(name)).unwrap();
        bench.put(name, "two", json!(name)).unwrap();
    }

    let mut sorted = names.map(str::to_owned);

    sorted.sort();

    assert_eq!(bench.store.namespaces().unwrap(), sorted);

    for name in names {
        assert_eq!(bench.whole(name), json!({"one": name, "two": name}));
    }
}

#[test]
fn there_is_a_bound_to_namespaces_but_not_to_using_the_known_ones() {
    let bench = Bench::bounded(Bounds {
        namespaces: 2,
        ..Bounds::default()
    });

    bench.put("a", "x", json!(1)).unwrap();
    bench.put("b", "x", json!(1)).unwrap();

    assert!(matches!(
        bench.put("c", "x", json!(1)),
        Err(StoreError::TooManyNamespaces { limit: 2 })
    ));

    bench.put("a", "y", json!(1)).unwrap();
    bench.remove("b", "x").unwrap();
    bench.put("c", "x", json!(1)).unwrap();

    assert_eq!(bench.store.namespaces().unwrap(), ["a", "c"]);
}

#[test]
fn a_record_cannot_outgrow_its_bound_piece_by_piece() {
    let bench = Bench::bounded(Bounds {
        record_bytes: 90,
        ..Bounds::default()
    });

    let piece = "x".repeat(40);

    bench.put("a", "record.one", json!(piece)).unwrap();

    assert!(matches!(
        bench.put("a", "record.two", json!(piece)),
        Err(StoreError::RecordTooLarge { record, limit: 90 }) if record == "record"
    ));
    assert_eq!(bench.get("a", "record").unwrap(), json!({"one": piece}));

    bench.put("a", "other", json!(piece)).unwrap();
}

#[test]
fn nothing_is_stored_too_deep_to_be_read_again() {
    let bench = Bench::new();
    let deep = |levels: usize| vec!["a"; levels + 1].join(".");

    let nested = (0..DEEPEST).fold(json!(1), |value, _| json!([value]));

    bench.put("a", &deep(DEEPEST), json!(1)).unwrap();
    bench.put("b", "a", nested.clone()).unwrap();

    for (key, value) in [
        (deep(DEEPEST + 1), json!(1)),
        (deep(2000), json!(1)),
        (deep(1), nested),
    ] {
        assert!(matches!(
            bench.put("a", &key, value),
            Err(StoreError::TooDeep { .. })
        ));
    }

    assert_eq!(bench.get("a", &deep(DEEPEST)).unwrap(), 1);
    assert!(bench.whole("b").is_object());
}

#[test]
fn a_number_stays_exact_however_often_its_neighbour_is_written() {
    let bench = Bench::new();
    let numbers = json!([
        0.1,
        100.472_151_721_711_07,
        231.400_975_164_896_66,
        98.781_087_023_144_61,
        127.772_225_608_142_59,
        u64::MAX
    ]);

    bench.put("a", "record.numbers", numbers.clone()).unwrap();

    for turn in 0..50 {
        bench.put("a", "record.turn", json!(turn)).unwrap();
    }

    assert_eq!(bench.get("a", "record.numbers").unwrap(), numbers);
}

#[test]
fn writers_to_one_record_lose_nothing_of_each_other() {
    let bench = Bench::new();

    thread::scope(|scope| {
        for writer in 0..8 {
            let bench = &bench;

            scope.spawn(move || {
                for turn in 0..10 {
                    bench
                        .put("a", &format!("shared.w{writer}.t{turn}"), json!(turn))
                        .unwrap();
                }
            });
        }
    });

    let shared = bench.get("a", "shared").unwrap();
    let turns: usize = shared
        .as_object()
        .unwrap()
        .values()
        .map(|turns| turns.as_object().unwrap().len())
        .sum();

    assert_eq!(turns, 80);
}

#[test]
fn compacting_gives_back_the_room_and_keeps_the_rest() {
    let mut bench = Bench::new();
    let bulk = "x".repeat(10_000);

    bench.put("kept", "a", json!(1)).unwrap();

    for index in 0..200 {
        bench
            .put("bulk", &format!("k{index}"), json!(bulk))
            .unwrap();
    }

    for index in 0..200 {
        bench.remove("bulk", &format!("k{index}")).unwrap();
    }

    let compacted = bench.store.compact().unwrap();
    let on_disk = fs::metadata(bench.home.path().join(FILE)).unwrap().len();

    assert!(
        compacted.bytes_after < compacted.bytes_before,
        "{compacted:?}"
    );
    assert_eq!(compacted.bytes_after, on_disk);
    assert_eq!(bench.whole("kept"), json!({"a": 1}));
}

#[test]
fn every_table_goes_into_a_backup_but_what_holds_only_now() {
    let bench = Bench::new();

    bench.store.back_up(&backup("all.db")).unwrap();

    let restored = bench.store.restore(&backup("all.db")).unwrap();
    let not_copied = [
        "about",
        "last_print",
        "job_queue",
        "stopped_klipper",
        "spool_use",
        "known_updates",
        "unfinished_updates",
        crate::PRINTER_IDENTITY,
    ]
    .map(str::to_owned);

    let copied = restored.tables.into_iter().chain(not_copied);

    assert_eq!(
        tables_of(&bench.store.database),
        copied.collect::<BTreeSet<_>>()
    );
    assert_eq!(
        tables_of(&Database::open(bench.backup_path("all.db")).unwrap()),
        tables_of(&bench.store.database)
    );
}

#[test]
fn a_restored_backup_replaces_everything() {
    let bench = Bench::new();

    bench.put("a", "x.y", json!([1, 2.5, null])).unwrap();
    bench.put("b", "x", json!("before")).unwrap();

    let path = bench.store.back_up(&backup("one.db")).unwrap();

    bench.put("b", "x", json!("after")).unwrap();
    bench.put("c", "x", json!(1)).unwrap();
    bench.remove("a", "x").unwrap();

    let restored = bench.store.restore(&backup("one.db")).unwrap();

    assert_eq!(path, bench.backup_path("one.db"));
    assert_eq!(restored.namespaces, ["a", "b"]);
    assert_eq!(bench.whole("a"), json!({"x": {"y": [1, 2.5, null]}}));
    assert_eq!(bench.whole("b"), json!({"x": "before"}));
    assert_eq!(bench.store.namespaces().unwrap(), ["a", "b"]);
    assert_eq!(bench.leftovers(), Vec::<String>::new());

    bench.put("a", "still", json!("writable")).unwrap();
}

#[test]
fn a_backup_made_amid_writes_is_one_moment_of_them() {
    let bench = Bench::new();

    let both = |bench: &Bench, turn: u32| {
        bench
            .put("a", "pair", json!({"left": turn, "right": turn}))
            .unwrap();
        bench.put("b", "turn", json!(turn)).unwrap();
    };

    both(&bench, 0);

    thread::scope(|scope| {
        scope.spawn(|| (1..60).for_each(|turn| both(&bench, turn)));

        for index in 0..5 {
            bench
                .store
                .back_up(&backup(&format!("{index}.db")))
                .unwrap();
        }
    });

    for index in 0..5 {
        bench
            .store
            .restore(&backup(&format!("{index}.db")))
            .unwrap();

        let pair = bench.get("a", "pair").unwrap();
        let follower = bench.get("b", "turn").unwrap().as_u64().unwrap();
        let leader = pair["left"].as_u64().unwrap();

        assert_eq!(pair["left"], pair["right"]);
        assert!(leader == follower || leader == follower + 1);
    }
}

#[test]
fn a_backup_takes_the_place_of_one_with_its_name_and_can_be_deleted() {
    let bench = Bench::new();

    bench.put("a", "x", json!(1)).unwrap();
    bench.store.back_up(&backup("one.db")).unwrap();
    bench.put("a", "x", json!(2)).unwrap();
    bench.store.back_up(&backup("one.db")).unwrap();
    bench.put("a", "x", json!(3)).unwrap();

    assert_eq!(bench.store.backups().unwrap(), [backup("one.db")]);

    bench.store.restore(&backup("one.db")).unwrap();

    assert_eq!(bench.get("a", "x").unwrap(), 2);

    bench.store.delete_backup(&backup("one.db")).unwrap();

    assert_eq!(bench.store.backups().unwrap(), []);
    assert!(matches!(
        bench.store.delete_backup(&backup("one.db")),
        Err(StoreError::BackupMissing(_))
    ));
    assert!(matches!(
        bench.store.restore(&backup("one.db")),
        Err(StoreError::NothingToRestore(_))
    ));
}

#[test]
fn what_cannot_be_restored_changes_nothing() {
    let bench = Bench::new();

    bench.put("a", "x", json!(1)).unwrap();
    bench.store.back_up(&backup("damaged.db")).unwrap();

    let mut damaged = fs::read(bench.backup_path("damaged.db")).unwrap();

    for byte in damaged.iter_mut().skip(4096) {
        *byte ^= 0x5a;
    }

    fs::write(bench.backup_path("damaged.db"), damaged).unwrap();
    fs::write(bench.backup_path("empty.db"), "").unwrap();
    fs::write(bench.backup_path("sqlite.db"), "SQLite format 3\0").unwrap();
    drop(Database::create(bench.backup_path("other.db")).unwrap());

    let newer = Bench::new();

    newer.store.back_up(&backup("unused.db")).unwrap();
    drop(newer.store);
    mark_as_newer(newer.home.path());
    fs::copy(newer.home.path().join(FILE), bench.backup_path("newer.db")).unwrap();

    for name in ["damaged.db", "empty.db", "sqlite.db"] {
        assert!(
            matches!(
                bench.store.restore(&backup(name)),
                Err(StoreError::BackupUnreadable { name: named, .. }) if named == name
            ),
            "{name}"
        );
    }

    assert!(matches!(
        bench.store.restore(&backup("other.db")),
        Err(StoreError::BackupOfSomethingElse(_))
    ));
    assert!(matches!(
        bench.store.restore(&backup("newer.db")),
        Err(StoreError::NewerSchema { .. })
    ));
    assert_eq!(bench.whole("a"), json!({"x": 1}));
    assert_eq!(bench.leftovers(), Vec::<String>::new());
}

#[test]
fn a_copy_of_the_running_store_can_be_restored() {
    let bench = Bench::new();

    bench.put("a", "x", json!(1)).unwrap();
    bench.store.back_up(&backup("folder.db")).unwrap();

    let copied = fs::read(bench.home.path().join(FILE)).unwrap();

    fs::write(bench.backup_path("copied.db"), copied).unwrap();
    bench.put("a", "x", json!(2)).unwrap();
    bench.store.restore(&backup("copied.db")).unwrap();

    assert_eq!(bench.get("a", "x").unwrap(), 1);
}

fn user(name: &str, key: Option<u8>) -> User {
    User {
        name: name.to_owned(),
        password_hash: format!("hash of {name}"),
        created_on: 1_618_876_783.891_671_6,
        signing_key: key.map(|byte| SigningKey {
            id: format!("key {byte}"),
            seed: [byte; 32],
        }),
    }
}

fn keys_of(store: &Store) -> Vec<(String, Option<SigningKey>)> {
    store
        .users()
        .unwrap()
        .into_iter()
        .map(|user| (user.name, user.signing_key))
        .collect()
}

fn write_as_schema_1(path: &Path) {
    let about: TableDefinition<&str, u32> = TableDefinition::new("about");
    let items: TableDefinition<(&str, &str), &[u8]> = TableDefinition::new("items");

    let database = Database::create(path).unwrap();
    let write = database.begin_write().unwrap();

    write
        .open_table(about)
        .unwrap()
        .insert("schema", 1)
        .unwrap();
    write
        .open_table(items)
        .unwrap()
        .insert(("mainsail", "theme"), br#""dark""#.as_slice())
        .unwrap();
    write.commit().unwrap();
}

#[test]
fn a_store_from_before_there_were_users_is_upgraded_and_keeps_its_items() {
    let home = tempfile::tempdir().unwrap();

    write_as_schema_1(&home.path().join(FILE));

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(
        store
            .get(&named("mainsail"), &KeyPath::dotted("theme").unwrap())
            .unwrap(),
        "dark"
    );
    assert_eq!(store.users().unwrap(), []);
    assert_eq!(store.api_key().unwrap(), None);

    store.put_user(&user("ada", None)).unwrap();
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(store.users().unwrap(), [user("ada", None)]);
}

#[test]
fn users_and_the_api_key_are_there_after_reopening() {
    let Bench { store, home } = Bench::new();

    store.put_user(&user("bob", None)).unwrap();
    store.put_user(&user("ada", None)).unwrap();
    store.put_user(&user("ada", Some(1))).unwrap();
    store.put_user(&user("gone", None)).unwrap();
    store.remove_user("gone").unwrap();
    store.put_api_key("old").unwrap();
    store.put_api_key("key").unwrap();
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(
        store.users().unwrap(),
        [user("ada", Some(1)), user("bob", None)]
    );
    assert_eq!(store.api_key().unwrap().as_deref(), Some("key"));
}

#[test]
fn a_restored_backup_brings_users_back_but_no_session_that_had_ended() {
    let Bench { store, home: _home } = Bench::new();

    store.put_api_key("then").unwrap();
    store.put_user(&user("stayed", Some(1))).unwrap();
    store.put_user(&user("signed out", Some(2))).unwrap();
    store.put_user(&user("signed in anew", Some(3))).unwrap();
    store.put_user(&user("deleted", Some(4))).unwrap();
    store.back_up(&backup("one.db")).unwrap();

    store.put_api_key("now").unwrap();
    store.put_user(&user("signed out", None)).unwrap();
    store.put_user(&user("signed in anew", Some(5))).unwrap();
    store.remove_user("deleted").unwrap();
    store.put_user(&user("newer", Some(6))).unwrap();
    store.restore(&backup("one.db")).unwrap();

    assert_eq!(
        keys_of(&store),
        [
            ("deleted".to_owned(), None),
            ("signed in anew".to_owned(), None),
            ("signed out".to_owned(), None),
            ("stayed".to_owned(), user("stayed", Some(1)).signing_key),
        ]
    );
    assert_eq!(store.api_key().unwrap().as_deref(), Some("then"));
}

#[test]
fn a_backup_that_knows_no_users_leaves_the_present_ones() {
    let bench = Bench::new();

    bench.put("mainsail", "theme", json!("light")).unwrap();
    bench.store.put_user(&user("ada", Some(1))).unwrap();
    bench.store.put_api_key("key").unwrap();
    bench.store.back_up(&backup("folder.db")).unwrap();
    write_as_schema_1(&bench.backup_path("older.db"));

    let restored = bench.store.restore(&backup("older.db")).unwrap();

    assert_eq!(
        restored.tables,
        [
            "items",
            "gcode_files",
            "gcode_checks",
            "imported_items",
            "lights"
        ]
    );
    assert_eq!(bench.get("mainsail", "theme").unwrap(), "dark");
    assert_eq!(bench.store.users().unwrap(), [user("ada", Some(1))]);
    assert_eq!(bench.store.api_key().unwrap().as_deref(), Some("key"));
}

#[test]
fn the_store_and_its_backups_are_readable_by_their_owner_alone() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join(FILE);
    let permissions = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;

    write_as_schema_1(&file);
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();

    let store = Store::open(home.path(), Bounds::default()).unwrap();
    let made = store.back_up(&backup("one.db")).unwrap();
    let fresh = Bench::new();

    assert_eq!(permissions(&file), 0o600);
    assert_eq!(permissions(&made), 0o600);
    assert_eq!(permissions(&fresh.home.path().join(FILE)), 0o600);
    assert!(!store.is_open_to_others());
}

#[test]
fn no_secret_of_a_user_is_printed() {
    let printed = format!("{:?}", user("ada", Some(77)));

    assert!(printed.contains("ada"));
    assert!(!printed.contains("hash of"));
    assert!(!printed.contains("77, 77"));
}

#[test]
fn a_store_that_knew_users_but_no_gcode_files_keeps_its_users() {
    let home = tempfile::tempdir().unwrap();
    let ada = [("ada".to_owned(), user("ada", Some(1)).signing_key)];

    {
        let store = Store::open(home.path(), Bounds::default()).unwrap();

        store.put_user(&user("ada", Some(1))).unwrap();

        let write = store.database.begin_write().unwrap();

        assert!(write.delete_table(GCODE_FILES).unwrap());

        write
            .open_table(ABOUT)
            .unwrap()
            .insert(SCHEMA_KEY, 2)
            .unwrap();
        write.commit().unwrap();
    }

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(keys_of(&store), ada);
    assert_eq!(store.gcode_stamps().unwrap(), []);
}

fn print_of(file: &str) -> LastPrint {
    LastPrint {
        file: Some(file.to_owned()),
        klipper: Some(KnownProcess {
            id: 812,
            started: 4711,
            boot: "7c9f0c3e".to_owned(),
        }),
        out_of_reach_since: None,
    }
}

#[test]
fn the_last_print_is_there_after_reopening_until_it_is_taken_back() {
    let Bench { store, home } = Bench::new();
    let without_details = LastPrint {
        file: None,
        klipper: None,
        out_of_reach_since: Some(1_706_359_465.5),
    };

    assert_eq!(store.last_print().unwrap(), None);

    store.keep_last_print(Some(&print_of("a.gcode"))).unwrap();
    store.keep_last_print(Some(&print_of("b.gcode"))).unwrap();
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(store.last_print().unwrap(), Some(print_of("b.gcode")));

    store.keep_last_print(Some(&without_details)).unwrap();

    assert_eq!(store.last_print().unwrap(), Some(without_details));

    store.keep_last_print(None).unwrap();

    assert_eq!(store.last_print().unwrap(), None);
}

#[test]
fn a_print_in_a_backup_is_no_print_now() {
    let bench = Bench::new();

    bench
        .store
        .keep_last_print(Some(&print_of("then.gcode")))
        .unwrap();
    bench.store.back_up(&backup("one.db")).unwrap();
    fs::copy(bench.home.path().join(FILE), bench.backup_path("copied.db")).unwrap();
    bench.store.keep_last_print(None).unwrap();

    for name in ["one.db", "copied.db"] {
        bench.store.restore(&backup(name)).unwrap();

        assert_eq!(bench.store.last_print().unwrap(), None, "{name}");
    }
}

#[test]
fn a_store_from_before_the_last_print_was_kept_is_brought_along() {
    let Bench { store, home } = Bench::new();
    let files = [("a.gcode".to_owned(), Some(gcode_file(1)))];

    store.keep_gcode_files(&files).unwrap();

    let write = store.database.begin_write().unwrap();

    assert!(write.delete_table(LAST_PRINT).unwrap());

    write
        .open_table(ABOUT)
        .unwrap()
        .insert(SCHEMA_KEY, 3)
        .unwrap();
    write.commit().unwrap();
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(store.last_print().unwrap(), None);
    assert_eq!(
        store.gcode_files(["a.gcode"]).unwrap(),
        [Some(gcode_file(1))]
    );

    store.keep_last_print(Some(&print_of("a.gcode"))).unwrap();

    assert_eq!(store.last_print().unwrap(), Some(print_of("a.gcode")));
}

fn job(start: f64) -> Job {
    Job {
        file: "parts/hook.gcode".to_owned(),
        user: Some("ada".to_owned()),
        start,
        start_by_klippers_clock: start - 1000.0,
        total_duration: 1.0,
        print_duration: 0.5,
        filament_used: 7.83,
        end: None,
        metadata: Map::from_iter([("slicer".to_owned(), json!("Cura"))]),
        spools: None,
        measured: Vec::new(),
    }
}

fn ended(start: f64) -> Job {
    Job {
        end: Some(JobEnd {
            how: Ending::Completed,
            at: Some(start + 1.0),
        }),
        ..job(start)
    }
}

fn newest(at_most: usize) -> JobQuery {
    JobQuery {
        ended_before: None,
        started_after: None,
        order: JobOrder::NewestFirst,
        skipped: 0,
        at_most,
    }
}

fn ids(found: &[(u64, Job)]) -> Vec<u64> {
    found.iter().map(|(id, _)| *id).collect()
}

#[test]
fn a_job_is_there_after_reopening_and_counts_once_when_it_ends() {
    let Bench { store, home } = Bench::new();

    let id = store.keep_job(None, &job(10.0)).unwrap();

    assert_eq!(store.job_totals().unwrap(), JobTotals::default());

    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(store.job_in_progress().unwrap(), Some((id, job(10.0))));

    for _ in 0..2 {
        assert_eq!(store.keep_job(Some(id), &ended(10.0)).unwrap(), id);
    }

    assert_eq!(store.job(id).unwrap(), Some(ended(10.0)));
    assert_eq!(store.job_in_progress().unwrap(), None);
    assert_eq!(
        store.job_totals().unwrap(),
        JobTotals {
            jobs: 1,
            total_duration: 1.0,
            print_duration: 0.5,
            filament_used: 7.83,
            longest_total_duration: 1.0,
            longest_print_duration: 0.5,
        }
    );
}

#[test]
fn the_newest_jobs_are_listed_without_reading_the_older_ones() {
    let bench = Bench::new();

    for start in 1..=120 {
        bench
            .store
            .keep_job(None, &ended(f64::from(start)))
            .unwrap();
    }

    let write = bench.store.database.begin_write().unwrap();

    write
        .open_table(JOBS)
        .unwrap()
        .insert(20, b"unreadable".as_slice())
        .unwrap();
    write.commit().unwrap();

    let first = bench.store.jobs(&newest(50)).unwrap();
    let second = bench
        .store
        .jobs(&JobQuery {
            skipped: 50,
            ..newest(50)
        })
        .unwrap();

    assert_eq!(ids(&first), (71..=120).rev().collect::<Vec<_>>());
    assert_eq!(ids(&second), (21..=70).rev().collect::<Vec<_>>());
    assert!(matches!(
        bench.store.jobs(&newest(200)),
        Err(StoreError::Value(_))
    ));
}

#[test]
fn jobs_are_found_by_when_they_began_and_ended_and_counted_from_there() {
    let bench = Bench::new();

    for start in 1..=5 {
        bench
            .store
            .keep_job(None, &ended(f64::from(start)))
            .unwrap();
    }

    bench.store.keep_job(None, &job(6.0)).unwrap();

    let found = |query| ids(&bench.store.jobs(&query).unwrap());
    let oldest = JobQuery {
        order: JobOrder::OldestFirst,
        ..newest(usize::MAX)
    };

    assert_eq!(found(oldest), [1, 2, 3, 4, 5, 6]);
    assert_eq!(
        found(JobQuery {
            started_after: Some(4.0),
            ..oldest
        }),
        [5, 6]
    );
    assert_eq!(
        found(JobQuery {
            ended_before: Some(100.0),
            skipped: 1,
            at_most: 2,
            ..oldest
        }),
        [2, 3]
    );
}

#[test]
fn a_deleted_job_stays_in_the_totals_and_its_number_is_not_given_again() {
    let bench = Bench::new();

    for start in 1..=3 {
        bench
            .store
            .keep_job(None, &ended(f64::from(start)))
            .unwrap();
    }

    assert!(bench.store.delete_job(3).unwrap());
    assert!(!bench.store.delete_job(3).unwrap());
    assert_eq!(bench.store.job_totals().unwrap().jobs, 3);
    assert_eq!(bench.store.keep_job(None, &job(4.0)).unwrap(), 4);
    assert_eq!(bench.store.delete_all_jobs().unwrap(), [1, 2, 4]);
    assert_eq!(bench.store.job_in_progress().unwrap(), None);
    assert_eq!(bench.store.jobs(&newest(9)).unwrap(), []);

    assert_eq!(bench.store.keep_job(Some(4), &ended(4.0)).unwrap(), 4);
    assert_eq!(bench.store.reset_totals().unwrap().jobs.jobs, 4);
    assert_eq!(bench.store.job_totals().unwrap(), JobTotals::default());
}

fn ended_of(file: &str, start: f64) -> Job {
    Job {
        file: file.to_owned(),
        ..ended(start)
    }
}

fn newest_of(store: &Store, file: &str) -> Option<u64> {
    store.newest_job_of(file).unwrap().map(|(id, _)| id)
}

#[test]
fn the_newest_job_of_a_file_is_known_and_the_one_before_once_it_is_deleted() {
    let bench = Bench::new();
    let store = &bench.store;

    for (start, file) in [(1.0, "a"), (2.0, "b"), (3.0, "a"), (4.0, "b")] {
        store.keep_job(None, &ended_of(file, start)).unwrap();
    }

    store.back_up(&backup("four.db")).unwrap();

    assert_eq!(
        store.newest_job_of("a").unwrap(),
        Some((3, ended_of("a", 3.0)))
    );
    assert_eq!(store.newest_job_of("c").unwrap(), None);

    store.keep_job(Some(3), &ended_of("a", 3.0)).unwrap();
    store.delete_job(1).unwrap();
    store.delete_job(4).unwrap();

    assert_eq!(
        ["a", "b"].map(|file| newest_of(store, file)),
        [Some(3), Some(2)]
    );

    store.delete_job(3).unwrap();

    assert_eq!(
        ["a", "b"].map(|file| newest_of(store, file)),
        [None, Some(2)]
    );

    store.delete_all_jobs().unwrap();

    assert_eq!(newest_of(store, "b"), None);

    store.restore(&backup("four.db")).unwrap();

    assert_eq!(
        ["a", "b"].map(|file| newest_of(store, file)),
        [Some(3), Some(4)]
    );
}

#[test]
fn a_store_from_before_the_newest_job_of_a_file_was_kept_is_brought_along() {
    let Bench { store, home } = Bench::new();

    for (start, file) in [(1.0, "a"), (2.0, "b"), (3.0, "a")] {
        store.keep_job(None, &ended_of(file, start)).unwrap();
    }

    let write = store.database.begin_write().unwrap();

    write.delete_table(NEWEST_JOB_OF_FILE).unwrap();
    write
        .open_table(ABOUT)
        .unwrap()
        .insert(SCHEMA_KEY, 11)
        .unwrap();
    write.commit().unwrap();
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(
        ["a", "b"].map(|file| newest_of(&store, file)),
        [Some(3), Some(2)]
    );
    assert_eq!(ids(&store.jobs(&newest(9)).unwrap()), [3, 2, 1]);
    assert_eq!(store.job_totals().unwrap().jobs, 3);
}

#[test]
fn a_job_never_takes_the_place_of_another_one() {
    let bench = Bench::new();

    let first = bench.store.keep_job(None, &ended(1.0)).unwrap();
    let second = bench.store.keep_job(Some(first), &ended(2.0)).unwrap();

    assert_ne!(first, second);
    assert_eq!(bench.store.job(first).unwrap(), Some(ended(1.0)));
    assert_eq!(bench.store.job_totals().unwrap().jobs, 2);
}

#[test]
fn a_job_left_in_progress_is_interrupted_when_the_next_begins() {
    let bench = Bench::new();

    let left = bench.store.keep_job(None, &job(1.0)).unwrap();
    let next = bench.store.keep_job(None, &job(2.0)).unwrap();

    let end = bench.store.job(left).unwrap().unwrap().end.unwrap();

    assert_eq!((end.how, end.at), (Ending::Interrupted, None));
    assert_eq!(bench.store.job_in_progress().unwrap().unwrap().0, next);
}

#[test]
fn a_job_in_progress_in_a_backup_is_none_now() {
    let bench = Bench::new();

    let id = bench.store.keep_job(None, &job(1.0)).unwrap();

    bench.store.back_up(&backup("one.db")).unwrap();
    bench.store.keep_job(Some(id), &ended(1.0)).unwrap();
    bench.store.keep_job(None, &ended(2.0)).unwrap();
    bench.store.restore(&backup("one.db")).unwrap();

    let jobs = bench.store.jobs(&newest(9)).unwrap();
    let end = jobs[0].1.end.unwrap();

    assert_eq!(ids(&jobs), [id]);
    assert_eq!((end.how, end.at), (Ending::Interrupted, None));
    assert_eq!(jobs[0].1.metadata, job(1.0).metadata);
    assert_eq!(bench.store.job_in_progress().unwrap(), None);
    assert_eq!(bench.store.job_totals().unwrap().jobs, 1);
}

fn write_as_schema_4(database: &Database) {
    let write = database.begin_write().unwrap();

    write.delete_table(JOBS).unwrap();
    write.delete_table(JOB_DETAILS).unwrap();
    write.delete_table(JOB_TOTALS).unwrap();
    write.delete_table(LAST_JOB).unwrap();
    write
        .open_table(ABOUT)
        .unwrap()
        .insert(SCHEMA_KEY, 4)
        .unwrap();
    write.commit().unwrap();
}

#[test]
fn a_store_from_before_there_was_a_history_is_brought_along() {
    let Bench { store, home } = Bench::new();

    store.keep_last_print(Some(&print_of("a.gcode"))).unwrap();
    write_as_schema_4(&store.database);
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(store.last_print().unwrap(), Some(print_of("a.gcode")));
    assert_eq!(store.jobs(&newest(9)).unwrap(), []);
    assert_eq!(store.job_totals().unwrap(), JobTotals::default());
    assert_eq!(store.keep_job(None, &job(1.0)).unwrap(), 1);
}

#[test]
fn a_backup_from_before_there_was_a_history_leaves_the_present_one() {
    let bench = Bench::new();

    bench.put("a", "x", json!("before")).unwrap();
    bench.store.back_up(&backup("old.db")).unwrap();
    write_as_schema_4(&Database::open(bench.backup_path("old.db")).unwrap());
    bench.put("a", "x", json!("after")).unwrap();
    bench.store.keep_job(None, &ended(1.0)).unwrap();
    bench.store.keep_job(None, &job(2.0)).unwrap();
    bench.store.restore(&backup("old.db")).unwrap();

    assert_eq!(bench.whole("a"), json!({"x": "before"}));
    assert_eq!(ids(&bench.store.jobs(&newest(9)).unwrap()), [2, 1]);
    assert_eq!(bench.store.job_in_progress().unwrap().unwrap().0, 2);
    assert_eq!(bench.store.job_totals().unwrap().jobs, 1);
}

fn queued(id: &str, user: Option<&str>) -> QueuedJob {
    QueuedJob {
        id: id.to_owned(),
        file: format!("parts/{id}.gcode"),
        size: 5,
        modified: 1_706_359_465.494_722_8,
        user: user.map(str::to_owned),
        added: 1_706_359_470.1,
    }
}

#[test]
fn the_job_queue_is_there_after_reopening_in_its_order() {
    let Bench { store, home } = Bench::new();
    let jobs = [
        queued("c", Some("ada")),
        queued("a", None),
        queued("b", Some("bob")),
    ];

    assert_eq!(store.job_queue().unwrap(), []);

    store.keep_job_queue(&jobs[1..]).unwrap();
    store.keep_job_queue(&jobs).unwrap();
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(store.job_queue().unwrap(), jobs);

    store.keep_job_queue(&[]).unwrap();

    assert_eq!(store.job_queue().unwrap(), []);
}

#[test]
fn a_restored_backup_leaves_the_job_queue_as_it_is_and_holds_none() {
    let bench = Bench::new();
    let now = [queued("now", None)];

    bench.store.keep_job_queue(&[queued("then", None)]).unwrap();
    bench.store.back_up(&backup("one.db")).unwrap();
    fs::copy(bench.home.path().join(FILE), bench.backup_path("copied.db")).unwrap();
    bench.store.keep_job_queue(&now).unwrap();

    for name in ["one.db", "copied.db"] {
        bench.store.restore(&backup(name)).unwrap();

        assert_eq!(bench.store.job_queue().unwrap(), now, "{name}");
    }

    let backed_up = Database::open(bench.backup_path("one.db")).unwrap();
    let table = backed_up.begin_read().unwrap().open_table(JOB_QUEUE);

    assert!(table.unwrap().get(()).unwrap().is_none());
}

#[test]
fn a_store_from_before_the_job_queue_was_kept_is_brought_along() {
    let Bench { store, home } = Bench::new();

    store.keep_job(None, &job(1.0)).unwrap();

    let write = store.database.begin_write().unwrap();

    assert!(write.delete_table(JOB_QUEUE).unwrap());

    write
        .open_table(ABOUT)
        .unwrap()
        .insert(SCHEMA_KEY, 5)
        .unwrap();
    write.commit().unwrap();
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(store.job_queue().unwrap(), []);
    assert_eq!(store.job_in_progress().unwrap(), Some((1, job(1.0))));

    store.keep_job_queue(&[queued("a", None)]).unwrap();

    assert_eq!(store.job_queue().unwrap(), [queued("a", None)]);
}

fn stopped(run: &str) -> StoppedKlipper {
    StoppedKlipper {
        unit: "klipper".to_owned(),
        run: run.to_owned(),
        boot: "first boot".to_owned(),
    }
}

#[test]
fn a_klipper_we_stopped_is_there_after_reopening_until_it_is_started() {
    let Bench { store, home } = Bench::new();

    assert_eq!(store.stopped_klipper().unwrap(), None);

    store.keep_stopped_klipper(&stopped("1")).unwrap();
    store.keep_stopped_klipper(&stopped("2")).unwrap();
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(store.stopped_klipper().unwrap(), Some(stopped("2")));

    store.forget_stopped_klipper().unwrap();
    store.forget_stopped_klipper().unwrap();

    assert_eq!(store.stopped_klipper().unwrap(), None);
}

#[test]
fn a_restored_backup_neither_brings_a_stopped_klipper_nor_forgets_one() {
    let bench = Bench::new();

    bench.store.keep_stopped_klipper(&stopped("then")).unwrap();
    bench.store.back_up(&backup("one.db")).unwrap();
    bench.store.keep_stopped_klipper(&stopped("now")).unwrap();
    bench.store.restore(&backup("one.db")).unwrap();

    assert_eq!(bench.store.stopped_klipper().unwrap(), Some(stopped("now")));

    bench.store.forget_stopped_klipper().unwrap();
    bench.store.restore(&backup("one.db")).unwrap();

    assert_eq!(bench.store.stopped_klipper().unwrap(), None);
}

#[test]
fn a_store_from_before_a_stopped_klipper_was_kept_is_brought_along() {
    let Bench { store, home } = Bench::new();

    store.keep_job_queue(&[queued("a", None)]).unwrap();

    let write = store.database.begin_write().unwrap();

    assert!(write.delete_table(STOPPED_KLIPPER).unwrap());

    write
        .open_table(ABOUT)
        .unwrap()
        .insert(SCHEMA_KEY, 6)
        .unwrap();
    write.commit().unwrap();
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(store.stopped_klipper().unwrap(), None);
    assert_eq!(store.job_queue().unwrap(), [queued("a", None)]);

    store.keep_stopped_klipper(&stopped("1")).unwrap();

    assert_eq!(store.stopped_klipper().unwrap(), Some(stopped("1")));
}

fn checked(printer: u128) -> GcodeCheck {
    GcodeCheck {
        checker: 1,
        printer,
        json: br#"{"findings":[]}"#.to_vec(),
    }
}

#[test]
fn a_check_goes_along_with_its_file_and_is_gone_with_it() {
    let bench = Bench::new();
    let store = &bench.store;

    let keep = |changes: &[(&str, Option<u128>)]| {
        let changes: Vec<_> = changes
            .iter()
            .map(|(path, uuid)| ((*path).to_owned(), uuid.map(gcode_file)))
            .collect();

        store.keep_gcode_files(&changes).unwrap();
    };
    let check = |file| store.gcode_check(file).unwrap();

    keep(&[
        ("moved", Some(1)),
        ("replaced", Some(2)),
        ("deleted", Some(3)),
    ]);

    for file in 1..=3 {
        store.keep_gcode_check(file, &checked(7)).unwrap();
    }

    keep(&[("moved", None), ("parts/moved", Some(1))]);
    keep(&[("replaced", Some(4))]);
    keep(&[("deleted", None)]);

    assert_eq!(check(1), Some(checked(7)));
    assert_eq!([check(2), check(3), check(4)], [None, None, None]);

    store.keep_gcode_check(1, &checked(8)).unwrap();
    keep(&[("parts/moved", Some(1))]);

    assert_eq!(check(1), Some(checked(8)));
}

#[test]
fn checks_go_into_backups_with_the_files_they_are_about() {
    let bench = Bench::new();
    let kept = |uuid| [("a.gcode".to_owned(), Some(gcode_file(uuid)))];

    bench.store.keep_gcode_files(&kept(1)).unwrap();
    bench.store.keep_gcode_check(1, &checked(7)).unwrap();
    bench.store.back_up(&backup("one.db")).unwrap();
    bench.store.keep_gcode_files(&kept(2)).unwrap();
    bench.store.keep_gcode_check(2, &checked(7)).unwrap();
    bench.store.restore(&backup("one.db")).unwrap();

    assert_eq!(bench.store.gcode_check(1).unwrap(), Some(checked(7)));
    assert_eq!(bench.store.gcode_check(2).unwrap(), None);
}

#[test]
fn a_store_from_before_files_were_checked_is_brought_along() {
    let Bench { store, home } = Bench::new();
    let files = [("a.gcode".to_owned(), Some(gcode_file(1)))];

    store.keep_gcode_files(&files).unwrap();

    let write = store.database.begin_write().unwrap();

    assert!(write.delete_table(GCODE_CHECKS).unwrap());

    write
        .open_table(ABOUT)
        .unwrap()
        .insert(SCHEMA_KEY, 7)
        .unwrap();
    write.commit().unwrap();
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(
        store.gcode_files(["a.gcode"]).unwrap(),
        [Some(gcode_file(1))]
    );
    assert_eq!(store.gcode_check(1).unwrap(), None);

    store.keep_gcode_check(1, &checked(7)).unwrap();

    assert_eq!(store.gcode_check(1).unwrap(), Some(checked(7)));
}

fn used_from(spool: i64) -> SpoolUse {
    SpoolUse {
        active: Some(spool),
        owed: vec![OwedLength {
            spool,
            length: 12.5,
        }],
        followed: Some(FollowedExtruders {
            spool: Some(spool),
            furthest: [("extruder".to_owned(), 840.25)].into(),
            print: Some(FollowedPrint {
                file: "parts/hook.gcode".to_owned(),
                start_by_klippers_clock: 100.5,
                total_duration: 60.0,
            }),
        }),
        sent: Some(SentLength {
            spool,
            used_before: 3.0,
            at_most: Some(12.5),
        }),
    }
}

#[test]
fn a_restored_backup_leaves_what_spools_are_owed_as_it_is_and_holds_none() {
    let bench = Bench::new();

    bench.store.keep_spool_use(&used_from(1)).unwrap();
    bench.store.back_up(&backup("one.db")).unwrap();
    fs::copy(bench.home.path().join(FILE), bench.backup_path("copied.db")).unwrap();
    bench.store.keep_spool_use(&used_from(2)).unwrap();

    for name in ["one.db", "copied.db"] {
        bench.store.restore(&backup(name)).unwrap();

        assert_eq!(bench.store.spool_use().unwrap(), used_from(2), "{name}");
    }

    let backed_up = Database::open(bench.backup_path("one.db")).unwrap();
    let table = backed_up.begin_read().unwrap().open_table(SPOOL_USE);

    assert!(table.unwrap().get(()).unwrap().is_none());
}

#[test]
fn a_store_from_before_spools_were_followed_is_brought_along() {
    let Bench { store, home } = Bench::new();
    let printed = Job {
        spools: Some(vec![3]),
        ..ended(2.0)
    };

    store.keep_job(None, &ended(1.0)).unwrap();

    let write = store.database.begin_write().unwrap();

    assert!(write.delete_table(SPOOL_USE).unwrap());

    write
        .open_table(JOB_DETAILS)
        .unwrap()
        .insert(1, br#"{"metadata":{"slicer":"Cura"}}"#.as_slice())
        .unwrap();
    write
        .open_table(ABOUT)
        .unwrap()
        .insert(SCHEMA_KEY, 8)
        .unwrap();
    write.commit().unwrap();
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(store.spool_use().unwrap(), SpoolUse::default());
    assert_eq!(store.job(1).unwrap(), Some(ended(1.0)));

    store.keep_spool_use(&used_from(3)).unwrap();
    store.keep_job(None, &printed).unwrap();

    assert_eq!(store.spool_use().unwrap(), used_from(3));
    assert_eq!(store.job(2).unwrap(), Some(printed));
}

fn used(energy: f64, warmest: f64) -> Vec<Measured> {
    let measured = |name: &str, value: f64, tally: Tally| Measured {
        provider: "sensor plug".to_owned(),
        name: name.to_owned(),
        description: format!("{name} tracker"),
        units: None,
        value: json!(value),
        tally: Some(Tally {
            value: Some(value),
            ..tally
        }),
    };

    vec![
        measured(
            "energy",
            energy,
            Tally {
                reports_total: true,
                reports_maximum: true,
                ..Tally::default()
            },
        ),
        measured(
            "warmest",
            warmest,
            Tally {
                reports_maximum: true,
                ..Tally::default()
            },
        ),
        measured("untold", 1.0, Tally::default()),
    ]
}

fn measured_total(field: &str, maximum: Option<f64>, total: Option<f64>) -> MeasuredTotal {
    MeasuredTotal {
        provider: "sensor plug".to_owned(),
        field: field.to_owned(),
        maximum,
        total,
    }
}

#[test]
fn a_store_from_before_sensors_were_in_the_history_is_brought_along() {
    let Bench { store, home } = Bench::new();

    store.keep_job(None, &ended(1.0)).unwrap();

    let write = store.database.begin_write().unwrap();

    write
        .open_table(JOB_DETAILS)
        .unwrap()
        .insert(
            1,
            br#"{"metadata":{"slicer":"Cura"},"spools":[3]}"#.as_slice(),
        )
        .unwrap();
    write
        .open_table(JOB_TOTALS)
        .unwrap()
        .insert(
            (),
            br#"{"jobs":7,"total_duration":70.5,"print_duration":60.25,"filament_used":9.0,"longest_total_duration":20.0,"longest_print_duration":18.0}"#
                .as_slice(),
        )
        .unwrap();
    write.commit().unwrap();
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();
    let before = store.totals().unwrap();

    assert_eq!(store.job(1).unwrap().unwrap().spools, Some(vec![3]));
    assert_eq!(store.job(1).unwrap().unwrap().measured, []);
    assert_eq!((before.jobs.jobs, before.measured), (7, Vec::new()));

    let printed = Job {
        measured: used(0.5, 41.0),
        ..ended(2.0)
    };

    store.keep_job(None, &printed).unwrap();

    let after = store.totals().unwrap();

    assert_eq!((after.jobs.jobs, after.jobs.total_duration), (8, 71.5));
    assert_eq!(
        after.measured,
        [
            measured_total("energy", Some(0.5), Some(0.5)),
            measured_total("warmest", Some(41.0), None),
        ]
    );
}

#[test]
fn what_a_job_measured_goes_on_after_reopening_and_counts_once_when_it_ends() {
    let Bench { store, home } = Bench::new();
    let going_on = Job {
        measured: used(0.5, 41.0),
        ..job(1.0)
    };

    let id = store.keep_job(None, &going_on).unwrap();

    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(store.job_in_progress().unwrap(), Some((id, going_on)));

    let over = Job {
        measured: used(2.0, 39.0),
        ..ended(1.0)
    };

    for _ in 0..2 {
        store.keep_job(Some(id), &over).unwrap();
    }

    store
        .keep_job(
            None,
            &Job {
                measured: used(1.0, 44.0),
                ..ended(2.0)
            },
        )
        .unwrap();

    let kept = store.job(id).unwrap().unwrap().measured;
    let totals = store.totals().unwrap().measured;

    assert_eq!(kept[0].value, json!(2.0));
    assert!(kept.iter().all(|measured| measured.tally.is_none()));
    assert_eq!(
        totals,
        [
            measured_total("energy", Some(2.0), Some(3.0)),
            measured_total("warmest", Some(44.0), None),
        ]
    );
    assert_eq!(store.reset_totals().unwrap().measured, totals);
    assert_eq!(store.totals().unwrap(), Totals::default());
}

#[test]
fn a_total_outlasts_a_job_without_a_value_and_goes_with_its_field() {
    let store = Bench::new().store;
    let mut silent = used(9.0, 9.0);

    for measured in &mut silent {
        measured.tally.as_mut().unwrap().value = None;
    }

    for (start, measured) in [(1.0, used(0.5, 41.0)), (2.0, silent)] {
        let job = Job {
            measured,
            ..ended(start)
        };

        store.keep_job(None, &job).unwrap();
    }

    assert_eq!(
        store.totals().unwrap().measured,
        [
            measured_total("energy", Some(0.5), Some(0.5)),
            measured_total("warmest", Some(41.0), None),
        ]
    );

    store.keep_job(None, &ended(3.0)).unwrap();

    assert_eq!(store.totals().unwrap().measured, []);
}

#[test]
fn a_store_from_before_printer_proofs_keeps_its_data_and_starts_without_a_seed() {
    let Bench { store, home } = Bench::new();

    store.put_api_key("kept").unwrap();

    let write = store.database.begin_write().unwrap();

    assert!(write.delete_table(PRINTER_SEED).unwrap());

    write
        .open_table(ABOUT)
        .unwrap()
        .insert(SCHEMA_KEY, 12)
        .unwrap();
    write.commit().unwrap();
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(store.api_key().unwrap().as_deref(), Some("kept"));
    assert!(store.printer_seed().unwrap().is_none());
}

#[test]
fn a_backup_has_no_printer_seed_and_even_a_whole_file_cannot_replace_it_on_restore() {
    let mut bench = Bench::new();

    bench.store.put_printer_seed(&PrinterSeed([1; 32])).unwrap();
    bench.store.back_up(&backup("one.db")).unwrap();
    fs::copy(bench.home.path().join(FILE), bench.backup_path("copy.db")).unwrap();
    bench.store.put_printer_seed(&PrinterSeed([2; 32])).unwrap();

    for name in ["one.db", "copy.db"] {
        bench.store.restore(&backup(name)).unwrap();

        assert!(
            matches!(bench.store.printer_seed().unwrap(), Some(PrinterSeed(seed)) if seed == [2; 32])
        );
    }

    let database = Database::open(bench.backup_path("one.db")).unwrap();
    let table = database
        .begin_read()
        .unwrap()
        .open_table(PRINTER_SEED)
        .unwrap();

    assert!(table.get(()).unwrap().is_none());
}

#[test]
fn a_store_from_before_there_were_lights_is_brought_along() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(home.path(), Bounds::default()).unwrap();

    store.put_api_key("kept").unwrap();
    store.keep_lights(&json!({"strips": {}})).unwrap();

    let write = store.database.begin_write().unwrap();

    assert!(write.delete_table(LIGHTS).unwrap());

    write
        .open_table(ABOUT)
        .unwrap()
        .insert(SCHEMA_KEY, 13)
        .unwrap();
    write.commit().unwrap();
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(store.api_key().unwrap().as_deref(), Some("kept"));
    assert_eq!(store.lights().unwrap(), None);

    let lights = json!({"strips": {"wled case": {"is_used": true}}});

    store.keep_lights(&lights).unwrap();
    drop(store);

    let store = Store::open(home.path(), Bounds::default()).unwrap();

    assert_eq!(store.lights().unwrap(), Some(lights));
}

#[test]
fn a_backup_brings_the_lights_back_as_they_were() {
    let bench = Bench::new();
    let (before, after) = (json!({"off": 1}), json!({"off": 2}));

    bench.store.keep_lights(&before).unwrap();
    bench.store.back_up(&backup("one.db")).unwrap();
    bench.store.keep_lights(&after).unwrap();
    bench.store.restore(&backup("one.db")).unwrap();

    assert_eq!(bench.store.lights().unwrap(), Some(before));
}
