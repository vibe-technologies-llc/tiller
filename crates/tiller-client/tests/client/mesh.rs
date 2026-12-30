mod by_hand;
mod cartographer;
mod elsewhere;

use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{
    Action, BedShape, Flatness, Grade, Measuring, MeshBlank, MeshDeed, MeshProfiles, Phase,
    ProbeWay, Question, Session, SessionOptions, Topic,
};
use tiller_protocol::{Request, calls::server::ClientKind};

const NOW: Duration = Duration::from_hours(472_210);
const LOW_FRONT_LEFT: [[f64; 3]; 3] = [[-0.21, 0.0, 0.0], [0.0, 0.0, 0.01], [0.0, 0.01, 0.02]];

struct Bench {
    session: Session,
    status: Value,
    stored: Vec<Value>,
    now: Duration,
}

impl Bench {
    fn live(status: Value) -> Self {
        Self::live_after(status, Vec::new())
    }

    fn live_after(status: Value, stored: Vec<Value>) -> Self {
        let mut bench = Self {
            session: Session::new(SessionOptions::new("test", "1", ClientKind::Other)),
            status,
            stored,
            now: NOW,
        };

        bench.session.opened(NOW);
        bench.converse();

        assert_eq!(bench.session.phase(), Phase::Live);

        bench
    }

    fn converse(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let result = match request.method.as_str() {
                "server.info" => json!({"klippy_connected": true, "klippy_state": "ready"}),
                "printer.info" => json!({"state": "ready", "state_message": ""}),

                "printer.objects.list" => {
                    json!({"objects": self.status.as_object().unwrap().keys().collect::<Vec<_>>()})
                }

                "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": self.status}),
                "server.temperature_store" => json!({}),
                "server.gcode_store" => json!({"gcode_store": self.stored}),
                _ => json!("ok"),
            };

            self.answer(&json!(request.id), &result);
        }
    }

    fn answer(&mut self, id: &Value, result: &Value) {
        self.hear(&json!({"jsonrpc": "2.0", "id": id, "result": result}));
    }

    fn hear(&mut self, message: &Value) {
        self.session
            .received(self.now, &message.to_string())
            .unwrap();
    }

    fn report(&mut self, status: &Value) {
        self.hear(&json!({
            "jsonrpc": "2.0",
            "method": "notify_status_update",
            "params": [status, 2.0]
        }));
    }

    fn says(&mut self, line: &str) {
        self.hear(&json!({
            "jsonrpc": "2.0",
            "method": "notify_gcode_response",
            "params": [line]
        }));
    }

    fn question(&self, deed: MeshDeed) -> Option<Question> {
        self.session.offer(&Action::Mesh(deed)).question().cloned()
    }

    fn reason(&self, deed: MeshDeed) -> Option<String> {
        self.session
            .offer(&Action::Mesh(deed))
            .reason()
            .map(ToString::to_string)
    }

    fn press(&mut self, deed: MeshDeed) -> (Value, String) {
        let agreed = self.question(deed.clone());

        self.session
            .press(NOW, &Action::Mesh(deed), agreed.as_ref())
            .unwrap();

        let frame = self.session.next_frame().unwrap();
        let request: Value = serde_json::from_str(&frame).unwrap();
        let script = request["params"]["script"].as_str().unwrap().to_owned();

        (request["id"].clone(), script)
    }
}

fn loaded(name: &str, points: [[f64; 3]; 3]) -> Value {
    json!({
        "profile_name": name,
        "mesh_min": [10.0, 10.0],
        "mesh_max": [210.0, 210.0],
        "probed_matrix": points,
        "mesh_matrix": points,
        "profiles": {
            "default": {"points": points},
            "smooth plate": {"points": [[0.0, 0.7], [0.0, 0.0]]}
        }
    })
}

fn cleared() -> Value {
    json!({
        "profile_name": "",
        "mesh_min": [0.0, 0.0],
        "mesh_max": [0.0, 0.0],
        "probed_matrix": [[]],
        "mesh_matrix": [[]]
    })
}

