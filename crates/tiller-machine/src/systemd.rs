use std::{collections::HashMap, convert::Infallible, time::Duration};

use futures_util::StreamExt as _;
use tiller_protocol::calls::machine::ServiceState;
use tokio::sync::Mutex;
use zbus::{
    Connection, DBusError as _, MatchRule, Message, MessageStream, OwnedObjectPath, OwnedVariant,
    connection::Builder, fdo, message::Type, proxy, proxy::CacheProperties,
};

use crate::{
    AllowedServices, Answer, Deed, MachineError, PowerAction, Service, ServiceAction,
    ServiceManager, Unit,
    services::{KLIPPER_PATTERN, SUFFIX},
};

const LONGEST_ANSWER: Duration = Duration::from_secs(20);
const UNITS: &str = "/org/freedesktop/systemd1/unit";
const UNIT: &str = "org.freedesktop.systemd1.Unit";
const LOADED: &str = "loaded";
const REPLACE_THE_QUEUED_JOB: &str = "replace";
const WITHOUT_ASKING_A_PERSON: bool = false;

type ListedUnit = (
    String,
    String,
    String,
    String,
    String,
    String,
    OwnedObjectPath,
    u32,
    String,
    OwnedObjectPath,
);

#[proxy(
    interface = "org.freedesktop.systemd1.Manager",
    default_service = "org.freedesktop.systemd1",
    default_path = "/org/freedesktop/systemd1"
)]
trait Manager {
    fn subscribe(&self) -> zbus::Result<()>;

    fn list_units_by_names(&self, names: &[String]) -> zbus::Result<Vec<ListedUnit>>;

    fn list_units_by_patterns(
        &self,
        states: &[&str],
        patterns: &[&str],
    ) -> zbus::Result<Vec<ListedUnit>>;

    fn load_unit(&self, name: &str) -> zbus::Result<OwnedObjectPath>;

    fn start_unit(&self, name: &str, mode: &str) -> zbus::Result<OwnedObjectPath>;

    fn stop_unit(&self, name: &str, mode: &str) -> zbus::Result<OwnedObjectPath>;

    fn restart_unit(&self, name: &str, mode: &str) -> zbus::Result<OwnedObjectPath>;

    #[zbus(property(emits_changed_signal = "false"))]
    fn virtualization(&self) -> zbus::Result<String>;
}

#[proxy(
    interface = "org.freedesktop.systemd1.Unit",
    default_service = "org.freedesktop.systemd1"
)]
trait LoadedUnit {
    #[zbus(property(emits_changed_signal = "false"), name = "InvocationID")]
    fn invocation_id(&self) -> zbus::Result<Vec<u8>>;
}

#[proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
trait Login {
    fn power_off(&self, interactive: bool) -> zbus::Result<()>;

    fn reboot(&self, interactive: bool) -> zbus::Result<()>;

    fn can_power_off(&self) -> zbus::Result<String>;

    fn can_reboot(&self) -> zbus::Result<String>;
}

#[derive(Default)]
pub struct Systemd {
    bus: Mutex<Option<Connection>>,
}

impl Systemd {
    #[cfg(test)]
    fn over(connection: Connection) -> Self {
        Self {
            bus: Mutex::new(Some(connection)),
        }
    }

    async fn bus(&self) -> Result<Connection, MachineError> {
        let mut bus = self.bus.lock().await;

        if let Some(open) = bus.as_ref().filter(|open| !open.is_closed()) {
            return Ok(open.clone());
        }

        let opened = Builder::system()
            .method_timeout(LONGEST_ANSWER)
            .build()
            .await
            .map_err(MachineError::Unreachable)?;

        Ok(bus.insert(opened).clone())
    }

    async fn manager(&self) -> Result<ManagerProxy<'static>, MachineError> {
        ManagerProxy::new(&self.bus().await?)
            .await
            .map_err(MachineError::Unreachable)
    }

    async fn login(&self) -> Result<LoginProxy<'static>, MachineError> {
        LoginProxy::new(&self.bus().await?)
            .await
            .map_err(MachineError::Unreachable)
    }
}

