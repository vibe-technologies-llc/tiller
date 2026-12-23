use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::printer::Rect;

const CORNERS_REACHED: f64 = 0.000_01;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MeshShape {
    Rectangular {
        area: Rect,
        count: [u32; 2],
    },
    Round {
        origin: [f64; 2],
        radius: f64,
        count: u32,
    },
}

#[derive(Clone, Debug)]
pub struct MeshSection {
    pub shape: MeshShape,
    pub adaptive_margin: Option<f64>,
    pub faulty: Vec<Rect>,
    pub zero_reference: Option<[f64; 2]>,
}

impl MeshSection {
    pub fn new(shape: MeshShape) -> Self {
        Self {
            shape,
            adaptive_margin: Some(0.0),
            faulty: Vec::new(),
            zero_reference: None,
        }
    }

    pub fn rectangular(minimum: [f64; 2], maximum: [f64; 2], count: [u32; 2]) -> Self {
        Self::new(MeshShape::Rectangular {
            area: Rect::new(minimum, maximum),
            count,
        })
    }

    pub fn round(radius: f64, count: u32) -> Self {
        Self::new(MeshShape::Round {
            origin: [0.0; 2],
            radius,
            count,
        })
    }

    pub fn settings(&self) -> Value {
        let mut settings = match self.shape {
            MeshShape::Rectangular { area, count } => json!({
                "mesh_min": area.minimum,
                "mesh_max": area.maximum,
                "probe_count": if count[0] == count[1] { vec![count[0]] } else { count.to_vec() },
            }),
            MeshShape::Round {
                origin,
                radius,
                count,
            } => json!({
                "mesh_radius": radius,
                "mesh_origin": origin,
                "round_probe_count": count,
            }),
        };

        if let Some(margin) = self.adaptive_margin {
            settings["adaptive_margin"] = margin.into();
        }

        if let Some(reference) = self.zero_reference {
            settings["zero_reference_position"] = json!(reference);
        }

        for (index, region) in self.faulty.iter().enumerate() {
            let number = index + 1;

            settings[format!("faulty_region_{number}_min")] = json!(region.minimum);
            settings[format!("faulty_region_{number}_max")] = json!(region.maximum);
        }

        settings
    }

    pub fn calibrate(&self, line: &str, outlines: Option<&[Rect]>) -> Result<Probed, MeshRefusal> {
        let mut words = line.split(' ');

        assert_eq!(words.next(), Some("BED_MESH_CALIBRATE"));

        let params: BTreeMap<&str, &str> =
            words.map(|word| word.split_once('=').unwrap()).collect();
        let mut asked = Asked {
            shape: self.shape.floored(),
            profile: Some(params.get("PROFILE").unwrap_or(&"default").to_string()),
        };

        asked.read(&params);

        if let Some(outlines) = outlines
            && params.get("ADAPTIVE") == Some(&"1")
            && !outlines.is_empty()
        {
            let margin = params["ADAPTIVE_MARGIN"].parse().unwrap();
            let outline = Rect::around(outlines.iter().flat_map(Rect::corners));

            asked.shape = self.shape.floored().adapted(outline, margin);
            asked.profile = None;
        }

        self.probe(asked)
    }

