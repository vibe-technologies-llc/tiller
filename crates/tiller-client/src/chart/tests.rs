use super::*;

const PLOT: Plot = Plot {
    width: 400.0,
    height: 200.0,
    span: Duration::from_mins(20),
};

fn curve(name: &str, colour: usize, oldest_first: &[Reading]) -> Curve {
    Curve {
        name: name.to_owned(),
        colour,
        degrees: Degrees::default(),
        newest_first: oldest_first.iter().rev().map(believable).collect(),
    }
}

fn reads(temperature: f64, target: f64) -> Reading {
    Reading {
        temperature: Some(temperature),
        target: Some(target),
        output: None,
    }
}

fn steady(name: &str, celsius: f64) -> Curve {
    curve(name, 0, &vec![reads(celsius, 0.0); 1200])
}

fn drawn(curves: &[Curve]) -> Chart {
    Chart::draw(curves, PLOT, 1_700_000_000, false)
}

fn labels(marks: &[Mark]) -> Vec<&str> {
    marks.iter().map(|mark| mark.label.as_str()).collect()
}

#[test]
fn the_scale_is_round_and_leaves_room_above_the_highest_reading_and_target() {
    let heating = curve("Extruder", 0, &[reads(180.0, 215.0); 10]);
    let cold = steady("Bed", 21.0);
    let freezing = steady("Shed", -12.0);

    assert_eq!(
        labels(&drawn(&[heating]).levels),
        ["0°", "50°", "100°", "150°", "200°", "250°"]
    );
    assert_eq!(
        labels(&drawn(&[cold]).levels),
        ["0°", "10°", "20°", "30°", "40°", "50°"]
    );
    assert_eq!(
        labels(&drawn(&[freezing]).levels),
        ["-20°", "0°", "20°", "40°", "60°"]
    );
    assert_eq!(drawn(&[]).levels.first().unwrap().at, PLOT.height);
}

#[test]
fn a_moment_and_a_temperature_are_found_where_the_marks_say() {
    let chart = drawn(&[curve("Bed", 1, &[reads(0.0, 0.0), reads(40.0, 0.0)])]);
    let level = |label: &str| {
        let mark = chart.levels.iter().find(|mark| mark.label == label);

        mark.unwrap().at
    };
    let stroke = &chart.lines[0].readings[0];

    assert_eq!(stroke[0], [399.7, level("0°")]);
    assert_eq!(stroke[1], [400.0, level("40°")]);
    assert_eq!(
        labels(&chart.moments),
        ["now", "5 min", "10 min", "15 min", "20 min"]
    );
    assert_eq!(chart.moments[2].at, 200.0);
    assert_eq!(chart.moments[4].at, 0.0);
}

#[test]
fn what_was_not_read_is_a_gap_and_never_bridged() {
    let mut readings = vec![reads(60.0, 60.0); 400];

    readings[100..200].fill(Reading::default());
    readings[300] = reads(f64::NAN, 60.0);

    let line = &drawn(&[curve("Bed", 0, &readings)]).lines[0];
    let ends: Vec<_> = line
        .readings
        .iter()
        .map(|stroke| (stroke[0][0], stroke[stroke.len() - 1][0]))
        .collect();

    assert_eq!(line.readings.len(), 3);
    assert_eq!(ends[0].1, 300.0);
    assert_eq!(ends[1].0, 333.7);
    assert_eq!(line.targets.len(), 2);
}

#[test]
fn a_target_is_drawn_only_while_the_heater_is_on() {
    let mut readings = vec![reads(20.0, 0.0); 100];

    readings.extend(vec![reads(30.0, 215.0); 100]);
    readings.extend(vec![reads(40.0, 0.0); 100]);

    let line = &drawn(&[curve("Extruder", 0, &readings)]).lines[0];

    assert_eq!(line.readings.len(), 1);
    assert_eq!(line.targets.len(), 1);
    assert_eq!(line.targets[0].len(), 2);
}

