use leptos::prelude::*;
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::{
    HtmlVideoElement, MediaSource,
    js_sys::{Array, Function, Reflect},
};

const SOURCES: [&str; 2] = ["MediaSource", "ManagedMediaSource"];
const USUAL_VIDEO: &str = "video/mp4; codecs=\"avc1.42E01E\"";
const PLAYLIST: &str = "application/vnd.apple.mpegurl";

pub fn is_protected() -> bool {
    location()
        .protocol()
        .is_ok_and(|protocol| protocol == "https:")
}

pub fn plays_video() -> bool {
    can_append(USUAL_VIDEO)
}

pub fn plays_playlists() -> bool {
    document()
        .create_element("video")
        .ok()
        .and_then(|video| video.dyn_into::<HtmlVideoElement>().ok())
        .is_some_and(|video| !video.can_play_type(PLAYLIST).is_empty())
}

pub(super) fn can_append(mime: &str) -> bool {
    kind_of_source().is_some_and(|kind| {
        Reflect::get(&kind, &"isTypeSupported".into())
            .ok()
            .and_then(|ask| ask.dyn_into::<Function>().ok())
            .and_then(|ask| ask.call1(&kind, &mime.into()).ok())
            .is_some_and(|answer| answer.is_truthy())
    })
}

pub(super) fn new_source() -> Result<MediaSource, JsValue> {
    let kind = kind_of_source().ok_or(JsValue::UNDEFINED)?;

    Reflect::construct(&kind, &Array::new()).map(wasm_bindgen::JsCast::unchecked_into)
}

fn kind_of_source() -> Option<Function> {
    let window = window();

    SOURCES.into_iter().find_map(|name| {
        Reflect::get(&window, &name.into())
            .ok()?
            .dyn_into::<Function>()
            .ok()
    })
}
