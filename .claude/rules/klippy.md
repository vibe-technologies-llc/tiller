---
paths:
  - "crates/tiller-klippy/**"
  - "crates/tiller-sim/**"
---

# Klipper's socket and the simulator

- A Unix socket carrying JSON objects ended by `0x03`, both ways. Replies are matched by `id` and come
  out of order; an object without an `id` is an update shaped by the `response_template` we subscribed
  with.
- Klipper refuses a request with `{"error": {"error", "message"}}`; the message is for the person.
- After connecting: `info` until the state is `ready`, `objects/list`, then one subscription holding the
  union of what every client asked for, and `gcode/subscribe_output`. Klipper forgets all of it on a
  restart, so it is done again.
- `gcode/script` answers when the script is finished, which for a heat-up is minutes. It has no timeout,
  and nothing waits behind it.

`tiller-sim` is that socket with a pretend printer behind it: heaters that warm, moves that take time, a
file that prints. It answers in Klipper's own shapes and words. It is a library so tests start one in
process, with time they control, and a binary for working by hand
(`cargo run -p tiller-sim -- --gcodes <folder> --speed 10`). A behaviour of Klipper's that a test needs is
added to the simulator, never mocked in the test.

- **Time moves only in `Simulator::advance`.** What was written to the socket before the call is read
  before time moves, so a test needs no settling. Awaiting a script that waits on heat, or on more than a
  second of queued moves, hangs until something advances: send it, advance, then read the reply.
- What must first cross another task, such as `tillerd`, is awaited with `Simulator::until`.
- **`SimulatedPrinter` is the state machine**, without sockets or clocks: requests and elapsed time in,
  `Effect`s out. `Klippy` in it is one run of the host and is thrown away at a restart; `Plant` is what
  outlives it: temperatures, filament, an MCU still shut down. `Socket` moves the bytes.
- A command's refusal is a variant of `Refusal`, whose text is Klipper's, to the letter.
- Klipper's surprises, kept: a move is answered when queued, not when made; an unknown command is output and
  no error; a last line without a newline is not printed; a shutdown leaves the targets and turns a print
  to `paused`; after a shutdown `RESTART` ends in `error` and only `FIRMWARE_RESTART` helps; `gcode_move.speed`
  is in mm/min.
- Before `ready` only `gcode`, `webhooks` and `configfile` exist, and no `pause_resume/*`, as in a Klipper whose
  configuration has not loaded. A restart is 1 s without a socket, then 2 s of `startup`.
- Not as in Klipper: a query is answered at once rather than at the next quarter second, moves have no
  acceleration, the mesh does not bend them, and a client that does not read is never hung up on.
