use std::io;

use thiserror::Error;
use tiller_client::format::sentence;
use tiller_link::LinkError;

#[derive(Debug, Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum MobileError {
    #[error("This is not an address of a printer.")]
    NotAnAddress,
    #[error("The key or the token is empty.")]
    EmptyCredential,
    #[error("What was kept of the printer's likeness cannot be read.")]
    LikenessNotUnderstood,
    #[error("{}", sentence(&.0.to_string()))]
    LinkNotStarted(#[source] LinkError),
    #[error("This phone could not start another thread.")]
    ThreadNotStarted(#[source] io::Error),
    #[error("This is not a number.")]
    NotANumber,
    #[error("Nothing lies between {lowest} and {highest}.")]
    NotAScale { lowest: f64, highest: f64 },
    #[error("The phone apps have no files page yet, so “{label}” does nothing here.")]
    FilesNotBuilt { label: String },
    #[error("The phone apps have no queue page yet, so “{label}” does nothing here.")]
    QueueNotBuilt { label: String },
    #[error("The phone apps have no bed mesh page yet, so “{label}” does nothing here.")]
    MeshNotBuilt { label: String },
    #[error(
        "The phone apps have no page for setting up Klipper yet, so “{label}” does nothing here."
    )]
    SetupNotBuilt { label: String },
    #[error("The phone apps have no machine page yet, so “{label}” does nothing here.")]
    MachineNotBuilt { label: String },
    #[error("The phone apps have no time-lapse page yet, so “{label}” does nothing here.")]
    TimelapseNotBuilt { label: String },
    #[error("The phone apps have no camera page yet, so “{label}” does nothing here.")]
    CamerasNotBuilt { label: String },
    #[error("The phone apps have no presets yet, so “{label}” does nothing here.")]
    PresetsNotBuilt { label: String },
    #[error("The phone apps have no settings page yet, so “{label}” does nothing here.")]
    SettingsNotBuilt { label: String },
    #[error("The phone apps have no page of updates yet, so “{label}” does nothing here.")]
    UpdatesNotBuilt { label: String },
}
