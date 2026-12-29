mod ffmpeg;
mod film;
mod pretend;

use std::{
    env, fs,
    os::unix::ffi::OsStrExt as _,
    path::Path,
    process::Command,
    sync::Arc,
    thread::sleep,
    time::{Duration, Instant},
};

use tiller_camera::{Bounds, CameraError, Cameras, Finder, Programs, Trials, VideoPiece};
use tiller_protocol::calls::cameras::{
    CameraPhase, CameraSource, Encoder, EncoderOffer, InputFormat, Making,
};
use tokio::time::timeout;

use self::{
    ffmpeg::install_ffmpeg,
    pretend::{
        INTEL, Plugged, Pretend, bounds, device, install_driver_of_nvidia, install_graphics,
        install_rpicam, is_running, processes_started_in, programs_in, raspberry_pi, real_programs,
        test_picture,
    },
};

const PATIENCE: Duration = Duration::from_secs(20);
const FOLDER_OF_ONE_TO_BE_KILLED: &str = "TILLER_CAMERA_TEST_TO_BE_KILLED";

async fn soon<T>(what: impl Future<Output = T>) -> T {
    timeout(PATIENCE, what).await.expect("it takes too long")
}

async fn until_ended(process: u32) {
    soon(async {
        while is_running(process) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
}

fn process_running_from(folder: &Path) -> Option<u32> {
    let program = folder.join("ffmpeg");
    let program = program.as_os_str().as_bytes();

    fs::read_dir("/proc").unwrap().find_map(|entry| {
        let process = entry.ok()?.file_name().to_str()?.parse().ok()?;
        let command = fs::read(format!("/proc/{process}/cmdline")).ok()?;

        command
            .split(|byte| *byte == 0)
            .any(|word| word == program)
            .then_some(process)
    })
}

#[tokio::test]
async fn one_program_serves_every_viewer_and_ends_after_the_last() {
    let pretend = Pretend::with(bounds(), test_picture());

    assert_eq!(pretend.cameras.standing("one").phase, CameraPhase::Resting);
    assert_eq!(pretend.started(), [0; 0]);

    let mut viewers = [(); 3].map(|()| pretend.cameras.pictures("one").unwrap());

    for viewer in &mut viewers {
        assert!(soon(viewer.next()).await.is_some());
    }

    let standing = pretend.until_it_is(CameraPhase::Live).await;
    let [process] = pretend.started()[..] else {
        panic!("{:?}", pretend.started());
    };

    assert_eq!(standing.viewers, 3);
    assert_eq!(standing.running.unwrap().pictures, Some(Making::Made));

    drop(viewers);
    pretend.until_it_is(CameraPhase::Resting).await;
    until_ended(process).await;

    assert_eq!(pretend.started().len(), 1);
}

#[tokio::test]
async fn a_program_of_a_camera_runs_at_the_lowest_priority() {
    let folder = tempfile::tempdir().unwrap();

    install_ffmpeg(folder.path());

    let programs = Programs::in_folders([folder.path().to_owned()]);
    let cameras = Cameras::new(
        programs.clone(),
        Arc::new(Plugged::default()) as Arc<dyn Finder>,
        Trials::new(programs, folder.path().join("nothing"), PATIENCE, None),
        bounds(),
        4,
    );

    cameras.keep([("one".to_owned(), test_picture())].into());

    let _viewer = cameras.pictures("one").unwrap();
    let process = soon(async {
        loop {
            if let Some(process) = process_running_from(folder.path()) {
                break process;
            }

            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
    let about = fs::read_to_string(format!("/proc/{process}/stat")).unwrap();

    assert_eq!(about.split(' ').nth(18), Some("19"));
}

#[tokio::test]
async fn two_programs_of_one_camera_both_put_their_groups_at_the_lowest_priority() {
    const OWN_GROUP: &str = "/proc/self/autogroup";

    if !Path::new(OWN_GROUP).exists() {
        return;
    }

    let folder = tempfile::tempdir().unwrap();

    install_ffmpeg(folder.path());
    install_rpicam(folder.path());

    let programs = Programs::in_folders([folder.path().to_owned()]);
    let cameras = Cameras::new(
        programs.clone(),
        Arc::new(Plugged::default()) as Arc<dyn Finder>,
        Trials::new(programs, folder.path().join("nothing"), PATIENCE, None),
        bounds(),
        4,
    );

    cameras.keep([("one".to_owned(), raspberry_pi())].into());

    let _viewer = cameras.pictures("one").unwrap();

    soon(async {
        while groups_at_the_lowest_priority(folder.path()) < 2 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
}

fn groups_at_the_lowest_priority(folder: &Path) -> usize {
    processes_started_in(folder)
        .into_iter()
        .filter_map(|process| fs::read_to_string(format!("/proc/{process}/autogroup")).ok())
        .filter(|group| group.trim_end().ends_with(" nice 19"))
        .count()
}

#[tokio::test]
async fn who_comes_back_soon_finds_the_camera_still_on() {
    let bounds = Bounds {
        linger: Duration::from_secs(60),
        ..bounds()
    };
    let pretend = Pretend::with(bounds, test_picture());

    for _ in 0..3 {
        let mut viewer = pretend.cameras.pictures("one").unwrap();

        assert!(soon(viewer.next()).await.is_some());
    }

    assert_eq!(pretend.started().len(), 1);
}

#[tokio::test]
async fn a_slow_viewer_slows_nobody_and_goes_on_with_a_whole_picture() {
    let bounds = Bounds {
        fragments_waiting: 4,
        ..bounds()
    };
    let pretend = Pretend::with(bounds, test_picture());

    let mut slow = pretend.cameras.video("one").unwrap();
    let mut slow_pictures = pretend.cameras.pictures("one").unwrap();
    let mut quick = pretend.cameras.video("one").unwrap();

    assert!(matches!(
        soon(slow.next()).await,
        Some(VideoPiece::Begins { .. })
    ));

    for _ in 0..30 {
        assert!(soon(quick.next()).await.is_some());
    }

    let newest = soon(slow_pictures.next()).await.unwrap();
    let number = str::from_utf8(&newest.jpeg[21..]).unwrap();

    assert!(number.parse::<u32>().unwrap() >= 20, "{number}");
    assert!(matches!(
        soon(slow.next()).await,
        Some(VideoPiece::Fragment {
            is_keyframe: true,
            ..
        })
    ));
    assert_eq!(pretend.until(|now| now.viewers == 3).await.viewers, 3);
}

#[tokio::test]
async fn a_program_that_crashes_is_told_and_started_again() {
    let pretend = Pretend::with(bounds(), test_picture());
    let mut viewer = pretend.cameras.pictures("one").unwrap();

    assert!(soon(viewer.next()).await.is_some());

    pretend.put("crash", "[in#0 @ 0x5] The bed is on fire\n");

    let standing = pretend.until_it_is(CameraPhase::TryingAgain).await;

    assert_eq!(standing.trouble.as_deref(), Some("The bed is on fire"));
    assert_eq!(standing.viewers, 1);

    pretend.take_away("crash");
    pretend.until_it_is(CameraPhase::Live).await;

    assert!(soon(viewer.next()).await.is_some());
    assert!(pretend.started().len() >= 2);
}

#[tokio::test]
async fn a_program_that_gives_nothing_any_more_is_replaced() {
    let bounds = Bounds {
        next_frame: Duration::from_millis(500),
        ..bounds()
    };
    let pretend = Pretend::with(bounds, test_picture());
    let mut viewer = pretend.cameras.pictures("one").unwrap();

    assert!(soon(viewer.next()).await.is_some());

    pretend.put("stuck", "");

    let standing = pretend.until_it_is(CameraPhase::TryingAgain).await;

    assert_eq!(standing.trouble, Some(CameraError::Stuck.to_string()));

    until_ended(pretend.started()[0]).await;
}

#[tokio::test]
async fn a_camera_that_is_unplugged_comes_back_when_it_is_plugged_in() {
    let mut settings = device("/dev/v4l/by-id/bed");

    settings.controls = [("brightness".to_owned(), 3)].into();

    let pretend = Pretend::with(bounds(), settings.clone());
    let mut viewer = pretend.cameras.pictures("one").unwrap();
    let standing = pretend.until_it_is(CameraPhase::TryingAgain).await;

    assert_eq!(standing.trouble, Some(CameraError::Unplugged.to_string()));
    assert!(matches!(
        pretend.cameras.snapshot("one").await,
        Err(CameraError::Ended(why)) if why == CameraError::Unplugged.to_string()
    ));

    pretend.plug_in("/dev/v4l/by-id/bed", InputFormat::Mjpeg);

    assert!(soon(viewer.next()).await.is_some());

    let running = pretend.until_it_is(CameraPhase::Live).await.running;

    assert_eq!(running.unwrap().pictures, Some(Making::Untouched));

    settings.controls = [("contrast".to_owned(), 1)].into();
    pretend.keep(settings);
    soon(async {
        while pretend.plugged.adjusted.lock().len() < 2 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;

    assert_eq!(
        *pretend.plugged.adjusted.lock(),
        [
            ([("brightness".to_owned(), 3)].into(), vec![]),
            (
                [("contrast".to_owned(), 1)].into(),
                vec!["brightness".to_owned()]
            ),
        ]
    );
    assert_eq!(pretend.started().len(), 1);
}

#[tokio::test]
async fn the_first_who_wants_video_has_the_encoders_tried_and_nobody_else() {
    let pretend = Pretend::with(bounds(), test_picture());
    let mut pictures = pretend.cameras.pictures("one").unwrap();

    assert!(soon(pictures.next()).await.is_some());
    assert_eq!(pretend.cameras.encoders(), None);

    let mut video = pretend.cameras.video("one").unwrap();

    assert_eq!(
        soon(video.next()).await.map(|piece| match piece {
            VideoPiece::Begins { codec, .. } => codec,
            VideoPiece::Fragment { .. } => String::new(),
        }),
        Some("avc1.64001F".to_owned())
    );

    let encoders = pretend.cameras.encoders().unwrap();
    let nvenc = encoders
        .iter()
        .find(|offer| offer.encoder == Encoder::Nvenc)
        .unwrap();
    let running = pretend
        .until(|now| now.running.as_ref().is_some_and(|now| now.video.is_some()))
        .await
        .running
        .unwrap();

    assert!(!nvenc.works);
    assert_eq!(
        nvenc.why_not.as_deref(),
        Some("Cannot open what h264_nvenc needs")
    );
    assert_eq!(running.encoder, Some(Encoder::X264));
    assert!(soon(pictures.next()).await.is_some());

    let tried = pretend.calls().len();

    pretend.cameras.trials().find_out(false).await.unwrap();

    assert_eq!(pretend.calls().len(), tried);
    assert_eq!(encoders_tried(&pretend), ["h264_nvenc", "libx264"]);
}

fn encoders_tried(pretend: &Pretend) -> Vec<&'static str> {
    pretend
        .calls()
        .iter()
        .filter(|call| call.contains("-frames:v"))
        .filter_map(|call| {
            ["libx264", "h264_nvenc"]
                .into_iter()
                .find(|name| call.contains(name))
        })
        .collect()
}

fn with_chosen_encoder(encoder: Encoder) -> Pretend {
    let mut settings = test_picture();

    settings.video.encoder = Some(encoder);

    Pretend::with(bounds(), settings)
}

#[tokio::test]
async fn only_the_chosen_encoder_is_tried_before_its_video_and_the_settings_try_the_rest() {
    let pretend = with_chosen_encoder(Encoder::X264);
    let mut video = pretend.cameras.video("one").unwrap();

    assert!(soon(video.next()).await.is_some());
    assert_eq!(encoders_tried(&pretend), ["libx264"]);
    assert_eq!(pretend.cameras.encoders(), None);

    let offers = pretend.cameras.trials().find_out(false).await.unwrap();

    assert_eq!(offers.len(), Encoder::ALL.len());
    assert_eq!(encoders_tried(&pretend), ["libx264", "h264_nvenc"]);
    assert_eq!(
        pretend
            .calls()
            .iter()
            .filter(|call| call.contains("-encoders"))
            .count(),
        1
    );
}

#[tokio::test]
async fn a_chosen_encoder_that_does_not_work_is_refused_without_trying_the_others() {
    let pretend = with_chosen_encoder(Encoder::Nvenc);
    let _video = pretend.cameras.video("one").unwrap();

    let standing = pretend.until(|now| now.trouble.is_some()).await;

    assert_eq!(
        standing.trouble.as_deref(),
        Some("NVENC does not work here: Cannot open what h264_nvenc needs")
    );
    assert_eq!(encoders_tried(&pretend), ["h264_nvenc"]);
}

#[tokio::test]
async fn a_chosen_encoder_found_broken_stays_refused_during_a_print() {
    let pretend = with_chosen_encoder(Encoder::Nvenc);

    pretend
        .cameras
        .trials()
        .about(Encoder::Nvenc)
        .await
        .unwrap();
    pretend.cameras.a_print_is_on(true);

    let _video = pretend.cameras.video("one").unwrap();
    let standing = pretend.until(|now| now.trouble.is_some()).await;

    assert_eq!(
        standing.trouble.as_deref(),
        Some("NVENC does not work here: Cannot open what h264_nvenc needs")
    );
    assert_eq!(pretend.started(), [] as [u32; 0]);
}

const HARDWARE: &str = " V....D h264_nvenc NVENC\n V....D h264_qsv Quick Sync\n";

async fn offers_on(graphics: impl FnOnce(&Path)) -> (Vec<EncoderOffer>, usize) {
    let folder = tempfile::tempdir().unwrap();
    let computer = folder.path().join("computer");

    install_ffmpeg(folder.path());
    fs::write(folder.path().join("encoders"), HARDWARE).unwrap();
    fs::write(folder.path().join("broken"), "").unwrap();
    graphics(&computer);

    let trials = Trials::new(programs_in(folder.path()), computer, PATIENCE, None);
    let offers = soon(trials.find_out(false)).await.unwrap();

    let tried = fs::read_to_string(folder.path().join("calls"))
        .unwrap()
        .lines()
        .filter(|call| call.contains("-frames:v"))
        .count();

    (offers, tried)
}

fn why_not(offers: &[EncoderOffer], encoder: Encoder) -> Option<&str> {
    offers
        .iter()
        .find(|offer| offer.encoder == encoder)
        .and_then(|offer| offer.why_not.as_deref())
}

#[tokio::test]
async fn quick_sync_and_nvenc_are_not_tried_where_their_graphics_are_not() {
    let (offers, tried) = offers_on(|_| {}).await;

    assert_eq!(tried, 0);
    assert_eq!(
        why_not(&offers, Encoder::QuickSync),
        Some("this computer has no Intel graphics that can be used")
    );
    assert_eq!(
        why_not(&offers, Encoder::Nvenc),
        Some("this computer has no NVIDIA graphics that can be used")
    );
}

#[tokio::test]
async fn graphics_of_another_maker_are_no_reason_to_try_quick_sync() {
    let (offers, tried) = offers_on(|computer| install_graphics(computer, "0x1002")).await;

    assert_eq!(tried, 0);
    assert!(why_not(&offers, Encoder::QuickSync).is_some());
}

#[tokio::test]
async fn each_of_the_two_is_tried_where_its_graphics_are() {
    let (offers, tried) = offers_on(|computer| install_graphics(computer, INTEL)).await;

    assert_eq!(tried, 1);
    assert_eq!(why_not(&offers, Encoder::QuickSync), None);

    let (offers, tried) = offers_on(install_driver_of_nvidia).await;

    assert_eq!(tried, 1);
    assert_eq!(why_not(&offers, Encoder::Nvenc), None);
}

#[tokio::test]
async fn nothing_is_tried_while_a_print_is_on() {
    let pretend = Pretend::with(bounds(), test_picture());

    pretend.cameras.a_print_is_on(true);

    let mut video = pretend.cameras.video("one").unwrap();

    assert!(soon(video.next()).await.is_some());
    assert_eq!(pretend.cameras.encoders(), None);
    assert!(
        pretend
            .calls()
            .iter()
            .all(|call| !call.contains("-frames:v"))
    );
}

#[tokio::test]
async fn an_encoder_that_does_not_work_leaves_the_pictures_on() {
    let mut settings = test_picture();

    settings.video.encoder = Some(Encoder::Nvenc);

    let pretend = Pretend::with(bounds(), settings);
    let _video = pretend.cameras.video("one").unwrap();
    let mut pictures = pretend.cameras.pictures("one").unwrap();

    assert!(soon(pictures.next()).await.is_some());

    let standing = pretend.until_it_is(CameraPhase::Live).await;

    assert_eq!(
        standing.trouble.as_deref(),
        Some("NVENC does not work here: Cannot open what h264_nvenc needs")
    );
}

#[tokio::test]
async fn settings_on_trial_fall_back_when_the_trial_is_let_go() {
    let pretend = Pretend::with(bounds(), test_picture());
    let mut viewer = pretend.cameras.pictures("one").unwrap();
    let mut on_trial = test_picture();

    on_trial.frame_rate = 5.try_into().unwrap();

    let trial = pretend.cameras.try_out("one", on_trial.clone());

    assert!(pretend.cameras.standing("one").is_on_trial);

    pretend
        .until(|now| now.running.as_ref().is_some_and(|now| now.frame_rate < 6.0))
        .await;

    assert!(soon(viewer.next()).await.is_some());

    let newer = pretend.cameras.try_out("one", on_trial.clone());

    drop(trial);

    assert!(pretend.cameras.standing("one").is_on_trial);

    drop(newer);

    assert!(!pretend.cameras.standing("one").is_on_trial);

    pretend
        .until(|now| now.running.as_ref().is_some_and(|now| now.frame_rate > 6.0))
        .await;

    let of_a_new_one = pretend.cameras.try_out("two", on_trial);
    let mut watching = pretend.cameras.pictures("two").unwrap();

    assert!(soon(watching.next()).await.is_some());

    drop(of_a_new_one);

    soon(async { while watching.next().await.is_some() {} }).await;

    assert!(matches!(
        pretend.cameras.pictures("two"),
        Err(CameraError::NotOn)
    ));
}

#[tokio::test]
async fn a_snapshot_turns_the_camera_on_for_a_moment() {
    let pretend = Pretend::with(bounds(), test_picture());

    assert!(soon(pretend.cameras.snapshot("one")).await.is_ok());

    pretend.until_it_is(CameraPhase::Resting).await;
    until_ended(pretend.started()[0]).await;
}

#[tokio::test]
async fn viewers_are_counted_and_a_camera_is_on_only_when_it_is_meant_to_be() {
    let bounds = Bounds {
        viewers: 2,
        ..bounds()
    };
    let mut off = test_picture();

    off.enabled = false;

    let pretend = Pretend::with(bounds, off);

    assert!(matches!(
        pretend.cameras.pictures("one"),
        Err(CameraError::NotOn)
    ));
    assert_eq!(pretend.cameras.standing("one").phase, CameraPhase::Off);

    pretend.keep(test_picture());

    let _first = pretend.cameras.pictures("one").unwrap();
    let second = pretend.cameras.video("one").unwrap();

    assert!(matches!(
        pretend.cameras.pictures("one"),
        Err(CameraError::TooManyViewers(2))
    ));

    drop(second);

    assert!(pretend.cameras.pictures("one").is_ok());
}

#[tokio::test]
async fn one_device_belongs_to_one_camera() {
    let pretend = Pretend::with(bounds(), device("/dev/video7"));
    let taken = CameraSource::Device("/dev/video7".to_owned().try_into().unwrap());

    assert!(matches!(
        pretend.cameras.refuse_if_taken(&taken, "two"),
        Err(CameraError::SourceTaken(by)) if by == "Bed"
    ));
    assert!(pretend.cameras.refuse_if_taken(&taken, "one").is_ok());
}

#[tokio::test]
async fn without_ffmpeg_the_package_is_named() {
    let pretend = Pretend::with(bounds(), test_picture());

    pretend.take_away("ffmpeg");

    let refused = pretend.cameras.pictures("one").err().unwrap().to_string();

    assert!(refused.contains("install the package ffmpeg"), "{refused}");
}

#[tokio::test]
async fn no_program_is_left_when_the_cameras_are_gone() {
    let pretend = Pretend::with(bounds(), test_picture());
    let mut viewer = pretend.cameras.pictures("one").unwrap();

    assert!(soon(viewer.next()).await.is_some());

    let process = pretend.started()[0];

    pretend.cameras.keep([].into());

    soon(async { while viewer.next().await.is_some() {} }).await;

    until_ended(process).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn no_program_is_left_when_we_are_killed() {
    if let Ok(folder) = env::var(FOLDER_OF_ONE_TO_BE_KILLED) {
        be_killed_while_watching(Path::new(&folder)).await;
    }

    let folder = tempfile::tempdir().unwrap();

    install_ffmpeg(folder.path());

    let mut other = Command::new(env::current_exe().unwrap())
        .args(["--exact", "no_program_is_left_when_we_are_killed"])
        .env(FOLDER_OF_ONE_TO_BE_KILLED, folder.path())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + PATIENCE;

    let process = loop {
        if let Some(process) = processes_started_in(folder.path()).first() {
            break *process;
        }

        assert!(Instant::now() < deadline);

        sleep(Duration::from_millis(10));
    };

    assert!(is_running(process));

    other.kill().unwrap();
    other.wait().unwrap();

    until_ended(process).await;
}

async fn be_killed_while_watching(folder: &Path) {
    let programs = programs_in(folder);
    let cameras = Cameras::new(
        programs.clone(),
        Arc::new(Plugged::default()) as Arc<dyn Finder>,
        Trials::new(programs, folder.join("nothing"), PATIENCE, None),
        bounds(),
        4,
    );

    cameras.keep([("one".to_owned(), test_picture())].into());

    let mut viewer = cameras.pictures("one").unwrap();

    while viewer.next().await.is_some() {}
}

#[tokio::test]
async fn the_real_ffmpeg_gives_pictures_and_video() {
    let programs = real_programs();

    if programs.ffmpeg().is_err() {
        eprintln!("skipped: there is no ffmpeg here");
        return;
    }

    let ffprobe = programs.ffprobe();
    let nothing = tempfile::tempdir().unwrap();
    let cameras = Cameras::new(
        programs.clone(),
        Arc::new(Plugged::default()) as Arc<dyn Finder>,
        Trials::new(programs, nothing.path(), PATIENCE, None),
        Bounds::default(),
        4,
    );
    let mut settings = test_picture();

    settings.size = Some(tiller_protocol::calls::cameras::FrameSize::new(320, 240).unwrap());
    cameras.keep([("one".to_owned(), settings)].into());

    let mut pictures = cameras.pictures("one").unwrap();

    let picture = soon(pictures.next()).await.unwrap();

    assert!(picture.jpeg.starts_with(&[0xff, 0xd8]));
    assert!(picture.jpeg.ends_with(&[0xff, 0xd9]));

    let offers = soon(cameras.trials().find_out(false)).await.unwrap();

    if offers.iter().all(|offer| !offer.works) {
        eprintln!("skipped: this ffmpeg has no encoder for H.264");
        return;
    }

    let mut video = cameras.video("one").unwrap();

    let Some(VideoPiece::Begins { codec, head }) = soon(video.next()).await else {
        panic!("a stream begins with its head");
    };

    assert!(codec.starts_with("avc1."), "{codec}");
    assert_eq!(head.get(4..8), Some(&b"ftyp"[..]));

    let Some(VideoPiece::Fragment {
        data,
        is_keyframe: true,
    }) = soon(video.next()).await
    else {
        panic!("a video goes on from a keyframe");
    };

    assert!(soon(pictures.next()).await.is_some());

    if let Some(ffprobe) = ffprobe {
        let into = nothing.path().join("live.mp4");

        fs::write(&into, [head, data].concat()).unwrap();

        let told = Command::new(ffprobe)
            .args(["-v", "error", "-show_entries"])
            .arg("stream=color_range,color_space,color_transfer,color_primaries")
            .args(["-of", "default=noprint_wrappers=1"])
            .arg(&into)
            .output()
            .unwrap();

        assert_eq!(
            String::from_utf8(told.stdout)
                .unwrap()
                .lines()
                .collect::<Vec<_>>(),
            [
                "color_range=tv",
                "color_space=bt709",
                "color_transfer=bt709",
                "color_primaries=bt709",
            ]
        );
    }
}
