use std::collections::BTreeMap;

use tiller_protocol::calls::machine::{Distribution, VersionParts};

use crate::tree::{Tree, fields};

const RELEASE_FILES: [&str; 2] = ["etc/os-release", "usr/lib/os-release"];

pub fn read(tree: &Tree) -> Distribution {
    let text = RELEASE_FILES
        .iter()
        .find_map(|path| tree.text(path))
        .unwrap_or_default();
    let mut release = fields(&text, '=')
        .filter(|(name, _)| !name.starts_with('#'))
        .map(|(name, value)| (name.to_lowercase(), unquoted(value)))
        .collect::<BTreeMap<_, _>>();

    let told = |name: &str| release.get(name).cloned().unwrap_or_default();

    let version = told("version_id");
    let codename = Some(told("version_codename"))
        .filter(|codename| !codename.is_empty())
        .or_else(|| in_brackets(&told("version")))
        .unwrap_or_default();

    let distribution = Distribution {
        name: Some(told("pretty_name"))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| told("name")),
        id: told("id").to_lowercase(),
        version_parts: parts_of(&version),
        version,
        like: told("id_like"),
        codename,
        release_info: BTreeMap::new(),
        kernel_version: tree.line("proc/sys/kernel/osrelease").unwrap_or_default(),
    };

    if !distribution.codename.is_empty() {
        release.insert("codename".to_owned(), distribution.codename.clone());
    }

    Distribution {
        release_info: release,
        ..distribution
    }
}

fn unquoted(value: &str) -> String {
    let inside = ['"', '\'']
        .iter()
        .find_map(|quote| value.strip_prefix(*quote)?.strip_suffix(*quote));

    let Some(inside) = inside else {
        return value.to_owned();
    };

    let mut text = String::with_capacity(inside.len());
    let mut signs = inside.chars();

    while let Some(sign) = signs.next() {
        match sign {
            '\\' => text.extend(signs.next()),
            _ => text.push(sign),
        }
    }

    text
}

fn in_brackets(version: &str) -> Option<String> {
    let (_, rest) = version.split_once('(')?;
    let (inside, _) = rest.split_once(')')?;

    Some(inside.to_lowercase())
}

fn parts_of(version: &str) -> VersionParts {
    let mut parts = version.split('.').map(|part| {
        part.chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
    });

    let mut next = || parts.next().unwrap_or_default();

    VersionParts {
        major: next(),
        minor: next(),
        build_number: next(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quoted_value_loses_its_quotes_and_its_escapes() {
        assert_eq!(unquoted("arch"), "arch");
        assert_eq!(unquoted("'Arch Linux'"), "Arch Linux");
        assert_eq!(unquoted(r#""a \"b\" \$c""#), r#"a "b" $c"#);
        assert_eq!(unquoted("\""), "\"");
    }

    #[test]
    fn a_version_is_told_in_parts() {
        let parts = parts_of("22.04.3");

        assert_eq!(
            (&*parts.major, &*parts.minor, &*parts.build_number),
            ("22", "04", "3")
        );
        assert_eq!(parts_of(""), VersionParts::default());
    }
}
