---
name: desktop
description: Run, drive or screenshot the tiller desktop app in a display of its own, without touching the owner's desktop, settings or printer. Use when checking a change to tiller-desktop by eye, or when asked to launch or screenshot it.
---

# Running the desktop app in isolation

1. In the background: `.claude/skills/desktop/run.sh FOLDER [--page files]`, with an empty scratch folder. It
   starts a session bus, a virtual compositor and the app with settings of its own in `FOLDER`, and prints
   `ready on DISPLAY=:77` (or the next free number). Stopping it stops all of them; stop it by PID.
2. Screenshot: `DISPLAY=:77 import -window root shot.png`, then look at it.
3. Drive it: `DISPLAY=:77 xdotool mousemove 60 90 click 1`, and `xdotool type` after focusing the window.

`DISPLAY_SIZE=760x620` sets the size of the display. The window takes its own from
`FOLDER/config/tiller/desktop.toml`, which also saves typing an address:

```toml
version = 3
[window]
width = 720.0
height = 560.0
[[printers]]
name = "Bench"
address = "127.0.0.1:17311"
```

- **A printer to follow** is `tiller-sim` behind `tillerd`, as the `website` skill sets them up. Every state is
  real there: `POST /printer/emergency_stop` shuts down, `/printer/restart` then gives an error, and
  `tiller-sim --speed 0.25` makes a firmware restart last long enough to see Klipper starting.
- **One `FOLDER` is one app**: a second start with the same `XDG_CONFIG_HOME` raises the first window and exits. Start by
  hand only with `DISPLAY` set to the printed one, or the window opens on the owner's desktop. There is no window manager
  on this display, so nothing shows whether a window was raised, only that its page changed.
- **The bus is the app's own and starts no services** (`bus.conf`), so the owner's keyring is out of reach. Keep it so:
  a bus with the usual configuration would start the real one. Without more there is no secret store.
- **`SECRETS=willing run.sh …` adds a pretend one**, `secrets.py`, which keeps its entries in `FOLDER/secrets.json` over a
  restart. `locked` is a prompt that is dismissed and `silent` one that nobody answers; write another word into
  `FOLDER/secrets.mood` to change it while it runs. Only invented keys go into it.
- **`TRAY=yes run.sh …` adds a pretend tray and notifications**, `tray.py`; without them closing the window ends the app. What it
  shows is in `FOLDER/tray.json` (words, and the menu with its ids), `FOLDER/tray.pam` (the icon) and `FOLDER/notices.json`.
  Press an entry with `busctl --address="$(cat FOLDER/bus.address)" call SERVICE /MenuBar com.canonical.dbusmenu Event isvu ID
  clicked s "" 0`, `SERVICE` being the one in `tray.json`, and the last notification with `kill -USR1 "$(cat FOLDER/tray.pid)"`.
  Both pretend services need `python3-gobject`; their logs, `tray.log` and `secrets.log`, say so.
- **Close the window with `close.py ID`**, `ID` from `xdotool search --class '^tiller$'`. `xdotool windowquit` wants a window manager.
- `--page parts` shows every part in every state.
- **A film is played by the system's player**, through `xdg-open`, out of `FOLDER/cache/tiller/films`. Put a script of that
  name first on `PATH` before `run.sh`, one that writes down what it was given, or the owner's player opens.
- Clicks are relative to the display, the window is centred in it: `xdotool mousemove --window ID X Y click 1`.
- `--own-decorations` shows our title bar only on Wayland; a bare X server has none to replace.

Modifiers do not reach the window on this display, so neither capitals nor a colon can be typed. An address without a port
means 7125: to type one, run everything under `unshare -rn` with `ip link set lo up`, where that port is free and nothing
else on the network can be reached. Test key
combinations with `#[gpui::test]`.