    fn probe(&self, asked: Asked) -> Result<Probed, MeshRefusal> {
        let grid = asked.shape.grid()?;
        let bounds = Rect::around(grid.points.iter().copied());

        let has_a_reference_to_probe = self
            .zero_reference
            .is_some_and(|reference| !grid.bounds.contains(reference, 0.0));

        if has_a_reference_to_probe
            && self
                .faulty
                .iter()
                .any(|region| region.contains(self.zero_reference.unwrap(), 0.0))
        {
            return Err(MeshRefusal::ReferenceInFaultyRegion);
        }

        for point in &grid.points {
            let Some(region) = self
                .faulty
                .iter()
                .find(|region| region.contains(*point, CORNERS_REACHED))
            else {
                continue;
            };

            let [x, y] = *point;

            let around = [
                [region.minimum[0], y],
                [x, region.minimum[1]],
                [x, region.maximum[1]],
                [region.maximum[0], y],
            ];
            let is_reachable = |place: &[f64; 2]| match asked.shape {
                MeshShape::Rectangular { .. } => grid.bounds.contains(*place, 0.000_001),
                MeshShape::Round { radius, .. } => place[0].hypot(place[1]) <= radius,
            };

            if !around.iter().any(is_reachable) {
                return Err(MeshRefusal::NoWayAroundFaultyRegion);
            }
        }

        Ok(Probed {
            points: grid.points,
            bounds,
            covered: grid.covered,
            shape: asked.shape,
            profile: asked.profile,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum MeshRefusal {
    PointsTooClose,
    MixedProbeCounts([u32; 2]),
    InvalidTableLength,
    ReferenceInFaultyRegion,
    NoWayAroundFaultyRegion,
}

#[derive(Clone, Debug)]
pub struct Probed {
    pub points: Vec<[f64; 2]>,
    pub bounds: Rect,
    pub covered: Rect,
    pub shape: MeshShape,
    pub profile: Option<String>,
}

struct Asked {
    shape: MeshShape,
    profile: Option<String>,
}

impl Asked {
    fn read(&mut self, params: &BTreeMap<&str, &str>) {
        match &mut self.shape {
            MeshShape::Rectangular { area, count } => {
                if let Some(minimum) = params.get("MESH_MIN") {
                    area.minimum = pair(minimum);
                }

                if let Some(maximum) = params.get("MESH_MAX") {
                    area.maximum = pair(maximum);
                }

                if let Some(counts) = params.get("PROBE_COUNT") {
                    *count = pair(counts);
                }
            }

            MeshShape::Round {
                origin,
                radius,
                count,
            } => {
                if let Some(text) = params.get("MESH_RADIUS") {
                    *radius = floored(text.parse().unwrap(), 10.0);
                }

                if let Some(text) = params.get("MESH_ORIGIN") {
                    *origin = pair(text);
                }

                if let Some(text) = params.get("ROUND_PROBE_COUNT") {
                    *count = text.parse().unwrap();
                }
            }
        }
    }
}

struct Grid {
    points: Vec<[f64; 2]>,
    bounds: Rect,
    covered: Rect,
}

impl MeshShape {
    fn floored(self) -> Self {
        match self {
            Self::Rectangular { .. } => self,
            Self::Round {
                origin,
                radius,
                count,
            } => Self::Round {
                origin,
                radius: floored(radius, 10.0),
                count,
            },
        }
    }

    fn adapted(self, outline: Rect, margin: f64) -> Self {
        let (area, counts) = match self {
            Self::Rectangular { area, count } => (area, count),
            Self::Round { radius, count, .. } => (Rect::new([-radius; 2], [radius; 2]), [count; 2]),
        };
        let minimum: [f64; 2] =
            std::array::from_fn(|axis| (outline.minimum[axis] - margin).max(area.minimum[axis]));
        let maximum: [f64; 2] =
            std::array::from_fn(|axis| (outline.maximum[axis] + margin).min(area.maximum[axis]));

        let wanted: [u32; 2] = std::array::from_fn(|axis| {
            let share = (maximum[axis] - minimum[axis]) / (area.maximum[axis] - area.minimum[axis]);

            whole((f64::from(counts[axis]) * share).ceil())
        });
        let fewest = if wanted[0].max(wanted[1]) > 6 && wanted[0].min(wanted[1]) < 4 {
            4
        } else {
            3
        };

        let count = wanted.map(|count| count.max(fewest));

        match self {
            Self::Rectangular { .. } => Self::Rectangular {
                area: Rect::new(minimum, maximum),
                count,
            },

            Self::Round { radius, .. } => {
                let size: [f64; 2] = std::array::from_fn(|axis| {
                    (maximum[axis] - minimum[axis]).max(f64::from(count[axis]))
                });
                let origin: [f64; 2] = std::array::from_fn(|axis| minimum[axis] + size[axis] / 2.0);

                let around = size[0].hypot(size[1]) / 2.0;
                let most = count[0].max(count[1]);

                if around + origin[0].hypot(origin[1]) < radius {
                    Self::Round {
                        origin,
                        radius: around,
                        count: most + 1 - most % 2,
                    }
                } else {
                    self
                }
            }
        }
    }

    fn grid(self) -> Result<Grid, MeshRefusal> {
        let (area, counts, middle) = match self {
            Self::Rectangular { area, count } => (area, count, [0.0; 2]),
            Self::Round {
                origin,
                radius,
                count,
            } => (Rect::new([-radius; 2], [radius; 2]), [count; 2], origin),
        };

        if counts[0].max(counts[1]) > 6 && counts[0].min(counts[1]) < 4 {
            return Err(MeshRefusal::MixedProbeCounts(counts));
        }

        let steps: [f64; 2] = std::array::from_fn(|axis| {
            floored(
                (area.maximum[axis] - area.minimum[axis]) / f64::from(counts[axis] - 1),
                100.0,
            )
        });

        if steps.iter().any(|step| *step < 1.0) {
            return Err(MeshRefusal::PointsTooClose);
        }

        let start = match self {
            Self::Rectangular { area, .. } => area.minimum,
            Self::Round { count, .. } => [-(f64::from(count / 2) * steps[0]); 2],
        };
        let place = |axis: usize, index: u32| start[axis] + f64::from(index) * steps[axis];

        let mut points = Vec::new();
        let mut y = start[1];

        for _ in 0..counts[1] {
            let row: Vec<[f64; 2]> = (0..counts[0])
                .map(|column| [place(0, column), y])
                .filter(|[x, y]| match self {
                    Self::Rectangular { .. } => true,
                    Self::Round { radius, .. } => (x * x + y * y).sqrt() <= radius,
                })
                .map(|point| [point[0] + middle[0], point[1] + middle[1]])
                .collect();

            if row.is_empty() {
                return Err(MeshRefusal::InvalidTableLength);
            }

            points.extend(row);
            y += steps[1];
        }

        let end = [place(0, counts[0] - 1), place(1, counts[1] - 1)];
        let moved = |point: [f64; 2]| [point[0] + middle[0], point[1] + middle[1]];

        Ok(Grid {
            points,
            bounds: match self {
                Self::Rectangular { area, .. } => {
                    Rect::new(area.minimum, [end[0], area.maximum[1]])
                }

                Self::Round { .. } => Rect::new(start, end),
            },
            covered: Rect::new(moved(start), moved(end)),
        })
    }
}

fn pair<T: std::str::FromStr<Err: std::fmt::Debug>>(text: &str) -> [T; 2] {
    let (first, second) = text.split_once(',').unwrap();

    [first.parse().unwrap(), second.parse().unwrap()]
}

fn floored(value: f64, parts: f64) -> f64 {
    (value * parts).floor() / parts
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole(value: f64) -> u32 {
    value as u32
}
