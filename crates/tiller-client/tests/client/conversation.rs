use std::time::Duration;

use serde_json::Value;
use tiller_client::{
    Action, Axis, CallError, Channel, ConsoleKind, Homing, Layer, LightColor, MacroArgument, Phase,
    Session, SessionOptions, Tone, Topic, format,
};
use tiller_protocol::{
    KlippyState,
    calls::server::ClientKind,
    objects::{self, JobState},
};

const CONVERSATION: &str = include_str!("../../fixtures/conversation.jsonl");

struct Replay {
    session: Session,
    lines: std::str::Lines<'static>,
    now: Duration,
}

impl Replay {
    fn new() -> Self {
        let options = SessionOptions::new("tiller-test", "0.1.0", ClientKind::Other);

        Self {
            session: Session::new(options),
            lines: CONVERSATION.lines(),
            now: Duration::ZERO,
        }
    }

    fn until(&mut self, moment: &str) {
        for line in self.lines.by_ref() {
            let line: Value = serde_json::from_str(line).unwrap();

            if let Some(seconds) = line["at"].as_f64() {
                self.now = Duration::from_secs_f64(seconds);
            }

            if let Some(expected) = line.get("sent") {
                let frame = self.session.next_frame().unwrap_or_else(|| {
                    panic!("nothing was sent before {moment:?}, but {expected} was expected")
                });

                assert_eq!(&serde_json::from_str::<Value>(&frame).unwrap(), expected);
            } else if let Some(frame) = line.get("heard") {
                self.session.received(self.now, &frame.to_string()).unwrap();
            } else if line.get("opened").is_some() {
                self.session.opened(self.now);
            } else if line.get("tick").is_some() {
                self.session.tick(self.now);
            } else {
                assert_eq!(line["then"], moment);
                assert_eq!(self.session.next_frame(), None);

                return;
            }
        }

        panic!("the conversation ended before {moment:?}");
    }

    fn press(&mut self, action: &Action) {
        let question = self.session.offer(action).question().cloned();

        self.session
            .press(self.now, action, question.as_ref())
            .unwrap();
    }
}

fn near(left: f64, right: f64) -> bool {
    (left - right).abs() < 1e-6
}

#[test]
fn the_printer_reads_right_at_every_step_of_a_conversation() {
    let mut replay = Replay::new();

    waits_while_klipper_starts(&mut replay);

    replay.until("the printer is read");
    reads_as_it_was_subscribed(&replay.session);

    heats_and_homes(&mut replay);
    prints_and_pauses(&mut replay);
    is_told_why_a_macro_was_refused(&mut replay);
    stops_and_comes_back(&mut replay);
}

fn waits_while_klipper_starts(replay: &mut Replay) {
    replay.until("klipper starts");

    assert_eq!(replay.session.phase(), Phase::Waiting);
    assert_eq!(
        replay.session.printer().klippy().state,
        KlippyState::Startup
    );
    assert!(
        replay
            .session
            .printer()
            .klippy()
            .message
            .starts_with("Printer is not ready")
    );

    let summary = replay.session.summary();

    assert_eq!(summary.headline, "Klipper is starting");
    assert!(summary.words.starts_with("Printer is not ready"));
    assert!(summary.is_trouble);
    assert_eq!(summary.remedies, []);
}

fn heats_and_homes(replay: &mut Replay) {
    replay.press(&Action::SetTemperature {
        object: "extruder".to_owned(),
        celsius: 215.0,
    });
    replay.session.take_changes();
    replay.until("the nozzle is hot");

    let changes = replay.session.take_changes();
    let extruder = replay.session.printer().active_extruder().unwrap();

    assert!(changes.touches(objects::EXTRUDER));
    assert!(changes.is_about(Topic::Temperatures));
    assert!(
        changes
            .answers
            .iter()
            .all(|answer| answer.problem.is_none())
    );
    assert_eq!(format::temperature(Some(extruder.temperature)), "214.8 °C");
    assert_eq!(format::target(Some(extruder.target)), "215 °C");

    replay.press(&Action::Home(Homing::All));
    replay.until("the printer is homed");

    assert!(replay.session.printer().toolhead().is_homed());

    replay.press(&Action::Jog {
        axis: Axis::X,
        millimetres: -10.0,
        speed: 50.0,
    });
    replay.until("the head has moved");

    assert!(near(replay.session.printer().toolhead().position[0], 115.0));
}

