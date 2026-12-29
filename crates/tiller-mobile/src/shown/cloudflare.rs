use tiller_client::CloudflareSignIn;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CloudflareSignInWords {
    pub title: String,
    pub asking: String,
    pub browser: String,
    pub open_again: String,
    pub again: String,
    pub not_deleted: String,
}

#[uniffi::export]
pub fn cloudflare_sign_in_words() -> CloudflareSignInWords {
    CloudflareSignInWords {
        title: CloudflareSignIn::SIGN_IN.to_owned(),
        asking: CloudflareSignIn::ASKING.to_owned(),
        browser: CloudflareSignIn::BROWSER.to_owned(),
        open_again: CloudflareSignIn::OPEN_AGAIN.to_owned(),
        again: CloudflareSignIn::AGAIN.to_owned(),
        not_deleted: CloudflareSignIn::NOT_DELETED.to_owned(),
    }
}
