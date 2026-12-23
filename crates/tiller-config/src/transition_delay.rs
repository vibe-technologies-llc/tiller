use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::ConfigError;

const AT_ONCE: Duration = Duration::from_millis(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "f64", into = "f64")]
pub struct TransitionDelay(Duration);

impl TransitionDelay {
    pub fn get(self) -> Duration {
        self.0
    }
}

impl Default for TransitionDelay {
    fn default() -> Self {
        Self(AT_ONCE)
    }
}

impl TryFrom<f64> for TransitionDelay {
    type Error = ConfigError;

    fn try_from(seconds: f64) -> Result<Self, Self::Error> {
        Duration::try_from_secs_f64(seconds)
            .ok()
            .filter(|delay| !delay.is_zero())
            .map(Self)
            .ok_or(ConfigError::TransitionDelay { seconds })
    }
}

impl From<TransitionDelay> for f64 {
    fn from(delay: TransitionDelay) -> Self {
        delay.0.as_secs_f64()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_delay_is_a_time_above_zero() {
        assert_eq!(
            TransitionDelay::try_from(2.5).unwrap().get(),
            Duration::from_millis(2500)
        );

        for refused in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e300] {
            assert!(TransitionDelay::try_from(refused).is_err(), "{refused}");
        }
    }
}
