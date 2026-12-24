use tiller_protocol::calls::macros::{ChangedLine, LineChange};

use crate::klipper_config::lines_of;

const KEPT_AROUND_A_CHANGE: usize = 2;
const MOST_COMPARED: usize = 4_000_000;

pub fn difference(before: &str, after: &str) -> Vec<ChangedLine> {
    let before = lines_of(before).map(|line| line.text).collect::<Vec<_>>();
    let after = lines_of(after).map(|line| line.text).collect::<Vec<_>>();

    let same_above = same(before.iter(), after.iter());
    let same_below = same(
        before[same_above..].iter().rev(),
        after[same_above..].iter().rev(),
    );

    let old = &before[same_above..before.len() - same_below];
    let new = &after[same_above..after.len() - same_below];

    let mut lines = Vec::new();

    lines.extend(kept(&after[..same_above], 1));
    lines.extend(between(old, new, same_above));
    lines.extend(kept(
        &after[after.len() - same_below..],
        after.len() - same_below + 1,
    ));

    near_a_change(lines)
}

fn same<'l>(
    one: impl Iterator<Item = &'l &'l str>,
    other: impl Iterator<Item = &'l &'l str>,
) -> usize {
    one.zip(other)
        .take_while(|(one, other)| one == other)
        .count()
}

fn kept<'l>(lines: &'l [&str], first: usize) -> impl Iterator<Item = ChangedLine> + 'l {
    lines
        .iter()
        .zip(first..)
        .map(|(text, number)| line(LineChange::Kept, number, text))
}

fn line(change: LineChange, number: usize, text: &str) -> ChangedLine {
    ChangedLine {
        change,
        number,
        text: text.to_owned(),
    }
}

fn between(old: &[&str], new: &[&str], above: usize) -> Vec<ChangedLine> {
    let width = new.len() + 1;
    let mut common = vec![0_usize; 0];

    if old.len().saturating_mul(new.len()) <= MOST_COMPARED {
        common = vec![0; (old.len() + 1) * width];

        for row in (0..old.len()).rev() {
            for column in (0..new.len()).rev() {
                common[row * width + column] = if old[row] == new[column] {
                    common[(row + 1) * width + column + 1] + 1
                } else {
                    common[(row + 1) * width + column].max(common[row * width + column + 1])
                };
            }
        }
    }

    let common_from =
        |row: usize, column: usize| common.get(row * width + column).copied().unwrap_or(0);

    let (mut row, mut column) = (0, 0);
    let mut lines = Vec::new();

    while row < old.len() || column < new.len() {
        let is_the_same = row < old.len()
            && column < new.len()
            && old[row] == new[column]
            && common_from(row, column) > 0;

        if is_the_same {
            lines.push(line(LineChange::Kept, above + column + 1, new[column]));
            row += 1;
            column += 1;
        } else if row < old.len()
            && (column == new.len() || common_from(row + 1, column) >= common_from(row, column + 1))
        {
            lines.push(line(LineChange::Removed, above + row + 1, old[row]));
            row += 1;
        } else {
            lines.push(line(LineChange::Added, above + column + 1, new[column]));
            column += 1;
        }
    }

    lines
}

fn near_a_change(lines: Vec<ChangedLine>) -> Vec<ChangedLine> {
    let is_near = (0..lines.len())
        .map(|index| {
            let first = index.saturating_sub(KEPT_AROUND_A_CHANGE);
            let last = (index + KEPT_AROUND_A_CHANGE).min(lines.len() - 1);

            lines[first..=last]
                .iter()
                .any(|line| line.change != LineChange::Kept)
        })
        .collect::<Vec<_>>();

    lines
        .into_iter()
        .zip(is_near)
        .filter_map(|(line, is_near)| is_near.then_some(line))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(before: &str, after: &str) -> Vec<String> {
        difference(before, after)
            .into_iter()
            .map(|line| {
                let sign = match line.change {
                    LineChange::Kept => ' ',
                    LineChange::Added => '+',
                    LineChange::Removed => '-',
                };

                format!("{sign}{} {}", line.number, line.text)
            })
            .collect()
    }

    #[test]
    fn only_what_changes_is_told_with_two_lines_around_it() {
        assert_eq!(
            told("a\nb\nc\nd\ne\nf\n", "a\nb\nc\nX\ne\nf\nY\n"),
            [" 2 b", " 3 c", "-4 d", "+4 X", " 5 e", " 6 f", "+7 Y"]
        );
        assert_eq!(told("", "a\n"), ["+1 a"]);
        assert_eq!(told("a\r\nb", "a\r\nb"), [""; 0]);
    }
}
