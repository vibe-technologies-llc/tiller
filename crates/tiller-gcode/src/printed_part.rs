use std::collections::HashMap;

use crate::{
    PrintObject,
    first_layer::{Drawn, Feature},
    motion::Stroke,
    outline::Outline,
};

pub const AT_THE_PART: f64 = 1.0;
pub const HOWEVER_FAR: f64 = f64::INFINITY;

const TIMES_NEARER_THAN_THE_NEXT: f64 = 2.0;
const STROKES_THAT_TELL: usize = 8;
const HIGHER_THAN_ANY_LAYER: f64 = 2.0;
const MOST_COMPARED: usize = 1 << 23;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Outlined(usize),
    Undefined(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub offset: u64,
    pub part: Part,
    pub height: Option<f64>,
}

impl Place {
    pub fn is_further_up_the_part_of(&self, earlier: &Self) -> bool {
        let has_come_down = self
            .height
            .zip(earlier.height)
            .is_some_and(|(now, before)| now < before - HIGHER_THAN_ANY_LAYER);

        self.part == earlier.part && !has_come_down
    }
}

#[derive(Debug)]
pub struct Parts {
    outlines: Vec<Outline>,
    by_name: HashMap<String, Vec<usize>>,
    compared: usize,
}

impl Parts {
    pub fn of(objects: &[PrintObject]) -> Self {
        let mut distinct: Vec<&PrintObject> = Vec::new();
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();

        for object in objects {
            let namesakes = by_name.entry(object.name.clone()).or_default();
            let is_repeated = namesakes
                .iter()
                .any(|index| distinct[*index].polygon == object.polygon);

            if !is_repeated {
                namesakes.push(distinct.len());
                distinct.push(object);
            }
        }

        Self {
            outlines: distinct
                .into_iter()
                .map(|object| Outline::around(&object.polygon))
                .collect(),
            by_name,
            compared: 0,
        }
    }

    pub fn share_names(&self) -> bool {
        self.by_name.values().any(|namesakes| namesakes.len() > 1)
    }

    pub fn named(&self, name: &str) -> Option<Part> {
        match self.by_name.get(name).map(Vec::as_slice) {
            Some([only]) => Some(Part::Outlined(*only)),
            Some(_) => None,
            None => Some(Part::Undefined(name.to_owned())),
        }
    }

    fn printed_at(&mut self, point: [f64; 2], farthest: f64) -> Option<usize> {
        self.compared = self.compared.saturating_add(self.outlines.len());

        if self.compared > MOST_COMPARED {
            return None;
        }

        let mut nearest = None;
        let mut to_the_nearest = f64::INFINITY;
        let mut to_the_next = f64::INFINITY;

        for (index, outline) in self.outlines.iter().enumerate() {
            let distance = outline.distance_to(point);

            if distance < to_the_nearest {
                to_the_next = to_the_nearest;
                to_the_nearest = distance;
                nearest = Some(index);
            } else {
                to_the_next = to_the_next.min(distance);
            }
        }

        let is_clear = to_the_next > TIMES_NEARER_THAN_THE_NEXT * to_the_nearest.max(AT_THE_PART);

        nearest.filter(|_| to_the_nearest <= farthest && is_clear)
    }
}

#[derive(Debug)]
struct Run {
    part: usize,
    offset: u64,
    height: Option<f64>,
    strokes: usize,
}

#[derive(Debug, Default)]
pub struct Evidence {
    run: Option<Run>,
}

impl Evidence {
    pub fn read(
        &mut self,
        offset: u64,
        (stroke, drawn): (&Stroke, Drawn),
        parts: &mut Parts,
        farthest: f64,
    ) {
        let may_tell = matches!(drawn.feature, Feature::Part | Feature::BrimOrSupport);

        if !may_tell || self.has_told() {
            return;
        }

        let Some(part) = parts.printed_at(stroke.to, farthest) else {
            return;
        };

        match &mut self.run {
            Some(run) if run.part == part => {
                run.strokes += 1;
                run.height = stroke.height.or(run.height);
            }

            run => {
                *run = Some(Run {
                    part,
                    offset,
                    height: stroke.height,
                    strokes: 1,
                });
            }
        }
    }

