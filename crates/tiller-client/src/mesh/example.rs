use tiller_protocol::objects::{BedMesh, BedMeshSettings};

use super::BedShape;

const RADIUS: f64 = 100.0;

impl BedShape {
    pub fn examples() -> Vec<(&'static str, Self)> {
        let low_corner = [
            [-0.31, -0.12, -0.02, 0.01, 0.02],
            [-0.14, -0.05, 0.0, 0.02, 0.03],
            [-0.03, 0.0, 0.01, 0.02, 0.04],
            [0.0, 0.01, 0.02, 0.04, 0.06],
            [0.01, 0.02, 0.03, 0.05, 0.08],
        ];
        let flat = [
            [0.01, 0.0, -0.01, 0.02],
            [0.0, 0.01, 0.0, 0.01],
            [-0.02, 0.0, 0.01, 0.0],
        ];
        let bowl = [
            [0.4, 0.3, 0.26, 0.3, 0.4],
            [0.3, 0.12, 0.06, 0.12, 0.3],
            [0.26, 0.06, 0.0, 0.06, 0.26],
            [0.3, 0.12, 0.06, 0.12, 0.3],
            [0.4, 0.3, 0.26, 0.3, 0.4],
        ];

        let square = BedMeshSettings::default();
        let round = BedMeshSettings {
            mesh_radius: Some(RADIUS),
            ..BedMeshSettings::default()
        };

        [
            ("A low corner", rows(&low_corner), &square),
            ("A flat bed", rows(&flat), &square),
            ("A round bed", rows(&bowl), &round),
        ]
        .into_iter()
        .filter_map(|(name, probed_matrix, settings)| {
            let mesh = BedMesh {
                profile_name: "default".to_owned(),
                mesh_min: [-RADIUS, -RADIUS],
                mesh_max: [RADIUS, RADIUS],
                probed_matrix,
                ..BedMesh::default()
            };

            Some((name, Self::read(&mesh, settings)?))
        })
        .collect()
    }
}

fn rows<const COLUMNS: usize>(points: &[[f64; COLUMNS]]) -> Vec<Vec<f64>> {
    points.iter().map(|row| row.to_vec()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_example_can_be_shown() {
        let names = BedShape::examples()
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>();

        assert_eq!(names, ["A low corner", "A flat bed", "A round bed"]);
    }
}
