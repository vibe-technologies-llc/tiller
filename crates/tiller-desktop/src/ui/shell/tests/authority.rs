use std::{fs, net::SocketAddr, path::Path, rc::Rc, sync::Arc};

use gpui::{TestAppContext, TestBackgroundExecutorExt as _};
use rcgen::{
    BasicConstraints, CertificateParams, CertifiedIssuer, DnType, IsCa, KeyPair, KeyUsagePurpose,
    date_time_ymd,
};
use tiller_client::{Phase, format};
use tiller_link::{Authorities, AuthorityError};
use tokio::{
    io::copy_bidirectional,
    net::{TcpListener, TcpStream},
    runtime::{Builder, Runtime},
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        ServerConfig,
        crypto::ring,
        pki_types::{CertificateDer, PrivateKeyDer},
    },
};

use super::{Bench, held_port::HeldPort, server::Server};
use crate::{test_folder, ui::authority::Picked, vault::pretend::Pretend};

const MENU_ITEM: &str = "Certificate authority";
const CHOOSE_IN_ADDING: &str = "Choose authority…";

type Home = CertifiedIssuer<'static, KeyPair>;

struct Shown {
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
}

struct Proxy {
    port: u16,
    _runtime: Runtime,
}

fn authority(name: &str) -> Home {
    let mut parameters = CertificateParams::default();

    parameters.distinguished_name.push(DnType::CommonName, name);
    parameters.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    parameters.key_usages = vec![KeyUsagePurpose::KeyCertSign];

    CertifiedIssuer::self_signed(parameters, KeyPair::generate().unwrap()).unwrap()
}

fn named(name: &str) -> CertificateParams {
    CertificateParams::new([name.to_owned()]).unwrap()
}

fn signed_for(parameters: &CertificateParams, issuer: &Home) -> Shown {
    let key = KeyPair::generate().unwrap();
    let certificate = parameters.signed_by(&key, issuer).unwrap();

    Shown {
        chain: vec![certificate.der().clone()],
        key: PrivateKeyDer::Pkcs8(key.serialize_der().into()),
    }
}

#[expect(deprecated)]
fn acceptor(shown: Shown) -> TlsAcceptor {
    let config = ServerConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(shown.chain, shown.key)
        .unwrap();

    TlsAcceptor::from(Arc::new(config))
}

impl Proxy {
    fn in_front_of(server: &Server, shown: Shown) -> Self {
        let backend: SocketAddr = server.address().to_string().parse().unwrap();
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let listener = runtime
            .block_on(TcpListener::bind(("127.0.0.1", 0)))
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let acceptor = acceptor(shown);

        runtime.spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let acceptor = acceptor.clone();

                tokio::spawn(async move {
                    let Ok(mut encrypted) = acceptor.accept(stream).await else {
                        return;
                    };
                    let Ok(mut upstream) = TcpStream::connect(backend).await else {
                        return;
                    };

                    let _closed = copy_bidirectional(&mut encrypted, &mut upstream).await;
                });
            }
        });

        Self {
            port,
            _runtime: runtime,
        }
    }

    fn address(&self) -> String {
        format!("https://localhost:{}", self.port)
    }
}

impl Bench {
    fn picks(&mut self, file: &Path) {
        let file = file.to_owned();

        self.window.update(|_, cx| cx.set_global(Picked(file)));
    }

    fn open_the_authority(&mut self) {
        self.click("Printers");
        self.click(MENU_ITEM);
    }

    fn welcome_setback(&self) -> Option<String> {
        self.window.read(|cx| {
            self.shell
                .read(cx)
                .welcome
                .as_ref()
                .and_then(|form| form.read(cx).setback_words().map(str::to_owned))
        })
    }

    fn welcome_typed(&self) -> (String, String) {
        self.window.read(|cx| {
            self.shell
                .read(cx)
                .welcome
                .as_ref()
                .unwrap()
                .read(cx)
                .typed(cx)
        })
    }
}

