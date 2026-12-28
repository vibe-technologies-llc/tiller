#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub shown: &'static str,
    pub spelled_out: &'static str,
}

pub const STOP_KEY: Shortcut = Shortcut {
    shown: "Shift+Esc",
    spelled_out: "Shift+Escape",
};

pub const SWITCH_KEY: Shortcut = Shortcut {
    shown: "Ctrl+K",
    spelled_out: "Control+K Meta+K",
};

pub const SWITCH_KEY_ON_A_MAC: Shortcut = Shortcut {
    shown: "⌘K",
    spelled_out: SWITCH_KEY.spelled_out,
};
