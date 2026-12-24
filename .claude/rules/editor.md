---
paths:
  - "crates/tiller-client/src/editor.rs"
  - "crates/tiller-client/src/editor/**"
  - "crates/tiller-client/src/settings/checks.rs"
  - "crates/tiller-client/tests/client/editor.rs"
  - "crates/tiller-client/tests/client/editor/**"
  - "crates/tiller-web/src/pages/editor.rs"
  - "crates/tiller-web/src/pages/editor/**"
  - "crates/tiller-desktop/src/editing.rs"
  - "crates/tiller-desktop/src/editing/**"
  - "crates/tiller-desktop/src/ui/pages/editor.rs"
  - "crates/tiller-desktop/src/ui/pages/editor/**"
---

# The G-code editor

`Editor` in `tiller-client` is the whole editor without a screen: text, caret, rows, search, suggestions, explanations, mistakes, saving.
A view turns events into calls, draws what the calls below answer, and carries out the tasks it is handed. A `match` on a
`Meaning`, a sentence for a person or a decision in a view is a mistake: it belongs here. The website draws it (`web.md`, "The editor's page")
and the desktop app (`desktop.md`, "The editor's page").

| Module | What |
|---|---|
| `text.rs`, `manuscript.rs` | The bytes, and their changes with undo |
| `caret.rs`, `walking.rs`, `moving.rs`, `typing.rs` | The caret, characters and words, and what keys do |
| `shown.rs`, `parts.rs`, `rows.rs`, `scroll.rs`, `ink.rs` | What a row looks like, cut into pieces of one look (`ShownRow::parts`), and which are in sight |
| `errand.rs`, `find.rs`, `mistakes.rs`, `configuration.rs` | Long work in steps, searching, what the checks found |
| `suggestions.rs`, `lookup.rs`, `knowledge.rs` | Names while typing, the search by meaning, what is known of the printer |
| `subject.rs` with `WayBack`, `listings.rs`, `reading.rs`, `macro_hunt.rs`, `saving.rs`, `naming.rs`, `deeds.rs` | What is edited, how it comes and goes back |
| `trying.rs` | A macro tried out by the server |
| `working.rs` | `go_on`, and the answers to its tasks |

# How a view drives it

1. **Make one with `Editor::within(room)`**, kept as long as the page or longer: `EditorRoom::Computer`, `Browser`, or `Phone` where the pointer is coarse.
2. **Tell it what is known**: `knows(Arc::new(EditorKnowledge::of(&session)))`, at the start and whenever `EditorKnowledge::is_outdated_by(&changes)`. That
   takes 1 to 2 ms, so not on every change.
3. **Open with `open(&session, subject)`**. `Subject::of_a_file(&path)` is `None` for what has no editor. The Config menu says why Edit is off.
   `Subject::Macro { name }` is a macro's `gcode:`.
4. **After every event call `go_on(&mut session, now)`**: a key, a press, a change of the session, the end of a task, the time it asked for. It is cheap, and
   it hands each task out once. `again_at` is when to call it again if nothing else happens; one timer, set anew each time.
   Frames of the session are sent afterwards, as after any call to it.
5. **Carry out each `EditorTask`**, all of them at once if there are several:

| Task | What the view does |
|---|---|
| `Fetch(fetch)` | Downloads `fetch.path.served_at()` as the viewer does. Each piece goes to `arrived(id, bytes)`, the end to `fetched(id, Ok(()))` or `Err(ViewerError)` |
| `Send(sending)` | Posts a form to `Sending::SENT_TO` with `fields()` first, then the part `file` named `name()` with `pieces()`. `has_sent(id, bytes so far)`, then `sent(id, status, body)`; status 0 if no answer came. Never sent twice |
| `Work(errand)` | `let mut run = errand.begin(); while run.go_on() {}`, then `run.finish()` and, if it is `Some`, `took(result)` |

6. **Draw** what the table below answers, and ask `question()` and `leaving()`.

- **Work runs on the background executor in the desktop app**, which only borrows the errand; it holds a snapshot, so typing goes on. `go_on` ends by itself once the
  text has changed. **In the website it runs in slices** of 12 ms by `uptime()`, as the viewer's do, and lets the page
  breathe between. A step takes under 3 ms. `fraction()` is there for a bar.
- **What an errand finds out about an older text is thrown away by `took`**, so a view compares nothing.
- **Everything else is called on the thread of the window.** `rows()` is called once for each picture, and nothing is kept between two.

