---
paths:
  - "crates/tiller-client/**"
  - "crates/tiller-link/**"
  - "crates/tiller-web/**"
  - "crates/tiller-desktop/**"
  - "crates/tiller-mobile/**"
  - "android/**"
  - "ios/**"
---

# The apps

The website, the desktop app and the two phone apps are one product drawn four times. Someone in a phone
browser has every control someone in the native app has.

- **State, words and numbers live in `tiller-client`**: what is shown, how a temperature or a duration
  reads, which actions are offered and why one is not, what a press sends. If two apps would hold the
  same `match`, it belongs there.
- **`Page::ALL` is the list of pages** for all. `Page::is_offered` leaves the lights out of a navigation where there is no strip (`lights.md`). A page added to one is added to the others, or an entry
  in the roadmap says which is missing.
- **A view never builds G-code or JSON.** It asks `tiller-client` for the action.
- **Every state is drawn**: not connected, Klipper starting, shut down with its reason, in error, ready,
  printing, paused. A page with nothing to show says what would put something there.
- **Numbers do not jump.** Tabular figures, fixed decimals, room kept for the longest value.
- **A slider sends on release**, and what the printer reports wins once it answers. `Hold` decides which of the two is
  shown: a view tells it the answer and calls `settle` again after the time it returns.
- **`Dial` is a number that can be set**: its value, `Scale` and unit, from the heater, fan or pin itself. `Step` is the
  row of buttons for a jog, an extrusion or the Z offset, each with its action.
- **`Strides` is the same steps as a choice of size with a way back and a way forth**, which is what the dashboard draws: eight
  buttons an axis are too many for a phone. X and Y share one choice. `ShownAxis` is an axis as it is shown, `Tuning` the
  speed and the flow, `Readiness` the line that says why nothing moves or extrudes, or that it would.
- **`ChosenStride` is a size picked or typed**, in every app. It is held to `Strides::scale`: the travel of the axis, `max_extrude_only_distance`,
  1 mm for the Z offset. What does not fit stays shown with its reason and refuses the buttons until it is corrected, forgotten with Escape
  or a ready size is picked, also after the field was left: else a press would move by a size nobody sees. Typing itself moves nothing.
- **Speed and flow are kept to a tenth of a percent.** `Scale::show` leaves the fraction out of a scale stepped in wholes where there is none.
- **A press that adds up is taken while the one before is unanswered** (`Action::adds_up`: a jog, an extrusion, a step of the
  Z offset). Any other button waits for its answer.
- **`JobCard` is a print as the dashboard shows it**, running or ended, with the one `Deed` that comes next. `Thermal` is a row
  of the temperatures, `ShownTemperature` what changes in it, so that the rows stand still while a reading moves. `Blank`
  words a card with nothing in it.
- **`JobCard::afterwards` is what a macro asked for after the print**, with the press that calls it off: the
  computer, or the devices by name. The session asks for it when it goes live and hears of each change (`Topic::Power`), only where the component `tiller` is.
- **`PartList` is the parts of a running print that can be left out**: `None` without a print that can be ended or without labels in
  the file. Its rows keep Klipper's order and names, say in words which is printed and which is left out, and carry the action.
  Every app keeps it closed behind its summary in the print card, and moves the focus to the summary when the button that had it,
  or was pressed there, goes with its part. A part somebody else left out moves no focus from elsewhere.
- **`Order::SaveConfig` is `tiller.printer.save_config`, or its script where the component `tiller` is missing.** There Klipper going
  away to restart is the answer, not a failure. `Printer::z_reference` says from Klipper's settings whether the Z offset belongs
  to the probe or the endstop, as Klipper decides it; where neither is certain, keeping it is not offered.
- **`Output` is a fan or a pin as a row**, and its `Knob` says what draws it: a slider, a switch, or only what is read, for what
  Klipper drives by itself. `ShownOutput` is what changes in it. A card with nothing in it is left out here, since most
  printers lack one kind or another.
- **A `FilamentSensor` is a row of the temperatures card**, below every reading, in the website and the desktop app. Its name, its
  words ("Filament", "No filament", "Off"), its tone and `turned`, the press that switches it, are `tiller-client`'s. One that is off
  claims nothing of what it finds. Switching is offered during a print and asks nothing, as in Mainsail, since a sensor that misfires has
  to be silenced then; it is refused while Klipper is not ready. The script names the last word of the object, as Klipper does.
- **`Lamp` is a light as it is set, the whole chain or one LED**, and `ShownLight` what it shines with. Dimming keeps the
  hue. `Tint` is the ready colours, offered only where red, green and blue are all there.
- **`MacroList` leaves out the hidden macros, folds and searches**, `MacroForm` holds what is typed for one: an empty
  parameter is not sent, its default is the field's example, and what G-code cannot carry is told at the field. "Run" always runs
  at a press; a button beside it opens the parameters. On a dashboard `run_as_seen` sends what was typed only while the fields are open.
- **`Chart` works out the curves**: strokes, marks and the places of the names in the pixels it is given, and `in_words`. An app
  only draws them. `ChartMoment` reads all lines at one moment, for a pointer and the arrow keys alike.
- **The first six thermals have a line**, in the order of the rows, since a theme has six colours for them.
- **A reason all of a card shares stands in it once**, at its top: `shared_reason` picks it from the controls' refusals, `None`
  for a card of one control, which keeps its line. `Output`, `Lamp` and `Tuning` have the `shared_refusal` of their card, and
  the readiness line that says the same is left out. A slider draws no line for it and still tells a screen reader.
- **`Choice` is the one row of choices**, a radio group whose arrows go round. Segmented, it is as wide as its names and
  names itself to screen readers only.
- **A target is sent only by Enter or its button.** `TypedTarget` keeps what is typed apart from what is reported, and
  what Klipper reports never overwrites a field somebody is typing in.
- **Pictures of a print are limited** by `LARGEST_PICTURE` in bytes and `LONGEST_SIDE` in pixels, before they are fetched and
  again when decoded. Until one is there, or where none comes, an icon keeps its room.
- **A picture behind a login brings a one-shot token**, since an `<img>` sends no header and `Authorization` in `Fetch` is
  Cloudflare's. `Session::needs_a_token` says when, which is while it holds a credential: a session without one was let in on
  trust, and its addresses stay as they are, for the browser's cache. `with_token` puts it on the path. It is asked for right
  before each request and never used twice, so an app shows no address again whose token is spent. The assistant's files go
  the same way.
- **`Icon` is the list of icons**, one for each file of `assets/icons`, with its drawing and the page it stands for. A new
  one is a file and a line in `icon.rs`.
- **`Trouble` words the banner** (`Trouble::over` the line and the session), `Page::will_hold` an empty page, and `Notices` is the pile of toasts: three at once, equal
  ones counted as one, none leaving by itself, since a refusal nobody saw is worse than one too many.
- **Notices are a card of the Settings page**, there only where the component `tiller` is. `ShownReceivers` is the card,
  `ReceiverRow` a receiver as listed, `ReceiverForm` what is typed, with which field belongs to which service, and
  `ReceiverCode` what a phone subscribes with, its QR codes drawn by each app from `QrCode`. A code is kept only when the
  answer was asked for by a press on a card still there, and `forget_the_code` lets it go; every way of closing its dialog
  calls it, and neither it nor a token is printed by `Debug` or kept anywhere. `tillerd` tells of no change to the
  receivers, so the list is read on opening the card and after a change of our own. Only removing asks.
- **`ShownJob` is what a tile of All printers, or a phone app, says of a print in a line.** While it is under way a time left nobody knows is a dash, which keeps
  its room; once the printer is out of reach or in trouble nothing is said of it.
- **The desktop app and the website keep the print at the foot of every other page** while it can be ended (`JobCard::can_end`): picture, name,
  state, the next deed and cancelling, time left and share. It leads to the dashboard, and their headers say nothing of the print.
