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
  - "crates/tiller-client/src/lights.rs"
  - "crates/tiller-client/src/lights/**"
  - "crates/tiller-client/src/session/lights.rs"
  - "crates/tiller-client/tests/client/lights.rs"
  - "crates/tiller-web/src/pages/lights.rs"
  - "crates/tiller-web/src/pages/lights/**"
  - "crates/tiller-desktop/src/ui/pages/lights.rs"
  - "crates/tiller-desktop/src/ui/pages/lights/**"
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
  Until `klipper_shows_within` has passed, what we last sent stands in for Klipper's lagging `color_data`, so a preview begun again at once does not read the old picture.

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
- **No animation, also when nothing prints**, by the owner's ruling: each step is a command to Klipper, and a WLED animates by itself. What breathes, blinks or runs is shown still. A bar moves in about 40 steps, or one for each light where there are more, and at most ten in one light.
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
  When an answer carried a status different from the last one told, the next notification still goes out even if the lights went back to what was told before.
- Settings of a strip that is gone stay until `tiller.lights.forget_strip`.
- **`machine.wled.*` is Moonraker's**, from `components/wled.py`, there only with a `[wled]`. Neither Mainsail nor Fluidd has a page for it: their light panels send `SET_LED`.
  In a call for several strips one that fails is answered `{"error": …}` under its name, beside the others.

## The page

- **A page of its own, `Page::Lights`, its link only where there is a strip** (`Page::is_offered`) or while somebody is at it. Set up once, it needs room a card on the
  dashboard has not, and most printers have no strip. The navigation asks once per connection, only a server with the component `tiller`, and `overview_only` never does.
  Opened without a strip, by its address, the page says what would put one there; on a stock Moonraker or an older `tillerd`, that the server has none.
- **The card Lights of the dashboard has the strips below Klipper's own lights** (`QuickLights`): one switch each, following again, the scenes. No card of its own, and nothing
  without a strip. The same LEDs may be in the card twice, as Klipper's light and as a strip, so the heading says what the switch of a strip does.
- **The switch comes first**: a strip with nothing but `is_used` works. Dividing, looks and scenes are behind "Set up", "Change" and "New scene", and open in place of the lists.
- **A strip is drawn from the answer, a draft with `picture_of`** (`StripPicture`), asking nobody. `laid_out(width)` breaks it into rows of whole cells for both apps, so 300 lights
  fit in 296 px. A part is marked under its lights by its number, by its name where there is room, and told in words below. No colour is the only sign of anything.
- **Nothing on the page moves**, in either app. A strip on Klipper's pins stands still itself, a WLED's pixels in the status are a still picture, and whatever moved here would
  be out of step with the light. That it breathes, blinks or runs is told in words. So there is nothing to stop for reduced motion, and an unchanged strip is not drawn again.
- **A draft is in the `Session`** (`Draft`), not in the view: it outlives leaving the page and a lost link, and only "Discard" and "Keep" end it. Edits are `LightsEdit`, no `Action`s. What
  another app keeps meanwhile is told and not merged.
- **All presses on the lights wait in one lane** (`Subject::Lights`, `session/turns.rs`), not one for each strip: a scene lights several strips, the looks of the stages are for all, and every
  answer is the whole status, so an older answer about one strip would take back what a newer one said of another. `tillerd` answers these calls without waiting for a strip, so the lane is short.
- **What waits is made when it is sent**, from the status in the answer before it, and is checked again then: a switch pressed right after "Keep" sends what was kept. A waiting "Keep"
  holds the draft as it was at the press (`DraftToKeep`), whatever is closed or opened meanwhile, and takes only whether the strip is used from the status. Its answer closes that draft and no other.
- **An answer to a reading or a preview asked for before a press was answered is not believed** but read again, since it may tell of the lights before that press.
- **A preview (`Trial`) does not wait in the lane.** It is what we want shown and what the server has taken, one call at a time and always the newest. A second press, closing, leaving
  and a lost link end it, and so does any other press on the lights, before it is sent and, if it had to wait, once more then.
  The page says "the lights show this" only once it was answered, and that it is over only by a status read after our last answer, since `notify_tiller_lights_changed` may be from before.
- **The website ends it on `beforeunload`, and on `pagehide` for browsers without the former**: Firefox no longer writes to a socket at `pagehide`. In the desktop app it ends with the
  page, so also when the window is closed and the app stays in the tray, where the draft is still there in the next window. The app that is quit, and a browser that is killed, leave it to run out.
- **What `StripFollows` is, is said with how long it lasts.** A press on a strip on Klipper's pins while the printer heats says that the strip waits, or it would look lost.
- **Only what cannot work is refused**: turning a strip on or off and forgetting it need only that it is known, a colour that it is there and turned on. Nothing is refused for a print.
- **The phones' boundary has all of the page** (`mobile.md`, "Lights"). Their views are a first list only. A phone's draft also outlives
  the disconnect of an app sent to the back: the next connection takes it up (`Session::take_up_the_lights_draft`).
