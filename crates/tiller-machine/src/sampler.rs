use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
    time::Duration,
};

use tiller_protocol::calls::machine::{InterfaceUsage, MemoryUsage, ProcessSample};

use crate::{
    Kernel, Moment,
    tree::{Tree, field, fields},
};

const KEPT: usize = 30;
const LONGEST_GAP_IN_THE_HISTORY: Duration = Duration::from_secs(5);
const SENSORS: &str = "sys/class/hwmon";
const SENSORS_OF_A_PROCESSOR: [&str; 3] = ["coretemp", "cpu_thermal", "k10temp"];
const FIRST_THERMAL_ZONE: &str = "sys/class/thermal/thermal_zone0/temp";
const TIMES_THAT_COUNT: usize = 8;
const IDLE_TIMES: [usize; 2] = [3, 4];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Load {
    pub process: ProcessSample,
    pub temperature: Option<f64>,
    pub network: BTreeMap<String, InterfaceUsage>,
    pub processors: BTreeMap<String, f64>,
    pub memory: MemoryUsage,
}

#[derive(Clone, Copy, Debug)]
struct Ticks {
    total: u64,
    idle: u64,
}

#[derive(Debug)]
struct Baseline {
    at: Duration,
    spent: Duration,
    processors: BTreeMap<String, Ticks>,
    transferred: BTreeMap<String, u64>,
}

#[derive(Debug)]
pub struct Sampler {
    thermometer: PathBuf,
    baseline: Baseline,
    history: VecDeque<ProcessSample>,
    last: Load,
}

impl Sampler {
    pub fn new(tree: &Tree, kernel: &dyn Kernel, now: Moment) -> Self {
        Self {
            thermometer: thermometer(tree),
            baseline: Baseline {
                at: now.since_start,
                spent: kernel.time_on_processors(),
                processors: ticks(tree),
                transferred: transferred(&usage(tree)),
            },
            history: VecDeque::new(),
            last: Load::default(),
        }
    }

    pub fn age(&self, now: Moment) -> Duration {
        now.since_start.saturating_sub(self.baseline.at)
    }

    pub fn is_empty(&self) -> bool {
        self.history.is_empty()
    }

    pub fn history(&self) -> impl Iterator<Item = &ProcessSample> {
        self.history.iter()
    }

    pub fn last(&self) -> &Load {
        &self.last
    }

    pub fn sample(&mut self, tree: &Tree, kernel: &dyn Kernel, now: Moment) -> Load {
        let seconds = self.age(now).as_secs_f64();
        let mut network = usage(tree);

        let present = Baseline {
            at: now.since_start,
            spent: kernel.time_on_processors(),
            processors: ticks(tree),
            transferred: transferred(&network),
        };
        let before = std::mem::replace(&mut self.baseline, present);
        let present = &self.baseline;

        for (name, usage) in &mut network {
            let moved = before.transferred.get(name).map_or(0, |earlier| {
                (usage.rx_bytes + usage.tx_bytes).saturating_sub(*earlier)
            });

            usage.bandwidth = share(count(moved), seconds);
        }

        let processors = present
            .processors
            .iter()
            .filter_map(|(name, ticks)| {
                Some((name.clone(), ticks.busy_since(before.processors.get(name)?)))
            })
            .collect();
        let spent = present.spent.saturating_sub(before.spent).as_secs_f64();
        let (memory, mem_units) = resident(tree).unzip();

        let load = Load {
            process: ProcessSample {
                time: now.unix,
                cpu_usage: share(spent * 100.0, seconds),
                memory,
                mem_units,
            },
            temperature: temperature(tree, &self.thermometer),
            network,
            processors,
            memory: memory_usage(tree),
        };

        if seconds > LONGEST_GAP_IN_THE_HISTORY.as_secs_f64() {
            self.history.clear();
        }

        if self.history.len() == KEPT {
            self.history.pop_front();
        }

        self.history.push_back(load.process.clone());
        self.last = load.clone();

        load
    }
}

