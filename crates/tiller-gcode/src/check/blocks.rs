use super::{
    finding::{Certainty, Place},
    notes::Notes,
    problem::{Problem, TemplateTrouble},
};
use crate::language::{LineState, syntax::Line};

const BEGINS: &[u8] = b"{%";
const ENDS: &str = "end";
const GOES_ON: [&str; 2] = ["else", "elif"];
const LEFT_OUT: &str = "raw";

const NEEDS_AN_END: [&str; 9] = [
    "autoescape",
    "block",
    "call",
    "filter",
    "for",
    "if",
    "macro",
    "raw",
    "with",
];

#[derive(Debug, Default)]
pub struct Blocks {
    open: Vec<(String, Place)>,
    template: Option<Place>,
    is_lost: bool,
}

impl Blocks {
    pub fn line(&mut self, line: &[u8], read: &Line, before: LineState, notes: &mut Notes) {
        let goes_on = before != LineState::MACRO;

        if goes_on && read.after == LineState::MACRO {
            self.template = None;
        }

        for (number, template) in read.templates.iter().enumerate() {
            if goes_on && number == 0 {
                continue;
            }

            let written = &line[template.range.clone()];
            let place = notes.here(template.range.clone());

            if number + 1 == read.templates.len() && read.after != LineState::MACRO {
                self.template = Some(place.clone());
            }

            if let Some(tag) = written.strip_prefix(BEGINS) {
                self.tag(&String::from_utf8_lossy(tag), place, notes);
            }
        }
    }

    fn tag(&mut self, tag: &str, place: Place, notes: &mut Notes) {
        let tag = tag.trim_start_matches(['-', '+']).trim_start();

        let length = tag
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            .count();
        let (name, rest) = tag.split_at(length);

        if name.is_empty() {
            self.is_lost = true;
        }

        if self.is_lost {
            return;
        }

        if let Some(ended) = name.strip_prefix(ENDS) {
            self.end(ended, name, place, notes);
        } else if GOES_ON.contains(&name) {
            if !matches!(self.innermost(), Some("if" | "for" | LEFT_OUT)) {
                self.ends_nothing(name, place, notes);
            }
        } else if self.innermost() != Some(LEFT_OUT) && begins_a_block(name, rest) {
            self.open.push((name.to_owned(), place));
        }
    }

    fn innermost(&self) -> Option<&str> {
        self.open.last().map(|(name, _)| name.as_str())
    }

    fn end(&mut self, ended: &str, written: &str, place: Place, notes: &mut Notes) {
        let innermost = self.innermost();

        if innermost == Some(ended) {
            self.open.pop();
        } else if innermost != Some(LEFT_OUT) {
            self.ends_nothing(written, place, notes);
        }
    }

    fn ends_nothing(&mut self, written: &str, place: Place, notes: &mut Notes) {
        self.is_lost = true;

        broken(
            TemplateTrouble::EndsNothing {
                ending: written.to_owned(),
            },
            place,
            notes,
        );
    }

    pub fn finish(self, notes: &mut Notes) {
        if let Some(place) = self.template {
            broken(TemplateTrouble::NeverClosed, place, notes);
        } else if !self.is_lost {
            for (block, place) in self.open {
                broken(TemplateTrouble::BlockNeverEnds { block }, place, notes);
            }
        }
    }
}

fn begins_a_block(name: &str, rest: &str) -> bool {
    NEEDS_AN_END.contains(&name) || (name == "set" && rest.contains("%}") && !rest.contains('='))
}

fn broken(trouble: TemplateTrouble, place: Place, notes: &mut Notes) {
    notes.add_at(
        Problem::BrokenTemplate(trouble),
        Certainty::Certain,
        Some(place),
        None,
    );
}
