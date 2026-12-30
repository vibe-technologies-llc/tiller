# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

Tiller runs Klipper 3D printers. It replaces Moonraker and Mainsail with one Rust project:

- **`tillerd`** runs beside Klipper on the printer's host. It speaks Moonraker's API, so slicers,
  KlipperScreen, phone apps and Mainsail itself keep working against it.
- **`tiller`** is the native desktop app, GPUI, for Linux, Windows and macOS.
- **The phone apps** for Android and iOS, Compose and SwiftUI over the same Rust core. The iOS app is
  built and tested from Linux, and was looked at on an iPhone against the simulator.
- **The web app** is the same pages as a website, for any browser on any device, with nothing to
  install. `tillerd` serves it itself; there is no nginx.
- **Macros** shipped for Klipper: adaptive purging, our own answer to KAMP, parking on pause and cancel, and those of the time-lapse.

Every app speaks the Moonraker API, so it also works against a stock Moonraker.

## Layout

| Path | What |
|---|---|
| `crates/tiller-protocol` | The wire: JSON-RPC, calls and their replies, notifications, printer objects. Builds for wasm |
| `crates/tiller-gcode` | Metadata, thumbnails, bounds and toolpaths out of G-code and the brush that paints them, object labels into it, the language itself for an editor, and the checks before it runs. Builds for wasm |
| `crates/tiller-theme` | Colour tokens, the built-in themes, theme files, the wash of a picture's colour. Builds for wasm |
| `crates/tiller-client` | What every app shares: the session, the printer as known, pages, icons, wording. Builds for wasm |
| `crates/tiller-link` | The WebSocket under a session, with reconnecting, for the desktop and phone apps |
| `crates/tiller-firmware` | What `tillerd` needs of whatever runs the printer: asking, the stop, status, output |
| `crates/tiller-klippy` | Client for Klipper's API socket, the one firmware there is |
| `crates/tiller-config` | `tiller.toml` |
| `crates/tiller-store` | What is kept on disk, on `redb` |
| `crates/tiller-files` | File roots, and everything done in them: listing, changing, uploads, downloads, G-code images, what others change. Linux only |
| `crates/tiller-machine` | The host: services, load, devices, power, updates |
| `crates/tiller-camera` | Cameras of our own: `ffmpeg` run as a program, encoders tried, pictures and video for every viewer. Linux only |
| `crates/tiller-macros` | The files of `klipper/`, embedded, what `tillerd` writes into their variables, how they get into Klipper's configuration, and the tests that render and drive them |
| `crates/tiller-server` | `tillerd`: the registry of endpoints, HTTP, WebSocket, the components |
| `crates/tiller-web` | The website, Leptos compiled to wasm |
| `crates/tiller-desktop` | `tiller`, the GPUI app |
| `crates/tiller-tray` | The icon in the desktop's tray, its menu, and notifications, on Linux, Windows and macOS |
| `crates/tiller-mobile` | The phone apps' native boundary, through UniFFI |
| `crates/tiller-bindgen` | Writes the Kotlin and Swift bindings for it |
| `android/` | The Android app, a Gradle project of its own: Compose over `tiller-mobile`, which it builds itself |
| `ios/` | The iOS app, two Swift packages: `ios/Core` without views, tested on Linux, and SwiftUI over it. `build.sh` builds `tiller-mobile` too |
| `crates/tiller-sim` | `tiller-sim`, a pretend Klipper for tests and for working without a printer |
| `klipper/` | Macros installed into Klipper's configuration |
| `packaging/` | Debian/Ubuntu, Fedora and Arch packages, Windows installer, macOS disk image, the systemd unit, the container and its switch |
| `fuzz/` | Targets for `cargo-fuzz`, a project of its own outside the workspace |
| `xtask/` | `cargo xtask`: the checks, the web build and, behind a feature, the wasm bindings |
| `docs/install.md` | Installing `tillerd` from its package, upgrading, going back and removing it, for the printer's owner |
| `docs/purging.md` | Adaptive purging, parking and meshing, for the printer's owner |
| `docs/pausing.md` | Parking on pause and cancel, for the printer's owner |
| `docs/remote.md` | Reaching a printer from outside through Cloudflare, for its owner |
| `docs/notices.md` | Being told on a phone or on this computer when a print ends, for the printer's owner |
| `docs/container.md` | `tillerd` in a container, and the way back to Moonraker, for the printer's owner |
| `docs/moonraker.md` | Coming from Moonraker with `tillerd import`, for the printer's owner |
| `docs/cameras.md` | Cameras, for the printer's owner |
| `docs/power.md` | Relays, smart plugs and pins, for the printer's owner |
| `docs/updates.md` | Updating Klipper and other programs, going back, recovering, for the printer's owner |
| `docs/sensors.md` | Thermometers and meters Klipper does not know, for the printer's owner |
| `docs/timelapse.md` | Time-lapse, for the printer's owner |
| `docs/lights.md` | Strips of lights that follow a print, for the printer's owner |
| `docs/mqtt.md` | An MQTT broker, Home Assistant, plugs and sensors behind it, for the printer's owner |
| `docs/spoolman.md` | Filament taken off a spool in Spoolman, for the printer's owner |
| `docs/assistant.md` | Letting an AI assistant see a printer and ask, for its owner |
| `docs/desktop.md` | Installing the desktop app on Windows, macOS and Linux, unsigned-build warnings and SHA-256 checks, for its owner |
| `docs/phone.md` | Putting the Android and iOS apps on a phone: building, signing, renewing, for its owner |
| `docs/ROADMAP.md` | Open work |

