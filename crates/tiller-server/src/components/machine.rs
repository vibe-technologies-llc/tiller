mod after_print;
mod from_macros;

use serde::Deserialize;
use tiller_machine::{PowerAction, ServiceAction};
use tiller_protocol::{
    Call,
    calls::machine::{
        CanNodes, GetProcStats, GetSudoInfo, GetSystemInfo, ListSerialDevices, ListUsbDevices,
        ListVideoDevices, ProcStats, QueryCanNodes, RebootMachine, RestartService, SerialDevices,
        ShutDownMachine, StartService, StopService, SudoInfo, SystemInfoReply, UsbDevices,
        VideoDevices,
    },
};

pub use self::from_macros::run;
use crate::{
    ApiError, App, Context, Registry, RegistryError, Route, host::find_klippers_unit,
    params::NoParams,
};

const DONE: &str = "ok";

#[derive(Deserialize)]
struct WantedService {
    service: String,
}

#[derive(Deserialize)]
struct SudoQuestion {
    #[serde(default)]
    check_access: bool,
}

#[derive(Deserialize)]
struct CanQuestion {
    interface: Option<String>,
}

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let get = |path| Some(Route::get(path));

    registry.add(
        GetSystemInfo::METHOD,
        get("/machine/system_info"),
        system_info,
    )?;
    registry.add(GetProcStats::METHOD, get("/machine/proc_stats"), proc_stats)?;
    registry.add(GetSudoInfo::METHOD, get("/machine/sudo/info"), sudo_info)?;
    registry.add(
        ListUsbDevices::METHOD,
        get("/machine/peripherals/usb"),
        usb_devices,
    )?;
    registry.add(
        ListSerialDevices::METHOD,
        get("/machine/peripherals/serial"),
        serial_devices,
    )?;
    registry.add(
        ListVideoDevices::METHOD,
        get("/machine/peripherals/video"),
        video_devices,
    )?;
    registry.add(
        QueryCanNodes::METHOD,
        get("/machine/peripherals/canbus"),
        can_nodes,
    )?;

    for (method, path, action) in [
        (
            StartService::METHOD,
            "/machine/services/start",
            ServiceAction::Start,
        ),
        (
            StopService::METHOD,
            "/machine/services/stop",
            ServiceAction::Stop,
        ),
        (
            RestartService::METHOD,
            "/machine/services/restart",
            ServiceAction::Restart,
        ),
    ] {
        registry.add(
            method,
            Some(Route::post(path)),
            move |context, wanted: WantedService| act(context, action, wanted),
        )?;
    }

    for (method, path, action) in [
        (
            ShutDownMachine::METHOD,
            "/machine/shutdown",
            PowerAction::ShutDown,
        ),
        (
            RebootMachine::METHOD,
            "/machine/reboot",
            PowerAction::Reboot,
        ),
    ] {
        registry.add(
            method,
            Some(Route::post(path)),
            move |context, _params: NoParams| power(context, action),
        )?;
    }

    Ok(())
}

async fn system_info(context: Context, _params: NoParams) -> Result<SystemInfoReply, ApiError> {
    find_klippers_unit(&context.app).await?;

    Ok(SystemInfoReply {
        system_info: context.app.host().machine().system_info().await?,
    })
}

async fn proc_stats(context: Context, _params: NoParams) -> Result<ProcStats, ApiError> {
    let host = context.app.host();
    let connections = context.app.connections().count();

    Ok(host.machine().proc_stats(host.now(), connections).await?)
}

async fn sudo_info(context: Context, question: SudoQuestion) -> Result<SudoInfo, ApiError> {
    let machine = context.app.host().machine();

    Ok(machine.sudo_info(question.check_access).await?)
}

async fn usb_devices(context: Context, _params: NoParams) -> Result<UsbDevices, ApiError> {
    Ok(UsbDevices {
        usb_devices: context.app.host().machine().usb_devices().await?,
    })
}

async fn serial_devices(context: Context, _params: NoParams) -> Result<SerialDevices, ApiError> {
    Ok(SerialDevices {
        serial_devices: context.app.host().machine().serial_devices().await?,
    })
}

async fn video_devices(context: Context, _params: NoParams) -> Result<VideoDevices, ApiError> {
    Ok(VideoDevices {
        v4l2_devices: context.app.host().machine().video_devices().await?,
        libcamera_devices: Vec::new(),
    })
}

async fn can_nodes(context: Context, question: CanQuestion) -> Result<CanNodes, ApiError> {
    context.app.print().refuse_if_on()?;

    let machine = context.app.host().machine();

    Ok(CanNodes {
        can_uuids: machine.can_nodes(question.interface).await?,
    })
}

async fn act(
    context: Context,
    action: ServiceAction,
    wanted: WantedService,
) -> Result<&'static str, ApiError> {
    find_klippers_unit(&context.app).await?;

    let machine = context.app.host().machine();
    let service = machine.service(&wanted.service).await?;

    if machine.runs_klipper(&service) {
        context.app.print().refuse_if_on()?;
    }

    tracing::info!(%action, service = service.name, "a client acts on a service");
    machine.act(action, &service).await?;

    Ok(DONE)
}

async fn power(context: Context, action: PowerAction) -> Result<&'static str, ApiError> {
    tracing::info!(%action, "a client asks for it");
    switch_power(&context.app, action).await?;

    Ok(DONE)
}

async fn switch_power(app: &App, action: PowerAction) -> Result<(), ApiError> {
    let machine = app.host().machine();

    machine.refuse_inside_a_container(action).await?;
    app.print().refuse_if_on()?;

    Ok(machine.power(action).await?)
}
