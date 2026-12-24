use leptos::prelude::window;
use tiller_client::FilmPart;
use wasm_bindgen::JsCast as _;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, Headers, RequestInit, Response, Url, js_sys::Uint8Array};

const A_PART: u16 = 206;

pub struct FilmAddress(String);

impl FilmAddress {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Drop for FilmAddress {
    fn drop(&mut self) {
        let _it_is_gone_with_the_page_at_the_latest = Url::revoke_object_url(&self.0);
    }
}

pub async fn read_a_part(address: &str, part: FilmPart) -> Option<Vec<u8>> {
    let FilmPart { from, length } = part;
    let options = RequestInit::new();
    let headers = Headers::new().ok()?;

    headers
        .set("Range", &format!("bytes={from}-{}", from + length - 1))
        .ok()?;
    options.set_headers(&headers);

    let response = answer_to(address, &options).await?;

    if response.status() != A_PART {
        return None;
    }

    let bytes = JsFuture::from(response.array_buffer().ok()?).await.ok()?;

    Some(Uint8Array::new(&bytes).to_vec())
}

pub async fn whole_film(address: &str) -> Option<FilmAddress> {
    let response = answer_to(address, &RequestInit::new()).await?;

    if !response.ok() {
        return None;
    }

    let film: Blob = JsFuture::from(response.blob().ok()?)
        .await
        .ok()?
        .dyn_into()
        .ok()?;

    Url::create_object_url_with_blob(&film)
        .ok()
        .map(FilmAddress)
}

async fn answer_to(address: &str, options: &RequestInit) -> Option<Response> {
    JsFuture::from(window().fetch_with_str_and_init(address, options))
        .await
        .ok()?
        .dyn_into()
        .ok()
}
