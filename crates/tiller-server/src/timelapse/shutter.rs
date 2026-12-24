use std::time::Duration;

use tiller_protocol::calls::timelapse::{TimelapseMode, TimelapseSettings};
use tokio::time::Instant;

const BEFORE_THE_FIRST_LAYER: u32 = 0;

#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub layer: Option<u32>,
    pub is_printing: bool,
    pub now: Instant,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Clock {
    #[default]
    AsSet,
    Every(Duration),
    Stopped,
}

#[derive(Debug, Default)]
pub struct Shutter {
    layer: Option<u32>,
    is_called_by_macro: bool,
    clock: Clock,
    next: Option<Instant>,
}

impl Shutter {
    pub fn of_a_print_that_begins() -> Self {
        Self {
            layer: Some(BEFORE_THE_FIRST_LAYER),
            ..Self::default()
        }
    }

    pub fn of_a_print_under_way(is_called_by_macro: bool) -> Self {
        Self {
            is_called_by_macro,
            ..Self::default()
        }
    }

    pub fn is_due(&mut self, settings: &TimelapseSettings, moment: Moment) -> bool {
        let is_a_new_layer = self.is_a_new_layer(moment.layer);
        let ticks = self.ticks(settings, moment);

        let goes_by_layers = settings.enabled
            && settings.mode == TimelapseMode::LayerMacro
            && !matches!(self.clock, Clock::Every(_));

        ticks || (is_a_new_layer && goes_by_layers && !self.is_called_by_macro)
    }

    pub fn is_called(&mut self, settings: &TimelapseSettings, by_the_clock: bool) -> bool {
        let counts = by_the_clock
            || (settings.mode == TimelapseMode::LayerMacro
                && !matches!(self.clock, Clock::Every(_)));

        self.is_called_by_macro |= !by_the_clock;

        settings.enabled && counts
    }

    pub fn is_called_by_macro(&self) -> bool {
        self.is_called_by_macro
    }

    pub fn start_the_clock(&mut self, every: Duration) {
        self.clock = Clock::Every(every);
        self.next = None;
    }

    pub fn stop_the_clock(&mut self) {
        self.clock = Clock::Stopped;
    }

    pub fn next_tick(&self) -> Option<Instant> {
        self.next
    }

    fn is_a_new_layer(&mut self, layer: Option<u32>) -> bool {
        let Some(layer) = layer else {
            return false;
        };
        let before = self.layer.replace(layer);

        layer != BEFORE_THE_FIRST_LAYER && before.is_some_and(|before| before != layer)
    }

    fn ticks(&mut self, settings: &TimelapseSettings, moment: Moment) -> bool {
        let every = match self.clock {
            Clock::AsSet => (settings.mode == TimelapseMode::Hyperlapse)
                .then(|| Duration::from_secs(settings.hyperlapse_cycle.into())),
            Clock::Every(every) => Some(every),
            Clock::Stopped => None,
        };

        let Some(every) = every.filter(|_| settings.enabled && moment.is_printing) else {
            self.next = None;

            return false;
        };

        let is_soon_enough = self
            .next
            .is_some_and(|next| moment.now < next && next <= moment.now + every);

        if is_soon_enough {
            return false;
        }

        self.next = Some(moment.now + every);

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by_layers() -> TimelapseSettings {
        TimelapseSettings {
            enabled: true,
            ..TimelapseSettings::default()
        }
    }

    fn by_the_clock() -> TimelapseSettings {
        TimelapseSettings {
            mode: TimelapseMode::Hyperlapse,
            hyperlapse_cycle: 10,
            ..by_layers()
        }
    }

    fn at(layer: Option<u32>) -> Moment {
        Moment {
            layer,
            is_printing: true,
            now: Instant::now(),
        }
    }

    #[test]
    fn every_layer_has_one_frame_and_what_comes_before_them_none() {
        let mut shutter = Shutter::of_a_print_that_begins();
        let settings = by_layers();

        let taken = [
            None,
            Some(0),
            Some(1),
            Some(1),
            Some(2),
            None,
            Some(4),
            Some(0),
        ]
        .map(|layer| shutter.is_due(&settings, at(layer)));

        assert_eq!(taken, [false, false, true, false, true, false, true, false]);
    }

    #[test]
    fn a_layer_met_in_the_middle_was_seen_by_whoever_ran_before() {
        let mut shutter = Shutter::of_a_print_under_way(false);
        let settings = by_layers();

        assert!(!shutter.is_due(&settings, at(Some(57))));
        assert!(shutter.is_due(&settings, at(Some(58))));
    }

    #[test]
    fn once_the_macro_calls_the_layers_are_left_to_it() {
        let mut shutter = Shutter::of_a_print_that_begins();
        let settings = by_layers();

        assert!(shutter.is_called(&settings, false));
        assert!(!shutter.is_due(&settings, at(Some(1))));
        assert!(!shutter.is_called(&by_the_clock(), false));
        assert!(!shutter.is_called(&TimelapseSettings::default(), false));
        assert!(!Shutter::of_a_print_under_way(true).is_due(&settings, at(Some(9))));
    }

    #[test]
    fn the_clock_ticks_while_the_print_goes_on_and_catches_nothing_up() {
        let mut shutter = Shutter::of_a_print_that_begins();
        let settings = by_the_clock();
        let start = Instant::now();

        let mut is_due = |seconds: u64, is_printing| {
            shutter.is_due(
                &settings,
                Moment {
                    layer: None,
                    is_printing,
                    now: start + Duration::from_secs(seconds),
                },
            )
        };

        assert!(is_due(0, true));
        assert!(!is_due(9, true));
        assert!(is_due(10, true));
        assert!(!is_due(15, false));
        assert!(!is_due(40, false));
        assert!(is_due(60, true));
        assert!(!is_due(61, true));
        assert!(is_due(200, true));
        assert!(!is_due(201, true));
    }

    #[test]
    fn a_macro_starts_and_stops_the_clock_for_its_print() {
        let mut shutter = Shutter::of_a_print_that_begins();
        let settings = by_layers();

        shutter.start_the_clock(Duration::from_secs(5));

        assert!(shutter.is_due(&settings, at(Some(1))));
        assert!(!shutter.is_due(&settings, at(Some(2))));
        assert!(shutter.next_tick().is_some());

        shutter.stop_the_clock();

        assert!(shutter.is_due(&settings, at(Some(3))));
        assert!(shutter.next_tick().is_none());
        assert!(!shutter.is_due(&by_the_clock(), at(Some(3))));
    }

    #[test]
    fn nothing_is_taken_unless_it_is_turned_on() {
        let mut shutter = Shutter::of_a_print_that_begins();
        let mut settings = by_the_clock();

        settings.enabled = false;

        assert!(!shutter.is_due(&settings, at(Some(1))));
        assert!(!shutter.is_due(&TimelapseSettings::default(), at(Some(2))));
    }
}
