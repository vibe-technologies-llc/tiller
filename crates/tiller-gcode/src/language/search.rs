use std::collections::{BTreeMap, HashMap};

use super::{own::OwnInstruction, reference::Instruction};

const NAME: u32 = 7;
const WHOLE_NAME: u32 = 60;
const PHRASE: u32 = 10;
const SUMMARY: u32 = 5;
const PARAMETER_NAME: u32 = 4;
const MEANING: u32 = 2;
const DETAILS: u32 = 1;

const EXACT: u32 = 16;
const BEGINNING: u32 = 10;
const ONE_TYPO: u32 = 9;
const TWO_TYPOS: u32 = 6;

const WHOLE_PHRASE_BONUS: u32 = 1200;
const PART_OF_A_PHRASE_BONUS: u32 = 400;
const FOREIGN_SHARE: (u32, u32) = (2, 5);

const SHORTEST_BEGINNING: usize = 3;
const LENGTH_FOR_A_TYPO: usize = 4;
const LENGTH_FOR_TWO_TYPOS: usize = 8;
const LONGEST_WORD: usize = 32;
const MOST_WORDS: usize = 12;
const SHORTEST_STEM: usize = 3;
const RARITY_STEPS: usize = 8;

const ENDINGS: [&str; 9] = ["ings", "ing", "ions", "ion", "ers", "ed", "es", "s", "e"];

const SAME_WORDS: [&str; 25] = [
    "nozzle hotend extruder tip",
    "bed plate platform heatbed buildplate",
    "stop halt kill panic",
    "cancel abort terminate",
    "mesh level levelling bedlevel tram tramming",
    "speed feed feedrate velocity fast",
    "fan blower ventilator",
    "motor stepper",
    "heat warm",
    "temperature temp degree celsius hot",
    "turn switch",
    "off disable deactivate",
    "on enable activate",
    "move go travel drive",
    "position place location coordinates",
    "filament material",
    "light lamp",
    "message text",
    "offset shift",
    "resume continue unpause",
    "calibrate tune",
    "acceleration accel",
    "vibration shaking",
    "configuration config settings",
    "firmware klipper",
];

const LITTLE_WORDS: [&str; 36] = [
    "a", "an", "and", "are", "be", "by", "can", "do", "does", "for", "from", "how", "i", "in",
    "is", "it", "its", "me", "my", "of", "please", "so", "some", "that", "the", "then", "there",
    "this", "to", "until", "up", "want", "what", "when", "with", "you",
];

#[derive(Debug)]
struct Word {
    text: String,
    means: usize,
}

#[derive(Debug)]
struct Subject {
    phrases: Vec<Vec<usize>>,
    is_foreign: bool,
}

#[derive(Debug)]
pub struct Index {
    words: Vec<Word>,
    places: Vec<Vec<(usize, u32)>>,
    subjects: Vec<Subject>,
}

#[derive(Default)]
struct Builder {
    canonical: HashMap<String, String>,
    numbers: BTreeMap<String, usize>,
    places: Vec<BTreeMap<usize, u32>>,
    subjects: Vec<Subject>,
}

impl Builder {
    fn new() -> Self {
        let canonical = SAME_WORDS
            .iter()
            .flat_map(|group| {
                let first = stem(group.split(' ').next().unwrap_or_default());

                group
                    .split(' ')
                    .map(move |word| (stem(word), first.clone()))
            })
            .collect();

        Self {
            canonical,
            ..Self::default()
        }
    }

    fn number_of(&mut self, word: &str) -> usize {
        let word = stem(word);
        let word = self.canonical.get(&word).cloned().unwrap_or(word);
        let next = self.numbers.len();

        let number = *self.numbers.entry(word).or_insert(next);

        if number == next {
            self.places.push(BTreeMap::new());
        }

        number
    }

    fn add(&mut self, text: &str, weight: u32) -> Vec<usize> {
        let subject = self.subjects.len();

        words_of(text)
            .into_iter()
            .map(|word| {
                let number = self.number_of(&word);
                let known = self.places[number].entry(subject).or_insert(0);

                *known = weight.max(*known);
                number
            })
            .collect()
    }

