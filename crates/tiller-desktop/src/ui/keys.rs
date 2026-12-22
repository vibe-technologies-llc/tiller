use gpui::{App, KeyBinding, OperatingSystem, actions};

pub const TEXT_FIELD: &str = "TextField";
pub const NUMBER_FIELD: &str = "NumberField";
pub const MENU: &str = "Menu";
pub const LIST: &str = "List";
pub const DIALOG: &str = "Dialog";

const STOP: &str = "shift-escape";
pub const STOP_SHOWN: &str = "Shift+Esc";

actions!(tiller, [Quit, StopNow, FocusNext, FocusPrevious]);

actions!(
    text_field,
    [
        Left,
        Right,
        WordLeft,
        WordRight,
        Start,
        End,
        SelectLeft,
        SelectRight,
        SelectWordLeft,
        SelectWordRight,
        SelectToStart,
        SelectToEnd,
        SelectAll,
        DeleteBack,
        DeleteForward,
        DeleteWordBack,
        DeleteWordForward,
        Copy,
        Cut,
        Paste,
        Undo,
        Redo,
        Submit
    ]
);

actions!(
    choosing,
    [Previous, Next, PreviousPage, NextPage, First, Last, Choose, Dismiss]
);

pub fn bind_keys(cx: &mut App) {
    let is_mac = cx.platform_info().os == OperatingSystem::Mac;

    cx.bind_keys([
        KeyBinding::new("secondary-q", Quit, None),
        KeyBinding::new(STOP, StopNow, None),
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
        KeyBinding::new("escape", Dismiss, Some(DIALOG)),
        KeyBinding::new("escape", Dismiss, Some(NUMBER_FIELD)),
        KeyBinding::new("escape", Dismiss, Some(MENU)),
    ]);

    for context in [MENU, LIST, NUMBER_FIELD] {
        let inside = Some(context);

        cx.bind_keys([
            KeyBinding::new("up", Previous, inside),
            KeyBinding::new("down", Next, inside),
            KeyBinding::new("pageup", PreviousPage, inside),
            KeyBinding::new("pagedown", NextPage, inside),
        ]);
    }

    for context in [MENU, LIST] {
        let inside = Some(context);

        cx.bind_keys([
            KeyBinding::new("home", First, inside),
            KeyBinding::new("end", Last, inside),
            KeyBinding::new("enter", Choose, inside),
            KeyBinding::new("space", Choose, inside),
        ]);
    }

    cx.bind_keys(typing(if is_mac { "alt" } else { "ctrl" }));

    if is_mac {
        cx.bind_keys(typing_on_a_mac());
    }
}

fn typing(word: &str) -> Vec<KeyBinding> {
    let inside = Some(TEXT_FIELD);

    vec![
        KeyBinding::new("left", Left, inside),
        KeyBinding::new("right", Right, inside),
        KeyBinding::new("home", Start, inside),
        KeyBinding::new("end", End, inside),
        KeyBinding::new("shift-left", SelectLeft, inside),
        KeyBinding::new("shift-right", SelectRight, inside),
        KeyBinding::new("shift-home", SelectToStart, inside),
        KeyBinding::new("shift-end", SelectToEnd, inside),
        KeyBinding::new(&format!("{word}-left"), WordLeft, inside),
        KeyBinding::new(&format!("{word}-right"), WordRight, inside),
        KeyBinding::new(&format!("{word}-shift-left"), SelectWordLeft, inside),
        KeyBinding::new(&format!("{word}-shift-right"), SelectWordRight, inside),
        KeyBinding::new("backspace", DeleteBack, inside),
        KeyBinding::new("shift-backspace", DeleteBack, inside),
        KeyBinding::new("delete", DeleteForward, inside),
        KeyBinding::new(&format!("{word}-backspace"), DeleteWordBack, inside),
        KeyBinding::new(&format!("{word}-delete"), DeleteWordForward, inside),
        KeyBinding::new("secondary-a", SelectAll, inside),
        KeyBinding::new("secondary-c", Copy, inside),
        KeyBinding::new("secondary-x", Cut, inside),
        KeyBinding::new("secondary-v", Paste, inside),
        KeyBinding::new("secondary-z", Undo, inside),
        KeyBinding::new("secondary-shift-z", Redo, inside),
        KeyBinding::new("secondary-y", Redo, inside),
        KeyBinding::new("enter", Submit, inside),
    ]
}

fn typing_on_a_mac() -> Vec<KeyBinding> {
    let inside = Some(TEXT_FIELD);

    vec![
        KeyBinding::new("cmd-left", Start, inside),
        KeyBinding::new("cmd-right", End, inside),
        KeyBinding::new("cmd-shift-left", SelectToStart, inside),
        KeyBinding::new("cmd-shift-right", SelectToEnd, inside),
        KeyBinding::new("ctrl-a", Start, inside),
        KeyBinding::new("ctrl-e", End, inside),
    ]
}
