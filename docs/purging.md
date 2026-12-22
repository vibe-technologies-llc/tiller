# Adaptive purging

`TILLER_PURGE` primes the nozzle right beside the part about to be printed, as a line or a blob.

## Setting it up

Put `klipper/tiller-purge.cfg` beside `printer.cfg` and include it. `[exclude_object]` lets Klipper know where
the parts are:

```
[include tiller-purge.cfg]
[exclude_object]
```

Then call it in your `PRINT_START`, last, once the axes are homed and the nozzle is at temperature:

```
[gcode_macro PRINT_START]
gcode:
  M140 S{params.BED}
  G28
  M190 S{params.BED}
  M109 S{params.EXTRUDER}
  TILLER_PURGE
```

Turn on object labels in the slicer: "Label objects" in PrusaSlicer, "Exclude objects" in OrcaSlicer.
Remove the purge line you had before.

## Settings

Set them on the call, `TILLER_PURGE STYLE=blob LENGTH=40`, or for good in the `variable_` lines of the file.

| On the call | In the file | Default | What |
|---|---|---|---|
| `STYLE` | `style` | `line` | `line` or `blob` |
| `LENGTH` | `length_mm` | 30 | Filament to purge, in mm of filament |
| `FLOW` | `flow_mm3_per_s` | 12 | How fast, in mm³/s. Keep it below what your hotend melts |
| `HEIGHT` | `height_mm` | 0.8 | Nozzle height for the line, and where a blob starts |
| `MARGIN` | `margin_mm` | 10 | Gap to the part. Raise it for a wide brim or skirt |
| `BED_MARGIN` | `bed_margin_mm` | 5 | Gap to the end of the axes. Raise it if the head travels past the bed |
| `TIP_DISTANCE` | `tip_distance_mm` | 0 | Extra filament first, if it was left pulled back from the nozzle |
| `RETRACT` | `retract_mm` | 0.5 | Pulled back at the end. Set 0 if the first line starts thin |

Speeds and widths follow from these and from your nozzle and filament in `printer.cfg`. A line too long for the
bed is folded.

## Where it purges

1. Beside all labelled objects together: in front of them, or else left, right or behind, whichever has room
   first. Objects you excluded still count.
2. Without labels, beside the bounds of the first layer, if `tillerd` measured them for this very file.
3. Without either, at the front edge of the bed. It cannot tell whether a part is there.

If there is no room, it says so in the console and the print goes on without a purge. If the printer is not
homed or the nozzle is cold, it stops with a message instead.
