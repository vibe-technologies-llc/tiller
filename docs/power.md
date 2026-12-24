# Power devices

`tillerd` switches what your printer hangs on: a relay, a smart plug, a pin of Klipper's or of the computer itself. It is
on before a print, stays on during it, and can go off after it.

Every device is a section of `tiller.toml`. The names of the options are Moonraker's, so a `[power printer]` of a
`moonraker.conf` becomes `[power.printer]` with quotes around its texts, which [`tillerd import`](moonraker.md) does for you.
`tillerd` reads the file when it starts.

Both apps of tiller list the devices on the page Machine, with a switch for each. Mainsail, Fluidd, KlipperScreen and the phone apps show the devices as they do with Moonraker. Mainsail puts the one named
`printer` beside its own power menu and hides names that begin with `_`.

## A plug that follows the prints

```toml
[power.printer]
type = "shelly"
address = "192.168.1.60"
password = "..."
on_when_job_queued = true
locked_while_printing = true
restart_klipper_when_powered = true
off_when_shutdown = true
```

- **`on_when_job_queued`**: a print you start switches it on first. The print begins once Klipper is ready, and only if
  nothing happened in between: a stop, a cancel, a restart, a command or the device going off again calls it off, and so
  does a minute without Klipper. The console says so, and nothing starts later by itself. A job put into the queue
  switches it on too.
- **`locked_while_printing`**: nobody switches it during a print, no app and no macro.
- **`restart_klipper_when_powered`**: Klipper usually needs a restart once its board has power again. It gets a
  `FIRMWARE_RESTART` after `restart_delay` seconds (1), unless it is ready already.
- **`off_when_shutdown`**: off when Klipper shuts down, after `off_when_shutdown_delay` seconds (0).

Never put the computer `tillerd` runs on behind a plug it switches, unless the plug waits first (`timer`, below).

## Off after a print

A macro asks for it. Put this at the end of your `END_PRINT`:

```
{action_call_remote_method("set_device_power", device="printer", state="off")}
```

If the device is locked, `tillerd` waits until the print is complete and then switches it off. A failed print or another one
calls that off. Let the hotend cool down first if its fan hangs on the same plug, or the heat creeps up:

```
TURN_OFF_HEATERS
TEMPERATURE_WAIT SENSOR=extruder MAXIMUM=50
{action_call_remote_method("set_device_power", device="printer", state="off")}
```

`state` can be `on`, `off` or `toggle`. A device that is not locked is switched at once, also during a print. Moonraker's
`force` does not open the lock here: leave a device unlocked that a macro has to switch during a print.

## The kinds

**Shelly**, both generations. `output_id` chooses the relay (0).

```toml
[power.printer]
type = "shelly"
address = "192.168.1.60"
password = "..."
```

**Tasmota.** `output_id` chooses the relay (1).

```toml
[power.printer]
type = "tasmota"
address = "192.168.1.61"
password = "..."
```

**Home Assistant**, with a long-lived access token from your profile there. `domain` is `switch` unless you say
otherwise, `status_delay` the seconds it takes to report a change (1).

```toml
[power.printer]
type = "homeassistant"
address = "192.168.1.10"
port = 8123
device = "switch.printer"
token = "..."
```

**Anything with addresses for on, off and its state.** The answer of `status_url` is `on`, `off`, `1`, `0`, `true` or
`false`, or JSON in which `status_key` leads to one of them. `method` is `GET` unless you write `POST` or `PUT`.

```toml
[power.printer]
type = "http"
on_url = "http://192.168.1.62/relay/on"
off_url = "http://192.168.1.62/relay/off"
status_url = "http://192.168.1.62/relay"
status_key = "relay.state"
```

**A pin of Klipper's**, an `output_pin`, or a `gcode_macro` that takes `VALUE` and keeps it in `variable_value`.

```toml
[power.light]
type = "klipper_device"
object_name = "output_pin light"
```

**A pin of the computer.** `!` in front turns it around, for relays that are on while the pin is low. The user
`tillerd` runs as has to be allowed to use pins, on Raspberry Pi OS with `sudo usermod -aG gpio pi`. When `tillerd` ends, the
kernel lets go of the pin, and what it does then depends on the chip; `tillerd` starting again keeps a pin as it finds it.
This has not met a real chip yet.

```toml
[power.printer]
type = "gpio"
pin = "gpiochip0/gpio26"
```

**A plug behind an MQTT broker** is `type = "mqtt"`. [`mqtt.md`](mqtt.md) has the broker, an example for Tasmota and Zigbee2MQTT, and the options.

## Every option

| Option | Without it | What it does |
|---|---|---|
| `initial_state` | as it is | `"on"` or `"off"` when `tillerd` starts, never during a print |
| `on_when_job_queued` | `false` | On before a print and when a job is queued |
| `locked_while_printing` | `false` | Not switched during a print |
| `off_when_shutdown`, `off_when_shutdown_delay` | `false`, `0` | Off when Klipper shuts down |
| `restart_klipper_when_powered`, `restart_delay` | `false`, `1` | Restarts Klipper once the power is on |
| `bound_services` | none | Services started with the device and stopped with it |
| `timer` | none | Pins: off again after so many seconds. Shelly and Tasmota: off so many seconds after you ask |
| `poll_interval` | `30` | Seconds between two looks at a device on the network |
| `restrict_action_processing` | `true` | `false`: services and the restart also follow a device somebody else switched |
| `protocol` | `"http"` | `"https"` for Shelly, Tasmota and Home Assistant |
| `user` | `"admin"` | Beside `password`, for Tasmota, `http` and the first generation of Shelly |

A bound service other than Klipper's and `tillerd`'s own has to be named under `[machine] services` as well.

## Passwords and addresses

- Passwords, tokens and whole addresses never leave `tillerd`: apps see `hidden` and the host. They do stand in
  `tiller.toml`, which everybody with a login on that computer can read, so give a device a password of its own.
- `http` only works on your home network. `https` needs a certificate that browsers trust.
- No app can add a device or change its address. Only this file does.

## When a device does not answer

It gets five seconds, then the app shows an error and the console or the log says why. It is asked again after ten. Other
devices do not wait for it, and neither does the emergency stop.
