---
paths:
  - "crates/tiller-web/**"
  - "xtask/src/web.rs"
  - "xtask/src/bin/web-bindings.rs"
---

# The website

Leptos, client-side only, for any browser on any device: the way in when the desktop app is not
installed. `cargo xtask web` compiles it to wasm, writes the bindings and copies `index.html`,
`tiller.css` and the fonts into `dist/web`, which `tillerd` embeds. The bindings are written by a second binary of
`xtask`, `web-bindings`, behind the feature `bindings`, so that `cargo xtask` and the workspace build without
`wasm-bindgen-cli-support`. `tiller-web` is an ordinary library; `xtask` asks for the `cdylib` itself.

- **The shell talks to the host it was loaded from**, over one WebSocket carrying a `Session`.
- **The printer name opens All printers** at `/dashboard/printers`. This origin's local storage keeps
  `tiller-printers`, a name and a normalised http or https address per line separated by a tab, without credentials.
  Removal also forgets the likeness under `tiller-identity-` followed by that address.
- **Each other printer has its own `Link` while its tile is here.** `Remote` checks `Recognition` before opening
  its session and keeps the likeness only on admission. Only the shell uses the page's pass, listens for changes
  of sign-in in other tabs or writes the dashboard. Removing a tile or leaving closes its socket and clears its timer.
- **Opening another printer follows a link to its own site**, also for signing in. A page over https gives only
  that link for http. Another origin has to be allowed on the printer, independently of who may sign in.
  A browser hides why a socket failed. Give both the address to check and a way to open the printer directly.
  A stock Moonraker can be watched if it lets the page in. Where it serves no site, use the desktop app.
- **Layouts work from 360 px up.** The sidebar becomes a bar at the bottom on a phone, and touch targets
  are at least 44 px there. Nothing scrolls the page sideways: what is wider scrolls inside a box of its own, and words of
  `.number`, which keeps its spaces, are let wrap where they are a sentence.
- **Colours come from the theme's CSS variables**, never written in `tiller.css`. The one exception is
  `body`'s background, seen before the wasm has run.
- **`cargo xtask web debug`** builds with debug assertions, which adds `/parts`: every part in every state. A new
  part goes there too. The skill `ui-lab` captures each of its cards, so a card's title is its name there.
- **`Appearance` writes the theme's variables into the page**, and into `theme-color`. What this browser remembers (`Look`) is worn
  before the socket is open, so a page loaded again does not flash. The dashboard's layout as last seen is kept beside it
  (`apps.md`): one origin is one printer. `Link` writes it as the session tells of settings, without an effect, so tests see it.
- **No JavaScript of our own** beyond the few lines in `index.html` and `service-worker.js`, and nothing loaded from another
  host: a printer's network may have no internet.
- **Size matters on a Pi's Wi-Fi.** The `web` profile optimises for size; a dependency that adds more
  than 50 KB to the wasm needs a reason. `toml` adds 120 KB, 34 KB as sent: a theme file is the same in every app, and
  a second format for the browser would not be.
- `cargo clippy -p tiller-web --target wasm32-unknown-unknown` is the lint that counts.

# On a home screen

`manifest.webmanifest`, `icons/` and the `apple-` metas make the website open as an app. The PNGs were made once from
`packaging/tiller.svg`; the maskable one and the Apple one are full squares, since the phone rounds them.

- **The manifest is asked for with cookies** (`crossorigin="use-credentials"`), or Cloudflare Access answers it with its login.
  Neither it nor anything else of the website needs a login of ours.
- **Over plain `http://` there is no service worker**, and so no offline page: browsers give one to a secure context alone,
  and a printer at home is `http://` on an address. Opened there without the printer, the app shows the browser's own error;
  only an app that was already loaded says what it says without a connection. Android's Chrome may make a shortcut with a bar
  there instead of installing.
- **`service-worker.js` answers a failed navigation with the offline page**, which it holds itself, and does nothing else.
  It uses no cache, so no older app meets a newer server, and it sends nothing again. It leaves what is the server's
  (`API_PREFIXES`, held together by a test in `tiller-server/src/web.rs`), downloads among it, to the browser. An answer of an
  error, such as Cloudflare's for a tunnel that is down, is not a failure and is shown as it is.
