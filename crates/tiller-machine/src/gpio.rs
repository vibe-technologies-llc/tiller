use std::sync::Arc;

use tokio::task::spawn_blocking;

use crate::{Kernel, MachineError, kernel::OutputLine, tree::Tree};

#[derive(Clone)]
pub struct GpioLine {
    name: String,
    line: Arc<dyn OutputLine>,
    is_inverted: bool,
}

impl GpioLine {
    pub(crate) fn open(
        tree: &Tree,
        kernel: &dyn Kernel,
        chip: &str,
        line: u32,
        is_inverted: bool,
    ) -> Result<Self, MachineError> {
        let name = format!("{chip}/gpio{line}");
        let is_high_while_off = is_inverted;

        kernel
            .output_line(&tree.path(format!("dev/{chip}")), line, is_high_while_off)
            .map(|line| Self {
                name: name.clone(),
                line,
                is_inverted,
            })
            .map_err(|source| MachineError::Gpio { pin: name, source })
    }

    pub async fn is_on(&self) -> Result<bool, MachineError> {
        let is_inverted = self.is_inverted;

        self.work(move |line| line.is_high().map(|is_high| is_high != is_inverted))
            .await
    }

    pub async fn switch(&self, is_on: bool) -> Result<(), MachineError> {
        let is_high = is_on != self.is_inverted;

        self.work(move |line| line.drive(is_high)).await
    }

    async fn work<T: Send + 'static>(
        &self,
        work: impl FnOnce(&dyn OutputLine) -> std::io::Result<T> + Send + 'static,
    ) -> Result<T, MachineError> {
        let line = Arc::clone(&self.line);

        spawn_blocking(move || work(&*line))
            .await
            .map_err(|_| MachineError::BrokenOff)?
            .map_err(|source| MachineError::Gpio {
                pin: self.name.clone(),
                source,
            })
    }
}
