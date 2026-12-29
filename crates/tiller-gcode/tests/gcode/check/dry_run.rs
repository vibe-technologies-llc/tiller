use std::fmt::Write;

use serde_json::json;
use tiller_gcode::check::{Check, Printer, Severity};

use super::shared::{
    OFF, READY, all_told, assert_cases, assert_nothing_found, case, check, check_on, printer, with,
};

fn tower(height: u32) -> String {
    let mut gcode = READY.to_owned();

    for layer in 1..=height {
        let z = f64::from(layer);

        writeln!(gcode, "G1 X50 Y50 Z{z}\nG1 X90 Y50 E2\nG1 X90 Y90 E2").unwrap();
    }

    gcode
}

#[test]
fn temperatures_a_heater_is_not_built_for_are_found() {
    let cases = [
        case(
            Check::Temperatures,
            "M104 S300\n",
            "1 ends x1 300 °C is too hot for the nozzle",
            "M104 S280\n",
        ),
        case(
            Check::Temperatures,
            "M190 S120\n",
            "1 ends x1 120 °C is too hot for the bed",
            "M190 S110\n",
        ),
        case(
            Check::Temperatures,
            "SET_HEATER_TEMPERATURE HEATER=chamber TARGET=80\n",
            "1 ends x1 80 °C is too hot for the heater chamber",
            "SET_HEATER_TEMPERATURE HEATER=chamber TARGET=70\n",
        ),
        case(
            Check::Temperatures,
            "M104 S3\n",
            "1 ends x1 3 °C is too cold for the nozzle",
            "M104 S0\n",
        ),
        case(
            Check::Temperatures,
            "SET_HEATER_TEMPERATURE HEATER=chambr TARGET=50\n",
            "1 ends x1 There is no heater called chambr",
            "SET_HEATER_TEMPERATURE HEATER=extruder TARGET=50\n",
        ),
        case(
            Check::Temperatures,
            "M104 T1 S200\n",
            "1 ends x1 There is no heater called extruder1",
            "M104 T1 S0\nM104 T0 S200\n",
        ),
    ];

    assert_cases(&printer(), &cases);
}

#[test]
fn filament_through_a_cold_nozzle_is_found() {
    let push = "G28\nM83\nG1 X10 Y10 Z1 F3000\nG1 X20 E1\n";

    let cases = [
        case(
            Check::ColdExtrusion,
            push,
            "4 ends? x1 Filament pushed through a cold nozzle",
            format!("M109 S210\n{push}"),
        ),
        case(
            Check::ColdExtrusion,
            format!("M109 S150\n{push}"),
            "5 ends x1 Filament pushed through a cold nozzle",
            format!("M109 S170\n{push}"),
        ),
        case(
            Check::ColdExtrusion,
            format!("M104 S210\n{push}"),
            "5 ends? x1 Filament pushed without waiting for the heat",
            format!("M104 S210\nTEMPERATURE_WAIT SENSOR=extruder MINIMUM=200\n{push}"),
        ),
        case(
            Check::ColdExtrusion,
            format!("{READY}M104 S0\nG1 X100 E15\nG1 X10 E15\n"),
            "7 ends? x1 Printing goes on after the nozzle was switched off",
            format!("{READY}G1 X100 E15\nG1 X10 E15\nM104 S0\nG1 E-5\n"),
        ),
        case(
            Check::ColdExtrusion,
            push,
            "4 ends? x1 Filament pushed through a cold nozzle",
            format!("PRINT_START HOTEND=210\n{push}"),
        ),
    ];

    assert_cases(&printer(), &cases);
}

#[test]
fn a_hotter_nozzle_is_not_waited_for_twice() {
    let gcode = format!("{READY}G1 X20 E1\nM104 S220\nG1 X30 E1\nM104 S200\nG1 X40 E1\n{OFF}");

    assert_nothing_found(&check(&gcode));
}

#[test]
fn moves_before_homing_are_found_and_after_a_macro_they_are_not_missed() {
    let cases = [
        case(
            Check::Homing,
            "G1 X10 F3000\n",
            "1 ends? x1 X moves before homing",
            "G28\nG1 X10 F3000\n",
        ),
        case(
            Check::Homing,
            "G28 X Y\nG1 X10 Z5\n",
            "2 ends? x1 Z moves before homing",
            "G28 X Y\nG1 X10\n",
        ),
        case(
            Check::Homing,
            "G28\nM84\nG1 Y10\n",
            "3 ends x1 Y moves before homing",
            "G28\nM84\nG28\nG1 Y10\n",
        ),
        case(
            Check::Homing,
            "PROBE\n",
            "1 ends? x1 Z moves before homing",
            "G28\nPROBE\n",
        ),
        case(
            Check::Homing,
            "BEEP\nG1 X10\n",
            "2 ends? x1 X moves before homing",
            "PRINT_START HOTEND=210\nG1 X10\n",
        ),
        case(
            Check::Homing,
            "G1 X10\n",
            "1 ends? x1 X moves before homing",
            "SOME_MACRO_NOBODY_KNOWS\nG1 X10\n",
        ),
    ];

    assert_cases(&printer(), &cases);
}