- **A worker stays in a browser after its file is gone**, since the server answers an unknown path with the page. To drop it,
  ship a `service-worker.js` that calls `self.registration.unregister()`, and keep it for as long as old visits may come back.
- **The offline page has its own words and the colours of Glacier and Snowfield**, by the system's light and dark: it has
  nothing of the app to draw from. It says that the stop does not reach the printer either.
- **Safe areas are cleared in `display-mode: standalone` alone**, so nothing moves in a browser. The bar at the bottom clears
  the home bar everywhere.

# Following the printer

`Link` holds the `Session` and its socket, outside the signals. Views never hold a copy of the session.

- **A view reads through `link.follow(feed, read)`**: a memo that runs `read` over the session when `feed` was
  touched, and wakes what draws it only when the result differs. So `read` returns the little that is shown,
  best already formatted, and one temperature changes one text node. `Feed::Object` for one Klipper object,
  `Printer` for anything of the printer, `Topic` for the rest, `Answers` for calls.
- **`link.press(&action)` sends**, and a refusal becomes a toast by itself. A button for an `Action` is an
  `ActionButton`: it greys out with the reason, asks the `Question`, and shows that it waits. An answer given
  to a question that has changed meanwhile is not taken; it is asked anew. `Controls` does so through
  `link.press_as_agreed`; `link.press` is for what asks nothing.
- **`Memo::track` does not work a memo out**, so one that nobody has read yet never wakes what tracks it. Read it with
  `with(|_| ())`.
- **One frame at a time, only while `bufferedAmount` is zero.** What was given to `send` can neither be overtaken
  nor taken back, so the rest waits in the session. The emergency stop alone is written past that.
- **`Keeper` decides, `Link` does.** Waits, deadlines and probes are a state machine without a browser, tested
  natively. A browser offers no ping, so a quiet server is asked for `server.info`.
- **A hidden tab's timers sleep.** A late timer therefore asks for a sign of life before it gives up, and
  `visibilitychange`, `pageshow`, `online` and the window's `focus` check at once. A tab in sight behind another window is
  never hidden, so only `focus` tells that it came back.
- **A refused handshake looks like an unreachable server**: a browser does not tell the status. So `link/door.rs` asks
  `access.info` over HTTP after one on the serving host, with redirects left alone, and words what Cloudflare said.
- **Past the end of a session at Cloudflare the page loads itself again, once**, since only a page being opened gets the login.
  `browser/once.rs` remembers it for the tab until a connection has lasted `SETTLED_AFTER`; without that memory it does
  not load at all but offers a button, so it never goes round in circles.
- **A page cannot change over**, being bound to the host it came from. Where that host is `cloudflare.host` the header says "Away",
  with what is slower and a link to the printer's own address.

# Signing in

- **The login takes the place of any page except All printers** (`pages/sign_in.rs`), under the header with its stop, and the address stays, so
  somebody ends up where they were going. It is a real `<form>` with `autocomplete`, for password managers. An editor with unsaved
  text stays in the page, hidden, so that being signed out elsewhere loses nothing.
- **Kept is what `Credential::to_be_kept` gives** (`link/pass.rs`), never a password or an access token: in `localStorage`, or in
  `sessionStorage` where "keep me signed in" is off. It is written once the printer let us in with it and removed when refused.
- **Other tabs hear of it by the `storage` event**: they forget it, or sign in with it. A tab that signed in for itself alone does not.
  Other devices hear `notify_user_logged_out`.
- **A connection that got in is not used for another credential**: `Link` drops it and connects anew, since Moonraker identifies only
  once, and after forgetting an API key `tillerd` would go on letting the old one in.
- **A picture, a download, an upload or a camera brings a one-shot token** (`apps.md`). Nothing else of a credential goes into an address.
- **`access.info` is asked beside every attempt to connect**, never before it, so that nothing holds up the socket and the stop.

