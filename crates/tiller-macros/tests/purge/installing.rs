use std::collections::{BTreeMap, BTreeSet};

use tiller_macros::{
    ConfigFolder, Edit, LoadedConfig, MacroFile, PURGE, Plan, SHIPPED, Shipped, Surroundings,
    TIMELAPSE, name_of_the_copy,
};
use tiller_protocol::calls::macros::{
    ChangedLine, LineChange, MacroSetup, MacrosState, SectionState, SetupStep, StepKind,
};

const MAIN: &str = "printer.cfg";
const INSTALLED: &str = "tiller-purge.cfg";
const GCODES: &str = "/srv/gcodes";
const ALL_SECTIONS: &str = "[virtual_sdcard]\npath: a\n[pause_resume]\n[display_status]\n\
                            [exclude_object]\n";
const SAVED: &str = "#*# <---------------------- SAVE_CONFIG ---------------------->\n\
                     #*# DO NOT EDIT THIS BLOCK OR BELOW. The contents are auto-generated.\n\
                     #*#\n#*# [heater_bed]\n#*# control = pid\n";
const TIME_LAPSE: &str = "tiller-timelapse.cfg";
const THE_PURGE_ALONE: [Shipped; 1] = [SHIPPED[0]];
const OURS_AND_A_NEWER_ONE: &[&str] =
    &[SHIPPED[0].versions[SHIPPED[0].versions.len() - 1], "newest"];

#[derive(Clone, Default)]
struct Folder {
    files: BTreeMap<String, Vec<u8>>,
    out_of_reach: BTreeSet<String>,
    read_only: BTreeSet<String>,
}

impl ConfigFolder for Folder {
    type Refusal = &'static str;

    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, Self::Refusal> {
        if self.out_of_reach.contains(path) {
            return Err("a link leads out");
        }

        Ok(self.files.get(path).cloned())
    }

    fn names_in(&self, folder: &str) -> Result<Vec<String>, Self::Refusal> {
        let below = if folder.is_empty() {
            String::new()
        } else {
            format!("{folder}/")
        };

        let names = self
            .files
            .keys()
            .chain(&self.out_of_reach)
            .filter_map(|path| path.strip_prefix(&below)?.split('/').next())
            .map(str::to_owned)
            .collect::<BTreeSet<_>>();

        Ok(names.into_iter().collect())
    }

    fn inside(&self, absolute: &str) -> Option<String> {
        absolute.strip_prefix("/config/").map(str::to_owned)
    }

    fn refusal_to_change(&self, path: &str) -> Option<Self::Refusal> {
        self.read_only.contains(path).then_some("it is read-only")
    }
}

impl Folder {
    fn of(files: &[(&str, &str)]) -> Self {
        Self {
            files: files
                .iter()
                .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
                .collect(),
            ..Self::default()
        }
    }

    fn plan(&self, chosen: Option<&[SetupStep]>) -> Plan {
        self.plan_with(&nothing_else(), chosen)
    }

    fn plan_with(&self, around: &Surroundings<'_>, chosen: Option<&[SetupStep]>) -> Plan {
        Plan::make(self, around, chosen)
    }

    fn look(&self) -> MacroSetup {
        self.plan(None).setup
    }

    fn with(&self, edits: &[Edit]) -> Self {
        let mut after = self.clone();

        for edit in edits {
            assert_eq!(self.files.get(&edit.path), edit.before.as_ref());

            after.files.insert(edit.path.clone(), edit.after.clone());
        }

        after
    }

    fn text(&self, path: &str) -> &str {
        str::from_utf8(&self.files[path]).unwrap()
    }
}

fn nothing_else() -> Surroundings<'static> {
    Surroundings {
        main: MAIN,
        loaded: None,
        gcodes: Some(GCODES),
        is_set_elsewhere: &|_| false,
        lacks_module: &|_| false,
        shipped: &THE_PURGE_ALONE,
    }
}

fn all_that_is_shipped() -> Surroundings<'static> {
    Surroundings {
        shipped: &SHIPPED,
        ..nothing_else()
    }
}

fn state(setup: &MacroSetup) -> MacrosState {
    setup.macros[0].state
}

fn offered(setup: &MacroSetup) -> Vec<(StepKind, bool)> {
    setup
        .steps
        .iter()
        .map(|offered| (offered.step.kind, offered.is_chosen))
        .collect()
}

fn step(kind: StepKind) -> SetupStep {
    SetupStep {
        kind,
        name: INSTALLED.to_owned(),
    }
}

