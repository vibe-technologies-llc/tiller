---
name: ui-lab
description: Capture every part of the UI, website and desktop app, one picture each in several themes and widths, compare them with the ones kept before, and list layout faults. Use when changing or redesigning how anything looks, to see a part before and after, or to check that a change to shared styles touched nothing else.
---

# The UI lab

It draws the page of parts (`/parts`, `--page parts`) card by card, without a printer, a window or `tillerd`. Everything goes into
`dist/lab`, which git ignores.

1. **Before a change**: `node .claude/skills/ui-lab/lab.mjs`, then `node .claude/skills/ui-lab/lab.mjs keep`. What is kept is what
   later captures are compared with.
2. **While working**, only what is worked on: `… lab.mjs --app web --part buttons,numbers --theme glacier --size phone`. Then look at the pictures it names.
3. **Before committing**, a whole capture. It names each picture that is new, changed or gone. Whatever was not meant to change is a mistake.
4. `keep` again once the new look is right. `keep` takes the same options, for a part alone.

| Option | Takes |
|---|---|
| `--app` | `web`, `desktop`; both without it |
| `--part` | Words found in the name of a part, with commas between; all without it |
| `--theme` | `glacier`, `midnight`, `fjord`, `snowfield`; the first and the last without it |
| `--size` | `wide`, a card of 520 px, and `phone`, one of 358 px; both without it |
| `--as-built` | Uses the website in `dist/web` as it is, which has to be from `cargo xtask web debug` |

- **Pictures** are `dist/lab/now/APP/THEME-SIZE/PART.png`, the kept ones under `dist/lab/kept`, two pixels to a point. A part is named after the
  title of its card; a second card of that title ends in `-2`.
- **`dist/lab/index.html` shows them all**, the website beside the desktop app where the names agree, and before, now and difference where one changed.
- **Pictures are compared byte by byte.** Time stands still, animations are off, and a run without a change gives the same bytes. One that
  differs by itself is a mistake in the lab or the part: find what moves. Another graphics driver or Firefox draws slightly differently, so keep anew after an update.
- **Faults are looked for on the website alone**: what sticks out of its card, a control without a name for a screen reader, less than 44 px for a
  finger on `phone`, and errors in the browser's log. They are hints: a dragged example lies over its neighbour and makes that one smaller.
- **Excused from the size for a finger**, in `COVERED_BY_A_DRAGGED_EXAMPLE` of `web.mjs`, only for that reason: the buttons of the card
  Lights in Cards of the dashboard being arranged, and in What is lined up the menu button of benchy.gcode and its name in the wide
  table. On a real page nothing is held there when a finger presses them. A new entry names a part and a control by a selector, and
  never one a finger could not reach otherwise.
- **It ends with 1 when there is a fault that was not there when the pictures were kept**, with 2 when it could not run.
- **A new part** is a card in both showcases, `crates/tiller-web/src/showcase.rs` and `Showcase::cards` in the desktop app, with the same title.
- **What only shows after a press, or while held down,** is a scene: a line in `SCENES` of `web.mjs` and of `crates/tiller-desktop/src/ui/showcase/lab.rs`, with the same name.
- Needs `firefox`, `node`, and for the desktop app a Vulkan driver.
- Whole pages with a printer behind them are for the skills `website` and `desktop`.
