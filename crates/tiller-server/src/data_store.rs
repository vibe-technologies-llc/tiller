mod console;
mod temperatures;

use parking_lot::Mutex;
use tiller_config::DataStoreSection;

pub use self::{console::Console, temperatures::Temperatures};

#[derive(Debug)]
pub struct DataStore {
    pub temperatures: Mutex<Temperatures>,
    pub console: Mutex<Console>,
}

impl DataStore {
    pub fn new(section: &DataStoreSection, longest_line: usize) -> Self {
        Self {
            temperatures: Mutex::new(Temperatures::new(section.temperature_store_size.get())),
            console: Mutex::new(Console::new(section.gcode_store_size.get(), longest_line)),
        }
    }
}
