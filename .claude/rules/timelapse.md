---
paths:
  - "klipper/tiller-timelapse.cfg"
  - "crates/tiller-macros/src/timelapse.rs"
  - "crates/tiller-macros/tests/purge/timelapse.rs"
  - "crates/tiller-camera/src/film.rs"
  - "crates/tiller-protocol/src/calls/timelapse.rs"
  - "crates/tiller-protocol/src/calls/timelapse/**"
  - "crates/tiller-server/src/timelapse.rs"
  - "crates/tiller-server/src/timelapse/**"
  - "crates/tiller-server/src/components/timelapse.rs"
  - "docs/timelapse.md"
---

# Time-lapse

`crates/tiller-server/src/timelapse.rs` takes a picture at every layer or by the clock, keeps them, and makes a video once the print is
over. Names, shapes and events are those of the plugin `moonraker-timelapse`, which Mainsail's page speaks; the code and the macros are ours.
`machine.timelapse.*` are its calls, `tiller.timelapse.status` is ours: what is recorded, what is missing, what waits, what went wrong.

- **Off until somebody turns it on.** The plugin's default is on; ours is not.

## A print never depends on it

- **No macro waits for `tillerd`.** `_TIMELAPSE_NEW_FRAME` calls a remote method, which Klipper sends off without an answer, and one nobody
  registered costs a line in its log. The plugin pauses the print and polls a variable until the frame came, so a server
  that is gone leaves the nozzle parked for good. Ours holds the nozzle for a fixed `G4`: the delay of the stream and `park_time`, 20 s at most.
  It cannot be let go sooner, since no script gets in while a macro runs. A frame that comes later than that shows the nozzle on its way back.
- **What parks once goes on parking without us**, for that fixed time at every layer, until Klipper restarts: a macro cannot see whether anybody listens.
- **Who still has the plugin's own macros is not left hanging**: the variables they poll (`HEAD_IS_HELD`, `OLDER_RENDER_IS_AWAITED`) are let go as
  soon as the frame came or was missed, and a render at once.
- **A frame that is not to be had is skipped and counted** (`missed`), and its reason is the `trouble`. One frame is on its way at a time: the
  next one asked for meanwhile is missed, so nothing piles up behind a slow camera. Taking runs beside the link to Klipper, never in its way.
- **Frames are bounded**: `Limits::timelapse_frames` in a recording, `timelapse_bytes` in all of them together, and the free space every file leaves.

## Parking

- **Only while `print_stats` says `printing`, not paused, all axes homed.** Otherwise the frame is asked for where the nozzle is.
- **Everything is put back**: `SAVE_GCODE_STATE`, relative extrusion, speed and flow at 100 %, and back by `RESTORE_GCODE_STATE MOVE=1`, which goes to the
  very place without rounding. Written numbers are rounded, and one that ends beyond an axis aborts the print, so they stay 0.01 mm inside.
- **A delta is not parked where it narrows** (`cone_start_z`), and a rotary delta never, since it does not say where that is.
- **Firmware retraction is made as plain moves** of its length and speed. Klipper does not tell whether it is retracted, and `G11` after a
  slicer's own `G10` would undo that one.
- **`tillerd` hands the settings over** with `_SET_TIMELAPSE_SETUP` whenever Klipper is ready or they change. As delivered the macro does nothing.
  Its bounds are those of `TimelapseSettings::numbers`, which a test compares. So its file is put in place without carrying a setting over
  from the old one (`installing.md`), and only if somebody ticks it. Beside the plugin's own macros it is not offered, and the page says why.
- `tests/purge/timelapse.rs` drives it through the model of Klipper there, and compares with the real Jinja2.

## When a frame is due (`shutter.rs`)

- **By layer from `print_stats.info.current_layer`, until the macro calls once in that print**: from then on it alone counts, or every layer
  would come twice. By the clock every `hyperlapse_cycle`, or as `HYPERLAPSE` says, never parked and only while it prints.
- The picture is one taken after the call (`Cameras::snapshot_after`), never the last one lying there.
- **A camera of ours runs from the first layer to the last** (`stay_ready`). Started for each frame it needs seconds, and the first ones were lost.
- Another streamer's camera is asked at its snapshot address, by the code notices use.

## What is kept

- **`timelapse` is `timelapse/` in the data folder**, the plugin's own place, so old videos show. **`timelapse_frames` is a root read only**, since Mainsail
  shows the last frame out of it; a recording is a folder there, `3/frame000012.jpg`.
- **Which recordings there are is `tiller`/`timelapse`**, saved before the first frame is taken and before an outcome is told, so a stop forgets neither; frames and bytes are counted from the disk at the start. What belongs to none is swept,
  at the start and after a render. `Files::keep` and `sweep_folder` write where clients only read.
- **Settings are `timelapse`/`config`, as the plugin left them**, open to the database's calls as there. Only what was changed is written, and what we do not
  know stays. A value that makes no sense is left at its default. `pixelformat` and `extraoutputparams` are blocked: text for a command line is taken from nobody.
- **A cancelled or failed print keeps its frames until the next recording begins**, and is rendered if somebody asks.

## The render (`render.rs`)

- **Never during a print**, here or of another Klipper on this host (`safety.md`; one that cannot be asked holds it up). It begins `Limits::rest_before_a_render`
  after the last one, so that a queue's next print comes first.
- **A print that begins ends it at once**: dropping the film kills ffmpeg and removes its scratch. `ffmpeg` writes through an inherited
  descriptor of the scratch file (`/proc/self/fd/N`) rather than its path, so an exiting `ffmpeg` cannot create the scratch file anew
  after it is removed, whether a print began or a frame was refused. It begins anew after that print, whose own video comes next.
- **A restart costs nothing but time.** The frames are there and `is_wanted` is kept, so it begins again. One cut short by a restart
  `Limits::timelapse_cut_short` times waits to be asked for, or a render that brings the host down would do so for ever.
- **What fails is told in words and offered**, frames and all: no ffmpeg, no room, no encoder.
- **Encoders are tried as the render comes to them** (`Trials::about`), since trying all of them first takes longer than an idle render. The camera's own
  counts if it has one chosen and it works, else the first that works here (`cameras.md`). Should its film fail, x264 makes it, or OpenH264 where there is no x264.
- Frames go in through a pipe, one after another, looking for
  room before each. Out comes H.264, `yuv420p`, BT.709, `faststart`, which every browser plays, turned as the camera is shown: first rotated, then flipped.
- **The video arrives after its preview**, so that whoever hears of it finds both. Its name is the plugin's, `timelapse_<file>_<time>.mp4`, with `-2` behind it if taken.
- `machine.timelapse.render` answers when the video is there, and with `skipped` during a print, after which it is made.

**Not met yet**: a real Klipper and its printer, a real camera, and an encoder on a board.
