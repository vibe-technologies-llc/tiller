use std::fmt::{self, Display, Formatter};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Literal(String);

impl Literal {
    pub fn text(text: &str) -> Self {
        let plain: String = text.chars().map(as_plain_ascii).collect();

        Self(format!("'{plain}'"))
    }

    pub fn number(number: f64) -> Option<Self> {
        number.is_finite().then(|| Self(format!("{number:?}")))
    }

    pub fn whole(number: u64) -> Self {
        Self(number.to_string())
    }

    pub fn flag(value: bool) -> Self {
        Self(if value { "True" } else { "False" }.to_owned())
    }

    pub fn no_point() -> Self {
        Self("[]".to_owned())
    }

    pub fn point([x, y]: [f64; 2]) -> Option<Self> {
        let (x, y) = (Self::number(x)?, Self::number(y)?);

        Some(Self(format!("[{x},{y}]")))
    }
}

impl Display for Literal {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

fn as_plain_ascii(character: char) -> String {
    let is_plain = character.is_ascii_alphanumeric() || " ._-/".contains(character);

    match u32::from(character) {
        _ if is_plain => character.to_string(),
        code @ 0..=0xff => format!(r"\\x{code:02x}"),
        code @ 0x100..=0xffff => format!(r"\\u{code:04x}"),
        code => format!(r"\\U{code:08x}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_but_plain_ascii_is_left_of_a_text() {
        assert_eq!(
            Literal::text("Parts/a \"b\" '#;*\\\n Ż😀.gcode").to_string(),
            r"'Parts/a \\x22b\\x22 \\x27\\x23\\x3b\\x2a\\x5c\\x0a \\u017b\\U0001f600.gcode'"
        );
    }

    #[test]
    fn a_number_that_is_none_is_no_literal() {
        assert_eq!(
            Literal::point([-10.5, 20.0]).unwrap().to_string(),
            "[-10.5,20.0]"
        );

        for wrong in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(Literal::number(wrong), None);
            assert_eq!(Literal::point([0.0, wrong]), None);
        }
    }
}
