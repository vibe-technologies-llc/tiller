use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Call;

macro_rules! commands {
    ($($name:ident: $method:literal,)*) => {
        $(
            #[derive(Clone, Copy, Debug, Default, Serialize)]
            pub struct $name {}

            impl Call for $name {
                const METHOD: &'static str = $method;

                type Reply = String;
            }
        )*
    };
}

macro_rules! service_commands {
    ($($name:ident: $method:literal,)*) => {
        $(
            #[derive(Clone, Debug, Serialize)]
            pub struct $name {
                pub service: String,
            }

            impl Call for $name {
                const METHOD: &'static str = $method;

                type Reply = String;
            }
        )*
    };
}

commands! {
    ShutDownMachine: "machine.shutdown",
    RebootMachine: "machine.reboot",
}

service_commands! {
    StartService: "machine.services.start",
    StopService: "machine.services.stop",
    RestartService: "machine.services.restart",
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct GetSystemInfo {}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct SystemInfoReply {
    pub system_info: SystemInfo,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct SystemInfo {
    pub provider: String,
    pub cpu_info: CpuInfo,
    pub sd_info: SdCard,
    pub distribution: Distribution,
    pub virtualization: Virtualization,
    pub network: BTreeMap<String, NetworkInterface>,
    pub canbus: BTreeMap<String, CanInterface>,
    pub available_services: Vec<String>,
    pub service_state: ServiceStates,
    pub instance_ids: InstanceIds,
}

impl Call for GetSystemInfo {
    const METHOD: &'static str = "machine.system_info";

    type Reply = SystemInfoReply;
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct CpuInfo {
    pub cpu_count: Option<usize>,
    pub bits: String,
    pub processor: String,
    pub cpu_desc: String,
    pub serial_number: String,
    pub hardware_desc: String,
    pub model: String,
    pub total_memory: Option<u64>,
    pub memory_units: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct SdCard {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manufacturer_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oem_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product_revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serial_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manufacturer_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capacity: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_bytes: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Distribution {
    pub name: String,
    pub id: String,
    pub version: String,
    pub version_parts: VersionParts,
    pub like: String,
    pub codename: String,
    pub release_info: BTreeMap<String, String>,
    pub kernel_version: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct VersionParts {
    pub major: String,
    pub minor: String,
    pub build_number: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Virtualization {
    pub virt_type: String,
    pub virt_identifier: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct NetworkInterface {
    pub mac_address: String,
    pub ip_addresses: Vec<IpAddress>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct IpAddress {
    pub family: IpFamily,
    pub address: String,
    pub is_link_local: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IpFamily {
    Ipv4,
    Ipv6,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct CanInterface {
    pub tx_queue_len: i64,
    pub bitrate: i64,
    pub driver: String,
}

pub type ServiceStates = BTreeMap<String, ServiceState>;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct ServiceState {
    pub active_state: String,
    pub sub_state: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct InstanceIds {
    pub moonraker: String,
    pub klipper: String,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct GetProcStats {}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct ProcStats {
    pub moonraker_stats: Vec<ProcessSample>,
    pub throttled_state: Option<Throttled>,
    pub cpu_temp: Option<f64>,
    pub network: BTreeMap<String, InterfaceUsage>,
    pub system_cpu_usage: BTreeMap<String, f64>,
    pub system_memory: MemoryUsage,
    pub system_uptime: f64,
    pub websocket_connections: usize,
}

impl Call for GetProcStats {
    const METHOD: &'static str = "machine.proc_stats";

    type Reply = ProcStats;
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct ProcStatUpdate {
    pub moonraker_stats: ProcessSample,
    pub cpu_temp: Option<f64>,
    pub network: BTreeMap<String, InterfaceUsage>,
    pub system_cpu_usage: BTreeMap<String, f64>,
    pub system_memory: MemoryUsage,
    pub websocket_connections: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct ProcessSample {
    pub time: f64,
    pub cpu_usage: f64,
    pub memory: Option<u64>,
    pub mem_units: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Throttled {
    pub bits: u32,
    pub flags: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct InterfaceUsage {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_packets: u64,
    pub tx_packets: u64,
    pub rx_errs: u64,
    pub tx_errs: u64,
    pub rx_drop: u64,
    pub tx_drop: u64,
    pub bandwidth: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct MemoryUsage {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub available: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct GetSudoInfo {
    pub check_access: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct SudoInfo {
    pub sudo_access: Option<bool>,
    pub linux_user: String,
    pub sudo_requested: bool,
    pub request_messages: Vec<String>,
}

impl Call for GetSudoInfo {
    const METHOD: &'static str = "machine.sudo.info";

    type Reply = SudoInfo;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ListUsbDevices {}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct UsbDevices {
    pub usb_devices: Vec<UsbDevice>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct UsbDevice {
    pub device_num: u32,
    pub bus_num: u32,
    pub vendor_id: String,
    pub product_id: String,
    pub usb_location: String,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub serial: Option<String>,
    pub class: Option<String>,
    pub subclass: Option<String>,
    pub protocol: Option<String>,
    pub description: Option<String>,
}

impl Call for ListUsbDevices {
    const METHOD: &'static str = "machine.peripherals.usb";

    type Reply = UsbDevices;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ListSerialDevices {}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct SerialDevices {
    pub serial_devices: Vec<SerialDevice>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct SerialDevice {
    pub device_type: SerialKind,
    pub device_path: String,
    pub device_name: String,
    pub driver_name: String,
    pub path_by_hardware: Option<String>,
    pub path_by_id: Option<String>,
    pub usb_location: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SerialKind {
    HardwareUart,
    Usb,
    #[serde(other)]
    Unknown,
}

impl Call for ListSerialDevices {
    const METHOD: &'static str = "machine.peripherals.serial";

    type Reply = SerialDevices;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ListVideoDevices {}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct VideoDevices {
    pub v4l2_devices: Vec<V4l2Device>,
    pub libcamera_devices: Vec<LibcameraDevice>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct V4l2Device {
    pub device_name: String,
    pub device_path: String,
    pub camera_name: String,
    pub driver_name: String,
    pub alt_name: Option<String>,
    pub hardware_bus: String,
    pub capabilities: Vec<String>,
    pub version: String,
    pub path_by_hardware: Option<String>,
    pub path_by_id: Option<String>,
    pub usb_location: Option<String>,
    pub modes: Vec<V4l2Mode>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct V4l2Mode {
    pub format: String,
    pub description: String,
    pub flags: Vec<String>,
    pub resolutions: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct LibcameraDevice {
    pub libcamera_id: String,
    pub model: Option<String>,
    pub modes: Vec<LibcameraMode>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct LibcameraMode {
    pub format: String,
    pub resolutions: Vec<String>,
}

impl Call for ListVideoDevices {
    const METHOD: &'static str = "machine.peripherals.video";

    type Reply = VideoDevices;
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct QueryCanNodes {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interface: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct CanNodes {
    pub can_uuids: Vec<CanNode>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct CanNode {
    pub uuid: String,
    pub application: String,
}

impl Call for QueryCanNodes {
    const METHOD: &'static str = "machine.peripherals.canbus";

    type Reply = CanNodes;
}