#[test]
fn moves_past_the_ends_of_an_axis_are_found() {
    let cases = [
        case(
            Check::Reach,
            "G28\nG1 X251\n",
            "2 ends x1 X 251 mm is out of reach",
            "G28\nG1 X250\n",
        ),
        case(
            Check::Reach,
            "G28\nG1 Y-6\n",
            "2 ends x1 Y -6 mm is out of reach",
            "G28\nG1 Y-5\n",
        ),
        case(
            Check::Reach,
            "G28\nG1 Z190\nG91\nG1 Z11\n",
            "4 ends x1 Z 201 mm is out of reach",
            "G28\nG1 Z190\nG91\nG1 Z10\n",
        ),
        case(
            Check::Reach,
            "G28\nG1 X240 Y100\nG3 X240 Y140 I0 J20\n",
            "3 ends x1 X 260 mm is out of reach",
            "G28\nG1 X240 Y100\nG2 X240 Y140 I0 J20\n",
        ),
        case(
            Check::Reach,
            "G28\nSET_GCODE_OFFSET X=10\nG1 X245\n",
            "3 ends x1 X 255 mm is out of reach",
            "G28\nG1 X100\nG92 X200\nG1 X300\n",
        ),
        case(
            Check::Reach,
            "PRINT_START\nG1 X300\n",
            "2 ends? x1 X 300 mm is out of reach",
            "PRINT_START\nG91\nG1 X300\n",
        ),
    ];

    assert_cases(&printer(), &cases);
}

#[test]
fn a_round_bed_ends_at_its_radius() {
    let delta = Printer::from_settings(&json!({
        "printer": {"kinematics": "delta", "print_radius": 100.0},
        "stepper_a": {"position_endstop": 300.0},
    }));

    let cases = [case(
        Check::Reach,
        "G28\nG1 X80 Y80\n",
        "2 ends x1 A move past the edge of the round bed",
        "G28\nG1 X70 Y70\n",
    )];

    assert_cases(&delta, &cases);
}

#[test]
fn a_nozzle_in_the_bed_or_scraping_over_it_is_found() {
    let cases = [
        case(
            Check::NozzleAndBed,
            "G28\nG1 Z-1\n",
            "2 harms x1 The nozzle goes into the bed",
            "G28\nG1 Z0\n",
        ),
        case(
            Check::NozzleAndBed,
            "G28\nG1 X10 Y10 Z0 F6000\nG0 X200\n",
            "3 harms x1 The nozzle scrapes over the bed",
            "G28\nG1 X10 Y10 Z0.2 F6000\nG0 X200\n",
        ),
        case(
            Check::NozzleAndBed,
            "G28\nG1 X10 Y10 Z0.03 F6000\nG0 X200\n",
            "3 harms x1 The nozzle scrapes over the bed",
            "G28\nG1 X10 Y10 Z0 F600\nG0 X12\n",
        ),
        case(
            Check::NozzleAndBed,
            "G28\nG1 Z-1\n",
            "2 harms x1 The nozzle goes into the bed",
            "G28\nSET_GCODE_OFFSET Z=-0.1\nG1 Z0.05\n",
        ),
    ];

    assert_cases(&printer(), &cases);
}

#[test]
fn a_nozzle_that_meets_the_print_is_found() {
    let tower = tower(20);

    let cases = [
        case(
            Check::NozzleAndPrint,
            format!("{tower}G1 X10 Y50\nG1 Z1\nG1 X200\n"),
            "67 harms? x1 The nozzle runs into the print",
            format!("{tower}G1 X10 Y50\nG1 Z1\nG1 Y200\n"),
        ),
        case(
            Check::NozzleAndPrint,
            format!("{tower}G1 X70 Y50\nG1 Z2\n"),
            "66 harms? x1 The nozzle runs into the print",
            format!("{tower}G1 Z30\nG1 X70 Y50\nG1 Z21\n"),
        ),
        case(
            Check::NozzleAndPrint,
            format!("{tower}BED_MESH_CALIBRATE\n"),
            "65 harms? x1 BED_MESH_CALIBRATE comes down over the print",
            format!("G28\nBED_MESH_CALIBRATE\n{tower}"),
        ),
        case(
            Check::NozzleAndPrint,
            format!("{tower}G28 Z\n"),
            "65 harms? x1 G28 comes down over the print",
            format!("{tower}G28 X Y\n"),
        ),
        case(
            Check::NozzleAndPrint,
            format!("{tower}G28 Z\n"),
            "65 harms? x1 G28 comes down over the print",
            format!("{tower}G1 X200 Y200\nG28 Z\n"),
        ),
    ];

    assert_cases(&printer(), &cases);
}

