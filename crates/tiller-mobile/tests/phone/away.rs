use std::{
    fmt::Write as _,
    fs,
    io::{Read as _, Write as _},
    net::{SocketAddr, TcpStream as BlockingStream},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use tiller_client::{CloudflareError, CloudflareSignIn, SigningIn};
use tiller_link::PretendAccess;
use tiller_mobile::{
    CloudflareSignInListener, MobileError, Pressed, PrinterArea, PrinterCameraListener,
    PrinterCloudflareSignIn, PrinterConnection, PrinterHeader, PrinterPass, PrinterPlace,
    ShownCameraPicture, cloudflare_sign_in_words, read_away_address,
};
use tokio::{
    io::{AsyncWriteExt as _, copy_bidirectional},
    net::{TcpListener, TcpSocket, TcpStream},
    runtime::{Builder, Runtime},
    task::JoinHandle,
    time::sleep,
};

use crate::bench::{Bench, Kind, PATIENCE, Phone, Telling};

const APP_LINK: &str = "tiller.phone://signed-in";
const A_MOMENT: Duration = Duration::from_millis(10);

pub struct HomeGate {
    port: u16,
    leads_to: SocketAddr,
    saw_authorization: Arc<AtomicBool>,
    _held: TcpSocket,
    serving: Option<Runtime>,
}

struct Tunnel {
    access: PretendAccess,
    _runtime: Runtime,
}

enum SignInEvent {
    OpenPage(String),
    SignedIn(Arc<PrinterPass>),
    Failed(String),
}

struct SignInSpy(Sender<SignInEvent>);

impl CloudflareSignInListener for SignInSpy {
    fn open_page(&self, url: String) {
        let _the_test_may_be_over = self.0.send(SignInEvent::OpenPage(url));
    }

    fn signed_in(&self, pass: Arc<PrinterPass>) {
        let _the_test_may_be_over = self.0.send(SignInEvent::SignedIn(pass));
    }

    fn failed(&self, reason: String) {
        let _the_test_may_be_over = self.0.send(SignInEvent::Failed(reason));
    }
}

impl HomeGate {
    pub fn open_to(leads_to: SocketAddr) -> Self {
        let held = TcpSocket::new_v4().unwrap();

        held.set_reuseaddr(true).unwrap();
        held.bind("127.0.0.1:0".parse().unwrap()).unwrap();

        let port = held.local_addr().unwrap().port();
        let mut gate = Self {
            port,
            leads_to,
            saw_authorization: Arc::new(AtomicBool::new(false)),
            _held: held,
            serving: None,
        };

        gate.come_back();
        gate
    }

    fn closed_to(leads_to: SocketAddr) -> Self {
        let held = TcpSocket::new_v4().unwrap();

        held.set_reuseaddr(true).unwrap();
        held.bind("127.0.0.1:0".parse().unwrap()).unwrap();

        let port = held.local_addr().unwrap().port();

        Self {
            port,
            leads_to,
            saw_authorization: Arc::new(AtomicBool::new(false)),
            _held: held,
            serving: None,
        }
    }

    fn saw_authorization(&self) -> bool {
        self.saw_authorization.load(Ordering::SeqCst)
    }

    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn go_away(&mut self) {
        if let Some(serving) = self.serving.take() {
            serving.shutdown_timeout(PATIENCE);
        }
    }

    pub fn come_back(&mut self) {
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let listener = runtime
            .block_on(TcpListener::bind(("127.0.0.1", self.port)))
            .unwrap();
        let leads_to = self.leads_to;
        let saw_authorization = Arc::clone(&self.saw_authorization);

        let _: JoinHandle<()> = runtime.spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let saw_authorization = Arc::clone(&saw_authorization);

                tokio::spawn(async move {
                    let mut peeked = [0; 4096];

                    if let Ok(read) = stream.peek(&mut peeked).await {
                        let head = String::from_utf8_lossy(&peeked[..read]).to_ascii_lowercase();

                        if head.contains("authorization:") {
                            saw_authorization.store(true, Ordering::SeqCst);
                        }
                    }

                    if let Ok(mut there) = TcpStream::connect(leads_to).await {
                        let _either_may_leave = copy_bidirectional(&mut stream, &mut there).await;
                    }
                });
            }
        });

        self.serving = Some(runtime);
    }
}

