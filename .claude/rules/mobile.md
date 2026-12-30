---
paths:
  - "crates/tiller-mobile/**"
  - "crates/tiller-bindgen/**"
  - "android/**"
  - "ios/**"
---

# The phone apps

Compose on Android, SwiftUI on iOS, over one native boundary.

```
tiller-client + tiller-link -> tiller-mobile (UniFFI) -> Kotlin, Swift
```

- **`tiller-mobile` is the only native boundary.** Front ends ask it for a snapshot when it says something
  changed, and draw it. No protocol, G-code or formatting is written in Kotlin or Swift.
- **The app calls `check_now` when it wakes**, since a socket that died in a pocket looks alive until it is asked.
- It is the one crate that allows `unsafe`, for UniFFI's scaffolding; nothing in it is written by hand.
- **It is built with the `mobile` profile, which unwinds**, so a panic becomes an error in the app instead
  of ending it.
- **Bindings are generated**, by `tiller-bindgen`, and never committed or edited: `cargo run -p tiller-bindgen
  --features cli -- generate --language kotlin --language swift --no-format --out-dir <folder>
  target/debug/libtiller_mobile.so`, after `cargo rustc -p tiller-mobile --lib --crate-type cdylib`. It reads the
  library, so an old one gives old bindings without a word.
- **The manifest names no `crate-type`.** A phone's build asks for `cdylib` or `staticlib` itself, so that every other
  build does not link libraries nobody loads.
- **iOS is built from Linux with xtool**, Android with Gradle, as the owner's other apps are.
- **No variant, record or object that crosses is named like a type Kotlin or Swift builds in** (`List`, `String`, `Map`, `Array`).
  A variant becomes a class inside its enum and hides the real one there, and the generated Kotlin does not compile. Only the
  Android build shows it: `tests/phone` never sees the bindings.
- **Nothing needs a paid developer account.** tiller is free software and whoever uses it signs the iOS app as themselves with a
  free one, so it asks for no capability such an account lacks: no push notifications, no key of Apple's in `tillerd`, no relay
  of ours. The identifier is set at build time, never fixed in the code.
- **On iOS the connection closes in the background** and opens again in front. What a person must hear while the app is closed
  comes through a notice (ntfy, whose own app is woken by its own pushes), never from a socket held open. On Android a
  connected-device foreground service holds the link only while a print is on. Its promoted ongoing notification uses the
  printer's progress, layer, remaining time, temperatures and pause reason. Pause and resume are sent from its actions.
  Cancel and emergency stop open the app, where the normal safety questions and controls remain in place. The service and
  notification end when Klipper says the print has ended. A print marked old carries the stale wording beside its numbers.
- Controls are native to each phone. Targets are at least 44 points on iOS and 48 dp on Android, text
  follows the system's size.
- **Notices stay clear of what is typed.** Usually they lie over the bottom of the page; while the keyboard is open,
  and always on the console, they take room of their own at the top of the page below the header, never over the header
  or the stop. Moving them keeps focus, typed text and a single announcement.

# The boundary

`PrinterConnection` is one printer: a snapshot for each `PrinterArea`, `press` for every action, and a
`PrinterListener` told which areas changed.

- **Two threads of ours for each connection, a third while a picture of toolpaths is wanted, and two for each camera watched, with one more while a protected WebRTC call asks for one-shot tokens.** `tiller-follower` waits in
  `Updates::next_blocking` and books the
  answers; `tiller-teller` compares a picture of every area with the last one and makes the callback. So a slow
  listener holds up neither the socket nor a stop. An area of the dashboard or the console is named only when something
  shown in it differs.
- **Every page of `Page::ALL` has a snapshot and a `PrinterArea`**, with the temperature curves and the sign-in beside them.
  A page is asked for first (`open_folder`, `read_queue`, `read_history`, `read_machine`, …) and its area is told only after
  that. The wishes live in the connection, so a new link reads them again. What failed is read anew only by
  `read_files_again`, `read_queue_again`, `read_history_again` and their like, which is what "Try again" calls.
- **Which pages there are is `pages()`**, as `Page::is_offered` says, told by `PrinterArea::Pages`. The free function `pages()` is every
  page with its title; an app lists the offered ones, and the one that is open. The lights are therefore read on every new link,
  asked for or not.
- **The teller does not build a page to compare it.** It marks each wanted one with the circumstances of the printer, the
  counts of the `Topic`s it follows and what was asked, so an area of a page can be told when nothing shown differs. What can
  be long is given in pieces: files, the queue, the history and the mesh take a first row and a count.
- **An action crosses as data where a phone composes it**, and as an opaque `CarriedDeed` where only `tiller-client` makes it
  (a camera put on, a theme or a test kept, a time-lapse setting as a button, what is done to users). It is turned back with
  the session, which `Delete` of files, a time-lapse setting and a camera's setting need. `PrinterAction::SetUp` alone is
  refused, by the owner's ruling: Klipper is set up on the website, which any phone opens, or in the desktop app. A note on the Machine
  page says so wherever the setup is offered (`SetupHead::NOT_ON_A_PHONE`), and `ToSetUp` names both places.
- **A form is an object holding what is typed** (`PrinterReceiverForm`, `PrinterPresetForm`, `PrinterThemeForm`,
  `PrinterUsersForm`, `PrinterOwnTestForm`, `PrinterPriceForm`): `shown()` carries no typed password, `text(slot)` gives one field at a time, and `save` returns `None`
  while a field has a problem, then tells `is_waiting` and `is_kept`. A theme's preview, faintness and refusal are
  `ThemeForm`'s, so the stop can no more be hidden from a phone than from the website.
- **Settings have the presets of other apps and the owner's tests** in `ShownSettings` (`offered`, `own_tests`, `new_test`,
  made with `new_own_test`). `read_settings` looks for the presets too, also on a new link.
- **The dashboard is arranged with `arranging()`**, told under `PrinterArea::Settings`: both columns with every card, hidden
  ones included, four buttons each, the widths and the way back to the usual. No dragging, so its about says nothing of it
  (`Arranging::ABOUT_BY_BUTTONS`). `dashboard()` leaves hidden cards out, as the other apps do.
- **Prices are typed with `change_prices`**, `None` while `ShownStatistics::prices` says why not. Each change is a call of
  its own, so the form waits for all of them.
