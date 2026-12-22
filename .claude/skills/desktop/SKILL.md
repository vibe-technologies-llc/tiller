---
name: desktop
description: Run, drive or screenshot the tiller desktop app in a display of its own, without touching the owner's desktop, settings or printer. Use when checking a change to tiller-desktop by eye, or when asked to launch or screenshot it.
---

# Running the desktop app in isolation

1. In the background: `.claude/skills/desktop/run.sh FOLDER [--page files]`, with an empty scratch folder. It
   starts a virtual compositor and the app with settings of its own in `FOLDER`, and prints
   `ready on DISPLAY=:77` (or the next free number). Stopping it stops all of them; stop it by PID.
2. Screenshot: `DISPLAY=:77 import -window root shot.png`, then look at it.
3. Drive it: `DISPLAY=:77 xdotool mousemove 60 90 click 1`, and `xdotool type` after focusing the window.

Modifiers do not reach the window on this display. Test key combinations with `#[gpui::test]`.
