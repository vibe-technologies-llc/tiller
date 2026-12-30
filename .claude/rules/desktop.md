---
paths:
  - "crates/tiller-desktop/**"
  - "crates/tiller-link/src/video.rs"
  - "crates/tiller-link/src/video/**"
  - "crates/tiller-link/src/broadcast.rs"
  - "crates/tiller-link/src/broadcast/**"
---

# The desktop app

- `gpui` and `gpui_platform` come from git, one pinned `rev`, with `font-kit` and `image`, plus
  `wayland` and `x11` on Linux and `runtime_shaders` on macOS. **`image` is load-bearing**: without it gpui draws no raster picture and says nothing.
- **Linux, Windows and macOS alike.** What only one of them has (a tray, a keyring, autostart) sits behind
  one module with a version for each, and the app works without it.
- GPUI owns the main thread. `tiller-link` runs on a thread of its own with a small `tokio` runtime.
  Never block the main thread.
- **`Desk` is the app's one model**: the saved printers, the page, and the `Connection` to the printer shown.
  With several saved, the printer menu offers All printers. `Desk::open_overview` goes through the editor's
  guard like changing pages. This view lasts only in the window and leaves the saved page alone.
- **There is one connection to a printer, whoever wants it.** `Desk::follow` hands out the open one, or for another saved
  address one lean `Destination::watch` connection, with that printer's home and outside addresses, authorities, likeness and
  any key and pass already in memory. The tiles of the overview, `Herald` ("The tray and the notifications") and the assistant share it. `Desk`
  holds it weakly, so it ends with the last who holds it, opens it anew when the `Way` to the printer changes, and takes
  changes of likeness and pass from it under that address. `Desk::connect_anew` closes the old one, so whoever still holds it sees it end.
- **A connection that is only followed asks for nothing**: no secret store, no sign-in. Open the printer for either. The
  assistant widens it for a while and narrows it again (`assistant.md`). A `Watch` of the row and a `Kept` per tile limit redraws of the overview.
- **The link and the app share the `Session` behind a short lock**; neither owns it alone. Kept by the app,
  the opening, the pings and the frame to write next would wait for a window that is busy or hidden. Kept by
  the link's thread, every view would draw from a copy and a press would take a round trip to learn it is not
  offered.
- **Inside `Link::read` never call the link again**: the lock is not reentrant, and the thread stops for good.
  Take what is needed out of the closure and press afterwards.
- `close_and_wait` on quitting, so an emergency stop pressed just before still leaves. It blocks for
  `Timing::farewell` at most. `check_now` when the window is focused.
- Colours come from `Skin`, made from the theme; no literal colour in a view. `Shell` puts another one on with `wear`, which draws every
  view anew, and does so when the look, the printer's theme or the system's light and dark change.
- **A page is told of the units by its `Watch`es**: a change of them touches every `Feed`. A view that listens by topics itself, as the
  lists of prints, files and videos do, names `Topic::Units` as well.
- **A colour is typed in the editor of a theme**, since gpui has no picker for one; the website offers the browser's beside the field.

# Following the printer

Every page is built this way.

- **`Connection` is the entity that holds a printer's `Link`.** It is notified only when the `Standing` of the
  socket changes. What the printer reports goes out as the event `Heard(Changes)`.
- **A view keeps a `Watch` for each thing it draws**: `Watch::new(&connection, feed, cx, |session| value)` looks
  again when its `Feed` is touched, and redraws the view only if the value differs. Look up what is shown, already
  formatted: a reading that rounds to the same text then costs nothing.
- **`Feed::Object(name)` for one printer object, `Feed::Topic` for what is no object, `Feed::Printer` for the rest.** What moves with every temperature is
  an entity of its own, as `HeaterReadout` is in the header.
- **The navigation and the page are drawn `cached`.** Notifying a view redraws its ancestors too, so without the cache
  a temperature in the header would redraw the page beside it. `a_temperature_does_not_redraw_a_page_that_shows_none` holds it.
- **Inside a page the same goes for its cards.** One of a known height is `cached` with it; `Kept` caches one whose height
  follows from its content, at the height measured last. It measures again only when the card itself is notified, so what
  changes the height of a view inside is watched by the card. A cached view is laid out as a root, so it states its width
  (`w_full`) or shrinks to its content. `a_temperature_redraws_its_own_row_and_nothing_else` holds it.
- **`Kept` measures anew when it is shown at another width**, as after a change of the columns. Its height would else be the one of before, and the
  next card would lie over it. `a_card_that_gets_another_width_is_measured_anew` holds it.
