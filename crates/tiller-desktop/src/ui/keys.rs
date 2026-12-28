use gpui::{App, KeyBinding, Keystroke, Modifiers, OperatingSystem, actions};

pub const TEXT_FIELD: &str = "TextField";
pub const NUMBER_FIELD: &str = "NumberField";
pub const MENU: &str = "Menu";
pub const LIST: &str = "List";
pub const FILES: &str = "Files";
pub const QUEUE: &str = "Queue";
pub const LOG: &str = "Log";
pub const CHANGED_LINES: &str = "ChangedLines";
pub const COMMAND_LINE: &str = "CommandLine";
pub const EDITOR: &str = "Editor";
pub const CODE: &str = "Code";
pub const BESIDE_THE_CODE: &str = "BesideTheCode";
pub const SWITCHER: &str = "Switcher";

const COMMAND_LINES_TEXT: &str = "CommandLine > TextField";
const ESCAPE: &str = "escape";
const SWITCH: &str = "k";

actions!(
    tiller,
    [Quit, CloseWindow, FocusNext, FocusPrevious, OpenSwitcher]
);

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
        DeleteToStart,
        DeleteToEnd,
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
    [
        Previous,
        Next,
        PreviousPage,
        NextPage,
        First,
        Last,
        Choose,
        Dismiss
    ]
);

actions!(
    files,
    [
        ExtendUp,
        ExtendDown,
        ExtendPageUp,
        ExtendPageDown,
        ExtendToFirst,
        ExtendToLast,
        Toggle,
        Rename,
        Delete,
        OpenMenu,
        GoUp
    ]
);

actions!(editor, [Save, SaveAs, Find, FindPrevious]);

actions!(
    queue,
    [MoveUp, MoveDown, MoveToFront, MoveToEnd, OneMore, OneLess]
);

struct Chords {
    quit: &'static str,
    select_all: &'static str,
    copy: &'static str,
    cut: &'static str,
    paste: &'static str,
    undo: &'static str,
    redo: &'static str,
    word_left: &'static str,
    word_right: &'static str,
    select_word_left: &'static str,
    select_word_right: &'static str,
    delete_word_back: &'static str,
    delete_word_forward: &'static str,
    take_away: &'static str,
    save: &'static str,
    save_as: &'static str,
    find: &'static str,
    text_start: &'static str,
    text_end: &'static str,
    select_to_text_start: &'static str,
    select_to_text_end: &'static str,
}

const ON_A_MAC: Chords = Chords {
    quit: "cmd-q",
    select_all: "cmd-a",
    copy: "cmd-c",
    cut: "cmd-x",
    paste: "cmd-v",
    undo: "cmd-z",
    redo: "cmd-shift-z",
    word_left: "alt-left",
    word_right: "alt-right",
    select_word_left: "alt-shift-left",
    select_word_right: "alt-shift-right",
    delete_word_back: "alt-backspace",
    delete_word_forward: "alt-delete",
    take_away: "cmd-backspace",
    save: "cmd-s",
    save_as: "cmd-shift-s",
    find: "cmd-f",
    text_start: "cmd-up",
    text_end: "cmd-down",
    select_to_text_start: "cmd-shift-up",
    select_to_text_end: "cmd-shift-down",
};

const ELSEWHERE: Chords = Chords {
    quit: "ctrl-q",
    select_all: "ctrl-a",
    copy: "ctrl-c",
    cut: "ctrl-x",
    paste: "ctrl-v",
    undo: "ctrl-z",
    redo: "ctrl-shift-z",
    word_left: "ctrl-left",
    word_right: "ctrl-right",
    select_word_left: "ctrl-shift-left",
    select_word_right: "ctrl-shift-right",
    delete_word_back: "ctrl-backspace",
    delete_word_forward: "ctrl-delete",
    take_away: "delete",
    save: "ctrl-s",
    save_as: "ctrl-shift-s",
    find: "ctrl-f",
    text_start: "ctrl-home",
    text_end: "ctrl-end",
    select_to_text_start: "ctrl-shift-home",
    select_to_text_end: "ctrl-shift-end",
};

pub fn is_the_stop_key(keystroke: &Keystroke) -> bool {
    keystroke.key == ESCAPE && keystroke.modifiers == Modifiers::shift()
}

pub fn is_the_way_out(keystroke: &Keystroke) -> bool {
    keystroke.key == ESCAPE && !keystroke.modifiers.modified()
}

pub fn is_the_switch_key(keystroke: &Keystroke, os: OperatingSystem) -> bool {
    let is_with_command = os == OperatingSystem::Mac && keystroke.modifiers == Modifiers::command();

    keystroke.key.eq_ignore_ascii_case(SWITCH)
        && (is_with_command || keystroke.modifiers == Modifiers::control())
}

