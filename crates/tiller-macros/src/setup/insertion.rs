use crate::klipper_config::{ConfigText, Item, Line, lines_of};

pub fn with_added(text: &str, include: Option<&str>, sections: &[Vec<String>]) -> String {
    let ending = ending_of(text);
    let lines = lines_of(text)
        .take_while(|line| !line.was_saved_by_klipper())
        .collect::<Vec<_>>();
    let included = include.map(|name| format!("[include {name}]"));

    let last_include = last_include(text, &lines);
    let (beside, own_paragraph) = match (included, last_include) {
        (Some(included), Some(line)) => (Some((line.end, included)), None),
        (included, _) => (None, included.map(|included| vec![included])),
    };

    let paragraphs = own_paragraph
        .iter()
        .chain(sections)
        .map(|lines| lines.join(ending))
        .collect::<Vec<_>>()
        .join(&ending.repeat(2));

    let end = lines
        .iter()
        .rfind(|line| !line.is_blank())
        .map_or(0, |line| line.end);

    let mut written = String::with_capacity(text.len() + paragraphs.len() + 128);

    match beside {
        Some((after, included)) => {
            written.push_str(&text[..after]);
            end_the_line(&mut written, ending);
            written.push_str(&included);
            written.push_str(ending);
            written.push_str(&text[after..end]);
        }

        None => written.push_str(&text[..end]),
    }

    if paragraphs.is_empty() {
        written.push_str(&text[end..]);
        return written;
    }

    if !written.is_empty() {
        end_the_line(&mut written, ending);
        written.push_str(ending);
    }

    written.push_str(&paragraphs);
    written.push_str(ending);

    let is_followed_at_once = lines_of(&text[end..])
        .next()
        .is_some_and(|line| !line.is_blank());

    if is_followed_at_once {
        written.push_str(ending);
    }

    written.push_str(&text[end..]);
    written
}

fn ending_of(text: &str) -> &'static str {
    match lines_of(text).next() {
        Some(line) if text[line.start..line.end].ends_with("\r\n") => "\r\n",
        _ => "\n",
    }
}

fn end_the_line(text: &mut String, ending: &str) {
    if !text.ends_with('\n') {
        text.push_str(ending);
    }
}

fn last_include<'t>(text: &str, lines: &[Line<'t>]) -> Option<Line<'t>> {
    let number = ConfigText::read(text)
        .items
        .iter()
        .rev()
        .find_map(|item| match item {
            Item::Include { line, .. } => Some(*line),
            Item::Section(_) => None,
        })?;

    lines.get(number - 1).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVED: &str = "#*# <---------------------- SAVE_CONFIG ---------------------->\n\
                         #*# DO NOT EDIT THIS BLOCK OR BELOW. The contents are auto-generated.\n\
                         #*#\n#*# [bed_mesh default]\n#*# version = 1\n";

    fn both(text: &str) -> String {
        with_added(
            text,
            Some("t.cfg"),
            &[
                vec!["[a]".to_owned()],
                vec!["[b]".to_owned(), "c: 1".to_owned()],
            ],
        )
    }

    #[test]
    fn what_is_added_stands_before_what_klipper_saved_and_changes_nothing_else() {
        let added = "\n[include t.cfg]\n\n[a]\n\n[b]\nc: 1\n";

        assert_eq!(both(""), added.trim_start());
        assert_eq!(both("[fan]\npin: x"), format!("[fan]\npin: x\n{added}"));
        assert_eq!(
            both(&format!("[fan]\npin: x\n\n\n{SAVED}")),
            format!("[fan]\npin: x\n{added}\n\n{SAVED}")
        );
        assert_eq!(
            both(&format!("[fan]\n{SAVED}")),
            format!("[fan]\n{added}\n{SAVED}")
        );
    }

    #[test]
    fn an_include_goes_under_the_last_one_in_the_files_own_line_ending() {
        assert_eq!(
            both("[include a.cfg]\r\n[include b.cfg] # mine\r\n[fan]\r\npin: x\r\n"),
            "[include a.cfg]\r\n[include b.cfg] # mine\r\n[include t.cfg]\r\n[fan]\r\npin: x\r\n\
             \r\n[a]\r\n\r\n[b]\r\nc: 1\r\n"
        );
        assert_eq!(
            with_added("[include a.cfg]", Some("t.cfg"), &[]),
            "[include a.cfg]\n[include t.cfg]\n"
        );
    }

    #[test]
    fn a_line_ended_by_a_bare_return_is_a_line_of_its_own() {
        assert_eq!(
            with_added("[include a.cfg]\rx: 1\n", Some("t.cfg"), &[]),
            "[include a.cfg]\r\n[include t.cfg]\nx: 1\n"
        );
    }
}
