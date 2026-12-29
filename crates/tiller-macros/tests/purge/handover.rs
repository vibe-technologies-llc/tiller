use std::{collections::BTreeMap, fs, time::Duration};

use serde_json::{Map, Value, json};
use tempfile::TempDir;
use tiller_config::{PurgeSection, PurgeStyle};
use tiller_klippy::Klippy;
use tiller_macros::{Area, MeasuredFile, PURGE, PURGE_OBJECT, handover};
use tiller_protocol::KlippyState;
use tiller_sim::{Arrival, Simulator};
use tokio::time::timeout;

use crate::{
    bed_mesh::MeshSection,
    klipper::Motion,
    printer::{Call, Printer, Rect},
    render::{render, render_mesh},
    soundness::ROUNDING,
};

const PATIENCE: Duration = Duration::from_secs(8);
const NAME: &str = "plates/benchy.gcode";

struct Klipper {
    simulator: Simulator,
    klippy: Klippy,
    folder: TempDir,
}

impl Klipper {
    async fn with_the_macros() -> Self {
        Self::with(PURGE.contents).await
    }

    async fn with(macros: &str) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let socket = folder.path().join("klippy.sock");
        let gcodes = folder.path().join("gcodes");

        let simulator = Simulator::start(&socket, gcodes, Arrival::Ready).unwrap();

        simulator.include(macros).unwrap();
        simulator.come_back(Arrival::Ready).unwrap();

        let klippy = Klippy::start(socket);
        let mut snapshots = klippy.watch();

        timeout(
            PATIENCE,
            snapshots.wait_for(|snapshot| snapshot.state == KlippyState::Ready),
        )
        .await
        .unwrap()
        .unwrap();

        Self {
            simulator,
            klippy,
            folder,
        }
    }

    async fn run(&self, script: &str) {
        let params = Map::from_iter([("script".to_owned(), json!(script))]);

        self.klippy.call("gcode/script", &params).await.unwrap();
    }

    fn variables(&self) -> BTreeMap<String, Value> {
        let status = self.simulator.status();

        serde_json::from_value(status.raw(PURGE_OBJECT).unwrap().clone()).unwrap()
    }

    fn call(&self) -> Call {
        Call {
            variables: self.variables(),
            ..Call::default()
        }
    }

    async fn print(&self, name: &str) -> Printer {
        let path = self.folder.path().join("gcodes").join(name);
        let quoted = name.replace('\\', "\\\\").replace('"', "\\\"");

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "G4 P100000\n").unwrap();
        self.run(&format!("SDCARD_PRINT_FILE FILENAME=\"{quoted}\""))
            .await;

        let status = self.simulator.status();
        let mut printer = Printer::cartesian(235.0, 235.0);

        printer.filename = status.raw("print_stats").unwrap()["filename"]
            .as_str()
            .map(str::to_owned);
        printer.file_size = status.raw("virtual_sdcard").unwrap()["file_size"]
            .as_u64()
            .unwrap();
        printer
    }
}

fn measured(name: &str, part: Rect) -> MeasuredFile {
    MeasuredFile {
        name: name.to_owned(),
        size: 11,
        bounds: area(part),
        bounds_without_tower: None,
    }
}

fn area(part: Rect) -> Area {
    Area {
        minimum: part.minimum,
        maximum: part.maximum,
    }
}

fn measured_beside_a_tower() -> MeasuredFile {
    MeasuredFile {
        bounds_without_tower: Some(area(part())),
        ..measured(NAME, part_and_tower())
    }
}

fn part() -> Rect {
    Rect::new([80.0, 80.25], [120.0, 121.0])
}

fn part_and_tower() -> Rect {
    part().grown([0.0, 40.0, 60.0, 0.0])
}

fn with_a_mesh(mut printer: Printer) -> Printer {
    printer.mesh = Some(MeshSection::rectangular([15.0; 2], [220.0; 2], [9, 7]));
    printer
}

fn copy_from_before_towers() -> String {
    PURGE
        .contents
        .split_inclusive('\n')
        .filter(|line| !(line.starts_with("variable_") && line.contains("_without_tower")))
        .collect()
}