- **Lights** are read with `read_lights` and `read_lights_again`, and `lights(width)` is the whole page: every strip drawn as cells and
  marks for that width, parts, its buttons for each target and tint, `light_typed` for a colour written as a number (`Misfit`
  has the words), scenes, the looks of the stages and the draft. The dashboard's strips are `ShownDashboard::quick_lights`, without
  pictures. Every deed is a `CarriedDeed`.
- **The draft of the lights is the session's**: `open_lights` with a `PrinterLightsSubject` (a scene and a strip carry their own),
  `edit_lights` with a `PrinterLightsKey` for each setting, `close_lights` to discard or go back, keep and preview as its buttons.
  `Tinted` and `Level` set a colour from what the knob shows, so no app composes one. `Core::connect` hands the draft to the next
  session, so it survives `disconnect`.
- **An app calls `leave_lights` when the page or the draft's screen is left and when it goes to the back.** `disconnect` and dropping the
  connection end a preview too, ahead of the close; one still unanswered then runs out by itself. A lost link ends it. Nothing
  begins it again.
- **A camera's settings are the session's draft**, not an object: `open_camera_settings`, `camera_settings`, and
  `PrinterCameraDeed::{Turn, SetNumber, Choose, Name}` pressed, which name a setting by its key. Keeping and taking back are
  its buttons.
- **A camera on the network is added with a `PrinterCameraForm`** (`new_network_camera`), offered in
  `ShownCameras::network_camera`. It is changed and removed like any camera of ours. Its address and login cannot be changed,
  as in the other apps. The password is held by the form alone: `shown()` carries no typed text, the desk keeps no `Action`
  that holds it (`Sending::save_a_secret`), and a refusal keeps what was typed.
- **Importing a Moonraker's prints is a `PrinterPrintImport`** (`new_print_import`), offered where `ShownHistory::import_label`
  is set. It sends `tiller.history.import` as a plain call and reads the reply from its ticket, so it survives redraws and nothing is
  sent twice or again after a lost link. The desk is told to wait for the call, so the History area is named when it is answered.
  The API key is held by the object alone: it is in no record, forgotten on success, and goes with the object when the sheet
  closes. An app keeps it in no saved state.
- **Statistics and one print** are asked for under `PrinterArea::History` (`read_statistics`, `open_print`). The charts come
  drawn for the size given, like the curves.
- **Users are read once the server says it has them** (`read_users`, `PrinterArea::Users`), and again on a new link, which
  `Session::closed` had emptied.
- **The API key lives only in a `PrinterApiKey`.** `show` asks for it, `revealed` gives it, and it is let go by `hide`, by
  `disconnect`, with the object, and when the key is renewed or the users are lost. The desk keeps no `Action` that holds it,
  and the teller nothing to compare.
- **Spools are asked for like a page** (`read_spools`, `PrinterArea::Spools`): `spool_card`, and after `open_the_spool_list`
  `spool_choices`, whose search lives in the connection so a new link opens the list again. Both are `None` without Spoolman.
  The dashboard reads them when it appears, and a row of its sheet is pressed like any action, question included.
- **Sensors beside Klipper are rows of `temperatures()`** (`others`), so the dashboard's area is named only when a value, a name
  or a range differs. Their spark lines move with time and are in `temperature_curves().traces`, by the row's `key`;
  `sensor_traces()` gives them without drawing the charts.
- **Notices are asked for with `read_receivers`** (`PrinterArea::Receivers`, not `Notices`, which are the toasts).
  The `shown()` of `PrinterReceiverForm` carries no typed text at all.
- **The code of a receiver is read by `receiver_code`** until `forget_the_code`, which every way of closing it calls;
  `disconnect` forgets it too. It has the address to open for each kind of phone beside the picture, whose modules come row
  by row. It and its parts print nothing with `Debug`.
