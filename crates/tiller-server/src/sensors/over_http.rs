use hyper::{
    Request, StatusCode,
    header::{ACCEPT, AUTHORIZATION},
};
use tiller_config::{HttpSensor, SensorCredential};

use super::SensorTrouble;
use crate::{Host, Limits, power::basic, way_out::Origin};

const LARGEST_ANSWER: usize = 64 * 1024;

pub async fn ask(
    host: &Host,
    limits: &Limits,
    sensor: &HttpSensor,
) -> Result<Vec<u8>, SensorTrouble> {
    let url = sensor.url.get();
    let mut request = Request::get(url.path_and_query()).header(ACCEPT, "application/json, */*");

    if let Some(credential) = &sensor.credential {
        request = request.header(
            AUTHORIZATION,
            match credential {
                SensorCredential::Login(login) => basic(login),
                SensorCredential::Token(token) => format!("Bearer {}", token.reveal()),
            },
        );
    }

    let answered = host
        .way_out()
        .send(
            &Origin::from(url),
            request,
            Vec::new(),
            LARGEST_ANSWER,
            limits.sensor_answer,
        )
        .await?;

    match answered.status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(SensorTrouble::LoginRefused),
        status if status.is_success() => Ok(answered.body?),
        status => Err(SensorTrouble::Answered(status)),
    }
}
