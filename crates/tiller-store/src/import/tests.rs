use std::path::Path;

use redb::ReadableDatabase as _;
use serde_json::{Map, json};
use tempfile::TempDir;

use super::*;
use crate::{
    BackupName, Bounds, Ending, GcodeFile, GcodeStamp, JobEnd, JobOrder, JobQuery, Measured, Tally,
    schema::{ABOUT, SCHEMA, SCHEMA_KEY},
};

struct Bench {
    store: Store,
    home: TempDir,
}

impl Bench {
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let store = Store::open(home.path(), Bounds::default()).unwrap();

        Self { store, home }
    }

    fn import(&self, brought: &Brought) -> WhatCame {
        self.store
            .import(brought, |record| {
                let last = str::from_utf8(&record.file.json).ok()?.parse().ok()?;
                let renumbered = record.new_numbers.get(&last).copied();
                let brought = record.newest_job_if_brought.as_ref().map(|(id, _)| *id);

                brought
                    .or(renumbered)
                    .map(|new| new.to_string().into_bytes())
            })
            .unwrap()
    }

    fn bring_history(&self, jobs: Vec<Job>, totals: JobTotals) -> ImportedHistory {
        self.import(&Brought {
            items: Vec::new(),
            history: Some(HistoryBrought { jobs, totals }),
            when_different: WhenDifferent::KeepOurs,
        })
        .history
    }

    fn bring_item(&self, value: &Value) -> Fate {
        self.bring_item_when(value, WhenDifferent::KeepOurs)
    }

    fn bring_item_when(&self, value: &Value, when_different: WhenDifferent) -> Fate {
        self.import(&Brought {
            items: vec![item(value)],
            history: None,
            when_different,
        })
        .items
        .remove(0)
    }

    fn change_here(&self, value: &Value) {
        self.store
            .insert(&item(value).namespace, &item(value).key, value)
            .unwrap();
    }

    fn value(&self) -> Option<Value> {
        let BroughtItem { namespace, key, .. } = item(&json!(null));

        self.store.get(&namespace, &key).ok()
    }

    fn starts(&self) -> Vec<(u64, f64)> {
        let everything = JobQuery {
            ended_before: None,
            started_after: None,
            order: JobOrder::OldestFirst,
            skipped: 0,
            at_most: 1000,
        };

        self.store
            .jobs(&everything)
            .unwrap()
            .into_iter()
            .map(|(id, job)| (id, job.start))
            .collect()
    }
}

fn item(value: &Value) -> BroughtItem {
    BroughtItem {
        namespace: Namespace::parse("mainsail").unwrap(),
        key: KeyPath::dotted("general.printername").unwrap(),
        value: value.clone(),
    }
}

fn job(start: f64) -> Job {
    Job {
        file: "hook.gcode".to_owned(),
        user: None,
        start,
        start_by_klippers_clock: 0.0,
        total_duration: 10.0,
        print_duration: 8.0,
        filament_used: 3.0,
        end: Some(JobEnd {
            how: Ending::Completed,
            at: Some(start + 10.0),
        }),
        metadata: Map::from_iter([("size".to_owned(), json!(start))]),
        spools: Some(vec![2]),
        measured: Vec::new(),
    }
}

fn totals_of(jobs: &[Job]) -> JobTotals {
    jobs.iter().fold(JobTotals::default(), JobTotals::with)
}

fn gcode_file(last_job: u64) -> GcodeFile {
    GcodeFile {
        stamp: GcodeStamp {
            reader: 1,
            size: 2,
            modified: 3.0,
        },
        uuid: u128::from(last_job),
        json: last_job.to_string().into_bytes(),
    }
}