- **`follow_the_width` tells a view its own width** (`parts/room.rs`), for rows that go into two lines or draw smaller in a narrow column.
- **The print leads the dashboard over both columns**, large, bare and on the wash of its picture (`look.md`), while it is the first card of the first column in a window of two; moved elsewhere it is a card
  like any other. Its own width decides which it draws, as it does whether a slider and its name share a line and macros stand two abreast.
- **A step's size stands where it is used**: in the middle of the jog pad, and between Retract and Extrude, or Closer and Farther. `StrideField` gives its card the
  field and the ready sizes to place, and the card notifies on every change, or `Kept` would keep its old height.
- **The figure of a `Slider` is typed over**: a click or Enter opens it, Enter sends, Escape or leaving drops it.
- **The dashboard is drawn as the owner has it** (`apps.md`), without a title, and "Arrange" is at its end. While it is arranged, `Arranger` stands in for
  the cards, which stay. It is dragged as the queue is, and `Ghost` is the name under the pointer in both.
- **A row in a `Kept` observes the entities in it whose height changes by itself**, as `StripRow` does its drawing, or it keeps the height from before and the next one covers it.
- **`Kept::inside` is for a row whose own height changes**: it wakes the card, which is then measured anew, while the other
  rows stay cached. `follow_what_there_is` keeps the rows of what is still there.
- **A cached view is drawn once more on the first frame after it was measured**, so a test that counts lets one reading
  pass first.
- **A test that counts draws first calls `until_nothing_is_asked_any_more`**: an answer still on its way, such as the last prints or the roots, draws a page that a
  temperature does not.
- **`Grip` holds what was let go until the printer reports**, for a `Slider` and a `HeldSwitch`. It calls out only after the
  view is free again, so the callback may read or change the view.
- **What the keyboard focuses is scrolled into sight** (`parts/sight.rs`). A focusable part tracks its focus with `keeps_in_sight`,
  never `track_focus`, and a scroll area that may hold one is wrapped in `ScrollsToTheFocus` with a tracked handle. `tab_index` alone
  gives no handle to follow: `a_stop` does. It happens once, when the focus changed by the keyboard, the inner area first; a dialog or
  menu that closes leaves the page where it was (`stays_where_it_is`), and what lies over an area says so with `covers_what_is_below`.
- **Every scrollbar is `parts/scroll.rs`'s**, and `Scrollbars` in `desktop.toml` says whether they are on, hide by themselves or are off. It is a gpui
  global, so no page passes it on. One that hides comes with scrolling, the pointer over it or a drag, and goes `STAYS_IN_SIGHT` after. A list that
  grows while it stands at its end was not scrolled, or a log would never let it go.
- **What stays at the top of an area while the rest scrolls under it is wrapped in `StaysAtTheTop`**, as the picture on a camera's settings page. Its height
  is taken off the top of the area, wherever it is at the moment, since scrolling brings it there. A control inside it is told by its place in the
  element tree, never by its bounds, which a control hidden under it shares: it moves along, so the cover hides nothing of it.
- **The page of parts is the `Desk`'s** (`show_the_parts`), so that a theme or anything else that changes at the desk leaves it, and
  only choosing a page puts it away. `--page parts` starts there.
- **A page is a file in `ui/pages/`, and each of its cards a file in the folder of the page.** `PageArea` builds the page
  shown and drops the one left.
- **A list of thousands in the page's own scroll** (`history/print_list.rs`) draws the rows `InSight` names, at places of
  their own in an element of the full height, and is one tab stop with the keys of `LIST`. It has no entity for each row.
  `Viewport` measures it against the page and scrolls to a row, and `Pictures` fetches pictures a few at a time, only once
  scrolling rests, and drops the ones far away. The files (`files/list.rs`) are the same list with a selection.
- **`FilesDesk` outlives the page of the files**: the open folder, and `Sending`, which uploads one after another and downloads
  through `Carry`. Its question about a name that is taken waits until no other dialog is open; closed without an answer, the
  file is not sent. `Sending` shows it at the foot of every page.
- **The list of the files gives its focus to what stands in for it** while a folder is read or empty, or gpui would
  hand it to the window and the keys would be lost. Its keys are the context `FILES` beside `LIST`; Backspace goes up.
- **The queue (`queue/list.rs`) is dragged with gpui's own dragging.** `on_drag_move` keeps where the pointer is, the rows make way in
  the next frame, and `Viewport::pull` moves the page along near its edges. gpui has let go of the drag before it calls `on_drop`, so
  `has_active_drag` is for drawing only. The ghost is drawn from the corner of what was grabbed: put it at `held_at`.
