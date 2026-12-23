use serde::{Deserialize, Serialize};

use crate::Call;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Announcement {
    pub entry_id: String,
    pub url: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub priority: Option<String>,
    pub date: f64,
    pub dismissed: bool,
    #[serde(default)]
    pub date_dismissed: Option<f64>,
    #[serde(default)]
    pub dismiss_wake: Option<f64>,
    pub source: String,
    pub feed: String,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct ListAnnouncements {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include_dismissed: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct AnnouncementList {
    pub entries: Vec<Announcement>,
    pub feeds: Vec<String>,
}

impl Call for ListAnnouncements {
    const METHOD: &'static str = "server.announcements.list";

    type Reply = AnnouncementList;
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct UpdateAnnouncements {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subscriptions: Option<Vec<String>>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct AnnouncementsUpdated {
    pub entries: Vec<Announcement>,
    pub modified: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct AnnouncementsChanged {
    pub entries: Vec<Announcement>,
}

impl Call for UpdateAnnouncements {
    const METHOD: &'static str = "server.announcements.update";

    type Reply = AnnouncementsUpdated;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DismissAnnouncement {
    pub entry_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wake_time: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct AnnouncementId {
    pub entry_id: String,
}

impl Call for DismissAnnouncement {
    const METHOD: &'static str = "server.announcements.dismiss";

    type Reply = AnnouncementId;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ListFeeds {}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Feeds {
    pub feeds: Vec<String>,
}

impl Call for ListFeeds {
    const METHOD: &'static str = "server.announcements.feeds";

    type Reply = Feeds;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AddFeed {
    pub name: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RemoveFeed {
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FeedAction {
    Added,
    Removed,
    Skipped,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct FeedChange {
    pub feed: String,
    pub action: FeedAction,
}

impl Call for AddFeed {
    const METHOD: &'static str = "server.announcements.post_feed";

    type Reply = FeedChange;
}

impl Call for RemoveFeed {
    const METHOD: &'static str = "server.announcements.delete_feed";

    type Reply = FeedChange;
}