- **The bed mesh crosses with the shade of every point** (`ShownMeshRow::shades`, `ShownMeshRow::spoken` for screen readers, the
  scale's words in `ShownMesh::scale`, `ShownMesh::first_row` for a slice), and `ShownPalette` with the 17 colours of the heights
  and the ink on them, so a phone paints a heat map without a scale of its own. Rows come from the back to the front.
  `bed_mesh_reading(row, column)` turns a drawn row and column into `BedShape::reading` as `ShownMeshReading` (`None` outside or
  at an unprobed point such as a round bed's corner). On both phones `MeshRoom` (in `ios/Core` on iOS) finds the cell under a
  finger: a tap or sideways slide marks a probed point with an accent outline and shows `ShownMeshReading::spoken` in two
  lines kept free below the map, which hold it at the usual text sizes so nothing jumps, while a vertical drag still scrolls the page; the mark stays until the same point is tapped
  again or another mesh is shown, and TalkBack and VoiceOver read the summary and each row as children.
- **Manual Z probing is `by_hand()`** (`Option<ShownByHand>`, `None` while idle, told by `PrinterArea::ByHand`), so other pages
  never read the bed mesh just to draw the bar. It carries every word of the card and bar, the height and bounds, the mesh point
  in words, the shared refusal, whether it is old, and each button as `ShownHandButton` (`ShownButton` plus `spoken`), backed by
  `PrinterAction::ByHand` (`CarriedDeed`). The teller compares `Option<ShownByHand>` directly, so changes to `manual_probe`,
  printer state and the mesh are all told.
- **The app moves the bytes of a file, `PrinterTransfers` says everything else** (`transfers()`, one object for each app's line to a
  printer). `add` takes a name and a size into `tiller-client`'s `Uploads`, `go_on` gives the next `PrinterHaul`: its address, its
  form fields, the file's name and `needs_a_token` (`PrinterHaul` never prints `address` with `Debug`). It is called again whenever something ended and when `Standing`, `Files` or `Print` is told,
  since it reads folders and begins only on an open link. The app reports with `has_moved`, then `answered` with the status and the
  body, or `gave_up`, with `NoRoom` where the phone cannot hold what it has to prepare; the refusal shown is the server's own words, or `ArchiveWords`' words for a packed archive. `question()` and `answer` are the taken name's, `download` gives
  the haul the other way, `download_way` separates a plain file from a packed archive with `ArchiveWords::suggested_name`, and `pack`
  waits off the main thread for the link and calls `tiller.files.pack`, returning a haul with `needs_a_token: false` or a refused row.
  `shown()` gives the rows with their words and the Print button of an uploaded G-code, which is
  `FileDeed::Print` and asks as anywhere. `add_to_print` ends a file Klipper cannot print before it is sent. Every file a
  person gave has a row, so one the app cannot read is told with `cannot_be_read`. `stopping()` is the question to ask before the
  line is let go, naming what moves or waits, `None` when nothing does. `size_in_words` is a file's size for a list the app
  makes itself.
- **An empty folder invites a phone to what it can do** (`shown/files.rs`): nothing is dropped onto it, and both phones are
  invited to choose a file to upload. Downloads are offered on both, a selection and a folder as an archive among them.
- **Several chosen files are `chosen_files`** (words and deeds, items that have gone left out) and a move's way through folders
  `folder_choice`. A folder among them is read with everything below it (`look_into_folder`), so a refusal counts what is in it.
- **Pictures and files are paths to fetch**; the boundary fetches none of them, and reads by itself only a
  camera that is watched. For the viewer `load_viewed_file` gives a
  `ViewerLoad`: the app fetches its `address` and hands it the pieces through `read`, then `has_read_all`. A fetch that ends
  otherwise says so: `was_refused` with the status and body, `was_cut`, or `call_off` when the app gives it up, which offers
  the file again. Naming another file or loading again makes a load deaf, so two loads never mix, from any threads.
- **The picture of the toolpaths is asked for with `show_picture`**, with its size in pixels, the phone's density and the four
  colours of its theme (`panel`, `border`, `muted`, `text` as `#rrggbb`), and read with `picture()` once `PrinterArea::Picture`
  is told. The app asks again when its size or theme changes, and after `disconnect`; `close_picture` when it leaves the page.
  A change to what `Viewer` shows paints by itself, so the app keeps no timer.
- **The pixels are `R G B A` in that order, row by row without padding, every alpha 255**, so premultiplied or not is the same.
  That is what `Bitmap.Config.ARGB_8888` takes with `copyPixelsFromBuffer`, and a `CGImage` of 8 bits a part with
  `premultipliedLast` in the default byte order. A test holds it. The picture is painted at most twice the size of the
  phone's points (`ViewerRoom::Phone`), so it may be smaller than asked and is scaled to the view.
- **A side of a picture is at most 4096 pixels and both together 4096 by 2048**, since we allocate it, and more than once: at
  most about five times its bytes are held (the painting under way, the last whole one with the ground under it, the finished
  picture), and `picture()` copies it once more.
- **`tiller-painter` paints and nothing else does.** It follows the wish and the viewer's desk, `Easel` decides between the
  quick and the whole picture, and between two pieces it looks whether a newer wish drops the painting. It holds neither the
  session's lock nor the viewer's desk's while it paints, and it never calls the app: it rings the teller. Another file ends
  the thread and its picture with it, `disconnect` and `close_picture` wait for it to end, and letting go of the connection
  ends it for good. The picture is of the thread that made it, so two files never mix.
- **Fingers go to `ViewerGrip`** (`viewer_take`, `viewer_move`, `viewer_let_go`) in pixels of the picture as asked: one turns
  or shifts, two bring closer. Buttons are `viewer_step`, `viewer_face`, `viewer_colour_by`, `viewer_show_moves`,
  `viewer_show_alone`, `viewer_go_to_layer` and `viewer_follow`.
- **The offsets from UTC are handed over beforehand** (`keep_time_of`), each with the moment it begins: a moment has the last
  one begun, one before all of them the first, and without any it is UTC.
- **Locks are taken in one order**: a run's desk, then the session, then the viewer's desk; a `ViewerLoad`'s decoding comes
  before the viewer's desk and is never held with the session. The painter's own locks are held with no other. Nothing long
  or foreign (decoding, painting, a callback) runs while the
  session is locked, since the emergency stop needs that lock.
- **The text of a typed size, speed or flow is the view's** (`rememberSaveable`, `@SceneStorage`, and `@State` for speed and flow on iOS, so that no
  old text stands for what the printer does after a relaunch), and `chosen_stride` and `typed_setting`
  read it again as it or the movement changes. A button with a problem carries `PrinterAction::HeldBack`, which sends nothing and
  tells the words. Speed and flow follow the printer until typed in (`TypedEntry`), go only by Set, or Done on Android since iOS's
  decimal keyboard has no key for it, and a drag of the slider drops the text.
- **A login is `sign_in` and `sign_out`**, the password used once: it goes to the open link, or waits for `connect`, and
  `disconnect` drops it. Signing out of an API key only forgets it, and Moonraker identifies a connection once, so `sign_out`
  then opens the connection anew, as the desktop app does. `credential_to_be_kept` is for the secret store alone, told by
  `PrinterArea::Credential`; `None` after there was one means forget it. `PrinterCredential::from_what_was_kept` opens the next
  connection with it. Where a way is not encrypted, `signing_in` says so, and it offers the sources of users only when the server
  names more than one. What could not be read or kept is `kept_sign_in_words`, shown on the login and with the printers.
- **An address with a token is made in one place.** `url_for_picture` is for a `ShownAddress`, `url_to_carry` for the address of a
  `PrinterHaul`; both add a fresh one-shot token at a protected printer, and neither changes `url_of`. They block, up to five
  seconds, for the link and for the server, so they are **never called on the main thread**. They wait for a link that is not open
  yet, since Android's own file picker puts the app in the background and a download is asked for before it is connected again.
  A connection closed while they wait ends the wait at once, and `None` is shown like anything else that did not come. The
  token is taken right before the request, and the address with it is never shown, logged or kept.
- **Headers for an HTTP request of the app come from `headers_for_url`**, which takes the URL about to be asked for and returns
  a list of `PrinterHeader` (`name` and `value`, never printing `value` with `Debug`). It returns the Cloudflare pass header
  only while the connection stands on the protected way outside and the URL's origin matches that way; at home, disconnected,
  or for any other host it is empty. Every request beside the socket — `url_of`, `url_for_picture`, `PrinterTransfers`,
  watched cameras and protection checks — reads address and pass together from `Core::is_answering_at`, and a watched camera
  restarts on the new way when the connection changes over.
- **The secret store has one thread, in order.** On the main thread a `Desk` takes the credential only from the line of a printer
  still kept with that id and address, and queues the write; a forget queued later comes later, so nothing is counted or numbered.
  A line is made once, after its kept credential has been read. A line that is left is asked once more for what it holds, which
  is written but never forgets, so a sign-in just made is not lost by switching. A killed app keeps what was last written: each
  write replaces the whole, and one still waiting is lost, which leads to the login again. A kept text that cannot be read, or
  is no sign-in, is forgotten.
- **The dashboard is `dashboard()`**, two columns of cards in the owner's order, those with nothing to show left out, and its print is
  `job()`, which has a `blank` for when there is none and `ShownJob::parts` (`ShownParts`: heading, summary and `ShownPart` rows with state and spoken words) while a labelled print is running.
- **`PrinterArea::Questions` says that a question on the screen may have changed**, when the check of a file has come in. An app that
  shows a provisional one asks `offer` for it again then, and once right after it put the question up: the answer often comes first.
- **A camera's `still` is an address and how often to fetch it**, for an app that does not watch the camera, and for a watch that says
  `takes_stills`.
- **A camera is watched with a `PrinterCameraWatch`** (`watch_camera`, told through a `PrinterCameraListener`): `start` with the
  largest side wanted, `picture()`, `state()`, `stop`. The boundary reads and decodes, the app only draws, turning and mirroring as for
  stills. A picture is the JPEG the camera sent, for the phone's decoder within `picture_limits`, or `R G B A` of a decoded frame,
  halved only while its longest side stays at least as long as asked, since the colours shrink by powers of two alone: a frame is never
  drawn from fewer pixels than the view has while the camera sends more, at most about 3.5 MiB (~3 ms on one core in the `mobile`
  profile) for full 720p and 7.9 MiB (~7 ms) for full 1080p.
- **One telling at most is untaken, and `picture()` takes it.** A newer picture replaces the one not taken, so a slow phone loses
  pictures and never queues them. `newer()` also says that `state()` differs.
- **Which feed comes is the watch's own `Onlooker`, which plays video and WebRTC, with no HLS**, with `VideoHope` as in the other apps, so
  what `cameras()` says of a feed stays what an app without a watch can do. A video given up is tried again after a new link or `start`.
  `takes_stills` is set where the feed is stills, or its stream of pictures never came.
- **A watch streams only between `start` and `stop`, and while the link is live.** The app says when it is seen. After a reconnect it
  begins by itself. Starting one stops another of the same camera on that connection. A camera at a protected printer gets a one-shot
  token for each stream, a streamer elsewhere nothing. `tiller-watch` decides, `tiller-camera` (`Broadcast`) reads and decodes.
- **Addresses are read and opened by the boundary**: `read_address`, `name_of` and `check_authority` for a form, `url_of` for a page or
  picture of the printer, `picture_limits` for what may be decoded.
- **`PrinterLook` is the look of the device**, outside any connection: its text is kept by the app, `palette` gives every token and the
  colours of the curves, `follow` takes over a printer's theme. It offers the printer's own, light with dark and a theme of
  this device alone, with `themes` for the list and `pick` for one of them. `pick` sends something only where the printer's
  own is shown, and then returns how that went. What is kept is `Look`'s own text, which names all three choices.
- **The console's line is a `PrinterCommandLine`** (`command_line`): `typed`, `up`, `down`, `take`, `put`, then `enter` gives
  the script, which goes through `send_typed`, and `sent` once it went. **A cursor crosses in UTF-16 units**, what Kotlin and
  Swift's `utf16` count, and is turned to bytes here.
  The phones draw what it suggests as a row above the field, beside it where the height is cramped, and have buttons for older and
  newer. Their Send button calls `typed` before `enter`, so it sends what is in the field and not a suggestion the arrows reached.
- **The console's filters live in the connection** (`turn_console_filter`, shown in `ShownConsole::filters`), so
  `console(newest)` counts the lines that are left and a new link keeps them.
- **The callback carries no data and comes on a thread of ours.** The app goes to its main thread and reads the
  snapshots there. An exception out of it is caught, and the next change is told all the same.
- **While a countdown or an age is on screen the teller wakes each second**, and again when a `Hold` lets go. Nothing
  in Kotlin or Swift keeps a timer for them.
- **`disconnect` waits** until the link is closed and no callback is under way, except when called from the callback
  itself. It belongs off the main thread. `connect` after it is a new link that still shows the last known printer,
  through `Session::remember`; nothing pressed before is sent.
- **The connection has to be let go for its threads to end**: `close()` in Kotlin, the last reference in Swift. That is
  why no method of ours is called `close`, nor any field `object`.
- **`press` returns `Asks` until it is given the very question it asked.** The answer to one question, "Cancel
  benchy.gcode?", does not pass for another; the session compares and sends in one step. `emergency_stop` never asks.
- **A refusal is both returned and told as a notice.** One that Klipper makes later comes only as a notice, and so does what
  the session has to tell by itself (`Changes::told`), such as that the API key may have changed.
- **Shares cross as percent**, as they are shown; `PrinterControl` says what is tuned. A number that is not finite is
  an error before it reaches the session.
- **Temperatures cross in the owner's unit and are turned back here.** A target's dial has its value, scale and sign in that
  unit, and `PrinterControl::Target` carries the unit it was shown in (`PrinterDegrees`), so a change of setting cannot
  reread a number. The desk holds and Klipper gets Celsius. A shown 0 is off in either unit. What is typed into such a dial
  is read with `read_setting`, since its scale alone starts above 0 in Fahrenheit.
- **A light's colour is set one channel at a time**: `ShownLight::channels` are the sliders, and `light_with` gives the action
  that keeps the other channels of the whole chain. `leds` is what each one glows, `None` for a dark one.
- **`PrinterCredential` is opaque.** It goes in and is never read back. `NotAnAddress` does not repeat what was typed,
  which may hold a password.
- **Home and away cross in the same connection.** `PrinterConnection::new` takes an optional `away` address and a kept
  `PrinterPass` beside the address at home. `PrinterPass` is opaque, prints nothing with `Debug`, and moves to and from the
  secret store with `to_be_kept` and `from_what_was_kept`. `PrinterArea::Pass` tells when a pass was renewed or is over, and
  `pass_to_be_kept` gives the text for the secret store alone (`None` once it is over); `take_pass` hands in a new pass or
  forgets it, connecting anew when forgetting while away or connecting so a socket opened with the pass never lives on while a
  connection at home goes on and the printer's credential stays. A pass renewed while the connection closes is
  still kept, since Cloudflare may have ended the one before it; news of a connection that another has replaced is not heard. `ShownStanding` carries `place` (`Home` or `Away`), `offered_away` when an away address was learned at home and
  none is known yet, `pass_warning`, and `sign_out_of_cloudflare` (`Option<ShownQuestion>`) while a pass is held; `ShownBanner::sign_in_at_cloudflare` asks for a sign-in when needed, all in
  `tiller-client`'s words. `network_changed` tells the link when the system reports a network change, leading home without
  waiting for the timer.
- **`read_away_address` reads what is typed for the address outside**, and `cloudflare_sign_in_words` has the words of the
  sign-in that are not on the banner, including `not_deleted`, those of the desktop app.
- **Signing in to Cloudflare crosses as `PrinterCloudflareSignIn`.** `start` takes the away address, the app's own callback
  link (whose scheme is set at build time, never fixed in Rust) and a `CloudflareSignInListener`, and returns without blocking.
  Its watcher thread (`tiller-cloudflare`, beside `tiller-sign-in`) tells `open_page`, then `signed_in` with a `PrinterPass` or
  `failed` with a finished sentence. `answer` validates and hands in the callback URL without blocking, refusing a wrong `state`,
  a second callback or one too late in `CloudflareError`'s words; `cancel` and dropping the object end both threads without
  blocking.
- **`likeness` is a text the app keeps beside the address** and hands to the next `PrinterConnection`, told by `PrinterArea::Likeness`. Keep the whole JSON, including the optional `public_key`. Without it
  a stranger at the address would be shown the key (`apps.md`, "At home and away"). `ShownBanner::same_printer` is there when one
  answers, and `it_is_the_same_printer` is its press.
- **`trust_the_authorities` takes the printer's own certificate authorities as PEM text** (or `None` to clear them), before
  `connect`, for that connection alone. The phone app keeps the PEM beside the address, never the boundary; a wrong one is
  refused with `MobileError::UnfitAuthority` in a finished sentence. What the app kept goes to `trust_the_kept_authorities` on later starts,
  which looks at no dates, so an authority that has expired since does not shut a phone out where the desktop app still gets in.
- **A snapshot is of one moment**: the session and the link's standing come from one `Link::read_with_standing`.
- **`tests/phone` uses the exported functions only**, against a real `tillerd` and `tiller-sim` in the same process, so
  it is for Linux. The simulator reports nothing, a shutdown included, until `advance` is called.

# The Android app

`android/` is a Gradle project of its own. One `./gradlew assembleRelease` builds everything from a clean checkout; `cargo xtask check` knows
nothing of it, so it passes on a computer without Android's SDK.

- **`buildSrc` holds three small tasks and no plugin of others**: `CargoLibrary` builds `tiller-mobile` with the `mobile` profile for
  arm64-v8a and x86_64, `KotlinBindings` runs `tiller-bindgen` over it, `SharedAssets` turns `assets/` into fonts and drawables. All of it goes
  into `build/`. Cargo is told not to strip, since the bindings are read out of the library; Gradle strips what goes into the APK.
- **Every library is aligned to 16 KB pages**, ours through the NDK's default. Check with `zipalign -c -P 16 -v 4` after adding one.
- **From Android 8 (26) on**: `java.time` with its zone rules and adaptive icons are there without a library that fills them in.
  Lint fails on a call that is newer.
- **The identifier is `tiller.applicationId`**, `tiller.phone` without it, **the key `tiller.signing.*`**, and without one the debug key Android made for
  this computer. No key, `local.properties` or built file is in git.
- **Few libraries**: Compose with Material's controls in our colours, coroutines, JNA. Pictures come through `HttpURLConnection` and `BitmapFactory`.
- **An inline table of `libs.versions.toml` stays on one line.** `java-formatter` breaks a long one over several, which Gradle cannot read;
  such an entry is written with dotted keys instead.
- **The stop is in the header, above everything.** Compose puts a `Dialog`, `Popup`, `DropdownMenu` or `ModalBottomSheet` into a window of
  its own, which would take the first press beside it. So none is used: a `Sheet` is drawn below the header by `OverlayHost`.
  Where the keyboard leaves next to nothing, sideways, the header shrinks to the stop alone in the same corner.
- **The bar holds the four most used pages (`Page::MOST_USED`) and "More"**, which lists the others in a `Sheet` in the order of
  `pages()`. "More" is shown as selected while one of them is open, and Back from it goes to the page of the bar left last.
  The sheet also says as whom one is signed in and has Sign out, and Sign out of Cloudflare while a pass is held, each asking first. While the printer asks for a login, the login
  stands in the place of every page, below the header, so the stop stays in reach.
  A new page is an entry of `PageHere` and a line in `OpenPage`, nothing in the navigation; `isInTheBar` says where it stands.
  The rail keeps "More" in sight and scrolls the four above it where it is low.
- **Settings is one page behind "More" and each section a screen of its own** under the header, with "Back" and the system's gesture to the
  list, never a dialog. A section is offered only where the printer has what it is about. The themes are on the Printers page too, which is
  where "One" theme of this device's look is picked from.
- **A form of the settings is the boundary's object, held by `Line.forms`**, so it outlives turning the phone and is closed when it is left.
  It is closed on the thread of the presses, after a save pressed before. What is asked of a printer already left is dropped there.
  What is typed is in `rememberSaveable` and told to the form again where it differs. An editor over a list opens at its top (`OverTheList`).
- **A secret typed there is in the form alone, never in saved state** (`SecretField`), and accessibility is told a mask: Compose's secure
  field hands a screen reader the text itself. The API key is read only after a press and let go on leaving, and where it or a receiver's
  code stands the window is `FLAG_SECURE`.
- **The dashboard is arranged with buttons**, which a screen reader can press. Nothing is dragged.
- **A camera is watched only while its tile is in sight and the app in front** (`page/Watching.kt`). A picture is made into a `Bitmap` off
  the main thread, two of them taking turns (`picture/Frames.kt`), and one is written again only once the screen has drawn the other.
  A screen reader hears the camera's words, never each picture.
- **A stop has a thread to itself** (`Hands.stopping`), other presses go one after another on `Line`'s, connecting on a third. `disconnect` and `close`
  wait until a stop that was pressed has been handed over.
- **`tiller.phone.file` moves files with `HttpURLConnection`**, streamed both ways and never whole in memory, trusting the printer's
  own authority as `Pictures` does. Every request is made by `requestTo`, to an address `url_to_carry` gave on the carrying
  thread when `needs_a_token` is set, or directly for a packed archive. An archive asks where to save first (`CreateDocument` with
  `application/zip` and `suggested_name`), then calls `pack` off the main thread; a chunked reply that breaks off counts as lost
  and deletes the document. An upload says its
  length beforehand, or the form would be held in memory. What a Moonraker answers is read up to 64 KiB.
- **A file from another app is not trusted.** Only `content:` addresses are read, since another scheme could name the app's own
  files, and only the display name is taken from its provider, as a name and never as a path; the server checks it again. A
  provider may throw anything: every call to one and every stream of one goes through `Provider.kt`, which makes it an
  `IOException`. Our own code is in no catch-all.
- **Shared and opened files arrive as intents** (`SEND`, `SEND_MULTIPLE`, `VIEW` of G-code), into the one activity (`singleTask`).
  One launched again from the recent apps, or an activity restored, takes nothing a second time. They go to the root of the
  G-codes, after asking which printer when there are several. Nothing prints by itself.
- **A transfer runs while the app lives, with no service.** In the background what is moving goes on as long as Android lets it,
  and what waits its turn waits for the link. Choosing or adding another printer, and removing or
  changing the open one, asks first while anything moves or waits (`Desk.unlessItStopsTransfers`), then calls all of it off and
  forgets the list. A cut upload says
  so and is not begun again. A download that failed or was called off deletes its file, and says so when it cannot.
- **`HandOver` is the listener**: it gathers the areas and goes to the main thread once, where `Showing` reads the snapshots.
- **One `Line` is one printer.** It is connected while the app is on the screen, turning it included, and disconnected in `onStop`. No service
  holds it: nothing here runs in the background.
- **A refused button can still be pressed** and says why, in the state a screen reader speaks and as a notice.
- **Manual Z probing (`ByHandPanel`, `ByHandBar`)** stands as the first card on the bed mesh page and as a bar above the page,
  below the header, on every other page except Bed mesh, Printers and the login (`showsByHandBar`); pressing the bar opens the
  bed mesh page while the stop stays above all. Step and halfway buttons wrap in `FlowRow`, keep stable keys so TalkBack focus
  stays put while heights change, and carry `spoken` as their content description.
- **What was typed or chosen is in `rememberSaveable`**, which goes by the place in the composition. So nothing moves to another place when the phone is turned:
  `SideBySide` and `Frame` lay the same children out differently.
- **`printers.json` has a version** and `Migrations.ALL` a step for each older one. A file that cannot be read, or is newer, is never written
  over: the app says so, and "Start a new list" puts it aside under another name.
- **Only `credential_to_be_kept` and `pass_to_be_kept` are stored**, an API key or a refresh token, and the Cloudflare pass
  under a key of its own (`pass:<id>`) in the same file, so a store written before there were passes opens as it was. Android
  encrypts them with an AES key held by Android Keystore, the cipher making its own IV, and writes the ciphertext to a file of its
  own beside `printers.json`. No password is ever stored, and a secret never enters `printers.json`, logs, saved state, a
  `toString` or backups. Writes and reads go one after another on `Hands.keeping`.
- **A pass belongs to a printer and its address outside.** `PassKeeper` (no Android or UniFFI types, tested on the computer) owns
  keeping and forgetting passes on `Hands.keeping`: `PrinterArea::Pass` writes a renewed one and removes one that is over;
  `Kept.stillLeadsOutside` keeps a line that was left from writing it under an address changed since. Signing out of Cloudflare
  forgets the pass in the connection (`take_pass(None)`) and deletes it from the store while leaving the printer's credential,
  ignoring any renewal in flight from before the press, and tells the person via a notice (`Line.troubleOfPass`) if deletion fails.
  Changing the address outside or removing the printer forgets it, changing the address at home does not. One that cannot be read
  is forgotten without touching the credential.
- **Home and away**: `SavedPrinter` has `away` and `declinedAway`, the address learned at home that was turned down (the offer is
  shown until it is taken or declined, and "Use it too" is the same change as typing it). The form reads it with
  `read_away_address`, which takes a bare name for `https://` and refuses what others could read along. The header says "At home"
  or "Away" from `ShownStanding::place` once an address outside exists, `Aside` shows the pass warning or else the offer, and the
  banner carries "Sign in to Cloudflare". A printer known only by its name outside keeps that address as `away` too once it has
  signed in, since the boundary sends a pass only where `away` is given.
- **Signing in is `CloudflareEntry`** (no Android types, so it is tested on the computer), around `PrinterCloudflareSignIn`. The
  page opens in the browser (`ACTION_VIEW`), the answer comes back to the one `singleTask` activity on
  `${applicationId}://signed-in` (`signInAnswer`, which leaves out what comes from the recents list) and reaches the errand only
  while it waits, once. The errand is in the desk and outlives turning the phone; its id goes into saved state, so a process
  killed behind the browser says to sign in again instead of waiting. The sheet is below the header like every other.
- **Every request carries `headers_for_url`** of the very address asked: `Pictures.open` (pictures, logs, films, toolpaths) and
  `requestTo` (uploads and downloads). Neither follows a redirect, so the pass reaches no other host. Cameras and the socket are
  the boundary's.
- **The default network is watched only while a line is connected** (`NetworkNews`), and `network_changed` is called from the
  thread of the presses. It needs `ACCESS_NETWORK_STATE`.
- **Plain `http` and `ws` are allowed**, because a printer at home has no certificate, and Android can make no exception for addresses unknown beforehand.
- **`ACCESS_LOCAL_NETWORK` is asked for once there is a printer**: from Android 17 on nothing at home is reached without it. Refused, a line says so and how to allow it.
- **The viewer is a page behind "More"**, and "View toolpaths" on a file's sheet, the print card on the dashboard, or a print's sheet in the history opens it there and loads at once. The page asks
  `view_file` for the file already named, so what is open stays open. A file is fetched in pieces through `Pictures.open`, the one
  place that trusts an owner's authority, by `ToolpathReel` on a thread of its own, each piece handed to `ViewerLoad.read`.
  Asking for another file, stopping and leaving the page call the load off, going to the background and a broken stream say it
  was cut, and a redirect or another status is `was_refused`. A turn of the phone interrupts nothing.
- **The picture is asked for again on a new size, density, theme or connection** (`Line.connections`) and closed when the page goes,
  through the thread of presses so that the two keep their order. It is copied into a `Bitmap` off the main thread, the newest one
  only. Fingers on it are consumed, so the page around it does not scroll, and a cancelled touch lets every one of them go.
- **A video of the time-lapse is fetched by the app's own reader into `cache/films`, then played by `MediaPlayer` on a `TextureView`** in a sheet
  below the header. `MediaPlayer` cannot be told to trust an owner's authority, so it is never given the printer's address. A video is bounded
  (`LARGEST_FILM`), deleted when it is closed or left, and what a killed app left is swept at the next start. The sheet stays while the list
  is read again after a reconnect, so a paused video stays paused.

# The iOS app

`ios/build.sh` builds everything from a clean checkout on Linux and ends in `dist/tiller.ipa`, unsigned. `ios/build.sh test` runs the tests here.
`cargo xtask check` knows nothing of either, so it passes on a computer without Swift; CI runs the tests (`packaging.md`).
On a Mac `build.sh` takes the SDK and the tools from Xcode, for the release; `packaging.md`, "CI".

- **It was seen on one iPhone against `tiller-sim`**, on iOS 27, upright and once on its side. There is no simulator on Linux: elsewhere the views are compiled and
  nothing more, what lies under them is tested.
- **Two packages, for that reason.** `ios/Core` (`TillerPhone`) holds everything without a view: threads, the connection, presses, the store, pictures. It builds on Linux
  and its tests drive a real `tillerd` with `tiller-sim`. `ios` is SwiftUI over it. What can be tested goes into Core.
- **The library is linked statically**, with the `mobile` profile. `build.sh` writes it, the bindings and `xtool.yml`; none of it is in git. A file with the library's
  checksum is compiled beside it, since SwiftPM does not link anew when only the library changed.
- **From iOS 17 on**: `@Observable`, so a view is drawn again only for what it reads, needs it, and few phones that still get updates are older.
- **`SwiftUICore` is never linked by name.** iOS has it from 18 on, and `lld` would ask for it although Apple's linker would not, so the app would not start on 17.
  `Package.swift` turns that off and `build.sh` refuses such an app, and one with an `isolated deinit`, which iOS has from 18.4 on. It also refuses one that holds a path of the computer it was built on.
- **The SDK is named to the linker** (`TILLER_IOS_SDK`), or the app would say it was built for iOS 17 and get the behaviour kept for old apps.
- **Swift 6 mode, and a warning is an error** in both packages. `@unchecked Sendable` stands only at `Guarded` and `Hand`, whose lock carries it.
- **No comments here either**, but for the first line of each `Package.swift`: `swift-tools-version` is read by SwiftPM and it builds nothing without it.
- **No package of others.** Symbols are SF Symbols, which grow with the text, in place of our own icons, which would need Apple's asset compiler.
- **The parts of a running print are a `DisclosureGroup`**, so that VoiceOver says in the system's words whether it is open.
  When to move its focus to the summary is `PartsInUse`, in Core: after a press here, also one whose focus the question took away,
  or when the button that had the focus goes.
- **The stop is in the header, above everything.** A system `sheet`, `alert`, `confirmationDialog`, `fullScreenCover` or `Menu` lies over the whole window and takes the
  first press, so none is used: `sheetBelowTheHeader` hands a sheet up as a preference and `withSheetsOverIt` draws it below. For the same reason a certificate
  authority is pasted, not picked from Files. Where the keyboard leaves next to nothing, the header shrinks to the stop alone in the same corner.
- **The bar of pages is the system's `TabView`** (`Tabs`), so from iOS 26 on it is Liquid Glass that the page runs under, and the older bar before. It lies below the header, and a sheet of
  ours over it: a preference of a page in a tab does come out of the `TabView`. Only the open tab has a page, or a hidden one would hand up its sheets.
  The bar goes while the keyboard is there, on All printers and at the login. Where the room is at least 600 points both ways, an iPad's, the system would
  put it at the top, so there it is hidden and `Navigation` stands beside the page.
- **How it looks is `look.md`'s** (`Look/Type.swift`, `Look/Shape.swift`): cards without an outline or a line under their title, buttons as pills, lists without lines between rows. Inter for words and
  numbers, with figures of one width (`monospacedDigit`), and `Font.code` only for what is code.
- **Downloads and uploads are `Transfers` in Core, held by the `Line`**, over `PrinterTransfers`. The address (`url_to_carry`), `pack` and the
  fetch run on GCD, never on the main thread or the hand of the stop or of presses; the rest of the boundary is quick. A file
  is fetched like a picture, own authority trusted and redirects refused, with a minute of patience for each piece, and
  progress is told every 200 ms as on Android.
- **A download goes into the app's Documents**, which the Files app shows as "On My iPhone > tiller" (`UIFileSharingEnabled` and
  `LSSupportsOpeningDocumentsInPlace`), since a picker or a share sheet would lie over the stop. Only downloads and copies of
  files opened with tiller are written there:
  `printers.json` is in Application Support, secrets in the Keychain. What is half written is in `unfinished` beside
  `printers.json`, moved into Documents when whole, removed when it fails or is called off, and emptied when the app starts.
  A name from a printer is made one safe part of a path (`DownloadFolder.safeName`), and a taken one gets a number. Nothing is
  overwritten; the row says the name it was saved as.
