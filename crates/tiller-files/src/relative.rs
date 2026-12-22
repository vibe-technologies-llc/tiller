use std::{
    fmt::{self, Display, Formatter},
    path::{Component, Path, PathBuf},
};

use crate::{FilesError, known::moved_along};

const LONGEST_NAME: usize = 255;
const LONGEST_PATH: usize = 4096;

#[derive(Clone, Debug, Default, Hash, PartialEq, Eq)]
pub struct RelativePath(PathBuf);

impl RelativePath {
    pub fn parse(text: &str) -> Result<Self, FilesError> {
        if text.len() > LONGEST_PATH {
            return Err(FilesError::TooLong);
        }

        let escapes = || FilesError::Escapes(text.to_owned());

        if text.contains(['\0', '\\']) {
            return Err(escapes());
        }

        let mut path = PathBuf::new();

        for component in Path::new(text.trim_start_matches('/')).components() {
            match component {
                Component::Normal(name) if name.len() > LONGEST_NAME => {
                    return Err(FilesError::TooLong);
                }

                Component::Normal(name) => path.push(name),
                Component::CurDir => {}

                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(escapes());
                }
            }
        }

        Ok(Self(path))
    }

    pub fn as_path(&self) -> &Path {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.as_os_str().is_empty()
    }

    pub fn name(&self) -> Option<&str> {
        self.0.file_name()?.to_str()
    }

    pub fn components(&self) -> impl Iterator<Item = &str> {
        self.0.iter().filter_map(|name| name.to_str())
    }

    #[must_use]
    pub fn join(&self, below: &Self) -> Self {
        Self(self.0.join(&below.0))
    }

    pub fn moved_along(&self, from: &Self, to: &Self) -> Option<Self> {
        self.0
            .starts_with(&from.0)
            .then(|| Self(moved_along(&self.0, &from.0, &to.0)))
    }

    pub(crate) fn from_real(inside: &Path) -> Self {
        Self(inside.to_owned())
    }

    pub(crate) fn with_extension(&self, extension: &str) -> Self {
        Self(self.0.with_extension(extension))
    }

    pub(crate) fn parent(&self) -> Option<Self> {
        self.0.parent().map(|parent| Self(parent.to_owned()))
    }

    pub(crate) fn child(&self, name: &str) -> Self {
        Self(self.0.join(name))
    }

    pub(crate) fn split_first(&self) -> Option<(&str, Self)> {
        let mut components = self.0.components();

        let first = components.next()?.as_os_str().to_str()?;

        Some((first, Self(components.as_path().to_owned())))
    }
}

impl Display for RelativePath {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.0.display().fmt(formatter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_that_climbs_is_refused() {
        for text in ["../printer.cfg", "a/../../b", "a\\..\\b", "a\0b", ".."] {
            assert!(
                matches!(RelativePath::parse(text), Err(FilesError::Escapes(named)) if named == text),
                "{text:?}"
            );
        }
    }

    #[test]
    fn slashes_and_dots_are_settled() {
        let parsed = RelativePath::parse("//parts/./benchy.gcode/").unwrap();

        assert_eq!(parsed.as_path(), Path::new("parts/benchy.gcode"));
    }

    #[test]
    fn a_name_no_file_system_takes_is_refused_without_being_repeated() {
        for text in ["a".repeat(LONGEST_NAME + 1), "a/".repeat(LONGEST_PATH)] {
            assert!(matches!(
                RelativePath::parse(&text),
                Err(FilesError::TooLong)
            ));
        }
    }
}
