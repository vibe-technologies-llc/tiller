---
name: website
description: Build, serve and screenshot tiller's website without a printer or a visible browser. Use when checking a change to tiller-web by eye, or when asked to run or screenshot the web UI.
---

# Seeing the website

1. Build it: `cargo xtask web`, or `cargo xtask web debug` for `/parts`, every part in every state. A
   debug `tillerd` reads `dist/web` as it is now, so only the first start needs a build of the server.
2. Serve it on a port of your own, never 7125, from a scratch configuration:
   `[server]` with `address = "127.0.0.1"` and `port = 17125`, then
   `cargo run -p tiller-server -- --config FILE` in the background. Stop it by PID.
3. Screenshot: `node .claude/skills/website/shot.mjs http://127.0.0.1:17125/ shot.png 1280x800`, then look at
   the picture. It drives a headless Firefox with a profile of its own and prints what the page logs. Use
   `390x844` for a phone.
4. To press something first, pass a script as the fourth argument:
   `'document.querySelectorAll(".nav-link")[4].click()'`.
