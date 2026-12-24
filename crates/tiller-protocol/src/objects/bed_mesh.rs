use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub type HeightGrid = Vec<Vec<f64>>;

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct BedMesh {
    pub profile_name: String,
    pub mesh_min: [f64; 2],
    pub mesh_max: [f64; 2],
    pub probed_matrix: HeightGrid,
    pub mesh_matrix: HeightGrid,
    pub profiles: BTreeMap<String, BedMeshProfile>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct BedMeshProfile {
    pub points: HeightGrid,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct BedMeshSettings {
    pub mesh_min: Option<[f64; 2]>,
    pub mesh_max: Option<[f64; 2]>,
    pub mesh_radius: Option<f64>,
    pub mesh_origin: Option<[f64; 2]>,
    pub probe_count: Vec<u32>,
    pub round_probe_count: Option<u32>,
}

impl BedMeshSettings {
    const USUAL_COUNT: u32 = 3;
    const USUAL_COUNT_OF_A_ROUND_BED: u32 = 5;

    pub fn area(&self) -> Option<[[f64; 2]; 2]> {
        if let Some(radius) = self.mesh_radius {
            let origin = self.mesh_origin.unwrap_or_default();

            return Some([
                origin.map(|middle| middle - radius),
                origin.map(|middle| middle + radius),
            ]);
        }

        Some([self.mesh_min?, self.mesh_max?])
    }

    pub fn point_count(&self) -> usize {
        if self.mesh_radius.is_some() {
            return self.points_on_a_round_bed();
        }

        let [across, along] = match self.probe_count[..] {
            [] => [Self::USUAL_COUNT; 2],
            [both] => [both; 2],
            [across, along, ..] => [across, along],
        };

        across.saturating_mul(along) as usize
    }

    fn points_on_a_round_bed(&self) -> usize {
        let count = self
            .round_probe_count
            .unwrap_or(Self::USUAL_COUNT_OF_A_ROUND_BED);
        let half = i64::from(count / 2);
        let is_on_it = |across: i64, along: i64| across * across + along * along <= half * half;

        (-half..=half)
            .flat_map(|along| (-half..=half).map(move |across| (across, along)))
            .filter(|(across, along)| is_on_it(*across, *along))
            .count()
    }
}

impl BedMesh {
    pub fn is_loaded(&self) -> bool {
        self.probed_matrix.iter().any(|row| !row.is_empty())
    }

    pub fn heights(&self) -> Option<(f64, f64)> {
        self.probed_matrix
            .iter()
            .flatten()
            .copied()
            .fold(None, |range, height| {
                let (lowest, highest) = range.unwrap_or((height, height));

                Some((lowest.min(height), highest.max(height)))
            })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_printer_that_was_never_probed_has_no_mesh() {
        let mesh: BedMesh = serde_json::from_value(json!({
            "profile_name": "",
            "mesh_min": [0.0, 0.0],
            "mesh_max": [0.0, 0.0],
            "probed_matrix": [[]],
            "mesh_matrix": [[]],
            "profiles": {"default": {"points": [[0.1]], "mesh_params": {"min_x": 24}}}
        }))
        .unwrap();

        assert!(!mesh.is_loaded());
        assert_eq!(mesh.heights(), None);
        assert!(mesh.profiles.contains_key("default"));
    }

    #[test]
    fn the_points_to_probe_are_counted_as_klipper_lays_them_out() {
        let settings = |value| serde_json::from_value::<BedMeshSettings>(value).unwrap();

        let rectangular = settings(json!({
            "mesh_min": [10.0, 20.0],
            "mesh_max": [200.0, 210.0],
            "probe_count": [5, 7],
            "algorithm": "bicubic"
        }));
        let square = settings(json!({"probe_count": [4]}));
        let round = settings(json!({"mesh_radius": 80.0, "round_probe_count": 5}));

        assert_eq!(rectangular.point_count(), 35);
        assert_eq!(rectangular.area(), Some([[10.0, 20.0], [200.0, 210.0]]));
        assert_eq!(square.point_count(), 16);
        assert_eq!(square.area(), None);
        assert_eq!(settings(json!({})).point_count(), 9);
        assert_eq!(round.point_count(), 13);
        assert_eq!(round.area(), Some([[-80.0, -80.0], [80.0, 80.0]]));
    }

    #[test]
    fn the_heights_are_the_lowest_and_the_highest_point_probed() {
        let mesh = BedMesh {
            probed_matrix: vec![vec![-0.12, 0.03], vec![0.07, 0.0]],
            ..BedMesh::default()
        };

        assert_eq!(mesh.heights(), Some((-0.12, 0.07)));
    }
}
