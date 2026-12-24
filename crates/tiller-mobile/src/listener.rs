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
}

#[uniffi::export(callback_interface)]
pub trait PrinterListener: Send + Sync {
    fn changed(&self, areas: Vec<PrinterArea>);
}
