use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{
    Action, Axis, Blank, Channel, Chart, ChartMoment, DashboardCard, Fact, FilamentSensor,
    FilePath, JobCard, Knob, Lamp, MacroForm, MacroList, Offer, Output, Phase, Plot, Readiness,
    SensorRow, Session, SessionOptions, ShownAxis, ShownDashboard, ShownLight, ShownOutput,
    ShownTemperature, Thermal, Tint, Tone, Tuning,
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

    fn press(&mut self, action: &Action) -> String {
        self.session.press(self.now, action, None).unwrap();

        let frame = self.session.next_frame().unwrap();
        let request: Value = serde_json::from_str(&frame).unwrap();

        request["params"]["script"].as_str().unwrap().to_owned()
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
    assert_eq!(card.viewing, FilePath::of_a_gcode("parts/benchy.gcode"));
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

fn equipped() -> Value {
    json!({
        "configfile": {"settings": {
            "output_pin caselight": {"pwm": true, "scale": 10.0},
            "output_pin psu": {"pwm": false},
            "output_pin always": {"static_value": 1.0},
            "neopixel hood": {"color_order": ["GRB", "GRBW"]},
            "led lamp": {"white_pin": "PA1"},
            "gcode_macro load": {
                "gcode": "M109 S{params.TEMP|default(215)}\nM117 {params.NAME}",
                "description": "Heat up and pull the filament in"
            },
            "gcode_macro _helper": {"gcode": "G28"},
            "gcode_macro pause": {"gcode": "G28", "rename_existing": "BASE_PAUSE"},
            "gcode_macro m600": {"gcode": "G1 X{params.X|default(10)}"}
        }},
        "fan": {"speed": 0.4, "rpm": null},
        "fan_generic exhaust": {"speed": 0.0, "rpm": null},
        "heater_fan hotend": {"speed": 1.0, "rpm": 5_200.4},
        "output_pin caselight": {"value": 0.5},
        "output_pin psu": {"value": 1.0},
        "output_pin always": {"value": 1.0},
        "neopixel hood": {"color_data": [[1.0, 0.5, 0.0, 0.0], [1.0, 0.5, 0.0, 0.0]]},
        "led lamp": {"color_data": [[0.0, 0.0, 0.0, 0.0]]},
        "gcode_macro LOAD": {},
        "gcode_macro _HELPER": {},
        "gcode_macro PAUSE": {},
        "gcode_macro M600": {},
        "print_stats": {"state": "standby"}
    })
}

fn output(bench: &Bench, object: &str) -> Output {
    Output::all(&bench.session)
        .into_iter()
        .find(|output| output.object == object)
        .unwrap()
}

fn lamp(bench: &Bench, object: &str) -> Lamp {
    Lamp::all(&bench.session)
        .into_iter()
        .find(|lamp| lamp.object == object)
        .unwrap()
}

#[test]
fn every_output_has_the_knob_it_can_be_set_with_and_what_klipper_drives_has_none() {
    let bench = Bench::live(equipped());

    let all = Output::all(&bench.session);
    let listed: Vec<_> = all
        .iter()
        .map(|output| {
            let shown = ShownOutput::of(&bench.session, &output.object);
            let highest = match output.knob {
                Knob::Dialled { scale, unit } => format!("to {}{unit}", scale.show(scale.highest)),
                Knob::Switched => "switched".to_owned(),
                Knob::KlippersOwn => "shown".to_owned(),
            };

            (output.name.clone(), highest, shown.words, shown.turns)
        })
        .collect();
    let row = |name: &str, knob: &str, words: &str, turns: Option<&str>| {
        (
            name.to_owned(),
            knob.to_owned(),
            words.to_owned(),
            turns.map(str::to_owned),
        )
    };

    assert_eq!(Output::title(&all), "Fans and outputs");
    assert_eq!(Output::title(&all[..3]), "Fans");
    assert_eq!(Output::title(&all[3..]), "Outputs");
    assert_eq!(
        listed,
        [
            row("Part fan", "to 100%", "40 %", None),
            row("Exhaust", "to 100%", "0 %", None),
            row("Hotend", "shown", "100 %", Some("5200 rpm")),
            row("Always", "shown", "on", None),
            row("Caselight", "to 10", "5", None),
            row("Psu", "switched", "on", None),
        ]
    );
}

#[test]
fn an_output_is_set_on_its_own_scale_also_during_a_print() {
    let mut bench = Bench::live(equipped());

    bench.report(&json!({"print_stats": {"state": "printing"}}));

    for (object, value, script) in [
        ("fan", 40.0, "M106 S102"),
        (
            "fan_generic exhaust",
            60.0,
            "SET_FAN_SPEED FAN=exhaust SPEED=0.6",
        ),
        (
            "output_pin caselight",
            7.5,
            "SET_PIN PIN=caselight VALUE=7.5",
        ),
        ("output_pin psu", 0.0, "SET_PIN PIN=psu VALUE=0"),
    ] {
        let set = output(&bench, object).set_to(value);

        assert_eq!(bench.press(&set), script);
    }

    assert_eq!(
        output(&bench, "heater_fan hotend")
            .refusal(&bench.session)
            .unwrap(),
        "Klipper controls this by itself"
    );
    assert_eq!(output(&bench, "fan").refusal(&bench.session), None);

    bench.session.closed();

    assert!(ShownOutput::of(&bench.session, "fan").is_old);
    assert_eq!(
        output(&bench, "fan").refusal(&bench.session).unwrap(),
        "Not connected to the printer"
    );
}

#[test]
fn a_light_offers_the_channels_it_has_and_keeps_its_colour_when_it_is_dimmed() {
    let mut bench = Bench::live(equipped());

    let (hood, white) = (lamp(&bench, "neopixel hood"), lamp(&bench, "led lamp"));

    assert_eq!(hood.channels(Some(0)).len(), 3);
    assert_eq!(hood.channels(Some(1)).len(), 4);
    assert_eq!(hood.tints(None).len(), Tint::ALL.len());
    assert_eq!(white.channels(None), [Channel::White]);
    assert!(white.tints(None).is_empty() && !white.has_more_to_set());

    let dimmed = hood.dimmed_to(&bench.session, None, 40.0);
    let one = hood.dimmed_to(&bench.session, Some(0), 10.0);
    let lit = white.dimmed_to(&bench.session, None, 30.0);

    assert_eq!(
        bench.press(&dimmed),
        "SET_LED LED=hood RED=0.4 GREEN=0.2 BLUE=0 WHITE=0 SYNC=0"
    );
    assert_eq!(
        bench.press(&one),
        "SET_LED LED=hood RED=0.1 GREEN=0.05 BLUE=0 INDEX=1 SYNC=0"
    );
    assert_eq!(bench.press(&lit), "SET_LED LED=lamp WHITE=0.3 SYNC=0");
}

#[test]
fn a_light_switched_off_comes_on_in_the_colour_it_had() {
    let mut bench = Bench::live(equipped());

    let hood = lamp(&bench, "neopixel hood");
    let dark = json!({"neopixel hood": {"color_data": [[0, 0, 0, 0], [0, 0, 0, 0]]}});

    let off = hood.switched(&bench.session, false);

    assert_eq!(
        bench.press(&off),
        "SET_LED LED=hood RED=0 GREEN=0 BLUE=0 WHITE=0 SYNC=0"
    );

    bench.report(&dark);

    let shown = ShownLight::of(&bench.session, "neopixel hood", None);

    assert!(!shown.is_on);
    assert_eq!(shown.glow, None);

    let on = hood.switched(&bench.session, true);
    let red = hood.tinted(&bench.session, None, Tint::Red);

    assert_eq!(
        bench.press(&on),
        "SET_LED LED=hood RED=1 GREEN=0.5 BLUE=0 WHITE=0 SYNC=0"
    );
    assert_eq!(
        bench.press(&red),
        "SET_LED LED=hood RED=1 GREEN=0 BLUE=0 WHITE=0 SYNC=0"
    );
}

#[test]
fn two_channels_set_before_the_printer_reports_do_not_undo_each_other() {
    let mut bench = Bench::live(equipped());

    let hood = lamp(&bench, "neopixel hood");

    let blue = hood.with(&bench.session, None, Channel::Blue, 80.0);

    bench.press(&blue);

    let green = hood.with(&bench.session, None, Channel::Green, 10.0);

    assert_eq!(
        bench.press(&green),
        "SET_LED LED=hood RED=1 GREEN=0.1 BLUE=0.8 WHITE=0 SYNC=0"
    );

    bench.session.closed();
    bench.connect();

    let red = hood.with(&bench.session, None, Channel::Red, 20.0);

    assert_eq!(
        bench.press(&red),
        "SET_LED LED=hood RED=0.2 GREEN=0.5 BLUE=0 WHITE=0 SYNC=0"
    );
}

#[test]
fn a_light_whose_leds_differ_says_so_and_each_is_seen_by_itself() {
    let mut bench = Bench::live(equipped());

    bench.report(&json!({
        "neopixel hood": {"color_data": [[0.0, 0.0, 0.25, 0.0], [0.5, 0.0, 0.0, 0.0]]}
    }));

    let shown = |led| ShownLight::of(&bench.session, "neopixel hood", led);

    assert!(!shown(None).is_even);
    assert_eq!(shown(None).glow, Some([255, 0, 0]));
    assert_eq!(shown(Some(0)).glow, Some([0, 0, 255]));
    assert!((shown(Some(0)).brightness - 25.0).abs() < f64::EPSILON);
    assert!((shown(Some(0)).share_of(Channel::Blue) - 25.0).abs() < f64::EPSILON);
}

#[test]
fn a_macro_is_run_with_what_was_typed_and_an_empty_parameter_is_not_sent() {
    let mut bench = Bench::live(equipped());

    let all = MacroList::all(&bench.session);
    let names: Vec<_> = all.iter().map(|known| known.name.as_str()).collect();

    assert_eq!(names, ["LOAD", "M600"]);
    assert_eq!(all[0].parameters[0].placeholder(), "215");

    let mut load = MacroForm::of(&all[0]);

    assert_eq!(bench.press(&load.run()), "LOAD");

    load.typed(0, " ".to_owned());
    load.typed(1, "red pla".to_owned());

    assert_eq!(bench.press(&load.run()), "LOAD NAME=\"red pla\"");

    load.typed(0, "2\"3".to_owned());

    assert!(load.problem(0).unwrap().contains("cannot be put into"));
    assert_eq!(load.problem(1), None);
    assert!(!bench.session.offer(&load.run()).is_offered());
    assert_eq!(bench.press(&load.run_as_seen()), "LOAD");

    load.turn_over();
    load.typed(0, "230".to_owned());

    assert_eq!(
        bench.press(&load.run_as_seen()),
        "LOAD TEMP=230 NAME=\"red pla\""
    );

    let mut change = MacroForm::of(&all[1]);

    change.typed(0, "ten".to_owned());

    assert!(change.problem(0).is_some());

    change.typed(0, "12".to_owned());

    assert_eq!(bench.press(&change.run()), "M600 X12");
}

#[test]
fn of_forty_macros_a_few_are_shown_until_they_are_asked_for_or_searched() {
    let mut status = json!({"configfile": {"settings": {
        "gcode_macro macro_07": {"gcode": "", "description": "Clean the nozzle"}
    }}});

    for index in 0..40 {
        status[format!("gcode_macro MACRO_{index:02}")] = json!({});
    }

    let bench = Bench::live(status);
    let all = MacroList::all(&bench.session);
    let mut list = MacroList::default();

    assert_eq!(list.shown(&all).len(), MacroList::FEW);
    assert_eq!(list.fold(&all).unwrap(), "Show all 40");

    list.turn_over();

    assert_eq!(list.shown(&all).len(), 40);
    assert_eq!(list.fold(&all).unwrap(), "Show fewer");

    for (search, found) in [("macro 3", 13), ("Nozzle clean", 1), ("macro_39", 1)] {
        list.search_for(search.to_owned());

        assert_eq!(list.shown(&all).len(), found, "{search}");
        assert_eq!(list.fold(&all), None);
    }

    list.search_for("benchy".to_owned());

    assert_eq!(
        list.found_nothing(&all).unwrap(),
        "No macro is about “benchy”"
    );
    assert_eq!(list.fold(&all[..5]), None);
}

fn watched() -> Value {
    json!({
        "print_stats": {"state": "standby"},
        "filament_switch_sensor runout": {"enabled": true, "filament_detected": true},
        "filament_motion_sensor Left_Spool": {"enabled": true, "filament_detected": false},
        "filament_switch_sensor the spare": {"enabled": false, "filament_detected": true}
    })
}

fn filament(bench: &Bench, object: &str) -> FilamentSensor {
    FilamentSensor::all(&bench.session)
        .into_iter()
        .find(|sensor| sensor.object == object)
        .unwrap()
}

#[test]
fn a_filament_sensor_says_in_words_what_it_finds_and_nothing_of_it_when_off() {
    let bench = Bench::live(watched());

    let shown = [
        "filament_switch_sensor runout",
        "filament_motion_sensor Left_Spool",
        "filament_switch_sensor the spare",
    ]
    .map(|object| {
        let sensor = filament(&bench, object);

        (sensor.name.clone(), sensor.words(), sensor.tone())
    });

    assert_eq!(
        shown,
        [
            ("Runout".to_owned(), "Filament", Tone::Good),
            ("Left Spool".to_owned(), "No filament", Tone::Warning),
            ("The spare".to_owned(), "Off", Tone::Quiet),
        ]
    );
}

#[test]
fn switching_a_filament_sensor_uses_klippers_own_name_for_it() {
    let sent = [
        ("filament_switch_sensor runout", false),
        ("filament_motion_sensor Left_Spool", true),
        ("filament_switch_sensor the spare", true),
    ]
    .map(|(object, is_on)| {
        let mut bench = Bench::live(watched());

        let action = filament(&bench, object).turned(is_on);

        bench.press(&action)
    });

    assert_eq!(
        sent,
        [
            "SET_FILAMENT_SENSOR SENSOR=runout ENABLE=0",
            "SET_FILAMENT_SENSOR SENSOR=Left_Spool ENABLE=1",
            "SET_FILAMENT_SENSOR SENSOR=spare ENABLE=1",
        ]
    );
}

#[test]
fn a_filament_sensor_can_be_switched_during_a_print_without_a_question() {
    let mut status = watched();

    status["print_stats"] = json!({"state": "printing", "filename": "benchy.gcode"});

    let bench = Bench::live(status);
    let sensor = filament(&bench, "filament_switch_sensor runout");

    assert_eq!(bench.session.offer(&sensor.turned(false)), Offer::Ready);
    assert_eq!(sensor.refusal(&bench.session), None);
}

#[test]
fn a_filament_sensor_is_not_switched_while_klipper_is_not_ready() {
    let mut bench = Bench::new(watched());

    bench.klippy = "shutdown";
    bench.connect();

    let sensor = filament(&bench, "filament_switch_sensor runout");
    let gone = Action::SwitchFilamentSensor {
        object: "filament_switch_sensor gone".to_owned(),
        is_on: false,
    };

    assert_eq!(
        sensor.refusal(&bench.session).as_deref(),
        Some("Klipper has shut down. Restart it first")
    );
    assert!(!bench.session.offer(&sensor.turned(false)).is_offered());
    assert!(!Bench::live(watched()).session.offer(&gone).is_offered());
}

#[test]
fn the_card_of_the_temperatures_is_there_for_a_filament_sensor_alone() {
    let bench = Bench::live(json!({
        "filament_switch_sensor runout": {"enabled": true, "filament_detected": true}
    }));

    assert_eq!(Thermal::all(&bench.session), []);
    assert_eq!(SensorRow::all(&bench.session), []);
    assert_eq!(FilamentSensor::all(&bench.session).len(), 1);
    assert!(
        ShownDashboard::of(&bench.session)
            .second
            .contains(&DashboardCard::Temperatures)
    );
}

#[test]
fn filament_sensors_named_alike_are_told_apart() {
    let bench = Bench::live(json!({
        "filament_switch_sensor runout": {"enabled": true, "filament_detected": true},
        "filament_motion_sensor Runout": {"enabled": true, "filament_detected": true}
    }));

    let names: Vec<_> = FilamentSensor::all(&bench.session)
        .into_iter()
        .map(|sensor| sensor.name)
        .collect();

    assert!(
        names.contains(&"filament_switch_sensor runout".to_owned()),
        "{names:?}"
    );
    assert!(
        names.contains(&"filament_motion_sensor Runout".to_owned()),
        "{names:?}"
    );
}