fn including(more: &str) -> String {
    format!("[include {INSTALLED}]\n{ALL_SECTIONS}{more}")
}

fn loaded(sections: &[(&str, &[(&str, &str)])]) -> LoadedConfig {
    LoadedConfig::new(
        sections
            .iter()
            .map(|(name, options)| {
                let options = options
                    .iter()
                    .map(|(option, value)| ((*option).to_owned(), (*value).to_owned()))
                    .collect();

                ((*name).to_owned(), options)
            })
            .collect(),
    )
}

fn changes(lines: &[ChangedLine]) -> Vec<(LineChange, &str)> {
    lines
        .iter()
        .filter(|line| line.change != LineChange::Kept)
        .map(|line| (line.change, line.text.trim()))
        .collect()
}

#[test]
fn what_klipper_saved_and_every_line_of_the_owner_stay_as_they_are() {
    let mine = "# my printer\r\n[printer]\r\nkinematics: corexy ; fast\r\n\r\n";
    let saved = SAVED.replace('\n', "\r\n");
    let folder = Folder::of(&[(MAIN, &format!("{mine}{saved}"))]);

    let after = folder.with(&folder.plan(None).edits);

    let text = after.text(MAIN);
    let added = text
        .strip_prefix(mine)
        .unwrap()
        .strip_suffix(&saved)
        .unwrap();

    assert!(added.contains("[include tiller-purge.cfg]\r\n"));
    assert!(!text.replace("\r\n", "").contains('\n'));
    assert_eq!(after.look().steps, []);
}

#[test]
fn a_last_line_without_an_end_is_ended_before_anything_follows() {
    let folder = Folder::of(&[(MAIN, "[printer]\nkinematics: corexy")]);

    let after = folder.with(&folder.plan(None).edits);

    assert!(
        after
            .text(MAIN)
            .starts_with("[printer]\nkinematics: corexy\n\n[include tiller-purge.cfg]\n")
    );
    assert_eq!(after.look().steps, []);
}

#[test]
fn sections_and_macros_behind_a_pattern_count_as_there() {
    let folder = Folder::of(&[
        (MAIN, "[include conf.d/*.cfg]\n[printer]\n"),
        ("conf.d/a.cfg", ALL_SECTIONS),
        ("conf.d/purge.cfg", PURGE.contents),
    ]);

    let shown = folder.look();

    assert_eq!(state(&shown), MacrosState::Current);
    assert_eq!(shown.macros[0].path.as_deref(), Some("conf.d/purge.cfg"));
    assert_eq!(shown.macros[0].version, Some(shown.macros[0].latest));
    assert_eq!(shown.steps, []);
    assert!(
        shown
            .sections
            .iter()
            .all(|section| section.state == SectionState::There)
    );
}

#[test]
fn a_file_a_pattern_takes_in_is_not_included_by_name_too() {
    let main = format!("[include *.cfg]\n{ALL_SECTIONS}");
    let folder = Folder::of(&[("sub/printer.cfg", &main)]);
    let around = Surroundings {
        main: "sub/printer.cfg",
        ..nothing_else()
    };

    let broken = folder.plan_with(&around, None).setup;

    assert_eq!(
        broken.notes,
        ["sub/printer.cfg includes itself, so Klipper does not start."]
    );

    let folder = Folder::of(&[("sub/printer.cfg", &main.replace("*.cfg", "tiller-*.cfg"))]);
    let plan = folder.plan_with(&around, None);

    assert_eq!(plan.edits.len(), 1);
    assert_eq!(plan.edits[0].path, "sub/tiller-purge.cfg");
}

#[test]
fn an_older_copy_is_replaced_and_keeps_its_settings() {
    let newer = PURGE.contents.replace("set hop = 2.0", "set hop = 2.5");
    let newer = MacroFile {
        name: PURGE.name,
        contents: newer.leak(),
    };
    let known = [Shipped {
        file: newer,
        versions: OURS_AND_A_NEWER_ONE,
        ..SHIPPED[0]
    }];
    let around = Surroundings {
        shipped: &known,
        ..nothing_else()
    };

    let old = PURGE
        .contents
        .replace("variable_length_mm: 30.0", "variable_length_mm: 40")
        .replace('\n', "\r\n");
    let folder = Folder::of(&[(MAIN, &including("")), (INSTALLED, &old)]);

    let plan = folder.plan_with(&around, None);

    assert_eq!(state(&plan.setup), MacrosState::Older);
    assert_eq!(
        plan.setup.macros[0].words,
        "tiller-purge.cfg is version 1, and 2 is there."
    );
    assert_eq!(offered(&plan.setup), [(StepKind::Update, true)]);
    assert_eq!(
        folder.with(&plan.edits).text(INSTALLED),
        newer
            .contents
            .replace("variable_length_mm: 30.0", "variable_length_mm: 40.0")
    );
}

