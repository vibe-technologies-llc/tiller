use leptos::prelude::window;
use wasm_bindgen::JsCast as _;
use wasm_bindgen_futures::JsFuture;
use web_sys::{RequestCache, RequestInit, RequestRedirect, Response, ResponseType};

use crate::link::DoorAnswer;

const ANSWERS_WITHOUT_A_LOGIN: &str = "/access/info";
const SIGN_OF_CLOUDFLARE: &str = "cf-ray";

pub async fn ask_at_the_door() -> Option<(DoorAnswer, String)> {
    let options = RequestInit::new();

    options.set_redirect(RequestRedirect::Manual);
    options.set_cache(RequestCache::NoStore);

    let answer = window().fetch_with_str_and_init(ANSWERS_WITHOUT_A_LOGIN, &options);
    let response: Response = JsFuture::from(answer).await.ok()?.dyn_into().ok()?;

    let answer = DoorAnswer {
        status: response.status(),
        leads_elsewhere: response.type_() == ResponseType::Opaqueredirect,
        is_from_cloudflare: response
            .headers()
            .has(SIGN_OF_CLOUDFLARE)
            .unwrap_or_default(),
    };

    Some((answer, words_of(&response).await))
}

async fn words_of(response: &Response) -> String {
    let Ok(words) = response.text() else {
        return String::new();
    };

    JsFuture::from(words)
        .await
        .ok()
        .and_then(|words| words.as_string())
        .unwrap_or_default()
}