- **What is held says what letting go would do**, wherever the pointer is (`ui/in_hand.rs`). A target lays `takes_aim` over itself with a
  judge that answers in `DropWords` (`apps.md`). `Ghost` at the pointer shows them, the target is outlined in the accent or, refused, in
  `danger` and dashes, and every place that would take it is dashed from the start. What arrived is lit in `good` for a moment (`land_on`).
- **What was aimed at is forgotten in the frame's own `on_drag_move`** (`follows_what_is_held`), which gpui calls before those of the targets below it.
  gpui takes the drag out while it draws the ghost, so `says` must not ask `has_active_drag`.
- **A folder, and Files in the navigation for files from another program, open after 800 ms** of holding over them, unless they would refuse.
- **Files from another program are taken on every page of `Shown::Page`**, into the folder that is open in the files; `pages/arrivals.rs` draws the place.
  Files in the navigation takes them into `gcodes`, and Queue takes G-codes dragged out of the files.
- **Escape lets go of a drag by `intercept_keystrokes`**: Escape is a bound key, and a binding comes before any listener for keys.
  Its keys are the context `QUEUE` beside `LIST`.
- **Each card of the machine (`pages/machine/`) is an entity in a `Kept`**, and draws nothing where it has nothing to say, with its room below
  inside itself (`with_room_below`). `CardsDrawn` counts them in the tests: a second of load draws `LoadCard` alone.
  `FilesDesk::over_another_page` shows a download of a log there. `Buttons` keeps the buttons whose deeds are still offered.
- **Setting up Klipper is `Shown::Setup`**, a page over that of the machine: `Desk::open_the_setup` opens it, `Desk::open_page` leaves it, and it
  is not remembered. `--page setup` starts there. Once a press is answered the page goes to its top, and its focus with it.
- **`ChangedLines` is a `uniform_list` with a scroll and keys of its own** (`CHANGED_LINES`), as wide as its longest line. The page keeps one
  for each file, so its place stays while ticks change the lines.
- **`Tick` is a choice in words, `tick_box` the box alone**, which the list of the files uses too.
- **A `Menu` opens at its button or, with `open_at`, at any place**, as for a right click. An item that is off tells why.
- **A ring around a row is a child laid over it**, not a border, which would shift what is in the row.
- **A page that shows nothing of the printer's objects follows the topics alone**: the history hears `Topic::Prints` and
  `Topic::Phase`. `a_temperature_does_not_draw_the_history_again` holds it.
- **The console fills the page and scrolls inside**, unlike the others. `ConsoleDesk` keeps its draft and filters over a change of
  page. `Log` is gpui's `list` with `FollowMode::Tail`, spliced line by line, never reset: only rows in sight are drawn,
  and the read one stays. It is `cached`, or the blinking caret would redraw it.
- **A film is opened with the system's player**, gpui having none: `Sending::watch` fetches it through `Carry` into `tiller/films` of the
  cache folder and `films.rs` opens it, which in tests only remembers it (`Played`). One that is there in its full size is not fetched again; the
  last five are kept. The name from the server is made harmless before it becomes one of ours.
- **`NumberField::report` and `Menu::say` follow a value that changes elsewhere**; what somebody is typing stays.
- **The bed's surface and map are a `canvas`** (`bed_mesh/surface.rs`, `map.rs`) with their names as elements above it. The width is known only
  once it was laid out, so the first frame uses an assumed one. A drag is heard at the window, or it would end at the edge.
- **The viewer decodes and paints on the background executor** (`pages/viewer/viewing.rs`, `studio.rs`). Both end when the task or the token
  they hang on is dropped, so another file or a newer picture stops the old one half way. The pixels become a `RenderImage` for `paint_image`; the
  one before is taken out of the atlas by `drop_image` at the next render, or each frame of a drag would stay on the graphics card.
- **`ask` (`ui/asking.rs`) puts a `Question` that is no action's** and calls back once, with no if it was closed or something took its place.
- **A gap between two turns of the main thread is mostly the display**: whatever is redrawn goes at the pace the compositor
  takes pictures. To judge a page, read the thread's own time in `/proc/thread-self/schedstat`, or that of the process from outside (`editor.md`, "What it costs").
- **A `Slider` may tell its value while dragged** (`while_dragged`) and go `without_a_head`, for what is only looked at.
- **`HeightColours` is a global of its own beside `Skin`**, which is copied into every view and would be too large with 17 shades.
- **gpui selects no text by itself.** `Log` marks from the `TextLayout`s of the rows it drew, by serial and byte, and copies.
- **A suggestion cannot be the active descendant of a text field** in gpui, whose list is no child of it, so `describe` puts the
  reached one into the field's description for a screen reader.
