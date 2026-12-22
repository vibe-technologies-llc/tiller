use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Bounds {
    pub minimum: [f64; 2],
    pub maximum: [f64; 2],
}

impl Bounds {
    pub fn around(points: impl IntoIterator<Item = [f64; 2]>) -> Option<Self> {
        points.into_iter().fold(None, |bounds, point| {
            Some(bounds.map_or(
                Self {
                    minimum: point,
                    maximum: point,
                },
                |bounds: Self| Self {
                    minimum: [
                        bounds.minimum[0].min(point[0]),
                        bounds.minimum[1].min(point[1]),
                    ],
                    maximum: [
                        bounds.maximum[0].max(point[0]),
                        bounds.maximum[1].max(point[1]),
                    ],
                },
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_hold_every_point_and_nothing_has_none() {
        let points = [[10.0, 5.0], [-2.0, 8.0], [4.0, 1.0]];

        assert_eq!(
            Bounds::around(points),
            Some(Bounds {
                minimum: [-2.0, 1.0],
                maximum: [10.0, 8.0],
            })
        );
        assert_eq!(Bounds::around([]), None);
    }
}
