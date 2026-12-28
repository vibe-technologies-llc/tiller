#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MacroFile {
    pub name: &'static str,
    pub contents: &'static str,
}

pub const PURGE: MacroFile = MacroFile {
    name: "tiller-purge.cfg",
    contents: include_str!("../../../klipper/tiller-purge.cfg"),
};

pub const TIMELAPSE: MacroFile = MacroFile {
    name: "tiller-timelapse.cfg",
    contents: include_str!("../../../klipper/tiller-timelapse.cfg"),
};

pub const PAUSE: MacroFile = MacroFile {
    name: "tiller-pause.cfg",
    contents: include_str!("../../../klipper/tiller-pause.cfg"),
};
