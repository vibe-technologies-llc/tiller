const LARGEST: f64 = 1e15;
const LIST_SEPARATORS: [char; 3] = [',', ';', ' '];

pub fn leading(text: &str) -> Option<f64> {
    let text = unquoted(text);
    let mut dots = 0;

    let length = text
        .bytes()
        .take_while(|byte| {
            dots += usize::from(*byte == b'.');
            byte.is_ascii_digit() || (*byte == b'.' && dots == 1)
        })
        .count();

    text[..length]
        .parse()
        .ok()
        .filter(|number| *number <= LARGEST)
}

pub fn leading_integer<T: std::str::FromStr>(text: &str) -> Option<T> {
    let text = unquoted(text);
    let length = text.bytes().take_while(u8::is_ascii_digit).count();

    text[..length].parse().ok()
}

pub fn numbers(text: &str) -> Vec<f64> {
    text.split(LIST_SEPARATORS).filter_map(leading).collect()
}

pub fn unquoted(text: &str) -> &str {
    text.trim().trim_matches('"')
}

pub fn texts(text: &str) -> Vec<String> {
    let mut found = vec![String::new()];
    let mut quoted = false;
    let mut characters = text.chars().peekable();

    while let Some(character) = characters.next() {
        let current = found.last_mut().expect("the list starts with one text");

        match character {
            '\\' if quoted && characters.peek() == Some(&'"') => {
                current.extend(characters.next());
            }

            '"' => quoted = !quoted,
            ',' | ';' if !quoted => found.push(String::new()),
            _ => current.push(character),
        }
    }

    found
        .into_iter()
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
        .collect()
}

pub fn duration(text: &str) -> Option<f64> {
    let mut seconds = None;
    let mut rest = text;

    while let Some(start) = rest.find(|character: char| character.is_ascii_digit()) {
        let digits = &rest[start..];
        let amount = leading(digits)?;

        rest = digits
            .trim_start_matches(|character: char| character.is_ascii_digit() || character == '.');

        let in_a_unit = match rest.trim_start().bytes().next() {
            Some(b'd') => 86_400.0,
            Some(b'h') => 3_600.0,
            Some(b'm') => 60.0,
            Some(b's') => 1.0,
            _ => continue,
        };

        seconds = Some(seconds.unwrap_or(0.0) + amount * in_a_unit);
    }

    seconds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_sensible_numbers_are_read() {
        assert_eq!(leading("0.2"), Some(0.2));
        assert_eq!(leading(" .5mm"), Some(0.5));
        assert_eq!(leading("\"215\""), Some(215.0));
        assert_eq!(leading("60,70"), Some(60.0));
        assert_eq!(leading("1.2.3"), Some(1.2));

        for text in ["", "nil", "inf", "NaN", "-5", ".", &"9".repeat(400)] {
            assert_eq!(leading(text), None, "{text}");
        }
    }

    #[test]
    fn a_quoted_separator_does_not_split() {
        assert_eq!(
            texts(r#""Generic PLA; red";PETG,"a \"b\"";; "#),
            ["Generic PLA; red", "PETG", "a \"b\""]
        );
        assert_eq!(texts(""), Vec::<String>::new());
    }

    #[test]
    fn durations_are_read_in_every_slicers_words() {
        assert_eq!(duration("1d 2h 3m 4s"), Some(93_784.0));
        assert_eq!(duration("1 hour 20 minutes 5 sec"), Some(4_805.0));
        assert_eq!(duration("soon"), None);
        assert_eq!(duration("12"), None);
    }
}
