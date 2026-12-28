# Installing tillerd from its package

This puts `tillerd` on the computer that runs Klipper, on Debian, Ubuntu, Fedora or Arch Linux, with the website in it. You need a
printer on which Klipper already runs. To try it beside Moonraker without installing anything, use the [container](container.md). The
desktop app has [a guide of its own](desktop.md).

The examples use the user `pi`. Put your own in its place.

## Which package

`tillerd` is in the package `tiller-server`. The package `tiller` is the desktop app, which the printer does not need.

| Computer and system | File |
|---|---|
| Raspberry Pi with a 64-bit system: Raspberry Pi OS 12 or newer, Debian 12 or newer, Ubuntu 24.04 or newer | `tiller-server_<version>-1_arm64.deb` |
| PC with Debian 12 or newer, or Ubuntu 24.04 or newer | `tiller-server_<version>-1_amd64.deb` |
| Fedora 45 | `tiller-server-<version>-1.fc45.x86_64.rpm` or `.aarch64.rpm` |
| Arch Linux | `tiller-server-<version>-1-x86_64.pkg.tar.zst`, or `-aarch64.pkg.tar.*` for Arch Linux ARM |

There is no package for a 32-bit system, so none for a Raspberry Pi 1, Zero or Zero W, nor for any Pi on a 32-bit Raspberry Pi OS.
Older systems, such as Raspberry Pi OS 11, Debian 11 or Ubuntu 22.04, are not supported. This says what
yours is:

```sh
dpkg --print-architecture
cat /etc/os-release
```

`arm64` or `amd64` will do, `armhf` will not. The first command is for Debian and Ubuntu; elsewhere `uname -m` says `x86_64` or
`aarch64`.

## Getting the package

A release has its packages on the Releases page of this repository, with a file `SHA256SUMS`. **There has been no release yet**, so
for now you build the package yourself, in a copy of this repository, as an ordinary user. It takes a while. A package is for the
architecture it was built on, and for that distribution or a newer one, so it can be built on a faster computer of the same kind
and copied over.

On Debian or Ubuntu, which also writes the desktop app's package:

```sh
sudo apt update
sudo apt install build-essential ca-certificates clang curl dpkg-dev git libfontconfig-dev libfreetype-dev libwayland-dev libx11-xcb-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev pkg-config
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --target wasm32-unknown-unknown
. "$HOME/.cargo/env"
packaging/debian/build.sh
```

The packages are then in `deb-artifacts/`. Debian's own Rust is too old, hence `rustup`. If you have it already,
`rustup target add wasm32-unknown-unknown` is all it lacks.

On Fedora, which builds what is committed:

```sh
sudo dnf install git rpm-build 'dnf-command(builddep)'
sudo dnf builddep packaging/fedora/tiller.spec
version=$(sed -n 's/^Version:[[:space:]]*//p' packaging/fedora/tiller.spec)
mkdir -p ~/rpmbuild/SOURCES
git archive --format=tar.gz --prefix="tiller-$version/" HEAD -o ~/rpmbuild/SOURCES/tiller-$version.tar.gz
rpmbuild -bb packaging/fedora/tiller.spec
```

The packages are then in `~/rpmbuild/RPMS/`.

On Arch Linux:

```sh
sudo pacman -S --needed base-devel git
cd packaging/arch
makepkg -s
```

The packages are then in that folder.

## Checking the download

With `SHA256SUMS` in the same folder as the package:

```sh
sha256sum --check --ignore-missing SHA256SUMS
```

It has to name your file with `OK`. A package you built yourself has nothing to be checked against.

## Installing

In the folder of the file, with its full name. On Debian and Ubuntu:

```sh
sudo apt update
sudo apt install ./tiller-server_<version>-1_arm64.deb
```

On Fedora:

```sh
sudo dnf install ./tiller-server-<version>-1.fc45.x86_64.rpm
```

On Arch Linux, where the second command adds what Debian and Fedora bring along by themselves: `ffmpeg` for cameras, `git` for
[updates](updates.md), `polkit` so that services and power can be switched:

```sh
sudo pacman -U ./tiller-server-<version>-1-x86_64.pkg.tar.zst
sudo pacman -S --needed --asdeps ffmpeg git polkit
```

Installing starts nothing.

## Klipper's socket

`tillerd` talks to Klipper over its API socket, so Klipper has to be started with `-a` and a path. It also has to run `tillerd` as
the same user as Klipper, whose folders it writes into. With Klipper running, this shows both:

```sh
ps -ww -eo user:32=,args= | grep '[k]lippy.py'
```

