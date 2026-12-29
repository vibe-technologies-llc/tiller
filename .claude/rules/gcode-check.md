---
paths:
  - "crates/tiller-gcode/src/check.rs"
  - "crates/tiller-gcode/src/check/**"
  - "crates/tiller-gcode/tests/gcode/check/**"
  - "crates/tiller-macros/tests/purge/checked.rs"
  - "crates/tiller-server/src/apart.rs"
  - "crates/tiller-server/src/apart/**"
  - "crates/tiller-server/src/checks.rs"
  - "crates/tiller-server/src/checks/**"
  - "crates/tiller-server/src/components/files/checks.rs"
  - "crates/tiller-server/src/components/macros/**"
  - "crates/tiller-client/src/file_check.rs"
  - "crates/tiller-client/src/file_check/**"
  - "crates/tiller-client/src/session/checking.rs"
  - "crates/tiller-web/src/pages/files/check.rs"
  - "crates/tiller-desktop/src/ui/pages/files/check.rs"
---

# Checking G-code before it runs

`tiller_gcode::check` reads a file or a macro and says what Klipper would refuse and what could do harm. It draws nothing,
keeps nothing and sends nothing. `check_file` takes a reader, `Checker` takes pieces, `check_macro` a macro,
`check_lines` lines each on its own, as an editor has them while somebody types.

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
- **Cartographer and legacy Scanner commands** that move or probe are in `LOWERS_THE_HEAD` (and single-place ones in `AT_ONE_PLACE`),
  and `CARTOGRAPHER_TEMPERATURE_CALIBRATE` also forgets heat. Missing `[cartographer]` or `[scanner]` reports `MissingSection`.
- **Heat left on is worth a look**, since Klipper turns it off when idle. Where that takes over two hours it can do harm.
- **A travel scrapes the bed below 0.05 mm**, not at the height of a first layer: every slicer travels there.
- **Running into the print is always `Possible`**: the grid is coarse, and nothing is known about the shape of the head.
- **A hotend's fan is known by its name only**, for `SET_FAN_SPEED` and `SET_PIN`; `heater_fan` cannot be switched by a file.
  The part fan is not checked: no section says when it matters.
- **Top speed and acceleration are different.** Klipper holds a move to `max_velocity`, but takes `M204` and
  `SET_VELOCITY_LIMIT` as they are. Both are worth a look. The slower limit of Z is not checked: slicers ask for more all the time.

## Macros

- **`MacroReader` is the first pass in steps.** Give `line` the original line number and byte offset. `end_macro` closes open blocks and resets
  the template state between bodies in a configuration. `finish` returns the findings and how many were left out.

- **Two passes.** Each statement on its own as it stands, with nothing known before it; then, if there is a `Rendering`, the
  whole as it comes out, whose findings are `Possible` and told at the line they were written in.
- **In the whole, a `G90` of the macro's own counts its places from the printer's origin** unless the macro itself moved that with `G92`, since
  a macro that parks seldom homes. An offset may be in force, which is why it is only `Possible`. Without a `G90` or `G28` of its own nothing is told of its
  places: whoever called it may have said `G91`.
- **`Rendering` is plain data**, so an app may get it from elsewhere. `render_macro` makes it with `minijinja`, behind the feature
  `rendering`: no parameters, the macro's own variables, a pretend printer that is homed, hot and idle.
- **The website does not render.** `minijinja` would add 540 KB to its wasm, 200 KB as sent. The checks without it add 170 KB
  and 70 KB. `tillerd` alone turns the feature on and tries a macro out for whoever asks (`tiller.macros.try_out`); so do the tests of
  `tiller-macros`. The editor of both apps asks for it and checks what comes back itself (`editor.md`).
- **What is undefined stops the rendering** instead of leaving a hole in a line, and then only what stands plainly is checked and
  the report says why. What `minijinja` cannot read is only possibly broken: Jinja2 may.
- **The steps of a template are limited, its memory is not.** Whoever renders bounds the memory from outside, as `tillerd` does
  below, or renders only what the printer's owner wrote.
- **`check_lines` knows nothing before a line**, as the first pass over a macro does, so it tells only what is wrong wherever the line stands, and every place of it.
- `gcode` for `check_macro` and `render_macro` is the text as Klipper has it or as the configuration has it, comments included.

## In `tillerd`

- **`VERSION` in `check.rs` is raised with every change of what the checks say of a file**, or files keep the report of the older ones. What is said of
  a macro is kept nowhere.
- **Files and macros are checked in a program of its own** (`apart.rs`): `tillerd` itself with the hidden `--work-apart`, which reads an
  errand on its standard input, a line of JSON and then the file, and answers with JSON. A template that fills the memory, or a
  fault of the checker, ends that program and not `tillerd`. `main.rs` turns to it before anything else: no store, no
  configuration, no socket, no D-Bus, no log. A test holds that.
