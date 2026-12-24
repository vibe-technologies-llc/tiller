---
paths:
  - "crates/tiller-config/src/mqtt.rs"
  - "crates/tiller-config/src/mqtt/**"
  - "crates/tiller-protocol/src/calls/mqtt.rs"
  - "crates/tiller-server/src/mqtt.rs"
  - "crates/tiller-server/src/mqtt/**"
  - "crates/tiller-server/src/access/broker_rights.rs"
  - "crates/tiller-server/src/components/mqtt.rs"
  - "crates/tiller-server/src/power/over_mqtt.rs"
  - "crates/tiller-server/src/sensors/over_mqtt.rs"
  - "crates/tiller-server/tests/server/printer/mqtt.rs"
  - "crates/tiller-server/tests/server/printer/broker.rs"
  - "docs/mqtt.md"
---

# MQTT

Moonraker's `[mqtt]`, its topics, `server.mqtt.{publish,subscribe}` and the remote method `publish_mqtt_topic`. The reference is
`components/mqtt.py`. **Without the section** the calls are `Method not found` and the component is not listed.

## The link

- **`link.rs` holds one connection at a time, each with a client of its own**, a clean session and `Line::number`. So nothing that waited for
  one broker connection is ever sent over the next: what is told is told anew as it is now, and a command that got no line is an error at once.
- **It lives in a task of its own**, aborted with `mqtt::run`, so whatever is slow elsewhere does not keep it from answering the broker's pings.
- **Our `WayOut` opens the wire** and the client only speaks over it: our TLS, no broker outside the home without it, and a pretender in the
  tests. `certificate` replaces whom TLS trusts, for this connection alone.
- **Everything is bounded** (`MqttLimits`). A broker that does not read fills `waiting_messages`, and then whoever tells waits, while Klipper's
  `Subscription` merges what changes. A status is late, never piled up.
- **Whoever wants to hear a topic asks `Mqtt::hear`**, exact topics alone, and drops the `Hearing` when done. The link subscribes and
  unsubscribes after it, again on each new line.
- What is wrong with the broker is a warning in `server.info` and one line in the log for each new reason, never with a password.
  The client id is `tillerd` and letters made by chance.

## Who may command

- **Off unless turned on, and then only with `api_methods` or `api_user`**: Moonraker's default would hand the printer to whoever may write to the
  broker. `ConfigError::MqttApiForAnybody` says so, `import` tells it.
- **`Guest::Broker` with `BrokerRights` is judged at every call**, in `Access::admit` like everybody. Without a user what is named is allowed; with one the user has to exist, and
  one deleted ends it. `access.*` never, since everybody at the broker reads the answer, and `server.mqtt.*` never, as with Moonraker.
- **The emergency stop needs no mention, no user and no place** among the `running_calls`, and no `mqtt_timestamp` holds it back: a wrong clock in
  a phone must not. Only the broker's own word that a message was kept or repeated does.
- **A command never fires late**: `retain` and the repeated flag are refused, silently, as there may be nobody left to answer. `mqtt_timestamp` in
  seconds, milliseconds or microseconds, told apart by size, is refused from before the connection, and one of the last twenty is a duplicate (-10000), as
  Moonraker has it. A stamp that is no time only tells repeats apart.
- Answers wait for the line of their question and go nowhere else. One above `reply_bytes` is answered with 413.

## What is told

- `{instance}/moonraker/status` is retained, with a last will. **Split fields are retained, `klipper/status` is not**, as with Moonraker, since what
  changed last alone would mislead whoever comes later.
- **Home Assistant gets one retained device** (`home_assistant/discovery.rs`) with sensors that read `{instance}/tiller/state`, and never anything with a
  `command_topic`: a test holds that. Its id is that of the beacon, so a new `instance_name` is the same device.
- What was announced and is gone is taken back by first sending it with its platform alone, known from what the broker kept, also from before a restart.
  Thermometers stay while Klipper is away.
- **The camera is an address**, and one leaves only where it needs no token: our own camera, no login needed, an address at home.
- It is told every `home_assistant_told_every`, and at once when the state changes.

## Devices and sensors behind it

- **`Driver::OverMqtt` is a device like the others** (`power.md`). It is never polled: `components/power.rs` looks when it speaks or the line changes. What
  it said over an earlier line counts for nothing, so it is asked with `query_topic`, or shows an error until it speaks.
- **Switching waits for the state that was asked for** until `state_timeout`; another one heard meanwhile is passed over, since many devices first tell the old. That
  is what Moonraker's `discard` is for. `payload_on` and `payload_off` are understood as states before the usual words.
- **A sensor gives the history only what it says now**: a value the broker had kept is shown and no more, or a print would count one from before it.
- A sensor over MQTT falls silent with the line, not by itself, as nobody knows how often it speaks.

## Tests

`broker.rs` is a broker by hand on the loopback address: retained messages, wills, logins, one that stops reading, one that floods. No test and no trial meets another.
