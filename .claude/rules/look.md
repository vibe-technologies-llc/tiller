---
paths:
  - "ios/Sources/**"
  - "crates/tiller-theme/**"
  - "crates/tiller-web/**"
  - "crates/tiller-desktop/**"
---

# The look

Dark, near black, with a blue accent: a quiet instrument in a workshop. **Glacier** is the default, and the owner's
standing preference.

- **Black and grey are neutral.** Grounds, panels, borders and text carry no tint in Glacier and Midnight, so that the accent is
  the only blue on a page; `nothing_but_the_colours_that_mean_something_tints_a_black_theme` holds it. Fjord is the
  one for whoever wants slate blue.
- **Blue is for what can be acted on or is selected**, and nothing else. State has colours of its own:
  `good`, `warning`, `danger`; `heat` is for heaters and `cool` for fans and cooling.
- Depth is `ground`, `panel`, `raised`, `hover`, each a step lighter. A card is a `Sheet` in the desktop app and `.card` on
  the website: panel, a radius of 16 and no outline. Buttons are pills, fills without a border, and only what is typed into has a rim. Ready sizes are pills too, each with a
  faint outline. Lists have no frame: rows with a radius of 10 to 12 and a large picture.
- **The one gradient is the wash**: the main colour of the printed file's picture (`main_colour` of `tiller-theme`, told the order of the
  channels), fading into the ground from the top of the page and along the print at its foot. `Wash` darkens or lightens it until the ink of
  text, muted text and heat reads at 4.5:1 on it. The website asks for `Wash::under_links`, which holds the accent and `danger` to that too,
  since it draws links and refusals straight on the page, so its wash is at times a step fainter than the desktop app's. No picture or one
  without a colour, no wash. The phone apps draw none.
- **Shadows are for what floats**: the window, menus, toasts, what is dragged and the place for a drop. The website has `--shadow` for it.
- **An icon and its word are centred by what is seen.** In Inter `ascent - |descent|` equals `capHeight`, so a capital sits centred in its line box in the desktop app with no lift; icons are drawn centred in their 24×24 box, and `tiller.css` pads button labels below where CSS line boxes need it.
- **What is selected is lighter, not blue** (`Palette::lifted`, `--lifted`): a segment, a tab, a page in the navigation, whose icon alone takes the accent. On a light panel nothing is lighter, so there it is `hover`: `lifted` is only for a choice in a darker track.
- **What is held down is one step past `hover`** (`Palette::pressed`, `--pressed`) with its words in `text`, since neither the accent nor
  `danger` reads on that step; a primary button darkens or lightens its own fill (`accent_pressed`, `--accent-pressed`). A row with muted
  words in it has no such state, what is refused neither, and the emergency stop has its own.
- In the forced colours of an operating system fills are lost, so `tiller.css` outlines what is selected there.
- **A print's progress is a number, never a bar on the dashboard, in the header or at the foot of a page**, by the owner's ruling. The figure carries the role for a screen reader.
  `Progress` is for transfers, spools and the tiles of All printers.
- Inter for words and numbers in the desktop and iOS apps, by the owner's ruling, JetBrains Mono only for code there: the console, the editor, logs, configuration, commits,
  fingerprints and fields for G-code (`.code-text` on the website). Both are in `assets/fonts` with their licences.
  Inter's figures have different widths. Where a number ticks or stands in a column, `EvenFigures` in the desktop app and
  `font-variant-numeric` in `tiller.css` (`.figures`) even them. Not everywhere, since `tnum` widens the hyphen too.
- **The website's dashboard is arranged as the desktop app's**, card by card, also a print moved from the top, which is bare. A drag
  says on both what letting go would do (`apps.md`, `DropWords`).
- **A theme is a TOML file** naming a scheme and the tokens of `Palette`. A new token goes into every
  built-in theme, and older files without it keep loading with a value derived from the ones they have.
- **A file of somebody else's brings colours and a name, nothing more**: at most `Theme::LARGEST_FILE`, colours only as `#rrggbb`, and
  neither CSS nor an address gets through. `to_toml` writes one that any app of ours reads.
- **`Palette::shows_the_stop` is the one bar a theme has to clear**: `danger` at 3:1 on `ground` and `panel`, which is the button and
  its label. `Palette::faint` names what else is hard to read, and that is only told.
- Every ink reads at 4.5:1 on every surface it is drawn on;
  `every_ink_reads_on_every_surface_it_is_drawn_on` holds the built-in themes to it.
- Chart lines take their colours from `lines`, six in a fixed order that neighbours in it can be told apart by, also when
  colour-blind. A line keeps its colour whatever else is shown, and its name stands beside it in the ink of text.
- **The kinds of line in the G-code viewer have a palette of their own**, `PAINTED_HUES` in `tiller-client`, since a theme has six colours for
  lines and a file more kinds, and red here means a top and no danger. Each reads at 3:1 on the panel of every built-in theme;
  `every_colour_of_the_toolpaths_is_seen_on_every_built_in_theme` holds it. The bed, the moves and the nozzle use the theme's tokens.
- **Code has seven tokens of its own**: `movement`, `extrusion`, `macros`, `numbers`, `texts`, `marks` (what a slicer says in a comment) and `templates`. Heating and fans
  are `heat` and `cool`, comments `muted`, what is refused `danger`; a token for comments would always have been `muted` again. `CodeInk` in `tiller-client` says which is which.
  `what_stands_side_by_side_in_code_is_told_apart_also_when_colour_blind` and `nothing_in_code_looks_like_what_can_be_pressed` hold the built-in themes to it.
- **`low`, `level` and `high` colour a bed.** `Palette::heights` makes 17 shades of them, `height_ink` picks the ink that reads on all:
  `--height-0` to `--height-16` and `--height-ink` in the website. Low is violet and high amber, not `cool`, `heat` or
  `danger`, since a height is no state and no temperature. `a_number_reads_on_every_height_of_a_bed` and
  `low_level_and_high_are_told_apart_also_when_colour_blind` hold them.
