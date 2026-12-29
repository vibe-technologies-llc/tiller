use std::{fs, path::Path, time::Duration};

use serde_json::{Value, json};
use tokio::time::{sleep, timeout};

use super::{Filmed, limits};
use crate::{ffmpeg::install_ffmpeg, files::printer::PATIENCE};

const ALL_BUILT_IN: &str = " V....D libx264 x264\n V....D libopenh264 OpenH264\n \
     V....D h264_nvenc NVENC\n V....D h264_qsv Quick Sync\n";
const OPTIONS: &str = "tiller.cameras.options";

fn install_graphics(root: &Path) {
    let about = root.join("sys/class/drm/renderD128/device");

    fs::create_dir_all(root.join("dev/dri")).unwrap();
    fs::create_dir_all(&about).unwrap();
    fs::write(root.join("dev/dri/renderD128"), "").unwrap();
    fs::write(about.join("vendor"), "0x8086\n").unwrap();
    fs::write(root.join("dev/nvidiactl"), "").unwrap();
}

impl Filmed {
    async fn with_every_encoder(broken: &str) -> Self {
        let programs = tempfile::tempdir().unwrap();

        install_ffmpeg(programs.path());
        install_graphics(&programs.path().join("computer"));

        let mut filmed = Self::start_with(programs, limits())
            .await
            .with_a_camera()
            .await;

        filmed.changes(json!({"enabled": true})).await;
        filmed.changes(json!({"duplicatelastframe": 0})).await;

        filmed.films("encoders", ALL_BUILT_IN);
        filmed.films("broken", broken);
        filmed
    }

    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.programs.path().join("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn codecs_of(&self, is_of_the_kind: &str) -> Vec<String> {
        self.calls()
            .iter()
            .filter(|call| call.contains(is_of_the_kind))
            .filter_map(|call| {
                let (_, after) = call.rsplit_once(" -c:v ")?;

                after.split_ascii_whitespace().next().map(str::to_owned)
            })
            .collect()
    }

    fn tried(&self) -> Vec<String> {
        self.codecs_of("-frames:v")
    }

    fn filmed_with(&self) -> Vec<String> {
        self.codecs_of("+faststart")
    }

    fn listings(&self) -> usize {
        self.calls()
            .iter()
            .filter(|call| call.contains("-encoders"))
            .count()
    }

    async fn prints_and_gets_its_video(&mut self) {
        self.prints_it_all().await;
        self.hears_render("success").await;
    }

    async fn chooses(&mut self, encoder: &str) {
        let mut listed = self.asks("tiller.cameras.list", json!({})).await;

        let camera = &mut listed["cameras"][0];
        let uid = camera["uid"].take();
        let mut settings = camera["settings"].take();

        settings["video"]["encoder"] = json!(encoder);
        self.asks(
            "tiller.cameras.save",
            json!({"uid": uid, "settings": settings}),
        )
        .await;
    }

    async fn kept_encoders(&mut self) -> Value {
        let kept = async {
            loop {
                let id = self
                    .client
                    .send(
                        "server.database.get_item",
                        json!({"namespace": "tiller", "key": "encoders"}),
                    )
                    .await;

                let answered = loop {
                    let message = self.client.receive().await;

                    if message["id"] == id {
                        break message;
                    }
                };

                if answered["error"].is_null() {
                    return answered["result"]["value"]["encoders"].clone();
                }

                sleep(Duration::from_millis(5)).await;
            }
        };

        timeout(PATIENCE, kept).await.unwrap()
    }
}

#[tokio::test]
async fn a_render_tries_encoders_only_up_to_the_first_that_works() {
    let mut filmed = Filmed::with_every_encoder("h264_qsv").await;

    filmed.prints_and_gets_its_video().await;

    assert_eq!(filmed.tried(), ["h264_qsv", "h264_nvenc"]);
    assert_eq!(filmed.filmed_with(), ["h264_nvenc"]);
    assert_eq!(filmed.listings(), 1);
}

#[tokio::test]
async fn an_encoder_whose_film_fails_is_followed_by_the_next() {
    let mut filmed = Filmed::with_every_encoder("").await;

    filmed.films("film_broken", "h264_qsv");
    filmed.prints_and_gets_its_video().await;

    assert_eq!(filmed.tried(), ["h264_qsv", "libx264"]);
    assert_eq!(filmed.filmed_with(), ["h264_qsv", "libx264"]);
}

