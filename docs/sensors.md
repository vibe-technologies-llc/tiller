# Sensors

`tillerd` reads sensors Klipper knows nothing of: a thermometer in the enclosure, a plug that measures what the printer
draws, the temperature of the computer's own disk. Mainsail shows them under Miscellaneous. The last twenty minutes are kept as a curve
for every app that draws one; Mainsail does not yet.

Every sensor is a section of `tiller.toml`, and every number it gives a parameter with a name of its own. `tillerd` reads the
file when it starts. `units` is shown as you write it.

A sensor only shows. It heats nothing and stops nothing: what a print depends on belongs into Klipper's configuration.

## An address that answers

Anything that answers with JSON: Tasmota, Shelly, ESPHome, Home Assistant, a script of your own. `path` leads to the number,
with dots, and counts from 0 in a list.

```toml
[sensor.enclosure]
type = "http"
url = "http://192.168.1.70/sensors"
name = "Enclosure"
parameters.temperature = { path = "bme280.0.temperature", units = "°C" }
parameters.humidity = { path = "bme280.0.humidity", units = "%" }
```

What a **Tasmota** plug measures. One with a password wants it in the address: `/cm?user=admin&password=...&cmnd=Status%208`.

```toml
[sensor.plug]
type = "http"
url = "http://192.168.1.61/cm?cmnd=Status%208"
parameters.power = { path = "StatusSNS.ENERGY.Power", units = "W" }
parameters.energy = { path = "StatusSNS.ENERGY.Today", units = "kWh" }
```

A value of **Home Assistant**, with a long-lived access token from your profile there:

```toml
[sensor.room]
type = "http"
url = "http://192.168.1.10:8123/api/states/sensor.workshop_temperature"
token = "..."
parameters.temperature = { path = "state", units = "°C" }
```

- Leave `path` out where the answer is the number and nothing else.
- `scale` multiplies what came: `0.1` where a device says `215` for 21.5.
- `user` with `password` is a login, `token` a token.
- An address without encryption (`http://`) is only asked in your own network, and no address is followed elsewhere.

## A file of the computer

What Linux knows of its chips lies in files below `/sys/class/hwmon`, `/sys/class/thermal`, `/sys/bus/iio/devices` and
`/sys/bus/w1/devices`. No other file is read.

```toml
[sensor.cabinet]
type = "file"
parameters.temperature = { file = "/sys/class/hwmon/sht3x/temp1_input", scale = 0.001, units = "°C" }
```

The folder `hwmon3` may be `hwmon4` after the next start. Write the name the chip gives itself instead, as above:
`grep . /sys/class/hwmon/*/name` shows them, and `grep . /sys/class/thermal/*/type` those of the thermal zones. Two chips
with the same name have to be told apart by their folders.

## All options

| Option | Without it | What it does |
|---|---|---|
| `type` | | `http` or `file` |
| `name` | the section's name | What the apps call it |
| `poll_interval` | `10` | Seconds between two looks, from 1 to a day |
| `sensor_store_size` | `1200` | How many seconds of the curve are kept, in memory alone |
| `parameters.NAME` | | One number: `path` or `file`, `units`, `scale` |

## When one falls silent

A single miss changes nothing. After three in a row the value is gone, the curve stops, and Mainsail shows a warning that says why, until
the sensor answers again.

`type = "mqtt"` is not there yet.
