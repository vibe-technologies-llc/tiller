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
    fn the_heights_are_the_lowest_and_the_highest_point_probed() {
        let mesh = BedMesh {
            probed_matrix: vec![vec![-0.12, 0.03], vec![0.07, 0.0]],
            ..BedMesh::default()
        };

        assert_eq!(mesh.heights(), Some((-0.12, 0.07)));
    }
}