#[tokio::test]
async fn what_is_handed_over_puts_the_purge_beside_an_unlabelled_part() {
    let klipper = Klipper::with_the_macros().await;
    let settings = PurgeSection {
        margin_mm: 17.5,
        ..PurgeSection::default()
    };

    klipper
        .run(&handover(&settings, Some(&measured(NAME, part())), |_| {
            true
        }))
        .await;

    let printer = klipper.print(NAME).await;
    let rendered = render(&printer, &klipper.call());

    let area = Motion::run(&printer, &rendered.gcode)
        .unwrap()
        .deposit_area();

    assert!(rendered.says("in front of the part"), "{rendered:?}");
    assert!((17.49..18.0).contains(&area.gap_to(&part())), "{area:?}");
    assert!(area.minimum[0] < part().maximum[0] && area.maximum[0] > part().minimum[0]);
}

#[tokio::test]
async fn a_file_arrives_under_the_name_klipper_gives_it_whatever_that_is() {
    let klipper = Klipper::with_the_macros().await;
    let names = [
        "with spaces.gcode",
        "it's \"quoted\".gcode",
        "\"; M112 ;\".gcode",
        "a\" VARIABLE=\"style.gcode",
        "# half * price *99.gcode",
        "back\\slash \\x41 \\.gcode",
        "{x} %s $(reboot).gcode",
        "Żółć 部品 😀.gcode",
        " leading.gcode",
    ];

    for name in names {
        let script = handover(
            &PurgeSection::default(),
            Some(&measured(name, part())),
            |_| true,
        );

        assert!(script.is_ascii());
        assert!(!script.contains(['#', ';', '*']), "{script}");

        klipper.run("SDCARD_RESET_FILE").await;
        klipper.run(&script).await;

        assert_eq!(klipper.variables()["bounds_file"], name);
        assert_eq!(klipper.variables()["style"], "line");

        let printer = klipper.print(name).await;

        assert!(
            render(&printer, &klipper.call()).says("in front of the part"),
            "{name}"
        );

        klipper.run("CANCEL_PRINT").await;
        klipper.simulator.advance(Duration::from_secs(200)).unwrap();
    }
}

#[tokio::test]
async fn a_file_without_bounds_leaves_none_of_the_one_before() {
    let klipper = Klipper::with_the_macros().await;
    let settings = PurgeSection {
        style: PurgeStyle::Blob,
        ..PurgeSection::default()
    };
    let nowhere = Area {
        maximum: [f64::NAN, 9.0],
        ..area(part())
    };
    let broken = MeasuredFile {
        bounds: nowhere,
        ..measured(NAME, part())
    };
    let broken_beside_a_tower = MeasuredFile {
        bounds_without_tower: Some(nowhere),
        ..measured(NAME, part())
    };

    for next in [None, Some(&broken), Some(&broken_beside_a_tower)] {
        klipper
            .run(&handover(&settings, Some(&measured(NAME, part())), |_| {
                true
            }))
            .await;
        klipper.run(&handover(&settings, next, |_| true)).await;

        assert_eq!(klipper.variables()["bounds_file"], "");
        assert_eq!(klipper.variables()["style"], "blob");
    }

    let printer = klipper.print(NAME).await;

    assert!(render(&printer, &klipper.call()).says("at the front edge of the bed"));
}

#[test]
fn bounds_are_named_last_and_what_was_there_is_forgotten_first() {
    let script = handover(
        &PurgeSection::default(),
        Some(&measured("a.gcode", part())),
        |_| true,
    );
    let written: Vec<&str> = script
        .lines()
        .map(|line| {
            line.strip_prefix("SET_GCODE_VARIABLE MACRO=TILLER_PURGE VARIABLE=")
                .unwrap()
        })
        .collect();

    assert_eq!(written[0], "bounds_file VALUE=\"''\"");
    assert_eq!(
        written[written.len() - 6..],
        [
            "bounds_minimum VALUE=\"[80.0,80.25]\"",
            "bounds_maximum VALUE=\"[120.0,121.0]\"",
            "bounds_minimum_without_tower VALUE=\"[]\"",
            "bounds_maximum_without_tower VALUE=\"[]\"",
            "bounds_file_size VALUE=\"11\"",
            "bounds_file VALUE=\"'a.gcode'\"",
        ]
    );
}