fn printer(state: &str) -> Value {
    json!({
        "print_stats": {"filename": "benchy.gcode", "state": state},
        "pause_resume": {"is_paused": state == "paused"},
        "toolhead": {"homed_axes": "", "extruder": "extruder"},
        "extruder": {"temperature": 22.0, "target": 0.0},
        "heater_bed": {"temperature": 22.0, "target": 0.0},
        "probe": {"last_query": false},
        "configfile": {
            "settings": {
                "bed_mesh": {
                    "mesh_min": [10.0, 10.0],
                    "mesh_max": [210.0, 210.0],
                    "probe_count": [3, 3]
                },
                "probe": {"z_offset": 1.5}
            },
            "save_config_pending": false,
            "save_config_pending_items": {}
        },
        "bed_mesh": loaded("default", LOW_FRONT_LEFT)
    })
}

fn measure(profile: &str) -> MeshDeed {
    MeshDeed::Measure {
        profile: profile.to_owned(),
        way: ProbeWay::Usual,
    }
}

fn save_as(profile: &str) -> MeshDeed {
    MeshDeed::SaveAs {
        profile: profile.to_owned(),
    }
}

fn load(profile: &str) -> MeshDeed {
    MeshDeed::Load {
        profile: profile.to_owned(),
    }
}

fn remove(profile: &str) -> MeshDeed {
    MeshDeed::Remove {
        profile: profile.to_owned(),
    }
}

#[test]
fn a_low_corner_of_a_printer_has_words_and_a_grade() {
    let bench = Bench::live(printer("standby"));

    let shape = BedShape::of(&bench.session).unwrap();
    let flatness = Flatness::of(&shape).unwrap();

    assert_eq!(MeshBlank::of(&bench.session), None);
    assert_eq!(flatness.grade, Grade::Fair);
    assert_eq!(flatness.findings, ["The front left corner is 0.21 mm low."]);
}

#[test]
fn measuring_homes_first_only_where_something_is_not_homed() {
    let mut bench = Bench::live(printer("standby"));

    let question = bench.question(measure("default")).unwrap();
    let (_, script) = bench.press(measure("default"));

    assert!(
        question
            .consequence
            .starts_with("All axes are homed first.")
    );
    assert!(question.consequence.contains("The bed is not heated."));
    assert!(question.consequence.contains("to 9 points"));
    assert!(
        question
            .consequence
            .ends_with("The profile default is replaced.")
    );
    assert_eq!(script, "G28\nBED_MESH_CALIBRATE PROFILE=default");

    bench.report(&json!({
        "toolhead": {"homed_axes": "xyz"},
        "heater_bed": {"target": 60.0},
        "extruder": {"target": 215.0}
    }));

    let question = bench.question(measure("cold plate")).unwrap();
    let (_, script) = bench.press(MeshDeed::Measure {
        profile: "cold plate".to_owned(),
        way: ProbeWay::FastScan,
    });

    assert!(!question.consequence.contains("homed"));
    assert!(question.consequence.contains("The bed is set to 60 °C."));
    assert!(question.consequence.contains("The nozzle is set to 215 °C"));
    assert!(!question.consequence.contains("replaced"));
    assert_eq!(
        script,
        "BED_MESH_CALIBRATE PROFILE=\"cold plate\" METHOD=rapid_scan"
    );
}

#[test]
fn a_printer_without_a_probe_is_told_that_klipper_waits_at_each_point() {
    let mut status = printer("standby");

    status.as_object_mut().unwrap().remove("probe");
    status["configfile"]["settings"]
        .as_object_mut()
        .unwrap()
        .remove("probe");

    let bench = Bench::live(status);
    let question = bench.question(measure("default")).unwrap();

    assert!(question.consequence.contains("by hand"));
    assert!(!question.consequence.contains("console"));
}

#[test]
fn only_an_eddy_probe_offers_to_scan() {
    let mut status = printer("standby");

    let usual = Bench::live(status.clone());

    status["configfile"]["settings"]["probe_eddy_current btt"] = json!({"z_offset": 1.0});

    let eddy = Bench::live(status);

    assert_eq!(ProbeWay::all_of(usual.session.printer()), [ProbeWay::Usual]);
    assert_eq!(
        ProbeWay::all_of(eddy.session.printer()),
        [ProbeWay::Usual, ProbeWay::Scan, ProbeWay::FastScan]
    );
}

