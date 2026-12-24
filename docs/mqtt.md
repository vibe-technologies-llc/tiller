# MQTT

`tillerd` can tell an MQTT broker, such as Mosquitto, what the printer does. Home Assistant shows it then, plugs and meters behind the
broker work with a printer, and a script of your own can ask and command, if you let it.

The names of the options and the topics are Moonraker's, and [`tillerd import`](moonraker.md) brings its `[mqtt]` over. `tillerd` reads
`tiller.toml` when it starts.

```toml
[mqtt]
address = "192.168.1.10"
username = "voron"
password = "..."
instance_name = "voron"
```

`instance_name` begins every topic of this printer. Without it that is the name of the computer. **Two printers on one computer need a name
each**, or they speak over each other.

Give `tillerd` an account of its own at the broker. The password stands in `tiller.toml`, which everybody with a login on that computer
can read. It is never shown in an app, an answer or the log.

## What is told

`voron/moonraker/status` says `{"server":"online"}`, and `offline` once `tillerd` ends or the broker loses it. The broker keeps
it for whoever comes later.

What Klipper reports is told if you name it, whole objects or some of their fields:

```toml
[mqtt]
address = "192.168.1.10"
instance_name = "voron"
status_objects = [
  "webhooks",
  "print_stats=state,filename",
  "extruder=temperature,target",
]
status_interval = 5
publish_split_status = true
```

- Without `publish_split_status`, everything that changed goes to `voron/klipper/status` in one message.
- With it, each field has a topic of its own, such as `voron/klipper/state/extruder/temperature`, with `{"eventtime": ..., "value": ...}`, and
  the broker keeps the last one.
- `status_interval` is the least time in seconds between two messages. Without it they come as Klipper reports, up to four times a second.

A macro publishes with `publish_mqtt_topic`, as with Moonraker:

```
{action_call_remote_method("publish_mqtt_topic", topic="alert", payload="Filament is out", use_prefix=True)}
```

`use_prefix` puts `voron/` in front; `qos` and `retain` are there too. Apps use `server.mqtt.publish` and `server.mqtt.subscribe`.

## Home Assistant

Connect Home Assistant to the same broker, with its MQTT integration, and turn it on here:

```toml
[mqtt]
address = "192.168.1.10"
username = "voron"
password = "..."
instance_name = "voron"
home_assistant = true
```

The printer appears there by itself, as a device with its state, the file, the progress, when the print ends, and every temperature
Klipper knows. This needs Home Assistant 2024.11 or newer.

- **There is nothing to press.** Nothing in Home Assistant heats, moves or stops the printer through this.
- **The camera** is there only if it is one that `tillerd` runs itself ([`cameras.md`](cameras.md)) and its picture needs no login. Home Assistant
  then fetches it from the printer's address at home.
- Has your Home Assistant another prefix for discovery than `homeassistant`? Name it as `discovery_prefix`.
- **Turned it off again?** The broker keeps the device. Delete it in Home Assistant, on the device's page.

## Commands over the broker

**This is off by default, unlike Moonraker's, because whoever may write to the broker can then command your printer**: heat it, move it, start a
print. A broker often has one password for every lamp in the house, and a lamp is easily broken into. If you need it, name what may be called and nothing
else:

```toml
[mqtt]
address = "192.168.1.10"
username = "voron"
password = "..."
instance_name = "voron"
enable_moonraker_api = true
api_methods = ["printer.info", "printer.objects.query", "printer.print.pause"]
```

A call goes to `voron/moonraker/api/request` and is answered at `voron/moonraker/api/response`, which everybody at the broker can read:

```json
{"jsonrpc": "2.0", "method": "printer.print.pause", "id": 1}
```

