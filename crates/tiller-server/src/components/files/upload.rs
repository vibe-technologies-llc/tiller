use axum::{
    Json,
    body::{Body, BodyDataStream},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse as _, Response},
};
use percent_encoding::utf8_percent_encode;
use tiller_files::{Destination, RelativePath, Upload};
use tiller_protocol::calls::files::Uploaded;

use super::{DEFAULT_ROOT, announce::announce, download::NOT_IN_A_PATH};
use crate::{ApiError, App, caller::Caller, files::Pace, multipart::Multipart};

const METHOD: &str = "server.files.upload";

const WRITTEN_AT_ONCE: usize = 256 * 1024;
const LONGEST_FIELD: usize = 8 * 1024;

type Form = Multipart<BodyDataStream>;

#[derive(Default)]
struct Wishes {
    root: Option<String>,
    path: Option<String>,
    checksum: Option<String>,
    print: bool,
}

struct Print {
    started: bool,
    queued: bool,
}

impl Wishes {
    fn root(&self) -> String {
        self.root
            .as_deref()
            .map_or_else(|| DEFAULT_ROOT.to_owned(), str::to_lowercase)
    }

    fn folder(&self) -> Result<RelativePath, ApiError> {
        Ok(RelativePath::parse(
            self.path.as_deref().unwrap_or_default(),
        )?)
    }
}

pub async fn upload(caller: Caller, headers: HeaderMap, body: Body) -> Result<Response, ApiError> {
    let app = caller.admitted(METHOD)?;
    let limits = app.limits();

    let mut form = Multipart::new(
        &headers,
        body.into_data_stream(),
        limits.upload_bytes,
        limits.silence,
    )?;

    let (upload, filename, wishes) = match taken_in(&app, &mut form).await {
        Ok(taken_in) => taken_in,

        Err(error) => {
            if !matches!(error, ApiError::Form(_)) {
                form.drain().await;
            }

            return Err(error);
        }
    };

    let destination = Destination {
        root: wishes.root(),
        folder: wishes.folder()?,
        name: RelativePath::parse(filename.trim())?,
        checksum: wishes.checksum,
    };

    let printable = destination.root == DEFAULT_ROOT;
    let listeners = app.clone();

    let created = app
        .files()
        .run(Pace::Quick, move |_| {
            let received = upload.finish(&destination)?;

            for folder in received.folders {
                announce(&listeners, folder);
            }

            Ok(announce(&listeners, received.file))
        })
        .await?;

    let location = location(&headers, &created.item.root, &created.item.path);
    let print = printable.then(|| print_if_wished(wishes.print));

    let uploaded = Uploaded {
        item: created.item,
        print_started: print.as_ref().map(|print| print.started),
        print_queued: print.as_ref().map(|print| print.queued),
        action: created.action,
    };

    let mut response = (StatusCode::CREATED, Json(uploaded)).into_response();

    if let Ok(location) = HeaderValue::try_from(location) {
        response.headers_mut().insert(header::LOCATION, location);
    }

    Ok(response)
}

fn print_if_wished(wished: bool) -> Print {
    if wished {
        tracing::warn!("an upload asked to be printed, which tillerd cannot do yet");
    }

    Print {
        started: false,
        queued: false,
    }
}

async fn taken_in(app: &App, form: &mut Form) -> Result<(Upload, String, Wishes), ApiError> {
    let mut wishes = Wishes::default();
    let mut file = None;

    while let Some(part) = form.next_part().await? {
        match part.name.as_str() {
            "root" => wishes.root = Some(text(form, "root").await?),
            "path" => wishes.path = Some(text(form, "path").await?),

            "checksum" => {
                wishes.checksum =
                    Some(text(form, "checksum").await?).filter(|checksum| !checksum.is_empty());
            }

            "print" => wishes.print = text(form, "print").await?.eq_ignore_ascii_case("true"),
            "file" if file.is_some() => return Err(ApiError::SecondFile),

            "file" => {
                let filename = part
                    .filename
                    .filter(|filename| !filename.trim().is_empty())
                    .ok_or(ApiError::FilenameOmitted)?;

                file = Some((contents(app, form, &wishes).await?, filename));
            }

            _ => {}
        }
    }

    let (upload, filename) = file.ok_or(ApiError::FilenameOmitted)?;

    Ok((upload, filename, wishes))
}

async fn contents(app: &App, form: &mut Form, wishes: &Wishes) -> Result<Upload, ApiError> {
    let root = wishes.root();
    let folder = wishes.folder()?;
    let files = app.files();

    let mut upload = files
        .run(Pace::Quick, move |files| files.receive(&root, &folder))
        .await?;
    let mut gathered = Vec::with_capacity(WRITTEN_AT_ONCE);

    loop {
        let piece = form.next_piece().await?;
        let is_last = piece.is_none();

        gathered.extend(piece.unwrap_or_default());

        if is_last || gathered.len() >= WRITTEN_AT_ONCE {
            (upload, gathered) = files
                .run(Pace::Quick, move |_| {
                    upload.write(&gathered)?;
                    gathered.clear();

                    Ok((upload, gathered))
                })
                .await?;
        }

        if is_last {
            return Ok(upload);
        }
    }
}

async fn text(form: &mut Form, field: &'static str) -> Result<String, ApiError> {
    let mut text = Vec::new();

    while let Some(piece) = form.next_piece().await? {
        text.extend(piece);

        if text.len() > LONGEST_FIELD {
            return Err(ApiError::FormFieldTooLong(field));
        }
    }

    String::from_utf8(text)
        .map(|text| text.trim().to_owned())
        .map_err(|_| ApiError::FormFieldNotText(field))
}

fn location(headers: &HeaderMap, root: &str, path: &str) -> String {
    let path = path
        .split('/')
        .map(|name| utf8_percent_encode(name, NOT_IN_A_PATH).to_string())
        .collect::<Vec<_>>()
        .join("/");

    match headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
    {
        Some(host) => format!("http://{host}/server/files/{root}/{path}"),
        None => format!("/server/files/{root}/{path}"),
    }
}
