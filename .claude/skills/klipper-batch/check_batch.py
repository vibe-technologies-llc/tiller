import argparse
import math
import re
import subprocess
import sys
import tempfile
from pathlib import Path

POSITION_RE = re.compile(r"toolhead: X:([-0-9.]+) Y:([-0-9.]+) Z:([-0-9.]+) E:([-0-9.]+)")
PROBE_RE = re.compile(r"probe: at ([-0-9.]+),([-0-9.]+) bed")
STEP_RE = re.compile(r"queue_step oid=(\d+) .* count=(\d+)")
DIR_RE = re.compile(r"set_next_step_dir oid=(\d+) dir=(\d+)")
EXTRUDER_RE = re.compile(r"config_stepper oid=(\d+) step_pin=gpiochip0/gpio13")
ERROR_RE = re.compile(r"Error evaluating 'gcode_macro ([^:]+):gcode': gcode.CommandError: (.*)")

EXPECTED_BATCH = {
    "cartesian": [
        (70.765, 9.400, 2.800, 29.500),
        (5.600, 9.400, 2.800, 29.500),
        (73.581, 46.081, 4.686, 59.000),
        (73.581, 37.500, 2.800, 59.000),
    ],
    "corexy": [
        (70.765, 9.400, 2.800, 29.500),
        (5.600, 9.400, 2.800, 29.500),
        (73.581, 46.081, 4.686, 59.000),
        (73.581, 37.500, 2.800, 59.000),
    ],
    "delta": [
        (67.583, 9.400, 2.800, 29.500),
        (2.417, 9.400, 2.800, 29.500),
        (46.081, 6.419, 4.686, 59.000),
        (37.500, 6.419, 2.800, 59.000),
    ],
}
EXPECTED_TIMELAPSE = (20.000, 20.000, 200.000, 0.000, 30.000, 20.000, 200.000, 1.000)
REPORT_RE = re.compile(r"report: (.*)")
FAN_OID_RE = re.compile(r"config_digital_out oid=(\d+) pin=gpiochip0/gpio20 ")
PWM_RE = re.compile(r"queue_digital_out oid=(\d+) clock=\d+ on_ticks=(\d+)")

BEFORE_THE_PAUSE = (50.000, 40.000, 50.000, 0.450)
PARK_PLACE = {"cartesian": (117.500, 233.000), "corexy": (117.500, 233.000), "delta": (0.000, 108.000)}
LIFT = 10.0
RETRACT = 1.0
MODES = "absolute=False,False factors=1.30,0.90"


def parse_output(path):
    text = path.read_text()
    positions = [tuple(float(value) for value in match.groups()) for match in POSITION_RE.finditer(text)]
    probes = [tuple(float(value) for value in match.groups()) for match in PROBE_RE.finditer(text)]
    directions = {}
    steps = {}
    for line in text.splitlines():
        direction = DIR_RE.search(line)
        if direction:
            directions[int(direction.group(1))] = 1 if direction.group(2) == "1" else -1
        step = STEP_RE.search(line)
        if step:
            oid = int(step.group(1))
            steps[oid] = steps.get(oid, 0) + directions.get(oid, 1) * int(step.group(2))
    errors = {match.group(1): match.group(2) for match in ERROR_RE.finditer(text)}
    return positions, probes, steps, errors


def find_extruder_oid(path):
    for line in path.read_text().splitlines():
        match = EXTRUDER_RE.search(line)
        if match:
            return int(match.group(1))
    raise AssertionError(f"extruder stepper is missing from {path}")


