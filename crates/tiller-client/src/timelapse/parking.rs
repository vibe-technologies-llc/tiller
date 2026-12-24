use std::time::Duration;

use tiller_protocol::calls::timelapse::{ParkPosition, TimelapseMode, TimelapseSettings};

use crate::{Printer, Session, format};

const WHAT_IT_DOES: &str = "The nozzle goes aside at every layer, waits for the picture and comes back, so \
                            the part seems to grow by itself. It can leave marks on some parts.";
const WHO_CALLS_IT: &str =
    "The slicer has to call TIMELAPSE_TAKE_FRAME at every change of layer for it.";
const ONLY_BY_LAYER: &str =
    "By the clock the nozzle is never parked. Take a picture at every layer for that.";

const USUAL_REACH: f64 = 120.0;
const USUAL_ACCELERATION: f64 = 3000.0;
const LIFT_SPEED: f64 = 15.0;
const LAYERS_OF_AN_EXAMPLE: u32 = 200;

pub fn never_parked(is_ours: bool, mode: TimelapseMode) -> Option<&'static str> {
    (is_ours && mode == TimelapseMode::Hyperlapse).then_some(ONLY_BY_LAYER)
}

pub fn what_parking_costs(session: &Session, settings: &TimelapseSettings) -> Vec<String> {
    let printer = session.printer();
    let each = time_for_one(printer, settings);

    let layers = printer
        .job()
        .layer
        .and_then(|layer| layer.total)
        .filter(|_| printer.has_a_job());
    let counted = layers.unwrap_or(LAYERS_OF_AN_EXAMPLE);

    let whole = Duration::try_from_secs_f64(each * f64::from(counted)).unwrap_or_default();
    let of_what = match layers {
        Some(_) => "for this print",
        None => "for a print",
    };

    vec![
        WHAT_IT_DOES.to_owned(),
        format!(
            "It takes about {} s a layer: {} {of_what} of {counted} layers.",
            format::fixed(each, 1),
            format::duration(whole)
        ),
        WHO_CALLS_IT.to_owned(),
    ]
}

fn time_for_one(printer: &Printer, settings: &TimelapseSettings) -> f64 {
    let toolhead = printer.toolhead();
    let acceleration = Some(toolhead.max_accel)
        .filter(|known| *known > 0.0)
        .unwrap_or(USUAL_ACCELERATION);

    let way = way_from_the_middle(printer, settings);
    let speed = f64::from(settings.park_travel_speed.max(1));
    let lift = match settings.parkpos {
        ParkPosition::Custom | ParkPosition::XOnly | ParkPosition::YOnly => {
            settings.park_custom_pos_dz
        }

        ParkPosition::Center => 1.0,
        _ => 0.0,
    };

    let filament = if settings.fw_retract {
        0.0
    } else {
        settings.park_retract_distance / f64::from(settings.park_retract_speed.max(1))
            + settings.park_extrude_distance / f64::from(settings.park_extrude_speed.max(1))
    };

    let moves = 2.0 * (time_of_a_move(way, speed, acceleration) + lift / LIFT_SPEED);

    moves + filament + settings.park_time + settings.stream_delay_compensation
}

fn time_of_a_move(way: f64, speed: f64, acceleration: f64) -> f64 {
    if way >= speed * speed / acceleration {
        way / speed + speed / acceleration
    } else {
        2.0 * (way / acceleration).sqrt()
    }
}

fn way_from_the_middle(printer: &Printer, settings: &TimelapseSettings) -> f64 {
    let toolhead = printer.toolhead();
    let half = |axis: usize| {
        let reach = (toolhead.axis_maximum[axis] - toolhead.axis_minimum[axis]) / 2.0;

        if reach > 0.0 { reach } else { USUAL_REACH }
    };

    let to_ones_own = |axis: usize, place: f64| {
        let middle = f64::midpoint(toolhead.axis_maximum[axis], toolhead.axis_minimum[axis]);

        (place - middle).abs().min(half(axis))
    };

    let (x, y) = match settings.parkpos {
        ParkPosition::Center => (0.0, 0.0),
        ParkPosition::XOnly => (to_ones_own(0, settings.park_custom_pos_x), 0.0),
        ParkPosition::YOnly => (0.0, to_ones_own(1, settings.park_custom_pos_y)),

        ParkPosition::Custom => (
            to_ones_own(0, settings.park_custom_pos_x),
            to_ones_own(1, settings.park_custom_pos_y),
        ),

        ParkPosition::FrontLeft
        | ParkPosition::FrontRight
        | ParkPosition::BackLeft
        | ParkPosition::BackRight => (half(0), half(1)),
    };

    x.hypot(y)
}