impl Drop for HomeGate {
    fn drop(&mut self) {
        self.go_away();
    }
}

impl Tunnel {
    fn start(to: SocketAddr) -> Self {
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let access = runtime.block_on(PretendAccess::start_forwarding(to));

        Self {
            access,
            _runtime: runtime,
        }
    }

    fn address(&self) -> String {
        self.access.address().to_string()
    }

    fn sign_in_pass(&self) -> Arc<PrinterPass> {
        let (tell, heard) = channel();
        let sign_in = PrinterCloudflareSignIn::start(
            self.address(),
            APP_LINK.to_owned(),
            Box::new(SignInSpy(tell)),
        )
        .unwrap();

        let page = next_page(&heard);
        let back = self.access.somebody_signs_in(&page);

        sign_in.answer(back).unwrap();
        next_pass(&heard)
    }
}

fn next_page(heard: &Receiver<SignInEvent>) -> String {
    match heard.recv_timeout(PATIENCE).unwrap() {
        SignInEvent::OpenPage(url) => url,
        SignInEvent::SignedIn(_) => panic!("signed in before opening a page"),
        SignInEvent::Failed(reason) => panic!("sign-in failed: {reason}"),
    }
}

fn next_pass(heard: &Receiver<SignInEvent>) -> Arc<PrinterPass> {
    match heard.recv_timeout(PATIENCE).unwrap() {
        SignInEvent::SignedIn(pass) => pass,
        SignInEvent::OpenPage(url) => panic!("opened another page: {url}"),
        SignInEvent::Failed(reason) => panic!("sign-in failed: {reason}"),
    }
}

fn phone_with_both(home: &str, away: &str, pass: Option<Arc<PrinterPass>>) -> Phone {
    let (tell, heard) = channel();
    let printer = PrinterConnection::new(
        "Shed".to_owned(),
        home.to_owned(),
        Some(away.to_owned()),
        None,
        pass,
        None,
        Box::new(Telling::new(tell)),
    )
    .unwrap();

    Phone { printer, heard }
}

fn is_ready_at(printer: &PrinterConnection, place: PrinterPlace) -> bool {
    let standing = printer.standing();

    standing.headline == "Ready" && standing.place.is_some_and(|shown| shown.place == place)
}

fn sign_in_threads() -> Vec<String> {
    fs::read_dir("/proc/self/task")
        .unwrap()
        .filter_map(|entry| fs::read_to_string(entry.ok()?.path().join("comm")).ok())
        .map(|name| name.trim().to_owned())
        .filter(|name| name == "tiller-sign-in" || name == "tiller-cloudflare")
        .collect()
}

#[test]
fn a_printer_reached_at_home_goes_over_to_away_when_home_is_gone_and_back() {
    let bench = Bench::start();
    let mut home = HomeGate::open_to(bench.address());
    let tunnel = Tunnel::start(bench.address());
    let pass = tunnel.sign_in_pass();

    let phone = phone_with_both(&home.address(), &tunnel.address(), Some(pass));

    phone.printer.connect().unwrap();
    phone.hears("ready at home", |printer| {
        is_ready_at(printer, PrinterPlace::Home)
    });

    assert_eq!(phone.printer.standing().place.unwrap().label, "At home");

    home.go_away();
    phone.hears("ready away", |printer| {
        is_ready_at(printer, PrinterPlace::Away)
    });

    assert_eq!(phone.printer.standing().place.unwrap().label, "Away");

    home.come_back();
    phone.printer.network_changed();
    phone.hears("back at home", |printer| {
        is_ready_at(printer, PrinterPlace::Home)
    });

    phone.printer.disconnect();
}

