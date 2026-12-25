---
paths:
  - "crates/**"
  - "Cargo.toml"
---

# Architecture

```
tiller-protocol <- tiller-client <- tiller-link
                <- tiller-firmware <- tiller-klippy
                <- tiller-machine
                <- tiller-camera
                <- tiller-sim
                <- tiller-config
tiller-theme    <- tiller-client
tiller-gcode    <- tiller-files
                <- tiller-client
tiller-macros   = klipper/*.cfg, embedded, what is written into their variables, and Klipper's configuration read and
                  changed as text to install them, with config + gcode + protocol below it
tiller-server   = camera + config + files + firmware + gcode + klippy + machine + macros + protocol + store   (tillerd)
tiller-web      = client + gcode + theme                                  (wasm)
tiller-desktop  = client + gcode + link + theme + tray                    (tiller)
tiller-tray     = nothing of ours
tiller-mobile   = client + gcode + link + theme   -> android/, ios/
```

- **`tiller-protocol`, `tiller-gcode`, `tiller-theme` and `tiller-client` build for wasm.** No sockets,
  threads, files or clocks in them; the caller hands bytes and moments in.
- **`tiller-client` is everything an app needs that is not a screen or a socket.** `Session` is told what
  arrived and hands out what to send. An app adds a transport and its drawing;
  `tiller-link` is that transport everywhere but in a browser.
- **What lights show is worked out in `tiller-protocol`** (`lights.md`), since `tillerd` sends the picture an app previews.
- **`tiller-link` reads what a camera sends**: the parts of a stream of pictures (`Parts`) and the video (`Video`, down to
  the decoded planes), and makes colours of them (`Colours`, in the order of channels asked for). Turning and drawing are the
  app's. `Video`, `Colours` and the decoder are behind its feature `video`, off by default and turned on by the desktop app,
  `tiller-mobile` and `fuzz/`. WebRTC is behind `webrtc`, which the desktop app
  alone turns on, and the pretend streamer of the tests behind `test-support`.
- **`tiller-client` paints the toolpaths, `tiller-gcode` has the brush** (`Canvas`), because it is the crate optimised where the rest is not
  (`viewer.md`).
- **`tillerd` is for Linux, the apps are for everything.** Nothing an app links may need Unix.
- **The apps never see `tillerd`'s insides.** What passes between them is in `tiller-protocol`.
- **A component of the server knows the crates below it, not other components.** What two of them need
  goes on `App` or into an event.
- **`tiller-camera`, `tiller-files`, `tiller-machine`, `tiller-store` and `tiller-klippy` do not know each other.** The
  server joins them: which cameras are plugged in reaches `tiller-camera` through its `Finder`.
- **`tiller-firmware` is what `tillerd` needs of whatever runs the printer** (`firmware.md`), and Klipper is reached through it.
- **`tiller-macros` is apart so that its tests' template engine stays out of every binary**, and what installs
  the macros gets the very files that were tested. In `tiller-gcode` that engine is behind the feature `rendering`,
  which `tillerd` alone turns on, for a program apart (`gcode-check.md`).
- **`tiller-tray` is apart from the desktop app** so that its code for Windows and macOS can be checked from Linux, where gpui wants a C
  compiler for each. It knows icons, menus and notices, and nothing of printers. Its feature `pretend` is a desktop for tests.
- **Unknown printer objects pass through untouched.** `StatusTree` holds the JSON as it came; a typed
  view (`objects::Heater`) is read out of it where one is needed, and a field Klipper adds breaks nothing.

A new crate needs a reason the layout lacks: a different target, or a dependency others must not inherit.
