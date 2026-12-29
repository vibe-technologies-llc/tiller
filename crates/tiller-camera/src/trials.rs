use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use tiller_protocol::calls::cameras::{Encoder, EncoderDevice, EncoderOffer};
use tokio::sync::Mutex;

use crate::{
    CameraError, Programs,
    arguments::{name_in_ffmpeg, to_try},
    choice::{offer_of, size_of},
    plan::{Encoding, Rate},
    programs::FFMPEG,
    words::Secrets,
};

const RENDER_DEVICES: &str = "dev/dri";
const ABOUT_RENDER_DEVICES: &str = "sys/class/drm";
const VIDEO_DEVICES: &str = "sys/class/video4linux";
const DRIVER_OF_NVIDIA: [&str; 3] = ["dev/nvidiactl", "dev/dxg", "sys/module/nvidia"];
const INTEL: &str = "0x8086";
const BOOT: &str = "proc/sys/kernel/random/boot_id";
const SIZE_OF_A_TRIAL: (u32, u32) = (640, 480);
const LONGEST_LISTING: Duration = Duration::from_secs(10);

const NOT_BUILT_IN: &str = "this ffmpeg was built without it";
const NO_RENDER_DEVICE: &str = "this computer has no graphics device that can be used (/dev/dri)";
const NO_INTEL_GRAPHICS: &str = "this computer has no Intel graphics that can be used";
const NO_NVIDIA_GRAPHICS: &str = "this computer has no NVIDIA graphics that can be used";
const NO_BOARD_ENCODER: &str = "this board has no encoder of its own";
const WROTE_NOTHING: &str = "it gave no video";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct Stamp {
    ffmpeg: PathBuf,
    bytes: u64,
    changed: u64,
    boot: Option<String>,
    render_devices: Vec<String>,
}

struct Found {
    stamp: Stamp,
    built_in: Option<String>,
    offers: Vec<EncoderOffer>,
}

impl Found {
    fn offer(&self, encoder: Encoder) -> Option<&EncoderOffer> {
        self.offers.iter().find(|offer| offer.encoder == encoder)
    }

