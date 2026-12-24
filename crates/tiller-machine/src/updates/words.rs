const CUT: char = '…';

pub(super) fn line(text: &str, longest: usize) -> String {
    let text = text
        .chars()
        .map(|sign| if sign.is_whitespace() { ' ' } else { sign })
        .collect::<String>();

    cut(text.trim(), longest)
}

pub(super) fn paragraphs(text: &str, longest: usize) -> String {
    cut(text.trim(), longest)
}

fn cut(text: &str, longest: usize) -> String {
    let mut signs = text
        .chars()
        .filter(|sign| *sign == '\n' || !(sign.is_control() || turns_the_text(*sign)));

    let mut kept = signs.by_ref().take(longest).collect::<String>();

    if signs.next().is_some() {
        kept.push(CUT);
    }

    kept
}

fn turns_the_text(sign: char) -> bool {
    matches!(
        sign,
        '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'
    )
}

pub(super) fn without_logins(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;

    while let Some((before, after)) = rest.split_once("://") {
        let end = after
            .find(|sign: char| sign == '/' || sign == '\'' || sign == '"' || sign.is_whitespace())
            .unwrap_or(after.len());
        let host = after[..end]
            .rfind('@')
            .map_or(0, |login_ends| login_ends + 1);

        kept.push_str(before);
        kept.push_str("://");

        rest = &after[host..];
    }

    kept.push_str(rest);

    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_outsider_wrote_has_no_signs_that_steer_a_terminal_and_an_end() {
        assert_eq!(line("a\u{1b}[31m b\r\nc\u{202e}d", 80), "a[31m b  cd");
        assert_eq!(line("abcdef", 3), "abc…");
        assert_eq!(paragraphs("one\n\ntwo\u{7}\n", 80), "one\n\ntwo");
    }

    #[test]
    fn an_address_is_told_without_the_login_in_it() {
        assert_eq!(
            without_logins("unable to access 'https://me:p@ss@example.org/a@b.git/': gone"),
            "unable to access 'https://example.org/a@b.git/': gone"
        );
        assert_eq!(
            without_logins("https://token@example.org"),
            "https://example.org"
        );
    }
}