#[test]
fn a_line_has_no_more_points_than_pixels_and_keeps_its_peaks() {
    let mut readings: Vec<_> = (0..1200)
        .map(|second| reads(if second % 2 == 0 { 100.0 } else { 110.0 }, 0.0))
        .collect();

    readings[611] = reads(240.0, 0.0);

    let curves = [curve("Extruder", 0, &readings)];

    for width in [2.0, 50.0, 190.5, 400.0, 1199.0, 5000.0] {
        let chart = Chart::draw(&curves, Plot { width, ..PLOT }, 1_700_000_001, false);
        let points: Vec<_> = chart.lines[0].readings.concat();
        let highest = points.iter().map(|point| point[1]).fold(200.0, f64::min);
        let expected = (1.0 - 240.0 / 250.0) * PLOT.height;

        assert!(
            f64::from(u32::try_from(points.len()).unwrap()) <= width.ceil().max(4.0),
            "{width}: {}",
            points.len()
        );
        assert!((highest - expected).abs() < 0.1, "{width}: {highest}");
    }
}

#[test]
fn a_second_that_passes_moves_the_line_and_does_not_reshape_it() {
    let readings: Vec<_> = (0..1300)
        .map(|second: u32| reads(f64::from(second * 7 % 40) + 100.0, 0.0))
        .collect();
    let heights = |from: usize| {
        let curves = [curve("Bed", 0, &readings[from..from + 1200])];
        let chart = Chart::draw(&curves, PLOT, 5000 + from as u64, false);
        let stroke: Vec<_> = chart.lines[0].readings[0].iter().map(|at| at[1]).collect();

        stroke[4..stroke.len() - 4].to_vec()
    };
    let (before, after) = (heights(0), heights(1));

    assert!(
        (0..4).any(|shift| before[shift..]
            .iter()
            .zip(&after)
            .all(|(one, other)| (*one - other).abs() < f64::EPSILON)),
        "{before:?}\n{after:?}"
    );
}

#[test]
fn names_stand_beside_their_lines_without_covering_each_other() {
    let chart = drawn(&[
        steady("Extruder", 48.0),
        steady("Bed", 47.0),
        steady("Chamber", 0.0),
        steady("Host", 1.0),
    ]);
    let mut places: Vec<_> = chart.lines.iter().map(|line| line.name_at).collect();

    places.sort_by(f64::total_cmp);

    assert!(places.windows(2).all(|pair| pair[1] - pair[0] >= 16.9));
    assert!(places[0] >= 8.0 && places[3] <= PLOT.height - 8.0);
    assert!(chart.lines[0].name_at < chart.lines[1].name_at);
}

#[test]
fn every_line_is_told_in_words_too() {
    let warming = curve(
        "Bed",
        0,
        &[reads(20.0, 0.0), reads(62.5, 0.0), reads(60.0, 0.0)],
    );
    let silent = curve("Broken", 1, &[Reading::default(); 5]);

    let chart = drawn(&[warming, silent]);

    assert_eq!(chart.lines.len(), 1);
    assert_eq!(
        chart.in_words(),
        "Bed: 60.0 °C, lowest 20.0 °C, highest 62.5 °C"
    );
}

#[test]
fn a_reading_no_thermometer_gives_or_no_room_draws_nothing() {
    let broken = curve("Extruder", 0, &[reads(1e300, 1e300), reads(20.0, 0.0)]);
    let flat = Plot { width: 0.0, ..PLOT };

    assert_eq!(drawn(&[broken]).levels.len(), 6);
    assert_eq!(
        Chart::draw(&[steady("Bed", 60.0)], flat, 0, false),
        Chart::default()
    );
}

#[test]
fn a_narrow_plot_names_fewer_moments_and_an_old_one_does_not_say_now() {
    let narrow = Plot {
        width: 190.0,
        ..PLOT
    };
    let chart = Chart::draw(&[], narrow, 0, true);

    assert_eq!(labels(&chart.moments), ["last", "10 min", "20 min"]);
}
