use leptos::prelude::window;
use tiller_client::ViewerError;
use wasm_bindgen::{JsCast as _, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, ReadableStreamDefaultReader, RequestInit, Response,
    js_sys::{Promise, Reflect, Uint8Array},
};

const LENGTH: &str = "content-length";

pub struct CallOff(Option<AbortController>);

pub struct Stream {
    reader: ReadableStreamDefaultReader,
    size: Option<u64>,
}

impl CallOff {
    pub fn new() -> Self {
        Self(AbortController::new().ok())
    }
}

impl Drop for CallOff {
    fn drop(&mut self) {
        if let Some(controller) = &self.0 {
            controller.abort();
        }
    }
}

impl Stream {
    pub async fn open(address: &str, call_off: &CallOff) -> Result<Self, ViewerError> {
        let options = RequestInit::new();

        if let Some(controller) = &call_off.0 {
            options.set_signal(Some(&controller.signal()));
        }

        let response: Response =
            JsFuture::from(window().fetch_with_str_and_init(address, &options))
                .await
                .map_err(|_| ViewerError::Lost)?
                .dyn_into()
                .map_err(|_| ViewerError::Lost)?;

        if !response.ok() {
            return Err(ViewerError::of_an_answer(
                response.status(),
                &words_in(&response).await,
            ));
        }

        let size = response
            .headers()
            .get(LENGTH)
            .ok()
            .flatten()
            .and_then(|length| length.parse().ok());
        let reader = response
            .body()
            .and_then(|body| body.get_reader().dyn_into().ok())
            .ok_or(ViewerError::NoPieces)?;

        Ok(Self { reader, size })
    }

    pub fn size(&self) -> Option<u64> {
        self.size
    }

    pub async fn next(&mut self) -> Result<Option<Vec<u8>>, ViewerError> {
        let read = JsFuture::from(self.reader.read())
            .await
            .map_err(|_| ViewerError::Lost)?;
        let part = |name: &str| {
            Reflect::get(&read, &JsValue::from_str(name)).map_err(|_| ViewerError::NoPieces)
        };

        if part("done")?.is_truthy() {
            return Ok(None);
        }

        let piece: Uint8Array = part("value")?
            .dyn_into()
            .map_err(|_| ViewerError::NoPieces)?;

        Ok(Some(piece.to_vec()))
    }
}

pub async fn let_the_page_live() {
    let turn = Promise::new(&mut |go_on, _| {
        let _without_a_timer_the_page_waits =
            window().set_timeout_with_callback_and_timeout_and_arguments_0(&go_on, 0);
    });

    let _it_only_waits = JsFuture::from(turn).await;
}

async fn words_in(response: &Response) -> Vec<u8> {
    let Ok(words) = response.text() else {
        return Vec::new();
    };

    JsFuture::from(words)
        .await
        .ok()
        .and_then(|words| words.as_string())
        .map_or_default(String::into_bytes)
}