- **`api_methods`** are the calls that may be made, by [Moonraker's names](https://moonraker.readthedocs.io/en/latest/external_api/introduction/).
  `printer.gcode.script` is as good as everything.
- **`api_user`** is one of `tillerd`'s users, whose rights the calls get. Without `api_methods` beside it that is nearly everything. Once the
  user is removed, nothing is done any more.
- One of the two has to be there, or `tillerd` refuses the file.
- **The emergency stop** (`printer.emergency_stop`) always works while this is on, whatever is named, ahead of everything else.
- Logins, keys and passwords are never handled over the broker.
- **A command never comes late.** One that the broker had kept (`retain`) is ignored, and what was sent while `tillerd` was away is lost. Put the time as
  `mqtt_timestamp` into `params`, and a call from before the connection is refused, and one that arrives twice is done once.

Let the broker help: allow only the one account that needs it to write to `voron/moonraker/api/request`.

## A plug behind the broker

It is a device like any other in [`power.md`](power.md), with every option there, the lock during a print among them.

```toml
[mqtt]
address = "192.168.1.10"

[power.printer]
type = "mqtt"
command_topic = "cmnd/printer_plug/POWER"
state_topic = "stat/printer_plug/POWER"
query_topic = "cmnd/printer_plug/POWER"
on_when_job_queued = true
locked_while_printing = true
```

That is a plug with **Tasmota**. One behind **Zigbee2MQTT** has `command_topic = "zigbee2mqtt/plug/set/state"`,
`state_topic = "zigbee2mqtt/plug"`, `status_key = "state"`, `payload_on = "ON"` and `payload_off = "OFF"`.

| Option | Without it | What it does |
|---|---|---|
| `command_topic` | | Where it is switched |
| `payload_on`, `payload_off` | `"on"`, `"off"` | What is sent there |
| `state_topic` | | Where it says what it is |
| `status_key` | the whole message | Where in a message of JSON the state is, with dots |
| `state_timeout` | `2` | Seconds it has to say so, up to 60 |
| `query_topic`, `query_payload` | none | Where to ask for the state, and with what |
| `query_after_command` | `false` | Ask after switching, for one that does not tell by itself |
| `retain_command_state` | `false` | The broker keeps the last command |
| `qos` | `default_qos` | |

- **A state is** `on`, `off`, `1`, `0`, `true` or `false`, or what is sent for on and off.
- **Leave `retain_command_state` off.** With it the broker switches a plug again whenever that comes back, also in the middle of a print.
- **A plug that tells its state only when it changes**, and has neither a `query_topic` nor a state the broker keeps, shows an error after a start
  until it speaks. Turn on `retain` for its state in the plug's own settings.
- If the broker is away, its plugs cannot be switched, and the printer does not notice otherwise. A print goes on.

## A meter or a thermometer behind the broker

It is a sensor like any other in [`sensors.md`](sensors.md), history of prints included. `path` leads to the number in a message of JSON; leave it out where
the message is the number.

```toml
[mqtt]
address = "192.168.1.10"

[sensor.plug]
type = "mqtt"
state_topic = "tele/printer_plug/SENSOR"
parameters.power = { path = "ENERGY.Power", units = "W" }
parameters.energy = { path = "ENERGY.Total", units = "kWh" }
history.used = { parameter = "energy", description = "Energy used", strategy = "delta", report_total = true, precision = 3 }
```

It is read whenever it speaks. Tasmota does so every five minutes; `TelePeriod 10` in its console makes that ten seconds. A sensor that stops
speaking keeps its last value for as long as the broker is there.

## Every option of `[mqtt]`

| Option | Without it | What it does |
|---|---|---|
| `address` | | The broker's address or name |
| `port` | `1883`, or `8883` with TLS | |
| `enable_tls` | `false` | Encrypts the connection |
| `certificate` | those that browsers trust | The file with the certificate of an authority of your own, from `/` on |
| `username`, `password` | none | The account at the broker |
| `client_id` | made by chance | How `tillerd` names itself. No two clients of a broker may have the same |
| `instance_name` | the computer's name | The beginning of every topic |
| `status_objects`, `status_interval`, `publish_split_status` | nothing, `0`, `false` | What is told, see above |
| `default_qos` | `0` | `0` at most once, `1` at least once, `2` exactly once |
| `home_assistant`, `discovery_prefix` | `false`, `"homeassistant"` | See above |
| `enable_moonraker_api`, `api_methods`, `api_user`, `api_qos` | `false`, none, none, `default_qos` | See above |

Without TLS a broker is only reached in your own network. `tillerd` speaks MQTT 3.1.1, which about every broker takes.

## When the broker is away

A print never waits for it. `tillerd` tries again after two seconds and then every thirty at the longest, and Mainsail shows a warning with the reason. What happened
meanwhile is not told later: once it is back, the broker hears how things are then.
