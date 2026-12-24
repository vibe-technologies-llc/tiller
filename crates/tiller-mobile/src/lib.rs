mod action;
mod connection;
mod credential;
mod error;
mod listener;
mod number;
mod offer;
mod shown;
mod zone;

pub use self::{
    action::{
        CarriedDeed, PrinterAction, PrinterArgument, PrinterAxis, PrinterCameraDeed, PrinterColor,
        PrinterControl, PrinterFileWork, PrinterMachineDeed, PrinterMeshDeed, PrinterProbeWay,
        PrinterQueueWork, PrinterReceiverDeed, PrinterSettingsDeed, PrinterSpoolDeed,
        PrinterTarget, PrinterTimelapseDeed, PrinterUpdateDeed,
    },
    connection::{
        PrinterApiKey, PrinterCameraForm, PrinterConnection, PrinterPresetForm,
        PrinterReceiverForm, PrinterThemeForm, PrinterUsersForm, ViewerLoad,
    },
    credential::PrinterCredential,
    error::MobileError,
    listener::{PrinterArea, PrinterListener},
    number::{ShownScale, TypedNumber, read_number, show_number, step_number, written_number},
    offer::{Pressed, ShownButton, ShownOffer, ShownQuestion},
    shown::{
        CurvePoint, PrinterCameraText, PrinterFileDeed, PrinterPictureArea, PrinterPresetText,
        PrinterReceiverText, PrinterSpan, PrinterThemeText, PrinterUserForm, PrinterUserText,
        PrinterViewerColours, PrinterViewerStep, ShownAboutPrint, ShownAddress, ShownApiKey,
        ShownAxis, ShownBanner, ShownBar, ShownBlank, ShownCameraCard, ShownCameraFeed,
        ShownCameraFold, ShownCameraFormField, ShownCameraKnob, ShownCameraLine, ShownCameraOption,
        ShownCameraSettings, ShownCameraSetup, ShownCameras, ShownCanBus, ShownChannel,
        ShownChartBars, ShownCheckSwitch, ShownCodePhone, ShownCommit, ShownConsole, ShownCurve,
        ShownCurves, ShownDevice, ShownDeviceGroup, ShownDial, ShownEndstop, ShownEndstops,
        ShownEntry, ShownFact, ShownFan, ShownFigure, ShownFilamentSensor, ShownFile,
        ShownFileDeed, ShownFiles, ShownFilm, ShownFlatness, ShownFolder, ShownHeater,
        ShownHistory, ShownKind, ShownLegendEntry, ShownLight, ShownLine, ShownLoad, ShownLog,
        ShownLogs, ShownMachine, ShownMacro, ShownMark, ShownMeasure, ShownMesh, ShownMeshRow,
        ShownMovement, ShownNetworkCameraForm, ShownNetworkCameraOffer, ShownNote, ShownNotice,
        ShownOfferedCamera, ShownOpenFile, ShownOutputs, ShownPage, ShownParameter, ShownPart,
        ShownPastPrint, ShownPin, ShownPowerDevice, ShownPreset, ShownPresetForm,
        ShownPresetHeater, ShownPrint, ShownPrintDetails, ShownProfile, ShownProgram,
        ShownProgress, ShownQrCode, ShownQueue, ShownQueueDeed, ShownQueueHead, ShownQueued,
        ShownRanked, ShownRanking, ShownReading, ShownReceiver, ShownReceiverCode,
        ShownReceiverEvent, ShownReceiverField, ShownReceiverForm, ShownReceiverTest,
        ShownReceiversCard, ShownRendering, ShownSection, ShownSensor, ShownSensorRow,
        ShownService, ShownSettingKnob, ShownSettings, ShownSignIn, ShownSpool, ShownSpoolCard,
        ShownSpoolChoice, ShownSpoolChoices, ShownStanding, ShownStatistics, ShownStep,
        ShownTemperatures, ShownTheme, ShownThemeColour, ShownThemeForm, ShownThemeGroup,
        ShownTimelapse, ShownTimelapseHead, ShownTimelapseSetting, ShownToSetUp, ShownToken,
        ShownTone, ShownTrace, ShownUnit, ShownUnitChoice, ShownUpdateRun, ShownUpdates,
        ShownUpdatesHead, ShownUser, ShownUserForm, ShownUsers, ShownViewerBlank,
        ShownViewerChoice, ShownViewerOffer, ShownViewerPage, ShownViewerPicture, ShownViewerStep,
        pages,
    },
    zone::ZoneChange,
};

uniffi::setup_scaffolding!();
