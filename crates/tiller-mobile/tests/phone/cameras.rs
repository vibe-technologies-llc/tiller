use std::net::TcpListener;

use tiller_mobile::{
    Pressed, PrinterAction, PrinterCameraDeed, PrinterCameraText, PrinterConnection,
    ShownCameraKnob, ShownNetworkCameraForm,
};

use crate::bench::{Bench, Kind, Phone};

const PASSWORD: &str = "s3cret-and-long";

fn problem_of(shown: &ShownNetworkCameraForm, slot: PrinterCameraText) -> Option<String> {
    shown
        .fields
        .iter()
        .find(|field| field.slot == slot)
        .unwrap()
        .problem
        .clone()
}

fn agree(printer: &PrinterConnection, action: &PrinterAction) -> Pressed {
    let mut agreed = None;

    loop {
        match printer.press(action.clone(), agreed).unwrap() {
            Pressed::Asks { question } => agreed = Some(question),
            pressed => return pressed,
        }
    }
}

fn everything_said(printer: &PrinterConnection) -> String {
    format!(
        "{:?}{:?}{:?}{:?}",
        printer.cameras(),
        printer.camera_settings(),
        printer.notices(),
        printer.standing()
    )
}

#[test]
fn a_camera_on_the_network_is_added_changed_and_removed() {
    let camera_there = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("rtsp://{}/live", camera_there.local_addr().unwrap());

    let bench = Bench::of(Kind {
        has_a_computer: true,
        ..Kind::default()
    });
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    printer.read_cameras();
    phone.sees_in_time(&bench, "a network camera on offer", |printer| {
        printer
            .cameras()
            .network_camera
            .is_some_and(|offer| offer.refused.is_none())
    });

    let form = printer.new_network_camera();

    form.type_text(PrinterCameraText::Address, "ftp://nowhere".to_owned());
    form.type_text(PrinterCameraText::Name, "Shelf".to_owned());

    assert_eq!(form.save(), None);
    assert!(problem_of(&form.shown(), PrinterCameraText::Address).is_some());
    assert_eq!(form.text(PrinterCameraText::Name), "Shelf");

    form.type_text(
        PrinterCameraText::Address,
        format!("rtsp://viewer:{PASSWORD}/x@nowhere/live"),
    );

    assert_eq!(form.save(), None);
    assert!(!format!("{:?}", form.shown()).contains("s3cret"));

    form.type_text(PrinterCameraText::Address, address.clone());
    form.type_text(PrinterCameraText::User, "viewer".to_owned());
    form.type_text(PrinterCameraText::Password, PASSWORD.to_owned());

    let shown = form.shown();

    assert!(shown.fields.iter().any(|field| field.is_secret));
    assert_eq!(shown.refused, None);
    assert!(!format!("{shown:?}").contains(PASSWORD));

    assert_eq!(form.save(), Some(Pressed::Sent));

    phone.sees_in_time(&bench, "the camera", |printer| {
        !printer.cameras().cameras.is_empty()
    });
    phone.sees_in_time(&bench, "the form kept", |_| form.shown().is_kept);

    assert!(!everything_said(printer).contains(PASSWORD));

    let listed = bench.get("/tiller/cameras/list");

    assert!(listed.contains("\"has_password\":true"), "{listed}");
    assert!(!listed.contains(PASSWORD));

    let camera = printer.cameras().cameras.remove(0);

    printer.open_camera_settings(camera.id);
    phone.sees_in_time(&bench, "its settings", |printer| {
        printer
            .camera_settings()
            .is_some_and(|settings| settings.setup.is_some())
    });

    let renamed = PrinterCameraDeed::Name {
        name: "Nozzle".to_owned(),
    };

    agree(printer, &PrinterAction::Camera { deed: renamed });

    let setup = printer.camera_settings().unwrap().setup.unwrap();

    assert!(setup.first.iter().any(|line| line.knob
        == ShownCameraKnob::Text {
            value: "Nozzle".to_owned()
        }));
    assert_eq!(agree(printer, &setup.keep.action), Pressed::Sent);

    phone.sees_in_time(&bench, "the kept name", |printer| {
        printer
            .camera_settings()
            .and_then(|settings| settings.setup)
            .is_some_and(|setup| !setup.is_changed)
    });

    phone.sees_in_time(&bench, "the new name in the list", |printer| {
        printer.cameras().cameras[0].name == "Nozzle"
    });

    assert!(!everything_said(printer).contains(PASSWORD));
    assert!(
        bench
            .get("/tiller/cameras/list")
            .contains("\"name\":\"Nozzle\"")
    );
    assert!(
        bench
            .get("/tiller/cameras/list")
            .contains("\"has_password\":true")
    );

    printer.close_camera_settings();

    let remove = printer.cameras().cameras.remove(0).remove.unwrap();

    assert_eq!(agree(printer, &remove.action), Pressed::Sent);

    phone.sees_in_time(&bench, "no camera", |printer| {
        printer.cameras().cameras.is_empty()
    });

    let later = printer.new_network_camera();

    later.type_text(PrinterCameraText::Address, address.clone());
    later.type_text(PrinterCameraText::Password, PASSWORD.to_owned());
    printer.disconnect();

    assert!(later.shown().refused.is_some());
    assert!(matches!(later.save(), Some(Pressed::Refused { .. })));
    assert_eq!(later.text(PrinterCameraText::Address), address);
    assert_eq!(later.text(PrinterCameraText::Password), PASSWORD);
    assert!(!everything_said(printer).contains(PASSWORD));
}

#[test]
fn a_camera_removed_while_its_settings_are_still_being_kept() {
    let camera_there = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("rtsp://{}/live", camera_there.local_addr().unwrap());

    let bench = Bench::of(Kind {
        has_a_computer: true,
        ..Kind::default()
    });
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    printer.read_cameras();
    phone.sees_in_time(&bench, "a network camera on offer", |printer| {
        printer
            .cameras()
            .network_camera
            .is_some_and(|offer| offer.refused.is_none())
    });

    let form = printer.new_network_camera();

    form.type_text(PrinterCameraText::Address, address);
    form.type_text(PrinterCameraText::Name, "Shelf".to_owned());
    form.type_text(PrinterCameraText::User, "viewer".to_owned());
    form.type_text(PrinterCameraText::Password, PASSWORD.to_owned());

    assert_eq!(form.save(), Some(Pressed::Sent));

    phone.sees_in_time(&bench, "the camera", |printer| {
        !printer.cameras().cameras.is_empty()
    });

    let camera = printer.cameras().cameras.remove(0);

    printer.open_camera_settings(camera.id);
    phone.sees_in_time(&bench, "its settings", |printer| {
        printer
            .camera_settings()
            .is_some_and(|settings| settings.setup.is_some())
    });

    let renamed = PrinterCameraDeed::Name {
        name: "Nozzle".to_owned(),
    };

    assert_eq!(
        agree(printer, &PrinterAction::Camera { deed: renamed }),
        Pressed::Sent
    );

    let setup = printer.camera_settings().unwrap().setup.unwrap();

    assert_eq!(agree(printer, &setup.keep.action), Pressed::Sent);

    printer.close_camera_settings();

    let remove = printer.cameras().cameras.remove(0).remove.unwrap();

    assert_eq!(agree(printer, &remove.action), Pressed::Sent);

    phone.sees_in_time(&bench, "no camera", |printer| {
        printer.cameras().cameras.is_empty()
    });

    assert!(bench.get("/tiller/cameras/list").contains("\"cameras\":[]"));
    assert_eq!(printer.notices(), Vec::new());
}