def run_case(python, klippy, dictionary, config, gcode, output, allow_failure=False):
    log = output.with_suffix(".log")
    decoded = output.with_suffix(".decoded")
    command = [
        python,
        klippy,
        config,
        "-i",
        gcode,
        "-o",
        output,
        "-d",
        dictionary,
    ]
    with log.open("w") as stream:
        result = subprocess.run(command, stdout=stream, stderr=subprocess.STDOUT, check=False)
    if result.returncode and not allow_failure:
        raise RuntimeError(f"klippy failed for {gcode.name}, see {log}")
    with decoded.open("w") as stream:
        subprocess.run(
            [python, str(Path(klippy).parent / "parsedump.py"), dictionary, output],
            stdout=stream,
            stderr=subprocess.STDOUT,
            check=True,
        )
    return log, decoded


def assert_close(actual, expected, label, tolerance=0.01):
    if len(actual) != len(expected):
        raise AssertionError(f"{label}: expected {len(expected)} values, got {len(actual)}")
    for index, (got, wanted) in enumerate(zip(actual, expected)):
        if abs(got - wanted) > tolerance:
            raise AssertionError(f"{label}[{index}]: expected {wanted:.3f}, got {got:.3f}")


def assert_positions(actual, expected, label):
    if len(actual) != len(expected):
        raise AssertionError(f"{label}: expected {len(expected)} positions, got {len(actual)}")
    for index, (got, wanted) in enumerate(zip(actual, expected)):
        assert_close(got, wanted, f"{label}[{index}]")


def assert_probe_bounds(name, probes, whole):
    if name == "delta":
        expected_count = 13 if whole else 5
        if len(probes) != expected_count:
            raise AssertionError(f"{name} mesh: expected {expected_count} probes, got {len(probes)}")
        center = (0.0, 0.0) if whole else (40.0, 40.0)
        radius = 100.1 if whole else 36.0
        for x, y in probes:
            if math.hypot(x - center[0], y - center[1]) > radius:
                raise AssertionError(f"{name} mesh probe outside radius {radius}: {(x, y)}")
        return
    expected_count = 25 if whole else 9
    if len(probes) != expected_count:
        raise AssertionError(f"{name} mesh: expected {expected_count} probes, got {len(probes)}")
    minimum = 10.0 if whole else 15.0
    maximum = 225.0 if whole else 65.0
    xs = [point[0] for point in probes]
    ys = [point[1] for point in probes]
    assert_close((min(xs), min(ys), max(xs), max(ys)), (minimum, minimum, maximum, maximum), f"{name} mesh bounds", 0.02)


def parse_reports(path):
    reports = []
    for match in REPORT_RE.finditer(path.read_text()):
        words = match.group(1)
        reports.append((words, dict(word.split("=", 1) for word in words.split())))
    return reports


def fan_levels(path):
    text = path.read_text()
    oid = FAN_OID_RE.search(text).group(1)
    return [int(match.group(2)) > 0 for match in PWM_RE.finditer(text) if match.group(1) == oid]


def assert_heat(name, report, nozzle, bed, paused):
    words, values = report
    if (values["nozzle"], values["bed"], values["paused"]) != (nozzle, bed, paused):
        raise AssertionError(f"{name} expected nozzle={nozzle} bed={bed} paused={paused}: {words}")


