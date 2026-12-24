mod can;
mod gpio;
mod netlink;
mod v4l2;

use std::{collections::BTreeMap, io, net::IpAddr, path::Path, sync::Arc, time::Duration};

use rustix::{
    process::getuid,
    system::uname,
    time::{ClockId, clock_gettime},
};
use tiller_protocol::calls::{
    cameras::{CameraFormat, DeviceControl},
    machine::{CanNode, V4l2Mode},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Address {
    pub interface: u32,
    pub ip: IpAddr,
    pub is_link_local: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Camera {
    pub name: String,
    pub driver: String,
    pub bus: String,
    pub version: String,
    pub capabilities: u32,
    pub modes: Vec<V4l2Mode>,
    pub formats: Vec<CameraFormat>,
}

pub trait OutputLine: Send + Sync {
    fn is_high(&self) -> io::Result<bool>;

    fn drive(&self, is_high: bool) -> io::Result<()>;
}

pub trait Kernel: Send + Sync {
    fn architecture(&self) -> String {
        String::new()
    }

    fn user(&self) -> u32 {
        0
    }

    fn time_on_processors(&self) -> Duration {
        Duration::ZERO
    }

    fn addresses(&self) -> Vec<Address> {
        Vec::new()
    }

    fn can_bitrates(&self) -> BTreeMap<u32, u32> {
        BTreeMap::new()
    }

    fn camera(&self, _device: &Path) -> Option<Camera> {
        None
    }

    fn camera_controls(&self, _device: &Path) -> Vec<DeviceControl> {
        Vec::new()
    }

    fn set_camera_control(&self, _device: &Path, _key: &str, _value: i32) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    fn unassigned_can_nodes(&self, _interface: u32) -> io::Result<Vec<CanNode>> {
        Ok(Vec::new())
    }

    fn output_line(
        &self,
        _chip: &Path,
        _line: u32,
        _is_high_at_first: bool,
    ) -> io::Result<Arc<dyn OutputLine>> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

pub struct NoKernel;

impl Kernel for NoKernel {}

pub struct RunningKernel;

impl Kernel for RunningKernel {
    fn architecture(&self) -> String {
        uname().machine().to_string_lossy().into_owned()
    }

    fn user(&self) -> u32 {
        getuid().as_raw()
    }

    fn time_on_processors(&self) -> Duration {
        Duration::try_from(clock_gettime(ClockId::ProcessCPUTime)).unwrap_or_default()
    }

    fn addresses(&self) -> Vec<Address> {
        or_nothing("the network's addresses", netlink::addresses())
    }

    fn can_bitrates(&self) -> BTreeMap<u32, u32> {
        or_nothing("the bitrates of CAN interfaces", netlink::can_bitrates())
    }

    fn camera(&self, device: &Path) -> Option<Camera> {
        v4l2::camera(device).ok()
    }

    fn camera_controls(&self, device: &Path) -> Vec<DeviceControl> {
        or_nothing("the controls of a camera", v4l2::controls(device))
    }

    fn set_camera_control(&self, device: &Path, key: &str, value: i32) -> io::Result<()> {
        v4l2::set_control(device, key, value)
    }

    fn unassigned_can_nodes(&self, interface: u32) -> io::Result<Vec<CanNode>> {
        can::unassigned_nodes(interface)
    }

    fn output_line(
        &self,
        chip: &Path,
        line: u32,
        is_high_at_first: bool,
    ) -> io::Result<Arc<dyn OutputLine>> {
        gpio::output_line(chip, line, is_high_at_first)
    }
}

fn or_nothing<T: Default>(what: &'static str, read: io::Result<T>) -> T {
    read.unwrap_or_else(|error| {
        tracing::debug!(%error, what, "could not be read");

        T::default()
    })
}
