use leptos::prelude::*;
use serde_json::{Value, json};
use tiller_client::{Phone, ReceiverForm, ReceiverRow, ReceiverText};

use super::{follow_the_code, follow_the_receivers};
use crate::{bench::Bench, controls::Controls, pages::settings::desk::FormDesk};

const LIST: &str = "tiller.notices.list";
const ADD: &str = "tiller.notices.add";
const CHANGE: &str = "tiller.notices.change";
const REMOVE: &str = "tiller.notices.remove";
const TEST: &str = "tiller.notices.test";

fn receiver(name: &str) -> Value {
    json!({
        "id": "id1", "name": name, "service": "ntfy", "enabled": true,
        "events": ["finished", "failed"], "shares": [],
        "quiet": {"enabled": false, "from": "22:00", "until": "07:00"},
        "picture": "none", "opens": null, "address": "https://ntfy.sh", "to": null,
        "has_token": false
    })
}

fn list(receivers: &[Value]) -> Value {
    json!({"receivers": receivers, "opens_unless_chosen": "http://printer.lan"})
}

fn asked_for<'a>(asked: &'a [(String, Value)], method: &str) -> Vec<&'a Value> {
    asked
        .iter()
        .filter(|(name, _)| name == method)
        .map(|(_, params)| params)
        .collect()
}

#[test]
fn a_phone_is_set_up_tested_changed_and_removed() {
    let mut printer = Bench::beside_tillerd(json!({"print_stats": {"state": "standby"}}));

    printer.answers(LIST, list(&[]));
    printer.link.read_receivers();
    printer.answer_everything();

    let controls = Controls::new(printer.link);
    let shown = follow_the_receivers(printer.link);
    let code = follow_the_code(printer.link);
    let row = || shown.get_untracked().unwrap().rows.first().cloned();

    printer.answers(
        ADD,
        json!({
            "receiver": receiver("ntfy"),
            "subscription": {
                "server": "https://ntfy.sh",
                "topic": "aTopicNobodyGuesses",
                "address": "https://ntfy.sh/aTopicNobodyGuesses",
                "qr_code_for_android": "ntfy://ntfy.sh/aTopicNobodyGuesses",
                "qr_code_for_iphone": "https://ntfy.sh/aTopicNobodyGuesses",
                "warnings": []
            }
        }),
    );
    printer.answers(LIST, list(&[receiver("ntfy")]));
    controls.press(&shown.get_untracked().unwrap().set_up, RwSignal::new(None));

    let asked = printer.answer_everything();

    assert_eq!(asked_for(&asked, ADD), [&json!({"service": "ntfy"})]);

    let shown_code = code.get_untracked().unwrap();

    assert_eq!(shown_code.address(), "https://ntfy.sh/aTopicNobodyGuesses");
    assert!(shown_code.qr(Phone::Android).is_some());

    printer.link.forget_the_code();

    assert_eq!(code.get_untracked(), None);

    printer.answers(
        TEST,
        json!({"id": "id1", "arrived": false, "outcome": "ntfy.sh did not answer"}),
    );
    controls.press(&row().unwrap().test, RwSignal::new(None));
    printer.answer_everything();

    let tested = row().unwrap().tested.unwrap();

    assert!(tested.is_trouble);
    assert_eq!(tested.words, "ntfy.sh did not answer");

    let desk = FormDesk::<ReceiverForm>::new(printer.link);
    let receiver_kept: ReceiverRow = row().unwrap();

    desk.open(|session| ReceiverForm::of(session, &receiver_kept.receiver));
    desk.change(|form| form.type_text(ReceiverText::Name, "Anna".to_owned()));
    printer.answers(CHANGE, json!({"receiver": receiver("Anna")}));
    printer.answers(LIST, list(&[receiver("Anna")]));
    desk.save(ReceiverForm::enter);

    let asked = printer.answer_everything();

    desk.close_once_kept();

    assert_eq!(
        asked_for(&asked, CHANGE),
        [&json!({"id": "id1", "name": "Anna"})]
    );
    assert!(desk.form.with_untracked(Option::is_none));
    assert_eq!(row().unwrap().name, "Anna");

    controls.press(&row().unwrap().removal, RwSignal::new(None));

    assert_eq!(controls.question().unwrap().title, "Remove Anna?");
    assert_eq!(
        asked_for(&printer.answer_everything(), REMOVE),
        Vec::<&Value>::new()
    );

    printer.answers(REMOVE, json!({"receiver": receiver("Anna")}));
    printer.answers(LIST, list(&[]));
    controls.answer_yes();

    let asked = printer.answer_everything();

    assert_eq!(asked_for(&asked, REMOVE), [&json!({"id": "id1"})]);
    assert_eq!(row(), None);
}
