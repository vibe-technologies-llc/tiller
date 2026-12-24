#![no_main]

use std::time::Duration;

use arbitrary::Unstructured;
use libfuzzer_sys::fuzz_target;
use serde_json::Value;
use tiller_client::{
    Action, Axis, Credential, Depth, FilePath, Homing, LightsEdit, LightsKey, LightsSubject,
    MacroArgument, MeshDeed, Phase, ProbeWay, Reach, Session, SessionOptions,
};
use tiller_fuzz::{
    Ledger, a_notification, a_reply, recorded_reply, some_number, some_text, views_of,
};
use tiller_protocol::calls::{printer::CancelPrint, server::ClientKind};

const MOST_STEPS: usize = 200;
const MOST_ROUNDS_OF_THE_HANDSHAKE: usize = 48;

struct Run {
    session: Session,
    ledger: Ledger,
    now: Duration,
    asked: Vec<(Value, String)>,
    offered: Vec<Action>,
}

impl Run {
    fn opened(&mut self) {
        self.session.opened(self.now);
        self.ledger.the_link_changed();
        self.asked.clear();
    }

    fn closed(&mut self) {
        self.session.closed();
        self.ledger.the_link_changed();
        self.asked.clear();

        assert_eq!(self.session.next_frame(), None);
    }

    fn send_one(&mut self) -> bool {
        let Some(frame) = self.session.next_frame() else {
            return false;
        };
        let frame = serde_json::from_str::<Value>(&frame).unwrap();

        self.ledger.has_gone_out(&frame);
        self.asked.push((
            frame["id"].clone(),
            frame["method"].as_str().unwrap().to_owned(),
        ));

        true
    }

    fn send_all(&mut self) {
        while self.send_one() {}
    }

    fn answer(&mut self, input: &mut Unstructured<'_>, at: usize) -> arbitrary::Result<()> {
        let (id, method) = self.asked.remove(at);

        let reply = a_reply(input, &method, &id)?;

        let _ = self.session.received(self.now, &reply);

        Ok(())
    }

    fn answer_all(&mut self) {
        for _ in 0..MOST_ROUNDS_OF_THE_HANDSHAKE {
            self.send_all();

            if self.asked.is_empty() {
                break;
            }

            while !self.asked.is_empty() {
                let (id, method) = self.asked.remove(0);

                let reply = serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": recorded_reply(&method),
                });

                let _ = self.session.received(self.now, &reply.to_string());
            }
        }
    }

    fn press(&mut self, input: &mut Unstructured<'_>, action: &Action) -> arbitrary::Result<()> {
        let question = self.session.offer(action).question().cloned();
        let agreed = if input.ratio(7, 8)? {
            question.as_ref()
        } else {
            None
        };
        let is_a_stop = *action == Action::EmergencyStop;
        let was_connected = self.session.phase() != Phase::Offline;

        let pressed = self.session.press(self.now, action, agreed);

        if is_a_stop && was_connected {
            assert!(pressed.is_ok(), "the stop was not taken: {pressed:?}");
        }

        if pressed.is_ok() {
            self.ledger.was_pressed(action);
        }

        Ok(())
    }

    fn look(&mut self, input: &mut Unstructured<'_>) -> arbitrary::Result<()> {
        let session = &mut self.session;
        let folder = FilePath::gcodes();

        match input.int_in_range(0..=18)? {
            0 => session.read_prints(Reach::newest(input.int_in_range(0..=200)?)),
            1 => session.read_files(&folder, Depth::Here),
            2 => session.read_queue(),
            3 => session.read_prices(),
            4 => session.read_cameras(),
            5 => session.read_computer(),
            6 => session.read_setup(),
            7 => session.read_timelapse(),
            8 => session.read_updates(),
            9 => session.read_settings(),
            10 => session.read_check(&folder.join("cube.gcode").unwrap()),
            11 => session.set_up_a_camera(&some_text(input)?),
            12 => session.leave_the_camera_settings(),
            13 => session.look_up_print(&some_text(input)?),
            14 => session.try_the_encoders_again(),
            15 => session.read_lights(),

            16 => {
                let subject = made_up_subject(input)?;

                session.open_the_lights(&subject);
            }

            17 => {
                let edit = made_up_edit(input)?;

                session.edit_the_lights(edit);
            }

            _ => session.look_for_presets_elsewhere(),
        }

        Ok(())
    }

    fn step(&mut self, input: &mut Unstructured<'_>) -> arbitrary::Result<()> {
        match input.int_in_range(0..=19)? {
            0 => self.opened(),
            1 => self.closed(),

            2 => {
                self.now += Duration::from_millis(input.int_in_range(0..=40_000)?);
                self.session.tick(self.now);
            }

            3..=6 if !self.asked.is_empty() => {
                let at = input.choose_index(self.asked.len())?;

                self.answer(input, at)?;
            }

            7 => {
                let told = a_notification(input)?;
                let _ = self.session.received(self.now, &told);
            }

            8 => {
                let anything = some_text(input)?;
                let _ = self.session.received(self.now, &anything);
            }

            9 | 10 => {
                let views = views_of(&self.session, some_number(input)?);

                for name in &views.drawn_names {
                    assert!(is_drawable(name), "{name:?}");
                }

                self.offered = views.actions;
            }

            11 if !self.offered.is_empty() => {
                let action = input.choose(&self.offered)?.clone();

                self.press(input, &action)?;
            }

            12 => {
                let action = made_up_action(input)?;

                self.press(input, &action)?;
            }

            13 => {
                let text = some_text(input)?;

                if self.session.send_typed(self.now, &text).is_ok() {
                    self.ledger.was_typed(&text);
                }
            }

            14 => {
                let was_connected = self.session.phase() != Phase::Offline;
                let stopped = self.session.emergency_stop();

                assert_eq!(stopped.is_ok(), was_connected);

                if stopped.is_ok() {
                    self.ledger.stop_was_pressed();
                }
            }

            15 => {
                if self.session.call(&CancelPrint {}).is_ok() {
                    self.ledger.was_called("printer.print.cancel");
                }
            }

            16 => self.look(input)?,

            17 => {
                self.send_one();
            }

            18 => self.answer_all(),

            19 if input.ratio(1, 8)? => {
                if input.arbitrary()? {
                    self.session.sign_in(self.now, credential(input)?);
                } else {
                    let _ = self.session.sign_out(self.now);
                }
            }

            _ => self.send_all(),
        }

        Ok(())
    }
}