#[test]
fn without_a_pass_the_snapshot_asks_for_a_sign_in_and_the_apps_link_opens_the_connection() {
    let bench = Bench::start();
    let home = HomeGate::closed_to(bench.address());
    let tunnel = Tunnel::start(bench.address());

    let phone = phone_with_both(&home.address(), &tunnel.address(), None);

    phone.printer.connect().unwrap();
    phone.hears("a sign-in asked for", |printer| {
        printer
            .standing()
            .banner
            .is_some_and(|banner| banner.sign_in_at_cloudflare.is_some())
    });

    let banner = phone.printer.standing().banner.unwrap();

    assert_eq!(
        banner.sign_in_at_cloudflare.as_deref(),
        Some(CloudflareSignIn::SIGN_IN)
    );
    assert!(
        banner
            .explanation
            .as_deref()
            .is_some_and(|words| words.contains(CloudflareSignIn::WANTED)),
        "{banner:?}"
    );

    let (tell, heard) = channel();
    let sign_in = PrinterCloudflareSignIn::start(
        tunnel.address(),
        APP_LINK.to_owned(),
        Box::new(SignInSpy(tell)),
    )
    .unwrap();

    let page = next_page(&heard);
    let back = tunnel.access.somebody_signs_in(&page);

    sign_in.answer(back).unwrap();

    let pass = next_pass(&heard);

    phone.printer.take_pass(Some(pass));
    phone.hears("ready away after signing in", |printer| {
        is_ready_at(printer, PrinterPlace::Away)
    });

    phone.printer.disconnect();
}

#[test]
fn a_callback_with_a_wrong_state_and_a_second_callback_are_refused() {
    let bench = Bench::start();
    let tunnel = Tunnel::start(bench.address());
    let (tell, heard) = channel();

    let sign_in = PrinterCloudflareSignIn::start(
        tunnel.address(),
        APP_LINK.to_owned(),
        Box::new(SignInSpy(tell)),
    )
    .unwrap();

    let page = next_page(&heard);
    let back = tunnel.access.somebody_signs_in(&page);
    let (before_state, _) = back.split_once("&state=").unwrap();

    let wrong_state = sign_in
        .answer(format!("{before_state}&state=wrong"))
        .unwrap_err();
    let wrong_scheme = sign_in
        .answer(back.replace(APP_LINK, "other.app://signed-in"))
        .unwrap_err();

    assert!(matches!(
        wrong_state,
        MobileError::Cloudflare(CloudflareError::AnotherSignIn)
    ));
    assert!(wrong_state.to_string().ends_with('.'));
    assert!(matches!(
        wrong_scheme,
        MobileError::Cloudflare(CloudflareError::AnotherSignIn)
    ));

    sign_in.answer(back.clone()).unwrap();

    let second = sign_in.answer(back).unwrap_err();

    assert!(matches!(
        second,
        MobileError::Cloudflare(CloudflareError::AlreadyAnswered)
    ));
    assert!(second.to_string().ends_with('.'));

    let pass = next_pass(&heard);

    assert!(pass.to_be_kept().is_some());
}

