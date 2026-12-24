use std::io::Cursor;

use proptest::{collection::vec, prelude::*};
use tiller_gcode::{Bounds, read_metadata};

const CELL: f64 = 80.0;
const CELLS_IN_A_ROW: usize = 3;
const PURGE_NEAR_THE_EDGE: &str = ";TYPE:Custom\nG1 Z60\nG1 X-40 Y-40 F9000\nG1 X200 Y-40 E30\n";

#[derive(Clone, Copy, Debug)]
enum Naming {
    OwnNames,
    OneName,
}

#[derive(Clone, Copy, Debug)]
enum Extruder {
    Absolute,
    Relative,
}

#[derive(Clone, Debug)]
struct Plate {
    parts: Vec<Part>,
    naming: Naming,
    extruder: Extruder,
    lifts_between_moves: bool,
    raises_with_relative_moves: bool,
    purges_between_parts: bool,
}

#[derive(Clone, Debug)]
struct Part {
    side: f64,
    reach: [f64; 4],
    layers: u32,
    layers_of_support_alone: u32,
    rings_in_a_layer: usize,
}

fn part() -> impl Strategy<Value = Part> {
    (
        10.0..30.0,
        [0.0..20.0, 0.0..20.0, 0.0..20.0, 0.0..20.0],
        1_u32..120,
        0_u32..40,
        1_usize..150,
    )
        .prop_map(
            |(side, reach, layers, layers_of_support_alone, rings_in_a_layer)| Part {
                side,
                reach,
                layers,
                layers_of_support_alone,
                rings_in_a_layer,
            },
        )
}

fn plate() -> impl Strategy<Value = Plate> {
    (
        vec(part(), 2..=6),
        prop_oneof![Just(Naming::OwnNames), Just(Naming::OneName)],
        prop_oneof![Just(Extruder::Absolute), Just(Extruder::Relative)],
        any::<[bool; 3]>(),
    )
        .prop_map(|(parts, naming, extruder, habits)| {
            let [
                lifts_between_moves,
                raises_with_relative_moves,
                purges_between_parts,
            ] = habits;

            Plate {
                parts,
                naming,
                extruder,
                lifts_between_moves,
                raises_with_relative_moves,
                purges_between_parts,
            }
        })
}

impl Part {
    fn outline(&self, index: usize) -> [f64; 4] {
        let along = |cell: usize| f64::from(u32::try_from(cell).unwrap()) * CELL;
        let left = along(index % CELLS_IN_A_ROW);
        let front = along(index / CELLS_IN_A_ROW);

        [left, front, left + self.side, front + self.side]
    }

    fn support(&self, index: usize) -> [f64; 4] {
        let [left, front, right, back] = self.outline(index);
        let [to_the_left, to_the_front, to_the_right, to_the_back] = self.reach;

        [
            left - to_the_left,
            front - to_the_front,
            right + to_the_right,
            back + to_the_back,
        ]
    }
}

impl Plate {
    fn name(&self, index: usize) -> String {
        match self.naming {
            Naming::OwnNames => format!("cube_stl (Instance {index})"),
            Naming::OneName => "cube_stl".into(),
        }
    }

    fn ring(&self, [left, front, right, back]: [f64; 4], height: f64) -> String {
        let (reset, [first, second, third, last]) = match self.extruder {
            Extruder::Absolute => ("G92 E0\n", [0.5, 1.0, 1.5, 2.0]),
            Extruder::Relative => ("", [0.5; 4]),
        };
        let lifted = if self.lifts_between_moves {
            format!("G1 Z{:.2}\n", height + 0.6)
        } else {
            String::new()
        };

        format!(
            "{lifted}G1 X{left:.3} Y{front:.3} F9000\nG1 Z{height:.2}\n{reset}\
             G1 X{right:.3} Y{front:.3} E{first}\nG1 X{right:.3} Y{back:.3} E{second}\n\
             G1 X{left:.3} Y{back:.3} E{third}\nG1 X{left:.3} Y{front:.3} E{last}\n"
        )
    }

    fn layer(&self, index: usize, layer: u32) -> String {
        let part = &self.parts[index];
        let height = f64::from(layer + 1) * 0.2;

        let raised = if self.raises_with_relative_moves {
            "G91\nG1 X3 Y3 Z1\nG1 X-3 Y-3 Z-1\nG90\n"
        } else {
            ""
        };
        let label = if layer == 0 {
            format!("EXCLUDE_OBJECT_START NAME='{}'\n", self.name(index))
        } else {
            String::new()
        };
        let support = self
            .ring(part.support(index), height)
            .repeat(part.rings_in_a_layer);
        let wall = if layer >= part.layers_of_support_alone {
            self.ring(part.outline(index), height)
                .repeat(part.rings_in_a_layer)
        } else {
            String::new()
        };

        format!(
            ";LAYER_CHANGE\n;Z:{height:.2}\n;HEIGHT:0.2\nG1 Z{height:.2} F720\n{raised}{label}\
             ;TYPE:Support material\n{support};TYPE:Perimeter\n{wall}"
        )
    }

