use std::time::Duration;

use tiller_protocol::{ErrorCode, calls::files::PackFiles};

use super::{FilePath, work::without_what_lies_in_another};
use crate::{CallError, Reason, Session, action::server_listens, calendar, format};

const TILLER: &str = "tiller";

#[derive(Clone, Debug)]
pub enum DownloadWay {
    Direct(FilePath),
    Pack(PackFiles),
}

pub struct ArchiveWords;

impl ArchiveWords {
    pub const NOT_DOWNLOADED: &str = "Files were not downloaded";
    pub const TOO_MANY: &str = "Too many archives are being made at once. Try again shortly.";
    pub const BROKE_OFF: &str = "The archive broke off before it was finished.";
    pub const EXPIRED: &str = "The archive link is no longer valid. Try again.";

    pub fn suggested_name(now: Duration, seconds_east: impl Fn(Duration) -> i32) -> String {
        format!(
            "collection-{}.zip",
            calendar::archive_stamp(now, seconds_east)
        )
    }

    pub fn problem(error: &CallError) -> String {
        match error {
            CallError::Refused(refusal) if refusal.code == ErrorCode::METHOD_NOT_FOUND => {
                "This tillerd cannot pack files yet. Update it first.".to_owned()
            }

            told => format::sentence(&told.to_string()),
        }
    }
}

pub(super) fn is_packed(session: &Session, paths: &[FilePath]) -> bool {
    match paths {
        [] => false,
        [one] => session
            .files()
            .item(one)
            .is_some_and(|item| item.is_folder()),
        _ => true,
    }
}

pub(super) fn refuses_packing(session: &Session, paths: &[FilePath]) -> Option<Reason> {
    if let Err(reason) = server_listens(session.phase()) {
        return Some(reason);
    }

    if paths.is_empty() {
        return Some(Reason::NothingChosen);
    }

    if session.server().is_some() && !session.has_component(TILLER) {
        return Some(Reason::CannotPack);
    }

    None
}

pub(super) fn download_way(session: &Session, paths: &[FilePath]) -> Option<DownloadWay> {
    let first = paths.first()?;

    if !is_packed(session, paths) {
        return Some(DownloadWay::Direct(first.clone()));
    }

    let items = without_what_lies_in_another(paths.iter().cloned())
        .into_iter()
        .map(|path| path.to_string())
        .collect();

    Some(DownloadWay::Pack(PackFiles { items }))
}