#[test]
fn a_renewed_pass_is_told_and_can_be_kept_and_one_that_is_over_is_told() {
    let bench = Bench::start();
    let home = HomeGate::closed_to(bench.address());
    let tunnel = Tunnel::start(bench.address());

    tunnel.access.set(|state| state.token_lasts = 30);

    let first_pass = tunnel.sign_in_pass();
    let first_kept = first_pass.to_be_kept().unwrap();
    let phone = phone_with_both(&home.address(), &tunnel.address(), Some(first_pass));

    phone.printer.connect().unwrap();

    let mut saw_pass_area = false;

    while phone
        .printer
        .pass_to_be_kept()
        .is_none_or(|kept| kept == first_kept)
    {
        let areas = phone.heard.recv_timeout(PATIENCE).unwrap();

        if areas.contains(&PrinterArea::Pass) {
            saw_pass_area = true;
        }
    }

    assert!(saw_pass_area);

    let renewed_kept = phone.printer.pass_to_be_kept().unwrap();

    assert!(tunnel.access.set(|state| state.renewals >= 1));

    phone.printer.disconnect();

    let reopened_pass = PrinterPass::from_what_was_kept(renewed_kept).unwrap();
    let next = phone_with_both(&home.address(), &tunnel.address(), Some(reopened_pass));

    next.printer.connect().unwrap();
    next.hears("ready with the kept renewed pass", |printer| {
        is_ready_at(printer, PrinterPlace::Away)
    });
    next.printer.disconnect();

    let kept_now = next.printer.pass_to_be_kept().unwrap();

    tunnel.access.set(|state| {
        state.good_token = "oauth:revoked".to_owned();
        state.good_renewal = "revoked-renewal".to_owned();
    });

    let expired = phone_with_both(
        &home.address(),
        &tunnel.address(),
        Some(PrinterPass::from_what_was_kept(kept_now).unwrap()),
    );

    expired.printer.connect().unwrap();

    let mut saw_over_area = false;

    while expired.printer.pass_to_be_kept().is_some() {
        let areas = expired.heard.recv_timeout(PATIENCE).unwrap();

        if areas.contains(&PrinterArea::Pass) {
            saw_over_area = true;
        }
    }

    assert!(saw_over_area);

    expired.hears("sign in asked again", |printer| {
        printer
            .standing()
            .banner
            .is_some_and(|banner| banner.sign_in_at_cloudflare.is_some())
    });

    expired.printer.disconnect();
}

#[test]
fn network_changed_leads_home_without_waiting_for_the_timer() {
    let bench = Bench::start();
    let mut home = HomeGate::closed_to(bench.address());
    let tunnel = Tunnel::start(bench.address());
    let pass = tunnel.sign_in_pass();

    let phone = phone_with_both(&home.address(), &tunnel.address(), Some(pass));

    phone.printer.connect().unwrap();
    phone.hears("ready away", |printer| {
        is_ready_at(printer, PrinterPlace::Away)
    });

    home.come_back();

    let started = Instant::now();

    phone.printer.network_changed();
    phone.hears("back at home quickly", |printer| {
        is_ready_at(printer, PrinterPlace::Home)
    });

    assert!(started.elapsed() < Duration::from_secs(2));

    phone.printer.disconnect();
}

#[test]
fn cancelling_a_sign_in_ends_its_threads() {
    let bench = Bench::start();
    let tunnel = Tunnel::start(bench.address());
    let (tell, heard) = channel();

    let sign_in = PrinterCloudflareSignIn::start(
        tunnel.address(),
        APP_LINK.to_owned(),
        Box::new(SignInSpy(tell)),
    )
    .unwrap();

    let _page = next_page(&heard);

    sign_in.cancel();
    drop(sign_in);

    let deadline = Instant::now() + PATIENCE;

    while !sign_in_threads().is_empty() {
        assert!(
            Instant::now() < deadline,
            "sign-in threads stayed alive: {:?}",
            sign_in_threads()
        );

        std::thread::sleep(A_MOMENT);
    }

    assert!(heard.try_recv().is_err());
}