- **The switcher (`ui/switcher.rs`) is a dialog of `Overlays`**, so the header with the stop stays free. Its key is caught at the root
  as the stop's is, not bound, so that no field takes it. It opens over no dialog or assistant's question. Its narrow button's
  bubble hangs below the header, since gpui's tooltip at the pointer would cover the stop.
- **A key that opens or closes a dialog, question, menu or focus-shifting control reaches nothing until it is released** (`ui/pressed.rs`):
  focus goes back to a control whose repeated Enter or release would press it. `Pressed` is a gpui global; `Overlays`, `Menu` and
  controls that hand focus back call `spend_the_key_down` when the last input was the keyboard (covering both key-down actions and
  button clicks that fire on key-up). X11 does not mark repeats as held, so `is_held` is not trusted: an interceptor drops the
  key's downs, ahead of bindings and clicks, until its key up and the few milliseconds after in which X11's false release is
  followed by its repeat. Keys with macOS's platform modifier are never recorded as down, since their key up is not delivered.
  Another key, a window that loses focus or five seconds of silence forget it too. The stop key is never dropped.
- **A file or its toolpaths are reached through `Desk::seek`**, which the editor's guard can hold back, and `PageArea` shows what is
  sought once its page is there. All printers opens with one printer too, so that the row is never dead.
- **A view's own state** (a field being typed, a scroll) stays in the view.
- **`Connection::press_and_listen` and `ask` are for who waits for the answer in a task**: `Asked::answer` ends in `Lost` with the
  link. A refused press still makes its toast; what `ask` is told is for the one who asked.
- **An action is an `ActionButton`, or goes through `Controls::press`**, which asks the action's `Question` and asks
  again if it changed meanwhile, as `Connection::press_as_agreed` tells it. `Connection::press` is for what asks nothing.
  A press returns an `Answer`, which a button waits on; the refusal itself becomes a toast in one place, so a page never
  shows it.

# The editor's page

`Editor` of `tiller-client` decides (`editor.md`). `Editing` drives it, `ui/pages/editor/` draws it.

- **`Desk::editing` is the one text that is open**, and `Shown::Editor` stands over the page while there is one. It outlives a lost connection, and follows the printer's next one.
- **`turn`, `change` and `press` call the editor and then `go_on`**, which carries out its tasks (`editing/carrying.rs`). `look` is for reading that goes on with nothing.
  A file arrives on the main thread in slices of 2 ms with a rest between, drawn ten times a second. Work runs on the background executor, and a text is sent from memory (`Load::Post`).
- **Leaving with unsaved text is asked about once for every way out.** Whatever would lose it asks `Desk::lets_go(Departure)`; a no goes out as `HeldBack`, `Shell` puts the
  question, and `Desk::depart` does what was meant. Another page, the setup, a camera's settings, another printer, removing this one, closing the window and quitting are such ways. A new one goes through it too.
- **`Lines` is an element of our own** (`lines.rs`): it asks for the rows that fit, shapes them, and leaves in `Painted` where they stand, which turns a press into a row and a
  byte and tells an input method where the caret is. A row of ASCII over 1 KB is shaped only in the blocks of 256 columns in sight.
- **Three contexts of keys**: `EDITOR` round everything (save, save as, find), `CODE` the text, `BESIDE_THE_CODE` the find bar, the bar of the new name and the cards, where Escape goes back to the text. `typing` in
  `ui/keys.rs` is the table the text shares with the fields.
- **Tab takes a suggestion that was reached, else it leaves.**
- **From 1200 px the cards stand beside the text**, `cached`. Below, `Side` lays one of them over it, and the find bar waits meanwhile. The page is as high as the window and scrolls inside, but
  never lower than `LOWEST_EDITOR`.
- **A mistake and its explanation both take the width of the card and can shrink to fit.** Keep `whitespace_normal` on the explanation
  so `Prose` wraps even in the narrowest overlay.
- **Save as is an icon beside Save.** With words it pushed the line of the mistakes off a window of 720 by 560.
- **`Suggestion` is the line of a name** of the editor and of the console, and `Prose` a sentence with code in it.

# The cameras

- **Video is decoded by us, not left out**: `tillerd` sends H.264 to every app, and a camera that shows it alone would else be a page of
  excuses. `rusty_h264-decoder` is pure Rust and takes 1 to 2 ms for a picture of 720p, 5 to 6 at 1080p. It knows no B frames, which `tillerd` never
  makes. What it cannot decode falls back to pictures with the reason, as in a browser.
