---
paths:
  - "crates/tiller-gcode/src/check.rs"
  - "crates/tiller-gcode/src/check/**"
  - "crates/tiller-gcode/tests/check/**"
  - "crates/tiller-macros/tests/purge/checked.rs"
---

# Checking G-code before it runs

`tiller_gcode::check` reads a file or a macro and says what Klipper would refuse and what could do harm. It draws nothing,
keeps nothing and sends nothing. `check_file` takes a reader, `Checker` takes pieces, `check_macro` a macro.

| Module | What |
|---|---|
| `limits.rs`, `printer.rs` | What this printer allows and knows, out of `configfile.settings`, `gcode/help` and the `gcode` object |
| `reading.rs`, `blocks.rs` | What Klipper cannot read, and templates that do not close |
| `dry_run.rs`, `dry_run/` | What the lines do: place, homing, filament, heat, what is printed |
| `reach.rs` | What a macro may touch, read out of its text without rendering it |
| `problem.rs`, `wording.rs` | One variant per thing that is wrong, and the words for a person |
| `checks.rs`, `own_tests.rs` | What can be switched off, and the owner's own tests |
| `macros.rs`, `rendering.rs` | A macro read plainly, and tried out |
| `report.rs` | What was found, what was looked at and what was not |

## What it says

- **It never calls anything safe.** A report says what was checked, what was not and why, and that Klipper has the last word.
  A test looks for the word. Nothing here changes what may be sent to a printer.
- **No false alarm out of not knowing.** What is not known is not reported, and what depends on something unseen is
  `Possible`. A file without `G28` only *may* move before homing, since somebody may have homed.
- **Severity is what happens, certainty is how sure that is.** Klipper refuses or the print ends, it can do harm, or it is
  worth a look. `CanHarm` is for what Klipper carries out without a word, so a refusal is not in it.
- **Klipper's source is the truth**: `gcode_move`, `toolhead`, `kinematics/`, `extruder`, `heaters`, `gcode_arcs`,
  `virtual_sdcard`. It is GPL and is not copied.
- **The same thing again is counted**, with the first place and the worst value. At most 200 different ones are kept.
- **A check that is switched off stays in the report** as switched off, and one without limits as not checked.
- What slicers always write and Klipper can do without (`M201`, `M205`, `T0`) is `dispensable` in the reference and not told.

## The dry run

- **One pass, and what is held does not grow with the file**: a line of at most 64 KiB, the state, and a grid of 4 mm
  cells with the height of what is printed. 100 MB take 6 to 8 seconds on a desktop.
- **A macro makes unknown what it may touch.** `reach.rs` follows its text, and the macros it calls, to heat and motion; a
  template in the place of a name, or a macro without a text, may touch everything. `RESPOND` alone touches nothing.
  After a macro that moves, places count as if offsets and `G90` were as before, and every finding about them is `Possible`; how
  filament is counted stays unknown until `M82` or `M83`.
- **An instruction a macro replaces is checked as Klipper's, as `Possible`**, then its macro's reach is forgotten.
- **The last line of a file has to end with a line break**, or Klipper never carries it out. It is not in the dry run either.
- **Heat left on is worth a look**, since Klipper turns it off when idle. Where that takes over two hours it can do harm.
- **A travel scrapes the bed below 0.05 mm**, not at the height of a first layer: every slicer travels there.
- **Running into the print is always `Possible`**: the grid is coarse, and nothing is known about the shape of the head.
- **A hotend's fan is known by its name only**, for `SET_FAN_SPEED` and `SET_PIN`; `heater_fan` cannot be switched by a file.
  The part fan is not checked: no section says when it matters.
- **Top speed and acceleration are different.** Klipper holds a move to `max_velocity`, but takes `M204` and
  `SET_VELOCITY_LIMIT` as they are. Both are worth a look. The slower limit of Z is not checked: slicers ask for more all the time.

## Macros

- **Two passes.** Each statement on its own as it stands, with nothing known before it; then, if there is a `Rendering`, the
  whole as it comes out, whose findings are `Possible` and told at the line they were written in.
- **`Rendering` is plain data**, so an app may get it from elsewhere. `render_macro` makes it with `minijinja`, behind the feature
  `rendering`: no parameters, the macro's own variables, a pretend printer that is homed, hot and idle.
- **The website does not render.** `minijinja` would add 540 KB to its wasm, 200 KB as sent. The checks without it add 170 KB
  and 70 KB. No binary turns the feature on so far; the tests of `tiller-macros` do.
- **What is undefined stops the rendering** instead of leaving a hole in a line, and then only what stands plainly is checked and
  the report says why. What `minijinja` cannot read is only possibly broken: Jinja2 may.
- **The steps of a template are limited, its memory is not.** Render only what the printer's owner wrote.
- `gcode` for `check_macro` and `render_macro` is the text as Klipper has it or as the configuration has it, comments included.

## Tests

- `tests/check/reading.rs` and `dry_run.rs` are tables: for each check a text that sets it off, as it is told, and a near one
  that does not. A new check gets a row in each direction.
- `fixtures.rs` holds what is told about every slicer's fixture, all of it true, and that nothing of it is harmful.
  `tiller-macros`' `checked.rs` holds that for our own macros.
- `properties.rs`: nothing panics, a formatted file has the same findings, and the pieces a file comes in do not matter.
