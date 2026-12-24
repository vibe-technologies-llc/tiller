use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Bounds {
    pub minimum: [f64; 2],
    pub maximum: [f64; 2],
}

impl Bounds {
    pub fn around(points: impl IntoIterator<Item = [f64; 2]>) -> Option<Self> {
        points
            .into_iter()
            .fold(None, |bounds: Option<Self>, point| {
                Some(
                    bounds.map_or_else(|| Self::of_one(point), |bounds| bounds.stretched_to(point)),
                )
            })
    }

    pub(crate) fn of_one(point: [f64; 2]) -> Self {
        Self {
            minimum: point,
            maximum: point,
        }
    }

    pub(crate) fn stretched_to(self, [x, y]: [f64; 2]) -> Self {
        Self {
            minimum: [self.minimum[0].min(x), self.minimum[1].min(y)],
            maximum: [self.maximum[0].max(x), self.maximum[1].max(y)],
        }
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
