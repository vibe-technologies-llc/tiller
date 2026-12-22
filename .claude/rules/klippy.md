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
process, with time they control, and a binary for working by hand. A behaviour of Klipper's that a test
needs is added to the simulator, never mocked in the test.
