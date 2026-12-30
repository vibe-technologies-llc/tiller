use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use leptos::prelude::*;
use serde_json::{Value, json};
use tiller_client::{
    Action, Axis, ChosenStride, DashboardCard, DashboardColumn, DropPlace, FilamentSensor, JobCard,
    Lamp, Output, Session, ShownDashboard, Stride, Strides, Thermal, Tuning,
};

use super::{
    Layout,
    arranger::Arranger,
    chart::follow_the_curve,
    extrude_and_tune::{
        ExtrudeAndTuneCard, follow_the_dial, follow_the_tuning_refusal, follow_the_z_offset,
        follow_whether_the_z_offset_can_be_kept,
    },
    filament::FilamentSensors,
    follow_the_dashboard,
    leave_out::{LeaveOutList, follow_the_parts},
    lights::{LampHandle, follow_the_light, follow_the_lights_refusal},
    macros::{MacroEntry, follow_the_macros},
    moves::{MoveCard, follow_the_axis},
    outputs::{follow_the_output, follow_the_outputs_refusal},
    print::{LeadingPrint, PrintCard, follow_the_print},
    spool::{choose, follow_the_spool, follow_the_spools},
    strides::{follow_the_stride, type_size},
    temperatures::{
        TemperatureReadings, TemperaturesCard, follow_the_sensors, follow_the_temperature,
    },
};
use crate::{
    bench::{Bench, assert_tells_the_share_as_a_figure},
    browser::{dashboard_as_kept, keep_the_dashboard},
    controls::Controls,
    link::Feed,
    pages::ViewerDesk,
    pane::Pane,
    parts::{
        slider::{Figure, Handle},
        target_field::Entry,
    },
    routes::Router,
    wash::PrintColour,
};

const PRINT_CANCEL: &str = "printer.print.cancel";
const RUN_GCODE: &str = "printer.gcode.script";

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

fn idle() -> Value {
    json!({
        "toolhead": {
            "homed_axes": "xy",
            "extruder": "extruder",
            "position": [100.0, 90.0, 5.0, 0.0],
            "axis_minimum": [0.0, 0.0, -2.0, 0.0],
            "axis_maximum": [235.0, 235.0, 250.0, 0.0]
        },
        "gcode_move": {
            "gcode_position": [100.0, 90.0, 5.0, 0.0],
            "homing_origin": [0.0, 0.0, 0.0, 0.0]
        },
        "extruder": {"temperature": 215.0, "target": 215.0, "power": 0.4, "can_extrude": true},
        "print_stats": {"state": "standby"},
        "pause_resume": {"is_paused": false}
    })
}

fn equipped() -> Value {
    json!({
        "configfile": {"settings": {
            "output_pin psu": {"pwm": false},
            "neopixel hood": {"color_order": ["GRB"]},
            "gcode_macro load": {
                "gcode": "M109 S{params.TEMP|default(215)}\nM117 {params.NAME}"
            }
        }},
        "fan": {"speed": 0.4, "rpm": 1_200.0},
        "heater_fan hotend": {"speed": 1.0, "rpm": null},
        "output_pin psu": {"value": 0.0},
        "neopixel hood": {"color_data": [[1.0, 0.5, 0.0, 0.0]]},
        "gcode_macro LOAD": {},
        "print_stats": {"filename": "benchy.gcode", "state": "printing"}
    })
}

fn output(bench: &Bench, object: &str) -> Output {
    bench
        .link
        .read(Output::all)
        .into_iter()
        .find(|output| output.object == object)
        .unwrap()
}

fn usual(strides: &Strides) -> &Stride {
    &strides.all[strides.usual]
}

