---
paths:
  - "crates/tiller-firmware/**"
  - "crates/tiller-klippy/src/firmware.rs"
  - "crates/tiller-server/**"
---

# What runs the printer

`tillerd` reaches whatever runs the printer through the trait `Firmware` in `tiller-firmware`, as `app.firmware()`. Klipper is the
one there is: `Klippy` implements it (`tiller-klippy/src/firmware.rs`, `klippy.md`).

- **The seam is the link and what is asked over it, not a second model of a printer.** Printer objects, G-code, the states and
  Moonraker's words are the shared language: whatever stands in Klipper's place speaks them too, or no client works. So starting a file,
  restarting and `SAVE_CONFIG` are scripts, and `KlippyState` and `PrinterInfo` stay in `tiller-protocol`.
- **What `tillerd` asks for itself is a `Request`**, never the name of a method in a component. Its answer goes to the client as it came.
- **`Snapshot` is what is known without asking.** What another firmware has none of stays empty: `peer`, `endpoints`, and in `info` the paths of a
  configuration, a log and a source, which components already take for "it has none".

## What an implementation owes

- **The stop overtakes everything**: it waits for no script, has no limit, and dropping its `Answer` does not take it back. That is why it is
  a method of its own and no `Request`.
- **`ask` and `query` queue at once**, before they are awaited, so two of them keep their order. Dropping the answer takes back what is not sent yet.
- **What was not sent dies with the link.** Whatever had no answer when it went, sent or not, ends in `HungUp`, and what is asked while it is away in
  `Disconnected`. Nothing is sent again.
- **`Ready` is announced together with the full status.** Before that, only what is safe to ask about is asked about.
- **`before_the_link_went` is the last snapshot before a link was lost**, until the firmware speaks again.
- **`follow` never fails.** Its first update is what is known now, empty while the firmware is away, and everything asked for comes again once it is ready,
  with null for what is gone.
- **A name of a remote method has one holder**, and is free again as soon as its `Registration` is dropped.

The types carry what they can: a `Slot` merges the updates of a slow subscriber, `Events` says `Missed` with the count, and a subscription, a
hold, a listener and a registration each own what ends them when dropped. `tests/link/` in `tiller-klippy` holds the rest for Klipper.

**Whoever looks at a `Snapshot`** (inside `read`, or from `watch`) holds up the link and must not `follow`, `subscribe` or `hold`. Asking and stopping are safe.

## What is Klipper's alone

- **`app.klipper()` is there only if Klipper runs the printer.** `/klippysocket`, passing through methods we do not know, and which Klipper on
  this host is ours ask it, and without Klipper answer as if there were no such thing. Another printer's Klipper is asked with `glance_at`.
- **`runs_the_printer.rs` alone names `tiller_klippy`**, and `tests/server/seam.rs` lists who may reach past the seam through it. A
  component that needs one more thing of the firmware gets it into the trait, unless it is Klipper's alone.
- **There is no setting that chooses.** `App::assemble_without_klipper` is for the tests: `printer/pretend_firmware.rs` prints without a socket or a
  process, to show that the seam is enough. For everything else a test uses `tiller-sim`.

## Why so

- **A trait, not an enum of one variant**: a pretender could not be added from a test. **Behind `dyn`**, since a type parameter would run through `App` and
  every handler. Only asking and beginning to follow allocate for it; a status update is moved through a `Slot`, as before.
- **A crate of its own**: it needs tokio, which `tiller-protocol` must not bring into wasm, and what might take Klipper's place must not need
  `tiller-klippy` for its types, nor `tiller-klippy` the server.
