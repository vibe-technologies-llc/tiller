use std::collections::VecDeque;

use tiller_protocol::calls::updates::UpdateResponse;

use super::work::Work;
use crate::{Notice, Tone, format, readable::readable};

const LINES_KEPT: usize = 12;
const LONGEST_LINE: usize = 400;
const LONGEST_END: usize = 1_200;
const PROGRESS: &str = "Downloading ";
const TROUBLE: &str = "error";
const NOT_DONE: &str = "Rollback not performed";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Well,
    Undone,
    NotUndone,
    InPart,
    Failed,
    Unseen,
}

#[derive(Clone, Debug)]
pub struct Run {
    application: String,
    number: Option<u64>,
    work: Work,
    lines: VecDeque<String>,
    left_out: usize,
    ending: Option<Ending>,
    last_words: String,
    is_out_of_sight: bool,
}

impl Ending {
    fn told_by(message: &str, line_before: Option<&String>) -> Self {
        let says = |words: &str| message.contains(words);
        let is_trouble = |line: &str| line.to_ascii_lowercase().starts_with(TROUBLE);

        if says(UpdateResponse::NOT_AS_IT_WAS_BEFORE) {
            Self::NotUndone
        } else if says(UpdateResponse::AS_IT_WAS_BEFORE) {
            Self::Undone
        } else if says(UpdateResponse::RECOVERED_IN_PART) {
            Self::InPart
        } else if is_trouble(message)
            || message.starts_with(NOT_DONE)
            || line_before.is_some_and(|line| is_trouble(line))
        {
            Self::Failed
        } else {
            Self::Well
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            Self::Well => Tone::Good,
            Self::Undone | Self::Unseen => Tone::Warning,
            Self::NotUndone | Self::InPart | Self::Failed => Tone::Danger,
        }
    }
}

impl Run {
    pub fn begun_by(told: &UpdateResponse) -> Self {
        Self {
            application: told.application.clone(),
            number: Some(told.proc_id),
            work: Work::told_as(&told.application),
            lines: VecDeque::new(),
            left_out: 0,
            ending: None,
            last_words: String::new(),
            is_out_of_sight: false,
        }
    }

    pub fn is_told_by(&self, told: &UpdateResponse) -> bool {
        self.number == Some(told.proc_id) && self.application == told.application
    }

    pub fn application(&self) -> &str {
        &self.application
    }

    pub fn work(&self) -> &Work {
        &self.work
    }

    pub fn lines(&self) -> impl Iterator<Item = &String> {
        self.lines.iter()
    }

    pub fn left_out(&self) -> usize {
        self.left_out
    }

    pub fn ending(&self) -> Option<Ending> {
        self.ending
    }

    pub fn last_words(&self) -> &str {
        &self.last_words
    }

    pub fn is_out_of_sight(&self) -> bool {
        self.is_out_of_sight
    }

    pub fn is_under_way(&self) -> bool {
        self.ending.is_none()
    }

    pub fn has_really_ended(&self) -> bool {
        self.ending.is_some_and(|ending| ending != Ending::Unseen)
    }

    pub fn says(&mut self, message: &str) {
        self.is_out_of_sight = false;
        self.ending = None;

        for line in message.lines() {
            let line = readable(line, LONGEST_LINE);

            if line.is_empty() {
                continue;
            }

            if self
                .lines
                .back()
                .is_some_and(|last| is_the_same_progress(last, &line))
            {
                self.lines.pop_back();
            }

            self.lines.push_back(line);
        }

        while self.lines.len() > LINES_KEPT {
            self.lines.pop_front();
            self.left_out += 1;
        }
    }

    pub fn ends(&mut self, message: &str) -> Notice {
        let ending = Ending::told_by(message.trim(), self.lines.back());
        let words = message
            .trim()
            .strip_prefix(UpdateResponse::FAILED)
            .unwrap_or(message);

        self.is_out_of_sight = false;
        self.ending = Some(ending);
        self.last_words = match ending {
            Ending::Well => String::new(),
            _ => as_a_sentence(&readable(beyond_the_headline(words), LONGEST_END)),
        };

        Notice {
            title: self.end_in_words(),
            words: match ending {
                Ending::Well => "Its steps are on the Machine page.".to_owned(),
                _ => self.last_words.clone(),
            },
        }
    }

    pub fn fails_after_all(&mut self, words: &str) {
        if self.ending == Some(Ending::Well) {
            self.ending = Some(Ending::Failed);
            self.last_words = as_a_sentence(&readable(words, LONGEST_END));
        }
    }

    pub fn is_lost_sight_of(&mut self) {
        self.is_out_of_sight = self.is_under_way();

        if !self.is_under_way() {
            self.number = None;
        }
    }

    pub fn ended_unseen(&mut self) {
        self.is_out_of_sight = false;
        self.ending = Some(Ending::Unseen);
    }