#[gpui::test]
fn an_authority_is_shown_before_it_is_kept_and_taken_away_again(cx: &mut TestAppContext) {
    cx.executor().allow_parking();

    let nobody = HeldPort::take();
    let folder = test_folder::that_outlives_the_app(cx);
    let key = KeyPair::generate().unwrap();
    let mut parameters = CertificateParams::default();

    parameters
        .distinguished_name
        .push(DnType::CommonName, "Home");
    parameters.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);

    let certificate = parameters.self_signed(&key).unwrap();
    let file = folder.path().join("home.der");
    let private = folder.path().join("home.key");

    fs::write(&file, certificate.der()).unwrap();
    fs::write(&private, key.serialize_der()).unwrap();
    fs::write(
        folder.path().join("desktop.toml"),
        format!(
            "version = 9\n[[printers]]\nname = \"Voron\"\naddress = \"https://localhost:{}\"\n",
            nobody.number
        ),
    )
    .unwrap();

    let mut bench = Bench::start(cx, Rc::clone(&folder), Pretend::default());

    bench.open_the_authority();
    bench.picks(&private);
    bench.click("Choose a file…");
    bench.until("the key is refused", |bench| bench.shows("setback"));

    assert!(!bench.shows("Trust it"));

    bench.picks(&file);
    bench.click("Choose a file…");
    bench.until("the authority is shown", |bench| {
        bench.shows("authority Home")
    });

    assert!(!bench.saved().contains("authority ="));

    bench.click("Trust it");

    assert!(!bench.shows("dialog"));

    let saved = bench.saved();

    assert!(saved.starts_with("version = 10\n"), "{saved}");
    assert!(saved.contains("BEGIN CERTIFICATE"), "{saved}");

    let mut bench = bench.restart();

    bench.open_the_authority();

    assert!(bench.shows("authority Home"));

    bench.click("Take away");

    assert!(!bench.shows("dialog"));
    assert!(!bench.saved().contains("BEGIN CERTIFICATE"));

    bench.open_the_authority();

    assert!(!bench.shows("authority Home"));
}

#[gpui::test]
fn an_authority_is_chosen_while_adding_a_printer_and_trusted_for_it_alone(cx: &mut TestAppContext) {
    let home = authority("Home");
    let first = Server::start("ready", "standby");
    let second = Server::start("ready", "standby");

    let first_proxy = Proxy::in_front_of(&first, signed_for(&named("localhost"), &home));
    let second_proxy = Proxy::in_front_of(&second, signed_for(&named("localhost"), &home));

    let mut bench = Bench::open(cx, &[]);
    let key = KeyPair::generate().unwrap();
    let private = bench.folder.path().join("home.key");
    let ca_file = bench.folder.path().join("home.pem");
    let other_ca = bench.folder.path().join("other.der");
    let ca_pem = Authorities::read(home.der(), crate::clock::since_the_epoch())
        .unwrap()
        .to_pem();

    fs::write(&private, key.serialize_der()).unwrap();
    fs::write(&ca_file, ca_pem).unwrap();
    fs::write(&other_ca, authority("Other").der()).unwrap();

    bench.window.simulate_input(&first_proxy.address());
    bench.press("tab");
    bench.window.simulate_input("Workshop");
    bench.press("enter");
    bench.until("the unknown authority is told", |bench| {
        bench.shows("setback")
    });

    assert!(bench.shows("Add it anyway"));
    assert!(bench.shows(CHOOSE_IN_ADDING));
    assert_eq!(bench.printers(), [] as [String; 0]);

    let expected_refusal = format::sentence(&AuthorityError::PrivateKey.to_string());

    bench.picks(&private);
    bench.click(CHOOSE_IN_ADDING);
    bench.until("the private key is refused", |bench| {
        bench.welcome_setback().as_deref() == Some(expected_refusal.as_str())
    });

    assert!(bench.shows(CHOOSE_IN_ADDING));
    assert_eq!(
        bench.welcome_typed(),
        (first_proxy.address(), "Workshop".to_owned())
    );
    assert_eq!(bench.printers(), [] as [String; 0]);

    bench.picks(&other_ca);
    bench.click(CHOOSE_IN_ADDING);
    bench.until("an authority that is not the printer's is told", |bench| {
        bench
            .welcome_setback()
            .is_some_and(|words| words.contains("does not come from the authority chosen"))
    });

    assert!(bench.shows(CHOOSE_IN_ADDING));
    assert_eq!(bench.printers(), [] as [String; 0]);

    bench.picks(&ca_file);
    bench.click(CHOOSE_IN_ADDING);
    bench.until("the printer is added and followed", |bench| {
        bench.phase() == Some(Phase::Live)
    });

    assert_eq!(bench.printers(), ["Workshop"]);

    let saved = bench.saved();

    assert!(saved.contains("name = \"Workshop\""), "{saved}");
    assert!(saved.contains("BEGIN CERTIFICATE"), "{saved}");

    let mut bench = bench.restart();

    bench.until("the printer is followed after restarting", |bench| {
        bench.phase() == Some(Phase::Live)
    });

    bench.click("Printers");
    bench.click("Add a printer");
    bench.window.simulate_input(&second_proxy.address());
    bench.press("enter");
    bench.until("another printer gets no trust from the first", |bench| {
        bench.shows("setback")
    });

    assert!(bench.shows(CHOOSE_IN_ADDING));
    assert_eq!(bench.printers(), ["Workshop"]);
}

