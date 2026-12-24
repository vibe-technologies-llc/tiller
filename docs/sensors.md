# Sensors

`tillerd` reads sensors Klipper knows nothing of: a thermometer in the enclosure, a plug that measures what the printer
draws, the temperature of the computer's own disk. Mainsail shows them under Miscellaneous. The last twenty minutes are kept as a curve
for every app that draws one; Mainsail does not yet. Tiller's website and desktop app show each value among the temperatures: a unit of
°C or °F is drawn in the same chart, any other with a small line of its own.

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

## Behind an MQTT broker

A sensor that speaks MQTT is `type = "mqtt"` with its `state_topic`. [`mqtt.md`](mqtt.md) has the broker and an example.

## In the history of prints

What a print drew, or how warm the enclosure got, can stand beside each print. Give the sensor a line for every number the history
is to keep, with a name of your own:

```toml
[sensor.printer]
type = "http"
url = "http://192.168.1.61/cm?cmnd=Status%208"
parameters.energy = { path = "StatusSNS.ENERGY.Total", units = "kWh" }
parameters.power = { path = "StatusSNS.ENERGY.Power", units = "W" }
history.used = { parameter = "energy", description = "Energy used", strategy = "delta", report_total = true, precision = 3 }
history.most = { parameter = "power", description = "Most power", strategy = "maximum" }
```

Mainsail shows them as columns of its history and in the details of a print, and what `report_total` adds up among the statistics.

| `strategy` | What a print gets |
|---|---|
| `basic` | The last value, if you name none |
| `delta` | How much the value grew: for a meter that counts on. Take one that does not begin anew at midnight |
| `average` | The average of all values |
| `maximum`, `minimum` | The highest, the lowest |
| `accumulate` | All values added up: for a device that says what it used since it was last asked |
| `collect` | Every different value, the last hundred of them. It has no totals |

| Option | Without it | What it does |
|---|---|---|
| `parameter` | | Which number of this sensor |
| `description` | the parameter's name with "tracker" | The title in the history |
| `units` | those of the parameter | |
| `init_tracker` | `false` | Begin with the value from before the print. With `delta`, what was used up to the first look counts as well |
| `exclude_paused` | `false` | Leave out what is measured while the print is paused |
| `report_total` | `false` | Add up all prints |
| `report_maximum` | `false` | Keep the highest of all prints |
| `precision` | | Decimal places |

A look is taken every `poll_interval`, so what happened since the last one is missing at the end. If `tillerd` starts again in the middle of
a print, the print goes on counting; of an average the last five minutes before may be missing. Totals are kept for as long as the line is there: a print that
ends without it, or under another name, lets them go.

## All options

| Option | Without it | What it does |
|---|---|---|
| `type` | | `http`, `file` or `mqtt` |
| `name` | the section's name | What the apps call it |
| `poll_interval` | `10` | Seconds between two looks, from 1 to a day. One over MQTT is not asked, it speaks |
| `sensor_store_size` | `1200` | How many seconds of the curve are kept, in memory alone |
| `parameters.NAME` | | One number: `path` or `file`, `units`, `scale` |
| `history.NAME` | | What each print keeps of a number, as above |

## When one falls silent

A single miss changes nothing. After three in a row the value is gone, the curve stops, and Mainsail shows a warning that says why, until
the sensor answers again.
