use std::{sync::Arc, time::Duration};

use tiller_protocol::calls::{
    files::{FileAction, FileChange},
    history::{GetJob, HistoryJob, JobTotals, ListJobs},
};

use super::PastPrint;
use crate::{kept::KeptReading, prices::Prices, reply::Reply};

const PAGE: u32 = 100;
const SHARED_WITH_THE_LAST_PAGE: u32 = 1;
const OLDER_IN_A_ROW: usize = 20;
const MOST_NEW_BEGINNINGS: u32 = 3;
const A_MILLISECOND: f64 = 0.001;
const GCODES: &str = "gcodes";
const FOLDER_ENDS: char = '/';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    count: usize,
    since: Option<Duration>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Open,
    Absent,
    Failed(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Awaited {
    #[default]
    Nothing,
    Page,
    OutdatedPage,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LookedUp {
    Found(Arc<PastPrint>),
    Reading,
    Missing,
}

#[derive(Debug, Default)]
pub struct PrintHistory {
    reach: Option<Reach>,
    stage: Stage,
    settled: Pile,
    fresh: Option<Pile>,
    awaited: Awaited,
    new_beginnings: u32,
    totals: Option<JobTotals>,
    wants_totals: bool,
    looked_up: Option<(String, LookedUp)>,
    wants_the_looked_up: bool,
    prices: KeptReading<Prices>,
    revision: u64,
}

#[derive(Clone, Debug, Default)]
struct Pile {
    newest_first: Vec<Arc<PastPrint>>,
    is_whole: bool,
}

impl Reach {
    pub fn newest(count: usize) -> Self {
        Self { count, since: None }
    }

    pub fn since(moment: Duration) -> Self {
        Self {
            count: 0,
            since: Some(moment),
        }
    }

    pub fn everything() -> Self {
        Self::since(Duration::ZERO)
    }

    fn and(self, other: Self) -> Self {
        Self {
            count: self.count.max(other.count),
            since: match (self.since, other.since) {
                (Some(one), Some(another)) => Some(one.min(another)),
                (one, another) => one.or(another),
            },
        }
    }
}

impl Pile {
    fn reaches(&self, reach: Reach) -> bool {
        let has_enough = self.newest_first.len() >= reach.count;
        let goes_back_to = |moment: Duration| {
            let last = self.newest_first.len().checked_sub(OLDER_IN_A_ROW);

            last.is_some_and(|from| {
                self.newest_first[from..]
                    .iter()
                    .all(|print| print.began < moment)
            })
        };

        self.is_whole || has_enough && reach.since.is_none_or(goes_back_to)
    }

    fn next_limit(&self) -> u32 {
        if self.newest_first.is_empty() {
            PAGE
        } else {
            PAGE + SHARED_WITH_THE_LAST_PAGE
        }
    }

    fn find(&self, id: &str) -> Option<usize> {
        self.newest_first.iter().position(|print| print.id == id)
    }

    fn take(&mut self, print: &Arc<PastPrint>) {
        if let Some(index) = self.find(&print.id) {
            self.newest_first[index] = Arc::clone(print);
            return;
        }

        let older = self
            .newest_first
            .iter()
            .position(|known| known.began <= print.began);

        match older {
            Some(index) => self.newest_first.insert(index, Arc::clone(print)),
            None if self.is_whole => self.newest_first.push(Arc::clone(print)),
            None => {}
        }
    }

    fn remove(&mut self, id: &str) {
        self.newest_first.retain(|print| print.id != id);
    }

    fn add_a_page(&mut self, page: Vec<Arc<PastPrint>>) -> bool {
        let goes_on_from = match self.newest_first.last() {
            Some(last) => page.iter().position(|print| print.id == last.id),
            None => Some(0),
        };

        if goes_on_from.is_none() {
            return false;
        }

        let known = self.newest_first.len();
        let is_full = page.len() >= self.next_limit() as usize;

        for print in page {
            match self.find(&print.id) {
                Some(index) => self.newest_first[index] = print,
                None => self.newest_first.push(print),
            }
        }

        self.is_whole = !is_full || self.newest_first.len() == known;
        true
    }

    fn follow_a_file(&mut self, change: &FileChange) -> bool {
        let mut has_changed = false;

        for print in &mut self.newest_first {
            if let Some(is_there) = is_there_after(change, print)
                && is_there != print.is_file_there
            {
                Arc::make_mut(print).is_file_there = is_there;
                has_changed = true;
            }
        }

        has_changed
    }
}

impl PrintHistory {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn prints(&self) -> &[Arc<PastPrint>] {
        &self.shown().newest_first
    }

    pub fn is_whole(&self) -> bool {
        self.shown().is_whole
    }

    pub fn reaches(&self, reach: Reach) -> bool {
        self.shown().reaches(reach)
    }

    pub fn is_absent(&self) -> bool {
        self.stage == Stage::Absent
    }

    pub fn problem(&self) -> Option<&str> {
        match &self.stage {
            Stage::Failed(words) => Some(words),
            Stage::Open | Stage::Absent => None,
        }
    }

    pub fn totals(&self) -> Option<&JobTotals> {
        self.totals.as_ref()
    }

    pub(crate) fn prices(&self) -> Option<&Prices> {
        self.prices.kept()
    }

    pub(crate) fn price_reading(&self) -> &KeptReading<Prices> {
        &self.prices
    }

    pub fn print(&self, id: &str) -> LookedUp {
        if let Some(index) = self.shown().find(id) {
            return LookedUp::Found(Arc::clone(&self.shown().newest_first[index]));
        }

        match &self.looked_up {
            Some((asked, found)) if asked == id => found.clone(),
            _ if self.is_whole() || self.is_absent() => LookedUp::Missing,
            _ => LookedUp::Reading,
        }
    }

    fn shown(&self) -> &Pile {
        match &self.fresh {
            Some(fresh) if fresh.newest_first.len() >= self.settled.newest_first.len() => fresh,
            _ => &self.settled,
        }
    }

    fn piles(&mut self) -> impl Iterator<Item = &mut Pile> {
        [&mut self.settled].into_iter().chain(self.fresh.as_mut())
    }

    pub(crate) fn want(&mut self, reach: Reach) -> bool {
        let wanted = self.reach.map_or(reach, |known| known.and(reach));
        let is_first = self.reach.is_none();

        self.wants_totals |= is_first;
        self.reach.replace(wanted) != Some(wanted)
    }

    pub(crate) fn look_up(&mut self, id: &str) -> bool {
        let is_known = self.shown().find(id).is_some()
            || self
                .looked_up
                .as_ref()
                .is_some_and(|(asked, _)| asked == id);

        if !is_known {
            self.looked_up = Some((id.to_owned(), LookedUp::Reading));
            self.wants_the_looked_up = true;
        }

        !is_known
    }

    pub(crate) fn is_used(&self) -> bool {
        self.reach.is_some() || self.looked_up.is_some()
    }

    pub(crate) fn is_not_served(&mut self) {
        self.stage = Stage::Absent;
        self.settled = Pile::default();
        self.fresh = None;
        self.totals = None;
        self.changed();
    }

    pub(crate) fn try_again(&mut self) {
        self.stage = Stage::Open;
        self.new_beginnings = 0;
        self.begin_again();
        self.changed();
    }

    pub(crate) fn lost(&mut self) {
        let was_looking_up = matches!(self.looked_up, Some((_, LookedUp::Reading)));

        self.stage = Stage::Open;
        self.new_beginnings = 0;
        self.awaited = Awaited::Nothing;
        self.wants_the_looked_up = was_looking_up;
        self.prices.lost();
        self.begin_again();
        self.changed();
    }

    pub(crate) fn begin_again(&mut self) {
        self.revision += 1;
        self.fresh = Some(Pile::default());
        self.wants_totals = self.reach.is_some();

        if self.awaited == Awaited::Page {
            self.awaited = Awaited::OutdatedPage;
        }
    }

    pub(crate) fn next_page(&mut self) -> Option<ListJobs> {
        let reach = self.reach?;
        let read = self.fresh.as_ref().unwrap_or(&self.settled);

        if self.awaited != Awaited::Nothing || self.stage != Stage::Open || read.reaches(reach) {
            return None;
        }

        let from_the_last_known = read.newest_first.len().saturating_sub(1);
        let limit = read.next_limit();

        self.awaited = Awaited::Page;

        Some(ListJobs {
            limit: Some(limit),
            start: Some(u32::try_from(from_the_last_known).unwrap_or(u32::MAX)),
            ..ListJobs::default()
        })
    }

    pub(crate) fn asks_for_totals(&mut self) -> bool {
        std::mem::take(&mut self.wants_totals)
    }

    pub(crate) fn asks_for_one(&mut self) -> Option<GetJob> {
        if !std::mem::take(&mut self.wants_the_looked_up) {
            return None;
        }

        self.looked_up
            .as_ref()
            .map(|(id, _)| GetJob { uid: id.clone() })
    }

    pub(crate) fn look_at_the_prices_again(&mut self) {
        self.prices.look_again();
    }

    pub(crate) fn prices_may_have_changed(&mut self) {
        self.prices.may_have_changed_since_asked();
    }

    pub(crate) fn prices_were_changed(&mut self) {
        self.prices.were_changed();
    }

    pub(crate) fn asks_for_prices(&mut self) -> bool {
        self.prices.asks()
    }

    pub(crate) fn took_the_prices(&mut self, answer: Result<Prices, String>) {
        if self.prices.took(answer) {
            self.changed();
        }
    }

    pub(crate) fn took_a_page(&mut self, reply: Reply<Vec<HistoryJob>>) {
        if std::mem::take(&mut self.awaited) == Awaited::OutdatedPage {
            return;
        }

        match reply {
            Reply::NotServed => self.is_not_served(),

            Reply::Failed(words) => {
                self.stage = Stage::Failed(words);
                self.changed();
            }

            Reply::Told(jobs) => {
                let page = jobs.into_iter().map(|job| Arc::new(job.into())).collect();

                self.add_a_page(page);
            }
        }
    }

    pub(crate) fn took_the_totals(&mut self, totals: JobTotals) {
        self.totals = Some(totals);
        self.changed();
    }

    pub(crate) fn took_the_looked_up(&mut self, job: Option<HistoryJob>) {
        let Some((id, found)) = &mut self.looked_up else {
            return;
        };

        *found = match job {
            Some(job) if job.job_id == *id => LookedUp::Found(Arc::new(job.into())),
            Some(_) | None => LookedUp::Missing,
        };
        self.changed();
    }

    pub(crate) fn heard_of(&mut self, job: HistoryJob) {
        let print = Arc::new(PastPrint::from(job));

        if !self.is_used() {
            return;
        }

        self.wants_totals |= !print.is_under_way() && self.reach.is_some();

        for pile in self.piles() {
            pile.take(&print);
        }

        if let Some((id, found)) = &mut self.looked_up
            && *id == print.id
        {
            *found = LookedUp::Found(print);
        }

        self.changed();
    }

    pub(crate) fn deleted(&mut self, id: &str) {
        for pile in self.piles() {
            pile.remove(id);
        }

        self.looked_up = Some((id.to_owned(), LookedUp::Missing));
        self.changed();
    }

    pub(crate) fn follow_a_file(&mut self, change: &FileChange) -> bool {
        let mut has_changed = false;

        for pile in self.piles() {
            has_changed |= pile.follow_a_file(change);
        }

        if let Some((_, LookedUp::Found(print))) = &mut self.looked_up
            && let Some(is_there) = is_there_after(change, print)
            && is_there != print.is_file_there
        {
            Arc::make_mut(print).is_file_there = is_there;
            has_changed = true;
        }

        if has_changed {
            self.changed();
        }

        has_changed
    }

    fn add_a_page(&mut self, page: Vec<Arc<PastPrint>>) {
        let read = self.fresh.as_mut().unwrap_or(&mut self.settled);

        if read.add_a_page(page) {
            self.new_beginnings = 0;
        } else {
            self.new_beginnings += 1;

            if self.new_beginnings > MOST_NEW_BEGINNINGS {
                self.stage = Stage::Failed(
                    "The history changes faster than it can be read, or the server skips prints."
                        .to_owned(),
                );
            } else {
                self.begin_again();
            }
        }

        let is_read = |fresh: &Pile| self.reach.is_none_or(|reach| fresh.reaches(reach));

        if let Some(fresh) = self.fresh.take_if(|fresh| is_read(fresh)) {
            self.settled = fresh;
        }

        self.changed();
    }

    fn changed(&mut self) {
        self.revision += 1;
    }
}

fn is_there_after(change: &FileChange, print: &PastPrint) -> Option<bool> {
    let FileChange {
        action,
        item,
        source_item,
    } = change;
    let covers = |path: &str| {
        print
            .file
            .strip_prefix(path)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(FOLDER_ENDS))
    };

    let was_moved_away = source_item
        .as_ref()
        .is_some_and(|source| source.root == GCODES && covers(&source.path));

    if was_moved_away {
        return Some(false);
    }

    if item.root != GCODES || !covers(&item.path) {
        return None;
    }

    match action {
        FileAction::DeleteFile | FileAction::DeleteDir => Some(false),

        FileAction::CreateFile | FileAction::ModifyFile | FileAction::MoveFile => Some(
            print
                .modified
                .is_none_or(|then| (then - item.modified).abs() < A_MILLISECOND),
        ),

        FileAction::CreateDir
        | FileAction::MoveDir
        | FileAction::RootUpdate
        | FileAction::ZipFiles => None,
    }
}