- **The connection closing in the background, and leaving a printer, end a download in words.** Leaving, changing or removing the
  open printer asks `stopping()` first, in a sheet below the header. They end uploads too, those waiting among them.
  tillerd keeps nothing of half an upload, so none is told as left behind.
- **An upload is chosen from that folder in a sheet of our own** (`DownloadFolder.listed`: newest first, folders below
  included, hidden files and every link left out), and nothing is sent without Upload there. The sheet reads the folder each
  time it opens and when the app comes to the front. `go_on` is asked when `Standing`, `Files` or `Print` is told, and a
  taken name is asked about in a sheet over any page.
- **"Open in tiller" takes a copy** (`Desk.takeIn`): in the security scope and coordinated, into Documents under a free safe
  name, the file in `Documents/Inbox` removed after it; one already in Documents is only chosen. It sends nothing and opens
  the Files page with the sheet. `Info.plist` claims G-code by an imported type with rank Default and any data with rank
  Alternate, so tiller is offered for every file and the default for none but G-code. `.gcode.gz` is not claimed: tillerd
  does not unpack it.
- **The body of an upload is a form written into `unfinished`** and sent with `uploadTask(fromFile:)`, so it is never in
  memory, its length is sent and redirects are refused. It takes the file's size again on disk, and is refused without that
  room. A streamed body is not used: the two Foundations differ in what they can stream, and Linux's sends it chunked.
  Linux's crashes (a `try!` around `curl_easy_pause`) when a transfer ends while it waits for a piece of the file, so a test
  server that refuses or hangs up reads well into the body first.
