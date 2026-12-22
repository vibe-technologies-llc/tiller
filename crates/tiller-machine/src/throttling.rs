use std::{path::PathBuf, process::Stdio, time::Duration};

use tiller_protocol::calls::machine::Throttled;
use tokio::{fs, process::Command, time::timeout};

use crate::{
    cpu,
    tree::{Tree, hex},
};

const FIRMWARE: &str = "sys/bus/platform/drivers/raspberrypi-firmware";
const PROGRAM: &str = "usr/bin/vcgencmd";
const WAYS_TO_THE_FIRMWARE: [&str; 2] = ["dev/vcio", "dev/vchiq"];
const LONGEST_ANSWER: Duration = Duration::from_secs(2);

const FLAGS: [(u32, &str); 8] = [
    (1, "Under-Voltage Detected"),
    (1 << 1, "Frequency Capped"),
    (1 << 2, "Currently Throttled"),
    (1 << 3, "Temperature Limit Active"),
    (1 << 16, "Previously Under-Volted"),
    (1 << 17, "Previously Frequency Capped"),
    (1 << 18, "Previously Throttled"),
    (1 << 19, "Previously Temperature Limited"),
];

#[derive(Clone, Debug)]
pub enum Throttling {
    File(PathBuf),
    Program(PathBuf),
}

impl Throttling {
    pub fn find(tree: &Tree) -> Option<Self> {
        let file = tree
            .names(FIRMWARE)
            .into_iter()
            .map(|device| tree.path(format!("{FIRMWARE}/{device}/get_throttled")))
            .find(|file| file.is_file());

        file.map(Self::File).or_else(|| {
            let leads_there = WAYS_TO_THE_FIRMWARE.iter().any(|way| tree.has(way));

            (leads_there && tree.has(PROGRAM)).then(|| Self::Program(tree.path(PROGRAM)))
        })
    }

    pub async fn read(&self) -> Option<Throttled> {
        let told = match self {
            Self::File(file) => fs::read_to_string(file).await.ok()?,
            Self::Program(program) => ask(program).await?,
        };
        let (_, bits) = told.rsplit_once('=').unwrap_or(("", &told));

        Some(meaning(u32::try_from(hex(bits)?).ok()?))
    }
}

pub fn is_a_raspberry_pi(tree: &Tree) -> bool {
    cpu::model(tree).is_some_and(|model| model.starts_with("Raspberry Pi"))
}

async fn ask(program: &PathBuf) -> Option<String> {
    let asked = Command::new(program)
        .arg("get_throttled")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    let answer = timeout(LONGEST_ANSWER, asked).await.ok()?.ok()?;

    String::from_utf8(answer.stdout).ok()
}

fn meaning(bits: u32) -> Throttled {
    Throttled {
        bits,
        flags: FLAGS
            .iter()
            .filter(|(flag, _)| bits & flag != 0)
            .map(|(_, meaning)| (*meaning).to_owned())
            .collect(),
    }
}