#[test]
fn what_is_brought_twice_is_there_once() {
    let bench = Bench::new();
    let jobs = vec![job(100.0), job(200.0)];
    let totals = JobTotals {
        jobs: 9,
        ..totals_of(&jobs)
    };

    let first = bench.bring_history(jobs.clone(), totals);
    let listed = bench.starts();
    let second = bench.bring_history(jobs.clone(), totals);

    assert_eq!((first.new, first.already_there), (2, 0));
    assert_eq!((second.new, second.already_there), (0, 2));
    assert_eq!(listed, [(1, 100.0), (2, 200.0)]);
    assert_eq!(bench.starts(), listed);
    assert_eq!(bench.store.job(1).unwrap(), Some(jobs[0].clone()));
    assert_eq!(bench.store.job_totals().unwrap(), totals);

    assert!(matches!(bench.bring_item(&json!("Voron")), Fate::New));
    assert!(matches!(
        bench.bring_item(&json!("Voron")),
        Fate::AlreadyThere
    ));
    assert_eq!(bench.value(), Some(json!("Voron")));
}

#[test]
fn older_jobs_come_before_ours_and_no_number_is_given_twice() {
    let bench = Bench::new();
    let files = [2, 3].map(|last| (format!("{last}.gcode"), Some(gcode_file(last))));
    let unfinished = Job {
        end: None,
        file: "other.gcode".to_owned(),
        ..job(500.0)
    };

    for start in [100.0, 300.0] {
        bench.store.keep_job(None, &job(start)).unwrap();
    }

    bench.store.keep_job(None, &unfinished).unwrap();
    bench.store.keep_gcode_files(&files).unwrap();

    let came = bench.bring_history(vec![job(50.0), job(200.0)], JobTotals::default());

    assert_eq!(came.new, 2);
    assert_eq!(
        bench.starts(),
        [(4, 50.0), (5, 100.0), (6, 200.0), (7, 300.0), (8, 500.0)]
    );
    assert_eq!(bench.store.job(7).unwrap(), Some(job(300.0)));
    assert_eq!(
        bench.store.job_in_progress().unwrap(),
        Some((8, unfinished))
    );
    assert_eq!(
        bench.store.gcode_files(["2.gcode", "3.gcode"]).unwrap(),
        [
            Some(GcodeFile {
                json: b"7".to_vec(),
                ..gcode_file(2)
            }),
            Some(GcodeFile {
                json: b"8".to_vec(),
                ..gcode_file(3)
            })
        ]
    );
    assert_eq!(bench.store.keep_job(None, &job(900.0)).unwrap(), 9);
}

#[test]
fn a_file_whose_print_was_brought_is_shown_with_it_and_no_other_file() {
    let bench = Bench::new();
    let files = ["hook.gcode", "other.gcode"].map(|name| (name.to_owned(), Some(gcode_file(0))));

    bench.store.keep_gcode_files(&files).unwrap();
    bench.bring_history(vec![job(50.0), job(200.0)], JobTotals::default());

    let newest = bench.store.newest_job_of("hook.gcode").unwrap();
    let kept = bench
        .store
        .gcode_files(["hook.gcode", "other.gcode"])
        .unwrap()
        .into_iter()
        .map(|file| file.unwrap().json)
        .collect::<Vec<_>>();

    assert_eq!(newest, Some((2, job(200.0))));
    assert_eq!(kept, [b"2", b"0"]);
}

#[test]
fn later_jobs_leave_the_numbers_of_ours_alone() {
    let bench = Bench::new();

    bench.store.keep_job(None, &job(100.0)).unwrap();
    bench.bring_history(vec![job(200.0)], JobTotals::default());

    assert_eq!(bench.starts(), [(1, 100.0), (2, 200.0)]);
}

#[test]
fn a_print_that_both_recorded_is_neither_doubled_nor_counted_twice() {
    let bench = Bench::new();
    let theirs = [job(50.0), job(100.7), job(1000.0)];
    let restarted_late = Job {
        total_duration: 4.0,
        ..job(1006.0)
    };

    bench.store.keep_job(None, &job(100.0)).unwrap();
    bench.store.keep_job(None, &restarted_late).unwrap();

    let first = bench.bring_history(theirs.to_vec(), totals_of(&theirs));
    let again = bench.bring_history(theirs.to_vec(), totals_of(&theirs));

    assert_eq!((first.new, first.recorded_by_both), (1, 2));
    assert_eq!((again.new, again.recorded_by_both), (0, 0));
    assert_eq!(bench.starts().len(), 3);
    assert_eq!(bench.store.job_totals().unwrap().jobs, 3);
}

