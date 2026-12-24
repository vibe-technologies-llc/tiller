const QUOTES: [char; 2] = ['"', '\''];
const TRIMS_WHAT_IS_BESIDE: char = '-';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece<'a> {
    Text(&'a str),
    Statement(&'a str),
    Expression(&'a str),
}

pub fn pieces_of(template: &str) -> Option<Vec<Piece<'_>>> {
    let mut pieces = Vec::new();
    let mut rest = template;
    let mut is_trimmed = false;

    while let Some(at) = rest.find('{') {
        let (before, inside) = (&rest[..at], &rest[at + 1..]);

        if inside.starts_with('#') {
            return None;
        }

        let (statement, end) = match inside.strip_prefix('%') {
            Some(inside) => (Some(inside), "%}"),
            None => (None, "}"),
        };
        let inside = statement.unwrap_or(inside);

        let length = length_until(inside, end)?;

        let written = &inside[..length];
        let opened = written.strip_prefix(TRIMS_WHAT_IS_BESIDE);

        let written = opened.unwrap_or(written);
        let closed = written.strip_suffix(TRIMS_WHAT_IS_BESIDE);

        let written = closed.unwrap_or(written).trim();

        let before = if is_trimmed {
            before.trim_start()
        } else {
            before
        };

        pieces.push(Piece::Text(if opened.is_some() {
            before.trim_end()
        } else {
            before
        }));
        pieces.push(match statement {
            Some(_) => Piece::Statement(written),
            None => Piece::Expression(written),
        });

        is_trimmed = closed.is_some();
        rest = &inside[length + end.len()..];
    }

    pieces.push(Piece::Text(if is_trimmed {
        rest.trim_start()
    } else {
        rest
    }));

    Some(pieces)
}

fn length_until(inside: &str, end: &str) -> Option<usize> {
    let mut quote = None;
    let mut depth = 0_usize;

    for (at, sign) in inside.char_indices() {
        match quote {
            Some(open) if sign == open => quote = None,
            None if QUOTES.contains(&sign) => quote = Some(sign),
            None if depth == 0 && inside[at..].starts_with(end) => return Some(at),
            None if sign == '{' => depth += 1,
            None if sign == '}' => depth = depth.checked_sub(1)?,
            Some(_) | None => {}
        }
    }

    None
}
