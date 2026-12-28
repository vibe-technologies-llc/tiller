---
paths:
  - "klipper/**"
  - "crates/tiller-macros/src/**"
  - "crates/tiller-macros/tests/purge/installing.rs"
  - "crates/tiller-protocol/src/calls/macros.rs"
  - "crates/tiller-files/src/rewrite.rs"
  - "crates/tiller-server/src/klippers_config.rs"
  - "crates/tiller-server/src/components/macros.rs"
---

# Putting the macros into Klipper's configuration

Klipper's configuration is the owner's. `tillerd` says how it stands and, asked to, changes it once, as shown.

- **Two calls.** `tiller.macros.look` only reads: how each macro file and each section we need stands, KAMP's settings, the
  owner's `PRINT_START` with our lines in it, the steps on offer and the change they make, line by line. `tiller.macros.set_up` takes
  the steps and the `token` of what was shown, and works all of it out again: another token, and nothing is written and the new
  state is the answer (`is_done: false`). The token covers the chosen steps and every changed file whole, before and after.
- **Nothing runs by itself**, neither at the start nor with an update of `tillerd`. A step that would lose an owner's edit has
  `needs_a_yes` and is never chosen beforehand. A step that cannot be done carries `refused`, and asking for it changes nothing.
- **`Plan` in `tiller-macros` decides, without a disk.** It reads through the trait `ConfigFolder`, so its tests have a folder in
  memory; `components/macros.rs` gives it the root `config`, with its refusals for links, read-only places and size.
- **Klipper's files are read as Klipper reads them** (`klipper_config/`): `configparser` with Klipper's own ways of cutting
  comments, values that go on, `[include]` with Python's `glob`, relative to the file that includes. It was compared with Klipper's
  `configfile.py` over thousands of random files. Bytes that are no UTF-8 are a fault that is told.
  `ConfigText` uses `tiller_gcode::language::ConfigState` for the lines, shared with the editor. Following includes stays here.
  The first hundred faults are told, then that there are more: every one becomes a note in the app, and a file of junk has one per line.
- **What cannot be read is never taken for missing.** An include that leads outside, is refused or too large hides sections
  (`ConfigFault::hides_sections`). Then `configfile.config`, what Klipper loaded, tells what is there; without Klipper it is
  `out_of_sight` and nothing is offered. An include that is merely not there hides nothing, and Klipper does not start with it.
- **What Klipper would refuse, or mix up, is not written.** No step where our macros are defined twice or among others. No section that
  is there through any include. No section whose module `klippy/extras` lacks, as in an older Klipper. No `path` for
  `[virtual_sdcard]` that a `#`, a `;` or a line break would cut.
- **The owner's text stays byte for byte**: line endings, comments, order, and the `#*#` block, which stays last. An
  `[include]` goes below the last one there is, else with the sections before that block. A last line without an end gets one.
- **A version is known by its mark**, since a comment in the file is not ours to write: the SHA-256 of the file without the values
  of its settings, line endings and trailing blanks. So a copy with other `variable_` values is not an edited one. **A change to a
  file of `klipper/` appends its mark to `versions` in `setup/shipped.rs`**, and never takes one out; a test fails until it does and
  names it. Older marks tell an older copy, which is updated, from an edited one, which asks.
- **`SHIPPED` is the list of files**, each with its settings and marks. A replaced copy keeps the values of its settings.
- **A file with `needed_only_to` is optional**: offered with what it is for, never ticked beforehand, and its absence is no lack
  (`MacrosStanding::is_optional`). `tiller-timelapse.cfg` is one. It has no settings to keep, since `tillerd` hands over every
  value of it (`timelapse.md`), so a `variable_` changed by hand there makes an edited copy.
- **`tiller-pause.cfg` is another optional one**, with settings that stay (`pause.md`). It has `known_by`, the macro only our file has: where `PAUSE`, `RESUME` or
  `CANCEL_PRINT` is there without it, in a file or only loaded, that is the owner's, never an edited copy of ours. One alone is enough: its step is
  there and `refused`, with the file and the names, and the standing is `AmongOthers`. No state of its own, since an older app could not read it.
- **`needs_section` is what Klipper does not start without.** Putting the file in place chooses that section too, ticked or not, and says so; where
  the section cannot be added, the file is refused.
- **Both apps have the page for it** (`apps.md`, "Setting up Klipper").
- **KAMP's settings go into the `variable_` lines of the installed file**, not into `tiller.toml`, which may be root's (`purge.md`
  says how the two relate). What has no counterpart, or lies outside our range, is said. KAMP's own files are left as they are.
- **`PRINT_START` or `START_PRINT` is never written by us.** Its lines are only shown, in the owner's own macro where it can be read.
- **Klipper starts with a whole configuration at any moment.** `Files::rewrite` writes every new file beside the old one first, so a
  full disk changes nothing; looks once more whether a file is still as shown; then puts in place the copies, the
  macro files and last the file with the `[include]`. The copy is a second file, so the owner's is never away.
- **Every file replaced leaves a copy**, `printer-<date>_<time>.cfg` as `SAVE_CONFIG` names them. Where an `[include]` with a pattern
  would read that too, it gets another name (`name_of_the_copy`), or Klipper would have every macro twice.
- **Changing it during a print is allowed**: Klipper reads its configuration only as it starts. Restarting is `printer.restart` with
  its refusals; `needs_a_restart` compares what is written with what Klipper loaded.
- **Klipper's `config_file` counts only inside the root `config`.** One elsewhere, as in a second instance, is said and nothing is
  offered. While Klipper is away it is `printer.cfg`.
