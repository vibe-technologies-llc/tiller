use std::sync::Arc;

use crate::PrinterPass;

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
    ByHand,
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
    Pass,
    Spools,
    Receivers,
    Users,
    Picture,
    Questions,
}

#[uniffi::export(callback_interface)]
pub trait CloudflareSignInListener: Send + Sync {
    fn open_page(&self, url: String);
    fn signed_in(&self, pass: Arc<PrinterPass>);
    fn failed(&self, reason: String);
}

#[uniffi::export(callback_interface)]
pub trait PrinterCameraListener: Send + Sync {
    fn newer(&self);
}

#[uniffi::export(callback_interface)]
pub trait PrinterListener: Send + Sync {
    fn changed(&self, areas: Vec<PrinterArea>);
}