#[tokio::test]
async fn the_cameras_chosen_encoder_is_tried_first() {
    let mut filmed = Filmed::with_every_encoder("").await;

    filmed.chooses("nvenc").await;
    filmed.prints_and_gets_its_video().await;

    assert_eq!(filmed.tried(), ["h264_nvenc"]);
    assert_eq!(filmed.filmed_with(), ["h264_nvenc"]);
}

#[tokio::test]
async fn a_chosen_encoder_that_does_not_work_gives_way_to_the_others_and_is_tried_once() {
    let mut filmed = Filmed::with_every_encoder("h264_nvenc").await;

    filmed.chooses("nvenc").await;
    filmed.prints_and_gets_its_video().await;

    assert_eq!(filmed.tried(), ["h264_nvenc", "h264_qsv"]);
    assert_eq!(filmed.filmed_with(), ["h264_qsv"]);
}

#[tokio::test]
async fn a_render_with_no_working_encoder_tries_them_all_and_says_there_is_none() {
    let mut filmed = Filmed::with_every_encoder("h264_qsv h264_nvenc libx264 libopenh264").await;

    filmed.prints_it_all().await;

    let failed = filmed.hears_render("error").await;

    assert!(
        failed["msg"].as_str().unwrap().contains("encoder"),
        "{failed}"
    );
    assert_eq!(
        filmed.tried(),
        ["h264_qsv", "h264_nvenc", "libx264", "libopenh264"]
    );
    assert_eq!(filmed.filmed_with(), Vec::<String>::new());
}

#[tokio::test]
async fn with_every_encoder_known_a_render_tries_nothing() {
    let mut filmed = Filmed::with_every_encoder("h264_qsv").await;

    filmed.asks(OPTIONS, json!({})).await;
    filmed.kept_encoders().await;

    let mut filmed = filmed.restarted_with(limits()).await;

    let before = (filmed.tried(), filmed.listings());

    filmed.prints_and_gets_its_video().await;

    assert_eq!((filmed.tried(), filmed.listings()), before);
    assert_eq!(filmed.filmed_with(), ["h264_nvenc"]);
}

#[tokio::test]
async fn opening_the_cameras_settings_after_a_render_tries_only_the_rest() {
    let mut filmed = Filmed::with_every_encoder("h264_qsv").await;

    filmed.prints_and_gets_its_video().await;

    let options = filmed.asks(OPTIONS, json!({})).await;

    assert_eq!(
        filmed.tried(),
        ["h264_qsv", "h264_nvenc", "libx264", "libopenh264"]
    );
    assert_eq!(filmed.listings(), 1);
    assert_eq!(filmed.kept_encoders().await, options["encoders"]);
    assert_eq!(options["encoders"].as_array().unwrap().len(), 6);
}

#[tokio::test]
async fn asked_to_try_again_every_encoder_is_tried_anew() {
    let mut filmed = Filmed::with_every_encoder("h264_qsv").await;

    filmed.prints_and_gets_its_video().await;
    filmed
        .asks(OPTIONS, json!({"try_encoders_again": true}))
        .await;

    assert_eq!(
        filmed.tried(),
        [
            "h264_qsv",
            "h264_nvenc",
            "h264_qsv",
            "h264_nvenc",
            "libx264",
            "libopenh264"
        ]
    );
    assert_eq!(filmed.listings(), 2);
}

#[tokio::test]
async fn an_ffmpeg_that_changed_is_asked_and_tried_anew() {
    let mut filmed = Filmed::with_every_encoder("h264_qsv").await;

    filmed.prints_and_gets_its_video().await;

    let program = filmed.programs.path().join("ffmpeg");
    let mut script = fs::read(&program).unwrap();

    script.push(b'\n');
    fs::write(program, script).unwrap();

    filmed.prints_and_gets_its_video().await;

    assert_eq!(
        filmed.tried(),
        ["h264_qsv", "h264_nvenc", "h264_qsv", "h264_nvenc"]
    );
    assert_eq!(filmed.listings(), 2);
}
