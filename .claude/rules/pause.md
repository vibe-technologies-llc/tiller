---
paths:
  - "klipper/tiller-pause.cfg"
  - "crates/tiller-macros/tests/purge/pausing.rs"
  - "docs/pausing.md"
---

# Parking on pause and cancel

`klipper/tiller-pause.cfg` stands in for Klipper's `PAUSE`, `RESUME` and `CANCEL_PRINT` by `rename_existing`. How a template is written, and what
Jinja2 and `minijinja` agree on, is in `purge.md`; how it is offered in `installing.md`.

- **The base commands are `TILLER_PAUSE_BASE`, `TILLER_RESUME_BASE`, `TILLER_CANCEL_PRINT_BASE`**, since `PAUSE_BASE` and its like are Mainsail's.
- **Klipper's command comes before any move**, so a refused move can never keep a print from pausing or cancelling. On a cancel the heaters and
  the part fan are off before the nozzle moves. Nothing in `PAUSE` or `CANCEL_PRINT` raises: a setting that is none is told, and the delivered one taken.
- **`_TILLER_STEP_ASIDE` pulls, lifts and parks for both**, and holds the settings and what is remembered. It is rendered after Klipper's command, with
  the state as it then is. Settings are listed in `pause_settings`, which a test compares with the file.
- **What is remembered**: `pulled_mm` and `pulled_from`, `way_back` (X, Y and the height travelled at), `left_object`, `paused_at`. `_TILLER_FORGET_PAUSE` clears it
  at a new pause, after a resume and on a cancel. Each is written only once its move was accepted, so a refused resume can be pressed again without
  pushing twice. `way_back` is written before its move: going back is right wherever that ended.
- **Klipper's `is_paused` can be stale**: a pause pressed while idle outlives the start of a print, and Klipper then answers `PAUSE` with "already paused" and prints
  on. `paused_at` is the place in the file; a print that `print_stats` calls `printing` at another place went on. Then `CLEAR_PAUSE` comes first, and what is
  remembered does not count. A second `PAUSE` in the same line of a file still does nothing.
- **A resume goes back above the place, pushes there, and Klipper comes down** by `RESTORE_GCODE_STATE`, which ends at the very place without rounding. It refuses, before
  any move, a nozzle too cold for what was pulled, axes that are no longer homed after parking, and a `VELOCITY` that is none. What was pulled
  out of another extruder is not pushed.
- **A cancel out of a pause** passes on that filament is pulled and the height reached, so it neither pulls nor lifts twice, and still lifts if the nozzle was
  moved down meanwhile.
- **The limits**: 1 mm under the top of Z, since a mesh adds to the height, and 2 mm inside the axes or the circle, for a skew. A delta travels only below
  `cone_start_z`. A rotary delta does not report that height, but at `z` it always reaches a radius of `axis_maximum[2] - z`, so it travels
  below where that is the whole bed. Above, the nozzle stays and only filament is pulled.
- **Inside an excluded object Klipper ignores moves**, so `EXCLUDE_OBJECT_END` comes before the lift and `EXCLUDE_OBJECT_START` after the resume.
- **What is not claimed**: how tall parts are that were printed one after another; `docs/pausing.md` tells the owner. `idle_timeout` is Klipper's and the owner's.
- **Tests**: `pausing.rs` runs the macros in one another over the model of Klipper, random machines among them, and compares with the real Jinja2. The skill
  `klipper-batch` runs them in real Klipper.

**Not met yet**: a real printer.
