const MAGIC: [char; 3] = ['*', '?', '['];

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Pattern(Vec<String>);

impl Pattern {
    pub fn beside(file: &str, spec: &str) -> Option<Self> {
        let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);

        Self::settled(folder.split('/').chain(spec.split('/')))
    }

    pub fn from_the_top(path: &str) -> Option<Self> {
        Self::settled(path.split('/'))
    }

    fn settled<'p>(parts: impl Iterator<Item = &'p str>) -> Option<Self> {
        let mut settled = Vec::new();

        for part in parts {
            match part {
                "" | "." => {}
                ".." => drop(settled.pop()?),
                name => settled.push(name.to_owned()),
            }
        }

        (!settled.is_empty()).then_some(Self(settled))
    }

    pub fn parts(&self) -> &[String] {
        &self.0
    }

    pub fn path_unless_magic(&self) -> Option<String> {
        self.0
            .iter()
            .all(|part| !is_magic(part))
            .then(|| self.0.join("/"))
    }

    pub fn takes_in(&self, path: &str) -> bool {
        let names = path.split('/').collect::<Vec<_>>();

        names.len() == self.0.len()
            && names
                .into_iter()
                .zip(&self.0)
                .all(|(name, part)| is_matched(part, name))
    }
}

pub fn is_magic(part: &str) -> bool {
    part.contains(MAGIC)
}

pub fn is_matched(part: &str, name: &str) -> bool {
    if !is_magic(part) {
        return part == name;
    }

    let is_hidden = name.starts_with('.') && !part.starts_with('.');
    let part = part.chars().collect::<Vec<_>>();
    let name = name.chars().collect::<Vec<_>>();

    !is_hidden && matches(&part, &name)
}

fn matches(part: &[char], name: &[char]) -> bool {
    let (mut at, mut reached) = (0, 0);
    let mut last_star = None;

    while reached < name.len() {
        match part.get(at) {
            Some('*') => {
                last_star = Some((at, reached));
                at += 1;
                continue;
            }

            Some(_) => {
                let (length, is_one) = takes(&part[at..], name[reached]);

                if is_one {
                    at += length;
                    reached += 1;
                    continue;
                }
            }

            None => {}
        }

        let Some((star, from)) = last_star else {
            return false;
        };

        last_star = Some((star, from + 1));
        at = star + 1;
        reached = from + 1;
    }

    part[at..].iter().all(|rest| *rest == '*')
}

fn takes(part: &[char], character: char) -> (usize, bool) {
    match part[0] {
        '?' => (1, true),

        '[' => match set_in(part) {
            Some((length, set)) => (length, is_in_set(set, character)),
            None => (1, character == '['),
        },

        plain => (1, plain == character),
    }
}

fn set_in(part: &[char]) -> Option<(usize, &[char])> {
    let is_turned = usize::from(part.get(1) == Some(&'!'));
    let first = 2 + is_turned;
    let end = first + part.get(first..)?.iter().position(|each| *each == ']')?;

    Some((end + 1, &part[1..end]))
}

fn is_in_set(set: &[char], character: char) -> bool {
    let (is_turned, mut rest) = match set {
        ['!', rest @ ..] => (true, rest),
        _ => (false, set),
    };
    let mut is_named = false;

    while let [first, more @ ..] = rest {
        if let ['-', last, after @ ..] = more {
            is_named |= (*first..=*last).contains(&character);
            rest = after;
        } else {
            is_named |= *first == character;
            rest = more;
        }
    }

    is_named != is_turned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_matched_as_pythons_glob_matches_it() {
        let fits = [
            ("*.cfg", "a.cfg"),
            ("*", "a"),
            ("*a*b*", "xaybz"),
            ("?.cfg", "a.cfg"),
            ("[a-c]1.cfg", "b1.cfg"),
            ("[!a-c]1.cfg", "d1.cfg"),
            ("[]x].cfg", "].cfg"),
            ("a[b", "a[b"),
            ("a[b*", "a[bc"),
            (".*", ".hidden"),
            ("plain.cfg", "plain.cfg"),
        ];
        let does_not = [
            ("*.cfg", "a.cfg.old"),
            ("*", ".hidden"),
            ("?.cfg", "ab.cfg"),
            ("[a-c]1.cfg", "d1.cfg"),
            ("[!a-c]1.cfg", "a1.cfg"),
            ("*a*b*", "xbya"),
            ("*.cfg", "A.CFG"),
        ];

        for (part, name) in fits {
            assert!(is_matched(part, name), "{part} {name}");
        }

        for (part, name) in does_not {
            assert!(!is_matched(part, name), "{part} {name}");
        }
    }

    #[test]
    fn a_pattern_starts_where_the_file_that_names_it_is_and_never_leaves_the_folder() {
        let settled = |file, spec| Some(Pattern::beside(file, spec)?.0.join("/"));

        assert_eq!(
            settled("printer.cfg", "./KAMP/a.cfg").unwrap(),
            "KAMP/a.cfg"
        );
        assert_eq!(settled("KAMP/a.cfg", "../b*.cfg").unwrap(), "b*.cfg");
        assert_eq!(settled("printer.cfg", "../b.cfg"), None);
        assert_eq!(settled("printer.cfg", "."), None);
    }
}
