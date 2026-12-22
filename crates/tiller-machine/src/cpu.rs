use tiller_protocol::calls::machine::CpuInfo;

use crate::{
    Kernel,
    tree::{Tree, field, fields},
};

const DEVICE_TREE: &str = "proc/device-tree";

pub fn read(tree: &Tree, kernel: &dyn Kernel) -> CpuInfo {
    let about = tree.text("proc/cpuinfo").unwrap_or_default();
    let memory = tree.text("proc/meminfo").unwrap_or_default();
    let told = |name| field(&about, name).map(str::to_owned);
    let in_device_tree = |name| tree.line(format!("{DEVICE_TREE}/{name}"));

    let count = fields(&about, ':')
        .filter(|(name, _)| *name == "processor")
        .count();
    let serial = told("Serial").or_else(|| in_device_tree("serial-number"));
    let (total_memory, memory_units) = field(&memory, "MemTotal")
        .and_then(|total| total.split_once(' '))
        .and_then(|(amount, units)| Some((amount.parse().ok()?, units.trim().to_owned())))
        .unzip();

    CpuInfo {
        cpu_count: (count > 0).then_some(count),
        bits: format!("{}bit", usize::BITS),
        processor: kernel.architecture(),
        cpu_desc: told("model name").unwrap_or_default(),
        serial_number: serial.map_or_default(|serial| serial.trim_start_matches('0').to_owned()),
        hardware_desc: told("Hardware").unwrap_or_default(),
        model: model(tree).unwrap_or_default(),
        total_memory,
        memory_units: memory_units.unwrap_or_default(),
    }
}

pub fn model(tree: &Tree) -> Option<String> {
    let about = tree.text("proc/cpuinfo").unwrap_or_default();

    field(&about, "Model")
        .map(str::to_owned)
        .or_else(|| tree.line(format!("{DEVICE_TREE}/model")))
}