    fn complete(&self) -> Option<Vec<EncoderOffer>> {
        Encoder::ALL
            .into_iter()
            .map(|encoder| self.offer(encoder).cloned())
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct TrialOutcomes {
    stamp: Stamp,
    encoders: Vec<EncoderOffer>,
}

pub struct Trials {
    programs: Programs,
    root: PathBuf,
    within: Duration,
    known: RwLock<Option<TrialOutcomes>>,
    so_far: RwLock<Option<TrialOutcomes>>,
    turn: Mutex<Option<Found>>,
}

impl Trials {
    pub fn new(
        programs: Programs,
        root: impl Into<PathBuf>,
        within: Duration,
        known: Option<TrialOutcomes>,
    ) -> Self {
        Self {
            programs,
            root: root.into(),
            within,
            known: RwLock::new(known),
            so_far: RwLock::default(),
            turn: Mutex::default(),
        }
    }

    pub fn known(&self) -> Option<Vec<EncoderOffer>> {
        let stamp = self.stamp().ok()?;

        self.known
            .read()
            .as_ref()
            .filter(|known| known.stamp == stamp)
            .map(|known| known.encoders.clone())
    }

    pub fn known_about(&self, encoder: Encoder) -> Option<EncoderOffer> {
        let stamp = self.stamp().ok()?;

        [&self.so_far, &self.known]
            .into_iter()
            .find_map(|outcomes| {
                outcomes
                    .read()
                    .as_ref()
                    .filter(|outcomes| outcomes.stamp == stamp)?
                    .encoders
                    .iter()
                    .find(|offer| offer.encoder == encoder)
                    .cloned()
            })
    }

    pub fn outcomes(&self) -> Option<TrialOutcomes> {
        self.known.read().clone()
    }

    pub async fn find_out(&self, again: bool) -> Result<Vec<EncoderOffer>, CameraError> {
        let mut found = self.turn.lock().await;

        if again {
            *self.so_far.write() = None;
            *found = Some(Found {
                stamp: self.stamp()?,
                built_in: None,
                offers: Vec::new(),
            });
        } else if let Some(known) = self.known() {
            return Ok(known);
        }

        let mut encoders = Vec::new();

        for encoder in Encoder::ALL {
            encoders.push(self.found_or_tried(&mut found, encoder).await?);
        }

        Ok(encoders)
    }

    pub async fn about(&self, encoder: Encoder) -> Result<EncoderOffer, CameraError> {
        let mut found = self.turn.lock().await;

        self.found_or_tried(&mut found, encoder).await
    }

    async fn found_or_tried(
        &self,
        memory: &mut Option<Found>,
        encoder: Encoder,
    ) -> Result<EncoderOffer, CameraError> {
        let stamp = self.stamp()?;

        memory.take_if(|found| found.stamp != stamp);

        let found = memory.get_or_insert_with(|| self.found_before(stamp));

        if let Some(offer) = found.offer(encoder) {
            return Ok(offer.clone());
        }

        let built_in = match &found.built_in {
            Some(built_in) => built_in,
            None => found.built_in.insert(self.built_in().await?),
        };

        let offer = if built_in.lines().any(|line| names(line, encoder)) {
            self.tried(encoder, &found.stamp.render_devices).await?
        } else {
            refused(encoder, NOT_BUILT_IN)
        };

        tracing::info!(
            ?encoder,
            works = offer.works,
            why_not = offer.why_not,
            "tried an encoder"
        );
        found.offers.push(offer.clone());
        *self.so_far.write() = Some(TrialOutcomes {
            stamp: found.stamp.clone(),
            encoders: found.offers.clone(),
        });

        if let Some(encoders) = found.complete() {
            *self.known.write() = Some(TrialOutcomes {
                stamp: found.stamp.clone(),
                encoders,
            });
        }

        Ok(offer)
    }

    fn found_before(&self, stamp: Stamp) -> Found {
        let offers = self
            .known
            .read()
            .as_ref()
            .filter(|known| known.stamp == stamp)
            .map_or_default(|known| known.encoders.clone());

        Found {
            stamp,
            built_in: None,
            offers,
        }
    }

    async fn built_in(&self) -> Result<String, CameraError> {
        let said = self
            .programs
            .ask(
                FFMPEG,
                &self.programs.ffmpeg()?,
                vec!["-hide_banner".into(), "-encoders".into()],
                LONGEST_LISTING,
                Secrets::default(),
            )
            .await?;

        if said.went_well() {
            Ok(said.text().to_owned())
        } else {
            Err(CameraError::Ended(said.why()))
        }
    }

    async fn tried(
        &self,
        encoder: Encoder,
        render_devices: &[String],
    ) -> Result<EncoderOffer, CameraError> {
        match encoder {
            Encoder::Vaapi => self.tried_on_each(encoder, render_devices).await,

            Encoder::QuickSync if !self.has_graphics_of_intel(render_devices) => {
                Ok(refused(encoder, NO_INTEL_GRAPHICS))
            }

            Encoder::Nvenc if !self.has_the_driver_of_nvidia() => {
                Ok(refused(encoder, NO_NVIDIA_GRAPHICS))
            }

            Encoder::V4l2 if !self.has_an_encoder_of_its_own() => {
                Ok(refused(encoder, NO_BOARD_ENCODER))
            }

            _ => {
                let why_not = self.why_it_does_not_work(encoder, None).await?;

                Ok(EncoderOffer {
                    works: why_not.is_none(),
                    why_not,
                    ..offer_of(encoder)
                })
            }
        }
    }

    async fn tried_on_each(
        &self,
        encoder: Encoder,
        paths: &[String],
    ) -> Result<EncoderOffer, CameraError> {
        let mut devices = Vec::new();

        for path in paths {
            let why_not = self
                .why_it_does_not_work(encoder, Some(path.clone()))
                .await?;

            devices.push(EncoderDevice {
                name: self.name_of_render_device(path),
                path: path.clone(),
                works: why_not.is_none(),
                why_not,
            });
        }

        let works = devices.iter().any(|device| device.works);
        let why_not = devices
            .iter()
            .find_map(|device| device.why_not.clone())
            .unwrap_or_else(|| NO_RENDER_DEVICE.to_owned());

        Ok(EncoderOffer {
            works,
            why_not: (!works).then_some(why_not),
            devices,
            ..offer_of(encoder)
        })
    }

    async fn why_it_does_not_work(
        &self,
        encoder: Encoder,
        device: Option<String>,
    ) -> Result<Option<String>, CameraError> {
        let encoding = Encoding {
            encoder,
            device,
            size: None,
            frame_rate: 15,
            rate: Rate::Kilobits(1000),
            frames_between_keyframes: 30,
            preset: None,
            profile: None,
            threads: 1,
        };

        let said = self
            .programs
            .ask(
                FFMPEG,
                &self.programs.ffmpeg()?,
                to_try(&encoding, size_of(SIZE_OF_A_TRIAL)),
                self.within,
                Secrets::default(),
            )
            .await?;

        Ok(if !said.went_well() {
            Some(said.why())
        } else if said.output.is_empty() {
            Some(WROTE_NOTHING.to_owned())
        } else {
            None
        })
    }

    fn stamp(&self) -> Result<Stamp, CameraError> {
        let ffmpeg = self.programs.ffmpeg()?;
        let about = fs::metadata(&ffmpeg).map_err(|source| CameraError::NotStarted {
            program: FFMPEG,
            source,
        })?;
        let changed = about
            .modified()
            .ok()
            .and_then(|changed| changed.duration_since(UNIX_EPOCH).ok());

        Ok(Stamp {
            ffmpeg,
            bytes: about.len(),
            changed: changed.unwrap_or_default().as_secs(),
            boot: self.line(BOOT),
            render_devices: names_in(&self.root.join(RENDER_DEVICES))
                .unwrap_or_default()
                .into_iter()
                .filter(|name| name.starts_with("renderD"))
                .map(|name| format!("/{RENDER_DEVICES}/{name}"))
                .collect(),
        })
    }

    fn has_an_encoder_of_its_own(&self) -> bool {
        names_in(&self.root.join(VIDEO_DEVICES))
            .unwrap_or_default()
            .iter()
            .filter_map(|device| self.line(&format!("{VIDEO_DEVICES}/{device}/name")))
            .any(|name| is_an_encoder(&name))
    }

    fn has_graphics_of_intel(&self, render_devices: &[String]) -> bool {
        render_devices
            .iter()
            .any(|path| self.vendor_of(path).as_deref() == Some(INTEL))
    }

    fn has_the_driver_of_nvidia(&self) -> bool {
        DRIVER_OF_NVIDIA
            .iter()
            .any(|sign| self.root.join(sign).exists())
    }

    fn vendor_of(&self, render_device: &str) -> Option<String> {
        let name = name_of_the_file(render_device);

        self.line(&format!("{ABOUT_RENDER_DEVICES}/{name}/device/vendor"))
    }

    fn name_of_render_device(&self, path: &str) -> String {
        let name = name_of_the_file(path);

        let maker = match self.vendor_of(path).as_deref() {
            Some("0x1002") => "AMD",
            Some(INTEL) => "Intel",
            Some("0x10de") => "NVIDIA",
            _ => return name.to_owned(),
        };

        format!("{maker} ({name})")
    }

    fn line(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.root.join(path))
            .ok()
            .map(|line| line.trim().to_owned())
    }
}

fn name_of_the_file(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn is_an_encoder(name: &str) -> bool {
    name.to_ascii_lowercase()
        .split(|sign: char| !sign.is_ascii_alphanumeric())
        .any(|word| matches!(word, "enc" | "encode" | "encoder" | "rkvenc" | "venc"))
}

fn names(line: &str, encoder: Encoder) -> bool {
    line.split_ascii_whitespace().nth(1) == Some(name_in_ffmpeg(encoder))
}

fn refused(encoder: Encoder, why: &str) -> EncoderOffer {
    EncoderOffer {
        why_not: Some(why.to_owned()),
        ..offer_of(encoder)
    }
}

fn names_in(folder: &Path) -> io::Result<Vec<String>> {
    let mut names = fs::read_dir(folder)?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect::<Vec<_>>();

    names.sort_unstable();

    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_is_not_taken_for_the_encoder_of_a_board() {
        for encoder in [
            "bcm2835-codec-encode",
            "rockchip,rk3568-vepu-enc",
            "mtk-vcodec-enc",
        ] {
            assert!(is_an_encoder(encoder), "{encoder}");
        }

        for other in [
            "USB2.0 FHD UVC WebCam: USB2.0 F",
            "Encore Camera",
            "bcm2835-codec-decode",
        ] {
            assert!(!is_an_encoder(other), "{other}");
        }
    }
}