fn is_drawable(text: &str) -> bool {
    !text.chars().any(|sign| {
        sign.is_control()
            || matches!(sign, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    })
}

fn credential(input: &mut Unstructured<'_>) -> arbitrary::Result<Credential> {
    Ok(match input.int_in_range(0..=3)? {
        0 => Credential::ApiKey("key".to_owned()),
        1 => Credential::AccessToken("token".to_owned()),
        2 => Credential::RefreshToken {
            username: "ok".to_owned(),
            token: "token".to_owned(),
        },
        _ => Credential::Password {
            username: "ok".to_owned(),
            password: "password".to_owned(),
        },
    })
}

fn made_up_subject(input: &mut Unstructured<'_>) -> arbitrary::Result<LightsSubject> {
    Ok(match input.int_in_range(0..=4)? {
        0 => LightsSubject::Stages,
        1 => LightsSubject::Scene(None),
        2 => LightsSubject::Scene(Some("Evening".to_owned())),
        3 => LightsSubject::Strip("wled desk".to_owned()),
        _ => LightsSubject::Strip("neopixel case".to_owned()),
    })
}

fn made_up_edit(input: &mut Unstructured<'_>) -> arbitrary::Result<LightsEdit> {
    let key = *input.choose(&LightsKey::ALL)?;

    Ok(match input.int_in_range(0..=7)? {
        0 => LightsEdit::Progress(some_number(input)?),
        1 => LightsEdit::Pick(input.arbitrary()?),
        2 | 3 => LightsEdit::Add,
        4 => LightsEdit::Remove,
        5 => LightsEdit::Put(key, some_number(input)?),
        6 => LightsEdit::Choose(key, input.int_in_range(0..=8)?),
        _ => LightsEdit::Write(key, some_text(input)?),
    })
}

fn made_up_action(input: &mut Unstructured<'_>) -> arbitrary::Result<Action> {
    let axis = *input.choose(&Axis::ALL)?;
    let number = some_number(input)?;
    let speed = some_number(input)?;
    let text = some_text(input)?;

    Ok(match input.int_in_range(0..=24)? {
        0 => Action::EmergencyStop,
        1 => Action::SetTemperature {
            object: text,
            celsius: number,
        },
        2 => Action::Home(Homing::All),
        3 => Action::Home(Homing::One(axis)),
        4 => Action::Jog {
            axis,
            millimetres: number,
            speed,
        },
        5 => Action::Extrude {
            millimetres: number,
            speed,
        },
        6 => Action::Retract {
            millimetres: number,
            speed,
        },
        7 => Action::SetSpeed(number),
        8 => Action::SetFlow(number),
        9 => Action::SetZOffset(number),
        10 => Action::AdjustZOffset(number),
        11 => Action::KeepZOffset,
        12 => Action::SaveConfig,
        13 => Action::RunMacro {
            name: text,
            arguments: vec![MacroArgument {
                name: some_text(input)?,
                value: some_text(input)?,
            }],
        },
        14 => Action::Pause,
        15 => Action::Resume,
        16 => Action::Cancel,
        17 => Action::Start { file: text },
        18 => Action::DeletePrint {
            id: text,
            name: some_text(input)?,
        },
        19 => Action::RestartKlipper,
        20 => Action::RestartFirmware,
        21 => Action::CallOffPower,
        22 => Action::Mesh(MeshDeed::Measure {
            profile: text,
            way: ProbeWay::Usual,
        }),
        23 => Action::Mesh(MeshDeed::Load { profile: text }),
        _ => Action::SetFan {
            object: text,
            speed: number,
        },
    })
}

fn run(input: &mut Unstructured<'_>) -> arbitrary::Result<()> {
    let mut options = SessionOptions::new("fuzz", "0", ClientKind::Other);

    options.reads_the_settings = input.arbitrary()?;
    options.learns_the_ways = input.arbitrary()?;

    if input.ratio(1, 4)? {
        options.credential = Some(credential(input)?);
    }

    let mut run = Run {
        session: Session::new(options),
        ledger: Ledger::default(),
        now: Duration::from_secs(1),
        asked: Vec::new(),
        offered: Vec::new(),
    };

    run.opened();

    if input.ratio(3, 4)? {
        run.answer_all();
    }

    for _ in 0..MOST_STEPS {
        if input.is_empty() {
            break;
        }

        run.step(input)?;

        let _ = run.session.take_changes();
        let _ = run.session.next_tick();
    }

    run.send_all();
    run.closed();

    Ok(())
}

fuzz_target!(|input: &[u8]| {
    let _ = run(&mut Unstructured::new(input));
});
