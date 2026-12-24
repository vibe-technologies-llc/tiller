---
paths:
  - "crates/tiller-config/src/sensor.rs"
  - "crates/tiller-config/src/sensor/**"
  - "crates/tiller-machine/src/measured_file.rs"
  - "crates/tiller-protocol/src/calls/sensors.rs"
  - "crates/tiller-server/src/sensors.rs"
  - "crates/tiller-server/src/sensors/**"
  - "crates/tiller-server/src/components/sensors.rs"
  - "crates/tiller-server/tests/server/printer/sensors.rs"
  - "docs/sensors.md"
---

# Sensors

Moonraker's `[sensor name]` as `[sensor.name]` of `tiller.toml`, its calls `server.sensors.{list,info,measurements}` and
`notify_sensor_update`. The reference is `components/sensor.py`, which knows `mqtt` alone. `http` and `file` are ours; Mainsail
shows whatever `type` says.

- **`SensorSection` is typed after what a kind can do**, as `PowerSection` is, and `written.rs` keeps what was written. `mqtt` is a
  known type that answers `SensorNotBuilt`: its source joins `SensorKind` and hands `Sensor::take` what it hears.
- **An address comes from the configuration alone** and is asked through `WayOut`, so `http://` stays at home and a redirect
  is not followed. A login or a token is a `DeviceSecret`.
- **A file is read below four folders of `/sys` and nowhere else** (`SensorFolder`): one device, one file, both plain names, 4096 bytes.
  `/sys` is full of links, so the names are what is held to, not where they lead. A device is a folder or, since hwmon counts anew at each
  start, the name it gives itself; two of one name are refused.
- **A number is a JSON number or a text that is one**, finite after `scale`, rounded to six places. `true` and `null` are none.
- **`Readings` has no clock**: `take` is one look, `record` one tick of `Limits::sensor_every`. A tick puts the present value on the
  curve and tells the sensors whose values changed, whole, as Moonraker does.
- **Three misses in a row and a parameter is silent**: gone from `values`, its curve stands still, `server.info` warns with the reason, the
  log says it once. Until then the last value stands and the next look comes after ten seconds at most. Moonraker has only the first half, for
  a broker that is gone.
- **One future for each sensor.** A file that hangs in the kernel is waited for, with misses counted meanwhile, and never asked again
  beside that, or every look would cost a thread.
- **The curve is in memory**, `sensor_store_size` ticks of it, and gone with a restart, as in Moonraker. The store has nothing of it.
- **Mainsail reads the units from `server.config`**, `config["sensor NAME"]["parameter_VALUE"].units`, so that reply has these sections
  beside ours. It shows the values under Miscellaneous and never asks for the curve.
- **Without a `[sensor]` the calls are unknown** and the component `sensor` is not listed, or Mainsail would ask for them.
- **`history_field_*` is not built**; `history_fields` is an empty list.
- **No sensor steers anything**: not the power, not a print.
