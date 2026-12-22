use std::path::{Component, Path, PathBuf};

use crate::FilesError;

#[derive(Clone, Debug, Default, Hash, PartialEq, Eq)]
pub struct RelativePath(PathBuf);

impl RelativePath {
    pub fn parse(text: &str) -> Result<Self, FilesError> {
        let escapes = || FilesError::Escapes(text.to_owned());

        if text.contains(['\0', '\\']) {
            return Err(escapes());
        }

        let mut path = PathBuf::new();

        for component in Path::new(text.trim_start_matches('/')).components() {
            match component {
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
}