# Pages and tests

- **The print is at the foot of every other page** (`print_bar.rs`) while it can be ended (`JobCard::can_end`), as in the desktop app: across
  the window below the navigation and the page, on a phone above the navigation's bar, and away under a low keyboard with it. The header says
  nothing of the print. It is not on All printers, nor on `/parts`.
- **The wash is one custom property, `--wash`, on `.shell`** (`wash.rs`). Its colour is read from an `<img>` of the printed file that is shown
  anyway (`PrintPicture`), drawn small into a canvas, never from a second fetch, and is remembered for that file. So a page loaded anew
  after a print has ended has no wash until the dashboard showed the picture. A picture of another origin gives no pixels and no wash.
- **The print leads the dashboard** (`LeadingPrint`) while it is the first card of the first column: bare, over both columns,
  with a strip from 800 px of its own width and stacked below that. Anywhere else it is `PrintCard`, bare as well. The page has no title
  in sight, and "Arrange" is at its end.
- **The navigation is a column in the groups of `Page::GROUPS`** from 600 px of window width, each a `role="group"` named by its heading.
  Below that the groups are `display: contents`, so the bar of five and "More" are one row.
- **A view is tested as the HTML it draws**, `to_html()`, which `leptos` gives tests alone through its `ssr` feature. A view
  with an effect needs `any_spawner::Executor::init_futures_executor` first; the effect is then never run. One that listens to the
  window (`window_event_listener`: the temperature chart, a menu) cannot be drawn natively, so what stands around it is a
  component of its own (`TemperatureReadings`, `PageGroups`).
- **A page is a file in `pages/`, and each of its cards a file in the folder of the page.** What a card follows is a function
  returning its memo (`follow_the_print`), which the tests count.
- **A list of thousands draws the rows in sight only**, at places worked out by `InSight`, in the page's own scroll. `Pane` is
  that scroll: a page takes it from the context to follow it and to come back to its place.
- **`HistoryView` outlives the page of the history**, so going back from a print finds the tab, the search and the place.
- **The address is the open folder**, `/files/gcodes/parts/`, and without the slash at its end a file's own page. A folder
  written without it is put right in place (`go_instead`), so going back does not meet it again. `FilesView` keeps the search, the selection and the
  place in each folder.
- **`UploadDesk` lives as long as the app**, so an upload goes on while another page is open. It sends with `XMLHttpRequest`, the one that
  tells its progress, and asks for a one-shot token right before where there is a login. A download is a link with such a token.
- **What is in hand is one context** (`in_hand.rs`): what is held, what it is over and the words of `DropWords`. `Carrying`
  listens at the window, so a target only names itself, with `data-into` a folder or `data-link` a page, and draws `data-drop`.
  Rows of files keep the browser's own dragging, its picture swapped for the label of `in_hand/label.rs`, which a screen reader
  is not told. A folder, and Files in the navigation, open after 800 ms of holding over them, unless they refuse.
- **Files from outside are taken on every page of a printer**, into the folder last open in the files or the folder under them, so
  uploads and their question are shown on every page. A browser tells no names before the drop, so the words have no count.
- **A native drag can end without a `dragend` at the window**: its row may be gone once a folder has opened. So the row listens
  itself, a pointer with no button lets go, and leaving the window hides what is shown.
- **The queue is dragged by pointer events** (`pages/queue/drag.rs`), not by the browser's own dragging, which no phone has: by its
  grip with a finger, so the page still scrolls, and anywhere on the row with a mouse. The page is pulled along at its
  edges, Escape puts the row back.
- **The page of the machine is one memo for each card and row**, so a second of load draws the curves alone (`Topic::Load` is not in
  `Feed::Printer`). `Fetch` in `pages/files/fetch.rs` is the download with a one-shot token, for the files and the logs.
- **Setting up Klipper is at `/setup`**, not below `/machine/`, which belongs to the API (`PAGES` in `tiller-server/src/web.rs`). The
  navigation marks the machine there.
