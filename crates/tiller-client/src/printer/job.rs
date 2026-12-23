use std::{fmt, time::Duration};

use tiller_protocol::{
    StatusTree,
    calls::server::FileMetadata,
    objects::{self, DisplayStatus, GcodeMove, JobState, PrintStats, VirtualSdcard},
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Job {
    pub file: String,
    pub state: JobState,
    pub message: String,
    pub display_message: String,
    pub progress: f64,
    pub layer: Option<Layer>,
    pub elapsed: Duration,
    pub elapsed_with_pauses: Duration,
    pub filament_used: f64,
    pub filament_needed: Option<f64>,
    pub time_left: TimeLeft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layer {
    pub current: u32,
    pub total: Option<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimeLeft {
    pub by_file: Option<Duration>,
    pub by_slicer: Option<Duration>,
    pub by_progress: Option<Duration>,
}

impl fmt::Display for Layer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.total {
            Some(total) => write!(formatter, "Layer {} of {total}", self.current),
            None => write!(formatter, "Layer {}", self.current),
        }
    }
}

impl TimeLeft {
    pub fn best(self) -> Option<Duration> {
        self.by_slicer.or(self.by_progress).or(self.by_file)
    }
}

impl Job {
    pub fn is_active(&self) -> bool {
        self.state.is_active()
    }

    pub fn name(&self) -> &str {
        file_name(&self.file)
    }

    pub fn state_words(&self) -> &'static str {
        words_for(self.state)
    }

    pub(super) fn depends_on(object: &str) -> bool {
        matches!(
            object,
            objects::PRINT_STATS
                | objects::VIRTUAL_SDCARD
                | objects::DISPLAY_STATUS
                | objects::GCODE_MOVE
        )
    }

    pub(super) fn read(status: &StatusTree, metadata: Option<&FileMetadata>) -> Self {
        let print: PrintStats = status.read(objects::PRINT_STATS).unwrap_or_default();
        let card: VirtualSdcard = status.read(objects::VIRTUAL_SDCARD).unwrap_or_default();
        let display: Option<DisplayStatus> = status.read(objects::DISPLAY_STATUS);

        let progress = file_progress(&card, metadata);
        let shown_progress = display.as_ref().map(|display| display.progress);
        let time_left = if print.state.is_active() {
            TimeLeft {
                by_file: remaining(print.print_duration, progress),
                by_slicer: metadata
                    .and_then(|metadata| metadata.estimated_time)
                    .and_then(|estimate| positive(estimate - print.print_duration)),
                by_progress: shown_progress
                    .and_then(|progress| remaining(print.print_duration, progress)),
            }
        } else {
            TimeLeft::default()
        };

        Self {
            progress,
            layer: layer(status, &print, metadata),
            elapsed: positive(print.print_duration).unwrap_or_default(),
            elapsed_with_pauses: positive(print.total_duration).unwrap_or_default(),
            filament_used: print.filament_used,
            filament_needed: metadata.and_then(|metadata| metadata.filament_total),
            time_left,
            file: print.filename,
            state: print.state,
            message: print.message,
            display_message: display
                .and_then(|display| display.message)
                .unwrap_or_default(),
        }
    }
}

pub fn words_for(state: JobState) -> &'static str {
    match state {
        JobState::Standby => "Ready to print",
        JobState::Printing => "Printing",
        JobState::Paused => "Paused",
        JobState::Complete => "Finished",
        JobState::Cancelled => "Cancelled",
        JobState::Error => "Failed",
    }
}

pub fn file_name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

fn positive(seconds: f64) -> Option<Duration> {
    if seconds > 0.0 {
        Duration::try_from_secs_f64(seconds).ok()
    } else {
        None
    }
}

fn remaining(elapsed: f64, progress: f64) -> Option<Duration> {
    if progress > 0.0 {
        positive(elapsed / progress - elapsed)
    } else {
        None
    }
}

