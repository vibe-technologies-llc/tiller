use tiller_client::{Credential, Phase, Rejection, Session};

use crate::browser::{keep_the_pass, pass_as_kept};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lasts {
    UntilTheTabCloses,
    #[default]
    OnThisDevice,
}

impl Lasts {
    pub const ALL: [Self; 2] = [Self::UntilTheTabCloses, Self::OnThisDevice];
}

pub enum Elsewhere {
    Nothing,
    SignedOut,
    SignedIn(Credential),
}

#[derive(Default)]
pub struct Pass {
    held: Option<String>,
    lasts: Lasts,
}

impl Pass {
    pub fn as_kept() -> Self {
        Lasts::ALL
            .into_iter()
            .find_map(|lasts| {
                pass_as_kept(lasts).map(|held| Self {
                    held: Some(held),
                    lasts,
                })
            })
            .unwrap_or_default()
    }

    pub fn credential(&self) -> Option<Credential> {
        self.held
            .as_deref()
            .and_then(Credential::from_what_was_kept)
    }

    pub fn start_anew(&mut self, lasts: Lasts) {
        self.forget();
        self.lasts = lasts;
    }

    pub fn forget(&mut self) {
        for lasts in Lasts::ALL {
            keep_the_pass(lasts, None);
        }

        self.held = None;
    }

    pub fn follow(&mut self, session: &Session) {
        if matches!(
            session.rejection(),
            Some(Rejection::ApiKey | Rejection::SignIn)
        ) && session.credential().is_none()
        {
            self.drop_what_was_refused();
            return;
        }

        if !matches!(session.phase(), Phase::Waiting | Phase::Live) || !session.has_shown_its_key()
        {
            return;
        }

        let Some(text) = session.credential().and_then(Credential::to_be_kept) else {
            return;
        };

        if self.held.as_ref() != Some(&text) {
            keep_the_pass(self.lasts, Some(&text));
            self.held = Some(text);
        }
    }

    pub fn changed_elsewhere(&mut self) -> Elsewhere {
        if self.held.is_some() && self.lasts == Lasts::UntilTheTabCloses {
            return Elsewhere::Nothing;
        }

        let kept = pass_as_kept(Lasts::OnThisDevice);

        match (&self.held, kept) {
            (Some(_), None) => {
                self.held = None;
                Elsewhere::SignedOut
            }

            (None, Some(text)) => {
                Credential::from_what_was_kept(&text).map_or(Elsewhere::Nothing, |credential| {
                    self.held = Some(text);
                    self.lasts = Lasts::OnThisDevice;
                    Elsewhere::SignedIn(credential)
                })
            }

            (Some(_), Some(_)) | (None, None) => Elsewhere::Nothing,
        }
    }

    fn drop_what_was_refused(&mut self) {
        let Some(held) = self.held.take() else {
            return;
        };

        if pass_as_kept(self.lasts).as_ref() == Some(&held) {
            keep_the_pass(self.lasts, None);
        }
    }
}