- **`browser::copy` writes to the clipboard through a hidden field and `execCommand`**: `navigator.clipboard` is missing over plain `http://`,
  which is how a printer is reached. It says whether it worked. The rows of `ChangedLines` are `div`s, since Firefox indents what is
  marked and copied out of a list.
- **`.page` is `position: relative`**, or `.unseen` text far down in it makes the whole shell scroll, header and stop with it.
- **`Memo::track()` does not work the memo out**, so what it depends on wakes nobody: in a memo or an effect read it with `get` or `with`.
- **`every_second` needs the browser**, so a part takes the minute as a signal, and a test hands in a stored one.
- **The files' columns and order are in `localStorage`** (`browser/kept.rs`), as `FileLayout::written`, which reads what it does not know as the usual.
- **Tests run natively**, over `Link::over(session)`, which has no socket: the bench takes the frames and answers them. The
  clock of the browser is `browser/still_clock.rs` there.
- **The dashboard has two columns from 1200 px**, as in the desktop app, filled as the owner has it (`apps.md`): `--first` and `--second` are
  their shares, and they follow each other on a narrower screen. A card that another app moved keeps its elements, unless it changes the column.
- **Each `.dashboard-column` is the container `cards`**, so its cards change by `@container cards`, not by the width of the window: a narrow
  column of a wide window is as tight as a phone.
- **Arranging takes the place of the cards** (`dashboard/arranger.rs`). It is dragged like the queue, by the grip with a finger, and pulls the page along with
  `Pane::pull`. The pressed button is found again by its id once its card was drawn elsewhere, and keeps the focus.
- **`Bench::keeping` is a bench whose settings were read**; without it a test finds everything about them refused.

- **The bed's surface is one string of paths** (`bed_mesh/surface.rs`), set with `inner_html`: a drag draws hundreds of patches
  anew for each frame, and an element of Leptos for each was too slow on a phone. Only numbers and names of ours go into it. The names, the extremes
  and the point are ordinary elements above it.
- **A finger turns the bed sideways and still scrolls the page**, through `touch-action: pan-y`. Seen from higher or lower it is by
  the buttons there.
- **A film plays in a dialog** (`timelapse/player.rs`), straight from its address, so that the browser asks for the pieces it needs. Behind a
  login it is loaded whole into an address of the page's own (`whole_film`), since a `<video>` asks many times and a token is good for once.
- **Its length is read with a `Range`** (`read_a_part`), and an answer that is not 206 is not read on: it would be the whole film.
- **A camera's video goes through `MediaSource`**, or `ManagedMediaSource`, which is all an iPhone has (`browser/screen.rs`): the steps come from
  `VideoPlayer`. A browser with neither, or one that refuses to play unasked, sees pictures.
- **WebRTC is the browser's own** (`browser/calling.rs`, `cameras/talked.rs`): one task signals, shows and watches, looking four times a second instead
  of listening, and ends the session itself. What was received is counted by `getStats`, since Firefox counts no frames of a stream on its `<video>`. `keepalive` lets the
  farewell outlive the page. A login's token is awaited there, one for each request.
- **`Eyes` is who may look**, one for the app: the onlooker, the camera in full size and the berths. A picture is in the page only
  while its tab is seen, its frame is in sight (`browser/in_sight.rs`) and no other camera is in full size; else it is taken out and
  its connection with it. An `<img>` loses its `src` first, or Firefox goes on loading.
- **HTTP/1.1 has six connections for a host, over all tabs**, and a stream of pictures keeps one for good. So a page holds three at most,
  two streams and one still (`Berths`), which two windows side by side can do and still load. Video goes over WebSockets, which browsers count apart.
- **Full size is a dialog, never the browser's own full screen**, which would hide the emergency stop.
- **A snapshot is a download** through `Fetch`; one at another host is a link in a new tab, since a page can neither name nor save it.
- **A camera's settings are at `/cameras/UID`.** The page tells the session when it is opened and left, which is what ends a trial. On a narrow
  screen the picture stays at the top while the settings scroll below it.
