use std::cmp::Ordering;

pub(crate) fn by_name(one: &str, other: &str) -> Ordering {
    let (mut left, mut right) = (one, other);

    loop {
        let (Some(from_left), Some(from_right)) = (left.chars().next(), right.chars().next())
        else {
            return left.len().cmp(&right.len()).then_with(|| one.cmp(other));
        };

        let order = if from_left.is_ascii_digit() && from_right.is_ascii_digit() {
            by_number(take_a_number(&mut left), take_a_number(&mut right))
        } else {
            left = &left[from_left.len_utf8()..];
            right = &right[from_right.len_utf8()..];
            from_left.to_lowercase().cmp(from_right.to_lowercase())
        };

        if order != Ordering::Equal {
            return order;
        }
    }
}

fn take_a_number<'a>(text: &mut &'a str) -> &'a str {
    let end = text
        .find(|letter: char| !letter.is_ascii_digit())
        .unwrap_or(text.len());
    let (number, rest) = text.split_at(end);

    *text = rest;
    number.trim_start_matches('0')
}

fn by_number(one: &str, other: &str) -> Ordering {
    one.len().cmp(&other.len()).then_with(|| one.cmp(other))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_names_are_ordered_as_numbers_and_letters_whatever_their_case() {
        let mut names = [
            "part 10", "Part 2", "part", "ärmel", "part 2b", "Zahn", "part 002", "part 2",
        ];

        names.sort_by(|one, other| by_name(one, other));

        assert_eq!(
            names,
            [
                "part", "Part 2", "part 002", "part 2", "part 2b", "part 10", "Zahn", "ärmel"
            ]
        );
    }
}
