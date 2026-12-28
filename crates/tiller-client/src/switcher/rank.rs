use crate::plain::plain;

const AN_ENDING: char = '.';
const LEAST_INITIALS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Rank {
    Whole,
    Start,
    StartOfAWord,
    Inside,
    Initials,
}

#[derive(Clone, Debug)]
pub(super) struct Wanted {
    words: Vec<String>,
    phrase: String,
    letters: String,
    names_an_ending: bool,
}

impl Wanted {
    pub(super) fn new(typed: &str) -> Self {
        let text = plain(typed);
        let words: Vec<String> = words_of(&text).map(str::to_owned).collect();

        Self {
            phrase: words.join(" "),
            letters: words.concat(),
            names_an_ending: typed.contains(AN_ENDING),
            words,
        }
    }

    pub(super) fn names_an_ending(&self) -> bool {
        self.names_an_ending
    }

    pub(super) fn best_of<'a>(&self, names: impl IntoIterator<Item = &'a str>) -> Option<Rank> {
        names.into_iter().filter_map(|name| self.rank(name)).min()
    }

    fn rank(&self, name: &str) -> Option<Rank> {
        if self.words.is_empty() {
            return None;
        }

        let name = plain(name);
        let parts: Vec<_> = words_of(&name).collect();
        let phrase = parts.join(" ");

        if phrase == self.phrase {
            Some(Rank::Whole)
        } else if phrase.starts_with(&self.phrase) {
            Some(Rank::Start)
        } else if self.words.iter().all(|word| phrase.contains(word.as_str())) {
            let start_words = self
                .words
                .iter()
                .all(|word| parts.iter().any(|part| part.starts_with(word.as_str())));

            Some(if start_words {
                Rank::StartOfAWord
            } else {
                Rank::Inside
            })
        } else {
            self.is_in_the_initials(&parts).then_some(Rank::Initials)
        }
    }

    fn is_in_the_initials(&self, parts: &[&str]) -> bool {
        let mut initials = parts.iter().filter_map(|part| part.chars().next());

        self.letters.chars().count() >= LEAST_INITIALS
            && self
                .letters
                .chars()
                .all(|letter| initials.any(|initial| initial == letter))
    }
}

fn words_of(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
}
