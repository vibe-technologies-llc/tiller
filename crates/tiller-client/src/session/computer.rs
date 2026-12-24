use serde_json::{Value, json};
use tiller_protocol::{
    Call, ErrorCode, RpcError,
    calls::{
        machine::{
            GetProcStats, GetSystemInfo, ListSerialDevices, ListUsbDevices, ListVideoDevices,
            ProcStatUpdate, QueryCanNodes, RebootMachine, RestartService, ShutDownMachine,
            StartService, StopService,
        },
        power::{ListPowerDevices, SwitchPowerDevice},
        printer::{Acknowledged, QueryEndstops},
        server::{GetServerInfo, RestartServer, RollLogsOver},
    },
};

use super::{
    Phase, Session, UNKNOWN_SHAPE,
    pending::{Pending, Step},
    reply_to,
};
use crate::{
    CallError, CallId, Computer, Depth, Files, Logs, MachineDeed, Parting, SessionError, Ticket,
    Topic, machine::ComputerReading, reply::Reply, ticket::issue,
};

const POWER: &str = "power";
const KLIPPERS_LOG: &str = "klipper";

impl Session {
    pub fn computer(&self) -> &Computer {
        &self.computer
    }

    pub fn version(&self) -> &str {
        &self.options.version
    }

    pub fn read_computer(&mut self) {
        self.change_the_computer(Computer::want);
        self.read_the_computer();

        if let Some(folder) = Logs::folder() {
            self.change_files(|files: &mut Files| files.look_again_into(&folder));
            self.look_into_folder(&folder, Depth::Here);
        }
    }

    pub fn read_computer_again(&mut self) {
        self.change_the_computer(Computer::try_again);
        self.read_the_computer();
        self.read_files_again();
    }

    pub fn look_at_the_computer_again(&mut self) {
        self.change_the_computer(Computer::look_again);
        self.read_the_computer();
    }

    pub fn look_for_devices_again(&mut self) {
        self.change_the_computer(Computer::look_for_devices_again);
        self.read_the_computer();
    }

    pub(super) fn work_on_the_machine(
        &mut self,
        deed: MachineDeed,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        let (sent, method) = match deed.clone() {
            MachineDeed::Reboot => (self.send(&RebootMachine {}), RebootMachine::METHOD),
            MachineDeed::ShutDown => (self.send(&ShutDownMachine {}), ShutDownMachine::METHOD),
            MachineDeed::RestartServer => (self.send(&RestartServer {}), RestartServer::METHOD),

            MachineDeed::StartService { name } => (
                self.send(&StartService { service: name }),
                StartService::METHOD,
            ),

            MachineDeed::StopService { name } => (
                self.send(&StopService { service: name }),
                StopService::METHOD,
            ),

            MachineDeed::RestartService { name } => (
                self.send(&RestartService { service: name }),
                RestartService::METHOD,
            ),

            MachineDeed::SwitchDevice { name, is_on } => {
                let switch = SwitchPowerDevice {
                    device: name,
                    action: MachineDeed::switch(is_on),
                };

                (self.send(&switch), SwitchPowerDevice::METHOD)
            }

            MachineDeed::RollKlippersLogOver => {
                let roll = RollLogsOver {
                    application: Some(KLIPPERS_LOG.to_owned()),
                };

                (self.send(&roll), RollLogsOver::METHOD)
            }

            MachineDeed::AskEndstops => (self.send(&QueryEndstops {}), QueryEndstops::METHOD),

            MachineDeed::LookForBoards { interface } => {
                let look = QueryCanNodes {
                    interface: Some(interface),
                };

                (self.send(&look), QueryCanNodes::METHOD)
            }
        };
        let number = sent.map_err(SessionError::Unwritable)?;

        let (ticket, caller) = issue(CallId(number), method);

        self.pending
            .insert(number, Pending::Machine { deed, caller });

        Ok(ticket)
    }

    pub(super) fn a_machine_deed_was_answered(
        &mut self,
        deed: &MachineDeed,
        answer: Result<Value, RpcError>,
    ) -> Result<Value, CallError> {
        let value = answer.map_err(CallError::Refused)?;

        match deed {
            MachineDeed::SwitchDevice { .. } => {
                let states = told::<SwitchPowerDevice>(value)?;

                self.change_the_computer(|computer| computer.power_was_switched(&states));
            }

            MachineDeed::RollKlippersLogOver => {
                let rolled = told::<RollLogsOver>(value)?;

                if let Some(words) = rolled.failed.get(KLIPPERS_LOG) {
                    return Err(refused(words));
                }

                self.look_at_the_logs_again();
            }

            MachineDeed::AskEndstops => {
                let states = told::<QueryEndstops>(value)?;
                let now = self.now;

                self.change_the_computer(|computer| computer.endstops_were_asked(now, states));
            }

            MachineDeed::LookForBoards { interface } => {
                let found = told::<QueryCanNodes>(value)?;

                self.change_the_computer(|computer| {
                    computer.boards_were_found(interface.clone(), found.can_uuids);
                });
            }

            MachineDeed::Reboot
            | MachineDeed::ShutDown
            | MachineDeed::RestartServer
            | MachineDeed::StartService { .. }
            | MachineDeed::StopService { .. }
            | MachineDeed::RestartService { .. } => self.says_farewell(deed),
        }

        Ok(json!("ok"))
    }