    fn add_known(&mut self, known: &Instruction) {
        let is_spelled = known.name.contains('_');

        self.add(known.name, if is_spelled { NAME } else { WHOLE_NAME });
        self.add(known.summary, SUMMARY);
        self.add(known.details, DETAILS);
        self.add(known.instead, DETAILS);

        for parameter in known.parameters() {
            self.add(parameter.name, PARAMETER_NAME);
            self.add(parameter.meaning, MEANING);
        }

        let mut phrases: Vec<_> = known
            .words
            .split('|')
            .filter(|phrase| !phrase.is_empty())
            .map(|phrase| self.add(phrase, PHRASE))
            .collect();

        if is_spelled {
            phrases.push(self.add(known.name, NAME));
        }

        self.finish(phrases, !known.is_taken_by_klipper());
    }

    fn add_own(&mut self, own: &OwnInstruction) {
        let name = self.add(&own.name, PHRASE);

        let help = self.add(own.summary(), SUMMARY);

        for parameter in &own.parameters {
            self.add(&parameter.name, PARAMETER_NAME);
        }

        self.finish(vec![name, help], false);
    }

    fn finish(&mut self, phrases: Vec<Vec<usize>>, is_foreign: bool) {
        self.subjects.push(Subject {
            phrases,
            is_foreign,
        });
    }

    fn build(self) -> Index {
        let aliases = self.canonical.iter().filter_map(|(word, first)| {
            Some(Word {
                text: word.clone(),
                means: *self.numbers.get(first)?,
            })
        });

        let plain = self.numbers.iter().map(|(word, number)| Word {
            text: word.clone(),
            means: *number,
        });

        let mut words: Vec<_> = plain.chain(aliases).collect();

        words
            .sort_unstable_by(|one, other| (&one.text, one.means).cmp(&(&other.text, other.means)));
        words.dedup_by(|one, other| one.text == other.text && one.means == other.means);

        Index {
            words,
            places: self
                .places
                .into_iter()
                .map(|places| places.into_iter().collect())
                .collect(),
            subjects: self.subjects,
        }
    }
}

impl Index {
    pub fn of(known: &[&'static Instruction], own: &[OwnInstruction]) -> Self {
        let mut builder = Builder::new();

        for known in known {
            builder.add_known(known);
        }

        for own in own {
            builder.add_own(own);
        }

        builder.build()
    }

    pub fn find(&self, asked: &str, at_most: usize) -> Vec<usize> {
        let asked = self.worth_asking(asked);
        let mut scores = vec![0u32; self.subjects.len()];
        let mut matched = vec![0u32; self.subjects.len()];
        let mut meant = Vec::with_capacity(asked.len());

        for word in &asked {
            let likenesses = self.likenesses(word);
            let mut best = vec![0u32; self.subjects.len()];

            for (number, likeness) in &likenesses {
                let rarity = self.rarity(*number);

                for (subject, weight) in &self.places[*number] {
                    best[*subject] = best[*subject].max(weight * likeness * rarity);
                }
            }

            for (subject, score) in best.into_iter().enumerate().filter(|(_, score)| *score > 0) {
                scores[subject] += score;
                matched[subject] += 1;
            }

            meant.push(likenesses);
        }

        let mut found: Vec<(u32, usize)> = scores
            .into_iter()
            .enumerate()
            .filter(|(_, score)| *score > 0)
            .map(|(subject, score)| {
                let all = u32::try_from(asked.len()).unwrap_or(1);
                let share = score * matched[subject] * matched[subject] / (all * all);
                let score = share + self.bonus(subject, &meant);

                if self.subjects[subject].is_foreign {
                    (score * FOREIGN_SHARE.0 / FOREIGN_SHARE.1, subject)
                } else {
                    (score, subject)
                }
            })
            .collect();

        found.sort_unstable_by(|one, other| other.0.cmp(&one.0).then(one.1.cmp(&other.1)));
        found.truncate(at_most);

        found.into_iter().map(|(_, subject)| subject).collect()
    }

    fn worth_asking(&self, asked: &str) -> Vec<String> {
        let words = words_of(asked);
        let is_known = |word: &String| {
            self.words
                .binary_search_by(|known| known.text.as_str().cmp(word))
                .is_ok()
        };

        let mut stems: Vec<_> = words
            .iter()
            .map(|word| stem(word))
            .filter(|word| !word.bytes().all(|byte| byte.is_ascii_digit()) || is_known(word))
            .take(MOST_WORDS)
            .collect();

        stems.dedup();
        stems
    }

    fn likenesses(&self, word: &str) -> Vec<(usize, u32)> {
        let mut found: Vec<(usize, u32)> = self
            .words
            .iter()
            .filter_map(|known| Some((known.means, likeness(word, &known.text)?)))
            .collect();

        let best = found
            .iter()
            .map(|(_, likeness)| *likeness)
            .max()
            .unwrap_or_default();

        if best > BEGINNING {
            found.retain(|(_, likeness)| *likeness >= BEGINNING);
        }

        found
    }

    fn rarity(&self, number: usize) -> u32 {
        let known_in = self.places[number].len().max(1);

        1 + (self.subjects.len() * RARITY_STEPS / known_in)
            .max(1)
            .ilog2()
    }

    fn bonus(&self, subject: usize, meant: &[Vec<(usize, u32)>]) -> u32 {
        let how_well = |word: usize| {
            meant
                .iter()
                .flatten()
                .filter(|(number, _)| *number == word)
                .map(|(_, likeness)| *likeness)
                .max()
        };

        self.subjects[subject]
            .phrases
            .iter()
            .filter_map(|phrase| {
                let is_all_there = meant
                    .iter()
                    .all(|likely| likely.iter().any(|(number, _)| phrase.contains(number)));

                if !is_all_there || phrase.is_empty() {
                    return None;
                }

                let covered: Vec<_> = phrase.iter().filter_map(|word| how_well(*word)).collect();
                let likeness = covered.iter().copied().min()?;

                let bonus = if covered.len() == phrase.len() {
                    WHOLE_PHRASE_BONUS
                } else {
                    PART_OF_A_PHRASE_BONUS
                };

                Some(bonus * likeness / EXACT)
            })
            .max()
            .unwrap_or_default()
    }
}

fn words_of(text: &str) -> Vec<String> {
    let every: Vec<_> = text
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| {
            word.chars()
                .take(LONGEST_WORD)
                .collect::<String>()
                .to_lowercase()
        })
        .collect();