The first word is the user, and the path after `-a` is the socket. `tillerd` looks at `/tmp/klippy_uds`. If yours is elsewhere, as
with an installer that puts it at `/home/pi/printer_data/comms/klippy.sock`, add its whole path to `/etc/tiller/tiller.toml`:

```toml
[klippy]
socket = "/home/pi/printer_data/comms/klippy.sock"
```

If there is no `-a`, add `-a /tmp/klippy_uds` to the command that starts Klipper, in its service file, and restart Klipper while no
print is on.

## If Moonraker runs here

Both want port 7125, so only one of them can serve. Follow [coming from Moonraker](moonraker.md) instead of the next step: it brings
your history and settings over and says how to switch, and back.

## Starting it

Name Klipper's user after the `@`:

```sh
sudo systemctl enable --now tillerd@pi
systemctl status tillerd@pi
curl http://127.0.0.1:7125/server/info
```

It now starts with the computer. In the answer, `"klippy_connected":true` says that it found Klipper. If not, look at the socket
above, and at [the log](#the-log).

## Opening the website

In a browser on your network, open `http://<name or address of the printer>:7125`, such as `http://raspberrypi.local:7125`.
`ip -brief address` on the printer says its address.

**Whoever is on your network comes in without a password.** That is the private address ranges, such as `192.168.x.x`. To ask for a
sign-in, first add a user, on the website under Settings, Users and API key, then set this in `/etc/tiller/tiller.toml` and restart:

```toml
[access]
force_logins = true
```

Do not put port 7125 on the internet. [Reaching a printer from outside](remote.md) says how instead.

Where a firewall is on, it may keep other computers out. With `firewalld`, as on Fedora:

```sh
sudo firewall-cmd --permanent --add-port=7125/tcp
sudo firewall-cmd --reload
```

## Settings and data

| What | Where |
|---|---|
| Settings | `/etc/tiller/tiller.toml`, yours to edit. An upgrade keeps your changes |
| Your files | `~/printer_data` of the user you named, with `config`, `gcodes` and `timelapse`, made if missing, and Klipper's `logs` |
| History, users, app settings | `~/printer_data/tiller.redb` |
| Macros for Klipper | `/usr/share/tiller/klipper` |

A change to the settings holds after `sudo systemctl restart tillerd@pi`. A print goes on meanwhile, since Klipper prints by itself.
Every key has a default, and an unknown one is refused by name. The [README](../README.md) shows what can be set.

## The log

`tillerd` logs to the journal:

```sh
sudo journalctl -u tillerd@pi -e
```

`-f` instead of `-e` follows it.

## Upgrading

First keep a copy of the store, in case you want to go back:

```sh
sudo systemctl stop tillerd@pi
cp ~/printer_data/tiller.redb ~/tiller.redb.before
sudo systemctl start tillerd@pi
```

Then install the newer package as you installed the first. The running `tillerd` is left alone, so a print goes on. Restart it when
it suits you:

```sh
sudo systemctl restart tillerd@pi
```

## Going back to an older version

Keep the older package file. On Debian and Ubuntu:

```sh
sudo apt install --allow-downgrades ./tiller-server_<version>-1_arm64.deb
```

On Fedora:

```sh
sudo dnf downgrade ./tiller-server-<version>-1.fc45.x86_64.rpm
```

On Arch Linux:

```sh
sudo pacman -U ./tiller-server-<version>-1-x86_64.pkg.tar.zst
```

Then restart `tillerd`. If the newer one changed how the store is laid out, the older one refuses it, says so in the log and does not
start. Put your copy back, which loses what was recorded since:

```sh
sudo systemctl stop tillerd@pi
cp ~/tiller.redb.before ~/printer_data/tiller.redb
sudo systemctl start tillerd@pi
```

## Removing it

First disable it, so that nothing is left that starts it:

```sh
sudo systemctl disable --now tillerd@pi
```

Then, on Debian and Ubuntu:

```sh
sudo apt remove tiller-server
```

On Fedora, where without `--no-autoremove` everything that came along would go too, `ffmpeg` and `git` among it:

```sh
sudo dnf remove --no-autoremove tiller-server
```

On Arch Linux:

```sh
sudo pacman -R tiller-server
```

`~/printer_data` stays, with your files, history and users. Klipper is not touched, nor is what "Set up Klipper" added to its
configuration. Your settings stay too: Debian and Ubuntu leave `/etc/tiller/tiller.toml` in place until `sudo apt purge
tiller-server`. Fedora removes an unchanged one and keeps a changed one as `tiller.toml.rpmsave`, Arch as `tiller.toml.pacsave`.
