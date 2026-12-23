use std::collections::HashMap;

const LONGEST_LABEL: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dialect {
    Cura,
    PrusaSlicer,
    IdeaMaker,
    KiriMoto,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark<'a> {
    Name(&'a str),
    Object(&'a str),
    NoObject,
}

impl<'a> Mark<'a> {
    fn parse(comment: &'a str) -> Option<(Dialect, Self)> {
        let after = |prefix: &str| comment.strip_prefix(prefix).map(str::trim);
        let starts_with_any =
            |prefixes: &[&str]| prefixes.iter().any(|prefix| comment.starts_with(prefix));

        if let Some(mesh) = after("MESH:") {
            return Some((Dialect::Cura, Self::object_unless(mesh, "NONMESH")));
        }

        if starts_with_any(&["LAYER:", "TIME_ELAPSED:"]) {
            return Some((Dialect::Cura, Self::NoObject));
        }

        if let Some(object) = after("printing object ") {
            return Some((Dialect::PrusaSlicer, Self::Object(object)));
        }

        if starts_with_any(&["stop printing object"]) {
            return Some((Dialect::PrusaSlicer, Self::NoObject));
        }

        if let Some(name) = after("PRINTING:") {
            return Some((Dialect::IdeaMaker, Self::Name(name)));
        }

        if let Some(id) = after("PRINTING_ID:") {
            return Some((Dialect::IdeaMaker, Self::object_unless(id, "-1")));
        }

        if starts_with_any(&["PRINTING_TIME:"]) {
            return Some((Dialect::IdeaMaker, Self::NoObject));
        }

        if let Some(id) = after("start object id:") {
            return Some((Dialect::KiriMoto, Self::Object(id)));
        }

        starts_with_any(&["end object id:"]).then_some((Dialect::KiriMoto, Self::NoObject))
    }

    fn object_unless(label: &'a str, no_object: &str) -> Self {
        if label == no_object {
            Self::NoObject
        } else {
            Self::Object(label)
        }
    }
}

#[derive(Debug, Default)]
pub struct ObjectMarks {
    dialect: Option<Dialect>,
    last_name: Option<String>,
    known: HashMap<String, usize>,
    names: Vec<String>,
    current: Option<usize>,
}

impl ObjectMarks {
    pub fn read(&mut self, comment: &str) {
        let comment = comment.trim_start_matches(';').trim();
        let Some((dialect, mark)) = Mark::parse(comment) else {
            return;
        };

        let is_spoken = match mark {
            Mark::NoObject => self.dialect == Some(dialect),
            Mark::Name(_) | Mark::Object(_) => *self.dialect.get_or_insert(dialect) == dialect,
        };

        if !is_spoken {
            return;
        }

        match mark {
            Mark::NoObject => self.current = None,
            Mark::Name(name) => self.last_name = Some(shortened(name)),

            Mark::Object(label) => {
                self.current = (label.len() <= LONGEST_LABEL).then(|| self.index_of(label));
            }
        }
    }

    pub fn current(&self) -> Option<usize> {
        self.current
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    fn index_of(&mut self, label: &str) -> usize {
        if let Some(known) = self.known.get(label) {
            return *known;
        }

        let index = self.names.len();

        let name = match self.dialect {
            Some(Dialect::IdeaMaker) => self.last_name.clone().unwrap_or_default(),
            Some(Dialect::KiriMoto) => format!("object {label}"),
            _ => label.to_owned(),
        };

        self.names.push(name);
        self.known.insert(label.to_owned(), index);

        index
    }
}

fn shortened(name: &str) -> String {
    name.chars().take(LONGEST_LABEL).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn currents(comments: &[&str]) -> Vec<Option<String>> {
        let mut marks = ObjectMarks::default();

        comments
            .iter()
            .map(|comment| {
                marks.read(comment);

                marks.current().map(|index| marks.names()[index].clone())
            })
            .collect()
    }

    fn named(names: &[&str]) -> Vec<Option<String>> {
        names
            .iter()
            .map(|name| (!name.is_empty()).then(|| (*name).to_owned()))
            .collect()
    }

    #[test]
    fn a_mesh_of_cura_ends_with_the_next_one_and_with_its_layer() {
        let comments = [
            ";LAYER:0",
            ";MESH:a.stl",
            ";TYPE:WALL-INNER",
            ";MESH:b c.stl",
            ";MESH:NONMESH",
            ";MESH:a.stl",
            ";LAYER:1",
            ";MESH:a.stl",
            ";TIME_ELAPSED:3.5",
        ];

        assert_eq!(
            currents(&comments),
            named(&[
                "", "a.stl", "a.stl", "b c.stl", "", "a.stl", "", "a.stl", ""
            ])
        );
    }

    #[test]
    fn copies_in_prusaslicer_are_objects_of_their_own() {
        let comments = [
            "; printing object cube id:0 copy 0",
            "; stop printing object cube id:0 copy 0",
            "; printing object cube id:0 copy 1",
            ";LAYER:4",
            "; stop printing object cube id:0 copy 1",
            "; INIT printing object cube id:0 copy 1",
        ];

        assert_eq!(
            currents(&comments),
            named(&[
                "cube id:0 copy 0",
                "",
                "cube id:0 copy 1",
                "cube id:0 copy 1",
                "",
                ""
            ])
        );
    }

    #[test]
    fn ideamaker_tells_objects_apart_by_number_and_names_what_is_none() {
        let mut marks = ObjectMarks::default();
        let mut indexes = Vec::new();

        for comment in [
            ";LAYER:0",
            ";PRINTING: NON-OBJECT",
            ";PRINTING_ID: -1",
            ";PRINTING: cube.3mf",
            ";PRINTING_ID: 0",
            ";PRINTING: cube.3mf",
            ";PRINTING_ID: 1",
            ";PRINTING_TIME: 20",
        ] {
            marks.read(comment);
            indexes.push(marks.current());
        }

        assert_eq!(
            indexes,
            [None, None, None, None, Some(0), Some(0), Some(1), None]
        );
        assert_eq!(marks.names(), ["cube.3mf", "cube.3mf"]);
    }

    #[test]
    fn kirimoto_gives_numbers_only() {
        let comments = ["; start object id: 107", "; end object id: 107"];

        assert_eq!(currents(&comments), named(&["object 107", ""]));
    }

    #[test]
    fn marks_of_another_slicer_do_not_count_once_one_has_spoken() {
        let comments = [
            "; printing object a id:0 copy 0",
            ";MESH:b",
            ";TIME_ELAPSED:1",
            "; end object id: 3",
        ];

        assert_eq!(currents(&comments), named(&["a id:0 copy 0"; 4]));
    }

    #[test]
    fn a_name_without_measure_is_no_object() {
        let endless = format!(";MESH:{}", "a".repeat(LONGEST_LABEL + 1));

        assert_eq!(currents(&[";MESH:a", &endless]), named(&["a", ""]));
    }
}
