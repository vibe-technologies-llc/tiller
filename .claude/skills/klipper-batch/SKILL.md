---
name: klipper-batch
description: Run the Klipper macros in klippy's batch mode against a Linux-process MCU dictionary and inspect the generated commands. Use when changing klipper/tiller-purge.cfg, klipper/tiller-timelapse.cfg, or their model tests.
---

# Running the macros in Klipper batch mode

Keep the Klipper checkout, virtual environment, printer configurations, G-code inputs and serial outputs below one scratch folder. Do not copy any of them into the repository.

1. Clone Klipper into the scratch folder and create its virtual environment.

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

3. Give Klippy a complete printer configuration for the geometry under test. It needs a `[mcu]`, `[printer]`, the geometry's steppers, an `[extruder]`, `[bed_mesh]`, `[probe]`, `[pause_resume]`, `[virtual_sdcard]`, `[display_status]`, `[exclude_object]`, and includes for both Tiller macro files. Use `gpiochip0/gpioN` for Linux-process pins and `analog0` for a thermistor pin. A delta configuration needs `delta_radius`, `arm_length`, `mesh_radius`, `mesh_origin`, and `round_probe_count`.

4. Run each input with the dictionary and write a serial output file.

   ```sh
   "$scratch/venv/bin/python" "$scratch/klipper/klippy/klippy.py" \
     "$scratch/cartesian.cfg" -i "$scratch/part.gcode" \
     -o "$scratch/cartesian.serial" -d "$scratch/klipper/out/klipper.dict" \
     > "$scratch/cartesian.log" 2>&1
   "$scratch/venv/bin/python" "$scratch/klipper/klippy/parsedump.py" \
     "$scratch/klipper/out/klipper.dict" "$scratch/cartesian.serial" \
     > "$scratch/cartesian.txt"
   ```

   Repeat with a CoreXY configuration and a delta configuration. Exercise a line purge, a blob purge, parking, mesh probing around labelled bounds, the whole-mesh fallback, timelapse parking, and the unhomed and paused refusals. Check the log for Klipper errors and the parsed output for moves, extrusion and the return to the saved position.

5. Klippy's file-output mode sets every heater's `can_extrude` true so it can emit extrusion commands. A batch run therefore cannot observe the cold-nozzle refusal. Keep that refusal covered by the model test and record it as untested by batch mode. Calls to `_TIMELAPSE_NEW_FRAME`, `HYPERLAPSE` and `TIMELAPSE_RENDER` also report an unregistered remote method unless a Klipper API client registers those methods. That log line is expected in an isolated batch run.