- **It bounds itself first**: 64 MiB of data (`RLIMIT_DATA`), the lowest priority, no core dump, and it ends with `tillerd`. `Limits` holds the
  time for a file and for a macro and the length of an answer. What ended it is an `ApartError`, told in words.
- **Its group gets the lowest priority too**, which the kernel does for one group in 100 ms, whoever asks. Refused, a thread with a small stack
  asks again while the work goes on. The group is opened before the program stops being dumpable, or it could not be written later.
- **It is started from `/proc/self/exe`**, which is still the running version after a package replaced the file. A `Host` without its own
  program (`Host::new`) checks nothing; a test gives it one with `with_own_program`.
- **A file is checked after its metadata is kept**, one at a time, the one asked about last first, so neither the metadata nor the answer
  to an upload waits. Checked unasked are files that arrive or change, and the newest `Limits::newest_files_checked_unasked` when
  the configuration or the `Tests` changed or a look-over read something. An older file is checked once somebody asks about it: hundreds of
  them would keep a Pi busy for hours.
- **Not while a print is on**, ours or another's on this host: Klipper needs the processor for its timing, and reading the card
  competes with the print's own file. A check that is under way is ended as soon as a print begins and done again from the start.
- **What is switched off and the owner's own tests count for files and macros alike.** They are kept in the database, namespace `tiller_settings`,
  key `checks`, and `Tests::kept` is the one reader of them, for the apps too. It passes over what it cannot read. `tillerd` reads them at the start
  and after every write to that namespace and every restore (`checks.rs`, `checks/kept.rs`), and hands them to the program apart in the errand.
- **A report counts for three things**: the file (its record's uuid), the checker's `VERSION`, and the fingerprint of what the checks judge by:
  what they read out of the configuration (`Printer`) and the `Tests`. So a changed PID value checks nothing anew, a new macro, a shorter axis or a
  new test does. With nothing switched off and no test it is the fingerprint of the `Printer` alone, so reports of before `Tests` counted still do.
  The configuration is read from Klipper each time it gets ready; while it is away the last one known counts.
- **A check that failed is kept in memory only** and not tried again until the file, the configuration or the `Tests` change, or `tillerd` restarts.
- **`tiller.files.check` answers the report or how it stands** (`CheckStanding`), and asking puts the file in line.
  `notify_tiller_file_checked` says that one is done, without the report. A missing file is a 400: a 404 becomes "method not found", by
  which an app knows a server without checks.
- **Nothing found ever keeps a print from starting**, in `tillerd` or in an app.

## In the question before a print

- **`Session::press` on `Action::Start` looks the check up**, where the component `tiller` is, and the question carries it
  (`file_check.rs`): the three worst with their lines, "and N more", or in words that nothing was found, or that it was not checked and why.
  A server without the call, a stock Moonraker above all, is not spoken of.
- **`Question::is_provisional` while that answer is awaited**, a moment as a rule. Only then may an app put the new question in the place
  of the one shown. What is found later, or changes, is asked anew at the yes, as with any question (`apps.md`): a text must not
  change under a finger. The yes is taken without the answer too, since no print waits for a check.

## On the page of a file

- **`ShownCheck` is the whole report as both apps draw it**: how it stands, the findings in groups by what happens, the worst first, each with its
  first line, how often, the explanation (without the backticks a terminal gets) and what mends it, then what was looked at and what was not. Its words, its order and the names of the
  groups are those of the question, from the same functions, so the two never differ.
- **`FollowedCheck` in the session is the one file whose page is open** (`Session::read_check`), apart from the one of the question, which goes
  with Klipper. An answer to either is taken by both. It is asked again when the check is done, the file changes or Klipper gets ready, and after a
  reconnect; what was known stays shown until the answer, except of a file that changed.
- **A check still to come is looked up again after 2 s, then ever more seldom, up to a minute**, since nobody announces that a check has begun or
  was put back for a print.
- **More than ten findings of a kind are folded**, and so is what was looked at. An icon and words tell the severity, the colour only repeats it.
- **The card is left out where the server has no checks**, for a `.ufp`, and for what is no G-code.
- The assistant reads the same through `check_file` (`assistant.md`).

## Tests

- `tests/check/reading.rs` and `dry_run.rs` are tables: for each check a text that sets it off, as it is told, and a near one
  that does not. A new check gets a row in each direction.
- `fixtures.rs` holds what is told about every slicer's fixture, all of it true, and that nothing of it is harmful.
  `tiller-macros`' `checked.rs` holds that for our own macros.
- `properties.rs`: nothing panics, a formatted file has the same findings, and the pieces a file comes in do not matter.
