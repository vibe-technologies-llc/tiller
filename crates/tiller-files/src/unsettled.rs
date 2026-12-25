use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use crate::known::rename_below;

pub const USUAL_QUIET: Duration = Duration::from_millis(250);
const LONGEST_BURST: Duration = Duration::from_secs(2);
const LONGEST_SILENCE_OF_A_WRITER: Duration = Duration::from_mins(1);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Touch {
    pub written_at: Option<Instant>,
    pub has_arrived: bool,
}

impl Touch {
    fn is_being_written(&self, now: Instant) -> bool {
        self.written_at
            .is_some_and(|written| now < written + LONGEST_SILENCE_OF_A_WRITER)
    }
}

#[derive(Debug, Default)]
pub struct Unsettled {
    touched: BTreeMap<PathBuf, Touch>,
    burst: Option<(Instant, Instant)>,
}

impl Unsettled {
    pub fn len(&self) -> usize {
        self.touched.len()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn wait_for_quiet(&mut self, now: Instant) {
        self.burst = Some(self.burst.map_or((now, now), |(first, _)| (first, now)));
    }

    pub fn touch(&mut self, path: PathBuf, now: Instant) {
        self.touched.entry(path).or_default().written_at = None;
        self.wait_for_quiet(now);
    }

    pub fn look_at(&mut self, path: PathBuf, now: Instant) {
        self.touched.entry(path).or_default();
        self.wait_for_quiet(now);
    }

    pub fn arrive(&mut self, path: PathBuf, is_being_written: bool, now: Instant) {
        let touch = Touch {
            written_at: is_being_written.then_some(now),
            has_arrived: true,
        };

        self.touched.insert(path, touch);
        self.wait_for_quiet(now);
    }

    pub fn leave(&mut self, path: PathBuf, now: Instant) -> bool {
        let was_being_written = self
            .touched
            .insert(path, Touch::default())
            .is_some_and(|touch| touch.is_being_written(now));

        self.wait_for_quiet(now);

        was_being_written
    }

    pub fn write(&mut self, path: PathBuf, now: Instant) {
        self.touched.entry(path).or_default().written_at = Some(now);
    }

    pub fn rename_below(&mut self, from: &Path, to: &Path) {
        rename_below(&mut self.touched, from, to);
    }

    pub fn due(&self, quiet: Duration) -> Option<Instant> {
        let after_the_burst = self
            .burst
            .map(|(first, last)| (last + quiet).min(first + LONGEST_BURST));
        let after_a_writer = self
            .touched
            .values()
            .filter_map(|touch| touch.written_at)
            .min()
            .map(|written| written + LONGEST_SILENCE_OF_A_WRITER);

        after_the_burst.into_iter().chain(after_a_writer).min()
    }

    pub fn take_settled(&mut self, now: Instant) -> BTreeMap<PathBuf, Touch> {
        let mut settled = BTreeMap::new();
        let mut group = Vec::<(PathBuf, Touch)>::new();

        self.burst = None;

        for (path, touch) in std::mem::take(&mut self.touched) {
            if group.first().is_some_and(|(top, _)| !path.starts_with(top)) {
                self.sort_out(std::mem::take(&mut group), &mut settled, now);
            }

            group.push((path, touch));
        }

        self.sort_out(group, &mut settled, now);

        settled
    }

    fn sort_out(
        &mut self,
        group: Vec<(PathBuf, Touch)>,
        settled: &mut BTreeMap<PathBuf, Touch>,
        now: Instant,
    ) {
        if group.iter().any(|(_, touch)| touch.is_being_written(now)) {
            self.touched.extend(group);
        } else {
            settled.extend(group);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(settled: &BTreeMap<PathBuf, Touch>) -> Vec<&str> {
        settled.keys().map(|path| path.to_str().unwrap()).collect()
    }

    #[test]
    fn a_burst_is_over_once_it_is_quiet_but_never_waits_for_ever() {
        let start = Instant::now();
        let mut unsettled = Unsettled::default();

        assert_eq!(unsettled.due(USUAL_QUIET), None);

        unsettled.touch("/a".into(), start);
        unsettled.touch("/b".into(), start + USUAL_QUIET / 2);

        assert_eq!(
            unsettled.due(USUAL_QUIET),
            Some(start + USUAL_QUIET / 2 + USUAL_QUIET)
        );

        unsettled.touch("/a".into(), start + LONGEST_BURST);

        assert_eq!(unsettled.due(USUAL_QUIET), Some(start + LONGEST_BURST));

        let settled = unsettled.take_settled(start + LONGEST_BURST);

        assert_eq!(names(&settled), ["/a", "/b"]);
        assert_eq!(unsettled.due(USUAL_QUIET), None);
        assert_eq!(unsettled.len(), 0);
    }

    #[test]
    fn a_folder_waits_for_the_file_still_being_written_in_it() {
        let start = Instant::now();
        let later = start + USUAL_QUIET;
        let mut unsettled = Unsettled::default();

        unsettled.touch("/new".into(), start);
        unsettled.touch("/new-er".into(), start);
        unsettled.write("/new/large.gcode".into(), start);
        unsettled.touch("/new/small.gcode".into(), start);

        assert_eq!(names(&unsettled.take_settled(later)), ["/new-er"]);
        assert_eq!(
            unsettled.due(USUAL_QUIET),
            Some(start + LONGEST_SILENCE_OF_A_WRITER)
        );

        unsettled.touch("/new/large.gcode".into(), later);

        assert_eq!(unsettled.due(USUAL_QUIET), Some(later + USUAL_QUIET));
        assert_eq!(
            names(&unsettled.take_settled(later + USUAL_QUIET)),
            ["/new", "/new/large.gcode", "/new/small.gcode"]
        );
    }

    #[test]
    fn a_writer_that_went_silent_is_not_waited_for() {
        let start = Instant::now();
        let mut unsettled = Unsettled::default();

        unsettled.write("/a".into(), start);

        let due = unsettled.due(USUAL_QUIET).unwrap();

        assert_eq!(due, start + LONGEST_SILENCE_OF_A_WRITER);
        assert_eq!(names(&unsettled.take_settled(due)), ["/a"]);
    }

    #[test]
    fn a_file_looked_at_while_it_is_written_is_still_waited_for() {
        let start = Instant::now();
        let mut unsettled = Unsettled::default();

        unsettled.write("/a".into(), start);
        unsettled.look_at("/a".into(), start);
        unsettled.look_at("/b".into(), start);

        assert_eq!(names(&unsettled.take_settled(start + USUAL_QUIET)), ["/b"]);
        assert_eq!(
            unsettled.due(USUAL_QUIET),
            Some(start + LONGEST_SILENCE_OF_A_WRITER)
        );
    }

    #[test]
    fn a_file_renamed_while_it_is_written_is_still_waited_for() {
        let start = Instant::now();
        let mut unsettled = Unsettled::default();

        unsettled.write("/a.part".into(), start);

        let was_being_written = unsettled.leave("/a.part".into(), start);

        unsettled.arrive("/a".into(), was_being_written, start);

        assert!(was_being_written);
        assert_eq!(
            names(&unsettled.take_settled(start + USUAL_QUIET)),
            ["/a.part"]
        );
    }
}
