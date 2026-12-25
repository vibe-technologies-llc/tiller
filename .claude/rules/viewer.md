---
paths:
  - "crates/tiller-gcode/src/toolpaths.rs"
  - "crates/tiller-gcode/src/toolpaths/**"
  - "crates/tiller-gcode/src/canvas.rs"
  - "crates/tiller-gcode/tests/gcode/toolpaths/**"
  - "crates/tiller-client/src/viewer.rs"
  - "crates/tiller-client/src/viewer/**"
  - "crates/tiller-client/tests/client/viewer/**"
  - "crates/tiller-mobile/src/connection/painter.rs"
  - "crates/tiller-mobile/src/connection/viewer_hand.rs"
  - "crates/tiller-mobile/src/connection/viewer_load.rs"
  - "crates/tiller-mobile/src/shown/picture.rs"
  - "crates/tiller-mobile/src/shown/viewer.rs"
  - "crates/tiller-web/src/browser/stream.rs"
  - "crates/tiller-web/src/pages/viewer.rs"
  - "crates/tiller-web/src/pages/viewer/**"
  - "crates/tiller-desktop/src/errand.rs"
  - "crates/tiller-desktop/src/ui/pages/viewer.rs"
  - "crates/tiller-desktop/src/ui/pages/viewer/**"
---

# The G-code viewer

`tiller-gcode` decodes a file into `Toolpaths` and has the brush. `tiller-client` holds the page's state (`Viewer`), its words and
the painter. An app fetches the file, gives `Decoding` its pieces, gives a `Painting` time, and shows the pixels.

# Decoding

- **`ToolpathDecoder` reads pieces cut anywhere** and never holds the file. It follows relative and absolute moves and filament, `G92`,
  firmware retraction, arcs in the plane of the bed, tools by `T` and `ACTIVATE_EXTRUDER`, and the slicers' marks for layers and kinds of
  line. Without marks of layers, a print at another height begins one. Inches it leaves alone, as Klipper refuses `G20`.
- **A step is what changed since the one before**, in thousandths of a millimetre, a few bytes long, in pieces of at most 32 KB. Each ends at a
  byte of the file, which is what finds the nozzle by `virtual_sdcard.file_position`.
- **What is held has a limit** (`ViewerRoom`): 192 MiB in the desktop app, 64 MiB in a browser, 24 MiB where the pointer is coarse. A made-up file of
  101 MB, 600 layers, takes 21 MB, so only far larger ones, or the smallest limit, meet it. Then everything held is thinned by the next grain, 0.01
  to 1.6 mm, and the rest read with it; after the last one it stops and the top is missing. `Simplified` says what was left out and `simplified::in_words`
  tells the person. Nothing is ever simplified silently.
- **Not known**: arcs in the planes of `G18` and `G19` are drawn as a straight line, and moves inside a macro are not seen at all. What stands before the
  first mark of a layer belongs to the first layer. `.ufp` and `.3mf` packages have no viewer.

# Painting

- **The picture is painted by ourselves, pixel by pixel, not by the graphics card.** WebGL and `wgpu` were weighed: `wgpu` in the website is
  megabytes of wasm for a page of 4 MB, WebGL by hand is a second painter that only a browser can test, and gpui has no way in for a shader of ours. One
  painter in Rust gives both apps the same pixels, runs on any phone, is tested natively, and costs the website 6 %. The price is 0.7 s for a
  whole large print in space, which is why there is a quick picture.
- **It is painted in the order of height, without a depth buffer, and that is exact**: one always looks from above, so what hides something is higher.
  Layers are sorted by height for that, for prints one after another. A depth buffer was tried, took twice as long and looked the same.
- **`Painting::of` is cheap, `go_on` paints one piece and says whether it is done.** So a browser paints in slices and a desktop can drop one half way.
  `ViewerScene` compares by what is shown, and one that is equal paints nothing. A phone paints on a thread of its own
  (`mobile.md`).
- **What lies below the shown layer is taken from the painting before** where only the place of the print moved, so following costs one layer.
- **`Easel` decides which picture is due**: a quick one while a hand leads it, the whole one after 160 ms of rest. From above the quick one leaves out the layers
  below; in space it is `Shell`, the outer walls of at most 120 layers. Following a print paints the whole at once.
- **The brush is in `tiller-gcode`**, though it knows nothing of G-code, since that is the crate optimised in a development build and for speed in the
  website. In `tiller-client` it would be twenty times slower in the one and three times in the other.
- **Lines are 0.42 mm wide whatever the slicer used**, and at least a pixel. Shading in space is by the direction of the line.
- **The colours of the kinds, speeds and tools are data of the viewer** (`PAINTED_HUES`), each 3:1 on the panel of every built-in theme, which a test in
  `tiller-desktop` holds. The bed, the layers below, the moves and the nozzle take theirs from the theme's tokens.
- **No meaning by colour alone**: the legend names each with its share, a press on one shows it alone, and the line below the picture says the layer, its height
  and how much of it is printed. That line is the picture's description for a screen reader.

# The page

- **A file is read only when asked for.** Opened from a menu, the dashboard or the history it is asked for by that; the page opened by itself names the
  file being printed with a button that tells its size, and a phone is told that a large file is drawn simpler.
- **`Viewer::has` compares size and date**: a file changed on the printer meanwhile is said to be another one, and is not followed. The history offers a print's toolpaths
  only while the file is still the one it printed.
- **Following is by the file's position**, which runs ahead of the nozzle by what Klipper has planned, a second or two. It is let go by choosing another layer.
- **Everything here is looking, no `Action`**: nothing is sent to the printer, and an assistant has no part in it.
- **The keys**, on the picture: arrows turn or shift, plus and minus zoom, page up and down change the layer, Home shows the whole. The slider has its own.

# What it costs

Measured with the file of 101 MB on a desktop computer under heavy load from other work.

| | Website, release, Firefox | Desktop app, release |
|---|---|---|
| Opening | 1.8 to 3.1 s | 1 to 2 s |
| Longest frame while opening | 57 ms | 72 ms, 5 ms of them ours |
| While turning or sliding | 45 ms | 5 ms of ours; the rest is waiting for the display, as on any page |

Decoding alone takes 0.9 s. A whole picture takes 0.09 s from above, 0.7 s in space, a quick one 0.02 s.

On the phones' boundary, built with the `mobile` profile on the same kind of computer, with a made-up file of 91 MB, 600
layers and short moves, on a picture of 720 by 960 pixels (2.8 MB, asked as 1080 by 1440 at a density of 3): decoding takes
0.8 s and the process grows by about 20 MB. From above a quick picture takes 9 ms and the whole one about 15 ms after its
rest, in space 35 ms and 1.7 s. A file of long lines only, 1.4 million of them across the bed, takes 20 s for the whole one in
space, which is why a finger drops it.
