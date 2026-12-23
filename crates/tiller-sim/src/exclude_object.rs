use serde_json::{Map, Value, json};

use crate::position::{Axis, EXTRUDER_AXIS, Position, difference};

#[derive(Clone, Debug, Default)]
pub struct ExcludeObject {
    objects: Vec<Map<String, Value>>,
    excluded: Vec<String>,
    current: Option<String>,
    skipped: Position,
}

impl ExcludeObject {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn define(&mut self, definition: Map<String, Value>) {
        self.objects.push(definition);
        self.objects
            .sort_by(|left, right| name_of(left).cmp(name_of(right)));
    }

    pub fn start(&mut self, name: &str) {
        if !self.objects.iter().any(|object| name_of(object) == name) {
            self.define(Map::from_iter([("name".to_owned(), name.into())]));
        }

        self.current = Some(name.to_owned());
    }

    pub fn end(&mut self) -> Option<String> {
        self.current.take()
    }

    pub fn current(&self) -> Option<&str> {
        self.current.as_deref()
    }

    pub fn exclude(&mut self, name: &str) {
        if !self.is_excluded(name) {
            self.excluded.push(name.to_owned());
            self.excluded.sort();
        }
    }

    pub fn include(&mut self, name: &str) {
        self.excluded.retain(|excluded| excluded != name);
    }

    pub fn include_all(&mut self) {
        self.excluded.clear();
    }

    pub fn is_excluded(&self, name: &str) -> bool {
        self.excluded.iter().any(|excluded| excluded == name)
    }

    pub fn has_exclusions(&self) -> bool {
        !self.excluded.is_empty()
    }

    pub fn object_count(&self) -> usize {
        self.objects.len()
    }

    pub fn outline(&self) -> Option<Vec<[f64; 2]>> {
        let polygons: Option<Vec<_>> = self.objects.iter().map(polygon_of).collect();

        polygons.map(|polygons| polygons.concat())
    }

    pub fn object_names(&self) -> String {
        let names: Vec<&str> = self.objects.iter().map(name_of).collect();

        names.join(" ")
    }

    pub fn objects_as_json(&self) -> String {
        json!(self.objects).to_string()
    }

    pub fn excluded_names(&self) -> String {
        self.excluded.join(" ")
    }

    pub fn as_typed(&self, commanded: Position) -> Position {
        std::array::from_fn(|axis| commanded[axis] + self.skipped[axis])
    }

    pub fn redirect(&mut self, from: Position, to: Position) -> Option<Position> {
        let step = difference(to, from);

        if self.current().is_some_and(|name| self.is_excluded(name)) {
            for (skipped, moved) in self.skipped.iter_mut().zip(step) {
                *skipped += moved;
            }

            return None;
        }

        if step[Axis::X.index()] != 0.0 || step[Axis::Y.index()] != 0.0 {
            self.skipped[..EXTRUDER_AXIS].fill(0.0);
        } else if step[Axis::Z.index()] != 0.0 {
            self.skipped[Axis::Z.index()] = 0.0;
        }

        Some(difference(to, self.skipped))
    }

    pub fn status(&self) -> Value {
        json!({
            "objects": self.objects,
            "excluded_objects": self.excluded,
            "current_object": self.current
        })
    }
}

fn polygon_of(object: &Map<String, Value>) -> Option<Vec<[f64; 2]>> {
    object
        .get("polygon")?
        .as_array()?
        .iter()
        .map(|point| Some([point.get(0)?.as_f64()?, point.get(1)?.as_f64()?]))
        .collect()
}

fn name_of(object: &Map<String, Value>) -> &str {
    object
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_inside_an_excluded_object_are_swallowed_and_the_next_one_goes_straight_on() {
        let mut exclusion = ExcludeObject::default();
        let outside = [10.0, 10.0, 0.2, 1.0];
        let inside = [50.0, 50.0, 0.2, 9.0];
        let after = [80.0, 10.0, 0.2, 10.0];

        exclusion.start("CUBE");
        exclusion.exclude("CUBE");

        assert_eq!(exclusion.redirect(outside, inside), None);
        assert_eq!(exclusion.as_typed(outside), inside);

        exclusion.end();

        assert_eq!(
            exclusion.redirect(inside, after),
            Some([80.0, 10.0, 0.2, 2.0])
        );
    }
}