    pub(super) fn a_machine_deed_was_cut_short(
        &mut self,
        deed: &MachineDeed,
    ) -> Result<Value, CallError> {
        if deed.parting(&self.computer).is_none() {
            return Err(CallError::Lost);
        }

        self.says_farewell(deed);
        Ok(json!("ok"))
    }

    pub(super) fn heard_of_the_load(&mut self, stats: &ProcStatUpdate) {
        self.computer.heard_the_load(self.now, stats);
        self.the_load_changed();
    }

    pub(super) fn change_the_computer(&mut self, change: impl FnOnce(&mut Computer)) {
        let before = self.computer.revision();

        change(&mut self.computer);

        if self.computer.revision() != before {
            self.changes.note(Topic::Machine);
        }
    }

    pub(super) fn read_the_computer(&mut self) {
        if !self.computer.is_used() || !matches!(self.phase, Phase::Waiting | Phase::Live) {
            return;
        }

        let has_power = self.server.is_none() || self.has_component(POWER);

        while let Some(reading) = self.the_next_about_the_computer(has_power) {
            let step = Step::Computer(reading);

            match reading {
                ComputerReading::Server => self.ask(&GetServerInfo {}, step),
                ComputerReading::System => self.ask(&GetSystemInfo {}, step),
                ComputerReading::Load => self.ask(&GetProcStats {}, step),
                ComputerReading::Usb => self.ask(&ListUsbDevices {}, step),
                ComputerReading::Serial => self.ask(&ListSerialDevices {}, step),
                ComputerReading::Video => self.ask(&ListVideoDevices {}, step),
                ComputerReading::Power => self.ask(&ListPowerDevices {}, step),
            }
        }
    }

    pub(super) fn took_the_computer(
        &mut self,
        reading: ComputerReading,
        answer: Result<Value, RpcError>,
    ) {
        match reading {
            ComputerReading::Server => {
                if let Reply::Told(info) = reply_to::<GetServerInfo>(answer) {
                    self.took_the_warnings(info.warnings, info.failed_components);
                }
            }

            ComputerReading::System => {
                let system = reply_to::<GetSystemInfo>(answer).map(|reply| reply.system_info);

                self.change_the_computer(|computer| computer.took_the_system(system));
            }

            ComputerReading::Load => {
                if let Reply::Told(stats) = reply_to::<GetProcStats>(answer) {
                    let now = self.now;

                    self.change_the_computer(|computer| computer.took_the_load(now, stats));
                    self.the_load_changed();
                }
            }

            ComputerReading::Usb => {
                let devices = reply_to::<ListUsbDevices>(answer).map(|reply| reply.usb_devices);

                self.change_the_computer(|computer| computer.took_the_usb_devices(devices));
            }

            ComputerReading::Serial => {
                let devices =
                    reply_to::<ListSerialDevices>(answer).map(|reply| reply.serial_devices);

                self.change_the_computer(|computer| computer.took_the_serial_devices(devices));
            }

            ComputerReading::Video => {
                let devices = reply_to::<ListVideoDevices>(answer);

                self.change_the_computer(|computer| computer.took_the_video_devices(devices));
            }

            ComputerReading::Power => {
                let devices = reply_to::<ListPowerDevices>(answer).map(|reply| reply.devices);

                self.change_the_computer(|computer| computer.took_the_power_devices(devices));
            }
        }
    }

    fn the_next_about_the_computer(&mut self, has_power: bool) -> Option<ComputerReading> {
        let mut next = None;

        self.change_the_computer(|computer| next = computer.next_reading(has_power));
        next
    }

    fn the_load_changed(&mut self) {
        if self.computer.is_used() {
            self.changes.note(Topic::Load);
        }
    }

    fn took_the_warnings(&mut self, warnings: Vec<String>, failed_components: Vec<String>) {
        let Some(server) = &mut self.server else {
            return;
        };

        if server.warnings != warnings || server.failed_components != failed_components {
            server.warnings = warnings;
            server.failed_components = failed_components;
            self.changes.note(Topic::Machine);
        }
    }

    fn look_at_the_logs_again(&mut self) {
        if let Some(folder) = Logs::folder() {
            self.change_files(|files: &mut Files| files.look_again_into(&folder));
            self.read_the_files();
        }
    }

    fn says_farewell(&mut self, deed: &MachineDeed) {
        let parting: Option<Parting> = deed.parting(&self.computer);
        let now = self.now;

        if let Some(parting) = parting {
            self.change_the_computer(|computer| computer.says_farewell(parting, now));
        }
    }
}

fn told<C: Call>(value: Value) -> Result<C::Reply, CallError> {
    serde_json::from_value(value).map_err(|_| refused(UNKNOWN_SHAPE))
}

fn refused(words: &str) -> CallError {
    CallError::Refused(RpcError {
        code: ErrorCode::INTERNAL,
        message: words.to_owned(),
    })
}
