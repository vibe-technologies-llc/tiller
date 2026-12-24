# tillerd in a container

`tillerd` as a container installs nothing on the printer's computer, and Moonraker and Mainsail stay where they
are. One script, `tiller-container.sh`, tries it, switches to it and goes back.

## Back to Moonraker and Mainsail

```sh
sudo sh tiller-container.sh back
```

That works whatever state `tillerd` is in, also when Docker itself is broken, and as often as you like. It takes the
container away, starts Moonraker, has it start with the computer again and checks that it answers. A print goes on
while you switch, since Klipper prints by itself; during one the script asks first.

Without the script it is the same by hand:

```sh
sudo docker rm --force tiller
sudo systemctl enable moonraker
sudo systemctl restart moonraker
```

`restart`, not `start`: a Moonraker that found its port taken keeps running without it.

## Trying it

You need Docker or Podman, and the image for your computer: `arm64` for a Raspberry Pi with a 64-bit system, `amd64` for
a PC. A 32-bit system is not supported.

```sh
sudo docker load --input tiller-container-arm64.tar.gz
sudo sh tiller-container.sh beside
```

`tillerd` is then on port 7126 beside Moonraker, which is left alone: `http://<your printer>:7126`. Both control the same
printer. `back` takes it away.

## Switching to it

```sh
sudo sh tiller-container.sh instead
```

That first tries `tillerd` beside Moonraker, then stops Moonraker and starts `tillerd` on port 7125. Mainsail, slicers and
KlipperScreen now talk to it without a change, and our own website is on port 7125. If `tillerd` does not answer or does
not find Klipper, or the script is cut off halfway, it goes back by itself. It stays that way after a reboot.
`status` says who serves the printer.

A newer image is taken up by loading it, then `back` and `instead`.

## Cameras

[Cameras](cameras.md) are put on as with an installed `tillerd`, and so is the [time-lapse](timelapse.md). `ffmpeg` is in the image, and the
script lets the container use what your computer has. There is nothing to set up, and nothing is missed if it has neither camera nor
graphics chip. So far this has been tried with a test picture and an AMD chip, not with a real camera.

- **USB cameras**, also one plugged in later, and **network cameras**.
- **The graphics chips of Intel and AMD** in a PC, up to two of them, encode video. Without one the processor does.
- **The encoder of a Raspberry Pi 4 or older** is handed over too.

These do not work from a container:

- **A Raspberry Pi's own camera**, the one on the ribbon cable. Let a streamer such as crowsnest keep it, and name it under
  [`[cameras.paths]`](cameras.md#cameras-of-another-streamer), or install `tillerd` as a package.
- **NVIDIA's encoder**, which needs NVIDIA's own container toolkit. The processor encodes instead.

The container sees the names of everything in `/dev`, but may open only cameras and graphics chips. That is what lets it find a
camera you plug in later. `status`, `back` and a reboot do not mind if a camera is gone.

## What does not come along

- **Moonraker's database is neither read nor changed by itself.** Under `tillerd`, Mainsail starts with its default settings, and there
  is no history from before, until you bring both over with [`tillerd import`](moonraker.md#in-a-container). Do that while Moonraker still
  runs. Users and the API key never come along. Back at Moonraker all of it is there again.
- **If Moonraker asked for a sign-in, `tillerd` does not** until you give it a user and `force_logins`: whoever is on your network
  comes in. A slicer that sends Moonraker's API key is refused; take the key out of its settings.
- **Prints made meanwhile are in the history of `tillerd` only.**

## What is left in `printer_data`

Moonraker's files and yours stay byte for byte as they were, apart from what you change yourself. New are:

- `tiller.redb`, where `tillerd` keeps its own things. Moonraker never looks at it. Delete it once you are done.
- `timelapse/` and `timelapse_frames/`, empty until you turn on the [time-lapse](timelapse.md).
- `backup/database/`, only if you make a backup with `tillerd`.
- `gcodes/**/.thumbs/`, the pictures of your files. Both programs write them, under the same names.
- `.tiller-in-place`, while `tillerd` is in Moonraker's place.

A `.ufp` package in `gcodes` is unpacked, as Moonraker does. With Podman the script enables `podman-restart.service`, with
Docker `docker.service` if it was not, and leaves it enabled.

## While both run

- Use one of the two to queue and start prints: each has a job queue of its own.
- A macro that calls `shutdown_machine` or `reboot_machine` reaches both. Moonraker does it; `tillerd` says in the console that it cannot.
- Write `[spoolman]` into the configuration of only one of the two, or the filament is taken off your spool twice.
- A file renamed in one can lose its picture in the other. Reading its metadata again brings it back.

## What a container cannot do

`tillerd` lists most of it as a warning when you open it.

- **Shut down or restart the computer**, or the services on it, Klipper's included, also from a macro. `RESTART` and
  `FIRMWARE_RESTART` work, as they go to Klipper itself. Else `sudo systemctl restart klipper` in a terminal.
- **Show a Raspberry Pi's own camera, or encode on an NVIDIA card**, see [Cameras](#cameras).
- **Open a terminal inside it** with `docker exec --tty`. Without `--tty` it works.
- **Follow a link out of `printer_data`**, such as Mainsail's `mainsail.cfg`, also with `linked` under `[files]`: the folder it leads to is
  not in the container.
- **See a disk mounted into `printer_data` after it started**, until the container is started again.

An installed package does all of these.

## Settings

`/etc/tiller/tiller.toml` is read if that folder is there when the container is made; without it the defaults hold. The port, the data
folder and Klipper's socket come from the script, whatever the file says, and `address` under `[server]` has to stay as it is.
Where your printer is not laid out as usual, name what differs in front of every call:

```sh
sudo TILLER_USER=pi TILLER_DATA=/home/pi/printer_data TILLER_SOCKET=/tmp/klippy_uds sh tiller-container.sh beside
```

`TILLER_CONFIG` (the folder of `tiller.toml`), `TILLER_IMAGE`, `TILLER_PORT`, `TILLER_TRIAL_PORT`, `TILLER_CONTAINER` and `MOONRAKER_SERVICE` are there too, for a computer
with several printers.

## With compose

`compose.yaml` is `beside` for those who keep their containers that way. It takes `TILLER_HOME`, `TILLER_UID` and `TILLER_GID`
from the environment or a `.env` file. The switch to port 7125 is the script's: compose cannot stop Moonraker, and both would
want the port after a reboot. `back` takes a container started by compose away as well.

For cameras and graphics chips it needs the numbers of two groups, which differ between computers. `getent group video render` shows
them; write them into `TILLER_VIDEO_GID` and `TILLER_RENDER_GID`. Without them the first is 44, as on Debian, and graphics chips stay
unused. Podman has to run it as root: without, it takes no rules for devices.

The container uses the network of the computer, and that is meant so. Behind a bridge, visitors by way of nginx, over IPv6 or
from the computer itself come from the bridge's address: `tillerd` cannot tell who is at home, and Mainsail through nginx is
asked to sign in. Nor could apps find the printer by themselves.

## Building the image

```sh
docker build --file packaging/container/Containerfile --tag tiller .
```

With Podman add `--format docker`, or the image loses its health check. It takes long on a Raspberry Pi. The finished image is about
600 MB, 220 MB packed, nearly all of it `ffmpeg` and the drivers for graphics chips.
