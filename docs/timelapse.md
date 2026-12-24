# Time-lapse

`tillerd` takes a picture at every layer, or every few seconds, and makes a video of them once the print is over. It takes the place
of the plugin moonraker-timelapse, and Mainsail's Timelapse page works with it as it is.

## Setting it up

You need a camera (`docs/cameras.md`) and, for the video, `ffmpeg`. Then turn on the switch on the page Time-lapse of the website or the
desktop app. It shows what the camera sees, the last picture, how many were taken and missed, and why.

Nothing is recorded before that. The videos are on the same page and in `timelapse` beside your `gcodes`: the website plays them, the desktop
app opens them with your player. If you had the plugin, your old videos and settings are there too. Mainsail's Timelapse page works as well.

A picture is taken when the layer changes. Klipper has to be told of it: put
`SET_PRINT_STATS_INFO CURRENT_LAYER={layer_num + 1}` into the G-code for a layer change of PrusaSlicer or OrcaSlicer, if it is not there
already. Or use the macro below.

## The macros

They are only needed to park the nozzle for each picture, or if you would rather call the macro than report layers.
In the app or the website open Machine, then "Set up Klipper", and tick `tiller-timelapse.cfg`. Take the plugin's `[include timelapse.cfg]` out first.
Or do it by hand: put `klipper/tiller-timelapse.cfg` beside `printer.cfg` and include it, in place of the plugin's:

```
[include tiller-timelapse.cfg]
```

| Macro | What it does |
|---|---|
| `TIMELAPSE_TAKE_FRAME` | Takes a picture. Put it into the slicer's G-code for a layer change |
| `HYPERLAPSE ACTION=START CYCLE=30` | A picture every 30 seconds from here on, until `HYPERLAPSE ACTION=STOP` |
| `TIMELAPSE_RENDER` | Has the video made after this print, if that is not done by itself |

Once a print has called `TIMELAPSE_TAKE_FRAME`, only its calls count.

**Parking** is off until you turn it on in the settings. The nozzle pulls back, goes to its place, waits there for a moment and comes back. That
moment is fixed (`park_time`, half a second), so a print never waits for the camera or for `tillerd`. Make it longer if the nozzle is
already leaving in your pictures. It leaves marks on some parts, and at every layer it takes time. The nozzle is not parked during a pause or before
homing, and on a delta not up where it narrows.

If you turn parking off or stop `tillerd` for good, take the macro out of your slicer too: without `tillerd` the nozzle goes on parking until Klipper restarts.

## The video

- It is made after the print, never during one. If the next print starts first, the video waits, and both are made after it.
- A print that was cancelled or failed keeps its pictures until the next one is recorded. Press Make the video to get one from them.
- If a video could not be made, a message says why. The pictures are kept, and Make the video tries again.
- A picture that could not be taken is left out. How many are missing stands in the message when the video is done.
- Extra arguments for ffmpeg and its pixel format cannot be set, unlike with the plugin.
