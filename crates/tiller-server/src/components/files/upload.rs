use axum::{
    Json,
    body::{Body, BodyDataStream},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse as _, Response},
};
use percent_encoding::utf8_percent_encode;
use serde_json::{Map, json};
use tiller_files::{Destination, RelativePath, Upload};
use tiller_protocol::{
    Call as _,
    calls::{files::Uploaded, printer::StartPrint},
};
use tokio::time::timeout;

use super::{DEFAULT_ROOT, announce::announce, download::NOT_IN_A_PATH, metadata::follow};
use crate::{
    ApiError, App, Context,
    caller::Caller,
    files::{GCODES, Pace},
    multipart::Multipart,
};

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

    fn destination(&self, filename: &str) -> Result<Destination, ApiError> {
        Ok(Destination {
            root: self.root(),
            folder: self.folder()?,
            name: RelativePath::parse(filename.trim())?,
            checksum: self.checksum.clone(),
        })
    }

    fn say_where(&self) -> bool {
        self.root.is_some() && self.path.is_some()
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

    let destination = wishes.destination(&filename)?;
    let is_printable = destination.root == GCODES;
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

    follow(&app, &created).await;

    let location = location(&headers, &created.item.root, &created.item.path);
    let is_started = is_printable
        && wishes.print
        && has_started(caller.into_context(), &created.item.path).await;

    let uploaded = Uploaded {
        item: created.item,
        print_started: is_printable.then_some(is_started),
        print_queued: is_printable.then_some(false),
        action: created.action,
    };

    let mut response = (StatusCode::CREATED, Json(uploaded)).into_response();

    if let Ok(location) = HeaderValue::try_from(location) {
        response.headers_mut().insert(header::LOCATION, location);
    }

    Ok(response)
}

async fn has_started(context: Context, file: &str) -> bool {
    let longest = context.app.limits().start_answer;
    let params = Map::from_iter([("filename".to_owned(), json!(file))]);

    let start = tokio::spawn(async move {
        context
            .call(StartPrint::METHOD, params)
            .await
            .inspect_err(|error| tracing::warn!(%error, "an uploaded file was not printed"))
            .is_ok()
    });

    match timeout(longest, start).await {
        Ok(answered) => answered.unwrap_or(false),
        Err(_still_with_klipper) => true,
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

                file = Some((contents(app, form, &wishes, &filename).await?, filename));
            }

            _ => {}
        }
    }

    let (upload, filename) = file.ok_or(ApiError::FilenameOmitted)?;

    Ok((upload, filename, wishes))
}

async fn contents(
    app: &App,
    form: &mut Form,
    wishes: &Wishes,
    filename: &str,
) -> Result<Upload, ApiError> {
    let root = wishes.root();
    let folder = wishes.folder()?;
    let known = wishes
        .say_where()
        .then(|| wishes.destination(filename))
        .transpose()?;
    let files = app.files();

    let mut upload = files
        .run(Pace::Quick, move |files| {
            if let Some(destination) = known {
                files.refuse_upload_over_what_is_in_use(&destination)?;
            }

            files.receive(&root, &folder)
        })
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
