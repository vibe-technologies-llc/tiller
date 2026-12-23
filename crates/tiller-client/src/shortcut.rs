#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub shown: &'static str,
    pub spelled_out: &'static str,
}

pub const STOP_KEY: Shortcut = Shortcut {
    shown: "Shift+Esc",
    spelled_out: "Shift+Escape",
};
