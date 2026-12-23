use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{
    Action, Axis, Blank, Chart, ChartMoment, Fact, JobCard, Offer, Phase, Plot, Readiness, Session,
    SessionOptions, ShownAxis, ShownTemperature, Thermal, Tone, Tuning,
};
use tiller_protocol::{Request, calls::server::ClientKind};

const TEN_IN_THE_MORNING: Duration = Duration::from_hours(472_210);

struct Bench {
    session: Session,
    klippy: &'static str,
    status: Value,
    metadata: Value,
    now: Duration,
}

impl Bench {
    fn new(status: Value) -> Self {
        Self {
            session: Session::new(SessionOptions::new("test", "1", ClientKind::Other)),
            klippy: "ready",
            status,
            metadata: json!({"filename": "parts/benchy.gcode"}),
            now: TEN_IN_THE_MORNING,
        }
    }

    fn live(status: Value) -> Self {
        let mut bench = Self::new(status);

        bench.connect();

        assert_eq!(bench.session.phase(), Phase::Live);

        bench
    }

    fn connect(&mut self) {
        self.session.opened(self.now);
        self.converse();
    }

    fn converse(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let result = match request.method.as_str() {
                "server.info" => json!({
                    "klippy_connected": true,
                    "klippy_state": self.klippy,
                    "moonraker_version": "v0.9.3"
                }),
                "printer.info" => json!({"state": self.klippy, "state_message": ""}),

                "printer.objects.list" => {
                    json!({"objects": self.status.as_object().unwrap().keys().collect::<Vec<_>>()})
                }

                "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": self.status}),
                "server.files.metadata" => self.metadata.clone(),
                "server.temperature_store" => json!({}),
                "server.gcode_store" => json!({"gcode_store": []}),
                _ => json!("ok"),
            };

            let answer = json!({"jsonrpc": "2.0", "id": request.id, "result": result});

            self.session
                .received(self.now, &answer.to_string())
                .unwrap();
        }
    }

    fn report(&mut self, status: &Value) {
        let news = json!({
            "jsonrpc": "2.0",
            "method": "notify_status_update",
            "params": [status, 2.0]
        });

        self.session.received(self.now, &news.to_string()).unwrap();
        self.converse();
    }

    fn card(&self) -> Option<JobCard> {
        JobCard::of(&self.session, |_| 3_600)
    }

    fn deed(&self) -> (String, Offer) {
        let deed = self.card().unwrap().deed;

        (deed.label, self.session.offer(&deed.action))
    }
}

fn printer(state: &str) -> Value {
    json!({
        "print_stats": {
            "filename": "parts/benchy.gcode",
            "state": state,
            "total_duration": 4_000.0,
            "print_duration": 3_600.0,
            "filament_used": 3_210.0,
            "info": {"total_layer": 40, "current_layer": 12}
        },
        "virtual_sdcard": {"progress": 0.25},
        "display_status": {"progress": 0.25, "message": " Layer 12 "},
        "pause_resume": {"is_paused": state == "paused"},
        "gcode_move": {"speed_factor": 1.2, "extrude_factor": 0.95}
    })
}

fn heated() -> Value {
    json!({
        "configfile": {"settings": {
            "extruder": {"min_temp": 5, "max_temp": 285},
            "heater_bed": {"min_temp": 0, "max_temp": 110},
            "temperature_fan box": {"min_temp": 0, "max_temp": 70}
        }},
        "extruder": {"temperature": 214.96, "target": 215.0, "power": 0.42},
        "heater_bed": {"temperature": 21.0, "target": 0.0, "power": 0.0},
        "temperature_fan box": {"temperature": 30.0, "target": 40.0, "speed": 0.2},
        "temperature_sensor pi": {"temperature": 50.0},
        "temperature_sensor lost": {"temperature": null}
    })
}

fn facts(card: &JobCard) -> Vec<(&str, &str)> {
    card.facts
        .iter()
        .map(|Fact { label, value }| (*label, value.as_str()))
        .collect()
}