impl ServiceManager for Systemd {
    fn loaded<'a>(&'a self, allowed: &'a AllowedServices) -> Answer<'a, Vec<Unit>> {
        Box::pin(async {
            let manager = self.manager().await?;

            let named = manager
                .list_units_by_names(&allowed.known_units())
                .await
                .map_err(MachineError::Unreachable)?;
            let instances = manager
                .list_units_by_patterns(&[LOADED], &[KLIPPER_PATTERN])
                .await
                .map_err(MachineError::Unreachable)?;

            let mut units = named
                .into_iter()
                .chain(instances)
                .filter_map(|listed| loaded_and_allowed(listed, allowed))
                .collect::<Vec<_>>();

            units.sort_by(|a, b| a.name.cmp(&b.name));
            units.dedup_by(|a, b| a.name == b.name);

            Ok(units)
        })
    }

    fn follow<'a>(
        &'a self,
        allowed: &'a AllowedServices,
        tell: &'a (dyn Fn(Unit) + Send + Sync),
    ) -> Answer<'a, Infallible> {
        Box::pin(async {
            let manager = self.manager().await?;

            manager
                .subscribe()
                .await
                .map_err(MachineError::Unreachable)?;

            let mut changes = MessageStream::for_match_rule(
                changes_of_units()?,
                manager.inner().connection(),
                None,
            )
            .await
            .map_err(MachineError::Unreachable)?;
            let mut known = HashMap::new();

            for unit in self.loaded(allowed).await? {
                known.insert(unit.name.clone(), unit.state.clone());
                tell(unit);
            }

            while let Some(change) = changes.next().await {
                let change = change.map_err(MachineError::Unreachable)?;

                let Some(name) =
                    unit_changed_in(&change).filter(|name| allowed.kind_of(name).is_some())
                else {
                    continue;
                };

                let state = known.entry(name.clone()).or_default();

                if apply(&change, state) {
                    tell(Unit {
                        name,
                        state: state.clone(),
                    });
                }
            }

            Err(MachineError::NoServiceManager)
        })
    }

    fn last_run<'a>(&'a self, service: &'a Service) -> Answer<'a, String> {
        Box::pin(async move {
            let manager = self.manager().await?;

            let run = async {
                let path = manager
                    .load_unit(&format!("{}{SUFFIX}", service.name))
                    .await?;

                LoadedUnitProxy::builder(manager.inner().connection())
                    .path(path)
                    .cache_properties(CacheProperties::No)
                    .build()
                    .await?
                    .invocation_id()
                    .await
            };

            run.await
                .map(|id| hexadecimal(&id))
                .map_err(MachineError::Unreachable)
        })
    }

    fn act<'a>(&'a self, action: ServiceAction, service: &'a Service) -> Answer<'a, ()> {
        Box::pin(async move {
            let manager = self.manager().await?;
            let unit = format!("{}{SUFFIX}", service.name);

            let job = match action {
                ServiceAction::Start => manager.start_unit(&unit, REPLACE_THE_QUEUED_JOB).await,
                ServiceAction::Stop => manager.stop_unit(&unit, REPLACE_THE_QUEUED_JOB).await,
                ServiceAction::Restart => manager.restart_unit(&unit, REPLACE_THE_QUEUED_JOB).await,
            };

            job.map(drop)
                .map_err(|error| refusal(Deed::Service(action, service.clone()), error))
        })
    }

    fn power(&self, action: PowerAction) -> Answer<'_, ()> {
        Box::pin(async move {
            let login = self.login().await?;

            let done = match action {
                PowerAction::ShutDown => login.power_off(WITHOUT_ASKING_A_PERSON).await,
                PowerAction::Reboot => login.reboot(WITHOUT_ASKING_A_PERSON).await,
            };

            done.map_err(|error| refusal(Deed::Power(action), error))
        })
    }

    fn may_power(&self) -> Answer<'_, bool> {
        Box::pin(async {
            let login = self.login().await?;

            let power_off = login.can_power_off().await;
            let reboot = login.can_reboot().await;

            Ok([power_off, reboot]
                .iter()
                .all(|answer| answer.as_deref() == Ok("yes")))
        })
    }

    fn virtualization(&self) -> Answer<'_, String> {
        Box::pin(async {
            self.manager()
                .await?
                .virtualization()
                .await
                .map_err(MachineError::Unreachable)
        })
    }
}

