---
paths:
  - "crates/tiller-protocol/src/lights.rs"
  - "crates/tiller-protocol/src/lights/**"
  - "crates/tiller-protocol/src/calls/lights.rs"
  - "crates/tiller-protocol/src/calls/wled.rs"
  - "crates/tiller-config/src/wled.rs"
  - "crates/tiller-store/src/lights.rs"
  - "crates/tiller-server/src/lights.rs"
  - "crates/tiller-server/src/lights/**"
  - "crates/tiller-server/src/components/lights.rs"
  - "crates/tiller-server/src/components/wled.rs"
  - "crates/tiller-server/tests/server/printer/lights.rs"
  - "crates/tiller-server/tests/server/printer/pretend_wled.rs"
  - "docs/lights.md"
---

# Addressable lights

Strips on Klipper's pins (`neopixel`, `dotstar`) and on a WLED. Lights are no safety device: nothing here waits for, stops or starts a print,
and no print waits for a light.

## Where what is

- **What the light shows is worked out in `tiller-protocol::lights`**, pure and for wasm, so that `tiller-client` draws the same picture a page previews.
  `PrinterSeen::shows` makes a `StageNow` of the printer, `once_an_end_is_old` lets an end go out, `picture_of` gives a `ShownPart` for each part and
  `ShownPart::pixels` its colours. No clock: how long ago is handed in.
- **`tiller-server::lights` sends it.** `following.rs` reads the printer, `state.rs` holds strips, presses and previews, `on_klippers_pins.rs` and `wled.rs` each
  send for their kind, `stored.rs` keeps, `telling.rs` tells.
- **A strip's id is its section**: `neopixel case`, `wled chamber`. Klipper's name for it is the last word. One whose name has other
  characters than letters, digits, space, `_`, `-` and `.` is not offered, since it goes into a script.

## The stages

- Idle, heating, printing, paused, failed, done. Preheating without a print is heating until each heater is within 5° of its target. Cancelled is idle. A Klipper that is
  shut down or in error is failed; one that is away or starting leaves the last picture.
- **An end from before we looked shows nothing**, at `tillerd`'s start as on turning a strip on, or a print of last week would light up.
- **Nothing lights up uninvited.** Strips are found and listed, and left alone until `is_used`, a WLED as well, where Moonraker sets its colour at the start. One
  turned off goes dark once and is left alone from then on. While none is used the print is not followed and `now` says idle.
- **A part is a range of lights, from 1, both ends included.** Overlaps are refused. A strip may turn out shorter than its parts, or not say its length yet:
  such a part is kept, shown as far as it goes and named in `parts_beyond_the_end`. Lights in no part are left alone on Klipper's pins and dark on a WLED.

## Who wins

1. A preview, for `LightLimits::preview` or until ended. It works on a strip not turned on and keeps nothing. The picture before it comes back.
2. A person's press (`tiller.lights.set`, a scene, `machine.wled.*`) on its part or strip, until released or the next print begins.
3. A change from outside: `SET_LED` by a macro, the console or Mainsail, WLED's own app, a macro's `set_wled` and `set_wled_state`. It stays until the next stage, so it is
   written over once a stage at most and never fought over. For the same reason a macro's colour for the whole print does not last: turn the strip off here.
4. What the light does by itself.

- On Klipper's pins a change from outside is `color_data` that differs from ours `klipper_shows_within` after Klipper's answer, confirmed by a query. On a WLED it is
  a fingerprint of its state. Whatever is by itself waits until the last script has settled, or a macro's colour would be written over before it was seen.

## On Klipper's pins

- **`SYNC=0`, and `TRANSMIT=0` on all lines but a strip's last.** `SYNC=1`, the default, hangs the change on the queue of moves, wakes the toolhead and resets the idle timeout.
  With `SYNC=0` the moves are not touched. The strip is sent to the board once a script.
- **A script still takes Klipper's G-code mutex**, and the reader of the printed file steps back for up to 100 ms when it finds it taken. That is harmless once in ten seconds, while
  moves are buffered, and not at any pace. Hence the bounds in `Limits::lights`:

  | | |
  |---|---|
  | `lines_in_a_print` 1000 | What the light sends by itself in one print, however many layers it has |
  | `lines_kept_for_stages` 250 | Progress stops short of the bound by these, so that paused, failed and done are still shown |
  | `lines_in_a_script` 64 | One script, the rest comes with the next |
  | `rest_in_a_print` 10 s | Between two scripts during a print |
  | `rest_after_a_press` 1 s | The same after a person's press, and between the scripts of one picture too long for one |

  Tests hold them, with many layers and with a slow Klipper. A person's presses are not counted, since a person makes few. The count begins anew if `tillerd` restarts during a print.
- **One script is on its way at a time, for all strips together**, and nothing is queued behind it: the next is made of the picture as it is then. One that waits behind `M109` cannot be
  taken back, is carried out once late, and the newest colours follow. So the heating bar stands still while the file itself waits in `M109` or `M190`.
- **No animation, also when nothing prints.** What breathes, blinks or runs is shown still. A bar moves in about 40 steps, or one for each light where there are more, and at most ten in one light.
- Klipper that is not ready is sent nothing, and gets the newest colours once it is.
- A refusal is told as the strip's trouble in Klipper's words and tried again after `rest_after_a_refusal`.

## A WLED

- `[wled.NAME]` in `tiller.toml`, `address` alone needed, since connections are the owner's to write (`power.md`). Asked through `WayOut`. A serial WLED is not built.
- **One request at a time, each with a time**, and after a miss a wait that grows from `wled_again_after` to `wled_again_after_at_most`. Its trouble is in the status.
  Each has a future of its own, so a silent one holds up neither the others nor Klipper's strips.
- **WLED animates.** Parts are its segments, looks its effects, by numbers WLED promises not to change (`words.rs`): Solid 0, Blink 1, Breathe 2, Rainbow 9, Theater 13, Percent 98
  with the percentage as intensity.
- `info.uptime` that fell means it started again, and it is painted again.
- Its pixels in the status are worked out of the segments, not read, so an effect is told as a still picture.

## What is kept and told

- The settings are one row of JSON in the table `lights` (`store.md`). A field added later needs a default and no step. A strip whose settings cannot be read costs only itself.
- **Every call answers the whole `LightsStatus`**, and `notify_tiller_lights_changed` carries it at most once in `told_every`.
- Settings of a strip that is gone stay until `tiller.lights.forget_strip`.
- **`machine.wled.*` is Moonraker's**, from `components/wled.py`, there only with a `[wled]`. Neither Mainsail nor Fluidd has a page for it: their light panels send `SET_LED`.
