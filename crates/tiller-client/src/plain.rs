use std::ops::RangeInclusive;

const COMBINING: RangeInclusive<char> = '\u{300}'..='\u{36f}';

const ACCENTED: [(&str, &str); 24] = [
    ("àáâãäåāăą", "a"),
    ("çćĉċč", "c"),
    ("ďđ", "d"),
    ("èéêëēĕėęě", "e"),
    ("ĝğġģ", "g"),
    ("ĥħ", "h"),
    ("ìíîïĩīĭįı", "i"),
    ("ĵ", "j"),
    ("ķ", "k"),
    ("ĺļľŀł", "l"),
    ("ñńņň", "n"),
    ("òóôõöøōŏő", "o"),
    ("ŕŗř", "r"),
    ("śŝşšș", "s"),
    ("ţťŧț", "t"),
    ("ùúûüũūŭůűų", "u"),
    ("ŵ", "w"),
    ("ýÿŷ", "y"),
    ("źżž", "z"),
    ("ß", "ss"),
    ("æ", "ae"),
    ("œ", "oe"),
    ("þ", "th"),
    ("ð", "d"),
];

pub(crate) fn plain(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());

    for letter in text.chars().flat_map(char::to_lowercase) {
        if letter.is_ascii() {
            plain.push(letter);
            continue;
        }

        if COMBINING.contains(&letter) {
            continue;
        }

        match ACCENTED.iter().find(|(from, _)| from.contains(letter)) {
            Some((_, to)) => plain.push_str(to),
            None => plain.push(letter),
        }
    }

    plain
}