fn sets_a_pin_and_colours_a_light(replay: &mut Replay) {
    let orange = LightColor {
        red: 1.0,
        green: 0.5,
        ..LightColor::default()
    };

    replay.press(&Action::SetPin {
        object: "output_pin beeper".to_owned(),
        value: 40.0,
    });
    replay.press(&Action::SetLight {
        object: "neopixel toolhead_lights".to_owned(),
        led: Some(0),
        color: orange,
    });
    replay.session.take_changes();
    replay.until("a pin is set and a light coloured");

    let changes = replay.session.take_changes();
    let printer = replay.session.printer();
    let beeper = printer.pin("output_pin beeper").unwrap();
    let lights = printer.light("neopixel toolhead_lights").unwrap();

    assert!(changes.touches("output_pin beeper"));
    assert!(changes.touches("neopixel toolhead_lights"));
    assert!(near(beeper.value, 40.0));
    assert!(beeper.is_on());
    assert_eq!(lights.leds[0].color, orange);
    assert!(near(lights.leds[1].color.white, 0.5));
}

fn prints_and_pauses(replay: &mut Replay) {
    replay.press(&Action::Start {
        file: "parts/hook_x4.gcode".to_owned(),
    });
    replay.until("the print has begun");

    assert_eq!(replay.session.printer().job().state_words(), "Printing");
    assert!(near(replay.session.printer().job().progress, 0.0));
    assert!(replay.session.take_changes().is_about(Topic::PrintedFile));

    replay.until("the print is half way");
    reads_half_way(&replay.session);

    assert_eq!(replay.session.title("shed"), "50 % · Printing · shed");

    sets_a_pin_and_colours_a_light(replay);

    replay.press(&Action::ExcludeObject {
        name: "HOOK_2".to_owned(),
    });
    replay.press(&Action::Pause);
    replay.until("the print is paused");

    assert!(replay.session.printer().is_paused());
    assert_eq!(replay.session.title("shed"), "50 % · Paused · shed");
    assert_eq!(replay.session.summary().tone, Tone::Warning);
    assert!(replay.session.printer().printed_objects()[1].is_excluded);
}

fn is_told_why_a_macro_was_refused(replay: &mut Replay) {
    let ticket = replay
        .session
        .press(
            replay.now,
            &Action::RunMacro {
                name: "load_filament".to_owned(),
                arguments: vec![MacroArgument {
                    name: "TEMP".to_owned(),
                    value: "400".to_owned(),
                }],
            },
            None,
        )
        .unwrap();

    assert!(ticket.is_waiting());

    replay.until("klipper has refused a macro");

    let refusal = ticket.outcome().unwrap().as_ref().unwrap_err();
    let last_line = replay.session.console().entries().next_back().unwrap();

    assert!(matches!(refusal, CallError::Refused(_)));
    assert_eq!(refusal.to_string(), last_line.text);
    assert_eq!(last_line.kind, ConsoleKind::Error);
}

fn stops_and_comes_back(replay: &mut Replay) {
    replay.press(&Action::EmergencyStop);
    replay.until("the printer is stopped");

    assert_eq!(
        replay.session.printer().klippy().state,
        KlippyState::Shutdown
    );
    assert!(
        replay
            .session
            .printer()
            .klippy()
            .message
            .starts_with("Shutdown due to webhooks request")
    );

    let summary = replay.session.summary();

    assert_eq!(summary.headline, "Klipper has shut down");
    assert_eq!(
        summary.words,
        replay.session.printer().klippy().message.trim()
    );
    assert_eq!(
        summary.remedies,
        [Action::RestartFirmware, Action::RestartKlipper]
    );

    replay.press(&Action::RestartFirmware);
    replay.until("klipper is away");

    assert_eq!(replay.session.phase(), Phase::Waiting);
    assert!(replay.session.printer().status().is_empty());
    assert_eq!(replay.session.printer().heaters(), []);
    assert_eq!(replay.session.known().printer.heaters().len(), 3);
    assert!(replay.session.known().old_since.is_some());

    replay.until("the printer is back");

    let readings = replay
        .session
        .temperatures()
        .readings(objects::EXTRUDER)
        .unwrap();

    assert_eq!(replay.session.phase(), Phase::Live);
    assert_eq!(replay.session.printer().job().state, JobState::Standby);
    assert_eq!(replay.session.known().old_since, None);
    assert_eq!(replay.session.title("shed"), "Ready · shed");
    assert_eq!(readings.len(), 2);
}

