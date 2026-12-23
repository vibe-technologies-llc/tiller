use crate::error::LinkError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub leads_elsewhere: bool,
    pub is_from_cloudflare: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remedy {
    LoadAgain,
    Tell(LinkError),
    Nothing,
}

impl Answer {
    pub fn remedy(self, has_loaded_again: bool) -> Remedy {
        match self.problem() {
            Some(LinkError::SignInOver) if !has_loaded_again => Remedy::LoadAgain,
            Some(problem) => Remedy::Tell(problem),
            None => Remedy::Nothing,
        }
    }

    fn problem(self) -> Option<LinkError> {
        if self.leads_elsewhere {
            return Some(LinkError::SignInOver);
        }

        if !self.is_from_cloudflare {
            return None;
        }

        match self.status {
            401 => Some(LinkError::SignInOver),
            403 => Some(LinkError::NotLetIn),
            502 | 504 => Some(LinkError::NothingBehindTheTunnel),
            530 => Some(LinkError::TunnelDown),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REDIRECT: Answer = Answer {
        status: 0,
        leads_elsewhere: true,
        is_from_cloudflare: false,
    };

    fn from_cloudflare(status: u16) -> Answer {
        Answer {
            status,
            leads_elsewhere: false,
            is_from_cloudflare: true,
        }
    }

    #[test]
    fn a_session_that_ended_loads_the_page_again_once_and_is_then_told() {
        for over in [REDIRECT, from_cloudflare(401)] {
            assert_eq!(over.remedy(false), Remedy::LoadAgain);
            assert_eq!(over.remedy(true), Remedy::Tell(LinkError::SignInOver));
        }
    }

    #[test]
    fn what_stands_in_the_way_is_told_and_loads_nothing_again() {
        for (status, problem) in [
            (403, LinkError::NotLetIn),
            (502, LinkError::NothingBehindTheTunnel),
            (530, LinkError::TunnelDown),
        ] {
            assert_eq!(from_cloudflare(status).remedy(false), Remedy::Tell(problem));
        }
    }

    #[test]
    fn a_server_at_home_that_answers_is_none_of_this() {
        let at_home = |status| Answer {
            is_from_cloudflare: false,
            ..from_cloudflare(status)
        };

        for answer in [
            at_home(200),
            at_home(401),
            at_home(502),
            from_cloudflare(200),
        ] {
            assert_eq!(answer.remedy(false), Remedy::Nothing);
        }
    }
}