impl Ticks {
    fn busy_since(self, before: &Self) -> f64 {
        let passed = self.total.saturating_sub(before.total);
        let idle = self.idle.saturating_sub(before.idle).min(passed);

        share(count(passed - idle) * 100.0, count(passed))
    }
}

#[allow(clippy::cast_precision_loss)]
fn count(amount: u64) -> f64 {
    amount as f64
}

fn share(part: f64, whole: f64) -> f64 {
    if whole > 0.0 {
        (part / whole * 100.0).round() / 100.0
    } else {
        0.0
    }
}

fn thermometer(tree: &Tree) -> PathBuf {
    let sensor = tree.names(SENSORS).into_iter().find(|sensor| {
        tree.line(format!("{SENSORS}/{sensor}/name"))
            .is_some_and(|name| SENSORS_OF_A_PROCESSOR.contains(&&*name))
    });

    sensor.map_or_else(
        || tree.path(FIRST_THERMAL_ZONE),
        |sensor| tree.path(format!("{SENSORS}/{sensor}/temp1_input")),
    )
}

fn temperature(tree: &Tree, thermometer: &PathBuf) -> Option<f64> {
    let thousandths = tree.number::<i32>(thermometer)?;

    Some(f64::from(thousandths) / 1000.0)
}

fn ticks(tree: &Tree) -> BTreeMap<String, Ticks> {
    let text = tree.text("proc/stat").unwrap_or_default();

    text.lines()
        .filter(|line| line.starts_with("cpu"))
        .filter_map(|line| {
            let mut parts = line.split_ascii_whitespace();

            let name = parts.next()?.to_owned();
            let times = parts
                .take(TIMES_THAT_COUNT)
                .map(str::parse)
                .collect::<Result<Vec<u64>, _>>()
                .ok()?;
            let idle = IDLE_TIMES.iter().filter_map(|time| times.get(*time));

            Some((
                name,
                Ticks {
                    total: times.iter().sum(),
                    idle: idle.sum(),
                },
            ))
        })
        .collect()
}

fn usage(tree: &Tree) -> BTreeMap<String, InterfaceUsage> {
    let text = tree.text("proc/net/dev").unwrap_or_default();

    fields(&text, ':')
        .filter_map(|(name, counters)| {
            let counters = counters
                .split_ascii_whitespace()
                .map(str::parse)
                .collect::<Result<Vec<u64>, _>>()
                .ok()?;
            let [
                rx_bytes,
                rx_packets,
                rx_errs,
                rx_drop,
                _,
                _,
                _,
                _,
                tx_bytes,
                tx_packets,
                tx_errs,
                tx_drop,
                ..,
            ] = counters[..]
            else {
                return None;
            };

            Some((
                name.to_owned(),
                InterfaceUsage {
                    rx_bytes,
                    tx_bytes,
                    rx_packets,
                    tx_packets,
                    rx_errs,
                    tx_errs,
                    rx_drop,
                    tx_drop,
                    bandwidth: 0.0,
                },
            ))
        })
        .collect()
}

fn transferred(network: &BTreeMap<String, InterfaceUsage>) -> BTreeMap<String, u64> {
    network
        .iter()
        .map(|(name, usage)| (name.clone(), usage.rx_bytes + usage.tx_bytes))
        .collect()
}

fn resident(tree: &Tree) -> Option<(u64, String)> {
    let status = tree.text("proc/self/status")?;
    let (amount, units) = field(&status, "VmRSS")?.split_once(' ')?;

    Some((amount.parse().ok()?, units.trim().to_owned()))
}

fn memory_usage(tree: &Tree) -> MemoryUsage {
    let text = tree.text("proc/meminfo").unwrap_or_default();
    let told = |name| {
        field(&text, name)?
            .split_ascii_whitespace()
            .next()?
            .parse::<u64>()
            .ok()
    };

    match (told("MemTotal"), told("MemAvailable")) {
        (Some(total), Some(available)) => MemoryUsage {
            total: Some(total),
            available: Some(available),
            used: Some(total.saturating_sub(available)),
        },

        _ => MemoryUsage::default(),
    }
}