- **Shift+Esc stops the printer in every app with a keyboard**, `STOP_KEY` in words: from any field, over any dialog, which
  stays open.
- Keyboard reach and visible focus on everything; no meaning by colour alone.
- **`Switcher` is Ctrl+K** (`SWITCH_KEY`, ⌘K too): what is typed, the rows, the one reached and what a row leads to, a typed
  `Destination`. **It goes places and does nothing else**: no row holds an `Action` or sends a printer anything, so a line typed
  in haste with Enter behind it never moves a machine. Opening it only reads (`ask_for_what_it_lists`: the G-code files, once, and
  our cameras). The website and the desktop app have it, with a button in the header.
- **Without anything typed it lists the pages offered and then the printers**, never the place one is on. Typed, it finds pages,
  Set up Klipper, printers, our cameras and G-code files, case and accents apart, words in any order: whole name, start of the
  name, start of a word, inside a word, initials; then pages in their order, files newest first. Rows stand under their group, the
  groups in the order of their best row, 50 at most. Only the best file has a second row for its toolpaths. Pages answer to a few
  other words (`also_called`).

# Several printers

- **The overview keeps the current printer open.** Its tile reads the same session as the header. Each other tile has
  a separate connection for as long as it is shown, which the desktop app shares with its tray. Opening another printer leaves the overview.
- **`OverviewRow` in `tiller-client` gives each tile its words and figures** from the same summary, `ShownJob` and `ShownTemperature` as the
  printer's own page. A printer out of reach loses its readings and job and says since when, from the last report
  or the start of the watch if it never answered.
- **`SessionOptions::overview_only`** subscribes to the fields for state, progress, time left, temperatures and filament sensors.
  Identity and signing in still apply. No files, console, history, cameras or timer for recording temperatures.
- **It can be widened and narrowed while connected**: `Session::read_everything` and `read_the_overview_only` subscribe anew on the same
  socket and leave what is under way alone. `has_read_everything` says that what a page needs has come, also where Klipper is not
  running, and `Topic::Extent` tells the moment.
- **A question names the printer when there is more than one.** Changing printers dismisses it. A press and
  its answer stay with the connection that took it, even when the owner has opened another in the meantime.

# The history

- **It is read only once a page wants it.** `Session::read_prints` takes a `Reach`, a count or a moment to go back to, and
  the session asks for one page of `server.history.list` after another until it is there. Reaches add up. Each page begins
  with the last print known, which shows whether something was put in or taken out between two pages; if so it starts over.
- **`notify_history_changed` keeps it right.** A new connection reads everything anew behind what is shown. Neither
  Moonraker nor `tillerd` announces an entry that another client deleted, so it stays until the next reading.
- **`read_prints(reach)` stops at a run of older prints**, not at the first: the list is in the order of the entries, and a
  clock that was set puts a print out of place.
- **Every figure of a span comes from the entries**, those of all time from `server.history.totals`, which still counts
  prints whose entry was deleted. `Statistics` says so in its notes, and shows the glance at the last 30 days only once
  they are all read.
- **A print belongs to the local day it began**, also one over midnight, and only one that ended is counted. `Day` works on the calendar, so a day
  of 23 or 25 hours is one day; the offset from UTC is handed in as a function of the moment.
- **A weight is the slicer's, scaled by what was used**, else worked out from length, diameter and density and marked with
  "≈", else unknown and said so. It is never guessed. A cancelled print counts what it used.
- **`BarSeries` places the bars, levels and names** in the pixels it is given, and finds the column under the pointer or
  the next by key. `InSight` works out which rows of a long list to draw and how far to scroll to show one.
- **Printing again is `Action::Start`**, offered only while the file is there and is the one that was printed.
  `Action::DeletePrint` needs the server only, so it is offered while Klipper is away.

# The bed mesh

- **`BedShape` is the bed as every view of it reads it**, made only of points that were probed. What Klipper interpolates (`mesh_matrix`)
  is not drawn as if it had been measured. On a round bed Klipper makes up the corners; they are left out everywhere.
- **Low and high are told from the median of the points, the "Middle height"**, not from Klipper's zero, which is wherever the bed
  was homed: a bed that is flat but 0.3 mm off would be all one colour. Every height has its side in words, "0.21 mm low".
- **`Flatness` says how good it is**, by the range that is shown: good up to 0.20 mm, fair up to 0.40, poor beyond. The rule
  stands on the page, since nobody can look it up. "Once levelled" is the range that stays without the slope.
- **`HeightScale` never spans less than 0.2 mm each way**, so a flat bed stays pale and does not look like a mountain range. Its
  17 shades are `tiller_theme::HEIGHTS`, which a test in each app compares.
- **`BedShape::surface` and `FlatMap::draw` place everything** in the pixels they are given, the surface from the back to the front, with
  the side names, the two extremes and the point under the pointer. `Turn` and `Nudge` turn it, for a drag and the arrow keys alike. Patches overlap
  by a hair, or the ground would shine through between them. Extremes are placed first so a height is never dropped; side names move outward clear of the bed's hull and extremes, or are left out where no room remains.
- **`MeshDeed` is all that can be done**, behind `Action::Mesh`. Measuring, loading, removing and unloading are refused during a
  print, saving is not, since it moves nothing and changes no height. Measuring homes first where an axis is not homed, and the
  question says so, with the number of points (or that the probe scans without touching the bed) and whether the bed is warm.
