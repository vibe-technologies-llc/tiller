use std::collections::VecDeque;

const STREAMS_A_HOST: usize = 2;
const STILLS_A_HOST: usize = 1;

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Berth {
    pub host: String,
    pub holder: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Berths {
    streams: Vec<Berth>,
    stills: VecDeque<Berth>,
}

impl Berths {
    pub fn wants_a_stream(&mut self, berth: Berth) {
        if !self.streams.contains(&berth) {
            self.streams.push(berth);
        }
    }

    pub fn wants_a_still(&mut self, berth: Berth) {
        if !self.stills.contains(&berth) {
            self.stills.push_back(berth);
        }
    }

    pub fn may_stream(&self, berth: &Berth) -> bool {
        is_among_the_first(self.streams.iter(), berth, STREAMS_A_HOST)
    }

    pub fn may_ask_for_a_still(&self, berth: &Berth) -> bool {
        is_among_the_first(self.stills.iter(), berth, STILLS_A_HOST)
    }

    pub fn has_its_still(&mut self, holder: u64) {
        self.stills.retain(|berth| berth.holder != holder);
    }

    pub fn leave(&mut self, holder: u64) {
        self.streams.retain(|berth| berth.holder != holder);
        self.has_its_still(holder);
    }
}

fn is_among_the_first<'a>(
    berths: impl Iterator<Item = &'a Berth>,
    wanted: &Berth,
    most: usize,
) -> bool {
    berths
        .filter(|berth| berth.host == wanted.host)
        .take(most)
        .any(|berth| berth == wanted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn berth(host: &str, holder: u64) -> Berth {
        Berth {
            host: host.to_owned(),
            holder,
        }
    }

    #[test]
    fn two_streams_a_host_are_open_and_the_next_one_moves_up() {
        let mut berths = Berths::default();
        let ours: Vec<_> = (0..3).map(|holder| berth("", holder)).collect();
        let elsewhere = berth("camera.lan", 9);

        for wanted in ours.iter().chain([&elsewhere]) {
            berths.wants_a_stream(wanted.clone());
        }

        assert!(berths.may_stream(&ours[0]) && berths.may_stream(&ours[1]));
        assert!(!berths.may_stream(&ours[2]));
        assert!(berths.may_stream(&elsewhere));

        berths.leave(0);

        assert!(berths.may_stream(&ours[2]));
        assert!(!berths.may_stream(&ours[0]));
    }

    #[test]
    fn stills_take_turns_so_that_only_one_a_host_is_asked_for() {
        let mut berths = Berths::default();
        let (one, other) = (berth("", 1), berth("", 2));

        berths.wants_a_still(one.clone());
        berths.wants_a_still(other.clone());

        assert!(berths.may_ask_for_a_still(&one));
        assert!(!berths.may_ask_for_a_still(&other));

        berths.has_its_still(1);
        berths.wants_a_still(one.clone());

        assert!(berths.may_ask_for_a_still(&other));
        assert!(!berths.may_ask_for_a_still(&one));
    }
}