#[test]
fn cartographer_and_scanner_offer_a_scan_and_a_round_scanner_bed_probes_point_by_point() {
    let with_section = |section: &str, is_round: bool| {
        let mut status = printer("standby");

        status["toolhead"]["homed_axes"] = json!("xyz");
        status["configfile"]["settings"]
            .as_object_mut()
            .unwrap()
            .remove("probe");
        status["configfile"]["settings"][section] = json!({"x_offset": 0.0, "y_offset": 21.1});

        if is_round {
            status["configfile"]["settings"]["bed_mesh"] = json!({
                "mesh_radius": 100.0,
                "mesh_origin": [0.0, 0.0],
                "round_probe_count": 5
            });
        }

        Bench::live(status)
    };

    let mut cartographer = with_section("cartographer", false);
    let mut scanner = with_section("scanner", false);
    let mut round_scanner = with_section("scanner", true);

    assert_eq!(
        ProbeWay::all_of(cartographer.session.printer()),
        [ProbeWay::Scan]
    );
    assert_eq!(
        ProbeWay::all_of(scanner.session.printer()),
        [ProbeWay::Scan]
    );
    assert_eq!(
        ProbeWay::all_of(round_scanner.session.printer()),
        [ProbeWay::Usual]
    );

    let carto_deed = MeshDeed::Measure {
        profile: "default".to_owned(),
        way: ProbeWay::Scan,
    };
    let carto_question = cartographer.question(carto_deed.clone()).unwrap();
    let (_, carto_script) = cartographer.press(carto_deed);

    assert!(
        carto_question
            .consequence
            .contains("scans the bed without touching it")
    );
    assert!(!carto_question.consequence.contains("goes to"));
    assert_eq!(carto_script, "BED_MESH_CALIBRATE PROFILE=default");

    let scanner_deed = MeshDeed::Measure {
        profile: "default".to_owned(),
        way: ProbeWay::Scan,
    };
    let scanner_question = scanner.question(scanner_deed.clone()).unwrap();
    let (_, scanner_script) = scanner.press(scanner_deed);

    assert!(
        scanner_question
            .consequence
            .contains("scans the bed without touching it")
    );
    assert_eq!(scanner_script, "BED_MESH_CALIBRATE PROFILE=default");

    let round_deed = MeshDeed::Measure {
        profile: "default".to_owned(),
        way: ProbeWay::Usual,
    };
    let round_question = round_scanner.question(round_deed.clone()).unwrap();
    let (_, round_script) = round_scanner.press(round_deed);

    assert!(round_question.consequence.contains("The head goes to"));
    assert!(!round_question.consequence.contains("without touching it"));
    assert_eq!(round_script, "BED_MESH_CALIBRATE PROFILE=default");
}

#[test]
fn eddy_probe_scripts_and_words_stay_unchanged() {
    let mut status = printer("standby");

    status["toolhead"]["homed_axes"] = json!("xyz");
    status["configfile"]["settings"]["probe_eddy_current btt"] = json!({"z_offset": 1.0});

    let mut eddy = Bench::live(status);

    let scripts = [ProbeWay::Usual, ProbeWay::Scan, ProbeWay::FastScan].map(|way| {
        let deed = MeshDeed::Measure {
            profile: "default".to_owned(),
            way,
        };
        let question = eddy.question(deed.clone()).unwrap();

        assert!(question.consequence.contains("The head goes to 9 points"));

        eddy.press(deed).1
    });

    assert_eq!(
        scripts,
        [
            "BED_MESH_CALIBRATE PROFILE=default",
            "BED_MESH_CALIBRATE PROFILE=default METHOD=scan",
            "BED_MESH_CALIBRATE PROFILE=default METHOD=rapid_scan",
        ]
    );
}