- **`Probe` in `mesh/probe.rs` says what a printer's probe can do**, read from `configfile.settings`: `[cartographer]`, `[scanner]`
  (with `bed_mesh.mesh_radius` telling a round bed, which `[scanner]` leaves to Klipper's point-by-point probing),
  `[probe_eddy_current]`, an ordinary probe, or none. It owns which `ProbeWay`s are offered (`ways`), which is the usual one (`usual`),
  the `METHOD` parameter each sends (`method`), and what it does to the bed (`BedContact`: `Manual`, `Points`, or `Scan`). Cartographer
  of either generation offers `Scan` alone, sent as a bare `BED_MESH_CALIBRATE` with no `METHOD`, so no choice is shown. Adding the
  next probe (such as Beacon) is one variant in `Probe`, its section check in `Probe::of`, and its arms in `ways`, `method` and `contact`.
- **`BED_MESH_CALIBRATE PROFILE=` saves by itself**, and `default` can be saved no other way: `SAVE=default` is refused by Klipper. There
  is no renaming; it is saving under another name and removing the old one.
- **A profile is kept for good only by saving the configuration.** `MeshProfiles::unsaved` names what a restart would forget or bring
  back, from `save_config_pending_items`, with `Action::SaveConfig` beside it.
- **Progress is counted from the probe's lines on the console** (`Topic::Mesh`), since Klipper reports none. `Measurement` is the one
  pressed in this app, told from its first moment until its call is answered; for a probe that scans by default it begins as a scan,
  since neither Cartographer plugin prints per-point lines during a scan. `Elsewhere` is any other: from a macro, a print, the
  console or another app. `Contact::told_in` accepts both Klipper's two-coordinate lines and `[scanner]`'s three-coordinate `probe at x,y,z is z=`,
  ignoring `SKIPPED` lines. `Elsewhere` also recognises `// Mesh calibration complete` and `TILLER_MESH` on a scanning probe.
- **`Elsewhere` speaks only of what is certainly a mesh.** Whatever else probes ends with a `//` line of its own, so the places
  since the last such line are one command's. They are a mesh's if they follow `BedMeshSettings::path`, two at least, or if Klipper or `TILLER_MESH`
  said that an area of its own is probed, or if they go along a row of three or more, up, and back. Never if they are the points of
  `[z_tilt]`, `[quad_gantry_level]`, `[bed_tilt]` or `[screws_tilt_adjust]`, and never while a mesh is loaded, which Klipper unloads first.
- **There is a total only while the places lie on the configured path**, which is laid out to the last point as Klipper does, faulty regions
  and a zero outside the mesh included. Otherwise it is "4 points" and no bar. A fast scan tells no points and is said to be one.
- **It ends** with the mesh, which is up to a quarter of a second behind Klipper's word that it is complete, an error, Klipper stopping or restarting, the link, or a minute without a
  point (ten for a scan). After a reconnect, and in an app opened in its middle, the points missed are read from the server's store of
  the console. Where the beginning is not there either, only the configured path is recognised, never a count that began too late.
- **`MeshBlank` words the page without a mesh**: which of none measured, none loaded, no `[bed_mesh]` or no printer it is.
- **`ByHand` is Klipper's `manual_probe` as every app draws it**, with `ByHandDeed` behind `Action::ByHand`: steps (`1`, `0.1`, `0.05`, `0.01` mm each way), bisection (`-`/`+`/`--`/`++`), `ACCEPT` and `ABORT`. Steps and bisection add up (`Action::adds_up`), so two quick presses go in order without moving focus or jumping what is offered; nothing asks a question (`safety.md`). While active it stands as a card at the top of the bed mesh page and as a bar leading there on every other page. Measuring a mesh without a probe from the page counts points as they are accepted; Klipper says `is_active: false` while the head goes to the next one, so after our own `ACCEPT` the card stays and says so (`ManualMesh::is_between_points`). A probe begun elsewhere guesses nothing.
- **`CartographerCalibration` is calibrating `[cartographer]` as every app draws it**, with `CartographerDeed` behind `Action::Cartographer`, returned as `None` for every other probe including the older `[scanner]` whose commands differ. Three steps in order: scan by hand (`CARTOGRAPHER_SCAN_CALIBRATE METHOD=manual`, homing `G28 X Y` alone and never Z), touch (`CARTOGRAPHER_TOUCH_CALIBRATE`, also homing `G28 X Y` when needed, refusing a nozzle actual over `unsafe_max_touch_temperature + 2` or target over `unsafe_max_touch_temperature`, 150 °C by default, never lowering a target by ourselves), and optionally scan by touch (`CARTOGRAPHER_SCAN_CALIBRATE METHOD=touch`, requiring a loaded touch model, homing X/Y and `CARTOGRAPHER_TOUCH_HOME` for Z if unhomed, and checking the same nozzle limit). Every calibration step and model removal asks a question naming what moves, the temperature limit where the nozzle touches, and that only `default` is loaded on Klipper startup when another name is used; loading a model asks nothing; nothing but `Action::SaveConfig` sends `SAVE_CONFIG`. `CartographerTrack` never claims success from an `"ok"` reply alone (since manual scan answers at once before paper probing, and touch answers `"ok"` even when it finds no threshold and prints `"Failed to find reliable threshold in range …"` with the next `START`/`MAX` for retry), strips the plugin's `<a class="command">` links from console lines, reports failures in the plugin's words, aborts, link drops, Klipper restarts, and calibrations begun elsewhere where console lines make them certain, and notifies `Topic::Mesh` on every change. `CartographerCalibration::unsaved` lists pending `cartographer scan_model` and `cartographer touch_model` items from `save_config_pending_items` beside `Action::SaveConfig`.

# The files

- **`Files` in the session is a tree of folders, each read once it is wanted.** `Session::read_files` names the open folder
  and how deep to look (`Depth::Below` for a search, up to a thousand folders), `look_into_folder` one more, for a drop or for how much a folder
  holds. One reading at a time, the open folder first.
- **`notify_filelist_changed` is followed in the tree** (`Files::follow`). It carries no details of a G-code, so those of a
  new file are asked for one by one, of more than a dozen by reading their folder anew. A reading that a change overtook
  is done again. After a reconnect all is stale, shown as it was until it is read.
- **`FilePath` is a path with its root in front**, already checked: no `..`, no empty part. It alone turns into what the server serves
  and into the `/files/...` of an address.
- **`FileLayout` is the choice of columns, the order and the hidden files**, kept by each app for itself. What has no value comes
  last whichever way is sorted, folders first, names as a person reads them (`natural.rs`).
- **`FileDeed` is what the menus and buttons offer** for one or for several, each with its `Reason`. `FileWork` is what `Action::Files`
  does: several are sent eight at a time, one refused holds up no other, and what was not sent dies with the link. Nothing
  above or at the file being printed is moved or deleted.
- **`DropWords` says what letting go would do**, before it happens: to which folder, how many to the queue, which place in it, or in the words of the
  `Reason` why not. `Arrivals` is what another program holds over the window. A folder that has not been read is offered, and refused later if it must be.
- **A name that is taken is asked about**: an upload or a move onto a file that is there gets a `Question`. `Uploads`
  puts it for every file apart from sending, so one that waits for its answer holds up no other, and looks at the folder
  again right before its turn. A `.ufp` is compared by the name its G-code gets.
- **An app moves the bytes, `Uploads` and `Download` say what is shown of it.** Uploads go one after another and are never tried
  again by themselves.
- **Several chosen items, or one folder, download as one streamed archive** (`FileDeed::download_way`, `DownloadWay::Pack`, `tiller.files.pack`)
  in the website, the desktop app and the Android app, while one file keeps its plain download; iOS has no transfers yet and leaves
  `Download` out of selections and folders (`tiller-mobile`). It asks nothing of the printer, is allowed during a print and leaves the selection
  as it was. The desktop and Android apps ask where to save first, suggesting `ArchiveWords::suggested_name`, and call `tiller.files.pack` only once a place
  is chosen so the one-minute address is used at once. A stock Moonraker refuses it (`Reason::CannotPack`), and an older `tillerd` that lacks
  the call is told to be updated (`ArchiveWords::problem`). The returned address needs no one-shot token, is used at once, and goes into no log,
  error text or `Debug`. `Download::of_unknown_size` shows what has arrived without a share.
- **A file's own page lists all that the check of it found** (`gcode-check.md`, "On the page of a file").
- **"Last printed" is known from the metadata, its outcome only from the history**, so an app that shows the column reads the last
  100 prints too.

# The queue

- **`PrintQueue` in the session is what the server says is lined up**, read once a page wants it (`Session::read_queue`), kept right by
  `notify_job_queue_changed`, and read again after a reconnect, after a refusal and when the window or tab comes back. A stock
  Moonraker says nothing of a jump, so there it is read after each work. A reading overtaken by an announcement is done again.
- **A row is a run of the same file**, shown as ×N, and that is a way of showing only: the server keeps single jobs. The first job
  stands alone once it is handed to Klipper (`loading`, `starting`), and nothing moves it or goes before it.
- **`QueueWork` is what `Action::Queue` does**, made with the queue as it was seen: the ids in their order go along. One made for
  a queue that has changed since is refused, by the session or by the server, and the queue is read again. It is
  never worked out anew for the queue that is there now, since nobody saw that one.
- **Any order needs `tiller.queue.order`** (server.md). A stock Moonraker has only the jump to the front, so there a move goes to the
  front, one more goes to the end, and all else is refused in words. Taking jobs out and adding them again would make
  another order too, but loses them if the link drops in between, and gives them new ids.
- **`QueueDeed` is what menus, keys and buttons offer**, `QueueWork::into_gap` what a drop does, and `place_making_way` where each
  row stands while one is dragged. `QueueEcho` says what came of it to a screen reader, once the queue shows it.
- **Starting the queue asks what `Action::Start` of its first file would ask**, all of it, and adds what follows. So whatever is learnt
  about starting a file holds here too. Whether the queue goes on by itself comes from `automatic_transition` in `server.config`.
- **Why it waits is read from the console** (`// Job queue paused: ...`), the only place it is told. A stock Moonraker says nothing.
- **How long a job takes is the slicer's word**, summed up: "at least" where a file tells none, and no moment of ending from that
  file on. A moment is rounded up to five minutes, with "≈". What clearing the bed takes is not in it.
- **Who queued a job comes from `tiller.queue.people`** (server.md), asked where the server has the component `tiller` and
  only when the queue shows an id not asked about yet. A row says "by ann", or "2 by ann, 1 by bob" for a run of several
  people's, counting only those who are known; nobody known says nothing. A stock Moonraker is not asked.

# The machine

- **`Session::computer` holds what the server tells of its host**, and `read_computer` asks for it once the page is opened. Coming back to an
  app reads the warnings, the services and the power devices again; what is plugged in only by "Look again", a CAN bus and the
  endstops only by their own press.
- **Two topics**: `Topic::Machine` for what changes seldom, `Topic::Load` for each second of load, which no other view may follow. The load of the
  last minutes is always kept, but told only once the page was opened. Never put a figure that moves by itself under
  `Topic::Machine`.
- **`MachineDeed` is all the page can do**, each an `Action::Machine` with its question and refusal: `Load`, `ServiceRow`, `PowerRow`, `Endstops`,
  `Logs`, `DeviceGroup`, `CanRow`, `MachineNote` and `Section::about_the_computer` are what is drawn. A stock Moonraker lacks calls,
  and what it lacks is left out.
- **Refused during a print** is what the server refuses too: the computer, Klipper's own services, its log, the endstops, a CAN bus, a
  locked device. Restarting the server or another service is allowed. In a container the computer cannot be switched off.
- **Switching a device off is always asked about, on never.** The lists show it off or on as the server says, never as pressed.
- **A link that drops is the answer to a restart, a shutdown or a restart of the server**, not a failure. `Parting` then words the banner,
  for two minutes while still connected, and until the printer answers again once it is gone.
- **A warning marks the page in the navigation** (`MachineNote::mark`), in words for a screen reader. What is only past, as a voltage that was too
  low, is told on the page and not marked.
- The log files come from the file store (`logs`); no app shows the inside of one.

# Updates

`updates.md`, "In the apps".

# Setting up Klipper

- **No page of its own in `Page::ALL`**: it is opened from a card on the page of the machine, which is always there, and from a hint on
  the dashboard, which is there while something is lacking or out of date. A file that is optional is neither.
- **The hint is put aside for good at the printer** (`tiller_setup`/`put_aside` in the server's database), so for every app at once. It
  shows only once that was asked, or it would flash up for who sent it away.
- **`KlipperSetup` in the session is the last look and what is ticked** (`Session::read_setup`, `tick_a_step`). Every tick is a look of its own,
  since the server works the change out. It is read again after a file of `config` changed, after a restart, a reconnect and a refusal.
  An answer that changes nothing shown keeps the revision. A stock Moonraker is never asked, and offers nothing.
- **Nothing is sent that was not seen**: `Action::SetUp` carries the token of the change shown, and is refused while the lines on the
  page are not yet those of the ticks (`SetupReason`). `is_done: false` is a refusal, and the page says that nothing was changed
  above the new state. It asks a question only where a step `needs_a_yes`, since the lines themselves are the explanation.
- **The restart is `Action::RestartKlipper`**, with its question and refusals. Changing the files is allowed during a print, restarting is not.
- **`SetupBlank`, `SetupHead`, `SetupRow`, `SetupTick`, `ShownChange`, `KampRow` and `StartLines` are what is drawn.** A line says in words whether it
  is added, removed or stays (`ShownLine::in_words`), and shows it by a sign, never by colour alone.
- **What is copied for the start of a print is how it should read**, without signs and without the lines that go.
- `fixtures/setup.json` holds real answers of `tillerd`, shortened.
# The time-lapse

- **`Timelapse` in the session is read once a page wants it** (`Session::read_timelapse`), kept right by `notify_timelapse_event`, and
  read again when a print begins or ends, after a reconnect and when the window or tab comes back. `tiller.timelapse.status` is ours: beside
  the plugin `moonraker-timelapse` the page has `lastframeinfo` instead, and says nothing of missed pictures or their reason.
- **`TimelapseHead` is what is going on**, with the last picture or, before the first, what the camera sees. `TimelapseChoices` is what can
  be set: the switch, the few that matter, and folds. `SettingKnob` says what draws a `ShownSetting`; its bounds are `TimelapseSettings::numbers`.
- **One setting is sent at a time, only what changed.** What is turned meanwhile waits and goes together after the answer, and `Render`
  and `SavePictures` wait in the same turn (`session/turns.rs`) so a video or pack never overtakes the setting pressed just before it.
  Every waiting press is checked again against the server's settings right before it is sent, is shown as turned at once and springs back
  if refused; what was not answered when the link broke is dropped and never sent again.
- **What makes parking begin asks a question during a print**, since the next layer would park without anybody having seen it work. No other
  setting does.
- **`ToSetUp` says what Klipper lacks**: the macros, beside the plugin always, at `tillerd` only for parking by layer; or a print that tells no
  layers. `is_done_in_the_setup` is when both apps lead to the page that sets Klipper up.
- **`Films` are the videos and packed pictures of the root `timelapse`**, by the files' own tree, newest first, twelve at a time. A film is
  deleted with its preview, by `TimelapseDeed::Delete`.
- **A film's length is read out of the file** (`FilmProbe`), since no server tells it: a walk over the boxes of the MP4 in pieces of one KB, six at
  most, one film after another. An app only fetches `FilmProbe::next` and hands the bytes to `took`.
- **The end of a render is told on every page**, by `Changes::told`, news that nobody asked for: `Notices::tell_quietly` makes it a `status` and
  no `alert`. It comes from the event alone, so that a page opened later does not tell of an old one.

# The cameras

- **`Cameras` in the session is read once a page wants it** (`Session::read_cameras`), kept right by `notify_tiller_cameras_changed` and
  `notify_webcams_changed`. After a lost link the list stays, and how a camera stands is "Not known". Reading a list starts no camera.
- **`ShownCamera` is a camera as it is drawn**, ours and those of other streamers in the order of `server.webcams.list`: name, state, trouble,
  turn, the place of its snapshot and its `CameraFeed`, which says what to open or, in words with a link, why nothing is. An app only
  brings the `Onlooker`: the host it came by, whether over https, and what it can play. `plays_addresses` is for a browser, which loads what
  an address names by itself.
- **No credential goes to another host.** `CameraPlace` tells ours from elsewhere, takes `http` and `https` alone, and a relative
  address is ours only below a path of `[cameras.paths]`, else port 80 of the printer. A whole one with a camera token, below such a path at the
  host we are connected to, is ours too, and is asked for with our own login instead.
- **Falling back is the onlooker's**: `give_up_the_video_of` one camera, for its trouble or since the picture never moved, and the feed
  becomes pictures with the reason. A changed setting and opening the page try the video again. In `Standing` a `trouble` while the camera
  starts or is live means that only its video cannot be made. `VideoHope` says when that is so: at once if it came while somebody watched, only
  once it stays if it was there before, and never while a picture is seen. `VideoHope::MOVES_WITHIN` is how long a video may take to begin.
- **WebRTC is `CameraFeed::WebRtc`**, with the `Signalling` and the address to speak to. `WebRtcHope` has its limits and says after each `WebRtcTrouble` whether to try again
  or give up, and the words are the same in both (cameras.md). The phones see its single pictures or a link.
- **`CameraStand` is how the picture itself stands**, and `ShownCamera::says` what is written in its place. A picture that breaks off is tried
  again after `Backoff::for_a_picture`, for as long as somebody looks.
- **`VideoPlayer` is the buffer as a state machine**: it takes what the socket says, the buffered range, the place and the time, and answers with one
  `VideoStep` after another. A new `begins` empties the buffer.
- **`Berths` bounds the connections**: two streams and one still at a time for each host, first come first served. Whoever waits for a stream shows stills.
  Only the website needs them, since a browser has few connections for a host.
- **`CameraTurn` turns first and mirrors after**, as Mainsail does. A snapshot is saved unturned.
- **`CameraSetup` is the page of one camera**: a few `CameraSetting`s, then `CameraFold`s, each with its `CameraKnob`, its bounds from
  `CameraOptions` and why it is refused. A choice that cannot be made stays in the list with its reason.
- **What is changed is a draft in the session, never the setting**: shown at once, tried on the camera (`tiller.cameras.try`), one errand at a time and the
  newest next. "Keep" saves the changes over what is kept by then, so another app's stay; leaving after pressing "Keep" finishes keeping
  what was pressed (including any trial still on its way). Switching or removing a camera waits in the same queue so presses keep their
  order, and a queued change or switch for a camera that vanished refuses instead of dropping silently. "Take back", leaving without keeping
  and a refused try put it back, and a lost link does so and says it. Nothing is sent again.
- **Another streamer's camera is only watched here.** It has no settings page; turning it is done where it was set up.

# The G-code viewer

- **`Viewer` is the page's state in every app, `Painting` its picture, `ShownViewer`, `Legend` and `ViewerBlank` its words.** An app brings the bytes
  and shows the pixels. How it decodes, paints and what it costs is in `viewer.md`.
- **`ViewerOffer` is the one way in**, in the menu of a file, at the print on the dashboard and at a print of the history. It is looking and
  no `Action`.

# What the filament cost

- **Prices are the owner's, kept in the server's database**, in the namespace `tiller_prices`, so every app has them, also at a
  stock Moonraker: `{"currency": {"sign", "stands_before", "decimals"}, "filament": {"PLA": {"per_kilogram": 24.9}}}`. The key of a
  material (`key_of`) is its name as the slicer gives it, in capitals and with single spaces. `PLA-CF` is not `PLA`.
- **Only what somebody changed is written**, one value under a key given as a list, since a name may hold a dot. So two people do
  not undo each other's prices, and fields a newer app added survive. A value that cannot be read counts as no price; a missing
  namespace is one without prices.
- **Prices are read once the history is wanted**, on every new connection, when its page, its statistics or a print is opened,
  when the window or tab comes back and when `tillerd` tells of a write to them. After a change of our own they are read again,
  and an answer from before it is dropped.
- **Typing a price is not an `Action`** but `Session::change_prices`: it sends the printer nothing, and stays out of an
  assistant's reach. It asks nothing and is allowed during a print and while Klipper is away.
- **Not a word about money until there are a price and a currency**, but for the button "Prices", from which both are typed.
  `PriceForm` holds what is typed, what is wrong with it and what to write; an app only draws it. The way of writing an amount is
  chosen among examples, since no list of currencies knows them all.
- **A cost is the weight used at today's price, never kept with a print**, so a corrected price corrects the past, and the page says
  so. "≈" where the weight was worked out, "≥" and "at least" where a part of it could not be priced, "–" where nothing could.
  What was left out is named. A cost that is not whole is never shown as if it were.
- **Several materials are shared out by the slicer's weights, only when the print finished**: a cancelled one did not use them in
  those shares. It then costs at least its weight at the cheapest of its prices, once all of them have one.

# Spools

- **`Spools` is what is known of Spoolman, `SpoolCard` the card on the dashboard, `SpoolPicker` with `SpoolChoices` the dialog** that "Change" opens.
  An app only draws them. Choosing and taking away are `SpoolDeed`, an `Action`, allowed during a print since filament is
  changed in a pause; it asks only while a print is under way and not paused (`safety.md`).
- **Nothing of it where the server lists no component `spoolman`**: no card, no row on the arranging page and no word.
- **Nothing is polled.** The active spool comes from `server.spoolman.status`, the acknowledgement of a choice and
  `notify_active_spool_set`; the spool itself and the list from Spoolman through `server.spoolman.proxy`. They are read again when
  Spoolman comes back, and after a print once more ten seconds later, when the last of what it used has been reported.
- **While Spoolman is away** what was known last stays, marked as such, and no change is offered. A lost link is not Spoolman
  being away: `connected` is unknown until the server has said.
- **The list is read only while the dialog is open**, shows 100 rows at most and says how many there are. Archived spools are left
  out. An odd field loses that field, never the row; only a row without a number is dropped.
- **Spoolman has no name for a colour**, so the search and the line under a spool use one derived from its value
  (`spools/colour.rs`). The colours of a swatch are data, not the theme's.
- **The search ignores case and accents**, every word has to be found.

# Sensors beside Klipper

- **`SensorRow` is a row for each value of each `[sensor]`**, on the temperatures card below Klipper's own, in the website and the desktop app.
  Nothing can be set and nothing steers. It is there only where `server.info` lists the component `sensor`.
- **The list is read with `extended`** for the units. A Moonraker without `parameter_info` is asked for `server.config` once, where Mainsail reads
  them. The curves are read once each time the printer is followed, after the list, and gone on with once a second, as the server keeps them.
- **A notification holds the whole values of every sensor it names**, as Moonraker's does, so a parameter missing there is silent: "no value",
  never 0, and a gap in its curve. The server's curve has no gaps, so that of a silent value is not read.
- **A unit that means °C or °F is a temperature**: it reads in the owner's unit and is drawn in the chart, in the inks after Klipper's rows.
  **Any other never gets on that axis**: a spark line of its own, with its range in words.
- **Decimals and room come from all that was seen of a value**, at most three decimals. Temperatures have one, as everywhere.
- **Names and units are the server's words**: control characters go and both are cut short (`sensors/unit.rs`).
- **The phones have them as rows of their temperatures** (`mobile.md`); their curves, from the same `Chart`, include the temperature sensors.

# Telling of a print

`Tidings` in `tiller-client` looks at a `Session` and says at most one `Tiding` for each thing that happened. The desktop app uses it;
the phones are told by `tillerd` (`server.md`).

- **Four kinds**: finished, failed, paused, out of filament. A filament sensor that runs empty and the pause it causes are one.
- **What stood there on connecting is no news.** Only a print seen under way can end.
- **An end missed while the link was gone is told once, late and saying how long ago**, if it is shown to be the same print: the same file, and
  a `total_duration` that fits the time that passed. Any other print is not guessed at.
- **A pause or an empty sensor counts after ten seconds**, as in `tillerd`, so the short pauses of time-lapse macros stay quiet.
- **What this app did itself is not told** (`session/own_deeds.rs`): a cancel, a pause, a stop or a restart sent from here, buttons and typed
  commands alike, explains what follows for two minutes. One that Klipper refused explains nothing.
- **The moment is passed in**, and `look_again_at` says when to look again without news.

# The settings

- **Themes, presets, units and what is checked are kept in the server's database**, in the namespace `tiller_settings`, so every app has them, also
  at a stock Moonraker: `{"theme": "nord", "themes": {"nord": {...}}, "presets": {"pla": {"name", "targets": {"extruder": 215.0}}},
  "units": {"temperature", "clock", "week"}, "checks": {"switched_off": {"temperatures": true}, "own": {...}}, "dashboard": {...}}`. The checks are `editor.md`'s, and `tillerd` reads them too (`gcode-check.md`). A preset's targets are in °C whatever is shown.
- **`KeptReading` and `Drawer` in `kept.rs` are how anything of ours is kept there**, the prices too: only what changed is written,
  a value that cannot be read counts as not set, what a newer app added survives, it is read on every connection and when the
  window or tab comes back, and again after a write of our own. `reads_the_settings` turns it on, in every app, the phones' core too.
  `read_settings` while a reading is under way asks once more after it, since that one may have been answered before the change.
- **`tillerd` tells of a write to what is kept** (`notify_tiller_settings_changed`, the namespace's name alone), and a session
  that reads the settings reads that drawer again, the prices once they are wanted. The app that wrote is told too. A burst
  makes one reading under way and one after it, no reading is dropped for it and reading writes nothing. A form that is being
  typed in and a dashboard that is being arranged stay.
- **A stock Moonraker tells of no change to what is kept.** There an app whose window stays in front follows a theme or a layout
  changed elsewhere only when it next reads: its window or tab coming back, a reconnect, the settings or the arranging opened.
- **`SettingsDeed` is every change**, an `Action` like any other, allowed during a print and while Klipper is away. Only deleting asks.
  Until the settings were read nothing is changed, or a free name would be a guess.
- **A device shows the printer's theme until it is told otherwise.** `ThemeChoice` is that, one light and one dark theme that go with
  the system, or one of its own. Picking under the first writes to the server and changes every app that shows it; under the
  others it stays on the device. `Look` is what the device remembers, with a copy of each theme it uses, so it is dressed
  before the printer answers and also where the printer lost the theme.
- **A theme that hides the emergency stop is neither imported, saved nor worn** (`look.md`); one that is only hard to read is, with
  the words for it in the list and in the editor. Built-in themes are copied, never changed.
- **`Preset` heats with one press on the dashboard**, `Action::Heat`: a heater it does not name stays as it is, one the printer lacks
  or a target beyond a heater's limits refuses the whole press, with the reason. While a print is under way it asks (`safety.md`).
- **The presets of Mainsail and Fluidd are offered to be taken over** (`OfferedPreset`), read only while the page of the settings is
  open and never written there. Their G-code stays behind, and the offer says so.
- **`Units` are how temperatures, times of day and the start of a week read**, kept with the `Printer` so that every reading has them at
  hand. `Topic::Units` wakes whatever shows one. What goes to Klipper, G-code, its checks and what Klipper says stay in °C, and
  lengths and weights metric, as every slicer and Klipper have them.
- **Nothing says what is confirmed**: every question there is, is one of `safety.md`, and those cannot be switched off.
- **What the server acknowledged is known at once** (`KeptReading::become_as_written`), before it is read again. A second press worked out
  from what stood there before the first would otherwise undo it.
- **Presses about the same subject wait their turn** (`session/turns.rs`): themes, presets, units, the dashboard, checks, prices, each
  receiver of notices by its id, the time-lapse and the lights (`lights.md`) each keep one call in flight and send the next only once it is answered, checking it
  again right before sending without asking an already-agreed question twice unless it no longer fits. Unrelated subjects never wait for
  each other, and printer actions, the emergency stop above all, go nowhere near it. Everything waiting is settled as lost when the
  link drops, so nothing is replayed after a reconnect.

# The dashboard as its owner has it

- **One layout for the printer, in every app**: `"dashboard": {"columns": [["print", ...], ["temperatures", ...]], "hidden": {"lights": true},
  "width": "narrow" | "half" | "wide"}`. The usual is never written: moving back to it, showing a card and the usual width clear their part,
  and "Back to the usual" clears all with one press and no question, since it touches no printer.
- **`DashboardCard::ALL` is the list of cards**, with the name each is kept under, which never changes. A new card gets a name, a title and a place in
  the usual layout there, and each app draws it in one `match`. An owner's layout that does not name it gets it behind the card that
  comes before it in the usual one.
- **A name this app does not know is passed over and kept in its place** when something else is moved, so an older app does not undo a newer one.
  What cannot be read is the usual, a card named twice counts once, and columns beyond the second belong to the second.
- **`ShownDashboard` is what is drawn**, without what is hidden. An empty column gives its room to the other. On a narrow screen the whole
  first column comes before the second.
- **`Arranging` is the page while it is arranged**: `CardRow` with its four `OfferedCardDeed`s, which do by keyboard what a drag does, the words and
  the refusals. `DropPlace` says from the pointer where a card would go, by the nearer column first and the row after.
- **The print cannot be hidden**, only moved: pausing, cancelling and calling off a shutdown are on its card. A `hidden` that names it is ignored.
- **The dashboard opens as this device saw it last**, one for each printer. `Settings::dashboard_as_seen` is what an app keeps: the
  `dashboard` part as the server had it, as text, so what a newer app wrote survives, and nothing for the usual layout.
  `SessionOptions::dashboard_as_seen` hands it to the next session, which draws it until the settings are read and also when they
  cannot be. They count as not read meanwhile, so nothing is arranged and nothing is ever written from the copy.
- **A card has to fit the narrowest column**, about 300 px wide in a window of 1200, by its own width and not by the window's.

# The console

- **`ConsoleEntry` is a line, `ink()` its colour by meaning.** An error also has the mark `!!` and a bar at its side, a
  command `>`, so colour never says it alone. What Klipper starts with `//` is an answer; an echo starts with `echo:`.
- **Serials only rise, and a line keeps its own.** Views tell lines apart by it. Reading the store again after a reconnect
  adds what was missed and leaves the rest, so a list somebody reads does not jump.
- **What Klipper refuses of a typed line is a line in the console, not a toast**, once, whether Klipper's `!!` or the
  error of the call comes first. A toast is left for a line that could not be sent.
- **`CommandLine` is the line being typed**: text, cursor, suggestions, history. Enter sends what was typed unless the
  arrows reached a suggestion; Tab takes the reached one or the first. Up goes back in what was typed, never in what a
  button sent, and Down comes back to the draft. Several lines are shown in one with `↲` and sent as several.
- **`Vocabulary` is what can be suggested**: Klipper's help, its list of commands and the printer's macros with their
  parameters. A name is found by any part of it; the whole name comes first, then its start, a word in it, its middle.
- **`Reader` knows whether somebody reads further up.** The list then stays where it is and says how many lines are new; at
  its end it follows. Each app measures the place itself.
- **`ConsoleFilters` hide lines, they delete none.** Filters and draft live as long as the app shows that printer.
- **The store does not say who sent a command.** A stored one is a press where a command this session knows as pressed has its text
  and is nearest to it in time, within what the clocks may differ; typed ones claim their own lines the same way. Jogs and
  extrusions are also known by their script. Presses from before the app was opened and those of other apps stay unknown, which
  `ConsoleFilter::about` says at that filter. Nothing else is guessed from a text.

# The session

`Session` in `tiller-client` is the whole conversation, without the socket. Every moment handed to it is
the time since the Unix epoch; the console shows it beside the server's own.

- **The transport takes one `next_frame` at a time, right before writing it.** Frames drained into a queue
  of its own could no longer be overtaken by the emergency stop.
- **It calls `tick` at `next_tick`**, which polls a Klipper that is not ready and keeps the curve at one
  reading a second, and `closed` the moment the socket is gone.
- **After each of these, `take_changes`** says what to draw again: topics, printer objects by Klipper's
  name, and calls that were answered.
- **A `Ticket` holds its own answer.** A view keeps it and reads `outcome` as often as it draws; nobody
  has to collect it. `Changes::answers` carries the problem too, so one place in an app can show every
  refusal, in Klipper's words.
- **`effect` words what an action would do for somebody who did not press it**, with the very script, also for the actions that
  ask no `Question`. The desktop app shows it when an assistant asks.
- **A press goes through `press`**, which refuses what `offer` does not offer. It takes the `Question` that was agreed to and
  sends only if that is the one it would ask at this moment. Else, or where nobody agreed to anything, it sends nothing and
  answers `NotAgreedTo` with the question of now, which the app shows. So an app presses first and asks when told to; it never
  looks at `offer` to decide. The emergency stop, pause and resume ask nothing and need no agreement
  (the desktop app's own question before a stop is `safety.md`'s).
- **Whoever presses print is told what the check of the file found** (`gcode-check.md`), by the question itself.
- **The console's line goes through `send_typed`**, which turns a typed `M112` into the emergency stop, since Klipper would
  queue it.
- **A jog or an extrusion is two scripts**, `Order::Move`: the relative move, which saves and restores the G-code
  state itself, and the same restore again right behind it. Klipper stops a script at its first refusal, so a refused
  `G1` would leave `G91` or `M83` on for whatever is typed next. Klipper runs scripts one at a time in the order they
  came, so the second finds the state its own jog saved. The answer to it is nobody's news.
- **A move is never sent as an absolute target.** The position we know is a moment old, and a macro or another app may
  still be moving the head: "+1" worked out from it could go down into the bed. Relative moves add up as pressed.
- **What the restore cannot cover**: a link that drops between the two frames of a refused move, since nothing is
  replayed, and another client's script that lands between them. Do not wait for the refusal to send it: a script
  already queued behind the move would run in relative mode.
- **The opening is redone on every connection and every `notify_klippy_ready`.** A step the server does
  not serve, or answers in an unknown shape, is passed over; one it refuses goes back to waiting.
  Moonraker registers Klipper's methods only once it has met Klipper, so "method not found" may not last.
- **Limits, macro parameters and descriptions come from `configfile.settings`**, where section names are
  lowercase while object names keep the owner's spelling: read them with `StatusTree::setting`.
- **A pin's `value` is on its own scale, 0 to `scale`**, as `SET_PIN` takes it, though Klipper reports a fraction. A
  digital pin takes 0 or 1 only, and one with a `static_value` cannot be set.
- **`color_data` always has four numbers for each LED.** Which of them exist is in the settings: the `led` section's
  pins, `color_order` for each neopixel. A channel an LED lacks reads as dark and is refused. `SET_LED` goes with
  `SYNC=0`, or it would wait for the queued moves and wake an idle printer.
- **`SET_LED` sets every channel, also those not named**, so a change of one is made to the light as it was last asked for:
  `light_as_asked` answers from that until the printer has reported after the answer. Two sliders let go in quick
  succession would otherwise undo each other. A `Led` also keeps the colour it was last lit with, for switching it on again.
- **`Printer`'s views are kept, not computed on reading.** A new one is refreshed in `Printer::merge` for
  the objects it depends on.
- **`known()` is what a header draws**: the live printer or, once the connection or Klipper is gone, the last one
  with `old_since`. It stays until the printer is read again: a Klipper in error reports a few objects too. It is for
  showing only; `printer()` and `offer` never answer from it. `Session::remember` hands it to the next session through
  `SessionOptions::remembered`, for an app that closes its link and opens another.
- **`summary()` puts the state in words**: a tone, a headline, Klipper's words, our advice and the restarts to
  offer, the one Klipper's message asks for first. `title()` is the window's. `Notice` words a refusal and `Scale`
  holds a number to its limits and steps.
- **`StatusTree` sorts its objects by name.** `serde_json::Map` keeps the order it was given only where some
  crate in the build asks for `preserve_order`, as gpui does, so a list made from one differs between apps.
- **`crates/tiller-client/fixtures/conversation.jsonl`** is the conversation the core is tested against:
  `sent` must match what the session sends, `heard` is given to it, `then` names a moment the test checks.

# Signing in

- **`Session::sign_in` takes a `Credential`, on an open connection or before one.** A password is spent on the one login;
  what stays is the refresh token, which `credential()` gives to an app that keeps it. `to_be_kept` words it for a secret
  store, and is `None` for what must not be kept.
- **The access token is never kept.** A connection opens with `access.refresh_jwt` and identifies with what it gets, so
  nothing watches its hour: Moonraker and `tillerd` never ask an identified connection again.
- **A credential refused as such (401, or -32602 in JSON-RPC) is dropped once**, told by `rejection()`, and the
  connection introduces itself without one, since a trusted computer is let in all the same. Any other failure keeps it
  and tries again with the poll.
- **`wants_a_key()` is the moment to ask a person**, or a secret store.
- **`LoginWall` says when a login stands in the place of a page**: from `wants_a_key()`, or the server's `access.info` over HTTP
  (`asked_for_by`: forced logins, or a way that is not trusted) while no credential is held. It stays up while what was typed is
  tried and while the link is gone, and falls only once the printer lets somebody in. A server that answers neither way asks for
  nothing.
- **`forget_credential` drops one without telling the server**, for what was signed out somewhere else. `sign_out` tells it, for a user.
- **Stock Moonraker identifies a connection only once.** After one that got in, another key needs a new connection.
- **Signing a user out ends their sessions on every device**, Moonraker keeps one key pair for each, and the question
  says so. An API key is only forgotten.
- `SigningIn` and `Rejection` hold the words, `SigningWay::credential` turns what was typed into one, or says which field is empty, `Address::is_protected_on_the_way` says when to warn that a key travels in
  the open.

# Users and the API key

- **`UsersCard` comes last in the right column of Settings** on the website and desktop. It reads `access.get_user`
  and `access.users.list` where the server has `authorization`. User notifications refresh the list. Only a local user
  can change their own password. Keep the form and its fields open on a refusal or a lost answer.
- **Throw away both tokens that come back from adding a user.** They belong to the new user. The person who
  added them keeps their own login.
- **Only the open view holds a `ShownKey`.** The call holds a weak reference so a late reply cannot put a key
  back after hiding it or leaving Settings. Keep the key out of snapshots, notices and debug output.
- **Renewal asks first.** An app signed in with the API key replaces its credential and keeps it for the same
  length of time. Only `Topic::ApiKey` tells the desktop to write that replacement. If the answer is lost, hide
  the key and say that it may have changed and how to get back in. Never send the renewal again by itself.

# The link

`Link` in `tiller-link` runs a `Session` over a WebSocket on a thread of its own. The website has its own
transport and keeps to the same rules.

- **`Updates` carries a wake, not the news.** The channel holds one, and `next` then collects everything that
  changed since. An app that is slow to draw misses nothing and never holds up the socket.
- **`Standing` is about the socket, `Phase` about the conversation.** `Waiting` tells the problem and the moment
  of the next attempt; `Connecting` keeps the last problem, so a screen does not flicker between the two.
  `Standing::line` is what `Trouble` takes of it.
- **`Link::read_with_standing` gives both of one moment**, under one lock. Read apart, the connection may open in between.
- **Unsent bytes die with the connection.** The socket has a zero linger: otherwise the system would go on
  delivering commands to a printer minutes after the app called them lost. Only closing on request writes out
  what was pressed, then waits for the server's goodbye for as long as `Timing::farewell`.
- **`Timing::silence` bounds how late a command can arrive** when the network stalls and recovers, so it is kept
  short. Anything heard counts as life; a ping goes out only after a quiet spell.
- **The wait starts over only after a connection that lasted** `settled_after`, or a server that lets everyone
  in and drops them would be tried twice a second.
- **`Backoff` is in `tiller-client`**, shared with the website.
- **`check_now` never cuts an attempt short.** It ends a wait, or makes a connection prove itself within
  `Timing::probe`.
- **A redirect is reported, not followed**: the session sends its credential to whoever answers.
- **A home proxy's own certificate authority belongs to one saved printer.** `Authorities` are read from a PEM or DER file and
  trusted beside the public ones for the server at that printer's address at home (scheme, host and port), for the socket and every
  errand (`Vouching`, a field of `Fetch`, `Carry` and `Broadcast`). `Trust` picks by the address it connects to, so a `Vouching`
  never reaches another host, and the tunnel and Cloudflare's endpoints are asked with the public ones alone. Name and dates of
  the server's certificate are checked as ever, and there is no "accept anyway". webpki looks at no dates of an authority, so
  one is checked when it is added and not after. A certificate that is an authority cannot be the server's own. The website has
  the browser's trust; the desktop app also offers to choose a file while adding a printer, and the phones' boundary takes PEM
  authorities per connection (`mobile.md`).
- **`Fetch` is one errand over HTTP/1.0** on a thread of its own, up to a size and a time: a whole file, a part of one, or a form
  handed over (`Errand`). Dropping it gives up. It sends no credential of the printer's, and Cloudflare's token only when it is
  `Wanted` with one; `Request::written` in `fetch.rs` is the one place that writes it. Where the printer needs one, the path
  carries a one-shot token, so a path never goes into words for a person or a log, and `LinkError::NothingThere` keeps it
  without its query.
- **`Carry` moves a file** either way with progress, streamed from and to the disk: `Load::Upload` as a form, `Load::Download` beside its
  target under a name of its own, which gets the real name only once it is whole. `Load::Read` hands the pieces over and `Load::Post` sends a form out of
  memory, for the viewer and the editor. What came back to a `Post` is told by `answer()` as it is, status and body, a refusal too. Dropping it gives up. It has no limit of size or
  of time, only of silence. What the server says to a refusal is `LinkError::RefusedInWords`.
- **An address without a scheme takes no path**, since `http` and `https` would be equally likely. With a path the
  port is the scheme's own; without one `http` means Moonraker's 7125.

# Found on the network

- **`Nearby` takes what was announced as `_moonraker._tcp` and says what is offered**: the order, the words, one line for each address, at
  most `Nearby::MOST`. An app only brings the sightings. The website has none, since a browser gives a page no mDNS.
- **An announcement is an outsider's text.** Its name loses what is not seen (controls, marks that turn the direction, zero width), is cut at 64
  letters and is shown as text. The address is made from the IP address and the port, never from a name that was announced. Anybody
  on the network can announce anything, so the address stands beside the name and nothing is connected to before a press.
- **IPv4 at home first**, then other IPv4, then IPv6. A link-local IPv6 address needs a zone, which an `Address` has no place for.
- **One behind a `route_prefix` is not offered**, since that is a path in an outsider's words. It is typed.
- **A printer is saved with its IP address**, which a router may give to another later. A name would not do: ours goes with
  `tillerd`, and not every system finds `.local`. So the announced `uuid` is remembered with it, and tells it again.
- **A saved printer announced elsewhere is offered, never moved.** Offered is one with a plain IP address at home, whose `uuid` is
  announced at another and no longer at its own (`Nearby::moved`). An announcement is anybody's: nothing is changed and nothing
  sent before a press. Turned down, that address is not offered again.
- **After the press the new address has to show itself** before anything is changed. The announcement and its
  `uuid` only suggest an address. `LookOver` asks without saying who asks. `Relocation::judge` takes the same
  proof as at home below. A new connection asks afresh, even after a successful look.

# At home and away

A printer has one address at home and may have one more outside, behind Cloudflare Access. `LinkOptions::address` is the first,
`away` the second. Where only the one outside is known, both are the same.

- **The one outside is learned at home**, from `cloudflare.host` in `server.config`, into `Session::ways`, and offered once.
  `SessionOptions::learns_the_ways` turns the asking on.
- **Home first, for `Timing::home_alone`**, then both side by side; the first that opens is taken, and the other attempt dropped
  before anything of the session went over it. Never are two connections in use. `NowhereFound` keeps both reasons.
- **Away, `Roads::home_again` looks for home** with a wait that grows, at once after `check_now`, a change of this
  device's own addresses or a sleep. `surroundings.rs` sees the last two without sending anything; on a phone `Link::network_changed`
  tells the same when the system reports a network change.
- **Changing over is a reconnect to the session.** The writer does it, between two frames and with nothing left unsent, so what
  was written went the old way, what waits for an answer is told lost, and nothing goes twice. An emergency stop is
  written to whichever connection stands, before the change is looked at.
- **A known signing key decides alone.** On each new socket, through the tunnel too, `Recognition` sends
  `tiller.access.prove_identity` with a fresh 32 bytes from the system, alongside `machine.system_info` and
  `printer.info`. A good signature from that key ends the asking, whatever the cards and name. A different key,
  a bad signature, a missing method or silence by `Timing::home_answers_within` means `AnotherPrinter`. No API key,
  login, refresh token or command goes to it. The Cloudflare pass still has to open the tunnel first.
  The link checks the key again as it changes over, in case it learned one while looking for home.
- **The first meeting is trusted.** The challenge goes with the introduction without waiting for another round trip.
  The app keeps the verified public key only once the server lets it in (`server.info`), even with Klipper away.
  A printer without a likeness is met with the key at once if it has one address, and with the key when asked if it has two.
  A likeness kept before proofs learns the key when the cards or name match, before or after a login.
  The website trusts the host that served it. For another printer it checks first with the same verifier in wasm,
  using a challenge from the browser, and never offers a credential.
- **Without a known signing key**, as with a stock Moonraker, `Likeness` compares built-in network cards, then
  the host name if it cannot compare cards. At home a match gets the key at once. One that tells nothing gets it
  only if it asks, and is refused if the printer never had a key and there is a sign-in for the way outside.
  A copy can still fool this check. If it looks different after the login, the link closes and
  `was_shown_the_key` tells the person to change the key. Through the tunnel a stock printer may change cards.
- **The link holds the likeness.** An app keeps what `Link::likeness` says whenever `Topic::Ways` is told.
  `Likeness::follow` keeps what was not told again. Only the owner's press on `Stranger::IT_IS_THE_SAME`
  (`Link::take_likeness`) replaces a known signing key or drops it for a return to Moonraker. Until then the
  link tries again, so the right printer can come back by itself.
- **`Likeness::needs_no_key` is that it let us in without one.** One that then asks is not refused, as its owner may have turned that on, but
  the advice says that this is new (`SigningIn::WANTED_ALL_OF_A_SUDDEN`).
- **A signature does not protect the connection.** Somebody in between over plain HTTP can still read what follows
  or relay the challenge to the printer. Signing the address supplied by the app or the Host header would let a
  relay repeat that too. An address or a card may change, and the announced `uuid` is public.
- **`Place` words the two**, and `Standing::Connected` carries it.

# Signing in to Cloudflare

- **Managed OAuth of Cloudflare Access**, which the owner turns on: `Entrance` says where, the app registers itself, the
  system's browser shows Cloudflare's page, and the answer comes back by `WayBack`: `Loopback` on 127.0.0.1 (`landing.rs`,
  desktop) or `AppLink` (the phone's own scheme, handed to `SignIn::answer`). The words and the checks are
  `CloudflareSignIn` and `Errand` in `tiller-client`, for the phones too; `SignIn` in `tiller-link` does the errand, and
  `SignIn::cancel` or dropping it ends its thread.
- **No page of `tillerd` hands over the token.** It would pass through a browser, where a script or another tab may read it, it could
  not be renewed, and browsers stand between an https page and a program on the loopback address.
- **What a hostile page or program can do**: with a wrong `state`, a second answer, one too late, another `Host` or anything
  that is not a window being opened, nothing. A callback to `AppLink` with a wrong `state` or link is refused with
  `CloudflareError::AnotherSignIn` without ending the sign-in, a second one with `CloudflareError::AlreadyAnswered`, and one too
  late with `CloudflareError::NobodyCame`. A code it stole is worth nothing without the PKCE verifier. Every endpoint has to be
  https, or plain http on the loopback address.
- **`CloudflarePass` is the token, its end and what renews it**. It prints as nothing, goes to the secret store by
  `to_be_kept`, and travels only to the address outside and only protected; the renewal goes to the token endpoint alone.
- **Renewed a minute before its end, while away only**, one renewal at a time, and never dropped half way: Cloudflare may give a new
  renewal token for the old one. `PassNews` tells the app to keep the new pass, or that it is over.
- **`warning` speaks up half an hour before nothing can be renewed any more**, which is known only if Cloudflare said when.
- **Only an answer with `cf-ray` is Cloudflare's.** Another proxy's 401 or redirect keeps its own words. A 401 or a redirect asks for
  a sign-in, a 403 is somebody not on the list or our own door, which says why at `access.info`, 502 and 504 are a `tillerd` away, 530
  a tunnel that is down.