    pub fn end_in_words(&self) -> String {
        let words = match self.ending {
            None => self.work.under_way(),
            Some(Ending::Well) => self.work.went_well(),
            Some(Ending::Failed) => self.work.failed(),

            Some(Ending::Undone) if self.work == Work::Everything => {
                "the update of everything stopped, and what failed is as it was before".to_owned()
            }

            Some(Ending::NotUndone) if self.work == Work::Everything => {
                "the update of everything stopped, and what failed is not undone".to_owned()
            }

            Some(Ending::Undone) => {
                format!(
                    "{} failed, and all is as it was before",
                    self.work.as_a_thing()
                )
            }

            Some(Ending::NotUndone) => {
                format!("{} failed and is not undone", self.work.as_a_thing())
            }

            Some(Ending::InPart) => {
                format!("{} did not go well in all of it", self.work.as_a_thing())
            }

            Some(Ending::Unseen) => {
                format!("how {} ended was not heard", self.work.as_a_thing())
            }
        };

        capital(&words)
    }
}

pub fn capital(words: &str) -> String {
    let sentence = format::sentence(words);

    sentence.strip_suffix('.').unwrap_or(&sentence).to_owned()
}

fn as_a_sentence(words: &str) -> String {
    match words.trim_end_matches('.') {
        "" => "The server gave no reason.".to_owned(),
        words => format::sentence(words),
    }
}

fn beyond_the_headline(words: &str) -> &str {
    [
        UpdateResponse::NOT_AS_IT_WAS_BEFORE,
        UpdateResponse::AS_IT_WAS_BEFORE,
        UpdateResponse::RECOVERED_IN_PART,
    ]
    .into_iter()
    .find_map(|headline| words.split_once(headline)?.1.strip_prefix(": "))
    .unwrap_or(words)
}

fn is_the_same_progress(last: &str, line: &str) -> bool {
    let what = |line: &str| {
        line.strip_prefix(PROGRESS)
            .and_then(|rest| rest.split_once(": "))
            .map(|(what, _)| what.to_owned())
    };

    what(line).is_some_and(|this| what(last) == Some(this))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(application: &str, lines: &[&str], end: &str) -> Run {
        let mut run = Run::begun_by(&UpdateResponse {
            application: application.to_owned(),
            proc_id: 1,
            ..UpdateResponse::default()
        });

        for line in lines {
            run.says(line);
        }

        run.ends(end);
        run
    }

    #[test]
    fn the_end_is_read_out_of_the_words_of_either_server() {
        let ends = [
            ("klipper", "", "Finished", "Klipper was updated"),
            ("klipper", "", "Update Finished...", "Klipper was updated"),
            (
                "system",
                "",
                "Package update finished...",
                "The packages of the system were updated",
            ),
            (
                "full",
                "",
                "Full Update Complete",
                "The update of everything went through",
            ),
            (
                "rollback_klipper",
                "",
                "Rollback Complete",
                "Klipper went back",
            ),
            (
                "rollback_klipper",
                "",
                "Rollback not performed",
                "Klipper did not go back",
            ),
            (
                "recover_klipper",
                "",
                "Reinstall Complete",
                "Klipper was recovered",
            ),
            (
                "recover_klipper",
                "Error Recovering klipper",
                "Git Clone Error",
                "Klipper was not recovered",
            ),
            (
                "klipper",
                "",
                "Error updating klipper: no",
                "Klipper was not updated",
            ),
            (
                "klipper",
                "",
                "Error: files of the repository were changed: a",
                "Klipper was not updated",
            ),
            (
                "klipper",
                "",
                "Error: klipper is as it was before, since it failed: pip failed",
                "The update of klipper failed, and all is as it was before",
            ),
            (
                "klipper",
                "",
                "Error: klipper failed and is NOT as it was before yet: x. It is tried again. What failed: y",
                "The update of klipper failed and is not undone",
            ),
            (
                "full",
                "",
                "Error: led is as it was before, since it failed: pip failed",
                "The update of everything stopped, and what failed is as it was before",
            ),
            (
                "recover_klipper",
                "",
                "Error: klipper is recovered, but not all that follows went well: x",
                "The recovery of klipper did not go well in all of it",
            ),
            (
                "undo_klipper",
                "",
                "Finished",
                "The update of klipper was undone",
            ),
        ];

        for (application, line, end, words) in ends {
            assert_eq!(
                run(application, &[line], end).end_in_words(),
                words,
                "{end}"
            );
        }
    }

    #[test]
    fn what_the_headline_says_is_not_said_again_below_it() {
        let undone = run(
            "klipper",
            &[],
            "Error: klipper is as it was before, since it failed: pip failed: no route",
        );

        assert_eq!(undone.last_words(), "Pip failed: no route.");
    }

    #[test]
    fn a_download_takes_one_line_and_only_the_last_lines_are_kept() {
        let steps: Vec<_> = (0..20).map(|step| format!("Step {step}")).collect();
        let steps: Vec<_> = steps.iter().map(String::as_str).collect();

        let downloaded = run(
            "mainsail",
            &[
                "Downloading Release...",
                "Downloading mainsail: 1 KiB / 9 KiB [11%]",
                "Downloading mainsail: 9 KiB / 9 KiB [100%]",
            ],
            "Update Finished...",
        );
        let long = run("system", &steps, "done");

        assert_eq!(
            downloaded.lines().collect::<Vec<_>>(),
            [
                "Downloading Release...",
                "Downloading mainsail: 9 KiB / 9 KiB [100%]"
            ]
        );
        assert_eq!(long.left_out(), 8);
        assert_eq!(long.lines().last().unwrap(), "Step 19");
    }
}
