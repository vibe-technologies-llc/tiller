# tiller

Runs Klipper 3D printers. One Rust project in place of Moonraker and Mainsail:

- **`tillerd`**, a server beside Klipper that speaks Moonraker's API, so slicers, KlipperScreen and
  phone apps that know Moonraker keep working.
- **A website**, served by `tillerd` itself, for any browser on any device.
- **`tiller`**, a native desktop app for Linux, Windows and macOS.
- **Android and iOS apps** on the same core. [`docs/phone.md`](docs/phone.md) puts them on your phone.
- **Adaptive purging** for Klipper: the nozzle is primed right beside the part.

Tiller is at its very beginning. [`docs/ROADMAP.md`](docs/ROADMAP.md) lists what is still to be built.

## Try it without a printer

Needs current stable Rust, the `wasm32-unknown-unknown` target and `cargo-nextest`.

```sh
cargo xtask web
cargo run -p tiller-server
cargo run -p tiller-desktop
```

The website is then at `http://localhost:7125`. Without a configuration, `tillerd` looks for Klipper at
`/tmp/klippy_uds` and keeps its files and its store in `~/printer_data`; `--config FILE` names others.

Whoever is on the same network comes in without a password. These settings change that, and open the door to a
proxy or to a name of your own:

```toml
[server]
allowed_hosts = ["printer.example.com"]

[access]
force_logins = true
trusted_networks = ["192.168.1.0/24"]
trusted_proxies = ["192.168.1.2"]
```

`force_logins` asks everybody to sign in once there is a user.

`tillerd` announces itself on your network, by the computer's name, so the desktop app and others that look for a Moonraker
list it without an address typed. `announce = false` under `[server]` keeps it quiet.

To watch several printers, choose the printer's name at the top. On the desktop, add a second printer and choose
**All printers**. On the website, add each printer by address. This browser remembers the list. Choose a name to open
that printer and sign in, or **Remove** to forget it. Each stop names one printer. The stop at the top and Shift+Esc
always stop the printer open in the window.

The desktop app stays in the tray when you close its window and tells you when a print finished, failed, paused or ran out
of filament. [`docs/desktop.md`](docs/desktop.md) covers installing it on Windows, macOS and Linux, and
[`docs/notices.md`](docs/notices.md) says how notices work, also on your phone.

To let one printer's website watch another, allow just the first site's address on the second printer. For example,
put `allowed_origins = ["http://workshop.local:7125"]` under `[server]` on the second printer. On Moonraker use
`cors_domains` under `[authorization]`. This is separate from trusted networks and sign-in. A secure page needs an
https address to watch another printer. Otherwise open its own website, or use the desktop app for Moonraker without one.

[`docs/remote.md`](docs/remote.md) takes you from nothing to your printer behind a login page of Cloudflare's, reached
from anywhere.

Installers of Mainsail's macros and of KAMP keep their files in a folder of their own and link them into `config`. Name
those folders, and what is linked can be read:

```toml
[files]
linked = ["/home/pi/mainsail-config", "/home/pi/Klipper-Adaptive-Meshing-Purging"]
```

Only links in `gcodes`, `config` and `logs` lead there, and nothing in there can be changed through `tillerd`. Write whole paths, `~` is not
understood. `tillerd` does not start with a folder that holds more, such as `/home/pi` or `printer_data`.

Without nginx, `tillerd` hands `/webcam` to a camera streamer on the same computer once you name its port.
[`docs/cameras.md`](docs/cameras.md) has the rest about cameras:

```toml
[cameras.paths]
"/webcam" = { port = 8080 }
```

A relay, a smart plug or a pin can be on before a print, locked during it and off after it.
[`docs/power.md`](docs/power.md) has every kind:

```toml
[power.printer]
type = "shelly"
address = "192.168.1.60"
on_when_job_queued = true
locked_while_printing = true
restart_klipper_when_powered = true
```

A thermometer in the enclosure, a meter in a plug, a chip of the computer's: Mainsail shows them, and their curve is kept.
[`docs/sensors.md`](docs/sensors.md) says how each is read:

```toml
[sensor.enclosure]
type = "http"
url = "http://192.168.1.70/sensors"
parameters.temperature = { path = "bme280.0.temperature", units = "°C" }
```

An MQTT broker hears what the printer does, Home Assistant shows it, and plugs and meters behind the broker work with it.
[`docs/mqtt.md`](docs/mqtt.md) says how, and what to think of before commands come in that way:

```toml
[mqtt]
address = "192.168.1.10"
home_assistant = true
```

[Spoolman](https://github.com/Donkie/Spoolman) learns what each print used, over an outage and a restart too.
[`docs/spoolman.md`](docs/spoolman.md) has the macros and what is counted:

```toml
[spoolman]
server = "http://192.168.1.50:7912"
```

Klipper is updated with one press, and goes back by itself if it does not come up again. Other programs in a Git repository need a few lines.
[`docs/updates.md`](docs/updates.md) says which, and what is left to your package manager:

```toml
[repository.KlipperScreen]
path = "/home/pi/KlipperScreen"
services = ["KlipperScreen"]
```

## Installing it

[`docs/install.md`](docs/install.md) takes you from a package for Debian, Ubuntu, Fedora or Arch Linux to a running
`tillerd`, and through upgrading, going back and removing it.

## Coming from Moonraker

`tillerd import` brings your prints, the settings of Mainsail and Fluidd, your cameras and `moonraker.conf` over, and says what it
cannot. Moonraker is only read. [`docs/moonraker.md`](docs/moonraker.md) takes you through it:

```sh
tillerd import --from 127.0.0.1:7125 --config ~/printer_data/config/moonraker.conf
```

## Trying it on a printer, and going back

`tillerd` runs in a container beside Moonraker, or in its place, and one command brings Moonraker and Mainsail back
even if `tillerd` is broken: `sudo sh tiller-container.sh back`. [`docs/container.md`](docs/container.md) says how.

## Checking

```sh
cargo xtask check
```

## Licence

AGPL-3.0-only.
