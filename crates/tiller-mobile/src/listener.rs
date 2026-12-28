#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterArea {
    Standing,
    Dashboard,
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
    Lights,
    Pages,
    Machine,
    Settings,
    TemperatureCurves,
    SignIn,
    Credential,
    Spools,
    Receivers,
    Users,
    Picture,
    Questions,
}

#[uniffi::export(callback_interface)]
pub trait PrinterCameraListener: Send + Sync {
    fn newer(&self);
}

#[uniffi::export(callback_interface)]
pub trait PrinterListener: Send + Sync {
    fn changed(&self, areas: Vec<PrinterArea>);
}