#[test]
fn nothing_touches_the_mesh_during_a_print_but_saving_it() {
    let printing = Bench::live(printer("printing"));
    let paused = Bench::live(printer("paused"));

    for deed in [
        measure("default"),
        load("smooth plate"),
        remove("smooth plate"),
        MeshDeed::Clear,
    ] {
        assert_eq!(
            printing.reason(deed.clone()).unwrap(),
            "Not during a print",
            "{deed:?}"
        );
        assert!(paused.reason(deed.clone()).is_some(), "{deed:?}");
    }

    assert_eq!(
        paused.reason(measure("default")).unwrap(),
        "The nozzle would run into the paused print"
    );
    assert_eq!(printing.reason(save_as("today")), None);
}

#[test]
fn profiles_are_loaded_saved_and_removed_by_their_names() {
    let mut bench = Bench::live(printer("standby"));

    let sent = [
        load("smooth plate"),
        save_as(" warm "),
        remove("smooth plate"),
        MeshDeed::Clear,
    ]
    .map(|deed| bench.press(deed).1);

    assert_eq!(
        sent,
        [
            "BED_MESH_PROFILE LOAD=\"smooth plate\"",
            "BED_MESH_PROFILE SAVE=warm",
            "BED_MESH_PROFILE REMOVE=\"smooth plate\"",
            "BED_MESH_CLEAR"
        ]
    );
    assert_eq!(bench.question(load("smooth plate")), None);
    assert_eq!(
        bench.question(remove("smooth plate")).unwrap().title,
        "Remove the profile smooth plate?"
    );
    assert_eq!(
        bench.question(save_as("smooth plate")).unwrap().title,
        "Replace the profile smooth plate?"
    );
}

#[test]
fn a_name_that_klipper_cannot_keep_is_refused_with_the_reason() {
    let mut bench = Bench::live(printer("standby"));

    assert_eq!(bench.reason(save_as("  ")).unwrap(), "It needs a name");
    assert_eq!(
        bench.reason(save_as("default")).unwrap(),
        "Klipper keeps that name for the mesh measured last"
    );

    for name in ["a]b", "a#1", "a\nM112", "płyta", "a;b", "a\"b"] {
        assert!(bench.reason(save_as(name)).is_some(), "{name:?}");
        assert!(bench.reason(measure(name)).is_some(), "{name:?}");
    }

    assert_eq!(
        bench.reason(load("default")).unwrap(),
        "It is loaded already"
    );
    assert!(bench.reason(load("gone")).unwrap().contains("gone"));

    bench.report(&json!({"bed_mesh": cleared()}));

    assert_eq!(bench.reason(save_as("warm")).unwrap(), "No mesh is loaded");
    assert_eq!(bench.reason(MeshDeed::Clear).unwrap(), "No mesh is loaded");
}

#[test]
fn a_misfit_of_the_name_is_told_beside_its_field_and_an_empty_one_is_not_a_mistake_yet() {
    assert_eq!(save_as("").problem_with_the_name(), None);
    assert_eq!(save_as("warm").problem_with_the_name(), None);
    assert_eq!(measure("default").problem_with_the_name(), None);
    assert!(save_as("default").problem_with_the_name().is_some());
    assert!(measure("a]b").problem_with_the_name().is_some());
    assert_eq!(load("a]b").problem_with_the_name(), None);
}

#[test]
fn how_far_the_measuring_is_comes_from_what_klipper_says() {
    let mut bench = Bench::live(printer("standby"));

    assert_eq!(Measuring::of(&bench.session), None);

    let (id, _) = bench.press(measure("default"));

    bench.report(&json!({"bed_mesh": cleared()}));

    let blank = MeshBlank::of(&bench.session).unwrap();

    assert_eq!(blank.title, "Measuring the bed");
    assert_eq!(blank.words, "Getting to the first point.");

    bench.says("// probe: at 10.000,10.000 bed will contact at z=-0.210000");
    bench.says("// probe: at 110.000,10.000 bed will contact at z=0.000000");

    let measuring = Measuring::of(&bench.session).unwrap();

    assert_eq!(measuring.words, "2 of 9 points");
    assert!((measuring.share.unwrap() - 2.0 / 9.0).abs() < 1e-9);

    bench.session.take_changes();
    bench.says("// Mesh Bed Leveling Complete");

    assert!(!bench.session.take_changes().is_about(Topic::Mesh));

    bench.answer(&id, &json!("ok"));

    assert!(bench.session.take_changes().is_about(Topic::Mesh));
    assert_eq!(Measuring::of(&bench.session), None);
}

