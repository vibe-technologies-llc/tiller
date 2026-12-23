const FILAMENT_THAT_MAKES_A_LAYER: f64 = 5.0;
const ABOVE_THE_FIRST: f64 = 0.05;
pub const SECOND_LAYER: u32 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub layer: Option<u32>,
    pub height: f64,
    pub filament: f64,
}

#[derive(Debug, Default)]
pub struct FirstLayer {
    filament: Option<f64>,
    is_under_way: bool,
    above: f64,
}

impl FirstLayer {
    pub fn is_done(&mut self, now: Motion, first_layer_height: Option<f64>) -> bool {
        if now.layer.is_some_and(|layer| layer >= SECOND_LAYER) {
            return true;
        }

        let extruded = self
            .filament
            .replace(now.filament)
            .map_or(0.0, |before| now.filament - before);

        let Some(height) = first_layer_height.filter(|_| extruded > 0.0) else {
            return false;
        };

        if now.height <= height + ABOVE_THE_FIRST {
            self.is_under_way = true;
            self.above = 0.0;
        } else if self.is_under_way {
            self.above += extruded;
        }

        self.above >= FILAMENT_THAT_MAKES_A_LAYER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_done_after(path: &[(f64, f64)], first_layer_height: Option<f64>) -> bool {
        let mut first_layer = FirstLayer::default();

        path.iter().any(|&(height, filament)| {
            let motion = Motion {
                layer: None,
                height,
                filament,
            };

            first_layer.is_done(motion, first_layer_height)
        })
    }

    #[test]
    fn a_slicer_that_counts_layers_is_believed() {
        let at = |layer| Motion {
            layer: Some(layer),
            ..Motion::default()
        };

        assert!(!FirstLayer::default().is_done(at(1), Some(0.2)));
        assert!(FirstLayer::default().is_done(at(2), None));
    }

    #[test]
    fn otherwise_it_is_done_once_plastic_is_laid_above_it() {
        let purged_higher_up = [(0.3, 0.0), (0.3, 30.0), (0.2, 31.0), (0.2, 80.0)];
        let lifted_on_the_way = [(0.2, 0.0), (0.2, 50.0), (0.6, 50.0), (0.2, 90.0)];
        let into_the_second = [(0.2, 0.0), (0.2, 50.0), (0.4, 52.0), (0.4, 56.0)];

        assert!(!is_done_after(&purged_higher_up, Some(0.2)));
        assert!(!is_done_after(&lifted_on_the_way, Some(0.2)));
        assert!(is_done_after(&into_the_second, Some(0.2)));
        assert!(!is_done_after(&into_the_second, None));
    }
}