- **`tiller_link::Video` reads the head and the pieces and drives the decoder**, without gpui so that `fuzz/` reaches it;
  the app has `tiller_link::Colours` paint what comes out (`cameras/video.rs`), as the phones' boundary does. What another streamer sends is bounded before the decoder hears
  of it (`video/bounds.rs`), since the decoder takes pictures of many times our size: sides of `LONGEST_SIDE`, 16
  reference pictures, and two pictures in a piece, or those of an interlaced stream would pile up inside it.
- **Every whole picture gets a decoder of its own**, with the head's parameters before it. A picture left unfinished by a
  broken piece would otherwise cost the keyframe after it too.
- **`Stage` is the seam.** Whatever feeds a picture hands `Pixels` or an image to a `Stage`, which turns and shrinks it to what `Wish` asks for,
  and `LivePicture` shows what comes out. Another kind of feed is one more arm in `LivePicture::begin`,
  as WebRTC is (`LivePicture::call`), and changes nothing else.
- **Each watched camera has one thread, `tiller-camera`** (`Broadcast` in `tiller-link`), which reads, decodes and makes the colours. The channel to
  the view holds one picture and the newest replaces it, so a busy window skips pictures and never falls behind. Dropping the `Broadcast` ends it.
- **A picture is watched only while it can be seen** (`Eyes`, `LivePicture::is_looked_at`): the window is visible, the picture is in sight and drawn, and no other is
  in full size. One not drawn for two seconds counts as out of sight, which is how a card that is hidden or replaced by `Arranger` rests.
- **The picture is an entity of its own in a `Kept` tile**, so a new one draws its own tile alone, and the one before leaves the atlas by `drop_image` at the next render.
  `a_picture_draws_its_own_tile_alone_and_leaves_no_old_one_behind` holds both. The tile hears `Reshaped` when the shape changes.
- **Another streamer gets no key and no token** (`cameras/feeds.rs`); ours are fetched as every file is, through `errand::way_in`. A WebRTC session makes several
  requests on its own thread, the last after its view is gone, so it asks for a token when it needs one (`way_in_for_a_call`).
- **A session of WebRTC rests without a link** (`ShownCamera::is_called`), as its video does not come over it and would go on. In a test a picture held
  by the test itself keeps its session: drop it before leaving the page.
- **Full size is `Overlays::open_wide`**, a dialog, so the header with the stop stays free.
- **One camera's settings are `Shown::Camera`**, opened by `Desk::open_a_camera` and not remembered. Its page holds the trial: dropping it takes back what was not kept.
  The picture is moved along with the scroll. It lets the wheel through (`block_mouse_except_scroll`), or the page would stand still under it.
- **What it costs is judged with a release build**: three cameras of 720p at 15 a second took 11 % of a core and the main thread 4 %. A development build takes about twenty times
  that for the pictures.

# The window

- **The emergency stop is outside every dialog.** Its button is in the header, which no backdrop covers: the one there is begins at
  `Header::HEIGHT`, over the whole width, so the printer's menu (`PrinterFace`) stays in reach too. Above the sidebar that menu is
  dimmed like the page (`Shell::dimmed_face`), by a layer that takes no press. The button says "Stop" alone, by the owner's ruling, with the key in its
  tooltip; with several printers it names the one it stops (`safety.md`). Shift+Esc is caught at the window's root in the capture phase, before any field, whatever has the focus.
- **A held key is known by `KeyDownEvent::is_held` alone.** Nothing of ours remembers that the key is down: a release that
  was never heard would then swallow a real press. A stop too many is the right mistake. A key binding cannot tell a
  repeat, so the stop is not one. gpui never sets `is_held` on X11.
- **`StopButton` (`ui/stopping.rs`) is what every stop button presses.** Where the owner had it ask first, the question lies over an open dialog
  (`Overlays::open_above`) and gives it back with what was typed in it; a second press opens no second question.
- **`Overlays` holds the one dialog and the toasts.** Tab goes round the dialog, the header and the printer's menu, Escape closes, and
  focus returns to where it was. Escape is heard at the window's root (`Shell::dismiss_the_dialog`), since a click on the stop takes the focus out of the
  dialog. Whatever has the focus and a use for Escape of its own, as an open menu, comes first. A dialog opens on its harmless answer.
- **An assistant's question stands above everything but the header** and takes no focus (`assistant.md`). Tab reaches it, from
  inside a dialog too.
- **What cannot be pressed takes a reason** (`refused`), shown to the pointer and on focus. It stays reachable by
  keyboard, or nobody there would learn why.
- **The parts are in `ui/parts`**, each in every state on `--page parts`. A new one is added there, as a `Card` in
  `Showcase::cards`, which the skill `ui-lab` draws one by one without a window (`showcase/lab.rs`), at a fixed moment handed to `Showcase::new`.
  The lab's test is ignored elsewhere, since it wants a graphics driver, and has a nextest profile of its own.
