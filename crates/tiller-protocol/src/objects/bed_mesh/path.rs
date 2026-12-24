use super::BedMeshSettings;

pub type Place = [f64; 2];

const HAIR: f64 = 1e-5;
const FEWEST_ON_AN_AXIS: u32 = 2;
const MOST_ON_AN_AXIS: u32 = 1000;

struct Grid {
    first: Place,
    last: Place,
    step: Place,
    count: [u32; 2],
    round: Option<Round>,
}

struct Round {
    radius: f64,
    origin: Place,
}

struct Region {
    lowest: Place,
    highest: Place,
}

impl BedMeshSettings {
    pub fn path(&self) -> Vec<Place> {
        let (Some(area), Some(grid)) = (self.probed_area(), self.grid()) else {
            return Vec::new();
        };

        let faulty: Vec<_> = self.faulty_regions().collect();
        let reference = self
            .zero_reference_position
            .filter(|reference| !area.holds(*reference, 0.0));

        grid.places()
            .flat_map(|(row, place)| {
                faulty
                    .iter()
                    .find(|region| region.holds(place, HAIR))
                    .map_or_else(
                        || vec![place],
                        |region| {
                            region
                                .ways_around(place, row)
                                .into_iter()
                                .filter(|place| grid.reaches(*place))
                                .collect()
                        },
                    )
            })
            .chain(reference)
            .collect()
    }

    fn probed_area(&self) -> Option<Region> {
        if let Some(radius) = self.radius() {
            return Some(Region {
                lowest: [-radius; 2],
                highest: [radius; 2],
            });
        }

        Some(Region {
            lowest: self.mesh_min?,
            highest: self.mesh_max?,
        })
    }

    fn radius(&self) -> Option<f64> {
        self.mesh_radius
            .map(|radius| (radius * 10.0).floor() / 10.0)
    }

    fn grid(&self) -> Option<Grid> {
        let area = self.probed_area()?;
        let count = self.counts();

        if count
            .iter()
            .any(|count| !(FEWEST_ON_AN_AXIS..=MOST_ON_AN_AXIS).contains(count))
        {
            return None;
        }

        let step: Place = std::array::from_fn(|axis| {
            let exact = (area.highest[axis] - area.lowest[axis]) / f64::from(count[axis] - 1);

            (exact * 100.0).floor() / 100.0
        });

        let Some(radius) = self.radius() else {
            return Some(Grid {
                first: area.lowest,
                last: [
                    area.lowest[0] + step[0] * f64::from(count[0] - 1),
                    area.highest[1],
                ],
                step,
                count,
                round: None,
            });
        };

        let reach = f64::from(count[0] / 2) * step[0];

        Some(Grid {
            first: [-reach; 2],
            last: [reach; 2],
            step,
            count,
            round: Some(Round {
                radius,
                origin: self.mesh_origin.unwrap_or_default(),
            }),
        })
    }

    fn faulty_regions(&self) -> impl Iterator<Item = Region> {
        let corner = |number: u32, side: &str| -> Option<Place> {
            let corner = self.others.get(&format!("faulty_region_{number}_{side}"))?;

            serde_json::from_value(corner.clone()).ok()
        };

        (1..).map_while(move |number| {
            let (one, other) = (corner(number, "min")?, corner(number, "max")?);

            Some(Region {
                lowest: std::array::from_fn(|axis| one[axis].min(other[axis])),
                highest: std::array::from_fn(|axis| one[axis].max(other[axis])),
            })
        })
    }
}

impl Grid {
    fn places(&self) -> impl Iterator<Item = (u32, Place)> {
        let [across, along] = self.count;
        let added_up_as_klipper_does =
            std::iter::successors(Some(self.first[1]), |y| Some(y + self.step[1]));

        (0..along)
            .zip(added_up_as_klipper_does)
            .flat_map(move |(row, y)| {
                (0..across).map(move |column| {
                    let way = f64::from(column) * self.step[0];
                    let x = if row.is_multiple_of(2) {
                        self.first[0] + way
                    } else {
                        self.last[0] - way
                    };

                    (row, [x, y])
                })
            })
            .filter_map(|(row, [x, y])| match &self.round {
                Some(round) if x.hypot(y) > round.radius => None,
                Some(round) => Some((row, [round.origin[0] + x, round.origin[1] + y])),
                None => Some((row, [x, y])),
            })
    }