#[test]
fn a_running_print_tells_what_it_is_how_far_it_is_and_when_it_is_done() {
    let mut bench = Bench::new(printer("printing"));

    bench.metadata = json!({
        "filename": "parts/benchy.gcode",
        "estimated_time": 7_500.0,
        "filament_total": 9_159.0
    });
    bench.connect();

    let card = bench.card().unwrap();

    assert_eq!(card.name, "benchy.gcode");
    assert_eq!((card.headline, card.tone), ("Printing", Tone::Good));
    assert_eq!(card.message, "Layer 12");
    assert_eq!(card.share, "25.0 %");
    assert_eq!(card.left.as_deref(), Some("1 h 05 min"));
    assert!(card.can_end && !card.is_old);
    assert_eq!(
        facts(&card),
        [
            ("Done at", "12:05"),
            ("Layer", "12 of 40"),
            ("Printing for", "1 h 00 min"),
            ("Filament", "3.21 m of 9.16 m"),
            ("Speed", "120 %"),
            ("Flow", "95 %"),
        ]
    );
    assert_eq!(bench.deed(), ("Pause".to_owned(), Offer::Ready));
}

#[test]
fn a_paused_print_can_go_on_or_end_but_nobody_knows_when_it_is_done() {
    let bench = Bench::live(printer("paused"));

    let card = bench.card().unwrap();

    assert_eq!((card.headline, card.tone), ("Paused", Tone::Warning));
    assert_eq!(facts(&card)[0], ("Done at", "–"));
    assert_eq!(card.left.as_deref(), Some("3 h 00 min"));
    assert!(card.can_end);
    assert_eq!(bench.deed(), ("Resume".to_owned(), Offer::Ready));
}

#[test]
fn a_print_klipper_calls_printing_while_it_is_paused_offers_to_go_on() {
    let mut bench = Bench::live(printer("printing"));

    bench.report(&json!({"pause_resume": {"is_paused": true}}));

    assert_eq!(bench.card().unwrap().headline, "Paused");
    assert_eq!(bench.deed(), ("Resume".to_owned(), Offer::Ready));
}

#[test]
fn an_ended_print_says_what_became_of_it_and_asks_before_it_is_printed_again() {
    let ends = [
        ("complete", "Finished", Tone::Good, ""),
        ("cancelled", "Cancelled", Tone::Quiet, ""),
        ("error", "Failed", Tone::Danger, "Move out of range"),
    ];

    for (state, headline, tone, message) in ends {
        let mut bench = Bench::live(printer(state));

        bench.report(&json!({"print_stats": {"message": message}}));

        let card = bench.card().unwrap();
        let (label, offer) = bench.deed();

        assert_eq!((card.headline, card.tone), (headline, tone));
        assert_eq!(card.message, message);
        assert_eq!(card.left, None);
        assert!(!card.can_end);
        assert_eq!(
            facts(&card),
            [
                ("Printed for", "1 h 00 min"),
                ("With pauses", "1 h 06 min"),
                ("Filament", "3.21 m"),
            ]
        );
        assert_eq!(label, "Print again");
        assert_eq!(offer.question().unwrap().title, "Print benchy.gcode?");
        assert_eq!(
            card.deed.action,
            Action::Start {
                file: "parts/benchy.gcode".to_owned()
            }
        );
    }
}

#[test]
fn a_print_out_of_reach_stays_marked_old_and_nothing_can_be_pressed() {
    let mut bench = Bench::live(printer("printing"));

    bench.session.closed();

    let card = bench.card().unwrap();

    assert!(card.is_old);
    assert_eq!((card.headline, card.tone), ("Printing", Tone::Quiet));
    assert_eq!(card.left, None);
    assert_eq!(facts(&card)[0], ("Done at", "–"));
    assert!(!bench.deed().1.is_offered());
    assert!(!bench.session.offer(&Action::Cancel).is_offered());
}

#[test]
fn a_print_that_a_shutdown_ended_is_not_said_to_go_on() {
    let mut bench = Bench::live(printer("printing"));

    bench.klippy = "shutdown";
    bench.report(&json!({"webhooks": {"state": "shutdown", "state_message": "MCU stopped"}}));

    let card = bench.card().unwrap();

    assert_eq!(card.tone, Tone::Quiet);
    assert_eq!(card.left, None);
    assert!(!bench.deed().1.is_offered());
}

#[test]
fn a_card_with_nothing_to_show_says_what_would_put_something_there() {
    let away = Bench::new(json!({}));
    let idle = Bench::live(printer("standby"));

    assert_eq!(idle.card(), None);
    assert_eq!(
        Blank::without_a_print(&idle.session).title,
        "Nothing is printing"
    );
    assert_eq!(away.card(), None);
    assert_eq!(
        Blank::without_a_print(&away.session).title,
        "No print to show"
    );
    assert!(
        Blank::without_temperatures(&idle.session)
            .words
            .contains("no heater")
    );
    assert!(
        Blank::without_temperatures(&away.session)
            .words
            .contains("once Klipper answers")
    );
}

