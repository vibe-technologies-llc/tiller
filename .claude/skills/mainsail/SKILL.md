---
name: mainsail
description: Run the real Mainsail against tillerd and tiller-sim in a headless Firefox, press things in it and read what it sends and logs. Use when checking Moonraker compatibility by hand, or after a change to what Mainsail calls.
---

# Mainsail against tillerd

Mainsail is somebody else's code: it is served to a browser and never run otherwise, and nothing of it goes
into the repository. Everything lives in a scratch folder, `SCRATCH`.

1. Get `mainsail.zip` of the latest release of `mainsail-crew/mainsail` into an empty folder and unpack it into
   `SCRATCH/www`. In its `config.json` set `"instancesDB": "moonraker"`, `"hostname": "127.0.0.1"` and
   `"port": 17325`. Serve it: `python3 -m http.server 17380 --bind 127.0.0.1 --directory SCRATCH/www`.
2. Write `SCRATCH/tiller.toml` as the `website` skill says, with `port = 17325` and
   `allowed_origins = ["http://127.0.0.1:17380"]` under `[server]`. The path of a Unix socket has room for 107
   bytes: in a deep folder write `socket = "klippy.sock"` and start both programs inside `SCRATCH`.
3. Build `tiller-server` and `tiller-sim`, then start `tiller-sim --socket klippy.sock --gcodes
   SCRATCH/data/gcodes --speed 8` and `tillerd --config SCRATCH/tiller.toml`, in the background. Keep the PIDs
   and stop them by PID.
4. Start `node .claude/skills/mainsail/drive.mjs 17390 17391` in the background. It keeps one Firefox open:

   | Ask | What it does |
   |---|---|
   | `curl -d http://127.0.0.1:17380/ 127.0.0.1:17390/go` | Opens a page |
   | `curl -d 'having(".v-list-item", "machine")[0].click()' 127.0.0.1:17390/eval` | Runs a script in it; `return` answers |
   | `curl -d 'return frames_seen.splice(0)' 127.0.0.1:17390/eval` | What went over the WebSocket, both ways |
   | `curl -d SCRATCH/shot.png 127.0.0.1:17390/shot` | A screenshot, to look at |
   | `curl 127.0.0.1:17390/log` | What Mainsail logged, and every request that failed |

5. Walk through: opening with Klipper away and then there; a print started, paused, resumed, cancelled, one that
   completes; the stop, `RESTART` and `FIRMWARE_RESTART`; the file list with thumbnails, an upload, a rename; the
   console; history; a setting that survives a reload; a camera added, changed and removed; `moonraker.conf`
   saved with a restart, also during a print; the log panel; a backup and a reset of the settings.

**With forced logins** Mainsail stops at `Unauthorized`, since it has no login. To see it as if signed in, copy
`drive.mjs` into `SCRATCH` and have its `WebSocket` add `?access_token=` to the address of `/websocket`. Fluidd has a login
page: put `fluidd.zip` of `fluidd-core/fluidd` in place of Mainsail, with `"endpoints": ["http://127.0.0.1:17325"]` in its `config.json`.

A socket that closes by itself, an error in the log and an answer Moonraker would not give are defects of ours.
**Never press reboot, shutdown or a service's buttons**: this `tillerd` runs on the real host. Not defects: 404 for
`.theme/default.json` and namespaces nobody wrote yet, `klippy.log` missing (the simulator names a Raspberry Pi's
folder), the hint about missing macros (the simulator has none of Klipper's sample ones), and the toast of an
upload without its name, where Mainsail reads a field Moonraker does not send either.