#[test]
fn homing_comes_down_where_the_configuration_says() {
    let over_the_print = with("safe_z_home", json!({"home_xy_position": [70.0, 50.0]}));
    let beside_it = with("safe_z_home", json!({"home_xy_position": [200.0, 200.0]}));

    let upwards = with(
        "stepper_z",
        json!({"position_min": -3.0, "position_max": 200.0, "homing_positive_dir": true}),
    );

    let gcode = format!("{}G1 X200 Y10\nG28\n{OFF}", tower(20));
    let there = format!("{}G28 Z\n{OFF}", tower(20));

    assert_eq!(
        all_told(&check_on(&over_the_print, &gcode)),
        ["66 harms? x1 G28 comes down over the print"]
    );

    assert_nothing_found(&check_on(&beside_it, &gcode));
    assert_nothing_found(&check_on(&upwards, &there));
}

#[test]
fn more_filament_than_the_printer_allows_is_found() {
    let cases = [
        case(
            Check::Filament,
            format!("{READY}G1 E101 F300\n"),
            "5 ends x1 101 mm of filament in one go",
            format!("{READY}G1 E100 F300\n"),
        ),
        case(
            Check::Filament,
            format!("{READY}G1 E-101 F300\n"),
            "5 ends x1 101 mm of filament in one go",
            format!("{READY}G1 E-80 F300\n"),
        ),
        case(
            Check::Filament,
            format!("{READY}G1 X20 E5\n"),
            "5 ends x1 Far too much filament for one line",
            format!("{READY}G1 X20 E2.6\n"),
        ),
        case(
            Check::Filament,
            format!("{READY}G1 X20 E5\n"),
            "5 ends x1 Far too much filament for one line",
            format!("{READY}G1 X10.01 E0.05\n"),
        ),
        case(
            Check::Filament,
            format!("{READY}M82\nG92 E0\nG1 X100 E5\nG92 E100\nG1 X20 E400\n"),
            "9 ends x1 Far too much filament for one line",
            format!("{READY}M82\nG92 E0\nG1 X100 E5\nG92 E100\nG1 X20 E105\n"),
        ),
    ];

    assert_cases(&printer(), &cases);
}

#[test]
fn a_whole_circle_is_a_line_and_not_filament_in_one_go() {
    let circle = |filament: u32| format!("{READY}G1 X100 Y100\nG2 I50 E{filament}\n{OFF}");

    assert_nothing_found(&check(&circle(80)));

    assert_eq!(
        all_told(&check(&circle(120))),
        ["6 ends x1 Far too much filament for one line"]
    );
}

#[test]
fn a_circle_past_the_edge_of_a_round_bed_is_found() {
    let delta = Printer::from_settings(&json!({
        "printer": {"kinematics": "delta", "print_radius": 100.0},
        "stepper_a": {"position_endstop": 300.0},
        "gcode_arcs": {},
    }));

    let near = check_on(&delta, "G28\nG1 X50 Y0\nG2 I20\n");
    let far = check_on(&delta, "G28\nG1 X50 Y0\nG2 I30\n");

    assert_nothing_found(&near);

    assert_eq!(
        all_told(&far),
        ["3 ends x1 A move past the edge of the round bed"]
    );
}

#[test]
fn filament_counted_the_wrong_way_is_found() {
    let mut totals = String::new();
    let mut steps = String::new();

    for number in 1..=60 {
        let x = if number % 2 == 0 { 10 } else { 60 };

        writeln!(totals, "G1 X{x} E{}", f64::from(number) * 2.0).unwrap();
        writeln!(steps, "G1 X{x} E2").unwrap();
    }

    let cases = [
        case(
            Check::FilamentCounting,
            format!("{READY}{totals}"),
            "63 ends? x1 Filament totals are taken for single amounts",
            format!("{READY}M82\nG92 E0\n{totals}"),
        ),
        case(
            Check::FilamentCounting,
            format!("{READY}M82\nG92 E0\n{steps}"),
            "56 harms? x1 Single amounts of filament are taken for totals",
            format!("{READY}{steps}"),
        ),
        case(
            Check::FilamentCounting,
            format!("{READY}M82\nG92 E0\n{steps}"),
            "56 harms? x1 Single amounts of filament are taken for totals",
            format!("PRINT_START HOTEND=210\n{steps}"),
        ),
    ];

    assert_cases(&printer(), &cases);
}

