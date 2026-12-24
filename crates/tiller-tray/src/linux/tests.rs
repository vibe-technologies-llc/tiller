use std::time::{Duration, Instant};

use async_channel::Receiver;

use super::*;
use crate::{Badge, EntryId, Mark, MenuLine, NoticeId, Pigment, PretendDesktop};

const PATIENCE: Duration = Duration::from_secs(10);
const BETWEEN_LOOKS: Duration = Duration::from_millis(5);

fn face(words: &str, percent: u8) -> Face {
    let grey = |value| Pigment {
        red: value,
        green: value,
        blue: value,
    };

    Face {
        badge: Badge {
            percent: Some(percent),
            mark: Mark::Nozzle,
            ground: grey(0),
            ink: grey(255),
            arc: grey(128),
        },
        headline: "tiller".to_owned(),
        words: words.to_owned(),
        beside: String::new(),
        menu: vec![
            MenuLine::Entry {
                id: EntryId(7),
                label: "my_printer".to_owned(),
                is_enabled: true,
            },
            MenuLine::Separator,
            MenuLine::Entry {
                id: EntryId(9),
                label: words.to_owned(),
                is_enabled: false,
            },
        ],
    }
}

fn notice(id: u64, words: &str) -> Notice {
    Notice {
        id: NoticeId(id),
        title: "Finished: <a>.gcode".to_owned(),
        words: words.to_owned(),
        is_urgent: false,
    }
}

fn tray_at(desktop: &PretendDesktop) -> (Tray, Receiver<TrayEvent>) {
    let (tell, told) = async_channel::unbounded();
    let bus = Bus::At(desktop.address().to_owned());

    let tray = Tray::open(
        bus,
        Box::new(move |event| {
            let _the_test_is_over = tell.try_send(event);
        }),
    )
    .unwrap();

    (tray, told)
}

fn next(told: &Receiver<TrayEvent>) -> TrayEvent {
    until("an event", || told.try_recv().ok())
}

fn until<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let given_up_at = Instant::now() + PATIENCE;

    loop {
        if let Some(found) = look() {
            return found;
        }

        assert!(Instant::now() < given_up_at, "never saw {what}");

        thread::sleep(BETWEEN_LOOKS);
    }
}

#[test]
fn the_icon_its_words_and_its_menu_reach_the_tray_and_follow_what_is_shown() {
    let desktop = PretendDesktop::with_a_tray();
    let (mut tray, told) = tray_at(&desktop);

    tray.show(Some(face("<b> & 12 %", 12))).unwrap();

    assert!(matches!(next(&told), TrayEvent::Appeared));

    let item = desktop.item().unwrap();

    assert_eq!(item.headline, "tiller");
    assert_eq!(item.words, "&lt;b&gt; &amp; 12 %");
    assert_eq!(item.sides, [22, 32, 48]);
    assert_eq!(
        item.entries,
        [
            (7, "my__printer".to_owned(), true),
            (9, "<b> & 12 %".to_owned(), false)
        ]
    );

    tray.show(Some(face("13 %", 13))).unwrap();
    until("the new words", || {
        desktop.item().filter(|item| item.words == "13 %")
    });
}

#[test]
fn what_is_pressed_comes_back() {
    let desktop = PretendDesktop::with_a_tray();
    let (mut tray, told) = tray_at(&desktop);

    tray.show(Some(face("12 %", 12))).unwrap();
    next(&told);
    desktop.presses_the_icon();

    assert!(matches!(next(&told), TrayEvent::Activated));

    desktop.chooses("my__printer");

    assert!(matches!(next(&told), TrayEvent::Chosen(EntryId(7))));
}

#[test]
fn a_tray_that_opens_later_closes_and_comes_back_is_followed() {
    let desktop = PretendDesktop::start();
    let (mut tray, told) = tray_at(&desktop);

    tray.show(Some(face("12 %", 12))).unwrap();
    desktop.opens_a_tray();

    assert!(matches!(next(&told), TrayEvent::Appeared));

    desktop.closes_its_tray();

    assert!(matches!(next(&told), TrayEvent::Disappeared));

    desktop.opens_a_tray();

    assert!(matches!(next(&told), TrayEvent::Appeared));
    assert!(desktop.item().is_some());

    tray.show(None).unwrap();

    assert!(matches!(next(&told), TrayEvent::Disappeared));
    assert_eq!(desktop.item(), None);
}

#[test]
fn a_notice_is_shown_as_plain_text_and_pressing_it_names_it() {
    let desktop = PretendDesktop::with_a_tray();
    let (tray, told) = tray_at(&desktop);

    tray.tell(notice(41, "a <img> & b"));
    tray.tell(notice(42, "c"));

    let shown = until("both notices", || {
        Some(desktop.notices()).filter(|shown| shown.len() == 2)
    });

    assert_eq!(shown[0].title, "Finished: <a>.gcode");
    assert_eq!(shown[0].body, "a &lt;img&gt; &amp; b");
    assert_eq!(shown[0].actions, ["default", "Open"]);

    desktop.presses_the_notice(shown[1].id);

    assert!(matches!(
        next(&told),
        TrayEvent::NoticePressed(NoticeId(42))
    ));
}

#[test]
fn a_desktop_that_reads_no_markup_gets_the_words_as_they_are() {
    let desktop = PretendDesktop::start();
    let (tray, _told) = tray_at(&desktop);

    desktop.shows_notifications(&["body"]);
    tray.tell(notice(1, "a & b"));

    let shown = until("the notice", || desktop.notices().pop());

    assert_eq!(shown.body, "a & b");
    assert_eq!(shown.actions, Vec::<String>::new());
}

#[test]
fn a_desktop_without_notifications_or_a_bus_is_trouble_and_nothing_worse() {
    let desktop = PretendDesktop::start();
    let (tray, told) = tray_at(&desktop);

    tray.tell(notice(1, "a"));

    assert!(matches!(
        next(&told),
        TrayEvent::Trouble(TrayError::NotShown(_))
    ));

    let (tell, told) = async_channel::unbounded();
    let _tray = Tray::open(
        Bus::At("unix:path=/nowhere/at/all".to_owned()),
        Box::new(move |event| {
            let _the_test_is_over = tell.try_send(event);
        }),
    )
    .unwrap();

    assert!(matches!(next(&told), TrayEvent::Disappeared));
    assert!(matches!(
        next(&told),
        TrayEvent::Trouble(TrayError::NoBus(_))
    ));
}