pub fn bind_keys(cx: &mut App) {
    let is_mac = cx.platform_info().os == OperatingSystem::Mac;
    let chords = if is_mac { ON_A_MAC } else { ELSEWHERE };

    cx.bind_keys([
        KeyBinding::new(chords.quit, Quit, None),
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
        KeyBinding::new(ESCAPE, Dismiss, None),
        KeyBinding::new(ESCAPE, Dismiss, Some(NUMBER_FIELD)),
        KeyBinding::new(ESCAPE, Dismiss, Some(MENU)),
        KeyBinding::new(ESCAPE, Dismiss, Some(COMMAND_LINE)),
        KeyBinding::new("up", Previous, Some(COMMAND_LINE)),
        KeyBinding::new("down", Next, Some(COMMAND_LINE)),
        KeyBinding::new("tab", Choose, Some(COMMAND_LINES_TEXT)),
        KeyBinding::new(chords.select_all, SelectAll, Some(LOG)),
        KeyBinding::new(chords.copy, Copy, Some(LOG)),
        KeyBinding::new("left", Left, Some(CHANGED_LINES)),
        KeyBinding::new("right", Right, Some(CHANGED_LINES)),
    ]);

    for context in [MENU, LIST, NUMBER_FIELD, LOG, CHANGED_LINES, SWITCHER] {
        let inside = Some(context);

        cx.bind_keys([
            KeyBinding::new("up", Previous, inside),
            KeyBinding::new("down", Next, inside),
            KeyBinding::new("pageup", PreviousPage, inside),
            KeyBinding::new("pagedown", NextPage, inside),
        ]);
    }

    for context in [MENU, LIST, LOG, CHANGED_LINES] {
        let inside = Some(context);

        cx.bind_keys([
            KeyBinding::new("home", First, inside),
            KeyBinding::new("end", Last, inside),
        ]);
    }

    for context in [MENU, LIST] {
        let inside = Some(context);

        cx.bind_keys([
            KeyBinding::new("enter", Choose, inside),
            KeyBinding::new("space", Choose, inside),
        ]);
    }

    cx.bind_keys(among_files(&chords));
    cx.bind_keys(in_the_queue(&chords));
    cx.bind_keys(around_the_code(&chords));

    for context in [TEXT_FIELD, CODE] {
        cx.bind_keys(typing(&chords, context));

        if is_mac {
            cx.bind_keys(typing_on_a_mac(context));
        }
    }

    cx.bind_keys(in_the_code(&chords));

    if is_mac {
        cx.bind_keys(in_the_code_on_a_mac());
    }
}

fn among_files(chords: &Chords) -> Vec<KeyBinding> {
    let inside = Some(FILES);

    vec![
        KeyBinding::new("shift-up", ExtendUp, inside),
        KeyBinding::new("shift-down", ExtendDown, inside),
        KeyBinding::new("shift-pageup", ExtendPageUp, inside),
        KeyBinding::new("shift-pagedown", ExtendPageDown, inside),
        KeyBinding::new("shift-home", ExtendToFirst, inside),
        KeyBinding::new("shift-end", ExtendToLast, inside),
        KeyBinding::new("space", Toggle, inside),
        KeyBinding::new(ESCAPE, Dismiss, inside),
        KeyBinding::new("f2", Rename, inside),
        KeyBinding::new(chords.take_away, Delete, inside),
        KeyBinding::new("shift-f10", OpenMenu, inside),
        KeyBinding::new("backspace", GoUp, inside),
        KeyBinding::new(chords.select_all, SelectAll, inside),
    ]
}

fn in_the_queue(chords: &Chords) -> Vec<KeyBinding> {
    let inside = Some(QUEUE);

    vec![
        KeyBinding::new("alt-up", MoveUp, inside),
        KeyBinding::new("alt-down", MoveDown, inside),
        KeyBinding::new("alt-home", MoveToFront, inside),
        KeyBinding::new("alt-end", MoveToEnd, inside),
        KeyBinding::new("+", OneMore, inside),
        KeyBinding::new("=", OneMore, inside),
        KeyBinding::new("-", OneLess, inside),
        KeyBinding::new(chords.take_away, Delete, inside),
        KeyBinding::new("shift-f10", OpenMenu, inside),
        KeyBinding::new(ESCAPE, Dismiss, inside),
    ]
}

