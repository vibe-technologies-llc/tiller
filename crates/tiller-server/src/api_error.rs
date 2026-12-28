use std::{error, iter::successors};

use axum::{
    Json,
    extract::rejection::BytesRejection,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use thiserror::Error;
use tiller_camera::CameraError;
use tiller_config::ConfigError;
use tiller_files::FilesError;
use tiller_firmware::FirmwareError;
use tiller_machine::MachineError;
use tiller_protocol::calls::{
    cameras::NameError, job_queue::JobQueueStatus, timelapse::TimelapseOutOfRange,
};
use tiller_store::StoreError;

use crate::{
    AccessError, ApartError, CurrentPrint, DoorError, MqttError, NamedPathError, NoticeError,
    PowerError, SpoolmanError, StreamerError, StripError, UnseenPrint, UpdateError,
    import::ImportError, multipart::MultipartError, params::ParamsError,
    runs_the_printer::KlippyError,
};

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("Not Found")]
    PathNotFound,
    #[error("Method Not Allowed")]
    VerbNotAllowed,
    #[error("Method not found")]
    MethodNotFound,
    #[error("Method not found for transport HTTP")]
    ConnectionNeeded,
    #[error(transparent)]
    Params(#[from] ParamsError),
    #[error("Error Parsing Request Arguments. Is the Content-Type correct?")]
    UnreadableArguments,
    #[error("Invalid content type, application/json required")]
    JsonRequired,
    #[error(transparent)]
    Body(#[from] BytesRejection),
    #[error(transparent)]
    Form(#[from] MultipartError),
    #[error("the form field {0} is too long")]
    FormFieldTooLong(&'static str),
    #[error("the form field {0} is not text")]
    FormFieldNotText(&'static str),
    #[error("one upload carries one file")]
    SecondFile,
    #[error("Multipart filename omitted")]
    FilenameOmitted,
    #[error(transparent)]
    Files(#[from] FilesError),
    #[error("Metadata not available for <{0}>")]
    MetadataMissing(String),
    #[error("File {0} is not a valid gcode file")]
    NotGcode(String),
    #[error("Unsupported Command: {0}")]
    UnsupportedCommand(String),
    #[error("File must be located in the 'gcodes' root")]
    NotInGcodes,
    #[error("Conflict")]
    PrintNotStarted,
    #[error("the printer is neither printing nor paused")]
    NothingToSteer,
    #[error(transparent)]
    Access(#[from] AccessError),
    #[error(
        "this server is not known as \"{0}\"; if that name is yours, add it to `allowed_hosts` \
         under `[server]` in tiller.toml"
    )]
    UnknownHost(String),
    #[error(transparent)]
    Door(#[from] DoorError),
    #[error("Cross origin requests not allowed")]
    ForeignOrigin,
    #[error("Invalid Client Type: {0}")]
    InvalidClientType(String),
    #[error("Connection already identified: {name}")]
    AlreadyIdentified { name: String },
    #[error("Agent '{0}' already registered and connected")]
    AgentNameTaken(String),
    #[error("Agent {0} not connected")]
    AgentMissing(String),
    #[error("Only connections of the 'agent' type can send events")]
    EventsAreAgents,
    #[error("Only connections of the 'agent' type can register methods")]
    MethodsAreAgents,
    #[error("Event '{0}' is reserved")]
    EventReserved(String),
    #[error("The 'arguments' field must contain an object or a list")]
    UnfitAgentArguments,
    #[error("Agent {agent} RPC error")]
    AgentRefused { agent: String, error: Value },
    #[error("Agent {0} disconnected before it answered")]
    AgentLeft(String),
    #[error("Agent {agent} did not answer within {seconds} s")]
    AgentTookTooLong { agent: String, seconds: u64 },
    #[error("Agent {agent} answered with more than {limit} bytes")]
    AgentAnswerTooLarge { agent: String, limit: usize },
    #[error("Agent {agent} has {limit} calls waiting already")]
    AgentBusy { agent: String, limit: usize },
    #[error("an agent registers {limit} remote methods at most")]
    TooManyAgentMethods { limit: usize },
    #[error("No key matching entry id: {0}")]
    AnnouncementMissing(String),
    #[error("No subscription for {0}")]
    FeedUnknown(String),
    #[error("Feed '{0}' not stored")]
    FeedNotStored(String),
    #[error(
        "announcements are not fetched: tillerd takes nothing from the internet by itself, so \
         every feed stays empty"
    )]
    AnnouncementsNotFetched,
    #[error("No connection associated with subscription request")]
    NobodyToSubscribe,
    #[error("Streams of klipper's are only sent over /klippysocket")]
    StreamOutsideTheBridge,
    #[error("Refused during a print: {0}")]
    PrintIsOn(CurrentPrint),
    #[error("Refused during a print of {unit}: {print}")]
    AnotherPrintIsOn { unit: String, print: CurrentPrint },
    #[error("Refused, since {unit} may be printing: {why}")]
    AnotherPrintMayBeOn {
        unit: String,
        #[source]
        why: UnseenPrint,
    },
    #[error("{0:?} cannot be the name of a file to print")]
    UnprintableName(String),
    #[error("Read/Write access to namespace '{0}' is forbidden")]
    NamespaceForbidden(String),
    #[error("Write access to namespace '{0}' is forbidden")]
    NamespaceProtected(String),
    #[error("Webcam {0} not found")]
    WebcamUnknown(String),
    #[error("Webcam with UID {0} not found")]
    WebcamUidUnknown(String),
    #[error("Cannot overwrite webcam '{0}' sourced from Moonraker configuration")]
    WebcamNotWritable(String),
    #[error("Cannot delete webcam '{0}' sourced from Moonraker configuration")]
    WebcamNotDeletable(String),
    #[error(
        "Cannot rename webcam from '{from}' to '{to}'.  Webcam with requested name '{to}' \
         already exists."
    )]
    WebcamNameTaken { from: String, to: String },
    #[error("the address of '{0}' cannot be changed: tillerd streams that camera itself")]
    AddressIsOurs(String),
    #[error("there is no camera {0}")]
    CameraMissing(String),
    #[error("there is no camera at {0}")]
    DeviceIsNoCamera(String),
    #[error("a camera named \"{0}\" is there already")]
    CameraNameTaken(String),
    #[error("tillerd keeps at most {0} cameras")]
    TooManyCameras(usize),
    #[error("none of tillerd's own cameras is on")]
    NoCameraIsOn,
    #[error("a camera gives action=stream or action=snapshot, not {0:?}")]
    UnknownCameraAction(String),
    #[error(transparent)]
    CameraName(#[from] NameError),
    #[error("{}", in_full(.0))]
    Camera(#[source] CameraError),
    #[error(transparent)]
    Streamer(#[from] StreamerError),
    #[error(transparent)]
    Notice(#[from] NoticeError),
    #[error(transparent)]
    Power(#[from] PowerError),
    #[error(transparent)]
    Update(#[from] UpdateError),
    #[error(transparent)]
    Lights(#[from] StripError),
    #[error("No valid sensor named {0}")]
    SensorUnknown(String),
    #[error("{}", in_full(.0))]
    Mqtt(#[from] MqttError),
    #[error("Wildcards may not be used")]
    WildcardInTopic,
    #[error("'{0}' is not a topic")]
    UnfitTopic(String),
    #[error("a quality of service is 0, 1 or 2, not {0}")]
    UnfitQuality(u8),
    #[error(transparent)]
    Spoolman(#[from] SpoolmanError),
    #[error(transparent)]
    TimelapseOutOfRange(#[from] TimelapseOutOfRange),
    #[error("the time-lapse setting '{0}' is too long")]
    TimelapseTextTooLong(&'static str),
    #[error("the macro was not tried out, since {}", in_full(.0))]
    MacroNotTriedOut(#[source] ApartError),
    #[error("a macro to be tried out has {0} bytes at most")]
    MacroTooLong(usize),
    #[error("no prints were imported: {}", .0.words_for_an_app())]
    PrintsNotImported(#[source] Box<ImportError>),
    #[error("Invalid job uid: {0}")]
    JobMissing(String),
    #[error("Invalid `order` value: {0}")]
    InvalidOrder(String),
    #[error("Job in progress, cannot reset totals")]
    TotalsDuringAJob,
    #[error("G-Code File {0} does not exist")]
    FileToQueueMissing(String),
    #[error("Invalid job id: {0}")]
    QueuedJobMissing(String),
    #[error("the job queue holds at most {0} jobs")]
    JobQueueFull(usize),
    #[error("The queue was changed meanwhile, so its order stays as it is")]
    JobQueueChanged(JobQueueStatus),
    #[error("The new order has to name every job in the queue once")]
    JobOrderIncomplete,
    #[error("{0} is being started and keeps its place")]
    QueuedJobStarting(String),
    #[error("it was moved or deleted after it was queued")]
    QueuedFileGone,
    #[error("it was replaced after it was queued")]
    QueuedFileReplaced,
    #[error("the start was called off")]
    StartCalledOff,
    #[error("Klipper is not ready")]
    KlipperNotReady,
    #[error("Klipper is busy, so nothing was saved. Try again once it is done")]
    KlipperBusy,
    #[error("Nothing waits for the end of a print")]
    NoPowerWaits,
    #[error("the printer is paused")]
    PrinterIsPaused,
    #[error("Unknown application {0}")]
    LogUnknown(String),
    #[error("File Logging Disabled")]
    NoLogFile,
    #[error("Unable to detect Klipper Service, cannot perform manual rollover")]
    KlippersServiceUnknown,
    #[error("Unable to detect path to Klipper log file")]
    KlippersLogUnknown,
    #[error("tillerd is ending, so the log stays as it is")]
    RolloverCutShort,
    #[error("KLIPPER IS STOPPED: {unit} could not be started again, start it by hand")]
    KlipperNotStartedAgain {
        unit: String,
        #[source]
        why: MachineError,
    },
    #[error("not started again, since {}", in_full(.0))]
    ConfigUnusable(#[source] ConfigError),
    #[error("not started again, since {}", in_full(.0))]
    LinkedUnusable(#[source] FilesError),
    #[error("not started again, since {0}")]
    PathsUnusable(#[source] NamedPathError),
    #[error("at most {0} files and folders are packed at once")]
    TooManyToPack(usize),
    #[error("too many archives are being made at once, try again shortly")]
    TooManyArchives,
    #[error("Too many requests at once")]
    TooManyCalls,
    #[error("Maximum Number of Websocket Connections Reached")]
    TooManyConnections,
    #[error("Internal Server Error")]
    HandlerPanicked,
    #[error("Internal Server Error")]
    UnwritableReply(#[source] serde_json::Error),
    #[error(transparent)]
    Firmware(#[from] FirmwareError),
    #[error(transparent)]
    KlippersSocket(#[from] KlippyError),
    #[error(transparent)]
    Machine(#[from] MachineError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(
        "nothing can be read or saved: the store met a fault, most likely a full disk, and could \
         not be opened again yet"
    )]
    StoreOutOfOrder,
}

impl ApiError {
    #[allow(clippy::too_many_lines)]
    pub fn status(&self) -> StatusCode {
        match self {
            Self::PathNotFound
            | Self::MethodNotFound
            | Self::ConnectionNeeded
            | Self::MetadataMissing(_)
            | Self::WebcamUnknown(_)
            | Self::WebcamUidUnknown(_)
            | Self::CameraMissing(_)
            | Self::NoCameraIsOn
            | Self::JobMissing(_) => StatusCode::NOT_FOUND,

            Self::Params(_)
            | Self::UnreadableArguments
            | Self::JsonRequired
            | Self::InvalidClientType(_)
            | Self::AlreadyIdentified { .. }
            | Self::FormFieldTooLong(_)
            | Self::FormFieldNotText(_)
            | Self::SecondFile
            | Self::FilenameOmitted
            | Self::NotGcode(_)
            | Self::UnsupportedCommand(_)
            | Self::NotInGcodes
            | Self::NobodyToSubscribe
            | Self::StreamOutsideTheBridge
            | Self::PrintIsOn(_)
            | Self::AnotherPrintIsOn { .. }
            | Self::AnotherPrintMayBeOn { .. }
            | Self::UnprintableName(_)
            | Self::WebcamNotWritable(_)
            | Self::WebcamNotDeletable(_)
            | Self::WebcamNameTaken { .. }
            | Self::AddressIsOurs(_)
            | Self::DeviceIsNoCamera(_)
            | Self::CameraNameTaken(_)
            | Self::TooManyCameras(_)
            | Self::UnknownCameraAction(_)
            | Self::CameraName(_)
            | Self::TimelapseOutOfRange(_)
            | Self::TimelapseTextTooLong(_)
            | Self::MacroTooLong(_)
            | Self::TooManyToPack(_)
            | Self::InvalidOrder(_)
            | Self::TotalsDuringAJob
            | Self::PrintsNotImported(_)
            | Self::FileToQueueMissing(_)
            | Self::QueuedJobMissing(_)
            | Self::JobQueueFull(_)
            | Self::JobOrderIncomplete
            | Self::QueuedFileGone
            | Self::QueuedFileReplaced
            | Self::StartCalledOff
            | Self::PrinterIsPaused
            | Self::KlipperBusy
            | Self::NoPowerWaits
            | Self::Power(_)
            | Self::Lights(_)
            | Self::SensorUnknown(_)
            | Self::WildcardInTopic
            | Self::UnfitTopic(_)
            | Self::UnfitQuality(_)
            | Self::LogUnknown(_)
            | Self::NoLogFile
            | Self::KlippersServiceUnknown
            | Self::KlippersLogUnknown
            | Self::ConfigUnusable(_)
            | Self::LinkedUnusable(_)
            | Self::PathsUnusable(_)
            | Self::AgentNameTaken(_)
            | Self::AgentMissing(_)
            | Self::EventsAreAgents
            | Self::MethodsAreAgents
            | Self::EventReserved(_)
            | Self::UnfitAgentArguments
            | Self::TooManyAgentMethods { .. }
            | Self::AnnouncementMissing(_)
            | Self::FeedUnknown(_)
            | Self::FeedNotStored(_)
            | Self::Firmware(
                FirmwareError::Refused { .. } | FirmwareError::RemoteMethodTaken { .. },
            ) => StatusCode::BAD_REQUEST,

            Self::Camera(error) => status_of_camera(error),
            Self::MacroNotTriedOut(error) => error.status(),
            Self::Form(error) => status_of_form(error),
            Self::Files(error) => status_of_files(error),
            Self::Machine(error) => status_of_machine(error),

            Self::Store(error) => status_of_store(error),

            Self::HandlerPanicked
            | Self::UnwritableReply(_)
            | Self::AgentLeft(_)
            | Self::KlipperNotStartedAgain { .. } => StatusCode::INTERNAL_SERVER_ERROR,

            Self::AgentRefused { .. } => StatusCode::FAILED_DEPENDENCY,
            Self::AgentTookTooLong { .. } => StatusCode::GATEWAY_TIMEOUT,
            Self::AgentAnswerTooLarge { .. } => StatusCode::BAD_GATEWAY,

            Self::AnnouncementsNotFetched => StatusCode::NOT_IMPLEMENTED,

            Self::VerbNotAllowed => StatusCode::METHOD_NOT_ALLOWED,

            Self::PrintNotStarted
            | Self::NothingToSteer
            | Self::JobQueueChanged(_)
            | Self::QueuedJobStarting(_) => StatusCode::CONFLICT,

            Self::Body(rejection) => rejection.status(),
            Self::Access(error) => error.status(),
            Self::Door(error) => error.status(),
            Self::Notice(error) => error.status(),
            Self::Mqtt(error) => error.status(),
            Self::Spoolman(error) => error.status(),
            Self::Streamer(error) => error.status(),
            Self::Update(error) => error.status(),

            Self::UnknownHost(_)
            | Self::ForeignOrigin
            | Self::NamespaceForbidden(_)
            | Self::NamespaceProtected(_) => StatusCode::FORBIDDEN,

            Self::TooManyCalls | Self::AgentBusy { .. } => StatusCode::TOO_MANY_REQUESTS,

            Self::TooManyConnections
            | Self::TooManyArchives
            | Self::KlipperNotReady
            | Self::RolloverCutShort
            | Self::Firmware(_)
            | Self::KlippersSocket(_)
            | Self::StoreOutOfOrder => StatusCode::SERVICE_UNAVAILABLE,
        }
    }

    pub(crate) fn data(&self) -> Option<Value> {
        match self {
            Self::AgentRefused { error, .. } => Some(error.clone()),
            Self::JobQueueChanged(present) => serde_json::to_value(present).ok(),
            _ => None,
        }
    }

    pub(crate) fn is_a_fault_of_the_store(&self) -> bool {
        match self {
            Self::StoreOutOfOrder => true,
            Self::Store(error) => error.is_a_fault_of_the_disk(),
            _ => false,
        }
    }
}

pub(crate) fn in_full(error: &dyn error::Error) -> String {
    successors(error.source(), |error| error.source())
        .map(ToString::to_string)
        .fold(error.to_string(), |told, source| {
            if told.contains(&source) {
                told
            } else {
                format!("{told}: {source}")
            }
        })
}

impl From<CameraError> for ApiError {
    fn from(error: CameraError) -> Self {
        Self::Camera(error)
    }
}

fn status_of_camera(error: &CameraError) -> StatusCode {
    match error {
        CameraError::NotOn => StatusCode::NOT_FOUND,
        CameraError::NoFormat | CameraError::SourceTaken(_) => StatusCode::BAD_REQUEST,

        CameraError::FfmpegMissing
        | CameraError::RpicamMissing
        | CameraError::NotStarted { .. }
        | CameraError::Unplugged
        | CameraError::TooManyViewers(_)
        | CameraError::NoPicture(_)
        | CameraError::Stuck
        | CameraError::Ended(_)
        | CameraError::NetworkCamera(_)
        | CameraError::EncoderDoesNotWork { .. }
        | CameraError::NoEncoder
        | CameraError::PictureTooLarge(_)
        | CameraError::FragmentTooLarge(_)
        | CameraError::NoSizeOfAFilm
        | CameraError::NoPictureStream
        | CameraError::NoVideoStream
        | CameraError::Unreadable(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}

fn status_of_form(error: &MultipartError) -> StatusCode {
    match error {
        MultipartError::Malformed | MultipartError::CutOff => StatusCode::BAD_REQUEST,
        MultipartError::Stalled => StatusCode::REQUEST_TIMEOUT,
        MultipartError::TooLarge { .. } => StatusCode::PAYLOAD_TOO_LARGE,
    }
}

fn status_of_files(error: &FilesError) -> StatusCode {
    match error {
        FilesError::LeadsOut(_)
        | FilesError::Git
        | FilesError::MoreThanKlipper(_)
        | FilesError::NotKlippersLog(_)
        | FilesError::Reserved { .. }
        | FilesError::InUse
        | FilesError::Loaded => StatusCode::FORBIDDEN,

        FilesError::FolderReadOnly | FilesError::NotDeletable(_) => StatusCode::METHOD_NOT_ALLOWED,
        FilesError::ChecksumMismatch { .. } => StatusCode::UNPROCESSABLE_ENTITY,
        FilesError::PackageTooLarge { .. } => StatusCode::PAYLOAD_TOO_LARGE,
        FilesError::ChangedMeanwhile(_) => StatusCode::CONFLICT,

        FilesError::NoRoom
        | FilesError::Archive(_)
        | FilesError::OutOfWatches { .. }
        | FilesError::TooMuchToWatch { .. }
        | FilesError::Unwatchable(_)
        | FilesError::Io { .. } => StatusCode::INTERNAL_SERVER_ERROR,

        FilesError::Escapes(_)
        | FilesError::TooLong
        | FilesError::UnfitName(_)
        | FilesError::UnknownRoot(_)
        | FilesError::RootItself(_)
        | FilesError::LeadsNowhere(_)
        | FilesError::LinkedHoldsTooMuch { .. }
        | FilesError::LinkedIsReserved { .. }
        | FilesError::LinkedMissing(_)
        | FilesError::NotKlipper(_)
        | FilesError::NoKlippersLog(_)
        | FilesError::Missing(_)
        | FilesError::FolderMissing(_)
        | FilesError::NotAFile(_)
        | FilesError::TooLargeToRead { .. }
        | FilesError::AlreadyExists(_)
        | FilesError::NotEmpty(_)
        | FilesError::IntoItself(_)
        | FilesError::DestinationReadOnly(_)
        | FilesError::SourceReadOnly(_)
        | FilesError::NothingToArchive
        | FilesError::NotPermitted(_)
        | FilesError::PackageUnreadable { .. }
        | FilesError::PackageIndexTooLarge(_)
        | FilesError::PackageWithoutModel(_)
        | FilesError::PackageDamaged { .. } => StatusCode::BAD_REQUEST,
    }
}

fn status_of_store(error: &StoreError) -> StatusCode {
    match error {
        StoreError::NamespaceMissing(_)
        | StoreError::KeyMissing { .. }
        | StoreError::BackupMissing(_) => StatusCode::NOT_FOUND,

        StoreError::NamespaceUnnamed
        | StoreError::NamespaceTooLong { .. }
        | StoreError::TooManyNamespaces { .. }
        | StoreError::InvalidKey(_)
        | StoreError::KeyTooLong { .. }
        | StoreError::NotAnObject { .. }
        | StoreError::TooDeep { .. }
        | StoreError::InvalidBackupName(_)
        | StoreError::BackupNameTooLong { .. }
        | StoreError::NothingToRestore(_)
        | StoreError::BackupUnreadable { .. }
        | StoreError::BackupOfSomethingElse(_)
        | StoreError::NewerSchema { .. } => StatusCode::BAD_REQUEST,

        StoreError::RecordTooLarge { .. } => StatusCode::PAYLOAD_TOO_LARGE,

        StoreError::Open { .. }
        | StoreError::Transaction(_)
        | StoreError::Table(_)
        | StoreError::Storage(_)
        | StoreError::Commit(_)
        | StoreError::Compact(_)
        | StoreError::Value(_)
        | StoreError::Io { .. } => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

fn status_of_machine(error: &MachineError) -> StatusCode {
    match error {
        MachineError::NotAllowed(_)
        | MachineError::NotInstalled(_)
        | MachineError::OwnService(_)
        | MachineError::InsideContainer { .. }
        | MachineError::UnknownCanInterface(_)
        | MachineError::StillRunning(_) => StatusCode::BAD_REQUEST,

        MachineError::NotPermitted { .. } => StatusCode::FORBIDDEN,

        MachineError::NoServiceManager
        | MachineError::Unreachable(_)
        | MachineError::TookTooLong => StatusCode::SERVICE_UNAVAILABLE,

        MachineError::Refused { .. }
        | MachineError::CanBus { .. }
        | MachineError::Gpio { .. }
        | MachineError::NothingNamedSo { .. }
        | MachineError::SeveralNamedSo { .. }
        | MachineError::NotMeasured { .. }
        | MachineError::BrokenOff => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status();
        let mut error = json!({"code": status.as_u16(), "message": self.to_string()});

        if let Some(data) = self.data() {
            error["data"] = data;
        }

        (status, Json(json!({"error": error}))).into_response()
    }
}
