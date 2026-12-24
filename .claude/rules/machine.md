---
paths:
  - "crates/tiller-machine/**"
  - "crates/tiller-server/src/host.rs"
  - "crates/tiller-server/src/components/machine.rs"
  - "crates/tiller-server/src/components/machine/**"
  - "crates/tiller-server/src/components/server/klippers_log.rs"
  - "packaging/tillerd.rules"
---

# The host

- **`Machine` is the one door**, and everything behind it is handed in: a root folder (`Tree`), a `Kernel` for what no
  file tells (addresses, CAN bitrates, cameras), a `ServiceManager` for systemd. Tests bring a folder and two
  pretenders. Never call `act` or `power` on a real `Systemd`, not even to see it refused.
- **What a computer lacks is null or empty, never an error**: no D-Bus, no `vcgencmd`, a container. What the owner
  should know of it is a `HostWarning`, shown by `server.info`. An ordinary PC without `vcgencmd` is not warned about.
- **Blocking reads go through `Machine::blocking`**, off the runtime.

## Services

- **A name from outside is only compared, never passed on.** `AllowedServices` knows Klipper's (`klipper`,
  `klipper-1`, `klipper_mcu`), the webcam streamers, our own and `[machine] services`; the unit acted on is the one
  systemd listed. Everything else is refused before systemd is asked.
- **The same list stands in `packaging/tillerd.rules`**; a test compares the two. Change both.
- **Klipper's unit is the one its process runs in**, from the control group of `Snapshot::klippers_process`, remembered
  after it is gone. A number only told, by a Klipper on another host, is not taken, or another printer would pass for ours.
  It counts as Klipper whatever its name, so a print protects it. `klipper` until then.
- **A `Process` is a number, its start time and the boot**, since numbers are used again. `look_for` says `Gone` only
  when that is certain, a zombie included; what cannot be read is `OutOfSight`.
- **Every service of Klipper's kind is refused during a print**, `klipper_mcu` included. The check comes last, after
  everything that waits. It asks Klipper, so nothing that waits may stand between it and the deed.
- **We may be restarted, never stopped or started from here.** `moonraker` means us, since clients say so.
- **A refusal by polkit is `NotPermitted`** and names the file that is missing. Any other keeps systemd's words.
- **Changes are followed by signal**, not polled. The state a service was met in is not announced.

- **Our journal is read with `/usr/bin/journalctl`, for our own unit only**, one reading at a time, the last 5000 lines,
  2 MiB and ten seconds at most. Without the program, the unit or permission there is none: a journal kept only in
  memory (`/run/log/journal`) is closed to an ordinary user.

## Rolling over Klipper's log

- **As Moonraker does it**: Klipper's service is stopped, the log it names renamed to `<name>.<date>_<time>` beside itself,
  where a link leads, and the service started. `components/server/klippers_log.rs`; one at a time.
- **All that can refuse is asked before the stop**: the unit (only the one Klipper's process was seen in, so none for a
  Klipper in a container), the service manager, the log, and last what a restart of the service asks of a print.
- **The log is renamed only once the unit is `inactive` or `failed`**, since systemd answers when a job is queued, not
  done. One still running after `Limits::klipper_stops_within` keeps its log.
- **Klipper is started again whatever went wrong after the stop.** Only a stop that was refused outright leaves it at
  that. A start that fails is said first, in capitals, in place of anything else that went wrong.
- **A `tillerd` that ends in between still has Klipper started** (`components/server/stopped_klipper.rs`). What is about to be
  stopped is written to the store before the print is asked about, and taken out once the start is with systemd. Whoever finds it
  there at the next start starts Klipper. Ending in good order and `server.restart` do so before they are through, within
  `Limits::klipper_started_again_within`, and leave the log as it is; a rollover that has not stopped Klipper by then does not begin.
- **Started is only what is as we left it**: the same boot, the unit stopped or stopping, and systemd's `InvocationID` still that
  of the run we stopped. Another ID means that somebody started and stopped it since, another boot that it is for systemd to
  say what runs. A unit that systemd forgot, one stopped that nothing refers to, has no ID and is started. Whoever stops Klipper by
  hand while it is stopped already leaves no trace, and it is started.
