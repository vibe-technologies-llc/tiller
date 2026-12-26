---
name: klipper-batch
description: Run the Klipper macros in klippy's batch mode against a Linux-process MCU dictionary and inspect the generated commands. Use when changing klipper/tiller-purge.cfg, klipper/tiller-timelapse.cfg, or their model tests.
---

# Running the macros in Klipper batch mode

Keep the Klipper checkout, virtual environment and generated serial files below one scratch folder. The checked-in fixtures in this directory are the repeatable test entry point. They include Cartesian, CoreXY and Delta configurations, G-code inputs and the output checker. Generated files never belong in the repository.

1. Clone Klipper into a scratch folder and create its virtual environment.

   ```sh
   scratch=/tmp/tiller-klipper-batch
   mkdir -p "$scratch"
   git clone --depth=1 https://github.com/Klipper3d/klipper.git "$scratch/klipper"
   python3 -m venv "$scratch/venv"
   sed '/^msgspec/d' "$scratch/klipper/scripts/klippy-requirements.txt" > "$scratch/requirements.txt"
   "$scratch/venv/bin/pip" install -r "$scratch/requirements.txt"
   ```

   `msgspec` is optional to Klippy and its source build needs Python development headers that are not present on every host.

2. Build the Linux-process MCU and its data dictionary without opening the interactive menu.

   ```sh
   cd "$scratch/klipper"
   printf '%s\n' CONFIG_MACH_LINUX=y > .config
   make olddefconfig
   make -j2
   ```

   The dictionary is `$scratch/klipper/out/klipper.dict`.

3. Run all fixtures and decode every serial output with Klipper's `parsedump.py`.

   ```sh
   python3 .claude/skills/klipper-batch/check_batch.py \
     --klipper "$scratch/klipper" \
     --dictionary "$scratch/klipper/out/klipper.dict" \
     --python "$scratch/venv/bin/python" \
     --output "$scratch/results"
   ```

   `cartesian.cfg`, `corexy.cfg` and `delta.cfg` include the repository macros and provide a Linux-process MCU, extruder, probe, mesh, pause, virtual SD and display sections. The inputs cover line and blob purging, parking, mesh probing around a labelled part, the whole-mesh fallback, timelapse parking, and unhomed and paused refusals.

4. The checker reads the Klipper log for `GET_POSITION`, probe coordinates and refusal messages. It reads the decoded MCU stream for step directions and counts. It asserts these results for every geometry.

   - Cartesian and CoreXY line purge ends at `(70.765, 9.400, 2.800)` with `E=29.500`, then parks at `(5.600, 9.400, 2.800)`. Blob purge ends at `(73.581, 46.081, 4.686)` with `E=59.000`, then parks at `(73.581, 37.500, 2.800)`.
   - Delta line purge ends at `(67.583, 9.400, 2.800)` with `E=29.500`, then parks at `(2.417, 9.400, 2.800)`. Blob purge ends at `(46.081, 6.419, 4.686)` with `E=59.000`, then parks at `(37.500, 6.419, 2.800)`.
   - The decoded extruder steps equal 59.000 mm after the two 30 mm purges and their 0.5 mm retractions. Purge endpoints are inside the configured bed and outside the labelled 20 to 60 mm square.
   - Labelled-part mesh probing uses 9 Cartesian or CoreXY points with bounds 15 to 65 mm and 5 Delta points within the corresponding 100 mm circular mesh. Whole-mesh fallback uses 25 Cartesian or CoreXY points and 13 Delta points.
   - Timelapse parking restores `(20.000, 20.000, 200.000)` exactly before the follow-up relative move reaches `(30.000, 20.000, 200.000)`.
   - Unhomed refusals emit no MCU steps. Paused refusals emit only the homing steps and no additional motion, while purge, park and mesh each report their refusal.

5. Klippy's file-output mode sets every heater's `can_extrude` true so it can emit extrusion commands. A batch run therefore cannot observe the cold-nozzle refusal. Keep that refusal covered by the model test. Calls to `_TIMELAPSE_NEW_FRAME`, `HYPERLAPSE` and `TIMELAPSE_RENDER` also report an unregistered remote method unless a Klipper API client registers those methods. That log line is expected in an isolated batch run. A Delta timelapse case at the homed Z height is also not meaningful because homing places the nozzle at the top of the Delta's coordinate range, so the fixture lowers it before taking the frame.
