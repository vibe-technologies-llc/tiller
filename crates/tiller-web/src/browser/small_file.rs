use wasm_bindgen_futures::JsFuture;
use web_sys::{File, js_sys::encode_uri_component};

use super::download;

pub async fn read_a_small_file(file: File, largest: usize) -> Option<String> {
    #[allow(clippy::cast_precision_loss)]
    let one_too_many = (largest + 1) as f64;
    let start = file.slice_with_f64_and_f64(0.0, one_too_many).ok()?;

    JsFuture::from(start.text()).await.ok()?.as_string()
}

pub fn save_as_a_file(name: &str, text: &str) {
    let encoded = String::from(encode_uri_component(text));

    download(&format!("data:text/plain;charset=utf-8,{encoded}"), name);
}