#[test]
fn heat_that_is_left_on_or_stands_still_is_found() {
    let long = "G4 P400000\n";

    let cases = [
        case(
            Check::HeatLeftOn,
            "M104 S200\nM140 S60\nM104 S0\n",
            "2 look x1 Nothing turns the bed off",
            "M104 S200\nM140 S60\nM104 S0\nM140 S0\n",
        ),
        case(
            Check::HeatLeftOn,
            "M104 S200\n",
            "1 look x1 Nothing turns the nozzle off",
            "M104 S200\nPRINT_END\n",
        ),
        case(
            Check::HeatLeftOn,
            format!("{READY}{long}{OFF}"),
            "5 look x1 The hot nozzle stands still for long",
            format!("{READY}G4 P200000\nG1 X20\nG4 P200000\n{OFF}{long}"),
        ),
    ];

    assert_cases(&printer(), &cases);
}

#[test]
fn heat_left_on_can_harm_where_klipper_never_turns_it_off() {
    let never_idle = with("idle_timeout", json!({"timeout": 86400.0}));

    let report = check_on(&never_idle, "M104 S200\n");
    let shorter = check_on(&never_idle, "M104 S200\nSET_IDLE_TIMEOUT TIMEOUT=600\n");

    assert_eq!(report.worst(), Some(Severity::CanHarm));
    assert_eq!(shorter.worst(), Some(Severity::WorthALook));
}

#[test]
fn the_fan_of_a_hot_hotend_has_to_stay_on() {
    let cases = [
        case(
            Check::HotendFan,
            format!("{READY}SET_FAN_SPEED FAN=hotend_fan SPEED=0\n"),
            "5 harms? x1 The fan hotend_fan is switched off while it is hot",
            format!("{READY}SET_FAN_SPEED FAN=hotend_fan SPEED=0.6\n"),
        ),
        case(
            Check::HotendFan,
            format!("{READY}SET_FAN_SPEED FAN=hotend_fan SPEED=0\n"),
            "5 harms? x1 The fan hotend_fan is switched off while it is hot",
            format!("{READY}SET_FAN_SPEED FAN=exhaust SPEED=0\nM107\n"),
        ),
        case(
            Check::HotendFan,
            format!("{READY}SET_PIN PIN=hotend_fan VALUE=0\n"),
            "5 harms? x1 The fan hotend_fan is switched off while it is hot",
            "G28\nSET_PIN PIN=hotend_fan VALUE=0\n",
        ),
    ];

    assert_cases(&printer(), &cases);
}

#[test]
fn speed_and_acceleration_over_the_limits_are_worth_a_look() {
    let cases = [
        case(
            Check::SpeedLimits,
            "G28\nG1 X10 F18060\n",
            "2 look x1 Faster than this printer is set up for",
            "G28\nG1 X10 F18000\n",
        ),
        case(
            Check::SpeedLimits,
            "G28\nM220 S200\nG1 X10 F12000\n",
            "3 look x1 Faster than this printer is set up for",
            "G28\nM220 S50\nG1 X10 F30000\n",
        ),
        case(
            Check::SpeedLimits,
            "M204 S5000\n",
            "1 look x1 More acceleration than this printer is set up for",
            "M204 S3000\n",
        ),
        case(
            Check::SpeedLimits,
            "SET_VELOCITY_LIMIT ACCEL=5000\n",
            "1 look x1 More acceleration than this printer is set up for",
            "SET_VELOCITY_LIMIT ACCEL=1000 VELOCITY=100\n",
        ),
        case(
            Check::SpeedLimits,
            "SET_VELOCITY_LIMIT VELOCITY=500\n",
            "1 look x1 A higher top speed than this printer is set up for",
            "SET_VELOCITY_LIMIT VELOCITY=300\n",
        ),
    ];

    assert_cases(&printer(), &cases);
}

#[test]
fn what_ends_a_print_is_found_in_a_file() {
    for name in [
        "SAVE_CONFIG",
        "RESTART",
        "FIRMWARE_RESTART",
        "M112",
        "SDCARD_RESET_FILE",
        "M24",
    ] {
        let report = check(&format!("G28\n{name}\n"));

        assert_eq!(
            all_told(&report),
            [format!("2 ends x1 {name} ends the print")]
        );
    }

    assert_nothing_found(&check("M400\nM117 SAVE_CONFIG\n; RESTART\n"));
}