- **"More" and the login are Android's**: who is signed in and Sign out, with its question, are on that page, and the login stands in
  the place of the pages.
- **The bar holds `Page::MOST_USED`, and "More" is a page that lists the others** (`PageHere.isInTheBar`). Which is open and where back leads is `PlaceHere`, in
  Core: to More, or to the page it was opened from, as the viewer from a file. Pressing More inside one of them goes to the list. `WayBack` is on the page, not in the header.
- **Manual Z probing (`ByHandPanel`, `ByHandBar`)** stands as the first card on the bed mesh page and as a bar above the page,
  below the header, on every other page except Bed mesh, Printers and the login (`PageHere.showsByHandBar`); pressing the bar
  opens the bed mesh page while the stop stays above all. Step and halfway buttons wrap in `Flow`, keep stable `ForEach` ids
  (`\.button.label`) so VoiceOver focus stays put while heights change, and carry `spoken` as their accessibility label.
- **`Hands` and `Line` share the work out as on Android**: a thread for the stop, one for presses, one for connecting. `Hand` is a thread of its own and no task, since
  the boundary blocks and Swift's pool must not. `disconnect` waits until a pressed stop was handed over.
- **The last reference to a connection is let go by `LetGoOn`** on the connecting thread, since that ends its threads and waits for them.
- **In the background the app asks for the time to close the connection**, no more. No background mode is declared.
- **What was typed or chosen is in `@SceneStorage`**, by a key with the printer's identifier where it is of one printer. A value kept there as text is written in one order (`TypedFields`),
  since Swift compares it by that text. The custom `Layout`s place the same children differently, so a field keeps its focus when the phone is turned.