#[test]
fn an_emergency_stop_goes_over_the_standing_connection_and_nothing_is_sent_twice_in_a_change_over()
{
    let bench = Bench::start();
    let mut home = HomeGate::closed_to(bench.address());
    let tunnel = Tunnel::start(bench.address());
    let pass = tunnel.sign_in_pass();

    let phone = phone_with_both(&home.address(), &tunnel.address(), Some(pass));

    phone.printer.connect().unwrap();
    phone.hears("ready away", |printer| {
        is_ready_at(printer, PrinterPlace::Away)
    });

    assert_eq!(
        phone.printer.send_typed("M118 away-only".to_owned()),
        Pressed::Sent
    );

    home.come_back();
    phone.printer.network_changed();
    phone.hears("changed over to home", |printer| {
        is_ready_at(printer, PrinterPlace::Home)
    });

    bench.klipper_hears("M118 away-only");

    let count = bench
        .klipper
        .scripts()
        .iter()
        .filter(|script| script.contains("M118 away-only"))
        .count();

    assert_eq!(count, 1);

    home.go_away();
    phone.hears("back on away", |printer| {
        is_ready_at(printer, PrinterPlace::Away)
    });

    assert_eq!(phone.printer.emergency_stop(), Pressed::Sent);

    bench.klipper_is_stopped();
    phone.printer.disconnect();
}

#[test]
fn an_away_address_learned_at_home_is_offered_until_one_is_known() {
    let bench = Bench::of(Kind {
        cloudflare_host: Some("printer.example.com"),
        ..Kind::default()
    });
    let phone = bench.phone();

    phone.printer.connect().unwrap();
    phone.hears("offered away address", |printer| {
        printer.standing().offered_away.is_some()
    });

    let offered = phone.printer.standing().offered_away.unwrap();

    assert_eq!(offered.address, "https://printer.example.com");
    assert_eq!(offered.take_it, "Use it too");
    assert_eq!(offered.decline_it, "No, thanks");
    assert!(offered.words.contains("https://printer.example.com"));

    phone.printer.disconnect();

    let (tell, heard) = channel();

    let with_away = Phone {
        printer: PrinterConnection::new(
            "Shed".to_owned(),
            bench.address().to_string(),
            Some("https://printer.example.com".to_owned()),
            None,
            None,
            None,
            Box::new(Telling::new(tell)),
        )
        .unwrap(),
        heard,
    };

    with_away.printer.connect().unwrap();
    with_away.hears("ready with away known", |printer| {
        is_ready_at(printer, PrinterPlace::Home)
    });

    assert_eq!(with_away.printer.standing().offered_away, None);

    with_away.printer.disconnect();
}

struct MjpegStreamer {
    address: SocketAddr,
    serving: Option<Runtime>,
}

impl MjpegStreamer {
    fn start() -> Self {
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let address = listener.local_addr().unwrap();

        let _: JoinHandle<()> = runtime.spawn(async move {
            let jpeg = include_bytes!("../../../tiller-desktop/src/cameras/test_pictures/red.jpg");

            while let Ok((mut stream, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let head = "HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; \
                                boundary=frame\r\n\r\n";

                    if stream.write_all(head.as_bytes()).await.is_err() {
                        return;
                    }

                    loop {
                        let part = format!(
                            "--frame\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                            jpeg.len()
                        );

                        if stream.write_all(part.as_bytes()).await.is_err()
                            || stream.write_all(jpeg).await.is_err()
                            || stream.write_all(b"\r\n").await.is_err()
                        {
                            return;
                        }

                        sleep(Duration::from_millis(20)).await;
                    }
                });
            }
        });

        Self {
            address,
            serving: Some(runtime),
        }
    }
}

impl Drop for MjpegStreamer {
    fn drop(&mut self) {
        if let Some(serving) = self.serving.take() {
            serving.shutdown_timeout(PATIENCE);
        }
    }
}

#[derive(Clone, Default)]
struct CameraTellings(Arc<AtomicUsize>);

