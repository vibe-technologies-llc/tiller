---
paths:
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
- Depth is `ground`, `panel`, `raised`, `hover`, each a step lighter, with one-pixel `border`s. No
  shadows, no gradients, small radii.
- Inter for words, JetBrains Mono for every number, both in `assets/fonts` with their licences. A choice is set in the latter only when no option has a letter.
  Inter's figures have different widths. Where a number among words ticks or stands in a column, `EvenFigures` in the desktop app and
  `font-variant-numeric` in `tiller.css` (`.figures`) even them. Not everywhere, since `tnum` widens the hyphen too.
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