#[test]
fn a_macro_that_lacks_a_variable_is_not_asked_to_take_it() {
    let known = |missing: &'static str| {
        handover(
            &PurgeSection::default(),
            Some(&measured("a.gcode", part())),
            move |variable| variable != missing,
        )
    };

    assert!(!known("retract_mm").contains("retract_mm"));
    assert!(known("retract_mm").contains("'a.gcode'"));

    for missing in ["bounds_minimum", "bounds_maximum", "bounds_file_size"] {
        assert!(!known(missing).contains("a.gcode"));
        assert!(!known(missing).contains(missing));
    }

    assert_eq!(handover(&PurgeSection::default(), None, |_| false), "");
}

#[tokio::test]
async fn the_mesh_takes_the_bounds_handed_over_too() {
    let klipper = Klipper::with_the_macros().await;

    klipper
        .run(&handover(
            &PurgeSection::default(),
            Some(&measured(NAME, part())),
            |_| true,
        ))
        .await;

    let printer = with_a_mesh(klipper.print(NAME).await);

    let rendered = render_mesh(&printer, &klipper.call());

    assert!(rendered.says("probing around the part"), "{rendered:?}");
}

#[tokio::test]
async fn a_prime_tower_handed_over_moves_the_purge_and_not_the_mesh() {
    let klipper = Klipper::with_the_macros().await;
    let settings = PurgeSection::default();

    klipper
        .run(&handover(
            &settings,
            Some(&measured_beside_a_tower()),
            |_| true,
        ))
        .await;

    let printer = with_a_mesh(klipper.print(NAME).await);
    let call = klipper.call();

    let mesh = render_mesh(&printer, &call);

    let purge = Motion::run(&printer, &render(&printer, &call).gcode).unwrap();

    assert!(purge.deposit_area().gap_to(&part_and_tower()) >= settings.margin_mm - ROUNDING);
    assert!(mesh.says("from 80.0,80.2 to 120.0,121.0"), "{mesh:?}");

    klipper.run("CANCEL_PRINT").await;
    klipper.simulator.advance(Duration::from_secs(200)).unwrap();
    klipper
        .run(&handover(&settings, Some(&measured(NAME, part())), |_| {
            true
        }))
        .await;

    assert_eq!(
        klipper.variables()["bounds_minimum_without_tower"],
        json!([])
    );
    assert_eq!(
        klipper.variables()["bounds_maximum_without_tower"],
        json!([])
    );
}

#[tokio::test]
async fn a_copy_of_the_macros_that_cannot_tell_a_tower_apart_still_purges_clear_of_it() {
    let klipper = Klipper::with(&copy_from_before_towers()).await;
    let settings = PurgeSection::default();
    let known = klipper.variables();

    let script = handover(&settings, Some(&measured_beside_a_tower()), |variable| {
        known.contains_key(variable)
    });

    klipper.run(&script).await;

    let printer = with_a_mesh(klipper.print(NAME).await);
    let call = klipper.call();

    let purge = Motion::run(&printer, &render(&printer, &call).gcode).unwrap();
    let mesh = render_mesh(&printer, &call);

    assert!(!script.contains("without_tower"));
    assert!(!call.variables.contains_key("bounds_minimum_without_tower"));
    assert!(purge.deposit_area().gap_to(&part_and_tower()) >= settings.margin_mm - ROUNDING);
    assert!(mesh.says("from 80.0,40.2 to 180.0,121.0"), "{mesh:?}");
}

#[tokio::test]
async fn touch_before_mesh_is_handed_over_and_skipped_for_an_older_copy() {
    let klipper = Klipper::with_the_macros().await;
    let settings = PurgeSection {
        touch_before_mesh: true,
        ..PurgeSection::default()
    };

    klipper.run(&handover(&settings, None, |_| true)).await;

    assert_eq!(klipper.variables()["touch_before_mesh"], json!(true));

    let older = PURGE
        .contents
        .replace("variable_touch_before_mesh: False\n", "");
    let older_klipper = Klipper::with(&older).await;
    let known = older_klipper.variables();
    let script = handover(&settings, None, |variable| known.contains_key(variable));

    assert!(!script.contains("touch_before_mesh"));

    older_klipper.run(&script).await;

    assert!(!older_klipper.variables().contains_key("touch_before_mesh"));
}