#[gpui::test]
fn leaving_the_adding_form_keeps_no_authority(cx: &mut TestAppContext) {
    let home = authority("Home");
    let other = authority("Other");
    let existing = Server::start("ready", "standby");
    let guarded = Server::start("ready", "standby");

    let proxy = Proxy::in_front_of(&guarded, signed_for(&named("localhost"), &home));

    let mut bench = Bench::live(cx, &existing);

    let other_ca = bench.folder.path().join("other.der");

    fs::write(&other_ca, other.der()).unwrap();

    bench.click("Printers");
    bench.click("Add a printer");
    bench.window.simulate_input(&proxy.address());
    bench.press("enter");
    bench.until("the unknown authority is told", |bench| {
        bench.shows("setback")
    });

    assert!(bench.shows(CHOOSE_IN_ADDING));

    bench.picks(&other_ca);
    bench.click(CHOOSE_IN_ADDING);
    bench.until("another authority still refuses the address", |bench| {
        bench.shows("setback") && bench.shows(CHOOSE_IN_ADDING)
    });

    bench.click("Back");

    assert!(!bench.shows("dialog"));
    assert_eq!(bench.printers(), ["Printer 0"]);
    assert!(!bench.saved().contains("BEGIN CERTIFICATE"));
}

#[gpui::test]
fn refusals_that_an_authority_cannot_mend_offer_no_file_choice(cx: &mut TestAppContext) {
    let home = authority("Home");
    let server = Server::start("ready", "standby");
    let mut expired = named("localhost");

    expired.not_before = date_time_ymd(2001, 1, 1);
    expired.not_after = date_time_ymd(2002, 1, 1);

    let mut as_server = named("localhost");

    as_server.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);

    let as_server_key = KeyPair::generate().unwrap();
    let as_server_cert = as_server.self_signed(&as_server_key).unwrap();

    let ca_as_server = Proxy::in_front_of(
        &server,
        Shown {
            chain: vec![as_server_cert.der().clone()],
            key: PrivateKeyDer::Pkcs8(as_server_key.serialize_der().into()),
        },
    );
    let out_of_date = Proxy::in_front_of(&server, signed_for(&expired, &home));
    let wrong_name = Proxy::in_front_of(&server, signed_for(&named("other.example"), &home));
    let nobody = HeldPort::take();

    let mut bench = Bench::live(cx, &server);

    let ca_file = bench.folder.path().join("home.der");

    fs::write(&ca_file, home.der()).unwrap();

    for address in [
        format!("127.0.0.1:{}", nobody.number),
        format!("https://{}", server.address()),
        ca_as_server.address(),
        out_of_date.address(),
    ] {
        bench.click("Printers");
        bench.click("Add a printer");
        bench.window.simulate_input(&address);
        bench.press("enter");
        bench.until("the refusal is told", |bench| bench.shows("setback"));

        assert!(bench.shows("Add it anyway"), "{address}");
        assert!(!bench.shows(CHOOSE_IN_ADDING), "{address}");

        bench.click("Back");
    }

    bench.click("Printers");
    bench.click("Add a printer");
    bench.window.simulate_input(&wrong_name.address());
    bench.press("enter");
    bench.until("the unknown authority is told", |bench| {
        bench.shows(CHOOSE_IN_ADDING)
    });

    bench.picks(&ca_file);
    bench.click(CHOOSE_IN_ADDING);
    bench.until("the wrong name is told", |bench| {
        bench.shows("setback") && !bench.shows(CHOOSE_IN_ADDING)
    });

    assert!(bench.shows("Add it anyway"));

    bench.click("Back");
}