def check_pause(name, config, args, folder):
    def run(which):
        output = folder / f"{name}-{which}.serial"
        return run_case(args.python, args.klippy, args.dictionary, config, args.root / f"{which}.gcode", output)

    log, decoded = run("pause")
    positions, _, _, errors = parse_output(log)
    reports = parse_reports(log)
    x, y, z, e = BEFORE_THE_PAUSE
    parked = (*PARK_PLACE[name], z + LIFT, e - RETRACT)
    cancelled_later = (*PARK_PLACE[name], z + LIFT, e - 2.0 * RETRACT)
    expected = [BEFORE_THE_PAUSE, parked, parked, BEFORE_THE_PAUSE, parked, cancelled_later]
    if errors:
        raise AssertionError(f"{name} pause was refused: {errors}")
    assert_positions(positions, expected, f"{name} pause, second pause, resume and both cancels")
    assert_close(positions[3], positions[0], f"{name} way back", 0.000001)
    before, paused, resumed, cancelled_paused, cancelled = reports
    assert_heat(name, before, "210", "60", "False")
    assert_heat(name, paused, "210", "60", "True")
    assert_heat(name, resumed, "210", "60", "False")
    assert_heat(name, cancelled_paused, "0", "0", "False")
    assert_heat(name, cancelled, "0", "0", "False")
    if before[0] != resumed[0]:
        raise AssertionError(f"{name} resume left another state: {before[0]} and {resumed[0]}")
    if any(MODES not in words for words, _ in (before, paused, resumed, cancelled_paused)):
        raise AssertionError(f"{name} modes changed: {reports}")
    if any(values["pulled"] != "0.000" or values["way_back"] != "0" for _, values in (resumed, cancelled_paused, cancelled)):
        raise AssertionError(f"{name} remembers a pause that is over: {reports}")
    if fan_levels(decoded) != [False, True, False, True, False]:
        raise AssertionError(f"{name} part fan was not switched off by each cancel: {fan_levels(decoded)}")

    skipping, _, _, errors = parse_output(run("pause-excluded")[0])
    if errors:
        raise AssertionError(f"{name} pause in an excluded object was refused: {errors}")
    aside = (*PARK_PLACE[name], 60.0, -0.5)
    resumed_at = (50.0, 40.0, 50.0, 0.5)
    assert_positions(skipping, [(35.0, 40.0, 50.0, 0.5), aside, resumed_at, resumed_at, (70.0, 50.0, 50.0, 0.5)], f"{name} pause in an excluded object")

    log, decoded = run("pause-unhomed")
    _, _, steps, _ = parse_output(decoded)
    paused, resumed, cancelled = parse_reports(log)
    if steps:
        raise AssertionError(f"{name} unhomed pause emitted steps: {steps}")
    assert_heat(name, paused, "210", "60", "True")
    assert_heat(name, resumed, "210", "60", "False")
    assert_heat(name, cancelled, "0", "0", "False")
    print(f"{name}: pause {positions[0]} -> {positions[1]}, resume -> {positions[3]}, cancel {positions[5]} with {cancelled_paused[0].split(' fan')[0]}, unhomed without a step")


