---
paths:
  - "klipper/**"
  - "crates/tiller-gcode/**"
  - "crates/tiller-config/**"
  - "crates/tiller-macros/**"
  - "docs/purging.md"
---

# Adaptive purging

Our own answer to KAMP: prime the nozzle right beside the part about to be printed, so the first
travel is short, the bed wears evenly and the filament is ready. Written from the idea, not from KAMP's
files.

- **It is a Klipper macro, `TILLER_PURGE`, in `klipper/tiller-purge.cfg`**, called from the owner's
  `PRINT_START` after heating. `TILLER_PARK`, `TILLER_MESH` and `TILLER_TOUCH` (with its helpers `_TILLER_TOUCH_WAIT` and
  `_TILLER_TOUCH_FINISH`) are in the same file, so there is one `[include]`.
  Everything they decide is worked out inside Klipper: calling out to `tillerd` cannot be waited for, and a print never
  depends on us.
- **Where the part is** comes from `printer.exclude_object.objects` when the slicer labelled objects, and from the
  first layer's bounds, which `tillerd` reads from the file and leaves in the macro's variables just before it starts a
  print. With both it is the box around both, since labels leave out what belongs to no object: a brim, a support. A
  labelled print started without `tillerd` has the outlines alone. Two variables hold the name and the size of the file
  they were measured from, so stale ones are not used: a print started at the printer's own display may be of another
  file, or of one sliced again under the same name. With neither, it purges at the front edge of the bed.
- **The first layer's bounds are the part's**: extruding moves without the start code and the skirt. Slicers that call a
  brim a skirt (PrusaSlicer, Cura) are told apart by their settings, and a brim counts as part. Because Cura only writes
  changed settings into `;SETTING_3` and defaults to a brim for many printers, a Cura file whose `;SETTING_3` does not
  name `adhesion_type` treats `;TYPE:SKIRT` as a skirt only when the whole first layer was read, a part was drawn on it,
  and every sampled point of `;TYPE:SKIRT` lies more than 1.5 mm outside the part's 32-direction convex hull (`Outline`);
  otherwise it counts as part. Without layer marks a layer ends where the nozzle prints higher, and a lone line narrower
  than 5 mm before that is a purge.
- **Where every object has an outline the bounds are the outlines and what they miss** (`Layer::missed_by_the_outlines`):
  a brim, raft or support, labelled or not, and any line outside every object that nothing names. An object's other lines
  never widen its outline, nor does a skirt, so a file with no brim, support or tower has exactly the
  outlines, and labels alone and labels with bounds then place the purge alike.
- **A prime tower counts for the purge and the parking and not for the mesh**, labelled or not: the nozzle must not come down
  where it will stand, and a mesh around it would stretch across the bed. No label names one, so its mark in the G-code
  (`Feature::PrimeTower`) tells it apart. `first_layer_bounds` holds it, `first_layer_bounds_without_tower` is there only for a
  file with a tower and parts on its first layer. One box is around parts and tower, so the bed between them is not purged on.
- **A first layer is read to its end, labelled or not**, up to 16 MiB past the first. Where a labelled one goes on further
  the bounds are the outlines and what was seen of the rest, never nothing: the outlines hold by themselves.
- **Of labelled parts printed one after another every first layer is looked up and read** (`later_parts.rs`), since OrcaSlicer
  draws a brim just before its part. Where one ends and the next begins is found by halving: some 6 MiB of a file of 300 with
  four parts are read, about 1 MiB more for each further part, 64 MiB at most, after which the bounds are what was seen. All
  drawn no higher than the file's first layer counts as on it, so brims, ears and supports are those drawn, for each part its own.
- **Whose place it is in the middle of a file** (`printed_part.rs`): the next label tells, as OrcaSlicer names the part on every
  layer. PrusaSlicer 2.7.3 and later name it only once, so after a whole layer without a label, or where two
  parts share a name as one file added twice does there, the outlines tell too: eight strokes within 1 mm of one and clear of
  all others. A skirt, a tower, custom code and what lies elsewhere tell nothing. Only after 256 KiB with nothing
  within an outline, as of a raft or a stretch of supports alone, does the outline count that is more than twice as near as the next.
  A part of one name with another and of fewer strokes than that is never told. It is passed over in the search, and its first layer
  is drawn on the way from the part before it, or from the first label, to the next one told or the end of the file.
  A place lower than an earlier one of the same part is another part's, whatever the outlines say. An outline is taken as its
  convex hull, since nothing else is printed by object within that.
- **A brim is never worked out from the settings.** OrcaSlicer's default, `auto_brim`, takes its width, up to 18 mm and mostly
  none, from the mesh, the filament and the speeds, and one part may have settings of its own; the file says neither.
