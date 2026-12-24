---
paths:
  - "crates/tiller-config/src/spoolman.rs"
  - "crates/tiller-protocol/src/calls/spoolman.rs"
  - "crates/tiller-store/src/spool_use.rs"
  - "crates/tiller-server/src/spoolman.rs"
  - "crates/tiller-server/src/spoolman/**"
  - "crates/tiller-server/src/components/spoolman.rs"
  - "crates/tiller-server/src/print/met.rs"
  - "crates/tiller-server/tests/server/files/spoolman.rs"
  - "crates/tiller-server/tests/server/files/pretend_spoolman.rs"
  - "docs/spoolman.md"
---

# Spoolman

Moonraker's `[spoolman]`, its calls under `server.spoolman.*`, `notify_active_spool_set` and `notify_spoolman_status_changed`, and the
remote method `spoolman_set_active_spool`. The reference is `components/spoolman.py`; Spoolman's own side is its
`api/v1/spool.py`. **Without the section** the component is not listed and its calls are `Method not found`.

## Where what is

- **`ledger.rs` is the state machine**, without store, clock or network: movements and answers in, what is owed out. `report.rs` sends,
  `keep.rs` saves, `live.rs` holds Spoolman's WebSocket, `server.rs` asks it, `proxy.rs` passes on. **A print never waits for any
  of it**: they are futures of the component's own, and the ledger's lock is held across no `await` and no write.
- **`spool_use` is one row**: the active spool, what is owed, how far each extruder was followed in which print, and a sending whose
  outcome is not known.

## What counts as used

- **`toolhead.position[3]` beyond the furthest point it had**, for each extruder. So a retraction and its return count nothing, and a
  peak that falls between two of Klipper's statuses is missed by that much, as in Moonraker.
- **Another spool settles the old one first**: the status is read again before the change, what was used until then is the old one's, and
  the furthest point begins anew where the filament is.
- **Out of sight** (the link went, `tillerd` was away) **the same print is counted on, and nothing else**: the same file, begun at the same
  moment of Klipper's clock, not gone back, or ended in it. That is `PrintMet`, which the history uses too. Anything else may have
  been counted by a Moonraker, or belongs to another run of Klipper with other positions, so the points begin anew.
  A spool changed meanwhile gets what comes after the link is back.

## Once, and only once

- **Spoolman takes a length and knows no number of a report**, so how much it has is read from the spool itself: `used_length`.
- **Before the first sending the row is saved with the spool's `used_length`** (a window). Later ones in the window need no
  write. After a crash, what Spoolman's number has grown by is taken off what the row says is owed; that may be more
  than the row knew, and is held against what the same print shows once Klipper is met.
- **The spool is looked at before every sending.** A number off by more than a millimetre means that somebody else changed it, and
  a new window is saved first. If the row cannot be saved, nothing is sent.
- **An answer that was lost, could not be read or was a 5xx leaves the sending open.** `Limits::spoolman_settles_within` later the
  spool is looked at, and as much counts as arrived, at most what was sent. Nothing else is sent before that. A refusal (4xx) or a connection
  that never came about took nothing.
- **The window closes** once nothing is owed at a tick, with every save (`Limits::keep_spool_use_every`, a change of spool) and at an orderly
  end, which also writes a sending that is under way.

**Accepted**, because Spoolman offers nothing to tell them apart:

- Somebody who changes the used length by hand between a sending without an answer and the look after it is misjudged by one
  sending at most; after a crash by what was owed in that window.
- A Spoolman that carries a request out after the look counts it twice.
- A power cut loses what was extruded since the last save and had not been sent, five minutes at most.

## The spool

- **A spool is gone when Spoolman says 404 in its own form**, with a `message`: a proxy before it that lost its way deletes nothing. Asked
  when the WebSocket comes about and before each sending, and told by its `deleted` event. What was owed to it is dropped, and
  the console says so if it was the active one. An archived spool stays active, as in Moonraker.
- **`spoolman_connected` is the WebSocket's state**, and only while it stands is anything reported or passed on. A `Ping` every
  `Limits::ping_every` finds one that hangs.
- **The history's `auxiliary_data`** holds `spool_ids`, the spools active while the job ran, in their order. Whether a spool fed a job is
  the history's to say (`Recorder::is_fed_from`), and it is kept in `JobDetails`.

## The proxy

- **No client names a host.** The path begins with `/v1/` and goes below the configured address; `.`, `..`, their encoded forms, encoded
  slashes and anything that is no plain path are refused before anything is sent. The query is encoded anew.
- **A redirect is never followed**, here and everywhere (`WayOut`): the client is told a 502.
- GET, POST, PUT, PATCH and DELETE alone; `Limits` bounds the request, the answer, the time and how many at once.
- **`http` leads only home and `https` needs a certificate that holds**, which is `WayOut`'s doing. The address is a type of its own, takes no login and
  is shown to clients, as in Moonraker.

## Differs from Moonraker on purpose

- `spool_id: null` is taken by `post_spool_id` and means none. No spool is not listed among a job's `spool_ids`.
- A macro's call without a usable `spool_id` leaves the spool as it is and says so in the console, where Moonraker takes it away.
- The first version's answers carry Spoolman's words, not only the name of the status. Its 401 is told as a 502 there, since
  Mainsail takes a 401 for ours.
- `Set-Cookie` is left out of `response_headers`.
- A restart in a print counts on, where Moonraker begins anew and loses what was not sent.
