use std::{
    fs,
    net::SocketAddr,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use tiller_client::{CloudflareError, CloudflareSignIn};
use tiller_link::PretendAccess;
use tiller_mobile::{
    CloudflareSignInListener, MobileError, Pressed, PrinterArea, PrinterCloudflareSignIn,
    PrinterConnection, PrinterPass, PrinterPlace,
};
use tokio::{
    io::copy_bidirectional,
    net::{TcpListener, TcpSocket, TcpStream},
    runtime::{Builder, Runtime},
    task::JoinHandle,
};

use crate::bench::{Bench, Kind, PATIENCE, Phone, Telling};

const APP_LINK: &str = "tiller.phone://signed-in";
const A_MOMENT: Duration = Duration::from_millis(10);

struct HomeGate {
    port: u16,
    leads_to: SocketAddr,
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
    fn open_to(leads_to: SocketAddr) -> Self {
        let held = TcpSocket::new_v4().unwrap();

        held.set_reuseaddr(true).unwrap();
        held.bind("127.0.0.1:0".parse().unwrap()).unwrap();

        let port = held.local_addr().unwrap().port();
        let mut gate = Self {
            port,
            leads_to,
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
            _held: held,
            serving: None,
        }
    }

    fn address(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    fn go_away(&mut self) {
        if let Some(serving) = self.serving.take() {
            serving.shutdown_timeout(PATIENCE);
        }
    }

    fn come_back(&mut self) {
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let listener = runtime
            .block_on(TcpListener::bind(("127.0.0.1", self.port)))
            .unwrap();
        let leads_to = self.leads_to;

        let _: JoinHandle<()> = runtime.spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                tokio::spawn(async move {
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