impl PrinterCameraListener for CameraTellings {
    fn newer(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn formatted_headers(headers: &[PrinterHeader]) -> String {
    let mut written = String::new();

    for header in headers {
        let _ = write!(written, "{}: {}\r\n", header.name, header.value);
    }

    written
}

fn http_get(url: &str, headers: &[PrinterHeader]) -> String {
    let rest = url.strip_prefix("http://").unwrap();
    let (authority, path) = rest.split_at(rest.find('/').unwrap());
    let mut stream = BlockingStream::connect(authority).unwrap();
    let extra = formatted_headers(headers);

    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {authority}\r\n{extra}Connection: close\r\n\r\n"
    )
    .unwrap();

    let mut answer = String::new();

    stream.read_to_string(&mut answer).unwrap();
    answer
}

fn http_upload(url: &str, headers: &[PrinterHeader], name: &str, content: &str) -> String {
    let rest = url.strip_prefix("http://").unwrap();
    let (authority, path) = rest.split_at(rest.find('/').unwrap());
    let boundary = "tiller-boundary";
    let body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"root\"\r\n\r\ngcodes\r\n\
         --{boundary}\r\nContent-Disposition: form-data; name=\"file\"; \
         filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n{content}\r\n\
         --{boundary}--\r\n"
    );
    let extra = formatted_headers(headers);
    let mut stream = BlockingStream::connect(authority).unwrap();

