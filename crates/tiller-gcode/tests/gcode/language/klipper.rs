#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    Nothing,
    Lettered {
        name: String,
        parameters: Vec<(String, String)>,
    },
    Spelled {
        name: String,
        parameters: Vec<(String, String)>,
    },
    Malformed {
        name: String,
        text: String,
    },
    AsWritten {
        name: String,
        text: String,
    },
}

const RAW: [&str; 3] = ["M117", "M118", "M23"];

pub fn hear(line: &str, is_klippers_own: impl Fn(&str) -> bool) -> Heard {
    let whole = line.trim_matches(is_python_space);
    let code = whole.split(';').next().unwrap_or_default().to_uppercase();
    let parts = split_into_parts(&code);

    let text_of = |range: std::ops::Range<usize>| {
        let joined: String = parts
            .iter()
            .skip(range.start)
            .take(range.len())
            .cloned()
            .collect();

        joined.trim_matches(is_python_space).to_owned()
    };

    let has_a_number = parts.iter().take(2).cloned().collect::<String>() == "N";
    let name = if has_a_number {
        text_of(3..5)
    } else {
        text_of(0..3)
    };

    if name.is_empty() {
        return Heard::Nothing;
    }

    let text = raw_text(whole, &name, has_a_number);
    let first_word = code
        .trim_matches(is_python_space)
        .split(is_python_space)
        .next()
        .unwrap_or_default();

    if RAW.contains(&first_word) || !is_klippers_own(&name) {
        return Heard::AsWritten { name, text };
    }

    if is_lettered(&name) {
        let parameters = parts[1..]
            .chunks(2)
            .map(|pair| {
                let value = pair.get(1).map_or("", String::as_str);

                (
                    pair[0].clone(),
                    value.trim_matches(is_python_space).to_owned(),
                )
            })
            .collect();

        return Heard::Lettered { name, parameters };
    }

    let words = shell_words(&text).and_then(|words| {
        words
            .into_iter()
            .map(|word| {
                word.split_once('=')
                    .map(|(name, value)| (name.to_uppercase(), value.to_owned()))
            })
            .collect::<Option<Vec<_>>>()
    });

    match words {
        Some(parameters) => Heard::Spelled { name, parameters },
        None => Heard::Malformed {
            name,
            text: text
                .to_uppercase()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
        },
    }
}

fn is_python_space(character: char) -> bool {
    character.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&character)
}

fn is_lettered(name: &str) -> bool {
    let mut characters = name.chars();

    characters.next().is_some_and(char::is_uppercase)
        && characters
            .next()
            .is_some_and(|second| second.is_ascii_digit())
        && name[1..].parse::<f64>().is_ok()
}

fn split_into_parts(code: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut characters = code.chars().peekable();
    let is_in_a_name = |character: char| character.is_ascii_uppercase() || character == '_';

    while let Some(character) = characters.next() {
        if character == '*' || is_in_a_name(character) {
            let mut name = String::from(character);

            while character != '*'
                && let Some(next) = characters.next_if(|next| is_in_a_name(*next))
            {
                name.push(next);
            }

            parts.push(name);
            parts.push(String::new());
        } else if let Some(last) = parts.last_mut() {
            last.push(character);
        }
    }

    parts
}

fn raw_text(whole: &str, name: &str, has_a_number: bool) -> String {
    let characters: Vec<char> = whole.chars().collect();
    let length = name.chars().count();
    let mut start = length;
    let mut end = characters.len();

    if has_a_number {
        let upper = whole.to_uppercase();

        start += upper
            .find(name)
            .map_or(0, |place| upper[..place].chars().count());

        if let Some(star) = characters.iter().rposition(|character| *character == '*') {
            let sum = &characters[star + 1..];

            if !sum.is_empty() && sum.iter().all(char::is_ascii_digit) {
                end = star;
            }
        }
    }

    if characters.get(start).copied().is_some_and(is_python_space) {
        start += 1;
    }

    characters
        .get(start..end)
        .unwrap_or_default()
        .iter()
        .collect()
}

fn shell_words(text: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut characters = text.chars();

    while let Some(character) = characters.next() {
        match character {
            ' ' | '\t' | '\r' | '\n' => words.extend(word.take()),
            '#' | ';' => break,
            '\\' => word.get_or_insert_default().push(characters.next()?),

            '\'' => {
                let word = word.get_or_insert_default();

                loop {
                    match characters.next()? {
                        '\'' => break,
                        inside => word.push(inside),
                    }
                }
            }

            '"' => {
                let word = word.get_or_insert_default();

                loop {
                    match characters.next()? {
                        '"' => break,

                        '\\' => {
                            let escaped = characters.next()?;

                            if !matches!(escaped, '"' | '\\') {
                                word.push('\\');
                            }

                            word.push(escaped);
                        }

                        inside => word.push(inside),
                    }
                }
            }

            plain => word.get_or_insert_default().push(plain),
        }
    }

    words.extend(word);

    Some(words)
}

#[test]
fn the_stand_in_reads_the_lines_klippers_own_documents_show() {
    let own = |_: &str| true;
    let pairs = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect()
    };

    assert_eq!(hear(" ; only a comment", own), Heard::Nothing);
    assert_eq!(
        hear("n10 g1x5 y-.5*71", own),
        Heard::Lettered {
            name: "G1".to_owned(),
            parameters: pairs(&[
                ("N", "10"),
                ("G", "1"),
                ("X", "5"),
                ("Y", "-.5"),
                ("*", "71")
            ]),
        }
    );
    assert_eq!(
        hear("set_pin pin='my pin' value=1 # on", own),
        Heard::Spelled {
            name: "SET_PIN".to_owned(),
            parameters: pairs(&[("PIN", "my pin"), ("VALUE", "1")]),
        }
    );
    assert_eq!(
        hear("SET_PIN PIN", own),
        Heard::Malformed {
            name: "SET_PIN".to_owned(),
            text: "PIN".to_owned(),
        }
    );
    assert_eq!(
        hear("M117 Hello ; there", own),
        Heard::AsWritten {
            name: "M117".to_owned(),
            text: "Hello ; there".to_owned(),
        }
    );
}