#[test]
fn an_edited_copy_waits_for_a_yes_and_one_with_other_settings_alone_is_not_edited() {
    let main = including("");
    let edited = PURGE.contents.replace("set hop = 2.0", "set hop = 3.0");
    let tuned = PURGE
        .contents
        .replace("variable_length_mm: 30.0", "variable_length_mm: 45");

    let edited = Folder::of(&[(MAIN, &main), (INSTALLED, &edited)]);
    let tuned = Folder::of(&[(MAIN, &main), (INSTALLED, &tuned)]);

    let shown = edited.plan(None);
    let agreed = edited.plan(Some(&[step(StepKind::ReplaceEdited)]));

    assert_eq!(state(&shown.setup), MacrosState::Edited);
    assert_eq!(offered(&shown.setup), [(StepKind::ReplaceEdited, false)]);
    assert_eq!(shown.edits, []);
    assert_eq!(edited.with(&agreed.edits).text(INSTALLED), PURGE.contents);
    assert_ne!(shown.setup.token, agreed.setup.token);
    assert_eq!(state(&tuned.look()), MacrosState::Current);
}

#[test]
fn a_copy_nobody_includes_is_included_as_it_is() {
    let folder = Folder::of(&[(MAIN, ALL_SECTIONS), (INSTALLED, PURGE.contents)]);

    let plan = folder.plan(None);
    let after = folder.with(&plan.edits);

    assert_eq!(state(&plan.setup), MacrosState::NotIncluded);
    assert_eq!(plan.edits.len(), 1);
    assert_eq!(plan.edits[0].path, MAIN);
    assert_eq!(state(&after.look()), MacrosState::Current);
}

#[test]
fn macros_kept_twice_or_among_others_are_explained_and_left_alone() {
    let main = format!("{}{}", including(""), PURGE.contents);
    let twice = Folder::of(&[(MAIN, &main), (INSTALLED, PURGE.contents)]);
    let among = Folder::of(&[(MAIN, &format!("{ALL_SECTIONS}{}", PURGE.contents))]);

    let twice = twice.look();
    let among = among.look();

    assert_eq!(state(&twice), MacrosState::Twice);
    assert!(
        twice.macros[0]
            .words
            .contains("tiller-purge.cfg and printer.cfg")
    );
    assert_eq!(twice.steps, []);
    assert_eq!(state(&among), MacrosState::AmongOthers);
    assert_eq!(among.steps, []);
}

#[test]
fn a_file_that_cannot_be_read_is_never_taken_for_one_that_lacks_something() {
    let mut folder = Folder::of(&[(
        MAIN,
        "[include *.conf]\n[include /etc/more.cfg]\n[printer]\n",
    )]);

    folder.out_of_reach.insert("mainsail.conf".to_owned());

    let klippers = loaded(&[
        ("printer", &[]),
        ("virtual_sdcard", &[("path", "b")]),
        ("gcode_macro TILLER_PURGE", &[("gcode", "\nG1")]),
    ]);

    let blind = folder.look();
    let told = folder
        .plan_with(
            &Surroundings {
                loaded: Some(&klippers),
                ..nothing_else()
            },
            None,
        )
        .setup;

    assert_eq!(blind.notes.len(), 2);
    assert_eq!(state(&blind), MacrosState::OutOfSight);
    assert_eq!(blind.steps, []);
    assert_eq!(state(&told), MacrosState::OutOfSight);
    assert_eq!(told.sections[0].state, SectionState::There);
    assert_eq!(
        told.steps
            .iter()
            .map(|offered| offered.step.name.as_str())
            .collect::<Vec<_>>(),
        ["pause_resume", "display_status", "exclude_object"]
    );
}

#[test]
fn of_countless_mistakes_the_first_are_told_and_a_file_left_unread_still_counts() {
    let junk = "junk\n".repeat(200_000);
    let wrong = Folder::of(&[(MAIN, &junk)]).look();
    let blind = Folder::of(&[(MAIN, &format!("{junk}[include /etc/more.cfg]\n"))]).look();

    assert_eq!(wrong.notes.len(), 101);
    assert_eq!(
        wrong.notes[0],
        "line 1 of printer.cfg belongs to no section, so Klipper does not start."
    );
    assert_eq!(
        wrong.notes[100],
        "more than 100 things are wrong in the configuration, and the rest is not listed."
    );
    assert_eq!(state(&wrong), MacrosState::Missing);
    assert_eq!(blind.notes, wrong.notes);
    assert_eq!(state(&blind), MacrosState::OutOfSight);
}

