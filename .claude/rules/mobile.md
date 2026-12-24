---
paths:
  - "crates/tiller-mobile/**"
  - "crates/tiller-bindgen/**"
  - "android/**"
  - "ios/**"
---

# The phone apps

Compose on Android, SwiftUI on iOS, over one native boundary.

```
tiller-client + tiller-link -> tiller-mobile (UniFFI) -> Kotlin, Swift
```

- **`tiller-mobile` is the only native boundary.** Front ends ask it for a snapshot when it says something
  changed, and draw it. No protocol, G-code or formatting is written in Kotlin or Swift.
- **The app calls `check_now` when it wakes**, since a socket that died in a pocket looks alive until it is asked.
- It is the one crate that allows `unsafe`, for UniFFI's scaffolding; nothing in it is written by hand.
- **It is built with the `mobile` profile, which unwinds**, so a panic becomes an error in the app instead
  of ending it.
- **Bindings are generated**, by `tiller-bindgen`, and never committed or edited: `cargo run -p tiller-bindgen
  --features cli -- generate --language kotlin --language swift --no-format --out-dir <folder>
  target/debug/libtiller_mobile.so`, after `cargo rustc -p tiller-mobile --lib --crate-type cdylib`. It reads the
  library, so an old one gives old bindings without a word.
- **The manifest names no `crate-type`.** A phone's build asks for `cdylib` or `staticlib` itself, so that every other
  build does not link libraries nobody loads.
- **iOS is built from Linux with xtool**, Android with Gradle, as the owner's other apps are.
- **Nothing needs a paid developer account.** tiller is free software and whoever uses it signs the iOS app as themselves with a
  free one, so it asks for no capability such an account lacks: no push notifications, no key of Apple's in `tillerd`, no relay
  of ours. The identifier is set at build time, never fixed in the code.
- **On iOS the connection closes in the background** and opens again in front. What a person must hear while the app is closed
  comes through a notice (ntfy, whose own app is woken by its own pushes), never from a socket held open. On Android a
  foreground service may hold it, only while a print is on.
- Controls are native to each phone. Targets are at least 44 points on iOS and 48 dp on Android, text
  follows the system's size.

# The boundary

`PrinterConnection` is one printer: a snapshot for each `PrinterArea`, `press` for every action, and a
`PrinterListener` told which areas changed.

- **Two threads of ours for each connection.** `tiller-follower` waits in `Updates::next_blocking` and books the
  answers; `tiller-teller` compares a picture of every area with the last one and makes the callback. So a slow
  listener holds up neither the socket nor a stop, and an area is named only when something shown in it differs.
- **The callback carries no data and comes on a thread of ours.** The app goes to its main thread and reads the
  snapshots there. An exception out of it is caught, and the next change is told all the same.
- **While a countdown or an age is on screen the teller wakes each second**, and again when a `Hold` lets go. Nothing
  in Kotlin or Swift keeps a timer for them.
- **`disconnect` waits** until the link is closed and no callback is under way, except when called from the callback
  itself. It belongs off the main thread. `connect` after it is a new link that still shows the last known printer,
  through `Session::remember`; nothing pressed before is sent.
- **The connection has to be let go for its threads to end**: `close()` in Kotlin, the last reference in Swift. That is
  why no method of ours is called `close`, nor any field `object`.
- **`press` returns `Asks` until it is given the very question it asked.** The answer to one question, "Cancel
  benchy.gcode?", does not pass for another; the session compares and sends in one step. `emergency_stop` never asks.
- **A refusal is both returned and told as a notice.** One that Klipper makes later comes only as a notice.
- **Shares cross as percent**, as they are shown; `PrinterControl` says what is tuned. A number that is not finite is
  an error before it reaches the session.
- **`PrinterCredential` is opaque.** It goes in and is never read back. `NotAnAddress` does not repeat what was typed,
  which may hold a password.
- **`likeness` is a text the app keeps beside the address** and hands to the next `PrinterConnection`, told by `PrinterArea::Likeness`. Without it
  a stranger at the address would be shown the key (`apps.md`, "At home and away"). `ShownBanner::same_printer` is there when one
  answers, and `it_is_the_same_printer` is its press.
- **A snapshot is of one moment**: the session and the link's standing come from one `Link::read_with_standing`.
- **`tests/phone` uses the exported functions only**, against a real `tillerd` and `tiller-sim` in the same process, so
  it is for Linux. The simulator reports nothing, a shutdown included, until `advance` is called.