- **Icons are `tiller_client::Icon`**, served to gpui by `Assets`. gpui paints an SVG only with a text colour set.
- **On Wayland the window draws its own edges**, by the owner's ruling: `Arguments::decorations` asks for `Client` there, `--system-decorations` leaves them to
  the desktop, and X11, Windows and macOS keep the system's. `--own-decorations` asks for ours anywhere, for trying. `ui/frame.rs` draws them only when the window reports
  `Decorations::Client`: the shadow within `SHADOW` of the surface, which is told as the inset, corners of 14, the edges that resize and the three buttons beside the stop. A
  side that is tiled or maximised has neither shadow nor corner. `edges` sits at `.absolute().inset_0()` over the padded root so its hitboxes cover `(0, 0)..viewport` rather than
  falling below the content at static position (which left all edges and corners dead on KWin). gpui clips to no rounded corner, so whatever lies in a corner of the window takes its `corners`.
- **The navigation is a full-height column with the printer at its head** (`printer_face.rs`), in the groups of `Page::GROUPS`; the header stands over the page alone. **The print is at the
  foot of every page but the dashboard and All printers** (`now_printing.rs`), with its share as a number, pause and cancel.
- **A `Picture` is fetched by `tiller_link::Fetch` and decoded on the background executor**, PNG and JPEG only, and its
  texture is dropped with it. `kept_until_the_next` is for one that follows another every few seconds.
- **Keys are in `ui/keys.rs`, a table for macOS and one for the rest.** `KeyBinding::new` panics on `secondary-`.
- **`SMALLEST` is 720 by 560.** Below 1000 wide the navigation is icons over short words and the printer moves into the header.

# One window

- **`TheWindow` opens the window and shows it again**: for a second start, from the tray, for a pressed notification, and on macOS
  when the dock's icon is pressed. It holds the `Desk` and the `Herald`, so the printers are followed without a window.
- **The first start holds a lock on `desktop.lock` beside `desktop.toml`**, so the configuration folder is what makes two
  starts the same tiller, and a crash leaves nothing that has to be cleared: the system lets go of the lock.
- **It listens on a port of the loopback address**, written to `desktop.door` with a random key that only the owner can
  read. The same on every system, without a path too long for a Unix socket. Who has the key says a `Wish` in one short line
  within a second: `raise` and the name of a page, `stay` for a start with `--in-the-tray` that leaves any window as it is
  without handing over the foreground, or `assistant`, which keeps the connection (`assistant.md`). Anyone else
  is hung up on.
- **The answer comes once the window was asked to come up**, so a start that is told nothing goes on trying: the lock, in
  case the first is closing, then the door. After `Timing::patience`, or where the folder takes no lock, it says so and
  opens a window of its own.
- **Coming to the front is for the system to grant.** Windows wants the second start to hand it over, the one `unsafe`
  call in `instance/foreground.rs`. Under Wayland gpui has no way to pass on an activation token.
- **No console window on Windows, yet terminal output still reaches a caller.** `main.rs` sets `windows_subsystem = "windows"`
  outside tests, and `console.rs` holds the one `unsafe` call that attaches to a parent console when standard streams are
  not already redirected — preserving piped stdio for `tiller mcp` and script redirection while letting `--help`, `--version`
  and errors reach an interactive terminal. `build.rs` embeds icon ID `1` (which gpui loads for the window) and version metadata.
- **macOS bundle identifier is `app.tiller.desktop`** (`packaging/macos/plist.py`) and must never change, because macOS ties
  settings, Keychain entries and permissions to it. Notifications on macOS require running inside that bundle.
- `Knocks` holds the lock: a closure that takes only its channel would let go of it.

# The tray and the notifications

For the owner: `docs/notices.md`, "On your computer". `Tidings` in `tiller-client` decides what is told (`apps.md`), `Herald`
follows, words the tray's menu and carries out what is pressed, and `crates/tiller-tray` is the seam to the system.

- **Every saved printer is followed, not only the one shown**, while notifications are on or the icon is in the tray. A print is
  forgotten soonest at the printer nobody looks at. It costs one lean connection each, which the overview shares. With both
  off, or with no way to tell anybody, nothing is followed.
- **A printer behind a key or a sign-in that is not in memory stays silent** until it is opened once, since a prompt with nobody at the
  window would be a riddle. Its line in the menu says that it wants signing in.