- **What is not claimed**: where neither a label nor an outline tells within 4 MiB whose place it is, as with outlines on top of
  each other, the search ends, and supports of the parts not yet found are missed; so are those past the 64 MiB, some sixty
  large parts on. PrusaSlicer's brims are not, as it draws all of them before the first part. Where one object has no
  outline no later part is looked for.
- **No bounds rather than wrong ones**: unlabelled parts printed one after another, or an unlabelled first
  layer longer than is read, give none, and the macro purges at the bed's edge.
- **Settings are `[purge]` in `tiller.toml`, or the `variable_` lines of the installed file for what `[purge]` leaves
  out**, written into the macro's variables; a parameter on the call wins over them. Amounts are lengths of filament and flows in mm³/s, so a nozzle or filament
  change needs no retuning; the feed rate follows from them.
- **It never leaves the bed or crosses the part.** The front of the part is tried first, then left,
  right and back; every candidate is held inside `axis_minimum`/`axis_maximum`, or the circle within them, less
  `bed_margin_mm`. Where none fits it says so in the console and does not purge. An excluded object is still
  part of the plate. One object without an outline makes the labels incomplete: the measured bounds complete them, or
  the front edge is used if it is clear of the outlines there are.
- **It refuses to extrude cold or unhomed** in words, before moving, and does nothing during a paused print, where the
  head would come down beside a part that may be tall. Parking and probing refuse then too. Klipper keeps `is_paused`
  from a pause pressed while idle, and right after a `PAUSE` in a file nothing else tells the two apart, so both are
  refused, and the words name `CLEAR_PAUSE`. They do not where `print_stats` says `paused`: there it would lose the pause.
- **It leaves the G-code state as it found it**: `SAVE_GCODE_STATE` and `RESTORE_GCODE_STATE` around
  everything, extruder mode included. `M220 S100` and `M221 S100` in between make the flow and the amount those
  asked for, and are undone by the restore. A move Klipper itself refuses ends the script before the restore.
- **Everything is decided before the first move**, since Klipper renders the whole template first. Refusals raise,
  which ends the print; having no room only speaks, and the print goes on.
- **Coordinates are the G-code's.** The machine's limits are shifted by `position - gcode_position`, so an offset,
  a tool change or a `G92` moves the bed and not the purge.
- **Klipper's extruder limits shape it.** A bead stays under `max_extrude_cross_section`, so the default needs no
  setting raised; a line that gets too long for the bed is folded, ending on the pass nearest the part. A push in
  one place is cut to `max_extrude_only_distance`. A blob's feed rate is its Z speed, as Klipper takes F over the
  distance moved.
- **A delta comes down to `cone_start_z` before it travels**; above it the circle narrows. A rotary delta does not
  report that height, so it comes all the way down first.
- **It ends pulled back by `retract_mm`**, with plain E moves, never `G10`/`G11`.
- **`TILLER_PARK` is `TILLER_PURGE ONLY_PARK=1`** with its own parameters passed on, so both place by the same lines:
  Klipper has no other way to share a template. It needs no heat, travels as the purge does, comes down to 2 mm above
  the purge's height over its first point. `ONLY_PARK` comes first, since a comment on the call would swallow what
  follows it.
- **`TILLER_MESH` finds the part as the purge does**, in a copy of those lines, and reads the measured bounds from
  `printer["gcode_macro TILLER_PURGE"]`, those without the tower where there are any; it has no variables. Its margin is
  `[bed_mesh] adaptive_margin`, or `MARGIN`. When `touch_before_mesh` is on (or `TOUCH=1`), it calls `TILLER_TOUCH` right
  before `BED_MESH_CALIBRATE`; `TOUCH=0` overrides it off, and off sends the same script to the byte as without it.
- **`TILLER_TOUCH` homes Z by touch for both Cartographer generations**: `[cartographer]` (`CARTOGRAPHER_TOUCH_HOME`,
  calibrated when `printer.cartographer.touch.current_model` is neither empty nor `'none'`, limit
  `[cartographer touch]` `unsafe_max_touch_temperature`) and `[scanner]` (`CARTOGRAPHER_TOUCH`, calibrated when
  `[scanner]` `mode`, or deprecated `calibration_method`, is `'touch'`, limit `scanner_touch_max_temp`). The limit is
  always capped at 150 °C, with one degree more for a nozzle held right at it, which wobbles (the plugins allow 2 and 5). It refuses a paused print or unhomed X/Y. No probe, an uncalibrated probe, another hot extruder
  or a cooling timeout skips with one `TILLER_TOUCH:` line, restores the target and lets the print go on. A cold nozzle stays
  cold and a target is never raised above what it was. Cooling uses a flat sequence of 150 calls to `_TILLER_TOUCH_WAIT`
  (2 s `G4 P2000` + `M400` each, 5 minutes at most, no `delayed_gcode` timer so cancel, stop or restart leaves nothing
  acting later) followed by `_TILLER_TOUCH_FINISH`, which re-reads the temperature, runs the touch when cool (2 °C below
  the limit when the target was lowered), and restores the target (with `TEMPERATURE_WAIT` only if it had been reached
  within 2 °C). The target cannot be restored before `CARTOGRAPHER_TOUCH_HOME` because `cartographer3d-plugin` checks
  `max(temperature, target) > max_temp + 2`, so a plugin refusal during the touch aborts with the target left at the lowered
  value.