    let telling: Vec<_> = every
        .iter()
        .filter(|word| !LITTLE_WORDS.contains(&word.as_str()))
        .cloned()
        .collect();

    if telling.is_empty() { every } else { telling }
}

fn stem(word: &str) -> String {
    let has_a_digit = word.bytes().any(|byte| byte.is_ascii_digit());

    if has_a_digit || word.ends_with("ss") || word.ends_with("eed") {
        return word.to_owned();
    }

    let short = ENDINGS
        .iter()
        .filter_map(|ending| word.strip_suffix(ending))
        .find(|short| short.chars().count() >= SHORTEST_STEM)
        .unwrap_or(word);

    let mut letters = short.chars();

    let last = letters.next_back();
    let without_the_last = letters.as_str();

    let doubled = last == letters.next_back()
        && short.len() < word.len()
        && short.chars().count() > SHORTEST_STEM
        && !short.ends_with("ss")
        && !short.ends_with("ll");

    if doubled { without_the_last } else { short }.to_owned()
}

fn likeness(asked: &str, known: &str) -> Option<u32> {
    if asked == known {
        return Some(EXACT);
    }

    let length = asked.chars().count();

    if length >= SHORTEST_BEGINNING && known.starts_with(asked) {
        return Some(BEGINNING);
    }

    let is_a_code = asked.bytes().any(|byte| byte.is_ascii_digit());

    if is_a_code || length < LENGTH_FOR_A_TYPO {
        return None;
    }

    let allowed = if length >= LENGTH_FOR_TWO_TYPOS { 2 } else { 1 };

    match typos_between(asked, known, allowed)? {
        0 | 1 => Some(ONE_TYPO),
        _ => Some(TWO_TYPOS),
    }
}

pub fn typos_between(one: &str, other: &str, allowed: usize) -> Option<usize> {
    let one: Vec<char> = one.chars().collect();
    let other: Vec<char> = other.chars().collect();

    if one.len().abs_diff(other.len()) > allowed {
        return None;
    }

    let mut before_last: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=other.len()).collect();

    for (row, letter) in one.iter().enumerate() {
        let mut current = vec![row + 1];

        for (column, known) in other.iter().enumerate() {
            let replaced = last[column] + usize::from(letter != known);
            let mut fewest = replaced.min(last[column + 1] + 1).min(current[column] + 1);

            let is_swapped =
                row > 0 && column > 0 && *letter == other[column - 1] && one[row - 1] == *known;

            if is_swapped {
                fewest = fewest.min(before_last[column - 1] + 1);
            }

            current.push(fewest);
        }

        before_last = std::mem::replace(&mut last, current);
    }

    last.last().copied().filter(|typos| *typos <= allowed)
}
