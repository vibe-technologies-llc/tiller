use tiller_protocol::calls::webcams::Webcam;

use crate::{
    App, Visitor,
    access::TokenWritten,
    cameras::{
        address::{host_and_path, is_ours, taken_apart},
        streamers::{PassedOnHere, as_a_path},
    },
};

pub struct Writer<'a> {
    pub app: &'a App,
    pub visitor: &'a Visitor,
    pub known: &'a [Webcam],
}

impl Writer<'_> {
    pub fn meant_by(&self, written: String, before: Option<&str>) -> String {
        let Some((plain, token)) = taken_apart(&written) else {
            return written;
        };

        let (host, path) = host_and_path(&plain);

        if is_ours(path) {
            return plain;
        }

        let whose = self.app.access().whose_camera_token(&token);
        let is_told_here = self.is_where_they_came(host);

        let may_be_told_by_us = is_told_here || whose != TokenWritten::BySomebodyElse;

        if may_be_told_by_us
            && let Some(stored) =
                before.filter(|stored| **stored == plain || is_the_same_place(stored, path))
        {
            return stored.to_owned();
        }

        let is_told_by_us =
            whose == TokenWritten::ByOurKey || (is_told_here && whose == TokenWritten::LikeOurs);

        if PassedOnHere::of(path, &self.app.config().cameras.paths).is_some()
            && (is_told_by_us || is_told_here)
        {
            return self.stored_as(path).unwrap_or(path).to_owned();
        }

        if is_told_by_us { plain } else { written }
    }

    fn stored_as(&self, path: &str) -> Option<&str> {
        self.known
            .iter()
            .flat_map(|webcam| [&webcam.stream_url, &webcam.snapshot_url])
            .find(|stored| is_the_same_place(stored, path))
            .map(String::as_str)
    }

    fn is_where_they_came(&self, host: Option<&str>) -> bool {
        let Some(named) = host else {
            return true;
        };

        self.visitor
            .came_to()
            .and_then(|came_to| host_and_path(came_to).0)
            .is_some_and(|came_to| came_to.eq_ignore_ascii_case(named))
    }
}

fn is_the_same_place(stored: &str, path: &str) -> bool {
    as_a_path(stored) == path
}