- **A probe's plugin stays the driver, ours is the layer above it**, by the owner's ruling (Cartographer, `mesh/probe.rs` in `tiller-client`): nothing of ours runs inside
  Klipper but macros. Names, parameters and printed lines are read from the plugin's source, not from its documentation, which is ahead of its releases.
- **The mesh covers the brim and the supports too**: they are what the first layer has to hold on to, and past its edge
  Klipper only carries the last height on.
- **Labels on a rectangular mesh go to `ADAPTIVE=1`**, which leaves the profiles alone. Otherwise the area is passed, as
  profile `tiller_part` so that `default` is not overwritten: for measured bounds that reach past the labels or stand
  alone, and for an offset, neither of which `ADAPTIVE` knows, and for every round mesh, where it ignores `mesh_origin`.
- **What would make Klipper refuse or fall over is answered with the whole mesh**, since a failed calibration has already
  cleared the old one: an outline that is missing or no number, points under 1 mm apart, a circle that does not
  fit, an area inside a faulty region, or a round mesh on `[cartographer]`, whose scan command ignores `MESH_RADIUS`,
  `MESH_ORIGIN` and `ROUND_PROBE_COUNT`. Under 10 mm a part is given more margin.
- **A round mesh is spaced in half millimetres.** Klipper adds up the rows in floating point, and drops the last one, then
  fails after probing, when rounding puts it outside the radius.
- **What `tillerd` writes**: the keys of `[purge]` are the names of the variables, one to one, and tests hold the
  defaults and the ranges equal (`PurgeSection::numbers`). A number outside its range is refused when `tiller.toml` is
  loaded, since in the macro it would end the print. `bounds_minimum` and `bounds_maximum` are `[x,y]`, as are the
  two `_without_tower`, which are `[]` where the others hold for the mesh too; `bounds_file` is
  what `print_stats.filename` will say and `bounds_file_size` what `virtual_sdcard.file_size` will.
- **What `[purge]` does not write is the installed file's** (`purge_as_installed`), read from `configfile.config` at every start and not
  from the variables, which hold what the last start handed over. Klipper too slow to tell leaves them as they are. A value
  out of range counts as unwritten, and then the default holds. So KAMP's settings, which are put into that file (`installing.md`),
  hold for every print, though `tiller.toml` may be root's.
- **`handover` in `tiller-macros` builds it, as one script**, which Klipper ends at the first refusal: `bounds_file` is
  emptied first and written last, so whatever fails between leaves no bounds rather than another file's. A file
  without bounds only empties it. A variable the installed copy lacks is left out, and all the bounds with one of theirs,
  except the two `_without_tower`: an older copy gets the bounds with the tower, purges clear of it and probes around it too.
- **`print/purge.rs` in the server sends it in the same step as the start, right before it and as a call of its own**,
  waiting for no answer. Klipper runs scripts in the order they come, so the macro has it before the file begins, and
  a refusal or a missing macro never touches the start. The bounds are looked up before the start's last question, only
  in what is already stored, for at most `Limits::find_bounds_for_a_start`. The console is not told.
- **A text is written as a Python literal in plain ASCII** (`Literal`), everything unusual escaped: `VALUE` goes through
  `shlex` and `ast.literal_eval`, and an older Klipper cuts the line at a `#`, `;` or `*` even inside quotes. Numbers
  come from typed values, and one that is not finite is not written.
- **Only what Jinja2 and `minijinja` agree on goes into a template**: `|float(-1.0)` so that text is refused by both,
  `namespace` to carry a value out of a loop, `"%.3f"|format()` for every number, no unary minus before `**`, no
  `break`. A `#` or `;` anywhere would start a comment for Klipper.
- **Tests** (`crates/tiller-macros/tests/purge`): `klipper.rs` runs the moves as Klipper would, with its refusals, and
  `bed_mesh.rs` generates the points Klipper would probe; `soundness.rs` holds bed, part, amount, flow and state over
  random printers, with brims past the labels too, `parking.rs` that the park ends where the purge starts, `meshing.rs`
  that the mesh covers the part; `brims.rs` and `towers.rs` render with what `tiller-gcode` reads from a file,
  parts printed by object among them;
  `handover.rs` runs what `tillerd` writes in the simulator and renders with the variables it leaves;
  `jinja2.rs` compares with the real Jinja2 and passes with a word on stderr where Python has none.
