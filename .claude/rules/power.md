---
paths:
  - "crates/tiller-config/src/power.rs"
  - "crates/tiller-config/src/power/**"
  - "crates/tiller-machine/src/gpio.rs"
  - "crates/tiller-machine/src/kernel/gpio.rs"
  - "crates/tiller-protocol/src/calls/power.rs"
  - "crates/tiller-server/src/power.rs"
  - "crates/tiller-server/src/power/**"
  - "crates/tiller-server/src/components/power.rs"
  - "crates/tiller-server/src/components/machine/**"
  - "crates/tiller-server/tests/server/printer/power.rs"
  - "crates/tiller-server/tests/server/printer/relay.rs"
  - "docs/power.md"
---

# Power devices

Moonraker's `[power name]` as `[power.name]` of `tiller.toml`, its calls under `machine.device_power.*` and its notification
`notify_power_changed`. The reference is `components/power.py`; Mainsail's `types/moonraker/DevicesRPC.ts` agrees with it, down to
`is_shutdown`, told for a `klipper_device` alone, and `device_not_found` in the calls for several.

## Where what is

- **`power.rs` and `power/`** hold the devices: `device.rs` what is known of one, a file for each kind, `over_http.rs` the way
  to those on the network, `before_a_print.rs`, `restart.rs`. **`components/power.rs`** has the calls and one future for each device
  that looks at it, times it and takes up what macros and the job queue wished for.
- **`PowerSection` is typed after what a kind can do**; an option it does not take is refused by name. `written.rs` keeps what
  was written for `server.config`. A device over MQTT is in `mqtt.md`.
- **A secret is a `DeviceSecret`, an address a `DeviceUrl`**: hidden when serialised and in `Debug`, the latter but for its origin. A fault
  in `tiller.toml` is `Unreadable`, which names line and column and repeats nothing that is written there, since `toml`'s own shows the
  line. An address comes from the configuration alone: no call takes one.

## Switching

- **`power::switch` is the one way**, for calls, macros, timers, the queue and prints. In the device's turn it looks, resolves `toggle`,
  asks whether it may (`refuse_unless_it_may_change`), switches and only then tells everybody, starts or stops the bound services
  and wishes for the restart. It runs in a task of its own, so a client that hangs up does not leave half of that undone.
- **The lock is `print().refuse_if_on()`**, asked last. A bound service of Klipper's refuses as it would by itself (`machine.md`).
  **`force` of a macro does not loosen it**, unlike Moonraker's: a locked device is switched by nobody during a print.
- **A print and a switching off cannot pass each other**: the device says that it is going off before it asks about a print,
  `start_file` marks the print before it asks `refuse_if_one_is_going_off`. A plug with a delay is going off until that has passed.
- **Off is off for a plug with a delay** from the moment it was told, though it still says on. On takes the delay back.
- **Every look and every switching is bounded** by `Limits::power_answer` per question. The list never asks a device. A call for one
  whose turn is taken gets what is known.

## Before a print

- **`switch_on_what_it_needs` runs in `start_file` before the mark**, since a marked print holds the devices. One print waits at
  a time, for `Limits::print_waits_for_power` at the longest.
- **What was switched on must have led to a ready Klipper without anybody stepping in.** `Meanwhile` counts stops, cancels,
  pauses, restarts and a device of the printer's switched off, and commands apart from those. It is compared beside `may_still_start`, in the step
  that hands the command over. A print whose devices were on already is called off by the former only.
- **Klipper's own pins come after Klipper is ready**, all others before.
- **A silent device does not stand in the way of a Klipper that is ready**; the console says that nobody knows.
- **A print sent to Klipper by a script** (`SDCARD_PRINT_FILE`) does not pass here, as with Moonraker.

## By itself

- **`initial_state` is given at the first answer and never while a print is or may be on**, since `tillerd` may have been restarted in the
  middle of one. A device that answers only after `Limits::initial_power_within` is left alone.
- **The restart waits for Klipper to say `shutdown` or `error`** and is dropped once it is ready, when somebody steps in and
  after `Limits::klipper_restarted_after_power_within`. A stop pressed meanwhile stays a stop.
- **`off_when_shutdown` acts on Klipper going from running to shut down**, not on finding it so.
- **Wishes of macros wait in line at their device**, thirty seconds at most: later they are told as undone. `off` for a locked one is
  a `Deed` that waits for the end of the print (`machine.md`).

## Kinds

- **`mqtt` needs `[mqtt]`** (`ConfigError::MqttMissing`), and is looked at when it speaks, never polled.
- **Shelly** is asked at `/shelly` which generation it is, again after any trouble. The later one takes a digest (RFC 7616, SHA-256) and
  only that: a password never goes to it in the clear.
- **Tasmota's delay is a `Backlog`**, and an empty one takes it back before switching on.
- **A Klipper pin is looked at with a query**, not in the status, which is up to a quarter of a second old and would tell the state
  from before. The status says when to look.
- **A GPIO line is held in a static** (`kernel/gpio.rs`) for as long as the process lives, so that `server.restart` does not let
  go of it. An output already driven keeps its level when it is taken; any other pin starts switched off.
- **Tests use `relay.rs`**, which speaks for every kind on the loopback address, and a pretend `Kernel`. Never a pin of the computer
  the tests run on, and no device on its network.
