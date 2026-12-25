use tiller_client::{Rejection, SigningIn, SigningWay};

use crate::{ShownQuestion, connection::View};

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownSignIn {
    pub is_asked: bool,
    pub headline: String,
    pub words: String,
    pub title: String,
    pub refused: Option<String>,
    pub signed_in_as: Option<String>,
    pub signed_in_words: Option<String>,
    pub sign_out: Option<ShownQuestion>,
    pub unprotected: Option<String>,
    pub api_key: String,
    pub ways: Vec<String>,
    pub way: String,
    pub username: String,
    pub password: String,
    pub source: String,
    pub sources: Vec<String>,
    pub sign_in: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct KeptSignInWords {
    pub unreadable: String,
    pub not_kept: String,
}

#[uniffi::export]
pub fn kept_sign_in_words() -> KeptSignInWords {
    KeptSignInWords {
        unreadable: SigningIn::KEPT_UNREADABLE.to_owned(),
        not_kept: SigningIn::NOT_KEPT_HERE.to_owned(),
    }
}

impl ShownSignIn {
    pub(crate) fn of(view: &View, is_protected_on_the_way: bool) -> Self {
        let session = view.session;
        let username = session.signed_in_as();
        let holds_a_key = !view.desk.wall().stands() && session.has_shown_its_key();

        Self {
            is_asked: view.desk.wall().stands(),
            headline: SigningIn::HEADLINE.to_owned(),
            words: SigningIn::WANTED.to_owned(),
            title: SigningIn::to(view.name),
            refused: session.rejection().map(Rejection::sentence),
            signed_in_as: username.map(str::to_owned),
            signed_in_words: username
                .map(SigningIn::as_user)
                .or_else(|| holds_a_key.then(|| SigningIn::WITH_THE_API_KEY.to_owned())),
            sign_out: holds_a_key.then(|| ShownQuestion {
                title: SigningIn::out_of(view.name),
                consequence: SigningIn::what_signing_out_does(username),
                yes: SigningIn::SIGN_OUT.to_owned(),
                no: "Cancel".to_owned(),
                is_provisional: false,
            }),
            unprotected: (!is_protected_on_the_way).then(|| SigningIn::UNPROTECTED.to_owned()),
            api_key: SigningIn::API_KEY.to_owned(),
            ways: [SigningWay::ApiKey, SigningWay::User]
                .map(|way| way.label().to_owned())
                .into(),
            way: SigningIn::WAY.to_owned(),
            username: SigningIn::USERNAME.to_owned(),
            password: SigningIn::PASSWORD.to_owned(),
            source: SigningIn::SOURCE.to_owned(),
            sources: view.desk.sources(),
            sign_in: SigningIn::SIGN_IN.to_owned(),
        }
    }
}