- **`printers.json` is Android's store again**: a version, a step for each older one, written in one piece, never over a file that cannot be read or is newer. It is left out of backups.
  Nothing secret is in it: `credential_to_be_kept` alone is kept, in the Keychain, with `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`.
  The tests use a store in memory, since there is no Keychain on Linux.
- **`NSAllowsArbitraryLoads` is on because a printer may have any name, `http://voron.lan` too, and `NSAllowsLocalNetworking` covers only `.local`, names without a dot and IP addresses.**
  It is for pictures and videos alone; the socket is Rust's and iOS does not look at it.
- **A video of the time-lapse plays in an `AVPlayerLayer` of ours in a sheet below the header**, with our own buttons. `AVPlayerViewController`
  and SwiftUI's `VideoPlayer` offer full screen, which covers the stop, and picture in picture. `AVPlayer` is not told to trust a printer's
  own certificate authority, so for such a printer the app says so and offers the browser. At a protected printer the video is
  fetched whole by `PictureSource.keep`, with one token, and played from the file, which is deleted when it is left: `AVPlayer`
  asks for a video in pieces, and a one-shot token is good once.
- **iOS does not say whether the local network was refused**, so the banner of a missing connection always names the setting and opens Settings.
- **The settings are one page behind "More" that lists its sections**, each a screen under the header with its own way back: themes, checks and
  tests, notices, presets, units, prices, spools, users and the API key, and arranging the dashboard. Prices are here because this
  app has no statistics, and spools show the dashboard's card. No theme file is imported or exported, since a picker of files lies
  over the stop.
