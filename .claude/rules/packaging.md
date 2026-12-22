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
| `packaging/arch` | Arch, `x86_64` and `aarch64`; `PKGBUILD` builds the checkout around it, `git/` its committed `HEAD` or `TILLER_GIT_SOURCE` |

- **`packaging/build.sh` compiles and `packaging/install.sh` places the files** for all three. A new file in
  a package goes into `install.sh`, and into the spec's `%files`.
- **The website is built before `tillerd`**, or the package serves none. `build.sh` removes `dist/web`,
  runs `cargo xtask web` and fails without `dist/web/index.html`.
- **Baseline CPU**: `build.sh` replaces whatever `RUSTFLAGS` and `-march` the machine sets, since
  `makepkg.conf` may say `native`. It also remaps the builder's paths out of the binaries.
- **A Raspberry Pi installs the `arm64` Debian package**, so it is built on the oldest Debian we
  support, for its glibc.
- `tiller` opens Vulkan, EGL and Wayland at run time, which no dependency scanner sees; each recipe
  lists them by hand.
- The spec states the version itself; CI refuses one that differs from `Cargo.toml`.
- No package names a person, an address or a web page.

## The unit

- `tillerd` runs as Klipper's user, because it writes Klipper's configuration and G-code folders. The
  owner names that user in the instance: `systemctl enable --now tillerd@<user>`. Installing enables
  nothing.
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

## CI

`ci.yml` runs on every push to `master` and every pull request: the same steps as `cargo xtask check`, then
the website and the desktop app on Windows. `macos.yml` builds it on macOS by itself, since that runner can
take hours to come and a waiting job holds back every later run of its workflow. `packages.yml` builds every package on
a `v*` tag or by hand, installs each in a clean container and, on a tag, attaches them to the release. Arch has no
official `aarch64` image, so a third party's is pinned by digest. `pacman` runs with `--disable-sandbox`, since a
container may not set up Landlock. Actions are pinned by commit. No secret is needed by
any of them.