## Invariants

1. **A print never depends on tiller.** Klipper reads the file itself; `tillerd` may crash, restart or
   update in the middle of a print and the print goes on. `.claude/rules/safety.md`.
2. **The emergency stop is always sent**, ahead of everything queued, with no question asked unless its owner
   chose one for the desktop app's button. `.claude/rules/safety.md`.
3. **A command never fires late.** What could not be sent is dropped, never replayed after a
   reconnect. `.claude/rules/safety.md`.
4. **Nothing disruptive runs during a print**: updates, reboots, service restarts are refused.
   `.claude/rules/safety.md`.
5. **A Moonraker client cannot tell the difference.** Method names, paths, shapes and error codes are
   Moonraker's. `.claude/rules/moonraker-api.md`.
6. **What an outsider names stays inside its root.** `.claude/rules/files.md`.
7. **What is stored is migrated, never discarded.** `.claude/rules/store.md`.
8. **Every app shows the same thing**, because state, words and numbers come from `tiller-client`.
   `.claude/rules/apps.md`.
9. **No test or development run touches a real printer.** `tiller-sim` stands in for one.

## Commands

| Task | Command |
|---|---|
| Everything a push needs | `cargo xtask check` |
| Build | `cargo build --workspace` |
| Test | `cargo nextest run --workspace` |
| One crate's tests | `cargo nextest run -p tiller-protocol` |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| Format | `rust-formatter .` (check: `rust-formatter --check .`) |
| No-comment check | `cargo xtask comments` |
| Fuzz one target, from `fuzz/` | `cargo +nightly fuzz run <target> corpus/<target> seeds/<target> -- -max_total_time=600 -rss_limit_mb=2048 -timeout=10` |
| Build the website into `dist/web` | `cargo xtask web`, with the page of parts `cargo xtask web debug` |
| Pretend printer | `cargo run -p tiller-sim -- --socket /tmp/tiller-sim.sock --gcodes <folder>` |
| Server | `cargo run -p tiller-server -- --config tiller.toml` |
| Come from a Moonraker | `cargo run -p tiller-server -- --config tiller.toml import --from <address> --config <moonraker.conf>` |
| Desktop app | `cargo run -p tiller-desktop -- --page dashboard` |
| Android app, from `android/` | `./gradlew assembleRelease`, its tests `./gradlew test`, lint `./gradlew lintRelease`, format `java-formatter .` |
| iOS app into `dist/tiller.ipa`, unsigned | `ios/build.sh`, its tests on Linux `ios/build.sh test` |
| Build the iOS app, sign it and install it on the connected iPhone, which its owner does | `cargo xtask install-ios`, one already built `cargo xtask install-ios <ipa>` |
| Pictures of every part of the UI, into `dist/lab` | `node .claude/skills/ui-lab/lab.mjs`, then `… keep` to compare the next ones with them |
| The running desktop app as an MCP server | `cargo run -p tiller-desktop -- mcp` |

