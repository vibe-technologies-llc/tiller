use crate::{Bounds, motion::FARTHEST};

const DEFINE: &str = "EXCLUDE_OBJECT_DEFINE";
const START: &[u8] = b"EXCLUDE_OBJECT_START";
const END: &[u8] = b"EXCLUDE_OBJECT_END";
const MOST_OBJECTS: usize = 4096;

#[derive(Clone, Debug, PartialEq)]
pub struct PrintObject {
    pub name: String,
    pub center: Option<[f64; 2]>,
    pub polygon: Vec<[f64; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boundary {
    Start,
    End,
}

impl Boundary {
    pub fn parse(code: &[u8]) -> Option<Self> {
        let command = code
            .split(|byte| byte.is_ascii_whitespace() || *byte == b';')
            .next()?;

        if command.eq_ignore_ascii_case(START) {
            Some(Self::Start)
        } else {
            command.eq_ignore_ascii_case(END).then_some(Self::End)
        }
    }
}

#[derive(Debug, Default)]
pub struct Objects {
    pub found: Vec<PrintObject>,
    has_more: bool,
}

impl Objects {
    pub fn read(&mut self, code: &str) {
        let Some(object) = parse(code) else { return };

        if self.found.len() < MOST_OBJECTS {
            self.found.push(object);
        } else {
            self.has_more = true;
        }
    }

    fn are_all_outlined(&self) -> bool {
        let are_outlined = self.found.iter().all(|object| !object.polygon.is_empty());

        !self.found.is_empty() && !self.has_more && are_outlined
    }

    pub fn bounds(&self) -> Option<Bounds> {
        let corners = self.found.iter().flat_map(|object| object.polygon.iter());

        self.are_all_outlined()
            .then(|| Bounds::around(corners.copied()))
            .flatten()
    }
}

pub fn name_in(code: &str) -> Option<&str> {
    let (_, parameters) = code.trim_start().split_once(char::is_whitespace)?;

    Parameters(parameters)
        .find(|(key, _)| key.eq_ignore_ascii_case("NAME"))
        .map(|(_, name)| name)
}

fn parse(code: &str) -> Option<PrintObject> {
    let (command, parameters) = code.trim_start().split_once(char::is_whitespace)?;

    if !command.eq_ignore_ascii_case(DEFINE) {
        return None;
    }

    let mut name = None;
    let mut center = None;
    let mut polygon = Vec::new();

    for (key, value) in Parameters(parameters) {
        if key.eq_ignore_ascii_case("NAME") {
            name = Some(value.to_owned());
        } else if key.eq_ignore_ascii_case("CENTER") {
            center = parse_point(value);
        } else if key.eq_ignore_ascii_case("POLYGON") {
            polygon = parse_polygon(value).unwrap_or_default();
        }
    }

    Some(PrintObject {
        name: name.filter(|name| !name.is_empty())?,
        center,
        polygon,
    })
}

fn parse_point(text: &str) -> Option<[f64; 2]> {
    let (x, y) = text.split_once(',')?;

    let point = [x.trim().parse().ok()?, y.trim().parse().ok()?];

    is_reachable(&point).then_some(point)
}

fn parse_polygon(text: &str) -> Option<Vec<[f64; 2]>> {
    let polygon: Vec<[f64; 2]> = serde_json::from_str(text).ok()?;

    polygon.iter().all(is_reachable).then_some(polygon)
}

fn is_reachable(point: &[f64; 2]) -> bool {
    point.iter().all(|value| value.abs() <= FARTHEST)
}

struct Parameters<'a>(&'a str);

impl<'a> Iterator for Parameters<'a> {
    type Item = (&'a str, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        let (key, rest) = self.0.trim_start().split_once('=')?;

        let quote = rest
            .chars()
            .next()
            .filter(|character| matches!(character, '"' | '\''));

        let (value, rest) = match quote {
            Some(quote) => rest[1..].split_once(quote)?,
            None => rest.split_once(char::is_whitespace).unwrap_or((rest, "")),
        };

        self.0 = rest;

        Some((key, value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(lines: &[&str]) -> Objects {
        let mut objects = Objects::default();

        for line in lines {
            objects.read(line);
        }

        objects
    }

    #[test]
    fn an_object_is_read_with_its_outline() {
        let objects = read(&[
            "EXCLUDE_OBJECT_DEFINE NAME=cube_id_0_copy_0 CENTER=15,-5.5 POLYGON=[[10,-10],[20,-10],[20,-1.5]]",
            "exclude_object_define NAME='two words' POLYGON=\"[[0, 0], [1, 1]]\"",
        ]);

        assert_eq!(
            objects.found,
            [
                PrintObject {
                    name: "cube_id_0_copy_0".into(),
                    center: Some([15.0, -5.5]),
                    polygon: vec![[10.0, -10.0], [20.0, -10.0], [20.0, -1.5]],
                },
                PrintObject {
                    name: "two words".into(),
                    center: None,
                    polygon: vec![[0.0, 0.0], [1.0, 1.0]],
                },
            ]
        );
        assert_eq!(
            objects.bounds(),
            Some(Bounds {
                minimum: [0.0, -10.0],
                maximum: [20.0, 1.0],
            })
        );
    }

    #[test]
    fn one_object_without_an_outline_leaves_the_bounds_to_the_moves() {
        let objects = read(&[
            "EXCLUDE_OBJECT_DEFINE NAME=a POLYGON=[[0,0],[1,1]]",
            "EXCLUDE_OBJECT_DEFINE NAME=b CENTER=1,1",
        ]);

        assert_eq!(objects.found.len(), 2);
        assert_eq!(objects.bounds(), None);
    }

    #[test]
    fn a_broken_definition_is_no_object_or_has_no_outline() {
        let nameless = read(&["EXCLUDE_OBJECT_DEFINE RESET=1", "EXCLUDE_OBJECT_DEFINE"]);
        let broken = read(&[
            "EXCLUDE_OBJECT_DEFINE NAME=a CENTER=nan,inf POLYGON=[[0,0],[1",
            "EXCLUDE_OBJECT_DEFINE NAME=b CENTER=1 POLYGON=[[1e300,0]]",
        ]);

        assert_eq!(nameless.found, []);
        assert!(
            broken
                .found
                .iter()
                .all(|object| object.center.is_none() && object.polygon.is_empty())
        );
    }
}
