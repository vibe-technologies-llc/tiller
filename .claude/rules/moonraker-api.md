---
paths:
  - "crates/tiller-protocol/**"
  - "crates/tiller-server/**"
  - "crates/tiller-client/**"
---

# Moonraker's API

Moonraker's own documentation, `docs/external_api/*.md` and `docs/configuration.md` in
`Arksine/moonraker`, is the specification. Where it and Moonraker's code differ, the code is what
clients were built against. Read both, write our own: no code is translated from Moonraker, Mainsail or
Klipper.

- **Names and paths are Moonraker's**, one entry in the registry serving both: `server.files.list` and
  `GET /server/files/list`.
- **HTTP answers `{"result": …}`**, errors `{"error": {"code", "message"}}` with the same status.
  Arguments come from the body and the query, the body winning; `name:int`, `name:bool`, `name:float`
  and `name:json` hint a query value's type. What Moonraker serves under `/api/` for OctoPrint's clients answers bare.
- **JSON-RPC errors** carry the HTTP status as their code, except 404, which is -32601, and 401, which is
  -32602. A bad argument is therefore 400; -32602 with "Invalid params:" means `params` was no object. A call
  without an `id` is still told when it fails.
- **`server.info` answers a Moonraker version and API version** that clients check before using a
  feature. `components` lists only what is built and running, since clients turn pages on by it.
- **A field we do not have is left out or null as Moonraker would**, never invented.
- **What only tiller offers** is under `tiller.` and `/tiller/`, listed as the component `tiller`. An app
  checks for it before drawing, because it may be talking to a stock Moonraker.
- **`Unauthorized, Force Logins Enabled` is said over HTTP only.** On a WebSocket a refusal is `Unauthorized` and no
  more (`Visitor::on_a_connection`): Mainsail compares the words.
- **The real Mainsail is tried by hand** with the `mainsail` skill, after a change to what it calls.
- A new endpoint comes with a test that compares its reply with a documented example.