fn scripts(sent: &[(String, Value)]) -> Vec<&str> {
    sent.iter()
        .filter(|(method, _)| method == RUN_GCODE)
        .filter_map(|(_, params)| params["script"].as_str())
        .collect()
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
    let bench = Bench::with(status());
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
fn a_shutdown_that_waits_is_shown_with_the_print_until_nothing_waits_any_more() {
    let bench = Bench::with(status());
    let card = follow_the_print(bench.link);
    let words = || {
        card.with_untracked(|card| {
            let afterwards = card.as_ref()?.afterwards.as_ref()?;

            Some(afterwards.words.clone())
        })
    };
    let hears_that_waiting_is = |waiting: Value| {
        bench.hear(&json!({
            "jsonrpc": "2.0",
            "method": "notify_tiller_power_waiting_changed",
            "params": [{"waiting": waiting}]
        }));
    };

    assert_eq!(words(), None);

    hears_that_waiting_is(json!({"change": "shutdown", "filename": "benchy.gcode"}));

    assert_eq!(
        words().as_deref(),
        Some("The computer switches off after this print")
    );

    Controls::new(bench.link).press(&Action::CallOffPower, RwSignal::new(None));

    assert_eq!(bench.answer_everything()[0].0, "tiller.power.call_off");

    hears_that_waiting_is(Value::Null);

    assert_eq!(words(), None);
}

#[test]
fn a_tuned_z_offset_is_kept_after_the_print_and_only_once_it_is_agreed_to() {
    let bench = Bench::with(status());
    let controls = Controls::new(bench.link);
    let can_be_kept = follow_whether_the_z_offset_can_be_kept(bench.link);
    let keep = || controls.press(&Action::KeepZOffset, RwSignal::new(None));

    assert!(!can_be_kept.get_untracked());

    bench.report(&json!({
        "configfile": {"settings": {
            "stepper_z": {"endstop_pin": "probe:z_virtual_endstop"}
        }},
        "gcode_move": {"homing_origin": [0.0, 0.0, -0.05, 0.0]}
    }));
    bench.answer_everything();
    keep();

    assert!(can_be_kept.get_untracked());
    assert_eq!(controls.question(), None);

    bench.report(&json!({"print_stats": {"state": "complete"}}));
    bench.answer_everything();
    keep();

    assert_eq!(bench.answer_everything(), []);

    controls.answer_yes();

    assert_eq!(
        scripts(&bench.answer_everything()),
        ["Z_OFFSET_APPLY_PROBE\nSAVE_CONFIG"]
    );
}

#[test]
fn a_temperature_does_not_redraw_the_page() {
    let bench = Bench::with(status());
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
    let bench = Bench::with(status());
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
    let bench = Bench::with(status());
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

#[test]
fn a_jog_and_an_extrusion_send_what_their_step_says() {
    let bench = Bench::with(idle());
    let controls = Controls::new(bench.link);
    let across = Strides::along(Axis::X);
    let filament = Strides::of_filament();

    for (step, line) in [
        (&usual(&across).back, "\nG1 X-10 F6000\n"),
        (&usual(&filament).forth, "\nG1 E10 F300\n"),
        (&usual(&filament).back, "\nG1 E-10 F300\n"),
    ] {
        controls.press(&step.action, RwSignal::new(None));

        let sent = bench.answer_everything();
        let said = scripts(&sent);

        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said[0].contains(line), "{said:?}");
    }
}

fn with_a_long_extrusion() -> Value {
    let mut status = idle();

    status["configfile"] = json!({"settings": {"extruder": {"max_extrude_only_distance": 150}}});
    status
}

#[test]
fn any_step_and_length_can_be_typed_and_moves_nothing_until_it_is_pressed() {
    let bench = Bench::with(with_a_long_extrusion());
    let controls = Controls::new(bench.link);

    for (strides, typed, line) in [
        (Strides::along(Axis::X), "7,5", "G1 X7.5 F6000"),
        (Strides::of_the_z_offset(), "0.02", "Z_ADJUST=0.02"),
        (Strides::of_filament(), "120", "G1 E120 F300"),
    ] {
        let chosen = RwSignal::new(ChosenStride::usual(strides.clone()));
        let stride = follow_the_stride(strides, chosen);

        type_size(bench.link, chosen, typed.to_owned());

        assert_eq!(chosen.read_untracked().problem(), None);
        assert_eq!(bench.answer_everything(), []);

        controls.press(&stride.get_untracked().forth.action, RwSignal::new(None));

        let sent = bench.answer_everything();

        assert!(scripts(&sent)[0].contains(line), "{sent:?}");
    }
}

#[test]
fn a_size_that_does_not_fit_is_told_in_words_and_sends_nothing() {
    let bench = Bench::with(with_a_long_extrusion());

    for (strides, typed, words) in [
        (Strides::along(Axis::X), "ten", "Not a number"),
        (Strides::along(Axis::X), "236", "At most 235 mm"),
        (Strides::of_the_z_offset(), "2", "At most 1 mm"),
        (Strides::of_filament(), "151", "At most 150 mm"),
    ] {
        let chosen = RwSignal::new(ChosenStride::usual(strides));

        type_size(bench.link, chosen, typed.to_owned());

        assert_eq!(chosen.read_untracked().problem(), Some(words));
        assert_eq!(bench.answer_everything(), []);
    }
}

fn typed_speed(bench: &Bench, refused: Option<&str>) -> Figure {
    let link = bench.link;
    let handle = Handle::new(
        link,
        Signal::stored(refused.map(ToOwned::to_owned)),
        Callback::new(move |percent| link.press(&Tuning::Speed.set_to(percent))),
    );
    let dial = follow_the_dial(link, Tuning::Speed);

    Figure::new(handle, Signal::derive(move || dial.get().scale))
}

#[test]
fn a_typed_figure_of_a_slider_is_sent_once_on_enter() {
    let bench = Bench::with(status());

    for (typed, line) in [("87", "M220 S87"), ("87,5", "M220 S87.5")] {
        let figure = typed_speed(&bench, None);

        figure.open(100.0);
        figure.take(typed.to_owned());

        assert_eq!(bench.answer_everything(), []);

        assert!(figure.key("Enter", false));
        assert!(!figure.is_open());

        figure.key("Enter", false);
        figure.leave();

        assert_eq!(scripts(&bench.answer_everything()), [line]);
    }
}

#[test]
fn a_typed_figure_of_a_slider_is_dropped_by_escape_and_by_leaving() {
    let bench = Bench::with(status());
    let figure = typed_speed(&bench, None);

    figure.open(100.0);

    assert_eq!(figure.text(), "100");

    figure.take("150".to_owned());

    assert!(figure.key("Escape", false));
    assert!(!figure.is_open());

    figure.open(100.0);
    figure.take("150".to_owned());
    figure.leave();

    assert!(!figure.is_open());

    figure.key("Enter", false);

    assert_eq!(bench.answer_everything(), []);
}

#[test]
fn a_typed_figure_that_does_not_fit_is_told_in_words_and_not_sent() {
    let bench = Bench::with(status());
    let figure = typed_speed(&bench, None);

    for (typed, words) in [
        ("fast", "Not a number"),
        ("9000", "At most 200"),
        ("0", "At least 1"),
    ] {
        figure.open(100.0);
        figure.take(typed.to_owned());
        figure.key("Enter", false);

        assert!(figure.is_open());
        assert_eq!(figure.problem().as_deref(), Some(words));
        assert_eq!(figure.text(), typed);
        assert_eq!(bench.answer_everything(), []);
    }

    figure.take("90".to_owned());

    assert_eq!(figure.problem(), None);
}

#[test]
fn a_figure_held_down_on_enter_or_refused_sends_nothing() {
    let bench = Bench::with(status());
    let figure = typed_speed(&bench, None);
    let refused = typed_speed(&bench, Some("Not connected to the printer"));

    figure.open(100.0);
    figure.take("150".to_owned());
    figure.key("Enter", true);
    refused.open(100.0);

    assert!(figure.is_open());
    assert!(!refused.is_open());
    assert_eq!(bench.answer_everything(), []);
}

#[test]
fn an_axis_not_homed_shows_a_dash_and_cannot_be_moved() {
    let bench = Bench::with(idle());
    let z = follow_the_axis(bench.link, Axis::Z);
    let up = usual(&Strides::along(Axis::Z)).forth.action.clone();

    let refusal = || {
        bench
            .link
            .read(|session| session.offer(&up).reason().map(ToString::to_string))
    };

    assert_eq!(z.read_untracked().position, "–");
    assert_eq!(refusal(), Some("Home Z first".to_owned()));
    assert!(bench.link.press(&up).is_none());
    assert_eq!(bench.answer_everything(), []);

    bench.report(&json!({"toolhead": {"homed_axes": "xyz"}}));

    assert_eq!(z.read_untracked().position, "5.00");
    assert_eq!(refusal(), None);
}

#[test]
fn a_position_and_the_z_offset_redraw_only_their_own_part() {
    let bench = Bench::with(idle());
    let x = counted(follow_the_axis(bench.link, Axis::X));
    let y = counted(follow_the_axis(bench.link, Axis::Y));
    let speed = counted(follow_the_dial(bench.link, Tuning::Speed));
    let print = counted(follow_the_print(bench.link));
    let shown_offset = follow_the_z_offset(bench.link);
    let offset = counted(shown_offset);

    let still = [draws(&y), draws(&speed), draws(&print)];
    let (x_before, offset_before) = (draws(&x), draws(&offset));

    bench.report(&json!({"gcode_move": {"gcode_position": [101.0, 90.0, 5.0, 0.0]}}));

    assert_eq!(draws(&x), x_before + 1);
    assert_eq!(draws(&offset), offset_before);

    bench.report(&json!({"gcode_move": {"homing_origin": [0.0, 0.0, -0.085, 0.0]}}));

    assert_eq!(shown_offset.get_untracked(), "-0.085 mm");
    assert_eq!(
        (draws(&x), draws(&offset)),
        (x_before + 1, offset_before + 1)
    );
    assert_eq!([draws(&y), draws(&speed), draws(&print)], still);
}

#[test]
fn a_slider_sends_when_it_is_let_go_and_never_while_it_is_dragged() {
    let bench = Bench::with(status());
    let link = bench.link;
    let handle = Handle::new(
        link,
        Signal::stored(None),
        Callback::new(move |percent| link.press(&Tuning::Speed.set_to(percent))),
    );

    for percent in [101.0, 110.0, 120.0] {
        handle.drag(percent);
    }

    assert_eq!(bench.answer_everything(), []);
    assert_eq!(
        Tuning::Speed.set_to(handle.shown(100.0)),
        Action::SetSpeed(1.2)
    );

    handle.release(120.0);

    assert_eq!(scripts(&bench.answer_everything()), ["M220 S120"]);
}

#[test]
fn a_slider_that_is_refused_stays_where_the_printer_has_it() {
    let bench = Bench::with(status());
    let link = bench.link;
    let handle = Handle::new(
        link,
        Signal::stored(Some("Not connected to the printer".to_owned())),
        Callback::new(move |percent| link.press(&Tuning::Flow.set_to(percent))),
    );

    handle.drag(150.0);
    handle.release(150.0);

    assert_eq!(bench.answer_everything(), []);
    assert_eq!(
        Tuning::Flow.set_to(handle.shown(100.0)),
        Action::SetFlow(1.0)
    );
}

#[test]
fn a_light_is_dimmed_with_one_command_once_the_slider_is_let_go() {
    let bench = Bench::with(equipped());
    let link = bench.link;
    let lamp = LampHandle::new(link, link.read(Lamp::all).remove(0));

    let slider = Handle::new(
        link,
        Signal::stored(None),
        Callback::new(move |percent| lamp.dim(percent)),
    );

    for percent in [90.0, 60.0, 40.0] {
        slider.drag(percent);
    }

    assert_eq!(bench.answer_everything(), []);

    slider.release(40.0);

    assert_eq!(
        scripts(&bench.answer_everything()),
        ["SET_LED LED=hood RED=0.4 GREEN=0.2 BLUE=0 SYNC=0"]
    );
}

#[test]
fn a_pin_is_switched_and_shows_it_before_the_printer_reports() {
    let bench = Bench::with(equipped());
    let link = bench.link;
    let supply = output(&bench, "output_pin psu");

    let switch = Handle::of_a_switch(
        link,
        Signal::stored(None),
        Callback::new(move |is_on| link.press(&supply.turned(is_on))),
    );

    switch.turn(true);

    assert!(switch.is_on(false));
    assert_eq!(
        scripts(&bench.answer_everything()),
        ["SET_PIN PIN=psu VALUE=1"]
    );
}

#[test]
fn a_fan_klipper_drives_cannot_be_set() {
    let bench = Bench::with(equipped());
    let hotend = output(&bench, "heater_fan hotend");

    assert!(bench.link.press(&hotend.set_to(50.0)).is_none());
    assert_eq!(bench.answer_everything(), []);
}

#[test]
fn a_macro_is_run_with_what_was_typed_and_without_what_was_not() {
    let bench = Bench::with(equipped());
    let load = follow_the_macros(bench.link).get_untracked().remove(0);

    let entry = MacroEntry::new(bench.link, Controls::new(bench.link), &load);

    entry.turn_over();
    entry.take(1, "PLA; M112".to_owned());
    entry.enter();

    assert_eq!(bench.answer_everything(), []);

    entry.take(1, "red pla".to_owned());
    entry.enter();
    entry.enter();

    assert_eq!(
        scripts(&bench.answer_everything()),
        ["LOAD NAME=\"red pla\""]
    );
}

#[test]
fn a_reading_of_an_output_or_a_light_redraws_its_own_row() {
    let bench = Bench::with(equipped());
    let follow = |object: &str| counted(follow_the_output(bench.link, object.to_owned()));
    let light = counted(follow_the_light(
        bench.link,
        "neopixel hood".to_owned(),
        Signal::stored(None),
    ));
    let (fan, supply) = (follow("fan"), follow("output_pin psu"));
    let rows = counted(bench.link.follow(Feed::Printer, Output::all));
    let lamps = counted(bench.link.follow(Feed::Printer, Lamp::all));
    let macros = counted(follow_the_macros(bench.link));

    let still = [&supply, &rows, &lamps, &macros];
    let before = still.map(draws);
    let (fan_before, light_before) = (draws(&fan), draws(&light));

    bench.report(&json!({"fan": {"rpm": 1_300.0}}));

    assert_eq!((draws(&fan), draws(&light)), (fan_before + 1, light_before));

    bench.report(&json!({"neopixel hood": {"color_data": [[0.0, 0.0, 1.0, 0.0]]}}));

    assert_eq!(
        (draws(&fan), draws(&light)),
        (fan_before + 1, light_before + 1)
    );
    assert_eq!(still.map(draws), before);
}

#[test]
fn a_klipper_that_shut_down_is_said_once_for_each_card() {
    let bench = Bench::with(equipped());
    let cards = [
        follow_the_tuning_refusal(bench.link),
        follow_the_outputs_refusal(bench.link),
        follow_the_lights_refusal(bench.link),
    ];

    assert_eq!(cards.map(|card| card.get_untracked()), [None, None, None]);

    bench.report(&json!({"webhooks": {"state": "shutdown", "state_message": "Stopped"}}));

    assert_eq!(
        cards.map(|card| card.get_untracked()),
        [(); 3].map(|()| Some("Klipper has shut down. Restart it first".to_owned()))
    );
}

#[test]
fn a_reading_does_not_lay_the_dashboard_out_again_and_a_moved_card_does() {
    let bench = Bench::keeping(&json!({}), status());
    let shown = follow_the_dashboard(bench.link);
    let drawn = counted(shown);
    let before = draws(&drawn);

    bench.report(&json!({"extruder": {"temperature": 190.0}}));

    assert_eq!(draws(&drawn), before);

    let arranger = Arranger::new(bench.link, Pane::new(), Controls::new(bench.link));
    let to_the_top_of_the_second = DropPlace {
        column: DashboardColumn::Second,
        gap: 0,
    };

    arranger.drop_at(DashboardCard::Print, to_the_top_of_the_second);
    arranger.drop_at(DashboardCard::Temperatures, to_the_top_of_the_second);

    let sent = bench.answer_everything();

    assert_eq!(sent[0].0, "server.database.post_item");
    assert_eq!(
        sent[0].1["value"],
        json!([
            ["camera", "extrude-and-tune", "spool", "outputs", "lights"],
            ["print", "temperatures", "moves", "macros"]
        ])
    );
    assert!(
        sent[1..]
            .iter()
            .all(|(method, _)| method == "server.database.get_item")
    );
}

#[test]
fn a_card_is_moved_and_hidden_by_its_buttons_and_the_print_stays() {
    let kept = json!({"dashboard": {
        "columns": [["print", "extrude-and-tune"], ["temperatures", "moves"]]
    }});
    let bench = Bench::keeping(&kept, status());
    let arranger = Arranger::new(bench.link, Pane::new(), Controls::new(bench.link));

    let asked_after = |card, deed| {
        arranger.press(card, deed);
        bench.answer_everything().first().cloned()
    };

    let hidden = asked_after(DashboardCard::Moves, 3).unwrap();

    assert_eq!(hidden.1["key"], json!(["dashboard", "hidden", "moves"]));
    assert_eq!(asked_after(DashboardCard::Print, 3), None);
    assert_eq!(asked_after(DashboardCard::Print, 0), None);

    let moved = asked_after(DashboardCard::Print, 1).unwrap();

    assert_eq!(moved.1["key"], json!(["dashboard", "columns"]));
}

#[test]
fn a_page_opens_with_the_dashboard_this_browser_saw_last() {
    keep_the_dashboard(Some(r#"{"columns": [["temperatures", "print"]]}"#));

    let bench = Bench::before_the_server_answers();

    assert_eq!(
        bench
            .link
            .read(|session| ShownDashboard::of(session).first[0]),
        DashboardCard::Temperatures
    );
}

#[test]
fn the_dashboard_that_is_read_is_remembered_and_the_usual_one_is_forgotten() {
    let laid_out = json!({"dashboard": {"columns": [["temperatures", "print"]]}});
    let mut bench = Bench::keeping(&laid_out, status());

    assert!(dashboard_as_kept().unwrap().contains("temperatures"));

    bench.answers(
        "server.database.get_item",
        json!({"namespace": "tiller_settings", "key": null, "value": {}}),
    );
    bench.link.check_now();
    bench.answer_everything();

    assert_eq!(dashboard_as_kept(), None);
}

fn beside_spoolman(status: Value) -> Bench {
    let mut bench = Bench::beside(
        json!({
            "klippy_connected": true, "klippy_state": "ready",
            "moonraker_version": "v0.9.3", "components": ["spoolman"]
        }),
        status,
    );
    let listed = json!([
        {"id": 3, "filament": {"name": "Galaxy Black"}},
        {"id": 7, "filament": {"name": "Signal Red"}}
    ]);

    bench.answers(
        "server.spoolman.status",
        json!({"spoolman_connected": true, "pending_reports": [], "spool_id": null}),
    );
    bench.answers(
        "server.spoolman.proxy",
        json!({"response": listed, "error": null}),
    );
    bench.link.open_the_spool_list();
    bench.answer_everything();

    bench
}

#[test]
fn a_spool_is_chosen_changed_and_taken_away() {
    let mut bench = beside_spoolman(idle());

    let controls = Controls::new(bench.link);
    let card = follow_the_spool(bench.link);
    let choices = follow_the_spools(bench.link, RwSignal::new(String::new()));
    let sent = RwSignal::new(None);
    let title = move || card.get_untracked().spool.map(|spool| spool.title);

    for (row, chosen, shown) in [
        (1, json!(3), Some("Galaxy Black")),
        (2, json!(7), Some("Signal Red")),
        (0, Value::Null, None),
    ] {
        let choice = choices.get_untracked().rows[row].clone();

        bench.answers("server.spoolman.post_spool_id", json!({"spool_id": chosen}));
        choose(controls, &choice, sent);

        let asked = bench.answer_everything();

        assert_eq!(asked[0].0, "server.spoolman.post_spool_id");
        assert_eq!(title().as_deref(), shown);
    }
}

#[test]
fn the_spool_is_changed_under_a_print_only_after_a_yes() {
    let bench = beside_spoolman(status());

    let controls = Controls::new(bench.link);
    let choices = follow_the_spools(bench.link, RwSignal::new("galaxy".to_owned()));
    let choice = choices.get_untracked().rows[1].clone();

    choose(controls, &choice, RwSignal::new(None));

    assert_eq!(bench.answer_everything(), []);
    assert_eq!(
        controls.question().unwrap().title,
        "Change to Galaxy Black during this print?"
    );

    controls.answer_yes();

    assert_eq!(
        bench.answer_everything()[0],
        (
            "server.spoolman.post_spool_id".to_owned(),
            json!({"spool_id": 3})
        )
    );
}

#[test]
fn a_sensor_beside_klipper_has_a_row_with_its_unit_and_line() {
    let mut bench = Bench::beside(
        json!({
            "klippy_connected": true, "klippy_state": "ready",
            "moonraker_version": "v0.9.3", "components": ["sensor"]
        }),
        status(),
    );

    let rows = follow_the_sensors(bench.link);

    bench.answers(
        "server.sensors.list",
        json!({"sensors": {"box": {
            "id": "box", "friendly_name": "Box", "type": "file", "values": {"humidity": 45.5},
            "parameter_info": [{"name": "humidity", "units": "%"}]
        }}}),
    );
    bench.answers(
        "server.sensors.measurements",
        json!({"box": {"humidity": [40.0, 45.5]}}),
    );
    bench.hear(&json!({
        "jsonrpc": "2.0", "method": "notify_sensor_update",
        "params": [{"box": {"humidity": 45.5}}]
    }));
    bench.answer_everything();

    let row = rows.get_untracked().remove(0);

    assert_eq!((row.name.as_str(), row.value.as_str()), ("Box", "45.5 %"));
    assert_eq!(row.trace.unwrap().range, "40.0 % to 45.5 %");

    bench.report(&json!({"extruder": {"temperature": 214.2}}));

    assert_eq!(rows.get_untracked()[0].value, "45.5 %");
}

fn laid_out_as(columns: &Value) -> Layout {
    let bench = Bench::keeping(&json!({"dashboard": {"columns": columns}}), status());

    Layout::of(&follow_the_dashboard(bench.link).get_untracked())
}

#[test]
fn the_print_leads_while_it_is_first_in_the_first_column_and_is_a_card_elsewhere() {
    let leading = laid_out_as(&json!([["print", "camera"], ["temperatures"]]));
    let second_in_its_column = laid_out_as(&json!([["camera", "print"], ["temperatures"]]));
    let in_the_second_column = laid_out_as(&json!([["camera"], ["print", "temperatures"]]));

    assert!(leading.is_led_by_the_print);
    assert!(!leading.first.contains(&DashboardCard::Print));
    assert!(!leading.is_alone);

    assert!(!second_in_its_column.is_led_by_the_print);
    assert_eq!(second_in_its_column.first[1], DashboardCard::Print);
    assert!(!in_the_second_column.is_led_by_the_print);
    assert_eq!(in_the_second_column.second[0], DashboardCard::Print);
}

#[test]
fn a_first_column_that_held_only_the_print_leaves_its_room_to_the_second() {
    let kept = json!({
        "columns": [["print"], ["temperatures"]],
        "hidden": {
            "camera": true, "extrude-and-tune": true, "spool": true, "outputs": true,
            "lights": true, "moves": true, "macros": true
        }
    });
    let bench = Bench::keeping(&json!({"dashboard": kept}), status());

    let layout = Layout::of(&follow_the_dashboard(bench.link).get_untracked());

    assert!(layout.is_led_by_the_print);
    assert_eq!(layout.first, []);
    assert!(layout.is_alone);
}

fn drawn_with_a_print<View: IntoView>(view: impl FnOnce() -> View) -> String {
    let bench = Bench::with(status());
    let _it_may_be_there_already = any_spawner::Executor::init_futures_executor();

    provide_context(bench.link);
    provide_context(Router::that_stays_at_home());
    provide_context(ViewerDesk::new(bench.link));
    provide_context(Controls::new(bench.link));
    provide_context(PrintColour::new());

    view().into_view().to_html()
}

#[test]
fn the_leading_print_tells_its_progress_as_a_figure_and_draws_no_bar_and_no_panel() {
    let html = drawn_with_a_print(|| view! { <LeadingPrint /> });

    assert_tells_the_share_as_a_figure(&html);

    assert!(!html.contains("class=\"card\""), "{html}");
}

#[test]
fn a_print_moved_from_the_top_is_bare_as_in_the_desktop_app() {
    let html = drawn_with_a_print(|| view! { <PrintCard /> });

    assert_tells_the_share_as_a_figure(&html);

    assert!(!html.contains("class=\"card\""), "{html}");
    assert!(!html.contains("card-head"), "{html}");
    assert!(html.contains("aria-label=\"Print\""), "{html}");
}

fn drawn_leading(bench: &Bench) -> String {
    let _it_may_be_there_already = any_spawner::Executor::init_futures_executor();

    provide_context(bench.link);
    provide_context(Router::that_stays_at_home());
    provide_context(ViewerDesk::new(bench.link));
    provide_context(Controls::new(bench.link));
    provide_context(PrintColour::new());

    view! { <LeadingPrint /> }.to_html()
}

fn assert_shows(html: &str, words: &[&str]) {
    for word in words {
        assert!(html.contains(word), "{word} is missing in {html}");
    }
}

#[test]
fn the_leading_print_keeps_its_facts_deeds_and_what_follows() {
    let bench = Bench::with(status());

    bench.hear(&json!({
        "jsonrpc": "2.0",
        "method": "notify_tiller_power_waiting_changed",
        "params": [{"waiting": {"change": "shutdown", "filename": "benchy.gcode"}}]
    }));

    let html = drawn_leading(&bench);

    assert_shows(
        &html,
        &[
            "benchy.gcode",
            "Printing for",
            ">Pause<",
            "Cancel print",
            "View toolpaths",
            "The computer switches off after this print",
        ],
    );
}

#[test]
fn an_ended_leading_print_says_why_and_has_no_figure() {
    let bench = Bench::with(json!({
        "print_stats": {"filename": "benchy.gcode", "state": "error", "message": "Extrude below minimum temp"},
        "virtual_sdcard": {"progress": 0.25}
    }));

    let html = drawn_leading(&bench);

    assert_shows(
        &html,
        &["benchy.gcode", "Extrude below minimum temp", "Print again"],
    );

    assert!(!html.contains("progressbar"), "{html}");
    assert!(!html.contains("Cancel print"), "{html}");
}

#[test]
fn old_numbers_are_marked_on_the_leading_print() {
    let bench = Bench::with(status());

    bench.link.change(Session::closed);

    let html = drawn_leading(&bench);

    assert_shows(&html, &["Not up to date", "benchy.gcode"]);
}

#[test]
fn the_leading_place_says_so_when_nothing_prints() {
    let bench = Bench::with(idle());

    let html = drawn_leading(&bench);

    assert_shows(&html, &["class=\"print-idle\"", "Nothing is printing"]);
}

fn drawn_card<View: IntoView>(bench: &Bench, view: impl FnOnce() -> View) -> String {
    let _it_may_be_there_already = any_spawner::Executor::init_futures_executor();

    provide_context(bench.link);
    provide_context(Router::that_stays_at_home());
    provide_context(Controls::new(bench.link));

    view().into_view().to_html()
}

fn seen(html: &str) -> String {
    let mut seen = String::new();
    let mut rest = html;

    while let Some(at) = rest.find("class=\"unseen\">") {
        let opening = rest[..at].rfind("<span").unwrap();
        let (before, hidden) = rest.split_at(opening);

        seen.push_str(before);
        rest = hidden.split_once("</span>").map_or("", |(_, after)| after);
    }

    seen.push_str(rest);
    seen
}

fn times(html: &str, words: &str) -> usize {
    seen(html).matches(words).count()
}

fn head_of(html: &str) -> &str {
    let (head, _) = html.split_once("</header>").unwrap();

    head
}

fn place_of(html: &str, words: &str) -> usize {
    html.find(words)
        .unwrap_or_else(|| panic!("{words} is missing in {html}"))
}

fn printing() -> Value {
    let mut status = idle();

    status["print_stats"] = json!({"filename": "benchy.gcode", "state": "printing"});
    status
}

#[test]
fn how_ready_the_extruder_and_the_axes_are_stands_once_in_the_head_of_its_card() {
    let bench = Bench::with(printing());

    let extrude = drawn_card(&bench, || view! { <ExtrudeAndTuneCard /> });
    let moves = drawn_card(&bench, || view! { <MoveCard /> });

    for html in [&extrude, &moves] {
        assert_eq!(times(html, "Not during a print"), 1, "{html}");
        assert_eq!(times(head_of(html), "Not during a print"), 1, "{html}");
    }
}

#[test]
fn a_reason_for_the_whole_of_extrude_and_tune_leaves_the_head_to_the_title() {
    let bench = Bench::with(idle());

    bench.report(&json!({"webhooks": {"state": "shutdown", "state_message": "Stopped"}}));

    let html = drawn_card(&bench, || view! { <ExtrudeAndTuneCard /> });
    let reason = "Klipper has shut down. Restart it first";

    assert_eq!(times(&html, reason), 1, "{html}");
    assert_eq!(times(head_of(&html), reason), 0, "{html}");
}

#[test]
fn a_size_stands_between_its_two_steps_with_its_unit_and_keeps_its_name() {
    let bench = Bench::with(idle());

    let html = drawn_card(&bench, || view! { <ExtrudeAndTuneCard /> });

    for (name, back, forth) in [
        ("Length of filament, mm", ">Retract<", ">Extrude<"),
        ("Step of the Z offset, mm", ">Closer<", ">Farther<"),
    ] {
        let field = place_of(&html, &format!("aria-label=\"{name}\""));
        let line = html[..field].rfind("stepper-line").unwrap();
        let after = &html[field..];
        let unit = place_of(after, "class=\"unit\">mm");

        assert!(html[line..field].contains(back), "{name}: {html}");
        assert!(unit < place_of(after, forth), "{name}: {html}");
    }
}

#[test]
fn move_presses_stand_around_their_size_and_keep_their_names() {
    let bench = Bench::with(idle());

    let html = drawn_card(&bench, || view! { <MoveCard /> });
    let places = [
        "Move Y by +10 mm",
        "Move X by -10 mm",
        "Step of X and Y, mm",
        "Move X by +10 mm",
        "Move Y by -10 mm",
        "Move Z by +1 mm",
        "Step of Z, mm",
        "Move Z by -1 mm",
    ]
    .map(|name| place_of(&html, &format!("aria-label=\"{name}\"")));

    assert!(places.is_sorted(), "{places:?} {html}");
}

#[test]
fn the_heaters_come_before_the_chart_and_the_sensors_after_it() {
    let bench = Bench::with(json!({
        "extruder": {"temperature": 214.96, "target": 215.0, "power": 0.42},
        "heater_bed": {"temperature": 60.0, "target": 60.0, "power": 0.1},
        "temperature_sensor chamber": {"temperature": 35.0},
        "configfile": {"settings": {
            "extruder": {"min_temp": 0, "max_temp": 300},
            "heater_bed": {"min_temp": 0, "max_temp": 110}
        }}
    }));

    let thermals = bench.link.follow(Feed::Printer, Thermal::all);
    let sensors = follow_the_sensors(bench.link);

    let html = drawn_card(&bench, || {
        view! {
            <TemperatureReadings thermals sensors>
                <figure class="chart"></figure>
            </TemperatureReadings>
        }
    });
    let places = [
        "aria-label=\"Heaters\"",
        "aria-label=\"Target of Extruder, ",
        "aria-label=\"Target of Bed, ",
        "class=\"chart\"",
        "aria-label=\"Sensors\"",
        "title=\"Chamber\"",
    ]
    .map(|words| place_of(&html, words));

    assert!(places.is_sorted(), "{places:?} {html}");
}

#[test]
fn a_printer_with_only_a_filament_sensor_shows_it_on_the_card_and_its_state_in_words() {
    let bench = Bench::with(json!({
        "filament_switch_sensor runout": {"enabled": true, "filament_detected": false}
    }));

    let html = drawn_card(&bench, || view! { <TemperaturesCard /> });
    let places = [
        "aria-label=\"Filament sensors\"",
        "role=\"switch\"",
        "aria-checked=\"true\"",
        "Runout",
        "data-tone=\"warning\"",
        "No filament",
    ]
    .map(|words| place_of(&html, words));

    assert!(places.is_sorted(), "{places:?} {html}");
    assert!(!html.contains("aria-label=\"Heaters\""), "{html}");
    assert!(!html.contains("No temperatures"), "{html}");
}

#[test]
fn a_printer_without_a_filament_sensor_gets_no_list_of_them() {
    let bench = Bench::with(status());
    let sensors = bench.link.follow(Feed::Printer, FilamentSensor::all);

    let html = drawn_card(&bench, || view! { <FilamentSensors sensors /> });

    assert!(!html.contains("Filament sensors"), "{html}");
    assert!(!html.contains("role=\"switch\""), "{html}");
}

fn plate() -> Value {
    let mut status = status();

    status["exclude_object"] = json!({
        "objects": [{"name": "CUBE_1"}, {"name": "CUBE_2"}],
        "excluded_objects": [],
        "current_object": "CUBE_1"
    });
    status
}

#[test]
fn the_parts_are_closed_at_first_and_open_to_a_named_press_for_each_one() {
    let bench = Bench::with(plate());

    provide_context(bench.link);
    provide_context(Controls::new(bench.link));

    let list = follow_the_parts(bench.link);
    let closed = view! { <LeaveOutList list /> }.to_html();
    let open = view! { <LeaveOutList list is_open_at_first=true /> }.to_html();

    assert!(closed.contains("aria-expanded=\"false\""), "{closed}");
    assert!(closed.contains("2 parts"), "{closed}");
    assert!(!closed.contains("CUBE_1"), "{closed}");

    assert!(open.contains("aria-expanded=\"true\""), "{open}");
    assert!(open.contains("Printing now"), "{open}");
    assert!(open.contains("aria-label=\"Leave out CUBE_1\""), "{open}");
    assert!(open.contains("aria-label=\"Leave out CUBE_2\""), "{open}");
}

#[test]
fn leaving_out_a_part_asks_by_name_and_the_row_then_says_so_instead() {
    let bench = Bench::with(plate());

    provide_context(bench.link);
    provide_context(Controls::new(bench.link));

    let controls = Controls::new(bench.link);
    let list = follow_the_parts(bench.link);
    let leave_out = list.with_untracked(|list| list.as_ref().unwrap().rows[1].leave_out.clone());

    controls.press(&leave_out, RwSignal::new(None));

    assert_eq!(controls.question().unwrap().title, "Leave out CUBE_2?");
    assert_eq!(scripts(&bench.answer_everything()), [] as [&str; 0]);

    controls.answer_yes();

    assert_eq!(
        scripts(&bench.answer_everything()),
        ["EXCLUDE_OBJECT NAME=CUBE_2"]
    );

    bench.report(&json!({"exclude_object": {"excluded_objects": ["CUBE_2"]}}));

    let open = view! { <LeaveOutList list is_open_at_first=true /> }.to_html();

    assert!(open.contains("2 parts, 1 left out"), "{open}");
    assert!(open.contains("Left out"), "{open}");
    assert!(!open.contains("aria-label=\"Leave out CUBE_2\""), "{open}");
}

#[test]
fn a_file_without_labels_leaves_no_trace_of_parts_in_the_card() {
    let bench = Bench::with(status());
    let list = follow_the_parts(bench.link);

    assert_eq!(list.get_untracked(), None);
}
