---
paths:
  - "crates/tiller-server/**"
  - "crates/tiller-config/**"
---

# The server

- **`Registry` is the one list of endpoints.** `registry.add(METHOD, route, handler)` serves a handler
  over HTTP, WebSocket and anything added later. A handler takes `Context` and typed parameters and returns
  a typed reply. A name or route added twice stops the start.
- **`Context` says who is asking**: the `App`, the `Visitor` and, when there is one, the `Connection`. Over
  plain HTTP a connection is there only if the query names it (`connection_id`), as in Moonraker. A handler
  that makes no sense without one goes in with `add_for_connections` and is handed it.
- **A feature is a file under `components/`** with a `register` function, listed in `components.rs`.
- **What is not JSON in and out is no `Endpoint`.** Uploads and downloads are plain axum handlers, returned as a
  `Router<App>` by their component and merged in `components::transfers`, so `origin.rs` stands before them too.
  They take a `Caller`, which gives up the `App` only through `Caller::admitted`, asking `Access::admit` with a
  method name of their own (`server.files.upload`, `server.files.download`). A wildcard route that means a
  registered method calls it through `Context::call`.
- **`App` is a cheap clone** holding what components share.
- **Every queue is bounded.** A WebSocket client that stops reading is disconnected; it never slows
  Klipper's reader or another client.
- **`Limits` holds every bound**, so a test can shrink them. Replies wait for room in a connection's queue;
  a notification that finds it full drops the client. The two are counted apart, so a burst of calls never
  costs a client its connection.
- **`App::notify` tells everyone**, `Connection::notify` one client. Both only queue, so any code may call them.
- **Klipper being away is normal.** The server starts, serves and says `disconnected` without it.
- **Blocking work** (files, `redb`, hashing) runs in `spawn_blocking`.
- **Files are worked on through `FileWork::run`**, which moves it off the runtime. `Pace::Long` (copying, zipping)
  waits for one of `Limits::long_file_work` turns, so it cannot use up the threads everything else needs.
- **The website is embedded** by `web.rs` from `dist/web` in a release build and read from there while
  developing. An unknown path under an API prefix is a 404, any other gets `index.html`.

## Calls

- **Calls of one connection start in the order they came** and then run side by side: `start_in_turn` polls
  each once before the next is read, and spawns what is left. A handler that must keep the order of two
  G-code scripts therefore hands its script on before its first `await` that can wait. A batch is the same as
  its calls sent one by one, its answers gathered; Moonraker runs them one after another.
- **A call once started is finished**, even if the client leaves, so no handler stops halfway. A panic in one
  is a 500 for that call alone.
- **1024 calls may run per connection**, further ones are refused with 429. `printer.emergency_stop` is not
  counted.

## Parameters

A handler declares the types it wants and never converts. `params.rs` is a deserializer that turns what came
into them, over every transport, as Moonraker's `get_int` and its siblings do: `"5"` into a number, `"true"`
into a bool, `"a,b"` into a list, a number into text. So a plain `?count=5` works, and the type hints matter
only for a parameter typed `Value`, which gets what was sent.

- `Option` or `#[serde(default)]` makes a parameter optional; without either, leaving it out is refused.
- `#[serde(flatten)]`, untagged and internally tagged enums see the raw JSON: serde buffers them, and the
  conversion is lost. Do without them in parameters.
- NaN and infinity are refused, unlike in Moonraker. So is a JSON body that cannot be read, which Moonraker
  ignores: a call would run without what the client meant to say.

## Who may come in

- **`Access::admit` is the one gate**: connecting, identifying, hearing notifications and every call go through
  it with a `Visitor` (address, headers, credentials from header, query or `identify`) and a `Purpose`. It
  allows everything for now. The website itself is not behind it.
- **`origin.rs` stands before every route.** A request with an `Origin` that is neither our own host nor in
  `server.allowed_origins` is refused with 403, plain HTTP included: a form on any page can post to a printer
  without asking CORS first. No `Origin` passes, since slicers and apps send none.
- **A GET changes nothing.** An `<img>` on a foreign page sends no `Origin` and cannot be told apart.
- **A credential is a `Secret`**, which does not print. Parameters and error texts are not logged.

## Configuration

`tiller.toml`, `/etc/tiller/tiller.toml` when installed. Every key has a default that works, so an empty
or missing file runs. An unknown key is refused by name, since that is what catches a typo; a key we
retire stays accepted and warns. `server.config` shows clients the whole configuration, so a secret in it
needs a type that serialises as something else.
