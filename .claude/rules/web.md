---
paths:
  - "crates/tiller-web/**"
  - "xtask/src/web.rs"
---

# The website

Leptos, client-side only, for any browser on any device: the way in when the desktop app is not
installed. `cargo xtask web` compiles it to wasm, writes the bindings and copies `index.html`,
`tiller.css` and the fonts into `dist/web`, which `tillerd` embeds.

- **It talks to the host it was loaded from**, over one WebSocket carrying a `Session`.
- **Layouts work from 360 px up.** The sidebar becomes a bar at the bottom on a phone, and touch targets
  are at least 44 px there.
- **Colours come from the theme's CSS variables**, never written in `tiller.css`. The one exception is
  `body`'s background, seen before the wasm has run.
- **No JavaScript of our own** beyond the four lines in `index.html`, and nothing loaded from another
  host: a printer's network may have no internet.
- **Size matters on a Pi's Wi-Fi.** The `web` profile optimises for size; a dependency that adds more
  than 50 KB to the wasm needs a reason.
- `cargo clippy -p tiller-web --target wasm32-unknown-unknown` is the lint that counts.
