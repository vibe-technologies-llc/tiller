#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterArea {
    Standing,
    Print,
    Temperatures,
    Movement,
    Outputs,
    Macros,
    Console,
    Notices,
    Likeness,
    Files,
    Queue,
    History,
    BedMesh,
    Viewer,
    Cameras,
    Timelapse,
    Machine,
    Settings,
    TemperatureCurves,
    SignIn,
    Credential,
}

#[uniffi::export(callback_interface)]
pub trait PrinterListener: Send + Sync {
    fn changed(&self, areas: Vec<PrinterArea>);
}

#[uniffi::export(callback_interface)]
pub trait PrinterZone: Send + Sync {
    fn seconds_east(&self, at_unix_seconds: i64) -> i32;
}
