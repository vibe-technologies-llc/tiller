# tiller

Runs Klipper 3D printers. One Rust project in place of Moonraker and Mainsail:

- **`tillerd`**, a server beside Klipper that speaks Moonraker's API, so slicers, KlipperScreen and
  phone apps that know Moonraker keep working.
- **A website**, served by `tillerd` itself, for any browser on any device.
- **`tiller`**, a native desktop app for Linux, Windows and macOS.
- **Android and iOS apps** on the same core.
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

[`docs/remote.md`](docs/remote.md) takes you from nothing to your printer behind a login page of Cloudflare's, reached
from anywhere.

## Trying it on a printer, and going back

`tillerd` runs in a container beside Moonraker, or in its place, and one command brings Moonraker and Mainsail back
even if `tillerd` is broken: `sudo sh tiller-container.sh back`. [`docs/container.md`](docs/container.md) says how.

## Checking

```sh
cargo xtask check
```

## Licence

AGPL-3.0-only.