#[test]
fn what_was_deleted_here_is_brought_back_only_when_asked_for() {
    let bench = Bench::new();
    let jobs = vec![job(100.0), job(200.0)];

    bench.bring_history(jobs.clone(), totals_of(&jobs));
    bench.bring_item(&json!("Voron"));
    bench.store.delete_job(1).unwrap();
    bench
        .store
        .remove(&item(&json!(null)).namespace, &item(&json!(null)).key)
        .unwrap();

    let came = bench.bring_history(jobs.clone(), totals_of(&jobs));

    assert_eq!((came.new, came.not_here_any_more), (0, 1));
    assert_eq!(bench.starts(), [(2, 200.0)]);
    assert!(matches!(
        bench.bring_item(&json!("Voron")),
        Fate::DeletedHere
    ));
    assert_eq!(bench.value(), None);

    let came = bench.import(&Brought {
        items: vec![item(&json!("Voron"))],
        history: Some(HistoryBrought {
            jobs: jobs.clone(),
            totals: totals_of(&jobs),
        }),
        when_different: WhenDifferent::TakeTheirs,
    });

    assert_eq!(came.history.new, 1);
    assert_eq!(bench.value(), Some(json!("Voron")));
    assert_eq!(bench.store.job_totals().unwrap(), totals_of(&jobs));
}

#[test]
fn totals_grow_by_what_was_added_since_also_after_a_reset_on_either_side() {
    let bench = Bench::new();
    let jobs = [job(100.0), job(200.0), job(300.0), job(400.0)];

    bench.bring_history(jobs[..2].to_vec(), totals_of(&jobs[..2]));
    bench.store.reset_totals().unwrap();
    bench.bring_history(jobs[..3].to_vec(), totals_of(&jobs[..3]));

    assert_eq!(bench.store.job_totals().unwrap().jobs, 1);

    bench.bring_history(jobs.to_vec(), totals_of(&jobs[3..]));

    assert_eq!(bench.store.job_totals().unwrap().jobs, 2);
}

#[test]
fn what_was_changed_here_stays_and_what_changed_only_there_comes() {
    let bench = Bench::new();

    bench.bring_item(&json!({"a": 1, "b": 2}));

    assert!(matches!(
        bench.bring_item(&json!({"b": 3, "a": 1})),
        Fate::Updated
    ));

    bench.change_here(&json!("mine"));

    assert!(matches!(bench.bring_item(&json!("theirs")), Fate::KeptOurs));
    assert_eq!(bench.value(), Some(json!("mine")));
    assert!(matches!(
        bench.bring_item_when(&json!("theirs"), WhenDifferent::TakeTheirs),
        Fate::ReplacedOurs
    ));
    assert_eq!(bench.value(), Some(json!("theirs")));
}

#[test]
fn what_does_not_fit_is_told_and_the_rest_comes() {
    let bench = Bench::new();
    let too_deep = (0..200).fold(json!(1), |inner, _| json!([inner]));

    let came = bench.import(&Brought {
        items: vec![item(&too_deep), item(&json!("Voron"))],
        history: None,
        when_different: WhenDifferent::KeepOurs,
    });

    assert!(matches!(
        came.items[..],
        [Fate::Refused(StoreError::TooDeep { .. }), Fate::New]
    ));
    assert_eq!(bench.value(), Some(json!("Voron")));
}

#[test]
fn a_job_that_is_not_over_is_left_for_the_next_time() {
    let bench = Bench::new();
    let still_on = Job {
        end: None,
        ..job(100.0)
    };

    let first = bench.bring_history(vec![still_on], JobTotals::default());
    let second = bench.bring_history(vec![job(100.0)], JobTotals::default());

    assert_eq!((first.new, first.not_over_yet), (0, 1));
    assert_eq!(second.new, 1);
}