#[test]
fn heaters_come_first_then_fans_with_a_target_then_what_only_measures() {
    let bench = Bench::live(heated());

    let all = Thermal::all(&bench.session);
    let listed: Vec<_> = all
        .iter()
        .map(|thermal| {
            (
                thermal.name.as_str(),
                thermal.scale.map(|scale| scale.highest),
                thermal.line,
            )
        })
        .collect();

    assert_eq!(
        listed,
        [
            ("Extruder", Some(285.0), Some(0)),
            ("Bed", Some(110.0), Some(1)),
            ("Box", Some(70.0), Some(2)),
            ("Lost", None, Some(3)),
            ("Pi", None, Some(4)),
        ]
    );
}

#[test]
fn a_reading_shows_its_power_and_target_and_grows_old_with_the_link() {
    let mut bench = Bench::live(heated());
    let shown = |bench: &Bench, object| ShownTemperature::of(&bench.session, object);

    let extruder = shown(&bench, "extruder");
    let fan = shown(&bench, "temperature_fan box");
    let lost = shown(&bench, "temperature_sensor lost");

    assert_eq!(extruder.temperature, "215.0 °C");
    assert_eq!(extruder.power.as_deref(), Some("42 %"));
    assert!(extruder.is_on && !extruder.is_old);
    assert!((extruder.target - 215.0).abs() < f64::EPSILON);
    assert_eq!(fan.power.as_deref(), Some("20 %"));
    assert_eq!((lost.temperature.as_str(), lost.power), ("–", None));
    assert!(!shown(&bench, "heater_bed").is_on);

    bench.session.closed();

    let old = shown(&bench, "extruder");

    assert!(old.is_old);
    assert_eq!(old.temperature, "215.0 °C");
    assert_eq!(Thermal::all(&bench.session).len(), 5);
}

#[test]
fn a_target_set_or_switched_off_is_held_to_what_the_heater_takes() {
    let bench = Bench::live(heated());
    let extruder = &Thermal::all(&bench.session)[0];

    let offered = |celsius| bench.session.offer(&extruder.set_to(celsius));

    assert_eq!(offered(215.0), Offer::Ready);
    assert_eq!(offered(0.0), Offer::Ready);
    assert_eq!(
        offered(3.0).reason().unwrap().to_string(),
        "At least 5 °C, or off"
    );
    assert_eq!(
        offered(286.0).reason().unwrap().to_string(),
        "At most 285 °C"
    );
}

#[test]
fn sensors_named_alike_are_told_apart_and_a_heater_without_limits_still_has_some() {
    let bench = Bench::live(json!({
        "heater_generic chamber": {"temperature": 40.0, "target": 0.0},
        "temperature_sensor chamber": {"temperature": 41.0},
        "temperature_sensor pi": {"temperature": 50.0}
    }));

    let all = Thermal::all(&bench.session);
    let names: Vec<_> = all.iter().map(|thermal| thermal.name.as_str()).collect();

    assert_eq!(
        names,
        ["heater_generic chamber", "temperature_sensor chamber", "Pi"]
    );
    assert!((all[0].scale.unwrap().highest - 500.0).abs() < f64::EPSILON);
}

#[test]
fn of_thirty_sensors_the_chart_draws_the_first_few_and_the_list_shows_all() {
    let sensors: serde_json::Map<_, _> = (0..30)
        .map(|index| {
            (
                format!("temperature_sensor s{index:02}"),
                json!({"temperature": 20 + index}),
            )
        })
        .collect();
    let mut bench = Bench::live(Value::Object(sensors));

    bench.now += Duration::from_secs(1);
    bench.session.tick(bench.now);

    let plot = Plot {
        width: 300.0,
        height: 200.0,
        span: Chart::SPAN,
    };
    let chart = Chart::of(&bench.session, plot);
    let moment = ChartMoment::of(&bench.session, Chart::SPAN, 1.0).unwrap();

    assert_eq!(Thermal::all(&bench.session).len(), 30);
    assert_eq!(chart.lines.len(), Thermal::LINES);
    assert_eq!(chart.lines[5].colour, 5);
    assert!(chart.in_words().starts_with("S00: 20.0 °C"));
    assert_eq!(moment.values.len(), Thermal::LINES);
    assert_eq!(moment.when, "Now");
}

