#![no_main]

use libfuzzer_sys::fuzz_target;
use tiller_fuzz::MadeUpConfig;
use tiller_macros::{Plan, SHIPPED, Surroundings, WholeConfig, name_of_the_copy};
use tiller_protocol::calls::macros::SetupStep;

const MAIN: &str = MadeUpConfig::MAIN;

fn plan(folder: &MadeUpConfig, chosen: Option<&[SetupStep]>) -> Plan {
    let around = Surroundings {
        main: MAIN,
        loaded: None,
        gcodes: Some("/srv/gcodes"),
        is_set_elsewhere: &|_| false,
        lacks_module: &|_| false,
        shipped: &SHIPPED,
    };

    Plan::make(folder, &around, chosen)
}

fn ends_a_line(byte: u8) -> bool {
    matches!(byte, b'\r' | b'\n')
}

fn assert_keeps_every_line(before: &[u8], after: &[u8]) {
    let mut kept = after.split_inclusive(|byte| ends_a_line(*byte));

    for line in before.split_inclusive(|byte| ends_a_line(*byte)) {
        assert!(
            kept.any(|kept| kept.trim_ascii_end() == line.trim_ascii_end()),
            "{:?} is gone",
            String::from_utf8_lossy(line)
        );
    }
}

fn sections_of_the_owner(config: &WholeConfig) -> Vec<&str> {
    let is_ours = |file: &str| SHIPPED.iter().any(|shipped| file.ends_with(shipped.name()));

    config
        .sections
        .iter()
        .filter(|found| !is_ours(&found.file))
        .map(|found| found.section.name.as_str())
        .collect()
}

fuzz_target!(|text: &str| {
    let folder = MadeUpConfig::written_as(text);
    let offered = plan(&folder, None);

    let steps = offered
        .setup
        .steps
        .iter()
        .map(|offered| offered.step.clone())
        .collect::<Vec<_>>();

    for chosen in [None, Some(steps.as_slice())] {
        let planned = plan(&folder, chosen);

        if let Some(edit) = planned.edits.iter().find(|edit| edit.path == MAIN) {
            assert_keeps_every_line(edit.before.as_ref().unwrap(), &edit.after);
        }

        let changed = plan(&folder.with(&planned.edits), None);
        let sections = sections_of_the_owner(&changed.config);

        for section in sections_of_the_owner(&planned.config) {
            assert!(sections.contains(&section), "[{section}] is gone");
        }
    }

    name_of_the_copy(&offered.config, MAIN, "20260101_120000", |_| false);
});
