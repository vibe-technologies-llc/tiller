#![no_main]

use std::path::{Component, Path};

use libfuzzer_sys::fuzz_target;
use tiller_client::FilePath;
use tiller_files::{Address, FilesError, RelativePath};

const ROOT: &str = "/srv/gcodes";
const LONGEST_NAME: usize = 255;

fn assert_stays_inside(path: &RelativePath) {
    let joined = Path::new(ROOT).join(path.as_path());

    assert!(joined.starts_with(ROOT));
    assert!(path.as_path().components().all(|component| {
        matches!(component, Component::Normal(name) if name.len() <= LONGEST_NAME)
    }));
    assert!(!path.to_string().contains(['\0', '\\']));
}

fn try_on_the_server(text: &str) {
    let Ok(path) = RelativePath::parse(text) else {
        return;
    };

    assert_stays_inside(&path);

    assert_eq!(RelativePath::parse(&path.to_string()).unwrap(), path);
    assert_eq!(path.components().count(), path.as_path().iter().count());

    let elsewhere = RelativePath::parse("elsewhere").unwrap();
    let below = elsewhere.join(&path);

    assert_stays_inside(&below);

    assert_eq!(
        below.moved_along(&elsewhere, &RelativePath::default()),
        Some(path.clone())
    );

    if let Ok(address) = Address::parse(text) {
        assert_stays_inside(&address.path);

        assert_eq!(address.to_string(), path.to_string());
        assert_eq!(Address::parse(&address.to_string()).unwrap(), address);
    } else {
        assert!(path.is_empty());
    }
}

fn assert_is_a_fit_path(path: &FilePath) {
    assert!(matches!(
        RelativePath::parse(path.as_str()),
        Ok(_) | Err(FilesError::TooLong)
    ));

    assert_eq!(FilePath::parse(path.as_str()).as_ref(), Some(path));
    assert_eq!(
        FilePath::from_an_address(&path.as_an_address()).as_ref(),
        Some(path)
    );
    assert!(path.as_an_address().is_ascii());

    let way = path.way_here();

    assert_eq!(way.last(), Some(path));
    assert!(way.iter().all(|folder| folder.covers(path)));
    assert_eq!(path.parent().is_none(), path.is_root());

    if let Some(parent) = path.parent() {
        assert_eq!(parent.join(path.name()).as_ref(), Some(path));
        assert_eq!(path.beneath(&parent), Some(path.name()));
    }

    let _ = (path.title(), path.has_toolpaths(), path.is_hidden());
}

fuzz_target!(|text: &str| {
    try_on_the_server(text);

    let found = [
        FilePath::parse(text),
        FilePath::from_an_address(text),
        FilePath::of_a_gcode(text).inspect(|path| assert!(path.is_among_gcodes())),
        FilePath::gcodes().join(text),
    ];

    for path in found.iter().flatten() {
        assert_is_a_fit_path(path);
    }
});
