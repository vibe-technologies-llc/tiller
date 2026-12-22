---
paths:
  - "crates/tiller-desktop/**"
---

# The desktop app

- `gpui` and `gpui_platform` come from git, one pinned `rev`, with `font-kit` and `image`, plus
  `wayland` and `x11` on Linux and `runtime_shaders` on macOS. **`image` is load-bearing**: without it gpui draws no raster picture and says nothing.
- **Linux, Windows and macOS alike.** What only one of them has (a tray, a keyring, autostart) sits behind
  one module with a version for each, and the app works without it.
- GPUI owns the main thread. `tiller-link` runs on a thread of its own with a small `tokio` runtime;
  events reach the window over a bounded `async-channel`. Never block the main thread.
- **One entity holds a printer's `Session`**, and views observe it. A view's own state (a field being
  typed, a scroll) stays in the view.
- A view that changes with every temperature is an entity of its own, so a reading does not redraw the
  window.
- Colours come from `Skin`, made from the theme; no literal colour in a view.
- Tests use `#[gpui::test]` with gpui's `test-support`.
