use parking_lot::Mutex;
use tiller_config::GpioPin;
use tiller_machine::{GpioLine, Machine};

use super::{DeviceTrouble, Switch, Switched};

pub struct Pin {
    machine: Machine,
    named: GpioPin,
    line: Mutex<Option<GpioLine>>,
}

impl Pin {
    pub fn new(machine: Machine, pin: GpioPin) -> Self {
        Self {
            machine,
            named: pin,
            line: Mutex::default(),
        }
    }

    pub async fn look(&self) -> Result<Switch, DeviceTrouble> {
        Ok(Switch::from_truth(self.line().await?.is_on().await?))
    }

    pub async fn switch(&self, to: Switch) -> Result<Switched, DeviceTrouble> {
        self.line().await?.switch(to == Switch::On).await?;

        Ok(Switched::Now)
    }

    async fn line(&self) -> Result<GpioLine, DeviceTrouble> {
        let opened = self.line.lock().clone();

        if let Some(line) = opened {
            return Ok(line);
        }

        let GpioPin {
            chip,
            line,
            is_inverted,
        } = self.named.clone();

        let line = self.machine.output_line(chip, line, is_inverted).await?;

        *self.line.lock() = Some(line.clone());

        Ok(line)
    }
}