- **`Picture` keeps its `<img>` while only the address changes**, so the last picture of a time-lapse stays until the next one is there.
- **A name of a file or a macro that may wrap goes through `LongName`**, which lets it break behind `_`, `-` and `.`, and inside a word only where that alone is wider than its line.
- **`follow_the_width` tells a picture its width** (`bed_mesh/room.rs`), through a `ResizeObserver`. The natively run tests get a fixed one.
- **`Bench` in `bench.rs`** is that bench, for the tests of every page.
- **The viewer works in slices between frames** (`pages/viewer/desk.rs`, `studio.rs`), since a page has one thread and a worker would need a second
  wasm: 12 ms of decoding, 10 ms of painting, then the browser has its turn. The file comes through `browser/stream.rs`, read as
  it arrives and never held whole. `ViewerDesk` lives as long as the app, so an open file is still there after another page.
- **The picture is a `<canvas>` given finished pixels**, an `img` whose name is the line in words. A finger on it moves the print and never
  the page (`touch-action: none`), so it leaves room beside itself; the wheel scrolls the page and zooms only with Ctrl.
- **The console fills the page's height**, so its line stays above the keyboard: `interactive-widget=resizes-content` lets the
  page shrink with it, and on a low phone the navigation, the heaters and the filters give way while the line has the
  focus. The stop stays.
- **Safari leaves the page its height under the keyboard**, so there the shell takes the height and the place of
  `visualViewport` (`browser/uncovered.rs`), and only while that is lower than the layout viewport and not pinched. No media
  query hears of it: the shell is marked `data-low`, at the same height, for the rules of a low phone, and carries
  `--uncovered` for what would be a share of `dvh`. The focused field is scrolled into sight again after a change of height,
  since the shell moves under Safari's own scroll.
- **`Log` keeps the read line in place itself** (`log/place.rs`), with `overflow-anchor: none`: Safari anchors nothing, and
  two of them would correct each other. It moves once before a frame is drawn, and compares with the height it moved at
  last, so that lines not yet scrolled to are not taken for somebody reading.
- **A command in the log is pressed to take it back into the line**, which is the history of a phone.
- **`send_typed` writes a typed `M112` past the buffer** as the stop button does.

- **`FormDesk` is a form of `tiller-client` in a dialog**, for a preset and a theme: open, typed into, sent, and closed once it was kept.
  Its effects belong into the component, since a test run natively has no executor for them.

# The editor's page

`Editor` of `tiller-client` decides (`editor.md`); `pages/editor/` turns events into its calls and draws its answers.

- **`/edit/gcodes/a/b.gcode`, `/edit/config/printer.cfg` and `/edit/macros/NAME`** are the addresses, in `PAGES` of `tiller-server/src/web.rs` like every other.
- **A text saved under another name keeps its page.** `Router::is_now_called` puts the new address in place of the old without telling the route's readers, so the page is not
  built anew and the caret and the undo stay.
- **`EditorDesk` lives as long as the app and holds one text**, closed with its page. `turn`, `change` and `try_to` call the editor and then `go_on`, which carries
  out its tasks; a view reads through `follow_the_text`, or `follow` where it needs the session too. `Paper` is that desk with the focus and what lies open over the text.
- **Leaving with unsaved text is asked about once for every way out.** `Router::is_guarded_by` holds back a link and Back alike: the address is put back before the question, and
  `leave_for` goes on after it. Closing the tab gets the browser's own question.
- **A line is keyed by all that it shows** (`DrawnRow`), so a key draws the one line anew and scrolling only what comes in. There is no scroll of the browser
  downwards, only sideways: a file of 100 MB would be too high for it.
- **All typing goes into a hidden `textarea`** (`field.rs`) that lies at the caret and holds the line the editor names. `beforeinput` is taken over where it can be cancelled; what cannot, as an input method's or some
  phone keyboards', is let happen and read as the difference (`typed.rs`). A break stands before and after the line there, so that a phone's Backspace is heard at its edges.