#[test]
fn a_restored_backup_knows_what_had_been_brought_when_it_was_made() {
    let bench = Bench::new();
    let before = BackupName::parse("before.db").unwrap();
    let after = BackupName::parse("after.db").unwrap();
    let jobs = vec![job(100.0)];

    bench.store.back_up(&before).unwrap();
    bench.bring_history(jobs.clone(), totals_of(&jobs));
    bench.store.back_up(&after).unwrap();
    bench.store.restore(&before).unwrap();

    assert_eq!(bench.bring_history(jobs.clone(), totals_of(&jobs)).new, 1);
    assert_eq!(bench.store.job_totals().unwrap().jobs, 1);

    bench.store.restore(&after).unwrap();

    assert_eq!(bench.bring_history(jobs.clone(), totals_of(&jobs)).new, 0);
    assert_eq!(bench.store.job_totals().unwrap().jobs, 1);
}

fn take_back_to_schema_9(folder: &Path) {
    let database = redb::Database::create(folder.join("tiller.redb")).unwrap();
    let write = database.begin_write().unwrap();

    for is_gone in [
        write.delete_table(IMPORTED_ITEMS),
        write.delete_table(IMPORTED_JOBS),
        write.delete_table(IMPORTED_TOTALS),
    ] {
        assert!(is_gone.unwrap());
    }

    write
        .open_table(ABOUT)
        .unwrap()
        .insert(SCHEMA_KEY, 9)
        .unwrap();
    write.commit().unwrap();
}

#[test]
fn a_store_from_before_anything_could_be_brought_is_taken_along() {
    let Bench { store, home } = Bench::new();

    store.keep_job(None, &job(100.0)).unwrap();
    drop(store);
    take_back_to_schema_9(home.path());

    let store = Store::open(home.path(), Bounds::default()).unwrap();
    let bench = Bench { store, home };

    let schema = bench
        .store
        .database
        .begin_read()
        .unwrap()
        .open_table(ABOUT)
        .unwrap()
        .get(SCHEMA_KEY)
        .unwrap()
        .map(|schema| schema.value());

    assert_eq!(schema, Some(SCHEMA));
    assert_eq!(bench.starts(), [(1, 100.0)]);
    assert_eq!(
        bench
            .bring_history(vec![job(50.0)], JobTotals::default())
            .new,
        1
    );
    assert_eq!(bench.starts(), [(2, 50.0), (3, 100.0)]);
}

#[test]
fn a_store_in_use_is_told_apart_from_one_that_is_damaged() {
    let bench = Bench::new();

    let refused = Store::open(bench.home.path(), Bounds::default()).unwrap_err();

    assert!(refused.is_open_elsewhere());
    assert_eq!(bench.value(), None);
}

#[test]
fn what_sensors_measured_comes_with_a_job_and_the_totals_of_ours_stay() {
    let bench = Bench::new();
    let energy = Measured {
        provider: "sensor plug".to_owned(),
        name: "energy".to_owned(),
        description: "energy tracker".to_owned(),
        units: Some("kWh".to_owned()),
        value: json!([1, "two"]),
        tally: None,
    };
    let ours = Job {
        measured: vec![Measured {
            tally: Some(Tally {
                value: Some(0.5),
                reports_total: true,
                ..Tally::default()
            }),
            ..energy.clone()
        }],
        ..job(500.0)
    };
    let theirs = vec![Job {
        measured: vec![energy.clone()],
        ..job(100.0)
    }];

    bench.store.keep_job(None, &ours).unwrap();

    let totals = bench.store.totals().unwrap();

    bench.bring_history(theirs.clone(), totals_of(&theirs));

    let brought = bench.store.job(2).unwrap().unwrap();
    let after = bench.store.totals().unwrap();

    assert_eq!(brought.measured, [energy]);
    assert_eq!(after.jobs.jobs, 2);
    assert_eq!(after.measured, totals.measured);
    assert_eq!(after.measured[0].total, Some(0.5));
}
