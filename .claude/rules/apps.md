---
paths:
  - "crates/tiller-client/**"
  - "crates/tiller-web/**"
  - "crates/tiller-desktop/**"
  - "crates/tiller-mobile/**"
  - "android/**"
  - "ios/**"
---

# The apps

The website, the desktop app and the two phone apps are one product drawn four times. Someone in a phone
browser has every control someone in the native app has.

- **State, words and numbers live in `tiller-client`**: what is shown, how a temperature or a duration
  reads, which actions are offered and why one is not, what a press sends. If two apps would hold the
  same `match`, it belongs there.
- **`Page::ALL` is the list of pages** for all. A page added to one is added to the others, or an entry
  in the roadmap says which is missing.
- **A view never builds G-code or JSON.** It asks `tiller-client` for the action.
- **Every state is drawn**: not connected, Klipper starting, shut down with its reason, in error, ready,
  printing, paused. A page with nothing to show says what would put something there.
- **Numbers do not jump.** Tabular figures, fixed decimals, room kept for the longest value.
- **A slider sends on release**, and what the printer reports wins once it answers.
- Keyboard reach and visible focus on everything; no meaning by colour alone.

# The session

`Session` in `tiller-client` is the whole conversation, without the socket. Every moment handed to it is
the time since the Unix epoch; the console shows it beside the server's own.

- **The transport takes one `next_frame` at a time, right before writing it.** Frames drained into a queue
  of its own could no longer be overtaken by the emergency stop.
- **It calls `tick` at `next_tick`**, which polls a Klipper that is not ready and keeps the curve at one
  reading a second, and `closed` the moment the socket is gone.
- **After each of these, `take_changes`** says what to draw again: topics, printer objects by Klipper's
  name, and calls that were answered.
- **A `Ticket` holds its own answer.** A view keeps it and reads `outcome` as often as it draws; nobody
  has to collect it. `Changes::answers` carries the problem too, so one place in an app can show every
  refusal, in Klipper's words.
- **A press goes through `press`**, which refuses what `offer` does not offer. It cannot know whether the
  `Question` was asked: that is the app's to do. The console's line goes through `send_typed`, which turns
  a typed `M112` into the emergency stop, since Klipper would queue it.
- **The opening is redone on every connection and every `notify_klippy_ready`.** A step the server does
  not serve, or answers in an unknown shape, is passed over; one it refuses goes back to waiting.
  Moonraker registers Klipper's methods only once it has met Klipper, so "method not found" may not last.
- **Limits, macro parameters and descriptions come from `configfile.settings`**, where section names are
  lowercase while object names keep the owner's spelling: read them with `StatusTree::setting`.
- **`Printer`'s views are kept, not computed on reading.** A new one is refreshed in `Printer::merge` for
  the objects it depends on.
- **`StatusTree` sorts its objects by name.** `serde_json::Map` keeps the order it was given only where some
  crate in the build asks for `preserve_order`, as gpui does, so a list made from one differs between apps.
- **`crates/tiller-client/fixtures/conversation.jsonl`** is the conversation the core is tested against:
  `sent` must match what the session sends, `heard` is given to it, `then` names a moment the test checks.
