use std::{collections::BTreeMap, path::PathBuf, pin::Pin};

use tiller_protocol::calls::cameras::{CameraFormat, DeviceName};

pub type Answer<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub path: PathBuf,
    pub formats: Vec<CameraFormat>,
}

pub trait Finder: Send + Sync {
    fn find<'a>(&'a self, name: &'a DeviceName) -> Answer<'a, Option<Device>>;

    fn adjust<'a>(
        &'a self,
        name: &'a DeviceName,
        controls: BTreeMap<String, i32>,
        to_default: Vec<String>,
    ) -> Answer<'a, ()>;
}