#[test]
fn protections_currents_motors_and_calibrations_are_found() {
    let print = format!("{READY}G1 X50 E1\n");
    let more = "G1 X90 E1\n";

    let cases = [
        case(
            Check::Protections,
            "G28\nFORCE_MOVE STEPPER=stepper_x DISTANCE=5 VELOCITY=5\n",
            "2 harms x1 FORCE_MOVE switches a protection off",
            "G28\nG91\nG1 X5\n",
        ),
        case(
            Check::Protections,
            "SET_KINEMATIC_POSITION Z=10\n",
            "1 harms x1 SET_KINEMATIC_POSITION switches a protection off",
            "G92 E0\n",
        ),
        case(
            Check::MotorCurrent,
            "SET_TMC_CURRENT STEPPER=stepper_x CURRENT=1.2\n",
            "1 harms x1 More current for stepper_x than set up",
            "SET_TMC_CURRENT STEPPER=stepper_x CURRENT=0.8\n",
        ),
        case(
            Check::WhilePrinting,
            format!("{print}SET_STEPPER_ENABLE STEPPER=stepper_y ENABLE=0\n{more}"),
            "6 harms x1 stepper_y is switched off in the middle of the print",
            format!("{print}SET_STEPPER_ENABLE STEPPER=stepper_y ENABLE=0\n"),
        ),
        case(
            Check::WhilePrinting,
            format!("{print}SET_STEPPER_ENABLE STEPPER=stepper_y ENABLE=0\n{more}"),
            "6 harms x1 stepper_y is switched off in the middle of the print",
            format!("{print}SET_STEPPER_ENABLE STEPPER=extruder ENABLE=0\n{more}"),
        ),
        case(
            Check::WhilePrinting,
            format!("{print}PID_CALIBRATE HEATER=extruder TARGET=210\n"),
            "6 harms x1 PID_CALIBRATE in the middle of a print",
            "PID_CALIBRATE HEATER=extruder TARGET=210\n",
        ),
        case(
            Check::WhilePrinting,
            format!("PID_CALIBRATE HEATER=extruder TARGET=210\n{print}"),
            "1 harms x1 PID_CALIBRATE in the middle of a print",
            "PID_CALIBRATE HEATER=heater_bed TARGET=60\nSAVE_CONFIG\n",
        ),
    ];

    assert_cases(&printer(), &cases);
}

#[test]
fn a_replaced_instruction_is_checked_but_never_sure() {
    let replaced = with(
        "gcode_macro M109",
        json!({"rename_existing": "M99109", "gcode": "M99109 S{params.S}\nG28"}),
    );

    assert_eq!(
        all_told(&check_on(&replaced, "M109 S300\nG1 X10 E1\n")),
        ["1 ends? x1 300 °C is too hot for the nozzle"]
    );
}

#[test]
fn what_was_saved_comes_back() {
    let gcode = format!(
        "{READY}SAVE_GCODE_STATE NAME=a\nG91\nG1 Z10\nM82\nRESTORE_GCODE_STATE NAME=a MOVE=1\nG1 X20 E1\nG1 X251\n{OFF}"
    );

    assert_eq!(
        all_told(&check(&gcode)),
        ["11 ends x1 X 251 mm is out of reach"]
    );
}

#[test]
fn a_thousand_of_the_same_is_one_with_the_first_place_and_the_worst_of_them() {
    let mut gcode = "G28\n".to_owned();

    for number in 0..1000 {
        writeln!(gcode, "G1 X{}\nG1 X0", 251 + number % 50).unwrap();
    }

    let report = check(&gcode);
    let [found] = report.findings.as_slice() else {
        panic!("{:?}", all_told(&report));
    };
    let place = found.first.as_ref().unwrap();

    assert_eq!(found.count, 1000);
    assert_eq!(
        (place.line, place.starts_at, place.range.clone()),
        (2, 4, 3..7)
    );
    assert_eq!(found.problem.title(), "X 300 mm is out of reach");
}

#[test]
fn cartographer_probing_commands_check_homing_like_their_kin() {
    let cartographer = with("cartographer", json!({}));

    let unhomed = check_on(&cartographer, "CARTOGRAPHER_TOUCH_HOME\n");
    let homed = check_on(&cartographer, "G28\nCARTOGRAPHER_TOUCH_HOME\n");

    assert_eq!(all_told(&unhomed), ["1 ends? x1 Z moves before homing"]);

    assert_nothing_found(&homed);
}
