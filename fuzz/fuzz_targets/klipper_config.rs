#![no_main]

use std::collections::BTreeSet;

use libfuzzer_sys::fuzz_target;
use tiller_fuzz::MadeUpConfig;
use tiller_macros::WholeConfig;

const MOST_FILES: usize = 512;
const MOST_TOLD: usize = 101;

fuzz_target!(|text: &str| {
    let folder = MadeUpConfig::written_as(text);
    let config = WholeConfig::read(&folder, MadeUpConfig::MAIN);
    let paths = config
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect::<BTreeSet<_>>();

    assert_eq!(paths.len(), config.files.len());
    assert!(paths.len() <= MOST_FILES);
    assert!(config.faults.len() <= MOST_TOLD);
    assert!(
        paths
            .iter()
            .all(|path| *path == MadeUpConfig::MAIN || config.includes(path))
    );

    for found in &config.sections {
        let text = config.file(&found.file).unwrap().text().unwrap();
        let last = text.split(['\r', '\n']).count();
        let mut above = found.section.line;

        assert!(above <= last);

        for option in &found.section.options {
            assert!(option.first_line > above || option.first_line == found.section.line);
            assert!((option.first_line..=last).contains(&option.last_line));

            above = option.last_line;
        }

        let _ = (
            found.section.macro_name(),
            found.section.variables().count(),
        );
    }
});