#[test]
fn a_measurement_ends_with_the_link() {
    let mut bench = Bench::live(printer("standby"));

    bench.press(measure("default"));
    bench.session.closed();

    assert_eq!(Measuring::of(&bench.session), None);
}

#[test]
fn profiles_tell_how_bent_their_bed_was_and_what_a_restart_forgets() {
    let mut bench = Bench::live(printer("standby"));

    let kept = MeshProfiles::of(&bench.session);

    assert_eq!(kept.profiles.len(), 2);
    assert!(kept.profiles[0].is_loaded);
    assert_eq!(kept.profiles[0].range.as_ref().unwrap().1, "0.23 mm · Fair");
    assert_eq!(kept.profiles[1].range.as_ref().unwrap().0, Grade::Poor);
    assert_eq!(kept.unsaved, None);
    assert_eq!(Measuring::refusal(&bench.session), None);

    bench.report(&json!({"configfile": {
        "save_config_pending": true,
        "save_config_pending_items": {
            "bed_mesh warm": {"version": "1"},
            "bed_mesh old plate": null,
            "probe": {"z_offset": "1.4"}
        }
    }}));

    assert_eq!(
        MeshProfiles::of(&bench.session).unsaved.unwrap(),
        "A restart forgets warm. A restart brings back old plate. Saving the configuration keeps \
         it as it is here."
    );

    bench.report(&json!({"configfile": {
        "save_config_pending": true,
        "save_config_pending_items": {"probe": {"z_offset": "1.4"}}
    }}));

    assert_eq!(MeshProfiles::of(&bench.session).unsaved, None);
}

#[test]
fn a_page_without_a_mesh_says_what_would_put_one_there() {
    let mut without_a_section = printer("standby");
    let mut without_profiles = printer("standby");
    let mut cleared_only = printer("standby");

    without_a_section
        .as_object_mut()
        .unwrap()
        .remove("bed_mesh");
    without_a_section["configfile"]["settings"] = json!({"bed_tilt": {"x_adjust": 0.0}});
    cleared_only["bed_mesh"] = cleared();
    cleared_only["bed_mesh"]["profiles"] = json!({"default": {"points": [[0.0]]}});
    without_profiles["bed_mesh"] = cleared();

    let without_a_section = Bench::live(without_a_section);
    let without_profiles = Bench::live(without_profiles);
    let blank = |bench: &Bench| MeshBlank::of(&bench.session).unwrap();

    let neighbour = blank(&without_a_section);

    assert!(!neighbour.can_have_a_mesh);
    assert!(neighbour.words.contains("[bed_mesh]"));
    assert!(neighbour.words.contains("[bed_tilt]"));
    assert_eq!(
        without_a_section.reason(measure("default")).unwrap(),
        "Klipper's configuration has no [bed_mesh]"
    );
    assert!(
        blank(&Bench::live(cleared_only))
            .words
            .contains("Load a profile")
    );
    assert!(!blank(&without_profiles).words.contains("Load a profile"));
    assert!(
        MeshProfiles::of(&without_profiles.session)
            .nothing_kept
            .is_some()
    );
}

#[test]
fn the_last_mesh_stays_shown_as_an_old_one_while_the_printer_is_away() {
    let mut bench = Bench::live(printer("standby"));

    bench.session.closed();

    let shape = BedShape::of(&bench.session).unwrap();
    let profiles = MeshProfiles::of(&bench.session);

    assert!(shape.is_old);
    assert_eq!(profiles.profiles.len(), 2);
    assert_eq!(
        Measuring::refusal(&bench.session).unwrap(),
        "Not connected to the printer"
    );
}

#[test]
fn a_session_that_never_met_its_printer_has_no_mesh_yet() {
    let session = Session::new(SessionOptions::new("test", "1", ClientKind::Other));

    let blank = MeshBlank::of(&session).unwrap();

    assert_eq!(blank.title, "No mesh to show");
    assert!(blank.can_have_a_mesh);
    assert_eq!(BedShape::of(&session), None);
    assert_eq!(MeshProfiles::of(&session).nothing_kept, None);
}
