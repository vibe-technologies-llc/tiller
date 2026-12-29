use tiller_protocol::objects::Place;

const OF_THE_PROBE: &str = "// probe: at ";
const OF_THE_NOZZLE: &str = "// probe at ";
const SKIPPED: &str = "SKIPPED";
const SAME_PLACE: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Contact {
    Probe(Place),
    Nozzle(Place),
}

impl Contact {
    pub fn told_in(line: &str) -> Option<Self> {
        if line.contains(SKIPPED) {
            return None;
        }

        let (told, rest): (fn(Place) -> Self, _) = match line.strip_prefix(OF_THE_PROBE) {
            Some(rest) => (Self::Probe, rest),
            None => (Self::Nozzle, line.strip_prefix(OF_THE_NOZZLE)?),
        };
        let mut coordinates = rest.split_whitespace().next()?.split(',');

        let x = coordinates.next()?.parse::<f64>().ok()?;
        let y = coordinates.next()?.parse::<f64>().ok()?;
        let z = coordinates.next().map(|z| z.parse::<f64>().ok());

        if coordinates.next().is_some()
            || matches!(z, Some(None))
            || matches!(z, Some(Some(value)) if !value.is_finite())
        {
            return None;
        }

        let place = [x, y];

        place
            .iter()
            .all(|value: &f64| value.is_finite())
            .then(|| told(place))
    }

    pub fn as_told(self) -> Place {
        match self {
            Self::Probe(place) | Self::Nozzle(place) => place,
        }
    }

    pub fn on_the_bed(self, probe_offset: Place) -> Place {
        match self {
            Self::Probe(place) => place,
            Self::Nozzle(place) => moved(place, probe_offset),
        }
    }
}

pub fn moved(place: Place, by: Place) -> Place {
    [place[0] + by[0], place[1] + by[1]]
}

pub fn is_the_same_place(one: Place, other: Place) -> bool {
    (one[0] - other[0]).abs() <= SAME_PLACE && (one[1] - other[1]).abs() <= SAME_PLACE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_read_out_of_what_klipper_says_of_a_probing_new_and_old() {
        let told = [
            "// probe: at 15.000,-20.500 bed will contact at z=0.101000",
            "// probe at 66.000,15.000 is z=0.100000",
            "// probe at 66.000,15.000,2.000 is z=0.100000 ",
            "// probe at 66.000,15.000,2.000 is z=0.100000  - SKIPPED - result not added",
            "// probe: open",
            "// probe: at nan,1.0 bed will contact at z=0.1",
            "// Result: at 15.000,20.000 estimate contact at z=0.1",
        ]
        .map(Contact::told_in);

        assert_eq!(
            told,
            [
                Some(Contact::Probe([15.0, -20.5])),
                Some(Contact::Nozzle([66.0, 15.0])),
                Some(Contact::Nozzle([66.0, 15.0])),
                None,
                None,
                None,
                None
            ]
        );
    }

    #[test]
    fn an_older_klipper_tells_where_the_nozzle_was_and_the_probe_was_beside_it() {
        let offset = [-25.0, 10.0];

        assert_eq!(
            Contact::Nozzle([66.0, 15.0]).on_the_bed(offset),
            [41.0, 25.0]
        );
        assert_eq!(
            Contact::Probe([66.0, 15.0]).on_the_bed(offset),
            [66.0, 15.0]
        );
    }
}
