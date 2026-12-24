mod completion;
mod vocabulary;

use std::ops::Range;

pub(crate) use self::completion::best;
use self::completion::completions;
pub use self::{completion::Completion, vocabulary::Vocabulary};

const LINE_BREAK: &str = "\n";
const LINE_BREAK_AS_SHOWN: &str = "↲";
const HOW_TO_CHOOSE: &str = "Arrow down to choose.";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandLine {
    text: String,
    cursor: usize,
    recalled: Option<Recalled>,
    completions: Vec<Completion>,
    reached: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Recalled {
    lines: Vec<String>,
    at: usize,
    draft: String,
}

impl Recalled {
    fn newest(vocabulary: &Vocabulary, draft: &str) -> Option<Self> {
        let mut lines: Vec<_> = vocabulary
            .typed()
            .iter()
            .map(|line| CommandLine::in_one_line(line))
            .collect();

        lines.dedup();

        if lines.last().is_some_and(|last| last == draft) {
            lines.pop();
        }

        Some(Self {
            at: lines.len().checked_sub(1)?,
            lines,
            draft: draft.to_owned(),
        })
    }
}

impl CommandLine {
    pub const LABEL: &str = "Command";
    pub const PLACEHOLDER: &str = "G-code or a macro";
    pub const SEND: &str = "Send";
    pub const SUGGESTIONS: &str = "Suggestions";

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn completions(&self) -> &[Completion] {
        &self.completions
    }

    pub fn reached(&self) -> Option<usize> {
        self.reached
    }

    pub fn in_one_line(text: &str) -> String {
        text.trim_end()
            .replace("\r\n", LINE_BREAK)
            .replace(['\r', '\n'], LINE_BREAK_AS_SHOWN)
    }

    pub fn in_words(&self) -> Option<String> {
        let count = match self.completions.len() {
            0 => return None,
            1 => "1 suggestion".to_owned(),
            count => format!("{count} suggestions"),
        };

        Some(format!("{count}. {HOW_TO_CHOOSE}"))
    }

    pub fn typed(&mut self, text: &str, cursor: usize, vocabulary: &Vocabulary) {
        text.clone_into(&mut self.text);
        self.cursor = text.floor_char_boundary(cursor);
        self.recalled = None;
        self.suggest(vocabulary);
    }

    pub fn put(&mut self, text: &str) {
        self.write(Self::in_one_line(text));
        self.recalled = None;
    }

    pub fn up(&mut self, vocabulary: &Vocabulary) {
        match self.reached {
            Some(reached) => self.reached = reached.checked_sub(1),
            None => self.recall_an_older_line(vocabulary),
        }
    }

    pub fn down(&mut self, vocabulary: &Vocabulary) {
        if self.completions.is_empty() {
            self.recall_a_newer_line(vocabulary);
        } else {
            let next = self.reached.map_or(0, |reached| reached + 1);

            self.reached = Some(next.min(self.completions.len() - 1));
        }
    }

    pub fn close(&mut self) -> bool {
        let was_open = !self.completions.is_empty();

        self.completions.clear();
        self.reached = None;
        was_open
    }

    pub fn complete(&mut self, vocabulary: &Vocabulary) -> bool {
        self.take(self.reached.unwrap_or_default(), vocabulary)
    }

    pub fn take(&mut self, index: usize, vocabulary: &Vocabulary) -> bool {
        let Some(Completion {
            replaces, writes, ..
        }) = self.completions.get(index).cloned()
        else {
            return false;
        };

        let cursor = replaces.start + writes.len();

        self.text.replace_range(replaces, &writes);
        self.cursor = cursor;
        self.recalled = None;
        self.suggest_what_follows(vocabulary);

        true
    }

    pub fn enter(&mut self, vocabulary: &Vocabulary) -> Option<String> {
        if let Some(reached) = self.reached {
            self.take(reached, vocabulary);
            return None;
        }

        self.close();

        (!self.text.trim().is_empty()).then(|| self.text.replace(LINE_BREAK_AS_SHOWN, LINE_BREAK))
    }

    pub fn sent(&mut self) {
        *self = Self::default();
    }

    fn write(&mut self, text: String) {
        self.cursor = text.len();
        self.text = text;
        self.close();
    }

    fn suggest(&mut self, vocabulary: &Vocabulary) {
        self.completions = completions(&self.text, self.cursor, vocabulary);
        self.reached = None;
    }

    fn suggest_what_follows(&mut self, vocabulary: &Vocabulary) {
        self.close();

        if self.text[..self.cursor].ends_with(' ') {
            self.suggest(vocabulary);
        }
    }

    fn recall_an_older_line(&mut self, vocabulary: &Vocabulary) {
        let older = self.recalled.take().map(|recalled| Recalled {
            at: recalled.at.saturating_sub(1),
            ..recalled
        });
        let recalled = older.or_else(|| Recalled::newest(vocabulary, &self.text));

        if let Some(recalled) = recalled {
            self.write(recalled.lines[recalled.at].clone());
            self.recalled = Some(recalled);
        }
    }

    fn recall_a_newer_line(&mut self, vocabulary: &Vocabulary) {
        let Some(mut recalled) = self.recalled.take() else {
            return;
        };

        recalled.at += 1;

        if let Some(line) = recalled.lines.get(recalled.at) {
            self.write(line.clone());
            self.recalled = Some(recalled);
        } else {
            self.write(recalled.draft);
            self.suggest(vocabulary);
        }
    }
}

fn word_around(line: &str, cursor: usize) -> Range<usize> {
    let is_a_gap = |character: char| character.is_whitespace();
    let start = line[..cursor].rfind(is_a_gap).map_or(0, |gap| {
        gap + line[gap..].chars().next().map_or(0, char::len_utf8)
    });
    let end = line[cursor..]
        .find(is_a_gap)
        .map_or(line.len(), |gap| cursor + gap);

    start..end
}

#[cfg(test)]
mod tests;