- **Closing the window leaves the app in the tray, and that is the default**: an app that ends with its window tells nothing, which is
  what it is asked for. It holds only while an icon is really shown: `Herald::stays_without_a_window` wants the setting and a tray that took
  the icon, so on GNOME without its extension closing ends the app as before. The first time a notification says where it went.
  Should the tray vanish for `A_TRAY_COMES_BACK_WITHIN` while no window is open, the window comes back: nothing runs hidden.
  On macOS the app always outlives its window, so the switch is not there.
- **`--in-the-tray` starts with no window** (`TheWindow::start_in_the_tray`), waiting `A_TRAY_COMES_BACK_WITHIN` for a tray to take the
  icon since the desktop may start its tray after us at login. If none takes it in time, or `stays_in_the_tray` is off, or there is no bus,
  the window opens instead: nothing runs hidden. A second start with `--in-the-tray` sends `stay` over the door and leaves any existing
  window alone.
- **Autostart (`autostart.rs`, Linux only)** writes `tiller.desktop` into `$XDG_CONFIG_HOME/autostart` (else `~/.config/autostart`) with
  `X-Tiller-Autostart=true` and `Exec` naming the running binary quoted per the Desktop Entry Specification (stripping `/proc/self/exe`'s
  `" (deleted)"` after an in-place update) with `--in-the-tray`, and removes it when turned off. The file itself is the truth: nothing about
  it goes into `desktop.toml`, and `BackgroundCard` reads it off the main thread when Settings opens, so a removed file, `Hidden=true` or
  `X-GNOME-Autostart-enabled=false` reads as off. A symlink or any file without `X-Tiller-Autostart=true` is foreign and never followed,
  overwritten or removed (`rustix` `openat` with `O_NOFOLLOW` and atomic temp file plus rename in the same folder). Tests never touch the
  owner's autostart folder (`Autostart::of_this_system` yields no folder under `cfg(test)`).
- **Closing the window, quitting in the menu and a press that opens another printer all go through the editor's guard** (`Departure`).
- **The menu's stop goes at once and asks nothing**, one entry for each printer with its name in it (`safety.md`). An entry has a
  number that is never given to another deed, so a press on a menu drawn a moment ago cannot stop another printer.
- **A notification opens the window at its printer.** The number of the notice leads to the address in `Herald::told`; no name or address is
  handed to the system for that. gpui cannot pass on an activation token, so under Wayland the desktop may only mark the window.
- **An assistant that found no window to ask in is told once**, until a window has been open again (`assistant.md`).
- **What a followed connection complains of is told as a notification only where no window shows it**, as a stop from the menu that did not go.
- **`tiller-tray` has two halves**: `linux/` speaks StatusNotifierItem, its menu and `org.freedesktop.Notifications` over `zbus` on a
  thread of its own that sleeps between messages; elsewhere `native.rs` uses `tray-icon` for the icon and hands a notice back, which goes through
  gpui's `show_system_notification`. It knows no gpui, so `cargo check --target` reaches it from Linux.
- **The Linux side is ours rather than `ksni` and `notify-rust`.** Both take the bus from the environment, where a test must be able to
  name its own; the second keeps a thread for each notification to hear it pressed and escapes nothing.
- **Names are text.** Markup is escaped only for a notification daemon that says it reads markup, access keys in menus are doubled and
  lengths bounded, all in `words.rs`. Control characters are gone before, by `readable` in `tiller-client`.
- **The icon is painted by `Badge`**: a ring that fills with the print, and a mark for paused and for trouble, so that it does not speak by
  colour alone. It is sent only when it, the menu or the tooltip differs, with progress in whole percent.
- **Tried on Linux only**, against a pretend tray and through the `desktop` skill (`TRAY=yes`). The code for Windows and macOS passes
  `cargo check`; nobody has run it. On macOS notifications need the app to be a bundle.
- **What it costs**: with the window closed, one printer printing and the icon drawn anew for each percent, a release build took 0.09 s of CPU time in a
  minute (0.15 % of a core), half of it reading the connection. Measure it with `utime` and `stime` of `/proc/PID/stat`, with the pretend tray
  stopped, since it asks for everything twice a second.

# What is remembered

- `tiller/desktop.toml` in the platform's configuration folder, with a `version`, now 11. A new shape raises it and reads the
  older ones; `a_file_of_the_first_version_is_read_whole_and_written_back_the_same` stays.
- **A file that is newer or cannot be read is never written over.** The app says so and works without remembering.
- `[look]` is what this computer shows, with copies of the themes it uses, and is not of one printer: "The printer's" follows
  whichever is open.
- `dashboard` of a printer is its layout as last seen (`apps.md`), JSON in a string: TOML has no `null`, and what a newer app
  wrote is kept as it came.
