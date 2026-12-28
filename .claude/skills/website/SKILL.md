---
name: website
description: Build, serve and screenshot tiller's website without a printer or a visible browser. Use when checking a change to tiller-web by eye, or when asked to run or screenshot the web UI.
---

# Seeing the website

1. Build it: `cargo xtask web`, or `cargo xtask web debug` for `/parts`, every part in every state. A
   debug `tillerd` reads `dist/web` as it is now, so only the first start needs a build of the server.
2. Serve it from a scratch configuration, on a port of your own, never 7125. Left out, `klippy.socket` and
   `files` mean the owner's own Klipper and `~/printer_data`, so give all of them:
   `[server]` `address = "127.0.0.1"`, `port = 17125`; `[klippy]` `socket = "SCRATCH/klippy.sock"`;
   `[files]` `data = "SCRATCH/data"`, `klipper = "SCRATCH/klipper"`. Then `cargo run -p tiller-server --
   --config FILE` in the background. A socket's path is at most 107 bytes: in a deep folder give a relative one to both
   programs and start them there. Stop it by PID.
   For a live printer, first run `cargo run -p tiller-sim -- --socket SCRATCH/klippy.sock --gcodes
   SCRATCH/data/gcodes`, with `--include FILE` for macros of your own, `--dent 15,15,0.3` for a low corner in the next bed mesh, `--no-filament` for a runout sensor that finds nothing, `--config
   SCRATCH/data/config/printer.cfg` for a configuration to set up at `/setup`, and start a print with `curl -X POST '…/printer/print/start?filename=NAME'`.
3. Screenshot: `node .claude/skills/website/shot.mjs http://127.0.0.1:17125/ shot.png 1280x800`, then look at
   the picture. It drives a headless Firefox with a profile of its own and prints what the page logs, and not what
   Firefox's own start tab does, such as a distribution's home page with a "Hydration … mismatches" of its own. Use
   `390x844` for a phone.
4. To press something first, pass a script as the fourth argument:
   `'document.querySelectorAll(".nav-link")[4].click()'`.