#[test]
fn what_cannot_be_changed_is_refused_even_when_it_is_asked_for() {
    let mut folder = Folder::of(&[(MAIN, "[printer]\n")]);

    folder.read_only.insert(MAIN.to_owned());

    let asked = folder
        .look()
        .steps
        .into_iter()
        .map(|offered| offered.step)
        .collect::<Vec<_>>();
    let insisted = folder.plan(Some(&asked));

    assert_eq!(asked.len(), 5);
    assert_eq!(insisted.edits, []);
    assert!(
        insisted
            .setup
            .steps
            .iter()
            .all(|offered| offered.refused.as_deref() == Some("it is read-only"))
    );
}

#[test]
fn a_folder_of_g_code_klipper_would_misread_is_not_written() {
    let folder = Folder::of(&[(MAIN, "[printer]\n")]);

    for gcodes in [None, Some("/srv/#1"), Some("/srv/a\nb"), Some("/srv/a ")] {
        let around = Surroundings {
            gcodes,
            ..nothing_else()
        };

        let shown = folder.plan_with(&around, None).setup;

        assert!(shown.steps[1].refused.is_some(), "{gcodes:?}");
        assert!(!shown.steps[1].is_chosen);
    }
}

#[test]
fn a_restart_is_asked_for_until_klipper_runs_what_is_written() {
    let folder = Folder::of(&[(MAIN, &including("")), (INSTALLED, PURGE.contents)]);
    let old = loaded(&[
        ("virtual_sdcard", &[]),
        ("pause_resume", &[]),
        ("display_status", &[]),
        ("exclude_object", &[]),
        ("gcode_macro TILLER_PURGE", &[("gcode", "\nG1 E5")]),
    ]);
    let around = Surroundings {
        loaded: Some(&old),
        ..nothing_else()
    };

    assert!(folder.plan_with(&around, None).setup.needs_a_restart);
    assert!(!folder.look().needs_a_restart);
}

#[test]
fn the_token_changes_with_the_files_and_with_what_is_asked() {
    let bare = Folder::of(&[(MAIN, "[printer]\n")]);
    let other = Folder::of(&[(MAIN, "[printer]\n\n")]);

    let whole = bare.look();
    let macros_alone = bare.plan(Some(&[step(StepKind::PutInPlace)])).setup;

    assert_eq!(whole.token, bare.look().token);
    assert_ne!(whole.token, other.look().token);
    assert_ne!(whole.token, macros_alone.token);
}

#[test]
fn settings_of_kamp_are_taken_over_later_only_when_asked() {
    let main = including("[include KAMP_Settings.cfg]\n");
    let kamp = "[gcode_macro _KAMP_Settings]\nvariable_purge_amount: 40\n\
                variable_tip_distance: nothing\nvariable_fuzz_amount: 2\ngcode:\n  M118 a\n";

    let folder = Folder::of(&[
        (MAIN, &main),
        (INSTALLED, PURGE.contents),
        ("KAMP_Settings.cfg", kamp),
    ]);
    let around = Surroundings {
        is_set_elsewhere: &|key| key == "length_mm",
        ..nothing_else()
    };

    let shown = folder.plan_with(&around, None).setup;
    let after = folder.with(&folder.plan(Some(&[step(StepKind::TakeKampSettings)])).edits);

    assert_eq!(offered(&shown), [(StepKind::TakeKampSettings, false)]);
    assert!(shown.kamp[0].words.contains("wins in every print"));
    assert!(shown.kamp[1].words.contains("does not take nothing"));
    assert_eq!(shown.kamp[2].becomes, None);
    assert_eq!(
        after.text(INSTALLED),
        PURGE
            .contents
            .replace("variable_length_mm: 30.0", "variable_length_mm: 40.0")
    );
    assert_eq!(after.look().steps, []);
}

