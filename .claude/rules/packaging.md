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
| `packaging/debian` | Debian and Ubuntu, `amd64` and `arm64` |
| `packaging/fedora` | Fedora, `x86_64` and `aarch64` |
| `packaging/arch` | Arch, `x86_64` and `aarch64` |

- **The website is built before `tillerd`**, or the package serves none. Every recipe runs
  `cargo xtask web` first and fails without `dist/web/index.html`.
- **A Raspberry Pi installs the `arm64` Debian package**, so it is built on the oldest Debian we
  support, for its glibc.
- `tillerd` runs as Klipper's user, because it writes Klipper's configuration and G-code folders. The
  unit starts after Klipper but never requires it.
- `/etc/tiller/tiller.toml` is a configuration file to every package manager: an update keeps the
  owner's edits.
- **An update never restarts `tillerd` in a way that touches Klipper.** The unit has no `PartOf` or
  `BindsTo`.

## CI

`ci.yml` runs on every push to `main` and every pull request: the same steps as `cargo xtask check`, then
the website and the desktop app on Windows. `macos.yml` builds it on macOS by itself, since that runner can
take hours to come and a waiting job holds back every later run of its workflow. `release.yml` builds every package on a `v*` tag and attaches them to the release. Actions
are pinned by commit. No secret is needed by any of them.
