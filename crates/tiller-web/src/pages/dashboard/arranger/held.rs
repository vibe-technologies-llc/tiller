use tiller_client::DashboardCard;

const MEANT_AS_A_DRAG: f64 = 5.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub card: DashboardCard,
    pub pointer: i32,
    pub at: (f64, f64),
    grabbed_at: (f64, f64),
    scrolled_when_grabbed: f64,
    scrolled: f64,
    is_meant: bool,
}

impl Held {
    pub fn begun(card: DashboardCard, pointer: i32, at: (f64, f64), scrolled: f64) -> Self {
        Self {
            card,
            pointer,
            at,
            grabbed_at: at,
            scrolled_when_grabbed: scrolled,
            scrolled,
            is_meant: false,
        }
    }

    pub fn moved_to(&mut self, at: (f64, f64), scrolled: f64) {
        self.at = at;
        self.scrolled = scrolled;

        let (aside, down) = self.moved_by();

        self.is_meant |= aside.hypot(down) >= MEANT_AS_A_DRAG;
    }

    pub fn moved_by(&self) -> (f64, f64) {
        (
            self.at.0 - self.grabbed_at.0,
            self.at.1 - self.grabbed_at.1 + self.scrolled - self.scrolled_when_grabbed,
        )
    }

    pub fn is_meant(&self) -> bool {
        self.is_meant
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_follows_the_pointer_also_while_the_page_is_pulled_along() {
        let mut held = Held::begun(DashboardCard::Lights, 1, (10.0, 100.0), 40.0);

        held.moved_to((12.0, 101.0), 40.0);

        assert!(!held.is_meant());

        held.moved_to((12.0, 101.0), 90.0);

        assert!(held.is_meant());
        assert_eq!(held.moved_by(), (2.0, 51.0));
    }
}