- **A form of the boundary lives as long as its screen** (`FormScreen`). What is typed is in `@SceneStorage` and typed into the new
  form again, and a secret never goes there (`TypedFields.keep`): a password, a token or a receiver's address is held by the form
  alone. The page is told of an answer by the areas of the boundary, so no form is polled.
- **The API key and a receiver's code are shown only after a press** and are let go when the screen goes away or the app is no
  longer in front. Both are read from the boundary as they are drawn and kept nowhere else. A copy stays on this phone's pasteboard
  for two minutes.
- **Arranging the dashboard is buttons alone**, without dragging, so that VoiceOver can do all of it.
- **The list of themes of this device is `PrinterLook.themes`**, also under the third choice on the printers page, picked with `pick`.
- **The viewer is `Viewing` in Core, held by the `Line`**, with a thread of its own for every call of the boundary that concerns it,
  so neither presses nor the main thread wait for a decode, a copy of the picture or the painter. A file is fetched by the same
  reader as pictures, own authority trusted and redirects refused, without their limit of size, and each piece goes straight
  to `ViewerLoad.read`. Its address is made by `PictureSource.address(of:)`, as theirs are. Leaving the page, naming another
  file and closing the line call the load off and end the fetch.
- **The picture is asked at the view's size in pixels**, held within the boundary's limits (`PictureWish`), again when the size or
  theme changes and after a connect, and closed when the page goes or the app is in the background. Pixels become a `CGImage`
  off the main thread. A newer picture while one is copied is copied after it, so they never queue up.
