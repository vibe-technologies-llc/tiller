use tiller_client::{Chart, Plot, SensorRow, Stroke};

use crate::{MobileError, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownCurves {
    pub lines: Vec<ShownCurve>,
    pub levels: Vec<ShownMark>,
    pub moments: Vec<ShownMark>,
    pub spoken: String,
    pub traces: Vec<ShownTrace>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownTrace {
    pub key: String,
    pub width: f64,
    pub height: f64,
    pub strokes: Vec<Vec<CurvePoint>>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownCurve {
    pub name: String,
    pub colour: u32,
    pub readings: Vec<Vec<CurvePoint>>,
    pub targets: Vec<Vec<CurvePoint>>,
    pub name_at: f64,
    pub spoken: String,
}

#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct CurvePoint {
    pub across: f64,
    pub down: f64,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownMark {
    pub at: f64,
    pub label: String,
}

pub(crate) fn plot(width: f64, height: f64, seconds: u32) -> Result<Plot, MobileError> {
    if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 && seconds > 0) {
        return Err(MobileError::NotANumber);
    }

    Ok(Plot {
        width,
        height,
        span: std::time::Duration::from_secs(seconds.into()),
    })
}

impl ShownCurves {
    pub(crate) fn of(view: &View, plot: Plot) -> Self {
        let chart = Chart::of(view.session, plot);
        let spoken = chart.in_words();
        let marks = |marks: Vec<tiller_client::Mark>| {
            marks
                .into_iter()
                .map(|mark| ShownMark {
                    at: mark.at,
                    label: mark.label,
                })
                .collect()
        };

        Self {
            lines: chart
                .lines
                .into_iter()
                .map(|line| ShownCurve {
                    name: line.name,
                    colour: u32::try_from(line.colour).unwrap_or(u32::MAX),
                    readings: points(line.readings),
                    targets: points(line.targets),
                    name_at: line.name_at,
                    spoken: line.words,
                })
                .collect(),
            levels: marks(chart.levels),
            moments: marks(chart.moments),
            spoken,
            traces: ShownTrace::all(view),
        }
    }
}

impl ShownTrace {
    pub(crate) fn all(view: &View) -> Vec<Self> {
        SensorRow::all(view.session)
            .into_iter()
            .filter_map(|row| {
                Some(Self {
                    key: row.key,
                    width: SensorRow::TRACE.width,
                    height: SensorRow::TRACE.height,
                    strokes: points(row.trace?.strokes),
                })
            })
            .collect()
    }
}

fn points(strokes: Vec<Stroke>) -> Vec<Vec<CurvePoint>> {
    strokes
        .into_iter()
        .map(|stroke| {
            stroke
                .into_iter()
                .map(|[across, down]| CurvePoint { across, down })
                .collect()
        })
        .collect()
}
