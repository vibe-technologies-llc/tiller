use std::{
    fs,
    path::{Path, PathBuf},
};

const NAMES_THE_CRATE: [&str; 1] = ["runs_the_printer.rs"];

const NEED_KLIPPER_ITSELF: [&str; 6] = [
    "api_error.rs",
    "app.rs",
    "components/printer/passed_through.rs",
    "klippy_socket.rs",
    "print.rs",
    "print/beside.rs",
];

fn sources_in(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .flat_map(|path| {
            if path.is_dir() {
                sources_in(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

fn sources_with(any_of: &[&str]) -> Vec<String> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");

    let mut found = sources_in(&src)
        .into_iter()
        .filter(|path| {
            let text = fs::read_to_string(path).unwrap();

            any_of.iter().any(|name| text.contains(name))
        })
        .map(|path| {
            path.strip_prefix(&src)
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned()
        })
        .collect::<Vec<_>>();

    found.sort();
    found
}

#[test]
fn only_the_seam_names_the_crate_of_klippers_socket() {
    assert_eq!(sources_with(&["tiller_klippy"]), NAMES_THE_CRATE);
}

#[test]
fn only_what_is_klippers_alone_reaches_past_the_seam() {
    assert_eq!(
        sources_with(&["runs_the_printer::", ".klipper()"]),
        NEED_KLIPPER_ITSELF
    );
}