fn around_the_code(chords: &Chords) -> Vec<KeyBinding> {
    vec![
        KeyBinding::new(chords.save, Save, Some(EDITOR)),
        KeyBinding::new(chords.save_as, SaveAs, Some(EDITOR)),
        KeyBinding::new(chords.find, Find, Some(EDITOR)),
        KeyBinding::new(ESCAPE, Dismiss, Some(BESIDE_THE_CODE)),
        KeyBinding::new("shift-enter", FindPrevious, Some(BESIDE_THE_CODE)),
    ]
}

fn in_the_code(chords: &Chords) -> Vec<KeyBinding> {
    let inside = Some(CODE);

    vec![
        KeyBinding::new("up", Previous, inside),
        KeyBinding::new("down", Next, inside),
        KeyBinding::new("pageup", PreviousPage, inside),
        KeyBinding::new("pagedown", NextPage, inside),
        KeyBinding::new("shift-up", ExtendUp, inside),
        KeyBinding::new("shift-down", ExtendDown, inside),
        KeyBinding::new("shift-pageup", ExtendPageUp, inside),
        KeyBinding::new("shift-pagedown", ExtendPageDown, inside),
        KeyBinding::new(chords.text_start, First, inside),
        KeyBinding::new(chords.text_end, Last, inside),
        KeyBinding::new(chords.select_to_text_start, ExtendToFirst, inside),
        KeyBinding::new(chords.select_to_text_end, ExtendToLast, inside),
        KeyBinding::new("shift-enter", Submit, inside),
        KeyBinding::new("tab", Choose, inside),
        KeyBinding::new(ESCAPE, Dismiss, inside),
        KeyBinding::new("shift-f10", OpenMenu, inside),
    ]
}

fn in_the_code_on_a_mac() -> Vec<KeyBinding> {
    let inside = Some(CODE);

    vec![
        KeyBinding::new("cmd-backspace", DeleteToStart, inside),
        KeyBinding::new("cmd-delete", DeleteToEnd, inside),
    ]
}

fn typing(chords: &Chords, context: &str) -> Vec<KeyBinding> {
    let inside = Some(context);

    vec![
        KeyBinding::new("left", Left, inside),
        KeyBinding::new("right", Right, inside),
        KeyBinding::new("home", Start, inside),
        KeyBinding::new("end", End, inside),
        KeyBinding::new("shift-left", SelectLeft, inside),
        KeyBinding::new("shift-right", SelectRight, inside),
        KeyBinding::new("shift-home", SelectToStart, inside),
        KeyBinding::new("shift-end", SelectToEnd, inside),
        KeyBinding::new("backspace", DeleteBack, inside),
        KeyBinding::new("shift-backspace", DeleteBack, inside),
        KeyBinding::new("delete", DeleteForward, inside),
        KeyBinding::new("enter", Submit, inside),
        KeyBinding::new(chords.select_all, SelectAll, inside),
        KeyBinding::new(chords.copy, Copy, inside),
        KeyBinding::new(chords.cut, Cut, inside),
        KeyBinding::new(chords.paste, Paste, inside),
        KeyBinding::new(chords.undo, Undo, inside),
        KeyBinding::new(chords.redo, Redo, inside),
        KeyBinding::new(chords.word_left, WordLeft, inside),
        KeyBinding::new(chords.word_right, WordRight, inside),
        KeyBinding::new(chords.select_word_left, SelectWordLeft, inside),
        KeyBinding::new(chords.select_word_right, SelectWordRight, inside),
        KeyBinding::new(chords.delete_word_back, DeleteWordBack, inside),
        KeyBinding::new(chords.delete_word_forward, DeleteWordForward, inside),
    ]
}

fn typing_on_a_mac(context: &str) -> Vec<KeyBinding> {
    let inside = Some(context);

    vec![
        KeyBinding::new("cmd-left", Start, inside),
        KeyBinding::new("cmd-right", End, inside),
        KeyBinding::new("cmd-shift-left", SelectToStart, inside),
        KeyBinding::new("cmd-shift-right", SelectToEnd, inside),
        KeyBinding::new("ctrl-a", Start, inside),
        KeyBinding::new("ctrl-e", End, inside),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_and_k_switches_everywhere_and_command_and_k_on_a_mac() {
        let is_switch = |keys, os| is_the_switch_key(&Keystroke::parse(keys).unwrap(), os);

        for os in [
            OperatingSystem::Linux,
            OperatingSystem::Windows,
            OperatingSystem::Mac,
        ] {
            assert!(is_switch("ctrl-k", os));
            assert!(!is_switch("k", os));
            assert!(!is_switch("ctrl-shift-k", os));
            assert!(!is_switch("ctrl-j", os));
        }

        assert!(is_switch("cmd-k", OperatingSystem::Mac));
        assert!(!is_switch("cmd-k", OperatingSystem::Linux));
    }
}