| To draw | Call |
|---|---|
| Nothing open, on its way, failed | `blank(now)`: title, words, the bar, whether to offer `EditorBlank::TRY_AGAIN` (`try_again`). While it opens `rows()` already shows what came, and takes no keys |
| The lines | `rows()`, a `ShownRow` for each line in sight |
| The scroll bar | `thumb()`, both numbers a share of the height; `None` if all is in sight |
| The buttons | `deeds(&session)`: label, letter with Ctrl or ⌘, whether Shift, and why it is refused. `press(deed, &session)`. A deed that is not for this text, as Save as for a macro, is not listed |
| The name for another file | `naming()` while it is asked for, with the name proposed; `problem_with_the_name(name, &session)` while it is typed; `save_as(name, &session)`, `call_off_naming()` |
| The menu of a right press | `ClipboardDeed`, and `refuses_at_the_clipboard(deed)` for why one is off |
| Below the text | `place_in_words()`, `saving(now)` with its bar, `mistakes_in_words()` |
| The explanation | `explanation()`: only `title` and `summary` are always there |
| The mistakes | `mistakes()`: at most 200. A press goes to `go_to_a_mistake(index)`, `fix` is the label of `mend(index)` |
| Finding | `look_for(words, minds_case)`, `search_in_words()`, `go_to_a_match(direction)`. The first match is gone to by itself |
| "What should happen?" | `look_up(words)`, `put_in(&found)`; the words are constants of `FoundInstruction` |
| Suggestions | `suggestions()`: `list()`, `reached()`, and `in_words()` for a screen reader |

## Rows

- **We scroll, not the browser and not gpui.** 3.4 million lines are 70 million pixels, more than a browser's elements may be high. The view says with
  `has_room_for(rows)` how many rows fit, a fraction too, and passes wheel and finger on in rows with `scroll_by`. The first row stands
  `(row.index - scroll().top())` rows below the upper edge. Rows have one height and are not wrapped; sideways the view scrolls itself.
- **Every range in a row is in bytes of `row.text`**, the caret and the marks too. `row.units_before(byte)` and `byte_after(unit)` turn them into the UTF-16 of a browser and back.
- **`row.text` is not the bytes of the file**: a tab is spaces up to the next stop of four, a control sign its picture, and an unreadable byte `�`. A place in it goes back through `press_at(row.index, byte, selects)`,
  `select_the_word_at` and `select_the_line_at`, for one, two and three presses. While dragging, `press_at` with `true`.
- **A press that asks for a menu is `press_for_a_menu`**: on the selection it keeps it, elsewhere it moves the caret there.
- **A press never moves the row under it**: the text scrolls only if that row is not wholly in sight, where every other move of the caret keeps a few rows around it.
- **`has_room_for` keeps the line of the caret in sight** if it was, so a phone's keyboard that opens does not cover it.
- **A line of more than 16 KiB is cut** (`is_cut`, with `ShownRow::CUT` to say so). It is saved whole.
- **`CodeInk` is the colour**: `ink.css_variable()` in the website, `CodeColours` beside `Skin` in the desktop app. `CodeInk::SAMPLES` is what theme editors show.
- **A mistake is underlined as well as listed**, in the colour of its `tone`, wavy where that can be drawn. Colour never carries it alone.

## Keys

- `go(step, selects)` for arrows, pages, Home and End; `enter()`, `remove(removal)`, `type_text`, `paste`, `cut`, `copied`.
- **Arrows and Enter serve the suggestions by themselves** while they are open: Enter takes one only if it was reached with an arrow. Tab is the view's to
  give: `take_the_reached_suggestion()` answers whether there was one, and if not Tab leaves the editor, or nobody gets out by keyboard.
- **`escape()` answers whether it closed anything**; if not, the key means what it does elsewhere. Shift+Esc is the emergency stop here too and never reaches the editor.
- **An input method and a phone's keyboard go through `input_window()`**: the line of the caret, or 4 KiB around it, in UTF-16. gpui's `EntityInputHandler` maps to it one to one. A browser gets a
  hidden `textarea` holding its text. `input(range, text)` for `beforeinput`, `compose(range, text, selected)` and `compose_no_more()` for what is being composed.

# The text

- **Leaves of 32 to 64 KiB, each behind an `Arc`, with the bytes and line breaks before it.** A copy of the whole costs the pointers, which is what makes snapshots
  for errands and saving free. `ropey` and `crop` hold UTF-8 only, and a file with one byte that is not has to come back as it was.
