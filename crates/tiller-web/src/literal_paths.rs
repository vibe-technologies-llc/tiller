use std::{fs, path::Path};

fn is_a_constant_shown_as_text(line: &str) -> bool {
    line.split('>').skip(1).any(|behind| {
        behind.split_once('<').is_some_and(|(text, _)| {
            text.contains("::")
                && text.starts_with(char::is_uppercase)
                && text
                    .chars()
                    .all(|letter| letter.is_alphanumeric() || "_:".contains(letter))
        })
    })
}

fn look_through(folder: &Path, found: &mut Vec<String>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();

        if path.is_dir() {
            look_through(&path, found);
        } else if path.extension().is_some_and(|kind| kind == "rs") {
            let text = fs::read_to_string(&path).unwrap();
            let lines = text
                .lines()
                .filter(|line| is_a_constant_shown_as_text(line));

            found.extend(lines.map(|line| format!("{}: {}", path.display(), line.trim())));
        }
    }
}

#[test]
fn no_page_shows_the_name_of_a_constant_in_place_of_its_words() {
    let mut found = Vec::new();

    look_through(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );

    assert!(is_a_constant_shown_as_text(&format!(
        "<p>{}</p>",
        "Statistics::NONE_ENDED"
    )));
    assert!(!is_a_constant_shown_as_text(
        "<p>{Statistics::NONE_ENDED}</p>"
    ));
    assert_eq!(found, Vec::<String>::new());
}