- **No print is asked about before that start**, since what systemd says is stopped prints nothing.
- **A start that systemd refused is owed on**, for the next `tillerd` to try. D-Bus out of reach is tried again at once.
- **Start, stop and restart of a service of Klipper's kind wait for the rollover's turn**, and ask about the print after it. So a
  stop pressed amid one is carried out in the end, and what a person decided is no longer owed.
- **Never over a file**: the folder is held open, what has the name is looked at again, and `RENAME_NOREPLACE` renames it.
  Moonraker deletes what is in the way.

## Another printer

- **Every other Klipper is asked before what would end its print**: its own service, `klipper_mcu`, which serves all of them, the power,
  also when a macro asks, and the CAN bus, whose frame reaches its boards too, whichever interface is asked. `running_klippers` finds the processes that run `klippy.py` in a unit, whatever the unit's name, and
  the server puts `info` and, to one that is `ready`, `objects/query` to the socket named by `-a`
  (`print/beside.rs`, `klippy.md`). One that is shut down, in error, starting or not running stands in nobody's way.
- **One that cannot be asked counts as printing**, in words that name the unit and say why: no `-a`, a relative one, a socket
  that is gone or closed to us, no answer in time.
- **Ours is left out**, by its unit or, while that is not known, by its socket. Its silence must not stand in the way of its restart.
- **What cannot be seen**: a Klipper in no unit of the system's (started by hand, in a person's own systemd, in most containers), one whose
  command line does not say `klippy`, or whose process is hidden from us. None of them is asked about. Two
  Klippers given the same socket answer as one.
- A path from a command line is somebody else's word. It is connected to and never opened, and told nothing but those two questions.
- **Restarting the other one is refused during our own print too**, as for any service of Klipper's kind.

## Power

- **`switch_power` is the one way to it**, for the endpoints and for the macros that call `shutdown_machine` and
  `reboot_machine`, and refuses during a print.
- **`from_macros.rs` serves those two and `set_device_power`** (`power.md`). Klipper waits for no answer, so a refusal is logged and told in the console. Status is up
  to a quarter of a second old, so `print().catch_up()` asks Klipper and waits until the status shows the print,
  whose end is then waited for.
- **`after_print.rs` decides about what waits for a print's end** (safety.md), without clock or link. What waits is a `Deed`: one for the computer, where
  the last one asked for counts, and one for each device to be switched off. The computer comes last.
- **`PutOff` holds those wishes** for the loop and for `tiller.power.waiting` and `tiller.power.call_off`, which takes all of them. One is taken out under the lock before
  it is carried out, so one that was called off is never done, and calling off what is being done already is an error.
  `notify_tiller_power_waiting_changed` is sent under the same lock, so the last one heard is what is true.
- **A `tillerd` run by hand has the real systemd of the computer it is on.** Behind a simulator, never print a file that calls
  `shutdown_machine` or `reboot_machine`: it would be done. Those are tried in tests, with a pretend one.

## Load

- **Sampled every second only while someone is connected.** A gap over five seconds starts the history of thirty anew.
  A reading nobody sampled for is taken at the call, over the time since the last one.
- Throttling is read from the firmware's `get_throttled` in `/sys`, else from `/usr/bin/vcgencmd`, every tenth sample.

## Devices

- **`capture_devices` is a camera's formats and sizes, `camera_controls` what can be set in it**, both asked of the device
  with V4L2 without starting it. Only a node that captures is listed. `cameras.md` says what is made of them.
- **Asking a CAN bus sends a frame**, so it waits its turn (`CanTurn`), is then refused during a print, and takes only an interface this
  computer has. It has not met real hardware, nor have the V4L2 calls.
- `unsafe` is allowed in two places here: the V4L2 `ioctl`s and the CAN socket's address, which `rustix` does not type.
- `libcamera_devices` is always empty: listing them needs `libcamera`, a C++ library.
- `machine.sudo.info` never tries `sudo`, which `NoNewPrivileges` rules out. `sudo_access` is false when asked for.
- USB names come from the system's `usb.ids`, never downloaded.