- **Nothing is converted**: bytes that are no text, `\r\n`, a missing last break. What is typed or pasted takes the line ending of its neighbours.
- **Undo swaps bytes back.** Typing is one step up to a new word, a move of the caret or a save; pasting, a fix, a suggestion and tidying up are one each. `Revision` names a
  text, so going back to what was saved counts as saved. The oldest steps go once they hold more than `EditorRoom` gives them.
- **Characters are graphemes** (`unicode-segmentation`, 37 KB of wasm, and gpui's fields use it anyway); words end where Klipper's do.
- **What a line is coloured after is found by looking back** to a line that settles it (`LineState::is_settled_by`), at most 2 MiB. For a configuration, start at the last unindented line of settings.
  The whole check also keeps a `LineState` every 16 KiB, up to the first change, so a jump into a long `gcode:` reads only a little.

# Mistakes

- **In a G-code file, 400 ms after typing rests the changed lines are checked each on its own** (`check_lines`), which knows nothing of what stands before them. After 1.5 s the whole is, up to 4 MiB in the desktop app
  and 1 MiB in a browser. **The whole is always checked before saving**, however large. `is_waiting_to_be_checked()` is that moment, and `save_without_the_check` and `call_off_saving` are the ways out of it.
- **What Klipper refuses, what ends the print and what can do harm is asked about before saving**, the three worst with their lines. "Look at it first" goes to the worst. Saving stays the person's
  choice. Nothing is ever called safe.
- **A macro is tried out by the server as part of the check of the whole** (`trying.rs`), and what it comes out as goes into the local check through
  `Rendering`, so findings are never merged and the website has no `minijinja`. The server's report is not used. Only `tillerd` is asked (`Session::tries_macros_out`), once per text, one question
  at a time; "method not found" ends the asking until the next connection. An answer about an older text is thrown away, and after 4 s or an error the text is checked as it
  stands, so saving is never held up by it. Where it is asked, a macro's whole check waits 1.5 s after typing instead of 400 ms. Trying out sends the printer nothing and is no `Action`.
- **Which checks are on, and the owner's own tests, are in `tiller_settings`** under `checks` (`settings/checks.rs`): `CheckRow::all`, `OwnTestRow::all` and `OwnTestForm` are the page for it. They count in the editor and in
  `tillerd`'s checks of files and macros (`gcode-check.md`, "In `tillerd`").

# Saving

- **The server is asked first how the file is now** (`server.files.get_directory`: time and size). If it is not the one that was opened, gone, or under another name taken, there is a question. Moonraker has no
  upload on a condition, so a change within that last moment is not seen.
- **What came is compared with the listing**: a file of another size than listed changed while it was read, and is not opened.
- **The file being printed is not written**, and that is said before (`refuses`). The server refuses it too.
- **What is typed while it is saved stays unsaved.** A connection that broke says that it may be saved or not, and nothing is sent again by itself.
- **`save_as(name)`** writes beside the first one and goes on with the new one, for G-code files only. It is offered where the text is unchanged and where the file itself is
  printed, as long as the other name is not. Ctrl or ⌘ with Shift and S opens it. The name proposed counts up (`cube-2.gcode`); a taken one is asked about like any other clash.
- **A macro is found anew before it is saved**, through `[include]` with `*` and `?`, the last of a name winning as in Klipper, and only its `gcode:` is put back. What others changed around it
  stays, unasked; only a change of the macro itself is asked about. Character sets (`[ab]`) in an include are not followed. `after_saving()` offers to restart Klipper, through the session like any action.
- **Under `config`, `Subject::Configuration` opens `.cfg` and `.conf` as `CodeLanguage::Configuration`**, and `.txt`, `.ini` and `.toml` as plain text.
  Neither has Format or Save as. A zero byte stops opening. Read-only files and folders are for downloading. Permissions are checked again before saving.
- **A configuration can be saved during a print.** The exact time and size in the listing must still agree. `after_saving` offers `RestartKlipper`,
  which the session refuses while printing. Plain text gets no such offer.
- **Pending settings in Klipper are a separate question before saving the main file**, even when skipping the check. `SAVE_CONFIG` reads the file again,
  comments out settings it supplies and replaces the generated block. An include conflict or a damaged block can stop it. Restarting loses pending settings.

# Klipper's configuration

- **`EditorKnowledge` takes section and option names from `configfile.settings` for suggestions.** Plugins can add others. An unknown name is no mistake.
- **`Checking` reads a whole file in steps of 4 KiB**, finishing the line. It counts lines over 64 KiB or outside UTF-8 as skipped. It checks section
  and option syntax, options outside a section, repeated sections, indentation and the `#*#` block, comparing the block with what was opened or last saved.
  It remembers up to 16,384 section names of at most 256 bytes. `Checked` looks up the first 200 literal relative includes in folders already listed.
  A pattern can match nothing. At most 200 findings are shown.
- **`MacroReader` reads embedded G-code as it stands**, with the printer's limits, tests and file lines. Only named `gcode:` bodies in `[gcode_macro …]`
  are also tried out by `tillerd`, one at a time, at most 16 of up to 16 KiB each with 4 s for the lot. Only the name and body go.
  The same local `check_macro` checks the rendering. New findings go back to the lines of the file. A change drops the pending check.

# What it costs

Configuration files in a native release build, with 60 rows at nine jumps after checking. The timings are for local work, without the network.

| File | Longest 60 rows | Whole check | Longest step |
|---|---|---|---|
| 2,000 sections, 6,000 lines, 96,890 bytes | 0.03 ms | 1.12 ms | 0.13 ms |
| One `gcode:` of 6,000 lines, 174,026 bytes | 0.17 ms | 4.51 ms | 0.13 ms |

A made-up file of 100 MB and 3.45 million lines, one desktop computer, a release build; the website's in node with a wasm built like it.

| | Desktop | Wasm |
|---|---|---|
| A piece of 64 KiB taken in, the longest | 0.4 ms | 0.3 ms |
| The whole taken in, without the network | 43 ms | 51 ms |
| 60 rows coloured, the longest | 0.6 ms | 1.6 ms |
| A key in the middle, usual and longest | 0.02, 0.7 ms | 0.08, 1.3 ms |
| Finding, longest step | 13 ms, 0.2 ms | 150 ms, 1.8 ms |
| The whole checked, longest step | 2.8 s, 0.8 ms | 4.3 s, 2.9 ms |
| Every line tidied up, longest step | 4.2 s, 1.5 ms | 3.2 s, 1.9 ms |
| That put into the text at once, and taken back | 93, 86 ms | 196, 167 ms |
| Memory | 100 MB | 101 MB |

- **A change of every line holds the old text for the undo**: another 100 MB. Finding holds up to a million places.
- **The largest file** is 1 GiB in the desktop app, 256 MiB in a browser and 64 MiB on a phone, said in words before anything is fetched.
- **The website grew by 923 KB, 346 KB as sent, with its page of the editor**, from 4.94 to 5.87 MB. Most is the language's reference and the checks,
  which nothing in the website called before (`gcode-language.md`, `gcode-check.md`).

The website's page, in a headless Firefox of 1200 px over the same file, `tillerd` on the same computer, which was busy with other builds. A frame is 17 ms there.

| | |
|---|---|
| The first lines seen, all of it there | 0.9 s, 1.1 s |
| The longest pause between two frames while it opens | 103 ms, once; usually 17 ms |
| A key until it is painted, usual and longest | 8, 11 ms |
| Wheel in every frame, the thumb over the whole file: longest frame | 18 ms |
| The whole checked, longest frame | 9.8 s, 32 ms |
| Saved after the answer to its question, longest frame | 2 s, 40 ms |

The desktop app's page, in a window of 1280 by 820 over a file like it, `tillerd` on the same computer, which was busy with other builds. What is told is the
processor time of the main thread between two waits, sampled from outside in `/proc/PID/task/PID/schedstat` against `voluntary_ctxt_switches`.

| | The longest turn |
|---|---|
| Opened and all of it there after 0.2 s | 5 ms |
| Wheel, the thumb over the whole file, arrows | 2.1 ms |
| Typing, with suggestions and the explanation | 2.3 ms |
| Finding | 1.9 ms |
| The whole checked, 3.5 s | 1.8 ms |
| Saved, under a second | 1.5 ms |
| A file with 200 different mistakes: opened or typed into, scrolled | 12, 6 ms |

- **The first text in a weight of a typeface costs 25 ms, once**, since `cosmic-text` then looks through every font installed (2000 there). So the editor
  opens in the weights every page has. The first list of suggestions still pays it, for the bold of what was typed.
- The app held 200 MB in memory with the file open.

# Tests

`tests/client/editor.rs` is a view without a screen: `Desk` has a pretend server and carries out every task. What a view needs is tried there first. `src/editor/tests/buffer.rs` and `manuscript.rs`
compare the text with a plain `Vec<u8>` under random changes.