The website needs the `wasm32-unknown-unknown` target; `wasm-bindgen` comes with `xtask`.
Build output piles up as dependencies and code change: `cargo clean` now and then, a full build takes about a minute.

## Skills

| Skill | For |
|---|---|
| `website` | Build, serve and screenshot the website in a headless Firefox |
| `ui-lab` | Capture every part of the website and the desktop app, compare with what was kept, and find layout faults |
| `desktop` | Run, drive and screenshot the desktop app in a display of its own |
| `android` | Build the Android app, run, drive and screenshot it in the emulator |
| `ios` | Build the iOS app from Linux, run its tests, and what its owner does to sign and install it |
| `klipper-batch` | Run our macros in real Klipper's batch mode and check what it sends the board |
| `mainsail` | Run the real Mainsail against `tillerd` and the simulator, and read what it sends |

## Rules files

| File | Covers |
|---|---|
| `code-style.md` | No comments, imports, paragraphs, lints (always loaded) |
| `errors.md` | One enum per crate, one variant per failure (always loaded) |
| `roadmap.md` | How `docs/ROADMAP.md` is kept (always loaded) |
| `safety.md` | What may be sent to a printer, and when (always loaded) |
| `architecture.md` | Which crate may depend on which, and where a thing belongs |
| `dependencies.md` | Versions, pure Rust, the choices already made, the profile of a development build |
| `tests.md` | One binary per crate, what keeps the tests fast, fuzzing |
| `moonraker-api.md` | Compatibility: names, shapes, codes, where the reference is |
| `server.md` | Registry, components, connections, who may come in, the door to Cloudflare, notices, configuration |
| `store.md` | Tables, schema, migrations |
| `import.md` | Coming from Moonraker: what is read and never sent, `moonraker.conf` into `tiller.toml`, what stays behind |
| `files.md` | Roots, paths, uploads, metadata |
| `gcode-language.md` | Colouring, formatting, explaining and finding G-code: how Klipper reads a line, the reference |
| `viewer.md` | The G-code viewer: decoding toolpaths, the limits, painting without the graphics card, what it costs |
| `gcode-check.md` | Checking G-code before it runs: findings, the dry run, macros tried out, what is never claimed |
| `editor.md` | The G-code editor in `tiller-client`: how a view draws and drives it, the text, mistakes, saving, what it costs in both apps |
| `machine.md` | The host: what is read where, services, power, polkit |
| `cameras.md` | Cameras of our own: the program, encoders, what clients get, settings |
| `timelapse.md` | Time-lapse: when a frame is taken, parking, what is kept, the render, what a print never waits for |
| `firmware.md` | The seam where Klipper is: what an implementation owes, what is Klipper's alone |
| `klippy.md` | Klipper's socket and the simulator |
| `power.md` | Power devices: kinds, the lock, on before a print, what is done by itself |
| `updates.md` | Git repositories forward and back, what is undone after a kill, what is only listed, and how both apps show it |
| `mqtt.md` | MQTT: the link, topics, who may command through a broker, Home Assistant, what is never late |
| `spoolman.md` | Spoolman: what counts as used, why it is counted once, the proxy, the differences from Moonraker |
| `sensors.md` | Sensors beside Klipper: sources, the curve, when one is silent, what the history keeps of one |
| `lights.md` | Addressable lights: the pictures, who wins, the bound on Klipper's pins, WLED, the page in the apps |
| `purge.md` | Adaptive purging, parking and meshing: the macros, the numbers, what it must never do |
| `pause.md` | Parking on pause and cancel: the macros, what is remembered between them, what they must never do |
| `installing.md` | Putting the macros into Klipper's configuration: the two calls, versions, what is never written |
| `apps.md` | What every app shares, and how they stay alike |
| `web.md` | Leptos, the build, how it is served |
| `desktop.md` | GPUI, the pin, threads, the tray and notifications |
| `assistant.md` | `tiller mcp`: what an assistant may read, what it has to ask for, what it never gets |
| `mobile.md` | The phone apps, their native boundary, notifications, the Android app, the iOS app |
| `look.md` | Theme tokens, the default look, theme files |
| `packaging.md` | The packages, the systemd unit, the container, what holds beside Moonraker, CI |
