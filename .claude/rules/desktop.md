---
paths:
  - "crates/tiller-desktop/**"
---

# The desktop app

- `gpui` and `gpui_platform` come from git, one pinned `rev`, with `font-kit` and `image`, plus
  `wayland` and `x11` on Linux and `runtime_shaders` on macOS. **`image` is load-bearing**: without it gpui draws no raster picture and says nothing.
- **Linux, Windows and macOS alike.** What only one of them has (a tray, a keyring, autostart) sits behind
  one module with a version for each, and the app works without it.
- GPUI owns the main thread. `tiller-link` runs on a thread of its own with a small `tokio` runtime.
  Never block the main thread.
- **One entity holds a printer's `Link`**, and views observe it. A task awaits `Updates::next` and
  notifies the entity; drawing reads the session through `Link::read`. A view's own state (a field being
  typed, a scroll) stays in the view.
- **The link and the app share the `Session` behind a short lock**; neither owns it alone. Kept by the app,
  the opening, the pings and the frame to write next would wait for a window that is busy or hidden. Kept by
  the link's thread, every view would draw from a copy and a press would take a round trip to learn it is not
  offered.
- **Inside `Link::read` never call the link again**: the lock is not reentrant, and the thread stops for good.
  Take what is needed out of the closure and press afterwards.
- `close_and_wait` on quitting, so an emergency stop pressed just before still leaves. It blocks for
  `Timing::farewell` at most. `check_now` when the window is focused.
- A view that changes with every temperature is an entity of its own, so a reading does not redraw the
  window.
- Colours come from `Skin`, made from the theme; no literal colour in a view.
- Tests use `#[gpui::test]` with gpui's `test-support`.
