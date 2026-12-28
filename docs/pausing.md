# Parking on pause and cancel

Klipper's own `PAUSE` stops where it is, with the hot nozzle resting on the part, and its `CANCEL_PRINT` leaves the nozzle there with the
heaters on. `tiller-pause.cfg` puts three macros in their place:

- `PAUSE` pauses, pulls the filament back a little, lifts the nozzle and parks it at the back. The heaters stay on.
- `RESUME` goes back above the print, pushes the filament back, comes down to the very place and goes on.
- `CANCEL_PRINT` cancels, switches all heaters and the part fan off, lifts the nozzle and parks it.

Every app, slicer and display uses them without a change, since they have Klipper's own names.

## Setting it up

In the app or the website open Machine, then "Set up Klipper", tick `tiller-pause.cfg`, press "Change the configuration" and restart Klipper.
Or do it by hand: put `klipper/tiller-pause.cfg` beside `printer.cfg` and include it:

```
[include tiller-pause.cfg]
[pause_resume]
```

**It is refused where you have a `PAUSE`, `RESUME` or `CANCEL_PRINT` of your own**, also in a file you include, such as Mainsail's
`mainsail.cfg`, which does much the same. The page names the file. To change over, take all three out there first.

## Settings

They are the `variable_` lines at the top of `tiller-pause.cfg`, and stay when the file is brought up to date. Restart Klipper after a change.

| Setting | As delivered | What it is |
|---|---|---|
| `park_place` | `'back'` | `'back'`, `'back_left'`, `'back_right'`, `'front'`, `'front_left'`, `'front_right'` or `'custom'` |
| `park_x`, `park_y` | 0 | Where to with `'custom'` |
| `lift_mm` | 10 | How far the nozzle is lifted, less where the machine ends |
| `retract_mm` | 1 | How much filament is pulled back |
| `travel_mm_per_s` | 100 | Speed to the park place and back |
| `lift_mm_per_s` | 15 | Speed of the lift |
| `retract_mm_per_s` | 35 | Speed of the filament |

A value that makes no sense is told in the console, and the delivered one is taken. `RESUME VELOCITY=50` goes back at another speed.

## What to know

- **Printing parts one after another**: the way to the park place leads over parts that are finished. Set `lift_mm` higher than your tallest
  part, or park on the side where none stands. The macros do not know how tall they are.
- **Not homed, or cold**: the print is paused or cancelled all the same. The nozzle then stays where it is, or moves without pulling filament.
- **Near the top of a delta** there is no room to go aside, so there it only pulls the filament back.
- **"too cold to push back"**: heat the nozzle and resume again. The print stays paused.
- **"the motors were off during the pause"**: Klipper switches heaters and motors off when nothing happens for ten minutes, a pause included.
  For longer pauses raise `timeout` in `[idle_timeout]`. Otherwise home without touching the part, if your printer can, and resume.
