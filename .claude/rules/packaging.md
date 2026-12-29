---
paths:
  - "packaging/**"
  - ".github/**"
---

# Packaging and CI

`packaging/` builds two packages for each distribution: **`tiller-server`** (`tillerd` with the website
embedded, the macros, the systemd unit) and **`tiller`** (the desktop app, its entry and icon).

| Folder | For |
|---|---|
| `packaging/debian` | Debian 12 and Ubuntu 24.04 and newer, `amd64` and `arm64`; `build.sh [output]` |
| `packaging/fedora` | Fedora, `x86_64` and `aarch64`; `tiller.spec` |
| `packaging/container` | The image, `amd64` and `arm64`; the script that switches; a compose file; `test/` |
| `packaging/arch` | Arch, `x86_64` and `aarch64`; `PKGBUILD` builds the checkout around it, `git/` its committed `HEAD` or `TILLER_GIT_SOURCE`, `desktop/` the checkout's `tiller` alone, without the website and `tillerd` |
| `packaging/windows` | Windows `x86_64` per-user Inno Setup installer; `build.ps1 [output]`, `try.ps1 [assets] [screen]`, `tiller.iss` |
| `packaging/macos` | macOS universal (`arm64` + `x86_64`) `tiller.app` and `.dmg`; `build.sh [output]`, `try.sh [assets] [screen]`, `plist.py` |

- **`packaging/build.sh` compiles and `packaging/install.sh` places the files** for all three. A new file in
  a package goes into `install.sh`, and into the spec's `%files`. `build.sh` takes the packages to build, and without any
  builds both programs.
- **The website is built before `tillerd`**, or the package serves none. `build.sh` removes `dist/web`,
  runs `cargo xtask web` and fails without `dist/web/index.html`, only where `tiller-server` is among the packages.
- **Baseline CPU**: `build.sh` replaces whatever `RUSTFLAGS` and `-march` the machine sets, since
  `makepkg.conf` may say `native`. It also remaps the builder's paths out of the binaries.
- **A Raspberry Pi installs the `arm64` Debian package**, so it is built on the oldest Debian we
  support, for its glibc.
- `tiller` opens Vulkan, EGL and Wayland at run time, which no dependency scanner sees; each recipe
  lists them by hand.
- **The tray and the notifications of `tiller` add no dependency**: they are spoken over D-Bus, which every desktop has.
  `X-GNOME-UsesNotifications` in the entry lets GNOME list tiller among the apps that may notify. The tests need `dbus-daemon`.
- The spec states the version itself; CI refuses one that differs from `Cargo.toml`.
- No package names a person, an address or a web page.

## The unit

- `tillerd` runs as Klipper's user, because it writes Klipper's configuration and G-code folders. The
  owner names that user in the instance: `systemctl enable --now tillerd@<user>`. Installing enables
  nothing.
- It has the groups `video` and `render` for cameras and for encoding on a graphics chip. `packaging/sysusers.conf` is
  installed as `/usr/lib/sysusers.d/tiller-server.conf` so Debian and Ubuntu without `udev` have `render` too:
  `server.postinst` runs `systemd-sysusers` when it is present, RPM applies it on Fedora, and pacman's hook on Arch. The
  groups stay when the package is removed. `ffmpeg` and `git` are recommended, not required. It runs inside the unit, so
  whatever is hardened further is tried with it: `x264` and VAAPI work under `MemoryDenyWriteExecute` and `@system-service`.
