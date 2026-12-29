mod action;
mod connection;
mod credential;
mod error;
mod listener;
mod look;
mod number;
mod offer;
mod shown;
mod zone;

pub use self::{
    action::{
        CarriedDeed, PrinterAction, PrinterArgument, PrinterAxis, PrinterCameraDeed, PrinterColor,
        PrinterControl, PrinterDegrees, PrinterFileWork, PrinterLightsEdit, PrinterLightsKey,
        PrinterLightsSubject, PrinterMachineDeed, PrinterMeshDeed, PrinterProbeWay,
        PrinterQueueWork, PrinterReceiverDeed, PrinterSettingsDeed, PrinterSpoolDeed,
        PrinterTarget, PrinterTimelapseDeed, PrinterTint, PrinterUpdateDeed,
    },
    connection::{
        PictureLimits, PrinterApiKey, PrinterCameraForm, PrinterCameraWatch,
        PrinterCloudflareSignIn, PrinterCommandLine, PrinterConnection, PrinterOwnTestForm,
        PrinterPresetForm, PrinterPriceForm, PrinterPrintImport, PrinterReceiverForm,
        PrinterThemeForm, PrinterTransfers, PrinterUsersForm, ViewerLoad, check_authority, name_of,
        picture_limits, read_address, read_away_address, stop_of,
    },
    credential::{PrinterCredential, PrinterHeader, PrinterPass},
    error::MobileError,
    listener::{CloudflareSignInListener, PrinterArea, PrinterCameraListener, PrinterListener},
    look::{PrinterLook, ShownDeviceTheme, ShownDeviceThemes, ShownLookChoice, ShownPalette},
    number::{
        ShownScale, ShownTypedSetting, TypedNumber, read_number, read_setting, show_number,
        step_number, typed_setting, written_number,
    },
    offer::{Pressed, ShownButton, ShownOffer, ShownQuestion},
    shown::{
        CloudflareSignInWords, CurvePoint, KeptSignInWords, PrinterCameraText, PrinterCard,
        PrinterConsoleFilter, PrinterDownloadWay, PrinterFileDeed, PrinterFormField, PrinterHaul,
        PrinterMacroField, PrinterPack, PrinterPictureArea, PrinterPlace, PrinterPresetText,
        PrinterReceiverText, PrinterSpan, PrinterThemeText, PrinterTransferId,
        PrinterTransferTrouble, PrinterTypedLight, PrinterUserForm, PrinterUserText,
        PrinterViewerColours, PrinterViewerStep, ShownAboutPrint, ShownAddress, ShownAfterwards,
        ShownApiKey, ShownArrangedCard, ShownArrangedColumn, ShownArranging, ShownAxis,
        ShownBanner, ShownBar, ShownBlank, ShownByHand, ShownCameraCard, ShownCameraFeed,
        ShownCameraFold, ShownCameraFormField, ShownCameraKnob, ShownCameraLine, ShownCameraOption,
        ShownCameraPicture, ShownCameraSettings, ShownCameraSetup, ShownCameraWatch, ShownCameras,
        ShownCanBus, ShownChannel, ShownChartBars, ShownCheckSwitch, ShownChosen,
        ShownChosenStride, ShownCodePhone, ShownColumnWidth, ShownCommandLine, ShownCommit,
        ShownCompletion, ShownConsole, ShownConsoleSwitch, ShownCurve, ShownCurves, ShownDashboard,
        ShownDashboardCard, ShownDevice, ShownDeviceGroup, ShownDial, ShownEndstop, ShownEndstops,
        ShownEntry, ShownFact, ShownFan, ShownFigure, ShownFilamentSensor, ShownFile,
        ShownFileDeed, ShownFiles, ShownFilm, ShownFlatness, ShownFolder, ShownFolderChoice,
        ShownHandButton, ShownHeater, ShownHistory, ShownInk, ShownJob, ShownJobCard, ShownKind,
        ShownLegendEntry, ShownLight, ShownLightCell, ShownLightChannel, ShownLightGroup,
        ShownLightItem, ShownLightItems, ShownLightKnob, ShownLightLevel, ShownLightMark,
        ShownLightPart, ShownLightPicture, ShownLightPress, ShownLightProgress, ShownLightScene,
        ShownLightScenes, ShownLightSetting, ShownLightStage, ShownLightStages, ShownLightStrip,
        ShownLightTarget, ShownLightTint, ShownLights, ShownLightsDraft, ShownLine, ShownLoad,
        ShownLog, ShownLogs, ShownMachine, ShownMacro, ShownMacroRun, ShownMark, ShownMeasure,
        ShownMesh, ShownMeshReading, ShownMeshRow, ShownMovement, ShownNetworkCameraForm,
        ShownNetworkCameraOffer, ShownNote, ShownNotice, ShownOfferedCamera, ShownOfferedPreset,
        ShownOfferedPresets, ShownOfferedWay, ShownOpenFile, ShownOutputs, ShownOwnTest,
        ShownOwnTestForm, ShownOwnTests, ShownPage, ShownParameter, ShownPart, ShownParts,
        ShownPastPrint, ShownPin, ShownPlace, ShownPowerDevice, ShownPreset, ShownPresetForm,
        ShownPresetHeater, ShownPriceField, ShownPriceForm, ShownPrint, ShownPrintDetails,
        ShownPrintImport, ShownProfile, ShownProgram, ShownProgress, ShownQrCode, ShownQueue,
        ShownQueueDeed, ShownQueueHead, ShownQueued, ShownQuickLights, ShownQuickScene,
        ShownQuickStrip, ShownRanked, ShownRanking, ShownReading, ShownReceiver, ShownReceiverCode,
        ShownReceiverEvent, ShownReceiverField, ShownReceiverForm, ShownReceiverTest,
        ShownReceiversCard, ShownRendering, ShownSection, ShownSensor, ShownSensorRow,
        ShownService, ShownSettingKnob, ShownSettings, ShownSignIn, ShownSpool, ShownSpoolCard,
        ShownSpoolChoice, ShownSpoolChoices, ShownStanding, ShownStatistics, ShownStep, ShownStill,
        ShownStride, ShownStrides, ShownStripPicture, ShownTemperatures, ShownTheme,
        ShownThemeColour, ShownThemeForm, ShownThemeGroup, ShownTimelapse, ShownTimelapseHead,
        ShownTimelapseSetting, ShownToSetUp, ShownToken, ShownTone, ShownTrace, ShownTransferRow,
        ShownTransfers, ShownUnit, ShownUnitChoice, ShownUpdateRun, ShownUpdates, ShownUpdatesHead,
        ShownUser, ShownUserForm, ShownUsers, ShownViewerBlank, ShownViewerChoice,
        ShownViewerOffer, ShownViewerPage, ShownViewerPicture, ShownViewerStep, StrideKind,
        cloudflare_sign_in_words, kept_sign_in_words, pages, size_in_words,
    },
    zone::ZoneChange,
};

uniffi::setup_scaffolding!();
