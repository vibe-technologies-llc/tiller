use tiller_protocol::calls::notices::{
    NoticeEvent, NoticePicture, NoticeReceiver, NoticeService, QuietTime,
};

use super::{
    ReceiverDeed,
    events::{service_name, what_is_told, where_it_leads},
    store::TestState,
};
use crate::{Action, Session};

#[derive(Clone, Debug, PartialEq)]
pub struct ReceiverRow {
    pub id: String,
    pub receiver: NoticeReceiver,
    pub name: String,
    pub service: &'static str,
    pub leads_to: String,
    pub words: String,
    pub is_on: bool,
    pub switch: Action,
    pub test: Action,
    pub removal: Action,
    pub switch_refused: Option<String>,
    pub test_refused: Option<String>,
    pub tested: Option<ShownTest>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownTest {
    pub words: String,
    pub is_under_way: bool,
    pub is_trouble: bool,
}

impl ReceiverRow {
    pub const TEST: &str = "Send a test";
    pub const CHANGE: &str = "Change";
    pub const REMOVE: &str = "Remove";

    fn of(
        receiver: NoticeReceiver,
        switch_refused: Option<String>,
        test_refused: Option<String>,
    ) -> Self {
        let switch = Action::from(ReceiverDeed::Switch {
            id: receiver.id.clone(),
            is_on: !receiver.enabled,
        });
        let test = Action::from(ReceiverDeed::Test {
            id: receiver.id.clone(),
        });
        let removal = Action::from(ReceiverDeed::Remove {
            id: receiver.id.clone(),
            name: receiver.name.clone(),
        });

        Self {
            id: receiver.id.clone(),
            name: receiver.name.clone(),
            service: service_name(receiver.service),
            leads_to: where_it_leads(&receiver),
            words: what_is_told(&receiver),
            is_on: receiver.enabled,
            receiver,
            switch,
            test,
            removal,
            switch_refused,
            test_refused,
            tested: None,
        }
    }

    pub fn example() -> Self {
        let receiver = NoticeReceiver {
            id: "example".to_owned(),
            name: "Anna's phone".to_owned(),
            service: NoticeService::Ntfy,
            enabled: true,
            events: NoticeEvent::UNLESS_CHOSEN.to_vec(),
            shares: vec![50],
            quiet: QuietTime::default(),
            picture: NoticePicture::None,
            opens: None,
            address: "https://ntfy.sh".to_owned(),
            to: None,
            has_token: false,
        };

        Self {
            tested: Some(ShownTest {
                words: "ntfy.sh took the notice".to_owned(),
                is_under_way: false,
                is_trouble: false,
            }),
            ..Self::of(receiver, None, None)
        }
    }

    pub fn all(session: &Session) -> Vec<Self> {
        session
            .receivers()
            .listed()
            .iter()
            .map(|receiver| {
                let mut row = Self::of(receiver.clone(), None, None);

                row.switch_refused = refusal(session, &row.switch);
                row.test_refused = refusal(session, &row.test);
                row.tested = ShownTest::of(session, &receiver.id);
                row
            })
            .collect()
    }
}

impl ShownTest {
    pub fn of(session: &Session, id: &str) -> Option<Self> {
        let (words, is_under_way, is_trouble) = match session.receivers().tested(id)? {
            TestState::UnderWay => ("Sending a test…".to_owned(), true, false),
            TestState::Arrived(words) => (words.clone(), false, false),
            TestState::NotArrived(words) => (words.clone(), false, true),
        };

        Some(Self {
            words,
            is_under_way,
            is_trouble,
        })
    }
}

pub(super) fn refusal(session: &Session, action: &Action) -> Option<String> {
    session.offer(action).reason().map(ToString::to_string)
}
