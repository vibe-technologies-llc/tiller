---
paths:
  - "crates/tiller-gcode/src/language.rs"
  - "crates/tiller-gcode/src/language/**"
  - "crates/tiller-gcode/tests/gcode/language/**"
---

# The language of G-code

What an editor needs to know about a line, in `tiller_gcode::language`. It draws nothing and asks nobody: the bytes, the
printer's macros and the state come from the caller. Everything hangs on one `Reference`, built once with the macros
(`OwnInstruction`) and kept; its search index is built at the first search.

| Module | What |
|---|---|
| `syntax.rs`, `templates.rs` | A line as Klipper takes it apart, and the Jinja in a macro's `gcode:` |
| `configuration.rs` | Sections, includes, options and continued values for both the installer and the editor |
| `line_state.rs` | The little that crosses lines |
| `marks.rs` | What slicers mean by a comment: features, layers, objects, pictures, settings |
| `reference/` | The instructions, a file per kind, and `foreign.rs` for what Klipper does not take |
| `colouring.rs`, `formatting.rs`, `explaining.rs`, `search.rs` | The four things it does |
| `phrases.rs`, `units.rs` | A line and a value said in words |

## Reading a line

- **Klipper's reader is the truth, not a G-code standard.** `G1 X5` and `SET_PIN PIN=a` are read by different rules: in the
  first only `;` begins a comment and a run of letters is one name (`G28 XY` homes everything), the second is split like a
  shell command, with `#` a comment too. `G01` is not `G1`. The numbers and sums of a cable are recognised.
- **A `LineState` is all that is carried from line to line**: `FILE` or `MACRO` to begin with, then inside a picture or an
  open template. `LineState::after` works it out without colouring, so an editor keeps one now and then and
  colours only what is on the screen. Colouring returns the same one. `LineState::is_settled_by` says of a line of a file whether the state
  after it is the same whatever came before, so that an editor looks back no further.
- **`LineState::configuration()` begins a Klipper file.** `ConfigState::read` follows indentation across blank lines and comments. An include at column one ends a section.
  `#` cuts the line before Klipper looks for an include, then `;` at the start or after white space cuts the rest. `gcode` and `*_gcode`
  take the macro reader, including an inline value. Other templates keep Jinja across lines. `#*#` has its own meaning and explanation.
- **In a macro, `#` anywhere and a `;` after a space cut the line before Jinja sees it.** Templates are masked by single
  bytes of the same length, so every range is a place in the line as it was written.
- **What Klipper answers differs, and so do the words**: an unknown instruction is only reported, a value it cannot read or
  a word without `=` ends the print.

## Colouring

- **Spans tile the line**, whatever bytes are in it, and end where characters end if it is UTF-8. `Blank` is only ever
  white space. `Refused` is what Klipper would not take, and nothing in the slicers' fixtures is.
- **A mark counts only on a line of its own.** `G28 ;LAYER:1` has a plain comment.

## Formatting

- **A formatted file does exactly what it did.** Where that is in doubt the line stays as it was: numbered or with a sum, a
  word Klipper refuses, bytes that are not plain ASCII, `{% %}`, a template outside a value, `M117`, `M118`, `M23`, `ECHO`,
  the Palette's `O`. Numbers, values and comments on a line of their own are never touched.
- **Of an instruction that is not Klipper's only the name and the ends of the line change**, since a macro gets the rest as
  `rawparams`, spaces and comment included.
- **What a template becomes is not known**, so nothing is joined to it or parted from it: `X {rest}` may become `X Y5`.
- **It gives edits, in order and apart**, for an editor's undo; `apply` makes the text of them. `Formatter` goes line by
  line and holds only the state and a count of blank lines.
- `tests/language/klipper.rs` is a reader of its own, written from how Klipper behaves, and is what the property tests
  compare before and after with. It does not use `syntax.rs`.

## Reference and explanations

- **Every word is ours.** Klipper's documentation is GPL and is not copied. `tests/language/documented.txt` holds only the names
  its reference documents, and a new Klipper's names go there first.
- **An entry is a line of a table**: a summary and an example always, then details, parameters, `needs` (the section of the
  configuration, with `or_needs` where either of two sections provides it, such as `[cartographer]` or `[scanner]`), `effect` and `words`. The example must be explained without anything unknown.
- **`effect` is a small template**: `|` between alternatives, of which the first that can be filled is taken; `NAME?` or
  `NAME=x?` for when it holds; `{NAME}` a value it needs; `[...]` a part left out without its value; a leading `+` for one that
  needs one of those parts. What the file gives comes before defaults.
- **The printer's macros win over nothing of Klipper's**: one named like an instruction of Klipper's is left out, one named
  like a foreign one (`M600`) takes its place.
- **An unknown one says so** (`is_known`), and a foreign one always has `instead`.

## Search

- **Words are cut to their stems, then taken for one another** (`SAME_WORDS`), a typo forgiven from four letters on and two
  from eight. Scores are whole numbers and ties go by name, so the same words find the same everywhere.
- **An instruction's name in full comes first**, then a whole phrase out of `words`. What Klipper does not take counts for less.
- A phrase somebody would type and does not find goes into `words` and into the table of `tests/language/finding.rs`.

It adds about 210 KB to the wasm, 80 KB of it as sent if compressed. Half are the words of the reference, which are what
the editor is for.
