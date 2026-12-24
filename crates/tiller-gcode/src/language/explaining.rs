use std::ops::Range;

use super::{
    colouring::{Meaning, meaning_of_comment, meaning_of_value},
    line_state::{Inside, LineState},
    marks::{self, Mark},
    phrases::{self, Value, Values},
    reference::{Absent, Entry, Family, Instruction, Parameter, Reference},
    syntax::{self, Form, Line, Statement, Word},
    units::{self, Unit},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParameterHere {
    pub name: String,
    pub meaning: String,
    pub unit: Unit,
    pub without_it: Option<String>,
    pub value: Option<String>,
    pub in_words: Option<String>,
    pub range: Option<Range<usize>>,
    pub is_known: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Explanation {
    pub range: Range<usize>,
    pub about: Meaning,
    pub title: String,
    pub summary: String,
    pub here: Option<String>,
    pub details: String,
    pub instead: Option<String>,
    pub needs: Option<String>,
    pub trouble: Option<String>,
    pub parameters: Vec<ParameterHere>,
    pub is_known: bool,
}

impl Explanation {
    fn new(range: Range<usize>, about: Meaning, title: &str, summary: &str) -> Self {
        Self {
            range,
            about,
            title: title.to_owned(),
            summary: summary.to_owned(),
            here: None,
            details: String::new(),
            instead: None,
            needs: None,
            trouble: None,
            parameters: Vec::new(),
            is_known: true,
        }
    }
}

impl Reference {
    pub fn explain(&self, line: &[u8], before: LineState, at: usize) -> Option<Explanation> {
        if let Inside::Configuration(_) = before.0 {
            if line.starts_with(b"#*#") {
                return Some(Explanation::new(
                    0..line.len(),
                    Meaning::Autosave,
                    "Saved by Klipper",
                    "Leave this block to Klipper. SAVE_CONFIG writes it again.",
                ));
            }

            let (start, state) = before.gcode_in(str::from_utf8(line).ok()?)?;

            let mut explained = self.explain(&line[start..], state, at.checked_sub(start)?)?;

            explained.range = start + explained.range.start..start + explained.range.end;

            for parameter in &mut explained.parameters {
                if let Some(range) = &mut parameter.range {
                    *range = start + range.start..start + range.end;
                }
            }

            return Some(explained);
        }

        let read = Line::read(line, before);

        if let Some(template) = read
            .templates
            .iter()
            .find(|template| template.range.contains(&at))
        {
            let mut explained = Explanation::new(
                template.range.clone(),
                Meaning::Template,
                "Template",
                "Worked out by Klipper when the macro runs, before any of it is carried out",
            );

            "The whole macro is worked out first, so a value read here is the one from before its first line."
                .clone_into(&mut explained.details);

            return Some(explained);
        }

        if let Some(start) = read.comment
            && at >= start
        {
            return Some(explain_comment(line, &read, start, before));
        }

        let statement = read
            .statements
            .iter()
            .rfind(|statement| statement.range.start <= at)?;

        Some(self.explain_in(line, &read, statement, at))
    }

    fn explain_in(
        &self,
        line: &[u8],
        read: &Line,
        statement: &Statement,
        at: usize,
    ) -> Explanation {
        let holds = |range: &Range<usize>| range.start <= at && at <= range.end;

        if let Some(number) = statement
            .number
            .as_ref()
            .filter(|number| number.contains(&at))
        {
            return Explanation::new(
                number.clone(),
                Meaning::LineNumber,
                &shown(line, number),
                "The number of the line, for sending G-code over a cable. Klipper passes over it",
            );
        }

        if let Some(checksum) = statement
            .checksum
            .as_ref()
            .filter(|checksum| holds(checksum))
        {
            return Explanation::new(
                checksum.clone(),
                Meaning::Checksum,
                &shown(line, checksum),
                "A sum over the line, to notice errors on a cable. Klipper does not check it",
            );
        }

        let entry = self.entry_of(line, statement);
        let word = statement.words.iter().find(|word| holds(&word.range));

        if let Some(word) = word
            && !statement.name.contains(&at)
        {
            return explain_word(line, read, statement, entry, word);
        }

        if let Some(text) = statement.text.as_ref().filter(|text| holds(text))
            && !text.is_empty()
            && !holds(&statement.name)
        {
            return explain_text(line, statement, entry, text);
        }

        self.explain_statement(line, read, statement, entry)
    }

    fn explain_statement(
        &self,
        line: &[u8],
        read: &Line,
        statement: &Statement,
        entry: Option<Entry<'_>>,
    ) -> Explanation {
        let written = shown(line, &statement.name);
        let title = written.to_ascii_uppercase();

        match entry {
            Some(Entry::Known(known)) => explain_known(line, read, statement, known, &title),

            Some(Entry::Own(own)) => {
                let mut explained = Explanation::new(
                    statement.name.clone(),
                    Meaning::Instruction(Family::Macro),
                    &title,
                    own.summary(),
                );

                explained.parameters = own
                    .parameters
                    .iter()
                    .map(|parameter| ParameterHere {
                        name: parameter.name.to_ascii_uppercase(),
                        meaning: String::new(),
                        unit: Unit::Text,
                        without_it: parameter.default.clone(),
                        ..given_parameter(line, find_word(line, statement, &parameter.name))
                    })
                    .collect();

                if let Some(elsewhere) = self.known(&title) {
                    explained.details =
                        format!("Other printers know it too: {}.", elsewhere.summary);
                }

                explained
            }

            None => self.explain_unknown(statement, &title, &written),
        }
    }

    fn explain_unknown(&self, statement: &Statement, title: &str, written: &str) -> Explanation {
        let range = statement.name.clone();

        let mut explained = match statement.form {
            Form::Templated => {
                return Explanation::new(
                    range,
                    Meaning::Instruction(Family::Macro),
                    "Instruction from a template",
                    "Which instruction this is comes out when the macro runs",
                );
            }

            Form::Nothing => {
                return Explanation::new(
                    range,
                    Meaning::Blank,
                    "Nothing",
                    "Only a line number, which does nothing",
                );
            }

            Form::Unreadable => {
                let mut explained = Explanation::new(
                    range,
                    Meaning::Refused,
                    written,
                    "Klipper can make nothing of this",
                );

                explained.trouble = Some(if title.starts_with('#') {
                    "In a file only `;` begins a comment, so Klipper takes this for an instruction it does not know".to_owned()
                } else {
                    "Klipper says that it does not know the instruction, and goes on with the next line".to_owned()
                });

                explained
            }

            Form::Spelled => Explanation::new(
                range,
                Meaning::Instruction(Family::Macro),
                title,
                "We do not know this one. It may be a macro of the printer",
            ),

            Form::Lettered | Form::WithText => {
                let mut explained = Explanation::new(
                    range,
                    Meaning::Instruction(Family::Foreign),
                    title,
                    "We do not know this one, and neither does Klipper by itself",
                );

                let meant = self.without_leading_zeros(title);

                explained.instead = meant.map(|meant| format!("`{meant}`"));

                explained.trouble = Some(match meant {
                    Some(meant) => format!("Klipper does not take {title} for {meant}"),
                    None => format!(
                        "Unless the printer has a macro called {title}, Klipper says that it does not know it and goes on"
                    ),
                });

                explained
            }
        };

        explained.is_known = false;
        explained
    }

    pub(crate) fn without_leading_zeros(&self, name: &str) -> Option<&'static str> {
        let (letter, number) = name.split_at_checked(1)?;
        let short = number.trim_start_matches('0');
        let meant = format!("{letter}{}", if short.is_empty() { "0" } else { short });

        self.known(&meant).map(|known| known.name)
    }
}

fn explain_known(
    line: &[u8],
    read: &Line,
    statement: &Statement,
    known: &'static Instruction,
    title: &str,
) -> Explanation {
    let mut explained = Explanation::new(
        statement.name.clone(),
        Meaning::Instruction(known.family),
        title,
        known.summary,
    );

    known.details.clone_into(&mut explained.details);
    explained.instead = (!known.instead.is_empty()).then(|| known.instead.to_owned());
    explained.needs = (!known.needs.is_empty()).then(|| format!("[{}]", known.needs));

    if !known.is_taken_by_klipper() {
        explained.trouble = Some(if known.is_refused {
            format!("Klipper refuses {title}, which ends a print")
        } else {
            format!(
                "Klipper has no {title} of its own. Unless the printer has a macro of that name, it says so and goes on"
            )
        });

        return explained;
    }

    explained.trouble = trouble_with(line, read, statement, known);
    explained.parameters = parameters_here(line, statement, known);

    if explained.trouble.is_none() {
        explained.here = phrases::choose(
            known.effect,
            &Here {
                line,
                statement,
                known,
            },
        );
    }

    explained
}

fn trouble_with(
    line: &[u8],
    read: &Line,
    statement: &Statement,
    known: &'static Instruction,
) -> Option<String> {
    let entry = Some(Entry::Known(known));

    let of_a_word = statement
        .words
        .iter()
        .filter(|word| meaning_of_value(line, read, entry, word) == Meaning::Refused)
        .map(|word| trouble_with_word(line, word))
        .next();

    let may_come_from_a_template = !read.templates.is_empty();

    of_a_word.or_else(|| {
        known
            .parameters()
            .filter(|_| !may_come_from_a_template)
            .find(|parameter| {
                parameter.absent == Absent::Refused
                    && find_word(line, statement, parameter.name).is_none()
            })
            .map(|missing| format!("{} is missing, so Klipper refuses it", missing.name))
    })
}

fn trouble_with_word(line: &[u8], word: &Word) -> String {
    match word.fault {
        Some(syntax::Fault::NoEqualsSign) => {
            "Klipper expects a name, `=` and a value here, and refuses the line".to_owned()
        }

        Some(syntax::Fault::OpenQuote) => {
            "A quote is opened and never closed, so Klipper refuses the line".to_owned()
        }

        None if word.value.is_empty() => format!(
            "{} has no value, so Klipper refuses the line",
            shown(line, &word.name).to_ascii_uppercase()
        ),
        None => format!(
            "Klipper cannot read `{}` as a number here and refuses the line",
            shown(line, &word.value)
        ),
    }
}

fn parameters_here(
    line: &[u8],
    statement: &Statement,
    known: &'static Instruction,
) -> Vec<ParameterHere> {
    let of_the_instruction = known
        .parameters()
        .filter(|parameter| !parameter.name.ends_with('*'))
        .map(|parameter| {
            let word = find_word(line, statement, parameter.name);

            ParameterHere {
                name: parameter.name.to_owned(),
                meaning: parameter.meaning.to_owned(),
                unit: parameter.unit,
                without_it: without_it(parameter),
                in_words: word
                    .map(|word| in_words(line, word, parameter.unit))
                    .filter(|words| !words.is_empty()),
                ..given_parameter(line, word)
            }
        });

    let others = statement
        .words
        .iter()
        .filter(|word| word.fault.is_none())
        .filter_map(|word| {
            let name = shown(line, &word.name).to_ascii_uppercase();

            let parameter = known.parameter(&name);

            if parameter.is_some_and(|parameter| !parameter.name.ends_with('*')) {
                return None;
            }

            Some(ParameterHere {
                name,
                meaning: parameter.map_or(String::new(), |parameter| parameter.meaning.to_owned()),
                is_known: parameter.is_some(),
                ..given_parameter(line, Some(word))
            })
        });

    of_the_instruction.chain(others).collect()
}

fn given_parameter(line: &[u8], word: Option<&Word>) -> ParameterHere {
    ParameterHere {
        name: String::new(),
        meaning: String::new(),
        unit: Unit::Text,
        without_it: None,
        value: word.map(|word| syntax::unquoted(&line[word.value.clone()]).into_owned()),
        in_words: None,
        range: word.map(|word| word.range.clone()),
        is_known: true,
    }
}

fn without_it(parameter: &Parameter) -> Option<String> {
    match parameter.absent {
        Absent::Refused => Some("Klipper refuses the line".to_owned()),
        Absent::Nothing => None,
        Absent::Value(value) => Some(parameter.unit.in_words(value)),
        Absent::AsConfigured => Some("as configured".to_owned()),
        Absent::StaysAsItIs => Some("stays as it is".to_owned()),
    }
}

fn explain_word(
    line: &[u8],
    read: &Line,
    statement: &Statement,
    entry: Option<Entry<'_>>,
    word: &Word,
) -> Explanation {
    let named = if word.name.is_empty() {
        &word.range
    } else {
        &word.name
    };

    let title = shown(line, named).to_ascii_uppercase();
    let instruction = shown(line, &statement.name).to_ascii_uppercase();

    let known = match entry {
        Some(Entry::Known(known)) if known.is_taken_by_klipper() => Some(known),
        _ => None,
    };

    let mut explained = Explanation::new(word.range.clone(), Meaning::Parameter, &title, "");

    if meaning_of_value(line, read, entry, word) == Meaning::Refused {
        explained.about = Meaning::Refused;
        explained.trouble = Some(trouble_with_word(line, word));
    }

    if let Some(parameter) = known.and_then(|known| known.parameter(&title)) {
        parameter.meaning.clone_into(&mut explained.summary);

        if explained.trouble.is_none() && parameter.unit != Unit::Given {
            explained.here = Some(in_words(line, word, parameter.unit));
        }

        return explained;
    }

    explained.is_known = false;

    if word.fault.is_some() || word.name.is_empty() {
        explained.title = shown(line, &word.range);
        "Not a parameter as Klipper reads them".clone_into(&mut explained.summary);

        return explained;
    }

    explained.summary = if known.is_some() {
        format!(
            "{instruction} has no {title} that we know of. Klipper passes over what it does not know"
        )
    } else {
        format!("A value for {instruction}, which alone knows what it is for")
    };

    explained
}

fn explain_text(
    line: &[u8],
    statement: &Statement,
    entry: Option<Entry<'_>>,
    text: &Range<usize>,
) -> Explanation {
    let instruction = shown(line, &statement.name).to_ascii_uppercase();

    let mut explained = Explanation::new(
        text.clone(),
        Meaning::Text,
        "Text",
        &format!("Taken by {instruction} as it stands, up to the end of the line"),
    );

    if let Some(entry) = entry {
        entry.summary().clone_into(&mut explained.details);
    }

    explained
}

fn explain_comment(line: &[u8], read: &Line, start: usize, before: LineState) -> Explanation {
    let range = start..read.end;
    let about = meaning_of_comment(line, read, start, before);

    let of_the_slicer =
        |title: &str, summary: &str| Explanation::new(range.clone(), about, title, summary);

    let mark = if about == Meaning::Comment {
        None
    } else {
        marks::read(&line[range.clone()])
    };

    match mark {
        Some(Mark::Feature(name)) => {
            let Some(feature) = marks::feature_called(name) else {
                let mut explained = of_the_slicer(
                    name,
                    "A kind of line the slicer has a name for, which we do not know",
                );

                explained.is_known = false;

                return explained;
            };

            let mut explained = of_the_slicer(feature.title, feature.summary);

            feature.details.clone_into(&mut explained.details);
            explained.here = Some(format!(
                "The lines from here on are what the slicer calls {name}"
            ));
            explained
        }

        Some(Mark::Sign(sign, value)) => {
            let mut explained = of_the_slicer(sign.title, sign.summary);

            explained.here = (!value.is_empty()).then(|| sign.unit.in_words(value));
            explained
        }

        Some(Mark::PictureBegins { size }) => {
            let mut explained = of_the_slicer(
                "Picture",
                "A picture of the print follows, stored as text, for displays and apps to show",
            );

            explained.here = Some(format!("{size} pixels"));
            explained
        }

        Some(Mark::PictureEnds) => of_the_slicer("End of the picture", "The picture is complete"),

        Some(Mark::Setting { name, value }) => {
            let mut explained = of_the_slicer(
                name.trim(),
                "Something the slicer noted down: a setting it used, or a figure it worked out",
            );

            explained.here = Some(value.trim().to_owned());
            "The printer does not read it. Slicers and apps do.".clone_into(&mut explained.details);
            explained
        }

        Some(Mark::SettingsInPieces) => of_the_slicer(
            "Slicer settings",
            "A piece of the settings this was sliced with, so that the slicer can read them back",
        ),

        None if about == Meaning::Picture => of_the_slicer(
            "Picture",
            "A piece of the picture of the print, stored as text",
        ),

        None => of_the_slicer("Comment", "A note. The printer passes over it"),
    }
}

struct Here<'a> {
    line: &'a [u8],
    statement: &'a Statement,
    known: &'static Instruction,
}

