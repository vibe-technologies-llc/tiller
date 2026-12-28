use std::{
    fs::{self, Permissions},
    os::unix::fs::{PermissionsExt as _, symlink},
    time::Duration,
};

use serde_json::{Value, json};
use tiller_config::Config;
use tiller_macros::{PAUSE, PURGE, PURGE_OBJECT, TIMELAPSE};
use tiller_protocol::{
    KlippyState,
    calls::macros::{
        LineChange, MacroSetup, MacrosSetUp, MacrosState, SectionState, SetupStep, StepKind,
    },
};
use tiller_server::Limits;
use tiller_sim::Arrival;

use crate::printer::bench::{Bench, Client};

const LOOK: &str = "tiller.macros.look";
const SET_UP: &str = "tiller.macros.set_up";

const MAIN: &str = "config/printer.cfg";
const INSTALLED: &str = "config/tiller-purge.cfg";
const BARE: &str = "[printer]\nkinematics: corexy\n";
const SAVED: &str = "\n#*# <---------------------- SAVE_CONFIG ---------------------->\n\
                     #*# DO NOT EDIT THIS BLOCK OR BELOW. The contents are auto-generated.\n\
                     #*#\n#*# [bed_mesh default]\n#*# version = 1\n";
const OF_MAINSAIL_OS: &str = "[virtual_sdcard]\npath: ~/printer_data/gcodes\n\
                              [pause_resume]\n[display_status]\n\
                              [gcode_macro PAUSE]\nrename_existing: PAUSE_BASE\ngcode:\n  PAUSE_BASE\n";
const KAMP: &str = "[gcode_macro _KAMP_Settings]\nvariable_verbose_enable: True # talk\n\
                    variable_mesh_margin: 5\nvariable_purge_height: 0.6\nvariable_tip_distance: 0\n\
                    variable_purge_margin: 10\nvariable_purge_amount: 45 # much\n\
                    variable_flow_rate: 900\ngcode:\n  RESPOND\n\
                    [gcode_macro VORON_PURGE]\ngcode:\n  G1 E5\n";

struct House {
    bench: Bench,
    client: Client,
}

impl House {
    async fn with(files: &[(&str, &str)]) -> Self {
        Self::configured(files, |_| {}).await
    }