#[test]
fn a_copy_of_the_old_file_is_never_read_by_klipper_nor_put_over_another() {
    let copy_in = |main: &str, taken: &[&str]| {
        let config = Folder::of(&[(MAIN, main)]).plan(None).config;

        name_of_the_copy(&config, "sub/a.cfg", "NOW", |name| taken.contains(&name))
    };

    assert_eq!(copy_in("[printer]\n", &[]), "sub/a-NOW.cfg");
    assert_eq!(copy_in("[include sub/*.cfg]\n", &[]), "sub/a-NOW.cfg.old");
    assert_eq!(copy_in("[include sub/*]\n", &[]), "sub/.old-a-NOW.cfg");
    assert_eq!(
        copy_in("[include sub/*]\n", &["sub/.old-a-NOW.cfg"]),
        "sub/.old-a-NOW-2.cfg"
    );
}

#[test]
fn the_lines_for_the_start_of_a_print_go_where_they_belong_in_the_owners_macro() {
    let macro_of = |gcode: &str| format!("[gcode_macro PRINT_START]\ngcode:\n{gcode}");
    let suggested = |more: &str| {
        Folder::of(&[(MAIN, &including(more)), (INSTALLED, PURGE.contents)])
            .look()
            .start_macro
    };

    let usual = suggested(&format!(
        "[bed_mesh]\n{}",
        macro_of("  M190 S60\n  G28\n  M109 S200\n")
    ));
    let without_a_mesh = suggested(&macro_of("  G28\n  M109 S200\n"));
    let ready = suggested(&macro_of("  G28\n  TILLER_PURGE ; mine\n"));
    let none = suggested("");

    assert_eq!(
        changes(&usual.lines),
        [
            (LineChange::Added, "TILLER_MESH"),
            (LineChange::Added, "TILLER_PARK"),
            (LineChange::Added, "TILLER_PURGE"),
        ]
    );
    assert_eq!(usual.path.as_deref(), Some(MAIN));
    assert_eq!(
        changes(&without_a_mesh.lines),
        [
            (LineChange::Added, "TILLER_PARK"),
            (LineChange::Added, "TILLER_PURGE"),
        ]
    );
    assert!(ready.is_ready);
    assert_eq!(ready.lines, []);
    assert!(!none.is_there);
    assert_eq!(none.lines[0].text, "[gcode_macro PRINT_START]");
    assert!(
        none.lines
            .iter()
            .all(|line| line.text.trim() != "TILLER_MESH")
    );
}

#[test]
fn a_file_that_is_not_there_is_told_as_trouble() {
    let shown = Folder::default().look();

    assert_eq!(shown.trouble.as_deref(), Some("printer.cfg is not there"));
    assert_eq!(shown.steps, []);
}

#[test]
fn the_macros_of_the_time_lapse_are_offered_with_their_use_and_written_only_when_asked() {
    let folder = Folder::of(&[(MAIN, "[printer]\n")]);
    let wanted = SetupStep {
        kind: StepKind::PutInPlace,
        name: TIME_LAPSE.to_owned(),
    };

    let shown = folder.plan_with(&all_that_is_shipped(), None);
    let asked = folder.plan_with(&all_that_is_shipped(), Some(std::slice::from_ref(&wanted)));
    let after = folder.with(&asked.edits);

    let offered = shown
        .setup
        .steps
        .iter()
        .find(|offered| offered.step == wanted)
        .unwrap();
    let left = after.plan_with(&all_that_is_shipped(), None).setup;

    assert!(!offered.is_chosen);
    assert!(offered.words.contains("Needed only to park the nozzle"));
    assert!(shown.setup.macros[1].is_optional);
    assert!(!shown.setup.macros[0].is_optional);
    assert!(shown.edits.iter().all(|edit| edit.path != TIME_LAPSE));

    assert_eq!(after.text(TIME_LAPSE), TIMELAPSE.contents);
    assert_eq!(
        after.text(MAIN),
        "[printer]\n\n[include tiller-timelapse.cfg]\n"
    );
    assert_eq!(left.macros[1].state, MacrosState::Current);
    assert!(left.steps.iter().all(|offered| offered.step != wanted));
}

#[test]
fn the_plugins_own_macros_of_the_time_lapse_are_explained_and_never_doubled() {
    let plugins = "[gcode_macro TIMELAPSE_TAKE_FRAME]\ngcode:\n  M400\n\
                   [gcode_macro GET_TIMELAPSE_SETUP]\ngcode:\n  M400\n";
    let folder = Folder::of(&[
        (MAIN, "[include timelapse.cfg]\n"),
        ("timelapse.cfg", plugins),
    ]);

    let shown = folder.plan_with(&all_that_is_shipped(), None).setup;

    assert_eq!(shown.macros[1].state, MacrosState::AmongOthers);
    assert!(
        shown
            .steps
            .iter()
            .all(|offered| offered.step.name != TIME_LAPSE)
    );
}
