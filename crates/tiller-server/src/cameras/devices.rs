use std::collections::BTreeMap;

use tiller_camera::{Answer, Device, Finder};
use tiller_machine::{CaptureDevice, Machine};
use tiller_protocol::calls::cameras::DeviceName;

pub struct PluggedIn(pub Machine);

impl PluggedIn {
    pub async fn all(&self) -> Vec<CaptureDevice> {
        self.0
            .capture_devices()
            .await
            .inspect_err(|error| tracing::warn!(%error, "the cameras were not looked for"))
            .unwrap_or_default()
    }

    pub async fn called(&self, name: &DeviceName) -> Option<CaptureDevice> {
        self.all()
            .await
            .into_iter()
            .find(|device| device.is_called(name.as_str()))
    }
}

impl Finder for PluggedIn {
    fn find<'a>(&'a self, name: &'a DeviceName) -> Answer<'a, Option<Device>> {
        Box::pin(async {
            self.called(name).await.map(|device| Device {
                path: device.path.into(),
                formats: device.formats,
            })
        })
    }

    fn adjust<'a>(
        &'a self,
        name: &'a DeviceName,
        controls: BTreeMap<String, i32>,
        to_default: Vec<String>,
    ) -> Answer<'a, ()> {
        Box::pin(async {
            if controls.is_empty() && to_default.is_empty() {
                return;
            }

            if let Some(device) = self.called(name).await
                && let Err(error) = self
                    .0
                    .set_camera_controls(&device, controls, to_default)
                    .await
            {
                tracing::warn!(%error, "a camera was not adjusted");
            }
        })
    }
}