- **The mouse's menu is the browser's own, on that field.** A right press (Ctrl with the left button on a Mac) lays the `textarea`, 44 px
  and `position: fixed`, under the pointer before `contextmenu` asks what is there, so Cut, Copy and Paste come as the events the field
  already takes, with no permission to read the clipboard, which plain `http://` does not have. It goes back to the caret at the next
  key, wheel, press or move without a button. Its Select all is heard as the `select` of the whole field while a menu may be open,
  and means the whole text. The menu key and Shift+F10 need nothing: the field has the focus at the caret.
- **An element takes 26 attributes and handlers at most** in Leptos, and one more panics when the page is drawn, which no native test
  does. The field is full, so `contextmenu` and `select` are heard on `.code` around it.
- **Tab takes a suggestion that was reached, else it leaves**, so nobody is caught in the text. Shift+Esc stays the stop's.
- **From 1200 px the explanation and the mistakes stand beside the text.** Below, one line under it tells what the caret is at, and "What should happen?", the
  explanation and the mistakes each open over it as a sheet. There the line of the mistakes is cut short with an ellipsis, since its
  sheet says it whole and an unbroken sentence widens the page. Under a phone's keyboard the title and the line of the mistakes give way.
- **`CompletionList` is the list of names** of the editor and of the console.
- **`Slice`** (`browser/slice.rs`) is the 12 ms of work and the turn of the page after them, for the viewer and the editor. `Parcel::of_pieces` builds a large upload in such slices.

# The shell and its parts

- **`Handle` holds what was let go until the printer reports**, for a `Slider` and a `HeldSwitch`. A plain `Switch` is for what
  the page itself decides.
- **The figure of a `Slider` is typed over** (`Figure` in `parts/slider.rs`), as in the desktop app: a press or Enter, on the
  figure or the slider, opens it, Enter sends it once through the `Handle`, Escape or leaving drops it. What does not fit is
  told beside the label and stays open. No field stands beside a slider for the same value.
- **The rows of the macros all stay in the page**, `hidden` while folded away or not found, so what was typed into one is
  still there after a search.
- **A handler of a button may run after its view is disposed**, since removing the button or moving the focus off it fires
  `focusout` then. `Tip::hide` reads with `try_get_untracked` for that reason.
- **Links are plain `<a href>`.** `Router` catches the clicks it can serve and leaves modified ones to the browser.
  It is ours because twelve pages, some with a page for each print, file or camera and one with that of the setup, do not need `leptos_router`.
- **Dialogs are drawn into `#dialogs`**, and what lies in `.behind-dialogs` turns `inert`, which keeps focus in.
  The header stays outside both: the emergency stop works over an open question. A dialog focuses its safe
  answer and gives focus back to what opened it.
- **A button or a slider that is off stays focusable**, `aria-disabled` with its reason, never `disabled`. A button shows it
  when pressed, a slider below itself, or in the one line of `SayOnce` above it, which `aria-describedby` then points at.
- **Enter held down presses a button once.** A browser clicks for every repeat, and jogs add up.
- **Leptos writes a true boolean attribute without a value and leaves out a false one**: select `[data-on]`, not
  `[data-on="true"]`. ARIA states are written as the words `"true"` and `"false"`.
- **Shift+Esc is caught at the window in the capture phase** by `stop_key.rs`, and goes no further, so no field or dialog
  takes it for an Escape. A held Escape is swallowed too, with or without Shift: one press is one stop.
- **Chrome and Firefox open their task manager with Shift+Esc**, but neither reserves it: the page is asked first, and
  `prevent_default` keeps it. While the browser's own address or search bar has the focus, no page hears it.
- **The switcher** (`switcher.rs`) hears Ctrl+K and ⌘K at the window in the capture phase, from any field, and takes it from the
  browser. It is a `Dialog`, so the header's stop stays reachable, and does not open over another one. Following a row goes through
  `Router`, so unsaved text in the editor is asked about; another printer is its own site, reached by a link. Its button is in the
  header, which shows the key from 900 px, only the icon from 760 to 899 px and, with several printers, below 390 px, and takes two
  rows below 760 px.
- **`Glyph` puts the file's own SVG into the page**, and `tiller.css` sets nothing on it but size, colour and weight.
