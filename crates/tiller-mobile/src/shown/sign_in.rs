use tiller_client::{Rejection, SigningIn};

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
}

impl ShownSignIn {
    pub(crate) fn of(view: &View, is_protected_on_the_way: bool) -> Self {
        let session = view.session;
        let username = session.signed_in_as();
        let holds_a_key = session.credential().is_some() && session.has_shown_its_key();

        Self {
            is_asked: view.desk.wall().stands(),
            headline: SigningIn::HEADLINE.to_owned(),
            words: SigningIn::WANTED.to_owned(),
            title: SigningIn::to(view.name),
            refused: session.rejection().map(Rejection::sentence),
            signed_in_as: username.map(str::to_owned),
            signed_in_words: username.map(SigningIn::as_user),
            sign_out: holds_a_key.then(|| ShownQuestion {
                title: SigningIn::out_of(view.name),
                consequence: SigningIn::what_signing_out_does(username),
                yes: SigningIn::SIGN_OUT.to_owned(),
                no: "Cancel".to_owned(),
                is_provisional: false,
            }),
            unprotected: (!is_protected_on_the_way).then(|| SigningIn::UNPROTECTED.to_owned()),
        }
    }
}