    write!(
        stream,
        "POST {path} HTTP/1.1\r\nHost: {authority}\r\n{extra}Content-Type: multipart/form-data; \
         boundary={boundary}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();

    let mut answer = String::new();

    stream.read_to_string(&mut answer).unwrap();
    answer
}

#[test]
fn away_a_camera_at_the_server_shows_a_picture_and_keeps_going_across_a_change_over() {
    let streamer = MjpegStreamer::start();
    let bench = Bench::of(Kind {
        mjpeg_streamer: Some(streamer.address),
        ..Kind::default()
    });

    bench.add_camera_of_another_streamer("Nozzle");

    let mut home = HomeGate::open_to(bench.address());
    let tunnel = Tunnel::start(bench.address());
    let pass = tunnel.sign_in_pass();

    let phone = phone_with_both(&home.address(), &tunnel.address(), Some(pass));

    phone.printer.connect().unwrap();
    phone.hears("ready at home", |printer| {
        is_ready_at(printer, PrinterPlace::Home)
    });
    phone.printer.read_cameras();
    phone.hears("camera listed", |printer| {
        !printer.cameras().cameras.is_empty()
    });

    let camera_id = phone.printer.cameras().cameras[0].id.clone();
    let watch = phone
        .printer
        .watch_camera(camera_id, Box::new(CameraTellings::default()));

    watch.start(640).unwrap();
    bench.until("a picture at home", || {
        matches!(watch.picture(), Some(ShownCameraPicture::Jpeg { .. }))
    });

    assert!(!home.saw_authorization());

    let seen_before = tunnel.access.set(|state| state.tokens_seen.len());

    home.go_away();
    phone.hears("changed over to away", |printer| {
        is_ready_at(printer, PrinterPlace::Away)
    });

    let _old = watch.picture();

    bench.until("a picture away", || {
        matches!(watch.picture(), Some(ShownCameraPicture::Jpeg { .. }))
    });

    assert!(tunnel.access.set(|state| state.tokens_seen.len()) > seen_before);

    home.come_back();
    phone.printer.network_changed();
    phone.hears("changed over back to home", |printer| {
        is_ready_at(printer, PrinterPlace::Home)
    });

    let _old = watch.picture();

    bench.until("a picture back at home", || {
        matches!(watch.picture(), Some(ShownCameraPicture::Jpeg { .. }))
    });

    assert!(!home.saw_authorization());

    watch.stop();
    phone.printer.disconnect();
}

#[test]
fn away_downloads_and_uploads_go_outside_with_headers_and_nowhere_else() {
    let bench = Bench::start();

    bench.write_gcode("part.gcode", "G28\n");

    let mut home = HomeGate::closed_to(bench.address());
    let tunnel = Tunnel::start(bench.address());
    let pass = tunnel.sign_in_pass();
    let good_token = tunnel.access.set(|state| state.good_token.clone());

    let phone = phone_with_both(&home.address(), &tunnel.address(), Some(pass));

    phone.printer.connect().unwrap();
    phone.hears("ready away", |printer| {
        is_ready_at(printer, PrinterPlace::Away)
    });

    let away_origin = tunnel.access.address().origin();
    let transfers = phone.printer.transfers();
    let download = transfers.download("gcodes/part.gcode".to_owned()).unwrap();

    assert!(
        download.address.starts_with(&away_origin),
        "{}",
        download.address
    );
    assert!(http_get(&download.address, &[]).starts_with("HTTP/1.1 401"));

    let headers = phone.printer.headers_for_url(download.address.clone());

    assert_eq!(headers.len(), 1);
    assert_eq!(headers[0].name, "Authorization");
    assert_eq!(headers[0].value, format!("Bearer {good_token}"));
    assert!(!format!("{headers:?}").contains(&good_token));

    let fetched = http_get(&download.address, &headers);

    assert!(fetched.starts_with("HTTP/1.1 200"), "{fetched}");
    assert!(fetched.ends_with("G28\n"), "{fetched}");

    phone.printer.open_folder("gcodes".to_owned()).unwrap();
    transfers
        .add("gcodes".to_owned(), "uploaded.gcode".to_owned(), 4)
        .unwrap();

    let mut upload = None;

    phone.until_told(|| {
        upload = transfers.go_on();
        upload.is_some()
    });

    let upload = upload.unwrap();

    assert!(
        upload.address.starts_with(&away_origin),
        "{}",
        upload.address
    );
    assert!(
        http_upload(&upload.address, &[], "uploaded.gcode", "G28\n").starts_with("HTTP/1.1 401")
    );

    let upload_headers = phone.printer.headers_for_url(upload.address.clone());
    let uploaded = http_upload(&upload.address, &upload_headers, "uploaded.gcode", "G28\n");

    assert!(uploaded.starts_with("HTTP/1.1 201"), "{uploaded}");
    assert_eq!(
        phone
            .printer
            .headers_for_url("https://other.example/file".to_owned()),
        Vec::new()
    );
    assert_eq!(
        phone
            .printer
            .headers_for_url(format!("{}/server/files/gcodes/part.gcode", home.address())),
        Vec::new()
    );

    home.come_back();
    phone.printer.network_changed();
    phone.hears("back at home", |printer| {
        is_ready_at(printer, PrinterPlace::Home)
    });

    let home_download = transfers.download("gcodes/part.gcode".to_owned()).unwrap();

    assert!(
        home_download.address.starts_with(&home.address()),
        "{}",
        home_download.address
    );
    assert_eq!(
        phone.printer.headers_for_url(home_download.address.clone()),
        Vec::new()
    );
    assert_eq!(phone.printer.headers_for_url(download.address), Vec::new());

    let fetched_at_home = http_get(&home_download.address, &[]);

    assert!(
        fetched_at_home.starts_with("HTTP/1.1 200"),
        "{fetched_at_home}"
    );
    assert!(!home.saw_authorization());

    phone.printer.disconnect();
}

#[test]
fn an_unusable_app_link_is_refused_with_a_clear_sentence() {
    let bench = Bench::start();
    let tunnel = Tunnel::start(bench.address());
    let (tell, heard) = channel();

    let _sign_in = PrinterCloudflareSignIn::start(
        tunnel.address(),
        "not-a-link".to_owned(),
        Box::new(SignInSpy(tell)),
    )
    .unwrap();

    let reason = match heard.recv_timeout(PATIENCE).unwrap() {
        SignInEvent::Failed(reason) => reason,
        SignInEvent::OpenPage(url) => panic!("opened a page for an unusable link: {url}"),
        SignInEvent::SignedIn(_) => panic!("signed in with an unusable link"),
    };

    assert_eq!(reason, "The app's own sign-in link cannot be used.");
}

#[test]
fn an_away_address_is_read_as_https_and_refused_where_others_could_read_along() {
    assert_eq!(
        read_away_address(" printer.example.com ".to_owned()).unwrap(),
        "https://printer.example.com:443"
    );
    assert_eq!(
        read_away_address("http://127.0.0.1:8000".to_owned()).unwrap(),
        "http://127.0.0.1:8000"
    );

    let kept = read_away_address("http://127.0.0.1:8000".to_owned()).unwrap();

    assert_eq!(read_away_address(kept.clone()).unwrap(), kept);

    let unprotected = read_away_address("http://printer.example.com".to_owned()).unwrap_err();
    let nonsense = read_away_address("  ".to_owned()).unwrap_err();

    assert!(matches!(unprotected, MobileError::UnprotectedAway));
    assert!(matches!(nonsense, MobileError::NotAnAddress));
}

#[test]
fn the_words_of_a_sign_in_are_those_of_the_other_apps() {
    let words = cloudflare_sign_in_words();

    assert_eq!(words.title, CloudflareSignIn::SIGN_IN);
    assert_eq!(words.asking, CloudflareSignIn::ASKING);
    assert_eq!(words.browser, CloudflareSignIn::BROWSER);
    assert_eq!(words.open_again, CloudflareSignIn::OPEN_AGAIN);
    assert_eq!(words.again, CloudflareSignIn::AGAIN);
    assert_eq!(words.not_deleted, CloudflareSignIn::NOT_DELETED);
}

#[test]
fn signing_out_of_cloudflare_forgets_the_pass_and_ends_an_away_connection_while_home_goes_on() {
    let bench = Bench::start();
    let home = HomeGate::closed_to(bench.address());
    let tunnel = Tunnel::start(bench.address());
    let pass = tunnel.sign_in_pass();

    let away = phone_with_both(&home.address(), &tunnel.address(), Some(pass));

    away.printer.connect().unwrap();
    away.hears("ready away", |printer| {
        is_ready_at(printer, PrinterPlace::Away)
    });

    let question = away.printer.standing().sign_out_of_cloudflare.unwrap();

    assert_eq!(question.title, CloudflareSignIn::out_of("Shed"));
    assert_eq!(question.consequence, CloudflareSignIn::FORGOTTEN);
    assert_eq!(question.yes, CloudflareSignIn::SIGN_OUT);
    assert_eq!(question.no, SigningIn::STAY_SIGNED_IN);
    assert!(!question.is_provisional);
    assert!(away.printer.pass_to_be_kept().is_some());

    away.printer.take_pass(None);

    assert_eq!(away.printer.pass_to_be_kept(), None);

    away.hears(
        "away connection ends and asks to sign in again",
        |printer| {
            let standing = printer.standing();

            standing.sign_out_of_cloudflare.is_none()
                && standing.place.is_none()
                && standing.banner.is_some_and(|banner| {
                    banner.sign_in_at_cloudflare.as_deref() == Some(CloudflareSignIn::SIGN_IN)
                })
        },
    );

    away.printer.disconnect();

    let open_home = HomeGate::open_to(bench.address());
    let home_pass = tunnel.sign_in_pass();

    let at_home = phone_with_both(&open_home.address(), &tunnel.address(), Some(home_pass));

    at_home.printer.connect().unwrap();
    at_home.hears("ready at home", |printer| {
        is_ready_at(printer, PrinterPlace::Home)
    });

    assert!(at_home.printer.standing().sign_out_of_cloudflare.is_some());

    at_home.printer.take_pass(None);

    assert_eq!(at_home.printer.pass_to_be_kept(), None);

    at_home.hears("question gone at home", |printer| {
        printer.standing().sign_out_of_cloudflare.is_none()
    });

    assert!(is_ready_at(&at_home.printer, PrinterPlace::Home));
    assert_eq!(
        at_home.printer.send_typed("M118 still-at-home".to_owned()),
        Pressed::Sent
    );

    bench.klipper_hears("M118 still-at-home");
    at_home.printer.disconnect();
}
