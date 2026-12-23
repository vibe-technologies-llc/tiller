use leptos::prelude::*;
use wasm_bindgen::{JsCast as _, closure::Closure};
use web_sys::KeyboardEvent;

use crate::link::Link;

const KEY_DOWN: &str = "keydown";
const ESCAPE: &str = "Escape";
const TAKEN_BY_AN_INPUT_METHOD: &str = "Process";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meaning {
    Stop,
    StillHeld,
    SomethingElse,
}

#[derive(Clone, Copy, Debug)]
struct Stroke<'a> {
    key: &'a str,
    code: &'a str,
    is_with_shift: bool,
    is_with_another: bool,
    is_repeated: bool,
}

impl Stroke<'_> {
    fn meaning(self) -> Meaning {
        let is_escape =
            self.key == ESCAPE || (self.key == TAKEN_BY_AN_INPUT_METHOD && self.code == ESCAPE);

        if !is_escape {
            Meaning::SomethingElse
        } else if self.is_repeated {
            Meaning::StillHeld
        } else if self.is_with_shift && !self.is_with_another {
            Meaning::Stop
        } else {
            Meaning::SomethingElse
        }
    }
}

pub fn listen_for_the_stop_key(link: Link) {
    let on_key = Closure::<dyn Fn(KeyboardEvent)>::new(move |event: KeyboardEvent| {
        let (key, code) = (event.key(), event.code());

        let meaning = Stroke {
            key: &key,
            code: &code,
            is_with_shift: event.shift_key(),
            is_with_another: event.ctrl_key() || event.alt_key() || event.meta_key(),
            is_repeated: event.repeat(),
        }
        .meaning();

        if meaning == Meaning::SomethingElse {
            return;
        }

        event.prevent_default();
        event.stop_immediate_propagation();

        if meaning == Meaning::Stop {
            link.emergency_stop();
        }
    })
    .into_js_value();

    let _the_window_takes_listeners =
        window().add_event_listener_with_callback_and_bool(KEY_DOWN, on_key.unchecked_ref(), true);
}

#[cfg(test)]
mod tests {
    use super::*;

    const STOP: Stroke<'_> = Stroke {
        key: "Escape",
        code: "Escape",
        is_with_shift: true,
        is_with_another: false,
        is_repeated: false,
    };

    #[test]
    fn shift_and_escape_stop_once_however_long_they_are_held() {
        let held = Stroke {
            is_repeated: true,
            ..STOP
        };
        let shift_let_go_first = Stroke {
            is_with_shift: false,
            ..held
        };

        assert_eq!(STOP.meaning(), Meaning::Stop);
        assert_eq!(held.meaning(), Meaning::StillHeld);
        assert_eq!(shift_let_go_first.meaning(), Meaning::StillHeld);
    }

    #[test]
    fn an_input_method_in_the_middle_of_a_word_does_not_hide_the_stop() {
        let composing = Stroke {
            key: "Process",
            ..STOP
        };
        let another_key = Stroke {
            code: "KeyA",
            ..composing
        };

        assert_eq!(composing.meaning(), Meaning::Stop);
        assert_eq!(another_key.meaning(), Meaning::SomethingElse);
    }

    #[test]
    fn escape_alone_and_other_chords_are_left_to_whoever_wants_them() {
        let alone = Stroke {
            is_with_shift: false,
            ..STOP
        };
        let with_control = Stroke {
            is_with_another: true,
            ..STOP
        };
        let another_key = Stroke {
            key: "Enter",
            code: "Enter",
            ..STOP
        };

        for stroke in [alone, with_control, another_key] {
            assert_eq!(stroke.meaning(), Meaning::SomethingElse, "{stroke:?}");
        }
    }
}
