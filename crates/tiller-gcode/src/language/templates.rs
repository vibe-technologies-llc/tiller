use std::ops::Range;

pub const EXPRESSION_BYTE: u8 = 1;
pub const STATEMENT_BYTE: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Expression,
    Statement,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Open {
    kind: Kind,
    quote: Option<u8>,
    depth: u16,
}

impl Open {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            quote: None,
            depth: 0,
        }
    }

    fn close(&mut self, text: &[u8], from: usize) -> Option<usize> {
        let mut at = from;

        while let Some(&byte) = text.get(at) {
            if let Some(quote) = self.quote {
                match byte {
                    b'\\' => at += 1,
                    _ if byte == quote => self.quote = None,
                    _ => {}
                }

                at += 1;
                continue;
            }

            if self.depth == 0 {
                match self.kind {
                    Kind::Expression if byte == b'}' => return Some(at + 1),
                    Kind::Statement if text[at..].starts_with(b"%}") => return Some(at + 2),
                    _ => {}
                }
            }

            match byte {
                b'"' | b'\'' => self.quote = Some(byte),
                b'{' | b'(' | b'[' => self.depth = self.depth.saturating_add(1),
                b'}' | b')' | b']' => self.depth = self.depth.saturating_sub(1),
                _ => {}
            }

            at += 1;
        }

        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    pub range: Range<usize>,
    pub kind: Kind,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Templates {
    pub found: Vec<Template>,
    pub open: Option<Open>,
}

pub fn scan(text: &[u8], before: Option<Open>) -> Templates {
    let mut found = Vec::new();
    let mut open = before;
    let mut start = 0;
    let mut at = 0;

    loop {
        if let Some(mut template) = open {
            let end = template.close(text, at);

            found.push(Template {
                range: start..end.unwrap_or(text.len()),
                kind: template.kind,
            });

            let Some(end) = end else {
                return Templates {
                    found,
                    open: Some(template),
                };
            };

            at = end;
        }

        let Some(next) = text[at..].iter().position(|byte| *byte == b'{') else {
            return Templates { found, open: None };
        };

        start = at + next;

        let (kind, length) = if text[start..].starts_with(b"{%") {
            (Kind::Statement, 2)
        } else {
            (Kind::Expression, 1)
        };

        open = Some(Open::new(kind));
        at = start + length;
    }
}

pub fn mask(text: &[u8], templates: &[Template]) -> Vec<u8> {
    let mut masked = text.to_vec();

    for template in templates {
        masked[template.range.clone()].fill(match template.kind {
            Kind::Expression => EXPRESSION_BYTE,
            Kind::Statement => STATEMENT_BYTE,
        });
    }

    masked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces(text: &str) -> Vec<&str> {
        scan(text.as_bytes(), None)
            .found
            .into_iter()
            .map(|template| &text[template.range])
            .collect()
    }

    #[test]
    fn a_brace_in_a_text_or_in_a_dictionary_does_not_end_a_template() {
        assert_eq!(
            pieces("G1 X{x|default('}')} Y{ {'a': 1}['a'] }"),
            ["{x|default('}')}", "{ {'a': 1}['a'] }"]
        );
        assert_eq!(pieces(r#"{"\"}"}M84"#), [r#"{"\"}"}"#]);
        assert_eq!(pieces("{% if a %}G28{% endif %}").len(), 2);
    }

    #[test]
    fn a_template_goes_on_in_the_next_line_where_it_stopped() {
        let first = scan(b"{% set places = {", None);
        let second = scan(b"'a}': [1, 2]", first.open);
        let third = scan(b"} %}", second.open);

        assert_eq!(first.found[0].range, 0..17);
        assert_eq!(second.found[0].range, 0..12);
        assert_eq!(third.found[0].range, 0..4);
        assert_eq!(third.open, None);
    }
}
