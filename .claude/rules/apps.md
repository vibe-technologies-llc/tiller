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