impl Values for Here<'_> {
    fn given(&self, name: &str) -> Option<Value> {
        let unit = self.known.parameter(name)?.unit;
        let word = find_word(self.line, self.statement, name)?;

        Some(Value {
            written: syntax::unquoted(&self.line[word.value.clone()]).into_owned(),
            in_words: in_a_sentence(unit, in_words(self.line, word, unit)),
        })
    }

    fn otherwise(&self, name: &str) -> Option<Value> {
        let parameter = self.known.parameter(name)?;

        let Absent::Value(value) = parameter.absent else {
            return None;
        };

        Some(Value {
            written: value.to_owned(),
            in_words: in_a_sentence(parameter.unit, parameter.unit.in_words(value)),
        })
    }
}

fn in_a_sentence(unit: Unit, words: String) -> String {
    if unit == Unit::Text && units::number(&words).is_none() {
        format!("“{words}”")
    } else {
        words
    }
}

fn find_word<'a>(line: &[u8], statement: &'a Statement, name: &str) -> Option<&'a Word> {
    statement
        .words
        .iter()
        .rfind(|word| line[word.name.clone()].eq_ignore_ascii_case(name.as_bytes()))
}

fn in_words(line: &[u8], word: &Word, unit: Unit) -> String {
    unit.in_words(&syntax::unquoted(&line[word.value.clone()]))
}

fn shown(line: &[u8], range: &Range<usize>) -> String {
    String::from_utf8_lossy(&line[range.clone()]).into_owned()
}
