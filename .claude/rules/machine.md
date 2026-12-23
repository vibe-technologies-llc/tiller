---
paths:
  - "crates/tiller-machine/**"
  - "crates/tiller-server/src/host.rs"
  - "crates/tiller-server/src/components/machine.rs"
  - "crates/tiller-server/src/components/machine/**"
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
- **Klipper's unit is the one its process runs in**, from the control group of the `process_id` Klipper tells, remembered
  after it is gone. It counts as Klipper whatever its name, so a print protects it. `klipper` until then.
- **A `Process` is a number, its start time and the boot**, since numbers are used again. `look_for` says `Gone` only
  when that is certain, a zombie included; what cannot be read is `OutOfSight`.
- **Every service of Klipper's kind is refused during a print**, `klipper_mcu` included. The check comes last, after
  everything that waits.
- **We may be restarted, never stopped or started from here.** `moonraker` means us, since clients say so.
- **A refusal by polkit is `NotPermitted`** and names the file that is missing. Any other keeps systemd's words.
- **Changes are followed by signal**, not polled. The state a service was met in is not announced.

- **Our journal is read with `/usr/bin/journalctl`, for our own unit only**, one reading at a time, the last 5000 lines,
  2 MiB and ten seconds at most. Without the program, the unit or permission there is none: a journal kept only in
  memory (`/run/log/journal`) is closed to an ordinary user.

## Power

- **`switch_power` is the one way to it**, for the endpoints and for the macros that call `shutdown_machine` and
  `reboot_machine`, and refuses during a print.
- **`from_macros.rs` serves those two.** Klipper waits for no answer, so a refusal is logged and told in the console. Status is up
  to a quarter of a second old, so `print().catch_up()` asks Klipper itself before anything is done.
- **`after_print.rs` decides about what waits for a print's end** (safety.md), without clock or link. One wish waits at a time;
  the last one asked for counts.

## Load

- **Sampled every second only while someone is connected.** A gap over five seconds starts the history of thirty anew.
  A reading nobody sampled for is taken at the call, over the time since the last one.
- Throttling is read from the firmware's `get_throttled` in `/sys`, else from `/usr/bin/vcgencmd`, every tenth sample.

## Devices

- **`capture_devices` is a camera's formats and sizes, `camera_controls` what can be set in it**, both asked of the device
  with V4L2 without starting it. Only a node that captures is listed. `cameras.md` says what is made of them.
- **Asking a CAN bus sends a frame**, so it is refused during a print, waits its turn and takes only an interface this
  computer has. It has not met real hardware, nor have the V4L2 calls.
- `unsafe` is allowed in two places here: the V4L2 `ioctl`s and the CAN socket's address, which `rustix` does not type.
- `libcamera_devices` is always empty: listing them needs `libcamera`, a C++ library.
- `machine.sudo.info` never tries `sudo`, which `NoNewPrivileges` rules out. `sudo_access` is false when asked for.
- USB names come from the system's `usb.ids`, never downloaded.
