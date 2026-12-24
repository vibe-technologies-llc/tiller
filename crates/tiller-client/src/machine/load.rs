use std::{
    collections::{BTreeMap, VecDeque},
    time::Duration,
};

use tiller_protocol::calls::machine::{InterfaceUsage, MemoryUsage, ProcStatUpdate, ProcStats};

use crate::{Degrees, Phase, Plot, Session, Stroke, format};

const LONGEST_KEPT: Duration = Duration::from_mins(6);
const LONGEST_STEP: Duration = Duration::from_secs(5);
const WHOLE_PROCESSOR: &str = "cpu";
const LOOPBACK: &str = "lo";
const BYTES_IN_A_KILOBYTE: u64 = 1024;
const PERCENT: f64 = 100.0;
const HOTTEST_SHOWN: f64 = 100.0;
const LEAST_BANDWIDTH_SHOWN: f64 = 100_000.0;
const HEADROOM: f64 = 1.1;
const HALVES_OF_A_DOT: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sample {
    at: Duration,
    processor: Option<f64>,
    memory: Option<f64>,
    temperature: Option<f64>,
    network: Option<f64>,
}

#[derive(Debug, Default)]
pub(super) struct LoadHistory {
    samples: VecDeque<Sample>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Load {
    pub curves: Vec<LoadCurve>,
    pub is_old: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoadCurve {
    pub name: &'static str,
    pub now: String,
    pub beside: String,
    pub strokes: Vec<Stroke>,
    pub words: String,
}

struct Quantity {
    name: &'static str,
    of: fn(&Sample) -> Option<f64>,
    top: f64,
    shown: fn(f64) -> String,
    beside: String,
}

impl Sample {
    pub fn of_a_reply(at: Duration, stats: &ProcStats) -> Self {
        Self::read(
            at,
            &stats.system_cpu_usage,
            stats.system_memory,
            stats.cpu_temp,
            &stats.network,
        )
    }

    pub fn of_an_update(at: Duration, stats: &ProcStatUpdate) -> Self {
        Self::read(
            at,
            &stats.system_cpu_usage,
            stats.system_memory,
            stats.cpu_temp,
            &stats.network,
        )
    }

    fn read(
        at: Duration,
        processors: &BTreeMap<String, f64>,
        memory: MemoryUsage,
        temperature: Option<f64>,
        network: &BTreeMap<String, InterfaceUsage>,
    ) -> Self {
        let bandwidth = network
            .iter()
            .filter(|(name, _)| *name != LOOPBACK)
            .map(|(_, usage)| usage.bandwidth)
            .reduce(|sum, next| sum + next);
        let finite = |value: Option<f64>| value.filter(|value| value.is_finite());

        Self {
            at: Duration::from_secs(at.as_secs()),
            processor: finite(processors.get(WHOLE_PROCESSOR).copied()),
            memory: memory
                .total
                .filter(|total| *total > 0)
                .zip(memory.used)
                .map(|(total, used)| as_a_number(used) / as_a_number(total)),
            temperature: finite(temperature),
            network: finite(bandwidth),
        }
    }
}

impl LoadHistory {
    pub fn record(&mut self, sample: Sample) {
        if self
            .samples
            .back()
            .is_some_and(|newest| newest.at >= sample.at)
        {
            self.samples.retain(|known| known.at < sample.at);
        }

        self.samples.push_back(sample);

        while self
            .samples
            .front()
            .is_some_and(|oldest| oldest.at + LONGEST_KEPT < sample.at)
        {
            self.samples.pop_front();
        }
    }

    fn within(&self, span: Duration) -> impl Iterator<Item = &Sample> {
        let newest = self.samples.back().map_or(Duration::ZERO, |last| last.at);

        self.samples
            .iter()
            .filter(move |sample| sample.at + span >= newest)
    }
}

impl Load {
    pub const TITLE: &str = "Load";
    pub const SPAN_IN_WORDS: &str = "The last 5 minutes";
    pub const SPAN: Duration = Duration::from_mins(5);

    pub fn of(session: &Session, plot: Plot) -> Option<Self> {
        let computer = session.computer();
        let system = computer.system().told();
        let history = computer.history();
        let newest = history.samples.back()?;

        let cores = system
            .and_then(|system| system.cpu_info.cpu_count)
            .map_or_default(|count| format!("of {}", format::counted(count, "core")));
        let memory = system
            .and_then(|system| system.cpu_info.total_memory)
            .map_or_default(|total| {
                format!(
                    "of {}",
                    format::size(total.saturating_mul(BYTES_IN_A_KILOBYTE))
                )
            });
        let busiest = history
            .within(plot.span)
            .filter_map(|sample| sample.network)
            .fold(0.0, f64::max);

        let quantities = [
            Quantity {
                name: "Processor",
                of: |sample| sample.processor,
                top: PERCENT,
                shown: |percent| format::percentage(percent / PERCENT),
                beside: cores,
            },
            Quantity {
                name: "Memory",
                of: |sample| sample.memory,
                top: 1.0,
                shown: format::percentage,
                beside: memory,
            },
            Quantity {
                name: "Temperature",
                of: |sample| sample.temperature,
                top: HOTTEST_SHOWN,
                shown: match session.units().degrees {
                    Degrees::Celsius => |celsius| Degrees::Celsius.temperature(Some(celsius)),
                    Degrees::Fahrenheit => |celsius| Degrees::Fahrenheit.temperature(Some(celsius)),
                },
                beside: "of the processor".to_owned(),
            },
            Quantity {
                name: "Network",
                of: |sample| sample.network,
                top: (busiest * HEADROOM).max(LEAST_BANDWIDTH_SHOWN),
                shown: |bytes| format!("{}/s", format::size(rounded(bytes))),
                beside: "in and out".to_owned(),
            },
        ];

        Some(Self {
            curves: quantities
                .into_iter()
                .filter_map(|quantity| quantity.curve(history, newest, plot))
                .collect(),
            is_old: matches!(session.phase(), Phase::Offline | Phase::Refused),
        })
    }
}

impl Quantity {
    fn curve(self, history: &LoadHistory, newest: &Sample, plot: Plot) -> Option<LoadCurve> {
        let values = || history.within(plot.span).filter_map(self.of);

        let lowest = values().reduce(f64::min)?;
        let highest = values().reduce(f64::max)?;
        let now = (self.of)(newest).map_or_else(|| format::UNKNOWN.to_owned(), self.shown);

        let beside = if self.beside.is_empty() {
            String::new()
        } else {
            format!(" {}", self.beside)
        };

        Some(LoadCurve {
            name: self.name,
            words: format!(
                "{}: {now}{beside}, lowest {}, highest {}",
                self.name,
                (self.shown)(lowest),
                (self.shown)(highest)
            ),
            strokes: self.strokes(history, newest.at, plot),
            beside: self.beside,
            now,
        })
    }

    fn strokes(&self, history: &LoadHistory, newest_at: Duration, plot: Plot) -> Vec<Stroke> {
        let place = |at: Duration, value: f64| {
            let age = newest_at.saturating_sub(at).as_secs_f64();

            [
                to_a_half(plot.width * (1.0 - age / plot.span.as_secs_f64())),
                to_a_half(plot.height * (1.0 - (value / self.top).clamp(0.0, 1.0))),
            ]
        };

        let mut strokes: Vec<Stroke> = Vec::new();
        let mut last_at = None;

        for sample in history.within(plot.span) {
            let Some(value) = (self.of)(sample) else {
                last_at = None;
                continue;
            };

            let goes_on = last_at.is_some_and(|last| sample.at <= last + LONGEST_STEP);
            let point = place(sample.at, value);

            match strokes.last_mut().filter(|_| goes_on) {
                Some(stroke) => lead_to(stroke, point),
                None => strokes.push(vec![point]),
            }

            last_at = Some(sample.at);
        }

        strokes
    }
}

fn lead_to(stroke: &mut Stroke, point: [f64; 2]) {
    let is_level = stroke
        .last_chunk::<2>()
        .is_some_and(|last| last.iter().all(|before| is_as_high(*before, point)));

    if is_level {
        stroke.pop();
    }

    stroke.push(point);
}

fn is_as_high(one: [f64; 2], other: [f64; 2]) -> bool {
    (one[1] - other[1]).abs() < f64::EPSILON
}

fn to_a_half(dots: f64) -> f64 {
    (dots * HALVES_OF_A_DOT).round() / HALVES_OF_A_DOT
}

#[allow(clippy::cast_precision_loss)]
fn as_a_number(kilobytes: u64) -> f64 {
    kilobytes as f64
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn rounded(bytes: f64) -> u64 {
    bytes.max(0.0) as u64
}
