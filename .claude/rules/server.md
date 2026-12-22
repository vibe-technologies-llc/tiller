---
paths:
  - "crates/tiller-server/**"
  - "crates/tiller-config/**"
---

# The server

- **`Registry` is the one list of endpoints.** `registry.add(METHOD, route, handler)` serves a handler
  over HTTP, WebSocket and anything added later. A handler takes `App` and typed parameters and returns
  a typed reply. A name or route added twice stops the start.
- **A feature is a file under `components/`** with a `register` function, listed in `components.rs`.
- **`App` is a cheap clone** holding what components share.
- **Every queue is bounded.** A WebSocket client that stops reading is disconnected; it never slows
  Klipper's reader or another client.
- **Klipper being away is normal.** The server starts, serves and says `disconnected` without it.
- **Blocking work** (files, `redb`, hashing) runs in `spawn_blocking`.
- **The website is embedded** by `web.rs` from `dist/web` in a release build and read from there while
  developing. An unknown path under an API prefix is a 404, any other gets `index.html`.

## Configuration

`tiller.toml`, `/etc/tiller/tiller.toml` when installed. Every key has a default that works, so an empty
or missing file runs. An unknown key is refused by name, since that is what catches a typo; a key we
retire stays accepted and warns.
