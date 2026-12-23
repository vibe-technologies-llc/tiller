use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use leptos::prelude::*;
use serde_json::{Value, json};
use tiller_client::{Action, JobCard, Session, SessionOptions, Thermal};
use tiller_protocol::{Request, calls::server::ClientKind};

use super::{
    chart::follow_the_curve, print::follow_the_print, temperatures::follow_the_temperature,
};
use crate::{
    browser::since_the_epoch,
    controls::Controls,
    link::{Feed, Link},
    parts::target_field::Entry,
};

const PRINT_CANCEL: &str = "printer.print.cancel";
const RUN_GCODE: &str = "printer.gcode.script";

struct Bench {
    link: Link,
    _owner: Owner,
}

impl Bench {
    fn printing() -> Self {
        let owner = Owner::new();

        owner.set();

        let link = Link::over(Session::new(SessionOptions::new(
            "test",
            "1",
            ClientKind::Web,
        )));
        let bench = Self {
            link,
            _owner: owner,
        };

        link.change(|session| session.opened(since_the_epoch()));
        bench.answer_everything();

        bench
    }

    fn answer_everything(&self) -> Vec<(String, Value)> {
        let mut asked = Vec::new();

        while let Some(frame) = self.link.change(Session::next_frame) {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let sent: Value = serde_json::from_str(&frame).unwrap();
            let result = match request.method.as_str() {
                "server.info" => json!({"klippy_connected": true, "klippy_state": "ready"}),
                "printer.info" => json!({"state": "ready", "state_message": ""}),

                "printer.objects.list" => {
                    json!({"objects": status().as_object().unwrap().keys().collect::<Vec<_>>()})
                }

                "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": status()}),
                "server.files.metadata" => json!({"filename": "benchy.gcode"}),
                "server.temperature_store" => json!({}),
                "server.gcode_store" => json!({"gcode_store": []}),
                _ => json!("ok"),
            };

            asked.push((request.method.clone(), sent["params"].clone()));
            self.hear(&json!({"jsonrpc": "2.0", "id": request.id, "result": result}));
        }

        asked
    }

    fn report(&self, status: &Value) {
        self.hear(&json!({
            "jsonrpc": "2.0",
            "method": "notify_status_update",
            "params": [status, 2.0]
        }));
    }

    fn hear(&self, message: &Value) {
        self.link.change(|session| {
            session
                .received(since_the_epoch(), &message.to_string())
                .unwrap();
        });
    }
}

fn status() -> Value {
    json!({
        "configfile": {"settings": {"heater_bed": {"min_temp": 0, "max_temp": 110}}},
        "extruder": {"temperature": 214.96, "target": 215.0, "power": 0.42},
        "heater_bed": {"temperature": 60.0, "target": 60.0, "power": 0.1},
        "print_stats": {"filename": "benchy.gcode", "state": "printing", "print_duration": 60.0},
        "virtual_sdcard": {"progress": 0.25},
        "pause_resume": {"is_paused": false}
    })
}

fn counted<T>(source: Memo<T>) -> (Memo<usize>, Arc<AtomicUsize>)
where
    T: Send + Sync + 'static,
{
    let count = Arc::new(AtomicUsize::new(0));
    let counting = Arc::clone(&count);
    let drawn = Memo::new(move |_| {
        source.with(|_| ());
        counting.fetch_add(1, Ordering::Relaxed)
    });

    (drawn, count)
}

fn draws(drawn: &(Memo<usize>, Arc<AtomicUsize>)) -> usize {
    drawn.0.get_untracked();
    drawn.1.load(Ordering::Relaxed)
}

#[test]
fn the_print_follows_the_printer() {
    let bench = Bench::printing();
    let card = follow_the_print(bench.link);
    let read =
        |look: fn(&JobCard) -> String| card.with_untracked(|card| look(card.as_ref().unwrap()));

    assert_eq!(read(|card| card.name.clone()), "benchy.gcode");
    assert_eq!(read(|card| card.share.clone()), "25.0 %");
    assert_eq!(read(|card| card.deed.label.clone()), "Pause");

    bench.report(&json!({
        "print_stats": {"state": "paused"},
        "pause_resume": {"is_paused": true},
        "virtual_sdcard": {"progress": 0.5}
    }));

    assert_eq!(read(|card| card.share.clone()), "50.0 %");
    assert_eq!(read(|card| card.deed.label.clone()), "Resume");
}

#[test]
fn a_temperature_does_not_redraw_the_page() {
    let bench = Bench::printing();
    let print = counted(follow_the_print(bench.link));
    let rows = counted(bench.link.follow(Feed::Printer, Thermal::all));
    let curve = counted(follow_the_curve(bench.link, Signal::stored(400.0)));
    let bed = counted(follow_the_temperature(bench.link, "heater_bed".to_owned()));
    let nozzle = counted(follow_the_temperature(bench.link, "extruder".to_owned()));

    let everything_else = [&print, &rows, &curve, &bed];

    let before = everything_else.map(draws);
    let nozzle_before = draws(&nozzle);

    bench.report(&json!({"extruder": {"temperature": 214.2}}));

    assert_eq!(everything_else.map(draws), before);
    assert_eq!(draws(&nozzle), nozzle_before + 1);

    bench.report(&json!({"extruder": {"temperature": 214.201}}));

    assert_eq!(draws(&nozzle), nozzle_before + 1);
}

#[test]
fn cancel_asks_by_name_before_anything_is_sent() {
    let bench = Bench::printing();
    let controls = Controls::new(bench.link);

    controls.press(&Action::Cancel, RwSignal::new(None));

    assert_eq!(controls.question().unwrap().title, "Cancel benchy.gcode?");
    assert_eq!(bench.answer_everything(), []);

    controls.answer_yes();

    let sent: Vec<_> = bench
        .answer_everything()
        .into_iter()
        .map(|(method, _)| method)
        .collect();

    assert_eq!(sent, [PRINT_CANCEL]);
    assert_eq!(controls.question(), None);
}

#[test]
fn a_target_is_sent_when_it_is_entered_and_never_while_it_is_typed() {
    let bench = Bench::printing();
    let bed = bench
        .link
        .read(Thermal::all)
        .into_iter()
        .find(|thermal| thermal.object == "heater_bed")
        .unwrap();
    let scale = bed.scale.unwrap();
    let link = bench.link;

    let entry = Entry::new(
        link,
        Signal::stored(scale),
        Signal::stored(None),
        Callback::new(move |celsius| link.press(&bed.set_to(celsius))),
    );

    for text in ["7", "70", "700"] {
        entry.take(text.to_owned());
    }

    entry.enter();

    assert_eq!(bench.answer_everything(), []);
    assert_eq!(entry.text(60.0), "700");

    entry.take("70".to_owned());

    assert_eq!(bench.answer_everything(), []);

    entry.enter();
    entry.enter();

    let sent = bench.answer_everything();

    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].0, RUN_GCODE);
    assert!(sent[0].1.to_string().contains("TARGET=70"), "{sent:?}");
}
