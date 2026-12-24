use std::collections::BTreeMap;

const NEVER_CAME: &str = "Its video did not arrive.";

#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Onlooker {
    pub host: String,
    pub is_protected: bool,
    pub plays_video: bool,
    pub plays_playlists: bool,
    pub plays_addresses: bool,
    pub plays_webrtc: bool,
    pub gave_up_the_video_of: BTreeMap<String, String>,
}

impl Onlooker {
    pub const UNKNOWN_VIDEO: &str = "Its kind of video cannot be played here.";

    pub fn give_up_the_video_of(&mut self, uid: &str, trouble: Option<String>) {
        self.gave_up_the_video_of.insert(
            uid.to_owned(),
            trouble.unwrap_or_else(|| NEVER_CAME.to_owned()),
        );
    }

    pub fn try_the_video_again(&mut self, uid: &str) {
        self.gave_up_the_video_of.remove(uid);
    }

    pub fn try_every_video_again(&mut self) {
        self.gave_up_the_video_of.clear();
    }

    pub(super) fn can_see_the_video_of(&self, uid: &str) -> bool {
        self.plays_video && !self.gave_up_the_video_of.contains_key(uid)
    }

    pub(super) fn can_see_webrtc_of(&self, uid: &str) -> bool {
        self.plays_webrtc && !self.gave_up_the_video_of.contains_key(uid)
    }

    pub(super) fn why_the_video_was_given_up(&self, uid: &str) -> Option<&str> {
        self.gave_up_the_video_of.get(uid).map(String::as_str)
    }
}
