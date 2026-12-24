mod after_print;
mod from_macros;
mod put_off;

use futures_util::future::join;
use serde::Deserialize;
use tiller_machine::{MachineError, PowerAction, RunningKlipper, Service, ServiceAction};
use tiller_protocol::{
    Call,
    calls::{
        machine::{
            CanNodes, GetProcStats, GetSudoInfo, GetSystemInfo, ListSerialDevices, ListUsbDevices,
            ListVideoDevices, ProcStats, QueryCanNodes, RebootMachine, RestartService,
            SerialDevices, ShutDownMachine, StartService, StopService, SudoInfo, SystemInfoReply,
            UsbDevices, VideoDevices,
        },
        power::{CallOffPower, GetWaitingPower, WaitingPower},
        printer::Acknowledged,
    },
};

pub use self::{from_macros::run, put_off::PutOff};
use super::server::stopped_klipper::somebody_else_decided;
use crate::{
    ApiError, App, Context, Registry, RegistryError, Route,
    host::find_klippers_unit,
    params::NoParams,
    print::{klippers_beside_ours, refuse_if_one_prints},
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

    registry.add(
        GetWaitingPower::METHOD,
        get("/tiller/power/waiting"),
        waiting_power,
    )?;
    registry.add(
        CallOffPower::METHOD,
        Some(Route::post("/tiller/power/call_off")),
        call_off_power,
    )?;

    Ok(())
}

async fn waiting_power(context: Context, _params: NoParams) -> Result<WaitingPower, ApiError> {
    Ok(context.app.put_off().told())
}

async fn call_off_power(context: Context, _params: NoParams) -> Result<Acknowledged, ApiError> {
    let app = &context.app;
    let deeds = app.put_off().call_off(app);

    if deeds.is_empty() {
        return Err(ApiError::NoPowerWaits);
    }

    for deed in deeds {
        tracing::info!(%deed, "a client calls off what a macro asked for");
        app.tell_console(format!(
            "// A macro asked to {deed}. Somebody called that off."
        ));
    }

    Ok(Acknowledged::Ok)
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
    let app = &context.app;
    let turn = app.host().machine().turn_on_the_can_bus().await;

    find_klippers_unit(app).await?;

    let others = klippers_beside_ours(app).await?;

    refuse_if_ours_or_one_prints(app, &others).await?;

    Ok(CanNodes {
        can_uuids: turn.nodes(question.interface).await?,
    })
}

async fn act(
    context: Context,
    action: ServiceAction,
    wanted: WantedService,
) -> Result<&'static str, ApiError> {
    act_on_service(&context.app, action, &wanted.service).await?;

    Ok(DONE)
}

pub(crate) async fn act_on_service(
    app: &App,
    action: ServiceAction,
    name: &str,
) -> Result<(), ApiError> {
    find_klippers_unit(app).await?;

    let machine = app.host().machine();
    let service = machine.service(name).await?;

    if !machine.runs_klipper(&service) {
        return act_on(app, action, &service).await;
    }

    let _turn = machine.turn_on_klippers_service().await;

    act_on(app, action, &service).await?;
    somebody_else_decided(app, &service).await;

    Ok(())
}

pub(crate) async fn refuse_to_act_on_service(app: &App, name: &str) -> Result<(), ApiError> {
    match find(app, name).await {
        Ok(service) => refuse_to_act_on(app, &service).await,
        Err(_nothing_to_act_on) => Ok(()),
    }
}

pub(crate) async fn runs_klipper(app: &App, name: &str) -> bool {
    find(app, name)
        .await
        .is_ok_and(|service| app.host().machine().runs_klipper(&service))
}

async fn find(app: &App, name: &str) -> Result<Service, MachineError> {
    find_klippers_unit(app).await?;

    app.host().machine().service(name).await
}

async fn act_on(app: &App, action: ServiceAction, service: &Service) -> Result<(), ApiError> {
    refuse_to_act_on(app, service).await?;

    tracing::info!(%action, service = service.name, "a client acts on a service");

    Ok(app.host().machine().act(action, service).await?)
}

pub(crate) async fn refuse_to_act_on(app: &App, service: &Service) -> Result<(), ApiError> {
    let mut others = klippers_beside_ours(app).await?;

    others.retain(|klipper| service.serves_every_klipper() || klipper.unit == service.name);

    if app.host().machine().runs_klipper(service) {
        refuse_if_ours_or_one_prints(app, &others).await
    } else {
        refuse_if_one_prints(app, &others).await
    }
}

async fn power(context: Context, action: PowerAction) -> Result<&'static str, ApiError> {
    tracing::info!(%action, "a client asks for it");
    switch_power(&context.app, action).await?;

    Ok(DONE)
}

async fn switch_power(app: &App, action: PowerAction) -> Result<(), ApiError> {
    let machine = app.host().machine();

    machine.refuse_inside_a_container(action).await?;
    find_klippers_unit(app).await?;

    let others = klippers_beside_ours(app).await?;

    app.updates().refuse_while_something_changes()?;
    refuse_if_ours_or_one_prints(app, &others).await?;

    Ok(machine.power(action).await?)
}

async fn refuse_if_ours_or_one_prints(
    app: &App,
    others: &[RunningKlipper],
) -> Result<(), ApiError> {
    let (ours, theirs) = join(
        app.print().refuse_if_on(),
        refuse_if_one_prints(app, others),
    )
    .await;

    ours.and(theirs)
}
