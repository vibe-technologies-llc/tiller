use std::time::Duration;

use serde::Deserialize;
use tiller_protocol::calls::cameras::{CameraPassword, FrameSize, InputFormat, NetworkCamera};

use crate::{CameraError, Programs, arguments::to_look_at, programs::FFPROBE, words::Secrets};

const LONGEST_LOOK: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NetworkStream {
    pub format: Option<InputFormat>,
    pub size: Option<FrameSize>,
    pub frame_rate: Option<f32>,
}

#[derive(Deserialize)]
struct Told {
    #[serde(default)]
    streams: Vec<ToldStream>,
}

#[derive(Deserialize)]
struct ToldStream {
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    avg_frame_rate: Option<String>,
}

pub fn secrets_of(camera: &NetworkCamera) -> Secrets {
    let password = camera.password.as_ref().map(CameraPassword::reveal);
    let written = camera
        .with_credentials()
        .rsplit_once('@')
        .and_then(|(credentials, _)| credentials.rsplit_once(':'))
        .map(|(_, password)| password.to_owned());

    Secrets::new(
        password
            .map(str::to_owned)
            .into_iter()
            .chain(written.filter(|_| password.is_some())),
    )
}

pub async fn look_at(
    programs: &Programs,
    camera: &NetworkCamera,
) -> Result<NetworkStream, CameraError> {
    let Some(ffprobe) = programs.ffprobe() else {
        return Ok(NetworkStream::default());
    };

    let said = programs
        .ask(
            FFPROBE,
            &ffprobe,
            to_look_at(camera),
            LONGEST_LOOK,
            secrets_of(camera),
        )
        .await?;

    if !said.went_well() {
        return Err(CameraError::NetworkCamera(said.why()));
    }

    Ok(understood(said.text()))
}

fn understood(told: &str) -> NetworkStream {
    let stream = serde_json::from_str::<Told>(told)
        .ok()
        .and_then(|told| told.streams.into_iter().next());

    stream.map_or_default(|stream| NetworkStream {
        format: match stream.codec_name.as_deref() {
            Some("mjpeg") => Some(InputFormat::Mjpeg),
            Some("h264") => Some(InputFormat::H264),
            _ => None,
        },
        size: stream
            .width
            .zip(stream.height)
            .and_then(|(width, height)| FrameSize::new(width, height).ok()),
        frame_rate: stream.avg_frame_rate.as_deref().and_then(quotient),
    })
}

fn quotient(written: &str) -> Option<f32> {
    let (frames, seconds) = written.split_once('/')?;

    let quotient = frames.parse::<f32>().ok()? / seconds.parse::<f32>().ok()?;

    (quotient.is_finite() && quotient > 0.0).then_some(quotient)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_camera_sends_is_read_out_of_ffprobes_answer() {
        let told = r#"{"streams": [{"codec_name": "h264", "width": 1920, "height": 1080,
            "avg_frame_rate": "25/1"}]}"#;

        assert_eq!(
            understood(told),
            NetworkStream {
                format: Some(InputFormat::H264),
                size: FrameSize::new(1920, 1080).ok(),
                frame_rate: Some(25.0),
            }
        );
        assert_eq!(understood(r#"{"streams": []}"#), NetworkStream::default());
        assert_eq!(quotient("0/0"), None);
    }
}