fn reads_as_it_was_subscribed(session: &Session) {
    let printer = session.printer();
    let heaters: Vec<_> = printer
        .heaters()
        .iter()
        .map(|heater| (heater.name.as_str(), heater.highest))
        .collect();
    let sensors: Vec<_> = printer
        .sensors()
        .iter()
        .map(|sensor| (sensor.name.as_str(), sensor.temperature))
        .collect();
    let fans: Vec<_> = printer
        .fans()
        .iter()
        .map(|fan| (fan.name.as_str(), fan.is_settable()))
        .collect();
    let pins: Vec<_> = printer
        .pins()
        .iter()
        .map(|pin| (pin.name.as_str(), pin.is_pwm, pin.scale))
        .collect();
    let lights = &printer.lights()[0];
    let shown_macros: Vec<_> = printer
        .macros()
        .iter()
        .filter(|known| !known.is_hidden)
        .map(|known| known.name.as_str())
        .collect();
    let load_filament = printer.find_macro("LOAD_FILAMENT").unwrap();
    let temperatures: Vec<_> = session
        .temperatures()
        .readings("temperature_sensor RPi")
        .unwrap()
        .map(|reading| reading.temperature)
        .collect();
    let console: Vec<_> = session
        .console()
        .entries()
        .map(|entry| (entry.kind, entry.text.as_str()))
        .collect();

    assert_eq!(session.phase(), Phase::Live);
    assert_eq!(printer.klippy().message, "Printer is ready");
    assert_eq!(session.host().unwrap().hostname, "pi-debugger");
    assert!(session.has_component("history"));

    assert_eq!(
        heaters,
        [
            ("Extruder", Some(305.0)),
            ("Bed", Some(125.0)),
            ("Chamber heater", Some(70.0)),
        ]
    );
    assert_eq!(sensors, [("Electronics", Some(38.2)), ("RPi", Some(48.31))]);
    assert_eq!(
        fans,
        [
            ("Part fan", true),
            ("Exhaust", true),
            ("Nozzle cooling fan", false),
            ("Electronics", false),
        ]
    );
    assert_eq!(
        pins,
        [("Beeper", true, 100.0), ("Case fan relay", false, 1.0)]
    );
    assert_eq!(lights.name, "Toolhead lights");
    assert_eq!(lights.leds.len(), 2);
    assert!(!lights.leds[0].channels.has(Channel::White));
    assert!(!lights.leds[0].color.is_on());
    assert!(lights.leds[1].channels.has(Channel::White));
    assert!(lights.leds[1].color.is_on());
    assert_eq!(shown_macros, ["LOAD_FILAMENT", "M600"]);
    assert_eq!(
        load_filament.description.as_deref(),
        Some("Heat up and pull the filament in")
    );
    assert_eq!(load_filament.parameters[0].name, "TEMP");
    assert_eq!(load_filament.parameters[0].default.as_deref(), Some("215"));
    assert_eq!(load_filament.parameters[1].name, "LENGTH");

    assert!(printer.filament_sensors()[0].has_filament);
    assert!(printer.bed_mesh().is_loaded());
    assert!(!printer.toolhead().is_homed());
    assert!(!printer.job().is_active());
    assert!(printer.raw("idle_timeout").is_some());

    assert_eq!(
        temperatures,
        [None, None, Some(48.0), Some(48.2), Some(48.31)]
    );
    assert_eq!(
        console,
        [
            (ConsoleKind::Command, "FIRMWARE_RESTART"),
            (ConsoleKind::Response, "Klipper state: Ready"),
        ]
    );
}

fn reads_half_way(session: &Session) {
    let printer = session.printer();
    let job = printer.job();
    let parts = printer.printed_objects();
    let last_line = session.console().entries().next_back().unwrap();

    assert_eq!(job.name(), "hook_x4.gcode");
    assert_eq!(job.display_message, "Layer 10/40");
    assert_eq!(format::progress(job.progress), "50.0 %");
    assert_eq!(
        job.layer,
        Some(Layer {
            current: 10,
            total: Some(40)
        })
    );
    assert_eq!(format::duration(job.elapsed), "16 min 40 s");
    assert_eq!(format::length(job.filament_used), "4.58 m");
    assert_eq!(job.filament_needed, Some(9159.55));
    assert_eq!(format::time_left(job.time_left.by_file), "16 min 40 s");
    assert_eq!(format::time_left(job.time_left.by_slicer), "1 h 22 min");
    assert_eq!(format::time_left(job.time_left.by_progress), "25 min 00 s");

    assert!(near(printer.speed_factor(), 1.2));
    assert!(near(printer.flow(), 0.95));
    assert_eq!(format::offset(printer.z_offset()), "-0.050 mm");

    assert_eq!(parts.len(), 2);
    assert!(parts[0].is_current);
    assert_eq!(parts[0].outline.len(), 3);
    assert!(!parts[1].is_excluded);

    assert_eq!(last_line.text, "Unknown command:\"M900\"");
}