    fn reaches(&self, place: Place) -> bool {
        match &self.round {
            Some(round) => place[0].hypot(place[1]) <= round.radius,

            None => Region {
                lowest: self.first,
                highest: self.last,
            }
            .holds(place, HAIR),
        }
    }
}

impl Region {
    fn holds(&self, place: Place, tolerance: f64) -> bool {
        (0..2).all(|axis| {
            (self.lowest[axis] - tolerance..=self.highest[axis] + tolerance).contains(&place[axis])
        })
    }

    fn ways_around(&self, [x, y]: Place, row: u32) -> [Place; 4] {
        let (left, right) = ([self.lowest[0], y], [self.highest[0], y]);
        let (front, back) = ([x, self.lowest[1]], [x, self.highest[1]]);

        if row.is_multiple_of(2) {
            [left, front, back, right]
        } else {
            [right, front, back, left]
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn path(settings: Value) -> Vec<Place> {
        serde_json::from_value::<BedMeshSettings>(settings)
            .unwrap()
            .path()
    }

    #[test]
    fn the_head_goes_there_and_back_row_by_row() {
        let path = path(json!({
            "mesh_min": [10.0, 20.0],
            "mesh_max": [110.0, 220.0],
            "probe_count": [3, 3]
        }));

        assert_eq!(
            path,
            [
                [10.0, 20.0],
                [60.0, 20.0],
                [110.0, 20.0],
                [110.0, 120.0],
                [60.0, 120.0],
                [10.0, 120.0],
                [10.0, 220.0],
                [60.0, 220.0],
                [110.0, 220.0]
            ]
        );
    }

    #[test]
    fn a_round_bed_is_probed_only_where_it_is() {
        let path = path(json!({
            "mesh_radius": 80.06,
            "mesh_origin": [5.0, 0.0],
            "round_probe_count": 5
        }));

        assert_eq!(path.len(), 13);
        assert_eq!(
            path[..4],
            [[5.0, -80.0], [45.0, -40.0], [5.0, -40.0], [-35.0, -40.0]]
        );
    }

    #[test]
    fn klipper_probes_around_a_faulty_region_and_its_zero_outside_the_mesh() {
        let settings = json!({
            "mesh_min": [10.0, 20.0],
            "mesh_max": [110.0, 220.0],
            "probe_count": [3, 3],
            "zero_reference_position": [5.0, 5.0],
            "faulty_region_1_min": [50.0, 130.0],
            "faulty_region_1_max": [70.0, 110.0]
        });

        let path = path(settings.clone());
        let settings: BedMeshSettings = serde_json::from_value(settings).unwrap();

        assert_eq!(
            path[4..8],
            [[70.0, 120.0], [60.0, 110.0], [60.0, 130.0], [50.0, 120.0]]
        );
        assert_eq!(path.len(), 13);
        assert_eq!(path[12], [5.0, 5.0]);
        assert_eq!(settings.point_count(), 13);
    }

    #[test]
    fn a_zero_within_the_mesh_costs_no_point_of_its_own() {
        let path = path(json!({
            "mesh_min": [10.0, 20.0],
            "mesh_max": [110.0, 220.0],
            "probe_count": [3, 3],
            "zero_reference_position": [60.0, 120.0]
        }));

        assert_eq!(path.len(), 9);
    }

    #[test]
    fn settings_that_say_too_little_have_no_path() {
        assert_eq!(path(json!({"probe_count": [3, 3]})), Vec::<Place>::new());
        assert_eq!(
            path(json!({"mesh_min": [0.0, 0.0], "mesh_max": [9.0, 9.0], "probe_count": [1]})),
            Vec::<Place>::new()
        );
        assert_eq!(
            path(json!({
                "mesh_min": [0.0, 0.0],
                "mesh_max": [9.0, 9.0],
                "probe_count": [u32::MAX]
            })),
            Vec::<Place>::new()
        );
    }
}