- `authority` of a printer is its own certificate authorities as PEM (`apps.md`, "The link"), added and taken away in `ui/authority.rs`,
  reached from the printers' menu where the address at home is https. What is chosen is shown before it is kept. While adding a
  printer (`ui/adding.rs`), a refusal for an unknown authority (`LinkError::AuthorityUnknown`) offers to choose a file beside
  "Add it anyway", re-checks at once with it, and keeps it only once the printer is added.
- `[background]` is whether tiller stays in the tray, whether it said so once, and what it tells of.
- No password, token or API key goes into it, only `has_key` and `has_pass` for a printer whose key or sign-in at Cloudflare the
  secret store took.
- **`SavedPrinter::address` is what a printer is known by**, in the file, the store and the menu. `other` is its second address and
  `is_outside` says which of the two leads through Cloudflare. An offered address that was turned down is `declined`, and
  `likeness` holds the cards and name and, once learned, the public signing key for both ways.
  Its optional `public_key` is read in the existing likeness table so older apps can still read the file.
  Only the press on the banner of a stranger replaces the key. `uuid` is the one announced for its address at home, and
  `declined_move` an announced new address that was turned down.
- **A `uuid` is learned from an announcement at the address at home**, once, and replaced only while the printer answers there.
  Never while a stranger does (`apps.md`, "At home and away").
- **A new address takes along what is kept under the old one** (`vault::carry`): read, written under the new, then forgotten, as
  one errand, so that a key asked for meanwhile is read after it. A key that could not be carried stays where it was, and the
  person is told.

# Looking for printers

- **`lookout.rs` listens for `_moonraker._tcp` while `Adding` is there**, in the dialog and on the first start, and for the `Desk`
  while the printer shown has a `uuid` and cannot be reached at home, waiting or followed from outside, until it connects at
  home. It ends its thread and its questions when that is dropped, and is started off the main thread.
- **The test build has no other than `lookout/pretend.rs`**, so no test asks the real network.
- **A press puts the address into the field and goes the way of a typed one**, with the check, the key and the sign-in.
- **Where it cannot be looked for, the list is not there** and stderr says why. Windows may ask its user whether tiller may use the network.

# Keys

- **`Vault` is the system's secret store**: the Secret Service through `oo7` on Linux, never its own file, and elsewhere
  gpui's credentials, which are the Keychain and the Credential Manager. Tests use `vault/pretend.rs`.
- **An entry belongs to one address and one kind**, the key or Cloudflare's pass, whose title ends in "(Cloudflare)", and is labelled `tiller: <printer's name>` on Linux, where a new name is written to
  it if the store is open. The other two systems find an entry by its title, so there it is `tiller: <address>` with the
  name as the account.
- **`Desk` connects first and asks the store after**, only once the printer has refused, `has_key` is set and a window is open
  (`!cx.windows().is_empty()`). The stop never waits for a prompt, a printer that needs no key never causes one, and starting with
  `--in-the-tray` at login never pops up a keyring prompt; when a window opens (`Shell::new` -> `Desk::window_opened`), `mind_the_key` and
  `mind_the_pass` run and ask the store as usual.
- **The pass is asked for only once Cloudflare wants one**, so at home nobody meets a prompt because of it.
- **Cloudflare's page opens in the system's browser**, by `browser.rs`, which only remembers the address in tests. The dialog waits for
  the answer; closing it ends the errand and its port.
- **Errands to the store run one after another, off the main thread.** One that fails is ordinary: the key stays in
  memory, a notice says it will be asked for again, and nothing is written elsewhere.
- **A typed key is tried on a connection of its own** (`check`), and the desk connects anew with what came of it. The form
  belongs to the address that asked, and is dropped with it.
- A refused key is not tried again in that run, nor deleted: another machine may have the address for now.
- **Check `vault/keychain.rs` on Linux** by naming it in `vault.rs` for the moment: gpui has the same calls there. Never
  run that build.

# Tests

- `#[gpui::test]` with gpui's `test-support`. `ui/shell/tests/server.rs` is a scripted server on localhost that can go
  away and come back. It keeps files, a queue (`lined_up.rs`), a configuration to set up (`pretend_setup.rs`), a time-lapse
  (`recorder.rs`) and cameras (`pretend_cameras.rs`), which send a picture when told to, takes uploads
  and remembers `everything_heard`.
- **`run_until_parked` draws nothing**: use `run_until_parked_with_frame`. A click by Enter needs the key's release too, and
  no other key let go in between: press Tab and Enter one after the other.
- gpui's timers stand still until `advance_clock`; the link's own run in real time.
