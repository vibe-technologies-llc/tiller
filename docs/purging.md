# Adaptive purging

Three macros that keep the start of a print close to the part:

- `TILLER_PURGE` primes the nozzle right beside the part about to be printed, as a line or a blob.
- `TILLER_PARK` waits for the nozzle's temperature where that purge will start, so it drips there and not on the way.
- `TILLER_MESH` probes the bed only where the part will be.
- `TILLER_TOUCH` homes Z by touching the bed with a Cartographer probe, cooling the nozzle first when needed.

## Setting it up

`tillerd` can do it for you, from the apps or as below, or you do it by hand: put `klipper/tiller-purge.cfg` beside `printer.cfg` and include
it; all three are in it. `[exclude_object]` lets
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

### Letting `tillerd` do it

In the app or the website open Machine, then "Set up Klipper". The dashboard points there while something is missing. The page says what your
configuration lacks and shows each line that would put it right. Take a step out or add one, press "Change the
configuration", then "Restart Klipper". Last, copy the lines for your `PRINT_START` and put them in yourself.

Without an app two calls do the same. The first changes nothing. It says what is missing, which steps would put it right, each line
they would change, and what to write into your `PRINT_START`:

```
curl http://printer/tiller/macros/look
```

The second does what you were shown. Give it the `token` from the first and the steps you want of those listed:

```
curl -X POST http://printer/tiller/macros/set_up -H 'Content-Type: application/json' -d '{
  "token": "...",
  "steps": [
    {"kind": "put_in_place", "name": "tiller-purge.cfg"},
    {"kind": "add_section", "name": "exclude_object"}
  ]
}'
```

Then restart Klipper. For other steps than those already chosen, look again with them, `{"steps": [...]}` sent to the first
address, and use the token that comes back.

- It also adds `[virtual_sdcard]`, `[pause_resume]` and `[display_status]` if nothing you include has them.
- A file is changed only when you ask, and never if it changed since you looked. The old one stays beside it, as
  `printer-20260131_101500.cfg`.
- A newer version of the macros keeps your `variable_` lines. A copy you changed otherwise is replaced only if you ask for
  exactly that, `replace_edited`, and what you had stays beside it.
- Your `PRINT_START` is yours: you get the lines to write, and write them yourself.

### Coming from KAMP

The page, or the first call, lists what is in `KAMP_Settings.cfg` and what becomes of each value. The step for KAMP's settings,
`take_kamp_settings` in a call, writes the amount, the
flow, the height, the margin and the tip distance into the `variable_` lines of `tiller-purge.cfg`, and a blob if you purge
with `VORON_PURGE`. `variable_mesh_margin` is `adaptive_margin` in `[bed_mesh]`, which you set yourself. Take KAMP's `[include]`
lines out once your `PRINT_START` calls ours, above all `Adaptive_Meshing.cfg`, which replaces the `BED_MESH_CALIBRATE` that
`TILLER_MESH` calls.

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
| `TOUCH` (on `TILLER_MESH`) | `touch_before_mesh` | `false` | `0` or `1` | Run `TILLER_TOUCH` right before the mesh |

The `variable_` lines of `tiller-purge.cfg` have the same names and are the other place to set them for good, after a restart
of Klipper. `[purge]` wins over them: `tillerd` hands the macro what is written there each time it starts a print, and what
the file says for the rest. A print started without `tillerd`, such as at the printer's own display after Klipper restarted, has the
file's alone. `tillerd` does not start with a number outside its range in `[purge]`, and says which one; one in the
file that is out of range counts as the default.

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

## Homing by touch

`TILLER_TOUCH` homes Z with a Cartographer probe before the mesh, with a nozzle cool enough not to mark the bed, once
any levelling (`QUAD_GANTRY_LEVEL`, `Z_TILT_ADJUST`) has already run. It works with both `[cartographer]`
(`CARTOGRAPHER_TOUCH_HOME`) and the older `[scanner]` (`CARTOGRAPHER_TOUCH`).

It is off by default. Turn it on for every `TILLER_MESH` in `tiller.toml`:

```toml
[purge]
touch_before_mesh = true
```

Or set `variable_touch_before_mesh: True` in `tiller-purge.cfg`. For a single call, pass `TILLER_MESH TOUCH=1` or
`TILLER_MESH TOUCH=0`, or call `TILLER_TOUCH` by hand after homing X and Y.

In `PRINT_START`, keep levelling before `TILLER_MESH`; when `touch_before_mesh` is on, `TILLER_MESH` runs `TILLER_TOUCH`
first and then measures the mesh.

`TILLER_TOUCH` reads the nozzle limit from the plugin's own setting (`UNSAFE_max_touch_temperature` in `[cartographer touch]`
or `scanner_touch_max_temp` in `[scanner]`) and never takes more than 150 °C for it whatever is written there. A nozzle
held at the limit may wobble one degree above it. If the active
nozzle's target is above that limit, it lowers the target, waits up to 5 minutes (checked every 2 seconds, without changing
the part fan) until the nozzle has cooled 2 °C below the limit, runs the touch command, and restores the target afterwards.
It waits for the nozzle to heat back up only if the target had already been reached before. A nozzle that was off stays off,
and a target is never raised above what it was. With several extruders, only the active one is cooled; if another extruder is
hotter than the limit, nothing touches.

When it cannot touch, it leaves the target as it was, prints one line beginning `TILLER_TOUCH:` in the console, and lets the
print go on:

- `TILLER_TOUCH: skipped, no Cartographer probe is configured` — neither `[cartographer]` nor `[scanner]` is in `printer.cfg`.
- `TILLER_TOUCH: skipped, the probe is not calibrated for touch` — `[cartographer]` has no loaded touch model, or `[scanner]`
  is not in `touch` mode.
- `TILLER_TOUCH: skipped, <extruder> is hotter than <limit> C` — another extruder is hotter than the limit.
- `TILLER_TOUCH: skipped, <extruder> did not cool to <temp> C within 5 minutes` — the active nozzle did not cool in time.

If X or Y is not homed, or a print is paused, `TILLER_TOUCH` stops with a refusal (`CLEAR_PAUSE` helps here too when no print
is paused). If Klipper or the plugin itself refuses the touch, the print stops as with any failed homing, and the nozzle
stays at the lowered target.
