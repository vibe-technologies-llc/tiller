use axum::http::{Request, StatusCode, header};
use serde::Deserialize;
use tiller_config::ReleaseAddress;

use super::looking::SeenRelease;
use crate::{
    App,
    api_error::in_full,
    way_out::{Origin, WayOutError},
};

const LONGEST_VERSION: usize = 64;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

pub(super) async fn newest(app: &App, address: &ReleaseAddress) -> SeenRelease {
    match ask(app, address).await {
        Ok(body) => match serde_json::from_slice::<Release>(&body) {
            Ok(release) if is_a_version(&release.tag_name) => SeenRelease {
                version: release.tag_name,
                trouble: String::new(),
            },
            _ => trouble("it told of no version"),
        },
        Err(error) => trouble(&in_full(&error)),
    }
}

fn trouble(why: &str) -> SeenRelease {
    SeenRelease {
        version: String::new(),
        trouble: format!("the newest release of tiller is not known: {why}"),
    }
}

async fn ask(app: &App, address: &ReleaseAddress) -> Result<Vec<u8>, WayOutError> {
    let request =
        Request::get(address.url().path_and_query()).header(header::ACCEPT, "application/json");
    let limits = &app.limits().updates;

    let answered = app
        .host()
        .way_out()
        .send(
            &Origin::from(address.url()),
            request,
            Vec::new(),
            limits.release_bytes,
            limits.release_answer,
        )
        .await?;

    if answered.status == StatusCode::OK {
        answered.body
    } else {
        Err(WayOutError::Refused(answered.status))
    }
}

fn is_a_version(tag: &str) -> bool {
    (1..=LONGEST_VERSION).contains(&tag.len())
        && tag
            .bytes()
            .all(|sign| sign.is_ascii_alphanumeric() || b".-_+".contains(&sign))
}
