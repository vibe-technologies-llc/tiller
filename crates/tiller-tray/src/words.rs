pub const LONGEST_LABEL: usize = 80;
#[cfg(target_os = "linux")]
pub const LONGEST_TITLE: usize = 250;
#[cfg(target_os = "linux")]
pub const LONGEST_WORDS: usize = 1000;

pub fn cut(text: &str, longest: usize) -> String {
    if text.chars().count() <= longest {
        return text.to_owned();
    }

    let kept = text.chars().take(longest - 1).collect::<String>();

    format!("{}…", kept.trim_end())
}

pub fn without_mnemonics(label: &str, sign: char) -> String {
    cut(label, LONGEST_LABEL).replace(sign, &format!("{sign}{sign}"))
}

#[cfg(target_os = "linux")]
pub fn as_markup(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_keeps_the_sign_that_would_make_a_shortcut() {
        assert_eq!(without_mnemonics("my_printer", '_'), "my__printer");
        assert_eq!(without_mnemonics("R&D", '&'), "R&&D");
    }

    #[test]
    fn long_text_is_cut_and_says_so() {
        assert_eq!(cut("abcdef", 6), "abcdef");
        assert_eq!(cut("abcd efgh", 6), "abcd…");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn markup_is_shown_and_not_obeyed() {
        assert_eq!(as_markup("<b>a & b</b>"), "&lt;b&gt;a &amp; b&lt;/b&gt;");
    }
}