#[allow(clippy::cast_precision_loss)]
fn file_progress(card: &VirtualSdcard, metadata: Option<&FileMetadata>) -> f64 {
    let printed_part =
        metadata.and_then(|metadata| metadata.gcode_start_byte.zip(metadata.gcode_end_byte));

    match printed_part {
        Some((start, end)) if start < end => {
            let position = card.file_position.clamp(start, end);

            (position - start) as f64 / (end - start) as f64
        }

        _ => card.progress.clamp(0.0, 1.0),
    }
}

fn layer(
    status: &StatusTree,
    print: &PrintStats,
    metadata: Option<&FileMetadata>,
) -> Option<Layer> {
    let total = print
        .info
        .total_layer
        .or_else(|| metadata.and_then(|metadata| metadata.layer_count))
        .or_else(|| {
            let metadata = metadata?;

            layer_at(metadata.object_height?, metadata)
        });
    let current = print.info.current_layer.or_else(|| {
        if !print.state.is_active() || print.print_duration <= 0.0 {
            return None;
        }

        let height = status
            .read::<GcodeMove>(objects::GCODE_MOVE)?
            .gcode_position[2];

        layer_at(height, metadata?)
    })?;

    Some(Layer {
        current: total.map_or(current, |total| current.min(total)),
        total,
    })
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn layer_at(height: f64, metadata: &FileMetadata) -> Option<u32> {
    let thickness = metadata.layer_height.filter(|height| *height > 0.0)?;
    let first = metadata.first_layer_height.unwrap_or(thickness);

    Some((((height - first) / thickness).round() + 1.0).max(1.0) as u32)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn printing() -> StatusTree {
        serde_json::from_value(json!({
            "print_stats": {
                "filename": "parts/benchy.gcode",
                "total_duration": 700.0,
                "print_duration": 600.0,
                "state": "printing",
                "info": {"total_layer": null, "current_layer": null}
            },
            "virtual_sdcard": {"progress": 0.5, "file_position": 400, "file_size": 800},
            "gcode_move": {"gcode_position": [10.0, 10.0, 1.0, 0.0]}
        }))
        .unwrap()
    }

    fn sliced() -> FileMetadata {
        FileMetadata {
            gcode_start_byte: Some(200),
            gcode_end_byte: Some(1000),
            estimated_time: Some(2000.0),
            object_height: Some(8.0),
            layer_height: Some(0.2),
            first_layer_height: Some(0.2),
            ..FileMetadata::default()
        }
    }

    #[test]
    fn a_job_nothing_is_known_about_is_judged_by_its_file() {
        let job = Job::read(&printing(), None);

        assert_eq!(job.name(), "benchy.gcode");
        assert_eq!(job.layer, None);
        assert_eq!(job.time_left.by_file, Some(Duration::from_mins(10)));
        assert_eq!(job.time_left.by_slicer, None);
        assert_eq!(job.time_left.by_progress, None);
        assert!((job.progress - 0.5).abs() < f64::EPSILON);
    }

    #[test]
    fn what_the_slicer_wrote_sharpens_progress_layers_and_time() {
        let job = Job::read(&printing(), Some(&sliced()));

        assert!((job.progress - 0.25).abs() < f64::EPSILON);
        assert_eq!(
            job.layer,
            Some(Layer {
                current: 5,
                total: Some(40)
            })
        );
        assert_eq!(job.layer.unwrap().to_string(), "Layer 5 of 40");
        assert_eq!(job.time_left.by_file, Some(Duration::from_mins(30)));
        assert_eq!(job.time_left.best(), Some(Duration::from_secs(1400)));
    }

    #[test]
    fn a_print_slower_than_the_slicer_thought_goes_by_the_file() {
        let late = FileMetadata {
            estimated_time: Some(500.0),
            ..FileMetadata::default()
        };

        let job = Job::read(&printing(), Some(&late));

        assert_eq!(job.time_left.by_slicer, None);
        assert_eq!(job.time_left.best(), Some(Duration::from_mins(10)));
    }

    #[test]
    fn no_time_is_left_once_a_print_has_ended() {
        let mut status = printing();

        status
            .merge(serde_json::from_value(json!({"print_stats": {"state": "cancelled"}})).unwrap());

        assert_eq!(Job::read(&status, None).time_left, TimeLeft::default());
    }
}
