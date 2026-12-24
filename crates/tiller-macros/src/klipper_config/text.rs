use super::{
    lines::lines_of,
    section::{OptionText, Section},
};

const INCLUDE: &str = "include ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Section(Section),
    Include { spec: String, line: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFault {
    OutsideOfSections { line: usize },
    WithoutAValue { line: usize },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConfigText {
    pub items: Vec<Item>,
    pub faults: Vec<TextFault>,
}

impl ConfigText {
    pub fn read(text: &str) -> Self {
        let mut read = Self::default();
        let mut inside = false;
        let mut indent = None;

        for (index, line) in lines_of(text).enumerate() {
            let number = index + 1;
            let spoken = without_comment(line.text);
            let value = spoken.trim();

            if let Some(spec) = included_by(spoken) {
                read.items.push(Item::Include {
                    spec: spec.to_owned(),
                    line: number,
                });
                inside = false;
                indent = None;
                continue;
            }

            let section = read.last_section().filter(|_| inside);
            let depth = spoken.len() - spoken.trim_start().len();

            if value.is_empty() {
                let is_empty = without_hash(line.text).trim().is_empty();

                if let Some(option) = section.and_then(|section| section.options.last_mut())
                    && is_empty
                {
                    option.lines.push(String::new());
                }

                continue;
            }

            if indent.is_some_and(|indent| depth > indent)
                && let Some(option) = section.and_then(|section| section.options.last_mut())
            {
                option.lines.push(value.to_owned());
                option.last_line = number;
                continue;
            }

            indent = Some(depth);

            if let Some(name) = header_of(value) {
                read.items.push(Item::Section(Section {
                    name: name.to_owned(),
                    line: number,
                    options: Vec::new(),
                }));
                inside = true;
                continue;
            }

            let section = read.last_section().filter(|_| inside);

            match (section, value.split_once(['=', ':'])) {
                (None, _) => read
                    .faults
                    .push(TextFault::OutsideOfSections { line: number }),

                (Some(_), None) => read.faults.push(TextFault::WithoutAValue { line: number }),

                (Some(section), Some((name, value))) => section.options.push(OptionText {
                    name: name.trim_end().to_lowercase(),
                    lines: vec![value.trim().to_owned()],
                    first_line: number,
                    last_line: number,
                }),
            }
        }

        read
    }

    fn last_section(&mut self) -> Option<&mut Section> {
        match self.items.last_mut()? {
            Item::Section(section) => Some(section),
            Item::Include { .. } => None,
        }
    }
}

pub fn without_comment(line: &str) -> &str {
    let line = without_hash(line);

    let comment = line.match_indices(';').find(|(at, _)| {
        line[..*at]
            .chars()
            .next_back()
            .is_none_or(char::is_whitespace)
    });

    comment.map_or(line, |(at, _)| &line[..at])
}

fn without_hash(line: &str) -> &str {
    line.split('#').next().unwrap_or_default()
}

fn header_of(line: &str) -> Option<&str> {
    let inside = line.strip_prefix('[')?;
    let name = &inside[..inside.rfind(']')?];

    (!name.is_empty()).then_some(name)
}

fn included_by(line: &str) -> Option<&str> {
    Some(header_of(line)?.strip_prefix(INCLUDE)?.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sections(text: &str) -> Vec<(String, Vec<(String, String)>)> {
        ConfigText::read(text)
            .items
            .into_iter()
            .map(|item| match item {
                Item::Include { spec, .. } => (format!("include {spec}"), Vec::new()),

                Item::Section(section) => (
                    section.name.clone(),
                    section
                        .options
                        .iter()
                        .map(|option| (option.name.clone(), option.value()))
                        .collect(),
                ),
            })
            .collect()
    }

    fn option(name: &str, value: &str) -> (String, String) {
        (name.to_owned(), value.to_owned())
    }

    #[test]
    fn options_comments_and_lines_that_go_on_are_read_as_klipper_reads_them() {
        let text = "# [no]\r\n[fan] # yes\r\npin: PA8 ; cooling\r\nPWM = True\r\n\
                    [gcode_macro M600]\ngcode:\n  {% if a %}\n\n  ; c\n    PAUSE X=10 # [here]\n  [not_one]\n\
                    speed:  a;b\n;[neither]\n\n  [indented]\nx: 1\n";

        assert_eq!(
            sections(text),
            [
                (
                    "fan".to_owned(),
                    vec![option("pin", "PA8"), option("pwm", "True")]
                ),
                (
                    "gcode_macro M600".to_owned(),
                    vec![
                        option("gcode", "{% if a %}\n\nPAUSE X=10\n[not_one]"),
                        option("speed", "a;b\n\n[indented]"),
                        option("x", "1"),
                    ]
                ),
            ]
        );
    }

    #[test]
    fn an_include_ends_the_section_before_it() {
        let read = ConfigText::read("[fan]\npin: a\n[include x*.cfg]\nspeed: 1\n[mcu]\nserial\n");

        assert_eq!(
            read.items[1],
            Item::Include {
                spec: "x*.cfg".to_owned(),
                line: 3
            }
        );
        assert_eq!(
            read.faults,
            [
                TextFault::OutsideOfSections { line: 4 },
                TextFault::WithoutAValue { line: 6 }
            ]
        );
    }
}