- **Fingers are a `UIView` of ours** that reads touches, a number kept for each. The picture is in no scroll view, so the page
  never moves under them, and the controls beside it scroll. Turning, moving and coming closer are also buttons.
- **The identifier is `TILLER_BUNDLE_ID`**, `tiller.phone` without it. `xtool install` puts a prefix of the account before it, so nobody has to change it.
- **The tests end their programs with `KILL`**, through a shell that reads a pipe: what Foundation starts on Linux has `TERM` blocked, and a pipe closes also when the tests crash.
  The shell keeps each `$!`: in dash, Ubuntu's `/bin/sh`, `$(jobs -p)` is empty, the programs stay and the tests never end.
  A person says yes again when a question changed since, and so do the tests: a check that comes in between changes the one before a print.
- **A camera is `Watching` in Core, one for each tile**, told a `CameraSight`: in sight, the app not in the background, the camera on and
  the largest side in pixels. Only with all four is there a `PrinterCameraWatch`; a new side calls `start` again on it. Inactive (the
  control centre pulled down, the app switcher) counts as in front, since the picture is still on the screen and the link stays up
  until the background. The watch is made, read, stopped and let go on a thread of the tile's own (`CameraRig`); `newer()` only asks
  that thread for a read, so at most one waits. The picture is built there by a maker handed in: ImageIO and `CGImage` in the app
  (`CameraDecoding`), the tests' own on Linux. `CameraBits` refuses bytes that do not fit their measures first. Stills are fetched
  only while the watch says `takes_stills`. The view turns and mirrors by the image's orientation.
- **In sight is the tile's frame against the visible part of its scroll view** (`bounds(of: .scrollView)`), with `onAppear` and
  `onDisappear` for a page left or a lazy row let go. `onScrollVisibilityChange` is iOS 18's. A sheet of ours lies over a tile that
  still shows behind it, so the camera goes on.