    fn printed(&self, index: usize) -> String {
        let part = &self.parts[index];
        let layers = part.layers + part.layers_of_support_alone;
        let end = format!("EXCLUDE_OBJECT_END NAME='{}'\n", self.name(index));

        (0..layers)
            .map(|layer| self.layer(index, layer))
            .chain([end])
            .collect()
    }

    fn definition(&self, index: usize) -> String {
        let [left, front, right, back] = self.parts[index].outline(index);

        format!(
            "EXCLUDE_OBJECT_DEFINE NAME='{}' POLYGON=[[{left:.3},{front:.3}],\
             [{right:.3},{front:.3}],[{right:.3},{back:.3}],[{left:.3},{back:.3}]]\n",
            self.name(index)
        )
    }

    fn sliced(&self) -> String {
        let indexes = || 0..self.parts.len();

        let definitions: String = indexes().map(|index| self.definition(index)).collect();
        let printed: Vec<String> = indexes().map(|index| self.printed(index)).collect();
        let between = if self.purges_between_parts {
            PURGE_NEAR_THE_EDGE
        } else {
            "G1 Z60\nG1 X0 Y0 F9000\n"
        };
        let extruder = match self.extruder {
            Extruder::Absolute => "M82",
            Extruder::Relative => "M83",
        };

        format!(
            "; generated by PrusaSlicer 2.9.4 on 2025-10-27 at 12:44:25 UTC\n{definitions}G90\n\
             {extruder}\n{};TYPE:Custom\nM84\n; complete_objects = 1\n",
            printed.join(between)
        )
    }

    fn around_every_support(&self) -> Bounds {
        let around = |bounds: Bounds, [left, front, right, back]: [f64; 4]| Bounds {
            minimum: [bounds.minimum[0].min(left), bounds.minimum[1].min(front)],
            maximum: [bounds.maximum[0].max(right), bounds.maximum[1].max(back)],
        };
        let nothing = Bounds {
            minimum: [f64::INFINITY; 2],
            maximum: [f64::NEG_INFINITY; 2],
        };

        self.parts
            .iter()
            .enumerate()
            .map(|(index, part)| part.support(index))
            .fold(nothing, around)
    }
}

fn are_the_same(one: Bounds, other: Bounds) -> bool {
    let corners = |bounds: Bounds| [bounds.minimum, bounds.maximum];

    corners(one)
        .iter()
        .flatten()
        .zip(corners(other).iter().flatten())
        .all(|(one, other)| (one - other).abs() < 0.002)
}

fn slight(reach: [f64; 4]) -> Part {
    Part {
        side: 10.0,
        reach,
        layers: 1,
        layers_of_support_alone: 0,
        rings_in_a_layer: 1,
    }
}

fn of_one_name(parts: Vec<Part>) -> Plate {
    Plate {
        parts,
        naming: Naming::OneName,
        extruder: Extruder::Absolute,
        lifts_between_moves: false,
        raises_with_relative_moves: false,
        purges_between_parts: false,
    }
}

fn bounds_read_from(plate: &Plate) -> Bounds {
    let metadata = read_metadata(Cursor::new(plate.sliced())).unwrap().metadata;

    metadata.first_layer_bounds.unwrap()
}

#[track_caller]
fn assert_every_support_is_within_the_bounds(plate: &Plate) {
    let bounds = bounds_read_from(plate);
    let wanted = plate.around_every_support();

    assert!(
        are_the_same(bounds, wanted),
        "{bounds:?} and not {wanted:?}"
    );
}

#[test]
fn the_support_of_a_part_of_too_few_strokes_to_be_told_by_its_outline_is_within_the_bounds() {
    let plate = of_one_name(vec![
        slight([3.199, 0.0, 1.79, 0.0]),
        slight([0.0, 0.0, 0.0, 3.84]),
    ]);

    assert_every_support_is_within_the_bounds(&plate);
}

#[test]
fn the_support_of_a_tall_part_after_one_of_too_few_strokes_is_within_the_bounds() {
    let tall = Part {
        layers: 100,
        rings_in_a_layer: 100,
        ..slight([0.0, 0.0, 0.0, 7.5])
    };

    let plate = of_one_name(vec![slight([4.0; 4]), tall]);

    assert_every_support_is_within_the_bounds(&plate);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn the_supports_of_every_part_are_within_the_bounds_whatever_is_printed_around_them(
        plate in plate(),
    ) {
        let bounds = bounds_read_from(&plate);

        prop_assert!(
            are_the_same(bounds, plate.around_every_support()),
            "{bounds:?} and not {:?}",
            plate.around_every_support()
        );
    }
}
