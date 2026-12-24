use leptos::prelude::set_timeout;
use tiller_client::Uploads;
use wasm_bindgen::{JsCast as _, closure::Closure};
use web_sys::{File, FormData, ProgressEvent, XmlHttpRequest};

const CREATED: u16 = 201;
const OK: u16 = 200;

type Told = Closure<dyn Fn(ProgressEvent)>;

#[derive(Clone)]
pub struct Parcel(File);

pub struct Posting {
    request: XmlHttpRequest,
    _told: [Told; 2],
}

impl From<File> for Parcel {
    fn from(file: File) -> Self {
        Self(file)
    }
}

impl Parcel {
    pub fn name(&self) -> String {
        self.0.name()
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn size(&self) -> u64 {
        self.0.size() as u64
    }
}

impl Posting {
    pub fn send(
        address: &str,
        fields: &[(&str, &str)],
        parcel: &Parcel,
        has_sent: impl Fn(u64) + 'static,
        has_ended: impl Fn(Result<(), String>) + 'static,
    ) -> Option<Self> {
        let request = XmlHttpRequest::new().ok()?;
        let form = FormData::new().ok()?;
        let answered = request.clone();

        for (name, value) in fields {
            form.append_with_str(name, value).ok()?;
        }

        form.append_with_blob_and_filename("file", &parcel.0, &parcel.name())
            .ok()?;

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let sending = Told::new(move |event: ProgressEvent| has_sent(event.loaded() as u64));
        let has_ended = std::rc::Rc::new(has_ended);
        let ended = Told::new(move |_| {
            let outcome = outcome_of(&answered);
            let has_ended = std::rc::Rc::clone(&has_ended);

            set_timeout(move || has_ended(outcome), std::time::Duration::ZERO);
        });

        request
            .upload()
            .ok()?
            .set_onprogress(Some(sending.as_ref().unchecked_ref()));
        request.set_onloadend(Some(ended.as_ref().unchecked_ref()));
        request.open("POST", address).ok()?;
        request.send_with_opt_form_data(Some(&form)).ok()?;

        Some(Self {
            request,
            _told: [sending, ended],
        })
    }
}

impl Drop for Posting {
    fn drop(&mut self) {
        self.request.set_onloadend(None);

        if let Ok(upload) = self.request.upload() {
            upload.set_onprogress(None);
        }

        let _it_may_be_over_already = self.request.abort();
    }
}

fn outcome_of(request: &XmlHttpRequest) -> Result<(), String> {
    let status = request.status().unwrap_or_default();

    if matches!(status, OK | CREATED) {
        return Ok(());
    }

    let body = request.response_text().ok().flatten().unwrap_or_default();

    Err(Uploads::refusal(status, body.as_bytes()))
}