fn hexadecimal(id: &[u8]) -> String {
    if id.iter().all(|byte| *byte == 0) {
        return String::new();
    }

    id.iter()
        .flat_map(|byte| [byte >> 4, byte & 0x0f])
        .filter_map(|digit| char::from_digit(digit.into(), 16))
        .collect()
}

fn loaded_and_allowed(listed: ListedUnit, allowed: &AllowedServices) -> Option<Unit> {
    let (unit, _, load_state, active_state, sub_state, ..) = listed;
    let name = unit.strip_suffix(SUFFIX)?;

    if load_state != LOADED || allowed.kind_of(name).is_none() {
        return None;
    }

    Some(Unit {
        name: name.to_owned(),
        state: ServiceState {
            active_state,
            sub_state,
        },
    })
}

fn changes_of_units() -> Result<MatchRule<'static>, MachineError> {
    MatchRule::builder()
        .msg_type(Type::Signal)
        .sender("org.freedesktop.systemd1")
        .interface("org.freedesktop.DBus.Properties")
        .member("PropertiesChanged")
        .path_namespace(UNITS)
        .arg(0, UNIT)
        .build()
        .map_err(MachineError::Unreachable)
}

fn unit_changed_in(change: &Message) -> Option<String> {
    let header = change.header();
    let label = header.path()?.as_str().strip_prefix(UNITS)?;

    Some(
        unescaped(label.strip_prefix('/')?)?
            .strip_suffix(SUFFIX)?
            .to_owned(),
    )
}

fn unescaped(label: &str) -> Option<String> {
    let mut bytes = label.bytes();
    let mut name = Vec::with_capacity(label.len());

    while let Some(byte) = bytes.next() {
        if byte == b'_' {
            let digits = [bytes.next()?, bytes.next()?];

            name.push(u8::from_str_radix(str::from_utf8(&digits).ok()?, 16).ok()?);
        } else {
            name.push(byte);
        }
    }

    String::from_utf8(name).ok()
}

fn apply(change: &Message, state: &mut ServiceState) -> bool {
    let body = change.body();

    let Ok((_, changed, _)) =
        body.deserialize::<(String, HashMap<String, OwnedVariant>, Vec<String>)>()
    else {
        return false;
    };

    let told = |property: &str| String::try_from(changed.get(property)?.clone()).ok();
    let now = ServiceState {
        active_state: told("ActiveState").unwrap_or_else(|| state.active_state.clone()),
        sub_state: told("SubState").unwrap_or_else(|| state.sub_state.clone()),
    };
    let has_changed = now != *state;

    *state = now;

    has_changed
}

fn refusal(deed: Deed, error: zbus::Error) -> MachineError {
    let reason = match &error {
        zbus::Error::MethodError(name, reason, _) => {
            reason.clone().unwrap_or_else(|| name.to_string())
        }

        zbus::Error::FDO(told) => match &**told {
            fdo::Error::AccessDenied(_) | fdo::Error::InteractiveAuthorizationRequired(_) => {
                return MachineError::NotPermitted { deed };
            }

            told => told
                .description()
                .map_or_else(|| told.name().to_string(), str::to_owned),
        },

        zbus::Error::InputOutput(cause) if cause.kind() == std::io::ErrorKind::TimedOut => {
            return MachineError::TookTooLong;
        }

        _ => return MachineError::Unreachable(error),
    };

    MachineError::Refused { deed, reason }
}

#[cfg(test)]
mod tests;
