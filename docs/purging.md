# Adaptive purging

Three macros that keep the start of a print close to the part:

- `TILLER_PURGE` primes the nozzle right beside the part about to be printed, as a line or a blob.
- `TILLER_PARK` waits for the nozzle's temperature where that purge will start, so it drips there and not on the way.
- `TILLER_MESH` probes the bed only where the part will be.

## Setting it up

Put `klipper/tiller-purge.cfg` beside `printer.cfg` and include it; all three are in it. `[exclude_object]` lets
Klipper know where the parts are:

```
[include tiller-purge.cfg]
[exclude_object]
```

Then call them in your `PRINT_START`, once the axes are homed: the mesh when the bed is warm, the parking just before
the last wait, and the purge last, with the nozzle at temperature. Leave out what you do not want.

```
[gcode_macro PRINT_START]
gcode:
  M140 S{params.BED}
  G28
  M190 S{params.BED}
  TILLER_MESH
  TILLER_PARK
  M109 S{params.EXTRUDER}
  TILLER_PURGE
```

Turn on object labels in the slicer: "Label objects" in PrusaSlicer, "Exclude objects" in OrcaSlicer. A file without
them is purged beside its part as well if `tillerd` starts the print.
Remove the purge line and the `BED_MESH_CALIBRATE` you had before.

## Settings

Set them on the call, `TILLER_PURGE STYLE=blob LENGTH=40`, or for good in `tiller.toml`:

```toml
[purge]
style = "blob"
length_mm = 40
```

| On the call | In `[purge]` | Default | From, to | What |
|---|---|---|---|---|
| `STYLE` | `style` | `line` | | `line` or `blob` |
| `LENGTH` | `length_mm` | 30 | 0.1, 1000 | Filament to purge, in mm of filament |
| `FLOW` | `flow_mm3_per_s` | 12 | 0.1, 200 | How fast, in mm³/s. Keep it below what your hotend melts |
| `HEIGHT` | `height_mm` | 0.8 | 0.05, 5 | Nozzle height for the line, and where a blob starts |
| `MARGIN` | `margin_mm` | 10 | 0, 1000 | Gap to the part, its brim and its supports. Raise it for a skirt further out |
| `BED_MARGIN` | `bed_margin_mm` | 5 | 0, 1000 | Gap to the end of the axes. Raise it if the head travels past the bed |
| `TIP_DISTANCE` | `tip_distance_mm` | 0 | 0, 1000 | Extra filament first, if it was left pulled back from the nozzle |
| `RETRACT` | `retract_mm` | 0.5 | 0, 10 | Pulled back at the end. Set 0 if the first line starts thin |

`tillerd` hands all of `[purge]` to the macro each time it starts a print, the defaults for what you did not write
included, and the macro keeps it until Klipper restarts. So the `variable_` lines of the macro's file, which have the
same names, count only for prints started without `tillerd`, such as at the printer's own display. `tillerd` does not
start with a number outside its range, and says which one.

Speeds and widths follow from these and from your nozzle and filament in `printer.cfg`. A line too long for the
bed is folded.

## Where it purges

1. Beside all labelled objects together: in front of them, or else left, right or behind, whichever has room
   first. Objects you excluded still count. So does a brim or a support that reaches further than the objects, if
   `tillerd` starts the print: labels say nothing of those, and `tillerd` measures them. For a print started at the
   printer's own display, raise `MARGIN` instead. The same goes for a prime tower. A skirt does not count. One thing
   can be missed in a large file that prints its parts one after another: the supports of parts `tillerd` cannot find
   without reading all of it, because their outlines lie on top of each other or there are more than about sixty.
2. Without labels, beside the bounds of the first layer. `tillerd` measures them in every file it finds and hands
   them to the macro when it starts the print, from any app or slicer. Files that print unlabelled parts one after
   another have none.
3. Without either, at the front edge of the bed. It cannot tell whether a part is there.

If there is no room, it says so in the console and the print goes on without a purge. If the printer is not
homed, the nozzle is cold or a print is paused, it stops with a message instead. To push out filament during a pause,
after changing it for example, extrude where the nozzle is parked.

If it says that a print is paused and none is, somebody pressed pause while the printer was idle, and Klipper still
remembers it. Send `CLEAR_PAUSE`, then start the print again. Do not send it while a print really is paused: it could
not be resumed any more.

## Parking

`TILLER_PARK` moves the nozzle above the spot where `TILLER_PURGE` will start, 2 mm higher than the purge begins. The
nozzle may be cold. It takes the same settings: what you set in `[purge]` holds for both, and what you
write on the call of one belongs on the call of the other too, or they may choose different places.

If there is no room for a purge, the nozzle stays where it is. During a paused print it refuses to move.

## The mesh

`TILLER_MESH` runs Klipper's `BED_MESH_CALIBRATE` over the area of the part, with fewer points for a smaller part. It
needs a `[bed_mesh]` section and never probes outside the mesh configured there. The part is found as for the purge,
brim and supports included. A prime tower is left out, since it would stretch the mesh across the bed. A copy of
`tiller-purge.cfg` from before it could do that probes around the tower too, until you put the current one in its place.

Set the gap probed around the part with `adaptive_margin` in `[bed_mesh]`, or on the call: `TILLER_MESH MARGIN=5`.

It probes the whole mesh, and says why, when it does not know where the part is, when the part lies too near the edge of
the mesh, or when a `faulty_region` is in the way. Your saved `default` mesh is replaced only then, as by
`BED_MESH_CALIBRATE` itself; a mesh of one part is not saved, or goes into a profile named `tiller_part`.

If the printer is not homed, or a print is paused, it stops with a message; `CLEAR_PAUSE` helps here too when no print is
paused.