fn movable(homed_axes: &str) -> Value {
    json!({
        "toolhead": {
            "homed_axes": homed_axes,
            "extruder": "extruder",
            "position": [100.0, 90.0, 5.0, 0.0],
            "axis_minimum": [0.0, 0.0, -2.0, 0.0],
            "axis_maximum": [235.0, 235.0, 250.0, 0.0]
        },
        "gcode_move": {
            "speed_factor": 1.2,
            "extrude_factor": 0.95,
            "gcode_position": [100.0, 90.0, 5.05, 0.0],
            "homing_origin": [0.0, 0.0, -0.05, 0.0]
        },
        "configfile": {"settings": {"extruder": {"min_extrude_temp": 170}}},
        "extruder": {"temperature": 21.0, "target": 0.0, "power": 0.0, "can_extrude": false},
        "print_stats": {"state": "standby"},
        "pause_resume": {"is_paused": false},
        "virtual_sdcard": {}
    })
}

fn positions(bench: &Bench) -> [String; 3] {
    Axis::ALL.map(|axis| ShownAxis::of(&bench.session, axis).position)
}

#[test]
fn an_axis_shows_a_dash_until_it_is_homed_and_the_card_says_which_to_home() {
    let mut bench = Bench::live(movable(""));
    let says = |bench: &Bench| Readiness::to_move(&bench.session).to_string();

    assert_eq!(positions(&bench), ["–", "–", "–"]);
    assert_eq!(says(&bench), "Home the axes to move them");

    bench.report(&json!({"toolhead": {"homed_axes": "x"}}));

    assert_eq!(positions(&bench), ["100.00", "–", "–"]);
    assert_eq!(says(&bench), "Home Y and Z to move them");

    bench.report(&json!({"toolhead": {"homed_axes": "xy"}}));

    assert_eq!(says(&bench), "Home Z to move it");

    bench.report(&json!({"toolhead": {"homed_axes": "xyz"}}));

    assert_eq!(positions(&bench), ["100.00", "90.00", "5.05"]);
    assert_eq!(says(&bench), "All axes are homed");
}

#[test]
fn a_print_holds_the_axes_and_a_pause_lets_them_go_with_care() {
    let mut bench = Bench::live(movable("xyz"));

    bench.report(&json!({"print_stats": {"state": "printing"}}));

    assert_eq!(
        Readiness::to_move(&bench.session).to_string(),
        "Not during a print"
    );
    assert_eq!(
        Readiness::to_extrude(&bench.session).to_string(),
        "Not during a print"
    );

    bench.report(&json!({
        "print_stats": {"state": "paused"},
        "pause_resume": {"is_paused": true}
    }));

    assert_eq!(Readiness::to_move(&bench.session), Readiness::OnlyUp);
}

#[test]
fn filament_moves_once_the_extruder_is_hot_enough() {
    let mut bench = Bench::live(movable(""));
    let says = |bench: &Bench| Readiness::to_extrude(&bench.session).to_string();

    assert_eq!(says(&bench), "The extruder is colder than 170 °C");

    bench.report(&json!({"extruder": {"temperature": 215.0, "can_extrude": true}}));

    assert_eq!(says(&bench), "Hot enough to extrude");
}

#[test]
fn speed_and_flow_are_dialled_in_percent_and_sent_as_a_factor() {
    let bench = Bench::live(movable("xyz"));
    let shown = Tuning::ALL.map(|tuning| {
        let dial = tuning.dial(&bench.session);

        format!("{} {}", dial.scale.show(dial.value), dial.unit)
    });

    assert_eq!(shown, ["120 %", "95 %"]);
    assert_eq!(Tuning::Speed.set_to(80.0), Action::SetSpeed(0.8));
    assert_eq!(Tuning::Flow.set_to(105.0), Action::SetFlow(1.05));
}

#[test]
fn the_z_offset_is_a_dash_until_the_printer_was_read_and_stays_when_it_is_gone() {
    let mut bench = Bench::new(movable("xyz"));
    let shown = |bench: &Bench| bench.session.known().printer.shown_z_offset();

    assert_eq!(shown(&bench), "–");

    bench.connect();

    assert_eq!(shown(&bench), "-0.050 mm");

    bench.session.closed();

    assert_eq!(shown(&bench), "-0.050 mm");
    assert!(ShownAxis::of(&bench.session, Axis::X).is_old);
}
