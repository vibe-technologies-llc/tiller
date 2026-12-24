use std::collections::{BTreeMap, BTreeSet};

use tiller_macros::{ConfigFolder, Edit};

const NEXT_FILE: &str = "\n====";
const OUT_OF_REACH: &str = "out-of-reach.cfg";

#[derive(Clone, Debug)]
pub struct MadeUpConfig(BTreeMap<String, Vec<u8>>);

impl ConfigFolder for MadeUpConfig {
    type Refusal = &'static str;

    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, Self::Refusal> {
        assert!(could_be_a_path(path));

        if path == OUT_OF_REACH {
            return Err("a link leads out");
        }

        Ok(self.0.get(path).cloned())
    }

    fn names_in(&self, folder: &str) -> Result<Vec<String>, Self::Refusal> {
        let below = if folder.is_empty() {
            String::new()
        } else {
            format!("{folder}/")
        };

        let names = self
            .0
            .keys()
            .filter_map(|path| path.strip_prefix(&below)?.split('/').next())
            .map(str::to_owned)
            .collect::<BTreeSet<_>>();

        Ok(names.into_iter().collect())
    }

    fn inside(&self, absolute: &str) -> Option<String> {
        absolute.strip_prefix("/config/").map(str::to_owned)
    }

    fn refusal_to_change(&self, _path: &str) -> Option<Self::Refusal> {
        None
    }
}

fn could_be_a_path(path: &str) -> bool {
    path.split('/').all(|name| !matches!(name, "" | "." | ".."))
}

impl MadeUpConfig {
    pub const MAIN: &str = "printer.cfg";

    pub fn written_as(text: &str) -> Self {
        let mut files = text.split(NEXT_FILE);

        let main = files.next().unwrap_or_default();

        let others = files.filter_map(|file| {
            let (path, contents) = file.split_once('\n')?;
            let path = path.trim();

            could_be_a_path(path).then(|| (path.to_owned(), contents.as_bytes().to_vec()))
        });

        Self(
            others
                .chain([(Self::MAIN.to_owned(), main.as_bytes().to_vec())])
                .collect(),
        )
    }

    #[must_use]
    pub fn with(&self, edits: &[Edit]) -> Self {
        let mut after = self.clone();

        for edit in edits {
            assert_eq!(self.0.get(&edit.path), edit.before.as_ref());

            after.0.insert(edit.path.clone(), edit.after.clone());
        }

        after
    }
}
