use std::{
    fs::{self, File},
    path::Path,
    process::Command,
    sync::Arc,
};

use bytes::Bytes;
use tiller_camera::{
    Bounds, CameraError, Cameras, Film, Finder, Programs, Trials, Turned, encoder_for_a_film,
    size_of_a_picture, turns_for_a_film,
};
use tiller_protocol::calls::{
    cameras::{Encoder, FrameSize},
    webcams::Rotation,
};

use crate::{
    PATIENCE,
    ffmpeg::install_ffmpeg,
    pretend::{Plugged, bounds, programs_in, real_programs, test_picture},
    soon,
};

const ON_ITS_SIDE: Turned = Turned {
    rotation: Rotation::Clockwise,
    flip_horizontal: false,
    flip_vertical: true,
};

fn picture_of(folder: &Path) -> Vec<u8> {
    fs::read(folder.join("picture")).unwrap()
}

fn film_of(picture: &[u8], encoder: (Encoder, Option<String>)) -> Film {
    Film::of(picture, encoder, ON_ITS_SIDE, 10, 23, 4).unwrap()
}

fn output_at(path: &Path) -> File {
    File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(path)
        .unwrap()
}

#[tokio::test]
async fn a_film_is_given_its_pictures_one_after_another() {
    let folder = tempfile::tempdir().unwrap();

    install_ffmpeg(folder.path());

    let programs = programs_in(folder.path());
    let picture = picture_of(folder.path());
    let into = folder.path().join("film");
    let output = output_at(&into);

    let film = film_of(&picture, (Encoder::X264, None));
    let mut filming = film.begin(&programs, &output).unwrap();

    assert_eq!(film.size, FrameSize::new(240, 320).unwrap());

    for _ in 0..3 {
        filming.add(&picture, &bounds()).await.unwrap();
    }

    filming.finish(&bounds()).await.unwrap();

    assert_eq!(fs::read(&into).unwrap(), picture.repeat(3));

    let called = fs::read_to_string(folder.path().join("calls")).unwrap();

    for expected in [
        "-protocol_whitelist pipe",
        "transpose=clock,vflip,scale=w=240:h=320",
        "format=yuv420p",
        "+faststart",
        "/proc/self/fd/",
    ] {
        assert!(called.contains(expected), "{called}");
    }
}

#[tokio::test]
async fn a_film_that_fails_says_why_in_the_words_of_ffmpeg() {
    let folder = tempfile::tempdir().unwrap();

    install_ffmpeg(folder.path());
    fs::write(folder.path().join("film_fails"), "[x @ 0x5] Out of paper\n").unwrap();

    let programs = programs_in(folder.path());
    let picture = picture_of(folder.path());
    let film = film_of(&picture, (Encoder::X264, None));

    let output = output_at(&folder.path().join("film"));

    let mut filming = film.begin(&programs, &output).unwrap();

    let refused = async {
        loop {
            filming.add(&picture, &bounds()).await?;
        }
    };
    let refused: Result<(), CameraError> = soon(refused).await;

    assert_eq!(refused.unwrap_err().to_string(), "Out of paper");
}

#[tokio::test]
async fn without_ffmpeg_a_film_is_not_begun_but_an_upright_picture_stays_as_it_is() {
    let nothing = Programs::in_folders([]);
    let folder = tempfile::tempdir().unwrap();

    install_ffmpeg(folder.path());

    let picture = Bytes::from(picture_of(folder.path()));
    let film = film_of(&picture, (Encoder::X264, None));

    let output = output_at(&folder.path().join("film"));

    assert!(matches!(
        film.begin(&nothing, &output),
        Err(CameraError::FfmpegMissing)
    ));
    assert_eq!(
        nothing
            .turn(picture.clone(), Turned::default(), &bounds())
            .await
            .unwrap(),
        picture
    );
}

#[tokio::test]
async fn the_real_ffmpeg_makes_a_video_a_browser_plays() {
    let programs = real_programs();
    let folder = tempfile::tempdir().unwrap();

    let Some(ffprobe) = programs.ffprobe().filter(|_| programs.ffmpeg().is_ok()) else {
        eprintln!("skipped: there is no ffmpeg here");
        return;
    };

    let cameras = Cameras::new(
        programs.clone(),
        Arc::new(Plugged::default()) as Arc<dyn Finder>,
        Trials::new(programs.clone(), folder.path(), PATIENCE, None),
        Bounds::default(),
        4,
    );
    let mut settings = test_picture();

    settings.size = Some(FrameSize::new(322, 240).unwrap());
    cameras.keep([("one".to_owned(), settings)].into());

    let offers = soon(cameras.trials().find_out(false)).await.unwrap();
    let mut viewer = cameras.pictures("one").unwrap();

    let encoders = turns_for_a_film(None).into_iter().filter_map(|turns| {
        turns.into_iter().find_map(|turn| {
            offers
                .iter()
                .filter(|offer| offer.encoder == turn)
                .find_map(|offer| encoder_for_a_film(None, offer))
        })
    });

    for (index, encoder) in encoders.enumerate() {
        let into = folder.path().join(format!("film-{index}"));
        let output = output_at(&into);
        let picture = soon(viewer.next()).await.unwrap().jpeg;
        let film = film_of(&picture, encoder.clone());

        let mut filming = film.begin(&programs, &output).unwrap();

        for _ in 0..15 {
            soon(filming.add(&picture, &bounds())).await.unwrap();
        }

        soon(filming.finish(&Bounds::default())).await.unwrap();

        let told = Command::new(&ffprobe)
            .args(["-v", "error", "-count_frames", "-show_entries"])
            .arg("stream=codec_name,width,height,pix_fmt,nb_read_frames,r_frame_rate,color_space")
            .args(["-of", "default=noprint_wrappers=1"])
            .arg(&into)
            .output()
            .unwrap();
        let told = String::from_utf8(told.stdout).unwrap();
        let written = fs::read(&into).unwrap();
        let place_of = |part: &[u8]| {
            written
                .windows(4)
                .position(|window| window == part)
                .unwrap()
        };

        for expected in [
            "codec_name=h264",
            "width=240",
            "height=322",
            "pix_fmt=yuv420p",
            "color_space=bt709",
            "r_frame_rate=10/1",
            "nb_read_frames=15",
        ] {
            assert!(
                told.lines().any(|line| line == expected),
                "{encoder:?}: {told}"
            );
        }

        assert!(place_of(b"moov") < place_of(b"mdat"));

        let turned = soon(programs.turn(picture, ON_ITS_SIDE, &Bounds::default()))
            .await
            .unwrap();

        assert_eq!(size_of_a_picture(&turned), Some((240, 322)));
    }
}