def check_geometry(name, config, args, folder):
    home_output = folder / f"{name}-home.serial"
    batch_output = folder / f"{name}-batch.serial"
    whole_output = folder / f"{name}-whole.serial"
    time_output = folder / f"{name}-timelapse.serial"
    refusal_output = folder / f"{name}-refusal.serial"
    paused_output = folder / f"{name}-paused.serial"

    home_log, home_decoded = run_case(args.python, args.klippy, args.dictionary, config, args.root / "home.gcode", home_output)
    batch_log, batch_decoded = run_case(args.python, args.klippy, args.dictionary, config, args.root / "batch.gcode", batch_output)
    whole_log, whole_decoded = run_case(args.python, args.klippy, args.dictionary, config, args.root / "mesh-whole.gcode", whole_output)
    time_log, time_decoded = run_case(args.python, args.klippy, args.dictionary, config, args.root / "timelapse.gcode", time_output)
    refusal_log, refusal_decoded = run_case(args.python, args.klippy, args.dictionary, config, args.root / "refusals.gcode", refusal_output, True)
    paused_log, paused_decoded = run_case(args.python, args.klippy, args.dictionary, config, args.root / "paused.gcode", paused_output, True)

    batch_positions, batch_probes, _, _ = parse_output(batch_log)
    whole_positions, whole_probes, _, _ = parse_output(whole_log)
    time_positions, _, _, _ = parse_output(time_log)
    _, _, home_steps, _ = parse_output(home_decoded)
    _, _, batch_steps, _ = parse_output(batch_decoded)
    _, _, refusal_steps, _ = parse_output(refusal_decoded)
    _, _, paused_steps, _ = parse_output(paused_decoded)
    _, _, _, refusal_errors = parse_output(refusal_log)
    _, _, _, paused_errors = parse_output(paused_log)
    extruder_oid = find_extruder_oid(batch_decoded)

    assert_positions(batch_positions, EXPECTED_BATCH[name], f"{name} purge and park")
    assert_close((batch_positions[0][0], batch_positions[0][1]), (70.765 if name != "delta" else 67.583, 9.4), f"{name} line purge position")
    assert_close((batch_positions[2][0], batch_positions[2][1]), (73.581 if name != "delta" else 46.081, 46.081 if name != "delta" else 6.419), f"{name} blob purge position")
    for label, position in (("line", batch_positions[0]), ("blob", batch_positions[2])):
        if 20.0 <= position[0] <= 60.0 and 20.0 <= position[1] <= 60.0:
            raise AssertionError(f"{name} {label} purge is not clear of the labelled object")
        if name == "delta":
            inside_bed = math.hypot(position[0], position[1]) <= 110.0
        else:
            inside_bed = 0.0 <= position[0] <= 235.0 and 0.0 <= position[1] <= 235.0
        if not inside_bed:
            raise AssertionError(f"{name} {label} purge is outside the bed")
    if abs(batch_positions[0][3] - 29.5) > 0.01 or abs(batch_positions[2][3] - 59.0) > 0.01:
        raise AssertionError(f"{name} purge extrusion does not match 30 mm minus 0.5 mm retraction")
    extruded_steps = batch_steps.get(extruder_oid, 0) - home_steps.get(extruder_oid, 0)
    extruded_length = extruded_steps * 33.5 / (200.0 * 16.0)
    if abs(extruded_length - 59.0) > 0.01:
        raise AssertionError(f"{name} decoded extrusion is {extruded_length:.5f} mm, expected 59 mm")
    assert_probe_bounds(name, batch_probes, False)
    assert_probe_bounds(name, whole_probes, True)
    assert_positions(time_positions, [EXPECTED_TIMELAPSE[:4], EXPECTED_TIMELAPSE[4:]], f"{name} timelapse restore")
    if refusal_steps:
        raise AssertionError(f"{name} unhomed refusal emitted steps: {refusal_steps}")
    refusal_text = " ".join(refusal_errors.values())
    if "home all axes first" not in refusal_text or "TILLER_PARK" not in refusal_text or "TILLER_MESH" not in refusal_text:
        raise AssertionError(f"{name} refusal errors differ: {refusal_errors}")
    if paused_steps != home_steps:
        raise AssertionError(f"{name} paused refusal emitted motion: home={home_steps}, paused={paused_steps}")
    paused_text = " ".join(paused_errors.values())
    if "a print is paused" not in paused_text or "TILLER_PARK" not in paused_text or "TILLER_MESH" not in paused_text:
        raise AssertionError(f"{name} paused refusal errors differ: {paused_errors}")
    print(f"{name}: purge positions {batch_positions[0][:3]} and {batch_positions[2][:3]}, parks {batch_positions[1][:3]} and {batch_positions[3][:3]}, mesh probes {len(batch_probes)}/{len(whole_probes)}, timelapse restore {time_positions[0][:3]} -> {time_positions[1][:3]}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--klipper", type=Path, required=True)
    parser.add_argument("--dictionary", type=Path, required=True)
    parser.add_argument("--python", default=sys.executable)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    args.root = Path(__file__).resolve().parent
    args.klippy = args.klipper / "klippy" / "klippy.py"
    if not args.output:
        args.output = Path(tempfile.mkdtemp(prefix="tiller-klipper-batch-"))
    args.output.mkdir(parents=True, exist_ok=True)
    for name in ("cartesian", "corexy", "delta"):
        check_geometry(name, args.root / f"{name}.cfg", args, args.output)
        check_pause(name, args.root / f"{name}.cfg", args, args.output)
    print(f"outputs: {args.output}")


if __name__ == "__main__":
    main()
