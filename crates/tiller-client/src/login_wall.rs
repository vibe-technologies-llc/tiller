use serde::Deserialize;
use tiller_protocol::calls::access::AccessInfo;

use crate::{Phase, Session};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoginWall {
    stands: bool,
}

#[derive(Deserialize)]
struct Answered {
    result: AccessInfo,
}

impl LoginWall {
    pub fn stands(self) -> bool {
        self.stands
    }

    pub fn look(&mut self, session: &Session, server_asks_for_a_login: Option<bool>) -> bool {
        let is_let_in = matches!(session.phase(), Phase::Waiting | Phase::Live);
        let is_asked = session.wants_a_key()
            || (server_asks_for_a_login == Some(true) && session.credential().is_none());

        self.stands = !is_let_in && (is_asked || self.stands);
        self.stands
    }

    pub fn asked_for_by(answer: &str) -> Option<bool> {
        let Answered { result } = serde_json::from_str(answer).ok()?;

        Some(result.login_required || !result.trusted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_login_is_asked_for_where_it_is_forced_or_the_way_is_not_trusted() {
        let answer = |login_required: bool, trusted: bool| {
            format!(
                "{{\"result\": {{\"default_source\": \"moonraker\", \"available_sources\": [], \
                 \"login_required\": {login_required}, \"trusted\": {trusted}}}}}"
            )
        };

        let asked = [(true, true), (true, false), (false, false), (false, true)]
            .map(|(required, trusted)| LoginWall::asked_for_by(&answer(required, trusted)));

        assert_eq!(asked, [Some(true), Some(true), Some(true), Some(false)]);
        assert_eq!(LoginWall::asked_for_by("<html>502</html>"), None);
    }
}