    pub fn forget(&mut self) {
        self.run = None;
    }

    pub fn place(&self) -> Option<Place> {
        let run = self.run.as_ref().filter(|_| self.has_told())?;

        Some(Place {
            offset: run.offset,
            part: Part::Outlined(run.part),
            height: run.height,
        })
    }

    pub fn has_told(&self) -> bool {
        self.run
            .as_ref()
            .is_some_and(|run| run.strokes >= STROKES_THAT_TELL)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(name: &str, from: f64, to: f64) -> PrintObject {
        PrintObject {
            name: name.into(),
            center: None,
            polygon: vec![[from, from], [to, from], [to, to], [from, to]],
        }
    }

    fn evidence_of(points: &[[f64; 2]], drawn: Drawn, farthest: f64) -> Option<Part> {
        let mut parts = Parts::of(&[square("a", 0.0, 20.0), square("b", 60.0, 80.0)]);
        let mut evidence = Evidence::default();

        for (offset, point) in (0..).zip(points) {
            let stroke = Stroke::straight(None, *point);

            evidence.read(offset, (&stroke, drawn), &mut parts, farthest);
        }

        evidence.place().map(|place| place.part)
    }

    #[test]
    fn enough_strokes_within_one_outline_tell_its_part_whatever_was_drawn_elsewhere() {
        let purge = [90.0, 0.0];
        let points = [&[[10.0, 10.0]; 3][..], &[purge], &[[70.0, 70.0]; 8]].concat();

        assert_eq!(
            evidence_of(&points, Drawn::default(), AT_THE_PART),
            Some(Part::Outlined(1))
        );
        assert_eq!(
            evidence_of(&points[..11], Drawn::default(), AT_THE_PART),
            None
        );
    }

    #[test]
    fn beside_the_outlines_only_the_clearly_nearest_one_tells() {
        let near_the_first = [[30.0, 10.0]; 8];
        let between_the_two = [[40.0, 42.0]; 8];

        let told = |points, farthest| evidence_of(points, Drawn::default(), farthest);

        assert_eq!(told(&near_the_first, AT_THE_PART), None);
        assert_eq!(told(&near_the_first, HOWEVER_FAR), Some(Part::Outlined(0)));
        assert_eq!(told(&between_the_two, HOWEVER_FAR), None);
    }

    #[test]
    fn a_skirt_a_tower_and_custom_code_tell_nothing() {
        for feature in [Feature::Skirt, Feature::PrimeTower, Feature::StartCode] {
            let drawn = Drawn {
                feature,
                is_in_an_object: false,
            };

            assert_eq!(evidence_of(&[[10.0, 10.0]; 20], drawn, HOWEVER_FAR), None);
        }
    }

    #[test]
    fn a_name_tells_its_part_unless_two_outlines_share_it() {
        let parts = Parts::of(&[
            square("cube", 0.0, 20.0),
            square("lid", 60.0, 80.0),
            square("lid", 60.0, 80.0),
            square("cube", 100.0, 120.0),
        ]);

        assert!(parts.share_names());
        assert_eq!(parts.named("cube"), None);
        assert_eq!(parts.named("lid"), Some(Part::Outlined(1)));
        assert_eq!(parts.named("vase"), Some(Part::Undefined("vase".into())));
    }

    #[test]
    fn the_outlines_are_asked_only_so_many_times() {
        let mut parts = Parts::of(&[square("a", 0.0, 20.0), square("b", 60.0, 80.0)]);

        let before = parts.printed_at([10.0, 10.0], AT_THE_PART);

        parts.compared = MOST_COMPARED;

        let after = parts.printed_at([10.0, 10.0], AT_THE_PART);

        assert_eq!(before, Some(0));
        assert_eq!(after, None);
    }

    #[test]
    fn a_place_much_lower_than_an_earlier_one_belongs_to_another_part() {
        let place = |height| Place {
            offset: 0,
            part: Part::Outlined(0),
            height,
        };
        let earlier = place(Some(30.0));

        assert!(place(Some(29.8)).is_further_up_the_part_of(&earlier));
        assert!(place(None).is_further_up_the_part_of(&earlier));
        assert!(!place(Some(5.0)).is_further_up_the_part_of(&earlier));
    }
}
