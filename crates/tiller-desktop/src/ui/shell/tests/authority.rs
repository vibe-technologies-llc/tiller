use std::{fs, path::Path, rc::Rc};

use gpui::{TestAppContext, TestBackgroundExecutorExt as _};
use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, KeyPair};

use super::{Bench, held_port::HeldPort};
use crate::{test_folder, ui::authority::Picked, vault::pretend::Pretend};

const MENU_ITEM: &str = "Certificate authority";

impl Bench {
    fn picks(&mut self, file: &Path) {
        let file = file.to_owned();

        self.window.update(|_, cx| cx.set_global(Picked(file)));
    }

    fn open_the_authority(&mut self) {
        self.click("Printers");
        self.click(MENU_ITEM);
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