- It starts after `klipper.service` but never requires it, and has no `PartOf` or `BindsTo`.
- Hardening stops where the job does: no `PrivateTmp` (Klipper's socket is often in `/tmp`), no
  `ProtectHome` or `ProtectSystem=strict` (the folders are in a home), no `PrivateDevices` (GPIO and
  cameras). `CAP_NET_BIND_SERVICE` allows port 80; `NoNewPrivileges` rules out `sudo`, so host actions
  go through D-Bus and polkit.
- **`tillerd.rules` is the polkit rule**, in `/usr/share/polkit-1/rules.d`, so the owner's own rules in `/etc` come
  first. It allows the *service* `tillerd@<user>`, never the user: another process of the same person gets nothing. It
  allows start, stop and restart of the services on `tillerd`'s own list, a restart of `tillerd` itself, power off
  and reboot. The services the owner named are read out of `/etc/tiller/tiller.toml`, which is root's. A polkit without
  `subject.system_unit` is answered from the process's control group, anchored at the system slice. The rule is
  written in ES5, and polkit is recommended, not required, by the packages.
- `/etc/tiller/tiller.toml` is a configuration file to every package manager: an update keeps the
  owner's edits.
- **An update does not restart `tillerd`**; removing the package stops it.

## The container

- **`tiller-container.sh` is the way there and the way back** (`docs/container.md`, which tells the way back first).
  It is POSIX `sh` with `python3` for asking, which a computer with Moonraker always has. `back` needs neither a
  working container program nor a working `tillerd`: what `rm` leaves running is found by its `TILLER_CONTAINER` and
  ended.
- **Whoever is cut off goes back.** Signals are trapped, and a guard in the background notices a killed script.
  Moonraker is disabled only once `tillerd` answers in its place, and enabled first of all on the way back, so a power
  cut leaves one that comes up. If both do, the port goes to one of them.
- **`.tiller-in-place` is the container's permit for port 7125**, a file in the data folder it cannot start without,
  since it is a `--mount` whose source has to exist. Removing it holds back a container that could not be removed.
- **Moonraker without its port keeps running, deaf, and never tries again.** So `active` proves nothing: the script
  believes only an answer, and restarts instead of starting.
- **`restart: always`, not `unless-stopped`**: `podman-restart.service` of older Podmans knows only that one.
- **`tillerd` is told what is particular to a container by `TILLER_PORT`, `TILLER_SOCKET` and `TILLER_DATA`**, which
  win over the configuration, so the port never has to be edited for a switch, and `--healthcheck` finds the same
  port.
- **The data folder is mounted at its own path**, since Klipper tells absolute ones. The folder of the socket is
  mounted, never the socket, which Klipper makes anew. `pid: host` lets Klipper's process be seen (klippy.md); without
  it a print out of reach counts for a day. The host's network keeps nginx on loopback, where it is a trusted proxy,
  and the visitors' addresses, which a bridge replaces with its own for IPv6 and for the host itself.
- **The computer's `/dev` is mounted, read-only, and rules say what may be opened**: `81:*`, video4linux, and `226:128` and `226:129`, the
  render nodes of two graphics chips, never `card*`, which is the screen. `--device` hands over only what is there when the container is
  made: a camera plugged in later stays unseen, and one that is gone keeps the container from starting after a reboot. Folders under `/dev`
  go with their last device, so they cannot be mounted either. `/dev` is always there, so a host without a device is no case of its own.
- **`/dev` brings the terminals of whoever is logged in**, so `/dev/pts` is covered: by a `devpts` of its own under Podman, whose `--tmpfs`
  would copy the terminals in, and by an empty `tmpfs` under Docker, which knows no `devpts`. So `docker exec` works only without `--tty`.
- **The groups `video` and `render` go in as the host's numbers**, and only where it has them. In `compose.yaml`, which cannot ask, they
  default to Debian's 44 and to 65534, nobody's.
- **Rootless Podman refuses rules for devices**, so there the script gives none, and what the user may open on the host is what counts. The
  switch runs as root; this is for the test, which leaves `compose.yaml` out there.
- **Out of reach**: a Raspberry Pi's own camera, which needs `rpicam-vid` and the media and DMA nodes, and NVENC, which needs NVIDIA's
  container toolkit.
- **Neither D-Bus nor any privilege is given.** Our polkit rule allows a unit's control group, which a container is
  not, so services and power stay out of reach, and `server.info` warns of it. Do not widen the rule for it.
- **Debian slim, not musl on an empty base**: `ffmpeg` and the drivers come from its packages, and musl's allocator made
  listing files cost two to three times the processor time on four cores.
- **The base is Debian 13 while `tillerd` is built on 12**, as for the package. The Mesa of 12 knows no AMD chip newer than 2022.
- **`ffmpeg` is most of the image**: 585 MB on `amd64`, 215 packed, of which it and the drivers are 470. `arm64` gets no VAAPI drivers,
  since its boards have no such chip, and loses Mesa and LLVM, 190 MB which `ffmpeg` pulls in for a window it never opens. That has to be
  forced, since other packages name them; `ffmpeg -version` in the build shows that it still starts.
- **`test/run.sh <image> <tiller-sim>` goes there and back** with a pretend Moonraker and `systemctl`, on ports of its
  own, also with a `tillerd` that does not start and cut off halfway. It needs `docker` or `podman`, rootless too. **It opens no camera of this
  computer**: Podman puts `/dev/null` in the place of each, and with Docker, which cannot, it refuses to run where there is one.

## Beside Moonraker

What holds while both run, or one after the other, read out of both sources:

- **The store is nowhere Moonraker looks.** It serves `config`, `gcodes` and `logs`, and scans only `gcodes`. Its
  database is never opened by us. `backup/database` is shared, each listing the other's files.
- **Both write `.thumbs/<name>-<w>x<h>.png`**, and each removes only the images in its own records. After a rename by
  one, the other's record names pictures that are gone, until the metadata is read again. We never change a file's
  time or size, so Moonraker reads nothing anew when it is back.
- **Both unpack a `.ufp` that was not uploaded**, whichever comes first; the G-code is renamed into place whole by
  both.
- **Klipper calls a remote method on every client that registered it.** With both there, `shutdown_machine` is asked
  of both, and `pause_job_queue` and `start_job_queue` move two queues. In a container ours only says that it cannot.
- **Both report to a Spoolman they are both configured for**, so the filament counts twice. Neither can see it; `docs/container.md` says to
  configure one.
- Moonraker's `enable_object_processing` rewrites whatever arrives in `gcodes`, our uploads included.
- History, users and settings are each one's own.

## Windows and macOS

- **`packaging/icon.py`** makes `.ico` and `.icns` from `packaging/tiller.svg` using `rsvg-convert` or `magick`
  (and `iconutil` on macOS, or direct PNG-in-ICNS packing elsewhere).
- **Windows** (`packaging/windows/`): Inno Setup 7.1.1 (free, always fetched with a pinned URL and SHA-256:
  `windows-2025` brings version 6, which knows no `SetupArchitecture`, and WiX v6 asks for a maintenance fee for commercial use).
  Installs for the current user (`PrivilegesRequired=lowest`, `%LOCALAPPDATA%\Programs\tiller`) with a Start menu
  shortcut carrying `AppUserModelID: "tiller"` to match `APP_ID` in `tiller-desktop`. Upgrades over an existing
  install (`AppId=tiller`, `UsePreviousAppDir=yes`) and warns in words via Windows Restart Manager
  (`CloseApplications=yes`) if tiller is running. Uninstalling leaves `%APPDATA%\tiller` alone.
- **`crates/tiller-desktop/build.rs`** renders `packaging/tiller.svg` with `resvg` into `tiller.ico` and embeds
  icon ID `1` (which gpui's `load_icon` loads) and a `VERSIONINFO` resource from `Cargo.toml` via
  `embed-resource::compile_for` — matching `gpui_platform_windows` so MSVC `link.exe` merges the raw `.res` files
  without `LNK1241`.
- **macOS** (`packaging/macos/`): universal binary (`aarch64-apple-darwin` and `x86_64-apple-darwin` joined by
  `lipo`) built with `MACOSX_DEPLOYMENT_TARGET=12.0` (matching gpui's minimum macOS 12.0). `plist.py` writes
  `Info.plist` from `Cargo.toml`'s version with `CFBundleIdentifier` set to `app.tiller.desktop` — this identifier
  names no person or repository and must never change, because macOS ties settings, Keychain items and permissions
  to it. Signed ad hoc (`codesign --sign -`) and packed into `tiller-<version>-macos.dmg` with an `Applications`
  link. The image is given its size, since `hdiutil` reckons one too small for the app by itself.
- Both `packaging/windows/build.ps1` and `packaging/macos/build.sh` remap builder paths out of the binaries via
  `CARGO_ENCODED_RUSTFLAGS`, matching `packaging/build.sh`.
- Neither Windows nor macOS builds are signed with a paid certificate; `docs/desktop.md` explains the first-run
  warnings and how to verify `SHA256SUMS`.

## CI

`ci.yml` runs on every push to `master` and every pull request: the same steps as `cargo xtask check`, then
the website, and on Windows clippy, `tiller-link` and `tiller-tray` tests under `cargo nextest`, and a build of
the desktop app, whose own tests are for Linux since they need its pretend desktop. Its `ios` job runs `ios/build.sh test` in swift.org's image of Swift 6.4,
pinned by digest. `macos.yml` runs the same lint, `tiller-link` and `tiller-tray` tests, and desktop build on macOS
by itself, since that runner can take hours to come and a waiting job holds back every later run of its workflow.
`packages.yml` builds every package on a `v*` tag or by hand, installs each in a clean container (or silently on
Windows and macOS, opening a window, waiting until it has written its settings, capturing a screenshot under a `screen-*` artifact, closing and uninstalling
while checking that settings remain) and, on a tag, writes `SHA256SUMS` and attaches all `tiller-*` assets to the
release. The image is built and tried there with Docker, by the same `test/run.sh`, and attached with its script as
a file for `docker load`, which the owner chose over a registry for now. The unsigned `.ipa` is built on the `xcode-27` runner, whose Xcode has Swift 6.4 and the iOS
SDK, by `ios/build.sh` with a release of xtool checked against its SHA-256; it needs no Apple account and holds nothing of
the SDK. No job installs it. No APK is attached, since that needs a signing key its owner keeps. Arch has no official `aarch64` image, so a third party's is pinned by digest. `pacman`
runs with `--disable-sandbox`, since a container may not set up Landlock. Actions are pinned by commit. No secret
is needed by any of them.