    async fn configured(files: &[(&str, &str)], configure: impl FnOnce(&mut Config)) -> Self {
        let bench = Bench::start_configured(configure, Arrival::Ready, Limits::default()).await;

        for (path, text) in files {
            let path = bench.data(path);

            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        bench.reaches(KlippyState::Ready).await;
        bench.simulator.read_config(bench.data(MAIN)).unwrap();

        let client = bench.connect().await;
        let house = Self { bench, client };

        house.klipper_starts_again(KlippyState::Ready).await;
        house
    }

    async fn klipper_starts_again(&self, reaching: KlippyState) {
        self.klipper_goes().await;
        self.bench.simulator.come_back(Arrival::Ready).unwrap();
        self.bench.reaches(reaching).await;
    }

    async fn klipper_goes(&self) {
        self.bench.simulator.vanish().unwrap();
        self.bench.reaches(KlippyState::Disconnected).await;
    }

    async fn look(&mut self) -> MacroSetup {
        self.look_with(json!({})).await
    }

    async fn look_with(&mut self, params: Value) -> MacroSetup {
        serde_json::from_value(self.client.ask(LOOK, params).await.unwrap()).unwrap()
    }

    async fn try_to_do(&mut self, shown: &MacroSetup) -> Result<MacrosSetUp, (i64, String)> {
        let steps = shown
            .steps
            .iter()
            .filter(|offered| offered.is_chosen)
            .map(|offered| &offered.step)
            .collect::<Vec<_>>();

        self.client
            .ask(SET_UP, json!({"token": shown.token, "steps": steps}))
            .await
            .map(|reply| serde_json::from_value(reply).unwrap())
    }

    async fn carry_out(&mut self, shown: &MacroSetup) -> MacrosSetUp {
        self.try_to_do(shown).await.unwrap()
    }

    fn text(&self, path: &str) -> String {
        fs::read_to_string(self.bench.data(path)).unwrap()
    }

    fn write(&self, path: &str, text: &str) {
        fs::write(self.bench.data(path), text).unwrap();
    }

    fn config_files(&self) -> Vec<String> {
        let mut names = fs::read_dir(self.bench.data("config"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect::<Vec<_>>();

        names.sort();
        names
    }

    fn variables(&self) -> Option<Value> {
        self.bench.simulator.status().raw(PURGE_OBJECT).cloned()
    }

    fn path(&self, path: &str) -> String {
        self.bench.data(path).to_str().unwrap().to_owned()
    }
}

fn chosen(setup: &MacroSetup) -> Vec<(StepKind, &str)> {
    setup
        .steps
        .iter()
        .filter(|offered| offered.is_chosen)
        .map(|offered| (offered.step.kind, offered.step.name.as_str()))
        .collect()
}

fn left_to_do(setup: &MacroSetup) -> Vec<&SetupStep> {
    let is_wanted_by_all =
        |step: &SetupStep| ![TIMELAPSE.name, PAUSE.name].contains(&step.name.as_str());

    setup
        .steps
        .iter()
        .map(|offered| &offered.step)
        .filter(|step| is_wanted_by_all(step))
        .collect()
}

fn why_not_the_pause(setup: &MacroSetup) -> Option<&str> {
    setup
        .steps
        .iter()
        .find(|offered| offered.step.name == PAUSE.name)
        .unwrap()
        .refused
        .as_deref()
}

fn state(setup: &MacroSetup) -> MacrosState {
    setup.macros[0].state
}

fn edited() -> String {
    PURGE
        .contents
        .replace("set hop = 2.0", "set hop = 3.0")
        .replace("variable_length_mm: 30.0", "variable_length_mm: 40")
}

fn with_the_macros(main: &str) -> String {
    format!(
        "[include tiller-purge.cfg]\n{main}[virtual_sdcard]\npath: a\n[pause_resume]\n\
         [display_status]\n[exclude_object]\n"
    )
}

#[tokio::test]
async fn a_bare_configuration_is_explained_and_knows_the_macros_after_two_calls_and_a_restart() {
    let main = format!("{BARE}{SAVED}");
    let mut house = House::with(&[(MAIN, &main)]).await;

    let shown = house.look().await;

    assert_eq!(house.variables(), None);
    assert_eq!(house.text(MAIN), main);
    assert_eq!(shown.config_file, "printer.cfg");
    assert_eq!(state(&shown), MacrosState::Missing);
    assert!(!shown.needs_a_restart);
    assert_eq!(
        shown
            .sections
            .iter()
            .map(|section| (section.state, section.words.as_str()))
            .collect::<Vec<_>>(),
        [
            (
                SectionState::Missing,
                "Klipper prints the files kept here only with [virtual_sdcard], which is missing."
            ),
            (
                SectionState::Missing,
                "Pausing, resuming and cancelling a print need [pause_resume], which is missing."
            ),
            (
                SectionState::Missing,
                "The progress and the messages a slicer writes into its files (M73, M117) need \
                 [display_status], which is missing."
            ),
            (
                SectionState::Missing,
                "Cancelling one part of a print, and purging and probing beside labelled parts, \
                 need [exclude_object], which is missing."
            ),
        ]
    );

    let done = house.carry_out(&shown).await;

    let gcodes = house.path("gcodes");

    assert!(done.is_done, "{done:?}");
    assert_eq!(done.copies.len(), 1);
    assert!(done.setup.needs_a_restart);
    assert_eq!(chosen(&done.setup), []);
    assert_eq!(house.text(INSTALLED), PURGE.contents);
    assert_eq!(house.text(&format!("config/{}", done.copies[0])), main);
    assert_eq!(
        house.text(MAIN),
        format!(
            "{BARE}\n[include tiller-purge.cfg]\n\n[virtual_sdcard]\npath: {gcodes}\n\n\
             [pause_resume]\n\n[display_status]\n\n[exclude_object]\n{SAVED}"
        )
    );
    assert_eq!(
        shown.changes[1]
            .lines
            .iter()
            .filter(|line| line.change == LineChange::Added && !line.text.is_empty())
            .map(|line| line.text.clone())
            .collect::<Vec<_>>(),
        [
            "[include tiller-purge.cfg]".to_owned(),
            "[virtual_sdcard]".to_owned(),
            format!("path: {gcodes}"),
            "[pause_resume]".to_owned(),
            "[display_status]".to_owned(),
            "[exclude_object]".to_owned(),
        ]
    );

    house.klipper_starts_again(KlippyState::Ready).await;

    let after = house.look().await;

    assert_eq!(house.variables().unwrap()["length_mm"], 30.0);
    assert_eq!(state(&after), MacrosState::Current);
    assert!(!after.needs_a_restart);
    assert_eq!(left_to_do(&after), [] as [&SetupStep; 0]);
}

#[tokio::test]
async fn every_client_hears_of_each_file_that_changed() {
    let mut house = House::with(&[(MAIN, BARE)]).await;

    let mut other = house.bench.connect().await;

    let shown = house.look().await;
    let done = house.carry_out(&shown).await;

    let mut heard = Vec::new();

    for _ in 0..3 {
        let change = other.hears("notify_filelist_changed").await[0].take();

        heard.push((
            change["action"].as_str().unwrap().to_owned(),
            change["item"]["path"].as_str().unwrap().to_owned(),
        ));
    }

    assert_eq!(
        heard,
        [
            ("create_file".to_owned(), done.copies[0].clone()),
            ("create_file".to_owned(), "tiller-purge.cfg".to_owned()),
            ("modify_file".to_owned(), "printer.cfg".to_owned()),
        ]
    );
}

#[tokio::test]
async fn what_an_installer_put_behind_an_include_is_not_added_again() {
    let main = "[include mainsail.cfg]\r\n[printer]\r\nkinematics: corexy";
    let mut house = House::with(&[(MAIN, main), ("config/mainsail.cfg", OF_MAINSAIL_OS)]).await;

    let shown = house.look().await;

    assert_eq!(shown.sections[0].path.as_deref(), Some("mainsail.cfg"));
    assert!(
        why_not_the_pause(&shown)
            .unwrap()
            .starts_with("mainsail.cfg has PAUSE, and only one")
    );
    assert_eq!(
        chosen(&shown),
        [
            (StepKind::PutInPlace, "tiller-purge.cfg"),
            (StepKind::AddSection, "exclude_object")
        ]
    );

    assert!(house.carry_out(&shown).await.is_done);
    assert_eq!(house.text("config/mainsail.cfg"), OF_MAINSAIL_OS);
    assert_eq!(
        house.text(MAIN),
        "[include mainsail.cfg]\r\n[include tiller-purge.cfg]\r\n[printer]\r\n\
         kinematics: corexy\r\n\r\n[exclude_object]\r\n"
    );

    house.klipper_starts_again(KlippyState::Ready).await;

    assert!(house.variables().is_some());
    assert_eq!(left_to_do(&house.look().await), [] as [&SetupStep; 0]);
}

#[tokio::test]
async fn what_lies_behind_a_link_out_of_the_folder_is_asked_of_klipper_and_not_guessed_without_it()
{
    let mut house = House::with(&[
        (MAIN, "[include mainsail.cfg]\n[printer]\n"),
        ("config/mainsail.cfg", OF_MAINSAIL_OS),
        ("elsewhere/client.cfg", OF_MAINSAIL_OS),
    ])
    .await;

    fs::remove_file(house.bench.data("config/mainsail.cfg")).unwrap();
    symlink(
        house.bench.data("elsewhere/client.cfg"),
        house.bench.data("config/mainsail.cfg"),
    )
    .unwrap();
    house.klipper_starts_again(KlippyState::Ready).await;

    let shown = house.look().await;

    assert_eq!(shown.sections[0].state, SectionState::There);
    assert_eq!(shown.sections[0].path, None);
    assert_eq!(shown.sections[3].state, SectionState::Missing);
    assert!(shown.notes[0].contains("mainsail.cfg could not be read"));
    assert!(
        why_not_the_pause(&shown)
            .unwrap()
            .starts_with("Klipper has PAUSE from a file tillerd cannot read")
    );

    house.klipper_goes().await;

    let unsure = house.look().await;

    assert_eq!(unsure.sections[0].state, SectionState::OutOfSight);
    assert_eq!(state(&unsure), MacrosState::OutOfSight);
    assert_eq!(unsure.steps, []);
    assert_eq!(unsure.changes, []);
}

#[tokio::test]
async fn the_settings_of_kamp_are_offered_and_reach_the_macro_of_every_print() {
    let main = format!(
        "[include KAMP_Settings.cfg]\n{}[bed_mesh]\n[gcode_macro START_PRINT]\ngcode:\n  G28\n  \
         BED_MESH_CALIBRATE\n  SMART_PARK\n  M109 S200\n  VORON_PURGE\n",
        with_the_macros("").replace("[include tiller-purge.cfg]\n", "")
    );
    let mut house = House::configured(
        &[(MAIN, &main), ("config/KAMP_Settings.cfg", KAMP)],
        |config| config.purge.length_mm = 33.0,
    )
    .await;

    let shown = house.look().await;

    let told = shown
        .kamp
        .iter()
        .map(|setting| (setting.name.as_str(), setting.becomes.as_deref()))
        .collect::<Vec<_>>();
    let start = shown
        .start_macro
        .lines
        .iter()
        .filter(|line| line.change != LineChange::Kept)
        .map(|line| (line.change, line.text.trim()))
        .collect::<Vec<_>>();

    assert_eq!(
        told,
        [
            ("verbose_enable", None),
            ("mesh_margin", None),
            ("purge_height", Some("height_mm")),
            ("tip_distance", Some("tip_distance_mm")),
            ("purge_margin", Some("margin_mm")),
            ("purge_amount", Some("length_mm")),
            ("flow_rate", Some("flow_mm3_per_s")),
            ("VORON_PURGE", Some("style")),
        ]
    );
    assert!(shown.kamp[1].words.contains("write this number there"));
    assert!(shown.kamp[6].words.contains("does not take 900"));
    assert_eq!(
        start,
        [
            (LineChange::Removed, "BED_MESH_CALIBRATE"),
            (LineChange::Added, "TILLER_MESH"),
            (LineChange::Removed, "SMART_PARK"),
            (LineChange::Added, "TILLER_PARK"),
            (LineChange::Removed, "VORON_PURGE"),
            (LineChange::Added, "TILLER_PURGE"),
        ]
    );
    assert!(
        chosen(&shown).contains(&(StepKind::TakeKampSettings, "tiller-purge.cfg")),
        "{:?}",
        shown.steps
    );

    assert!(house.carry_out(&shown).await.is_done);
    assert_eq!(house.text("config/KAMP_Settings.cfg"), KAMP);

    house.klipper_starts_again(KlippyState::Ready).await;

    let installed = house.variables().unwrap();

    house.bench.write_long_print("a.gcode");
    house
        .client
        .ask("printer.print.start", json!({"filename": "a.gcode"}))
        .await
        .unwrap();

    let printing = house.variables().unwrap();

    for (variables, length) in [(installed, 45.0), (printing, 33.0)] {
        assert_eq!(variables["length_mm"], length);
        assert_eq!(variables["height_mm"], 0.6);
        assert_eq!(variables["style"], "blob");
        assert_eq!(variables["flow_mm3_per_s"], 12.0);
    }
}

#[tokio::test]
async fn an_edited_copy_is_replaced_only_when_asked_and_stays_beside_the_new_one() {
    let main = with_the_macros(BARE);
    let mut house = House::with(&[(MAIN, &main), (INSTALLED, &edited())]).await;

    let shown = house.look().await;

    assert_eq!(state(&shown), MacrosState::Edited);
    assert_eq!(shown.macros[0].version, None);
    assert_eq!(chosen(&shown), []);
    assert_eq!(shown.changes, []);
    assert!(shown.steps[0].needs_a_yes);

    let refused = house.carry_out(&shown).await;

    assert!(!refused.is_done);
    assert_eq!(house.text(INSTALLED), edited());

    let agreed = house
        .look_with(json!({"steps": [shown.steps[0].step]}))
        .await;

    let done = house.carry_out(&agreed).await;

    assert!(done.is_done);
    assert_eq!(house.text(&format!("config/{}", done.copies[0])), edited());
    assert_eq!(
        house.text(INSTALLED),
        PURGE
            .contents
            .replace("variable_length_mm: 30.0", "variable_length_mm: 40.0")
    );
    assert_eq!(house.text(MAIN), main);
    assert_eq!(state(&done.setup), MacrosState::Current);
}

#[tokio::test]
async fn a_file_changed_between_the_two_calls_is_left_alone() {
    let mut house = House::with(&[(MAIN, BARE)]).await;

    let shown = house.look().await;

    house.write(MAIN, "[printer]\nkinematics: delta\n");

    let refused = house.carry_out(&shown).await;

    assert!(!refused.is_done);
    assert!(refused.words.contains("not what was shown"));
    assert_ne!(refused.setup.token, shown.token);
    assert_eq!(house.config_files(), ["printer.cfg"]);

    assert!(house.carry_out(&refused.setup).await.is_done);
    assert!(
        house
            .text(MAIN)
            .starts_with("[printer]\nkinematics: delta\n\n[")
    );
}

#[tokio::test]
async fn a_full_disk_leaves_the_configuration_as_it_was() {
    let mut house = House::with(&[(MAIN, BARE)]).await;

    let shown = house.look().await;

    house.bench.app.files().all().leave_free(u64::MAX);

    let (code, words) = house.try_to_do(&shown).await.unwrap_err();

    assert_eq!((code, words.contains("not enough room")), (500, true));
    assert_eq!(house.text(MAIN), BARE);
    assert_eq!(house.config_files(), ["printer.cfg"]);
}

#[tokio::test]
async fn a_folder_that_cannot_be_written_is_said_and_nothing_is_offered_as_chosen() {
    let mut house = House::with(&[(MAIN, BARE)]).await;

    let folder = house.bench.data("config");

    fs::set_permissions(&folder, Permissions::from_mode(0o555)).unwrap();

    let shown = house.look().await;
    let refused = house.carry_out(&shown).await;

    fs::set_permissions(&folder, Permissions::from_mode(0o755)).unwrap();

    assert_eq!(chosen(&shown), []);
    assert!(
        shown.steps.iter().all(|offered| offered
            .refused
            .as_ref()
            .unwrap()
            .contains("no permission")),
        "{:?}",
        shown.steps
    );
    assert!(!refused.is_done);
    assert_eq!(house.config_files(), ["printer.cfg"]);
}

#[tokio::test]
async fn macros_in_a_folder_only_linked_to_are_recognised_and_not_replaced() {
    let folder = tempfile::tempdir().unwrap();
    let linked = folder.path().join("tiller-macros");
    let named = linked.clone();

    fs::create_dir(&linked).unwrap();
    fs::write(linked.join("purge.cfg"), edited()).unwrap();

    let main = with_the_macros("").replace("tiller-purge.cfg", "linked/*.cfg");
    let mut house = House::configured(&[(MAIN, &main)], move |config| {
        config.files.linked = vec![named];
    })
    .await;

    symlink(&linked, house.bench.data("config/linked")).unwrap();

    let shown = house.look().await;

    assert_eq!(state(&shown), MacrosState::Edited);
    assert_eq!(shown.macros[0].path.as_deref(), Some("linked/purge.cfg"));
    assert!(
        shown.steps[0]
            .refused
            .as_ref()
            .unwrap()
            .contains("read-only"),
        "{:?}",
        shown.steps
    );

    let insisted = house
        .look_with(json!({"steps": [shown.steps[0].step]}))
        .await;

    assert!(!house.carry_out(&insisted).await.is_done);
    assert_eq!(
        fs::read_to_string(linked.join("purge.cfg")).unwrap(),
        edited()
    );
}

#[tokio::test]
async fn a_klipper_that_reads_another_folder_is_told_apart() {
    let bench = Bench::ready().await;

    let (code, reply) = bench.get("/tiller/macros/look").await;

    assert_eq!(code, 200);
    assert_eq!(
        reply["result"]["trouble"],
        "Klipper reads /home/pi/printer_data/config/printer.cfg, which is not in the folder of \
         configuration files tillerd serves"
    );
    assert_eq!(reply["result"]["steps"], json!([]));
}

#[tokio::test]
async fn a_configuration_klipper_does_not_start_with_is_put_right_while_it_waits() {
    let mut house = House::with(&[(MAIN, BARE)]).await;

    house.write(MAIN, &format!("[include gone.cfg]\n{BARE}"));
    house.klipper_starts_again(KlippyState::Error).await;

    let shown = house.look().await;

    assert_eq!(
        shown.notes,
        ["printer.cfg includes gone.cfg, which is not there, so Klipper does not start."]
    );
    assert!(house.carry_out(&shown).await.is_done);

    house.write("config/gone.cfg", "[fan]\n");
    house.klipper_starts_again(KlippyState::Ready).await;

    assert!(house.variables().is_some());
}

#[tokio::test]
async fn a_klipper_older_than_a_section_is_not_given_it() {
    let folder = tempfile::tempdir().unwrap();
    let extras = folder.path().join("klippy/extras");

    fs::create_dir_all(&extras).unwrap();
    fs::write(folder.path().join("klippy/klippy.py"), "").unwrap();

    for name in ["virtual_sdcard", "pause_resume", "display_status"] {
        fs::write(extras.join(name).with_extension("py"), "").unwrap();
    }

    let mut house = House::with(&[(MAIN, BARE)]).await;

    house
        .bench
        .simulator
        .install(tiller_sim::Installation {
            klipper_path: folder.path().to_owned(),
            ..tiller_sim::Installation::default()
        })
        .unwrap();
    house.klipper_starts_again(KlippyState::Ready).await;

    let shown = house.look().await;

    let last = shown.steps.last().unwrap();

    assert_eq!(last.step.name, "exclude_object");
    assert!(last.refused.as_ref().unwrap().contains("older than"));
    assert!(!last.is_chosen);
}

async fn warnings(client: &mut Client) -> Vec<String> {
    let info = client.ask("server.info", json!({})).await.unwrap();

    serde_json::from_value(info["warnings"].clone()).unwrap()
}

async fn missing_requirements(client: &mut Client) -> Vec<String> {
    let info = client.ask("server.info", json!({})).await.unwrap();

    serde_json::from_value(info["missing_klippy_requirements"].clone()).unwrap()
}

#[tokio::test]
async fn server_info_lists_missing_klippy_requirements_and_empties_when_klipper_is_away() {
    let mut house = House::with(&[(MAIN, BARE)]).await;

    let before = missing_requirements(&mut house.client).await;

    house.write(MAIN, &format!("{BARE}[pause_resume]\n[display_status]\n"));
    house.klipper_goes().await;

    let without_klipper = missing_requirements(&mut house.client).await;

    house.bench.simulator.come_back(Arrival::Ready).unwrap();
    house.bench.reaches(KlippyState::Ready).await;

    let after = missing_requirements(&mut house.client).await;

    assert_eq!(before, ["virtual_sdcard", "pause_resume", "display_status"]);
    assert_eq!(without_klipper, Vec::<String>::new());
    assert_eq!(after, ["virtual_sdcard"]);
}

#[tokio::test]
async fn server_info_has_empty_missing_klippy_requirements_when_klipper_has_every_section() {
    let mut house = House::with(&[(MAIN, &format!("{BARE}{OF_MAINSAIL_OS}"))]).await;

    let missing = missing_requirements(&mut house.client).await;

    assert_eq!(missing, Vec::<String>::new());
}

#[tokio::test]
async fn whoever_connects_is_told_what_printer_cfg_lacks_until_it_is_there() {
    let mut house = House::with(&[(MAIN, BARE)]).await;

    let before = warnings(&mut house.client).await;

    house.write(MAIN, &format!("{BARE}[pause_resume]\n[display_status]\n"));
    house.klipper_goes().await;

    let without_klipper = warnings(&mut house.client).await;

    house.bench.simulator.come_back(Arrival::Ready).unwrap();
    house.bench.reaches(KlippyState::Ready).await;

    let after = warnings(&mut house.client).await;

    assert_eq!(before.len(), 3, "{before:?}");
    assert!(
        ["[virtual_sdcard]", "[pause_resume]", "[display_status]"]
            .iter()
            .zip(&before)
            .all(|(section, words)| words.contains(section) && words.contains("Set up Klipper"))
    );
    assert_eq!(without_klipper, Vec::<String>::new());
    assert_eq!(after, before[..1]);
}

#[tokio::test]
async fn a_klipper_that_prints_out_of_another_folder_is_told_of() {
    let elsewhere = tempfile::tempdir().unwrap();
    let data = elsewhere.path().join("data");
    let bench = Bench::start_configured(
        |config| config.files.data = Some(data.clone()),
        Arrival::Ready,
        Limits::default(),
    )
    .await;

    bench.reaches(KlippyState::Ready).await;

    let mut client = bench.connect().await;

    let told = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let told = warnings(&mut client).await;

            if !told.is_empty() {
                break told;
            }

            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();

    assert_eq!(told.len(), 1);
    assert!(told[0].contains(bench.data("gcodes").to_str().unwrap()));
    assert!(told[0].contains(data.join("gcodes").to_str().unwrap()));
}

#[tokio::test]
async fn the_macros_of_a_pause_are_written_with_the_section_they_need_and_klipper_has_them_after() {
    let mut house = House::with(&[(MAIN, BARE)]).await;
    let wanted = json!([{"kind": "put_in_place", "name": PAUSE.name}]);

    let shown = house.look().await;
    let asked = house.look_with(json!({"steps": wanted})).await;

    assert_eq!(why_not_the_pause(&shown), None);
    assert!(!chosen(&shown).contains(&(StepKind::PutInPlace, PAUSE.name)));
    assert_eq!(
        chosen(&asked),
        [
            (StepKind::PutInPlace, PAUSE.name),
            (StepKind::AddSection, "pause_resume")
        ]
    );

    assert!(house.carry_out(&asked).await.is_done);
    assert_eq!(house.text("config/tiller-pause.cfg"), PAUSE.contents);

    house.klipper_starts_again(KlippyState::Ready).await;

    let after = house.look().await;

    assert_eq!(after.macros[2].state, MacrosState::Current);
    assert!(!after.needs_a_restart);
}
