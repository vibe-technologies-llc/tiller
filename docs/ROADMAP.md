# Roadmap

Open work only. A finished entry is deleted in the commit that finishes it, after what it established has
moved into `CLAUDE.md`, a rules file or the code.

## Entry format

    - **[M] [needs: what comes first] Title.** Body, ending in **Done when** ...

| Size | Means |
|---|---|
| `[S]` | One function or call site and its test |
| `[M]` | One module or a few files, with tests |
| `[L]` | Crosses crates, or needs a design settled first |

`[decision]` marks an entry for the owner to rule on; it carries a recommendation. `[needs: ...]` names
what has to land first. Sections are in the order to work through them, and so are the entries in one.

## Foundations

- **[S] Printer endpoints on a real Klipper.** Only the simulator has been tried. **Done when**, with the owner present,
  Mainsail and KlipperScreen run a print through `tillerd`, and
  "upload and print" prints from OrcaSlicer, PrusaSlicer and Cura.

## Files and jobs

- **[S] [decision] Links out of the roots.** Installers link `mainsail.cfg` and KAMP's macros into `config` from folders
  beside it, and those links are refused. Recommended: `[files] linked`, a list of folders such links may lead to,
  read only, empty by default, with the refusal naming the setting. **Done when** the owner has chosen and it is filed
  as work.
- **[S] Images a full disk kept out.** With less than 64 MiB free no image is written, but the store still takes the
  metadata, whose record then counts as the file's for good: its images are missing until the file changes or
  `metascan` is asked for. **Done when** a file that came while the disk was full has its images once there is room.
- **[S] A package that waits for the print.** A `.ufp` whose G-code is being printed stays packed until the next look-over,
  which nothing asks for when the print ends. **Done when** it is unpacked once the print is over.
- **[S] [decision] The queue after a restart.** Queued jobs are lost when `tillerd` restarts, as in Moonraker. Recommended:
  keep them in a table of the store, and come back paused so that nothing starts by itself. **Done when** the owner has
  chosen and it is filed as work.
- **[S] [decision] Pause and abort in Cura's monitor.** Its OctoPrint plugin posts them to `POST /api/job`, which
  Moonraker does not serve, so the buttons do nothing there or here. Recommended: serve it, through
  `printer.print.pause`, `resume` and `cancel`. **Done when** the owner has chosen and it is filed as work.
- **[S] Metadata against real files.** Only OrcaSlicer's own output has been read; the other fixtures were written
  from Moonraker's patterns. Slice one model in each of Cura, PrusaSlicer, SuperSlicer, BambuStudio, Simplify3D,
  ideaMaker, KiriMoto and IceSL. **Done when** each gives what Moonraker gives, or a rule says why not.
- **[S] Our cameras on real hardware.** `tillerd`'s own cameras have met ffmpeg's test picture, VAAPI on one AMD chip and
  a pretend network camera. **Done when**, with the owner present, a USB camera with its controls, a Raspberry Pi's
  camera and the encoder of its board are watched as pictures and as video, and NVENC and Quick Sync where there is one.
- **[S] Pictures of ours in Mainsail with forced logins.** Mainsail sends no login with a picture, so none is shown there,
  as with those under `/server/files`. A token that opens one camera and nothing else
  could stand in the address told to somebody signed in. **Done when** a signed-in Mainsail shows a camera and the address
  opens nothing else.
- **[L] Time-lapse.** Frames on layer change or by the clock, the `timelapse` root, the calls and
  macros Mainsail's time-lapse page knows, rendered with the chosen encoder once the print is over. Its settings, the
  render's progress and the videos on a page of both apps. **Done when** a simulated print yields a video that plays in both.

## Purging and Klipper macros

- **[S] Brims and supports far into a labelled file.** Only its first MiB is read, so a support drawn later in a very
  long first layer is missed, as is the brim of a second object printed after the first. Reading on to the layer's end
  costs up to 16 MiB more a file, as unlabelled ones do. **Done when** a support after the first MiB is kept clear of.
- **[S] Cura's brim when nobody chose one.** Cura writes only the settings that were changed, and a brim is what it makes
  by default, under the name of a skirt, so such a brim may be taken for a skirt. **Done when** a file of Cura's own with an
  untouched profile has been looked at and its brim is within the bounds.
- **[S] [decision] Prime towers in labelled files.** No label names one, so the purge may be laid where the tower will
  stand, while in unlabelled files the tower counts as part. Recommended: count it in both for the purge and the parking,
  and leave it out of the mesh, which it would stretch across the bed. **Done when** the owner has chosen and it is filed as work.
- **[S] Purging on a real Klipper.** `TILLER_PURGE`, `TILLER_PARK` and `TILLER_MESH` have only met our own model of
  Klipper's checks. Run them in Klipper's batch mode, then on a printer with its owner present. **Done when** a mesh, a
  park, a line and a blob work cleanly on a rectangular bed and on a delta.
- **[M] Installing the macros.** Put the files in place, add the `[include]`, show the
  lines for `PRINT_START`, notice an older or edited copy, and offer to move from KAMP's settings. **Done
  when** a fresh Klipper configuration purges after two presses.

## The apps

- **[S] [needs: gpui] One stop for one press on X11.** gpui marks a repeated key as held on Wayland, Windows and macOS but
  never on X11, where Shift+Esc held down still sends a stop for every repeat. gpui already recognises the repeat when it
  drops the release before it. **Done when** its `KeyDownEvent` says so there and the pin is raised.
- **[S] [needs: gpui] Raised for certain.** A second start asks for the first window through gpui, which takes no
  activation token for a window already open and sends X11 a time of zero. KWin on X11 then only marks the window as
  wanting attention, and a Wayland compositor may do the same. **Done when** gpui takes the second start's
  `XDG_ACTIVATION_TOKEN`, or its time on X11, and the first window comes to the front there too.
- **[S] The desktop app on Windows and macOS, and with an input method.** CI only builds it for both.
  **Done when** each has been opened, a second start has raised its window, a closed one has come back from macOS's
  dock, and Japanese was typed into a field.
- **[S] Keys in a real secret store.** The Secret Service code has only met the desktop skill's pretender, the one for
  the Keychain and the Credential Manager has only been compiled. **Done when**, with the owner present, a printer that
  asks for a login is followed after a restart on GNOME, KDE, Windows and macOS, and a dismissed prompt is told in words.
- **[S] One row of choices, one bar's rounding.** `Choice` and `Segments` are the same control twice in both apps, and the
  website's `bar_chart.rs` repeats two helpers of the dashboard's chart. **Done when** each exists once and both pages look
  as before.
- **[S] A reason said once.** With Klipper shut down every slider of a card says so below itself, and "Fans and outputs" says it
  four times. In both. **Done when** a reason all of a card shares stands in it once.
- **[M] [needs: Settings and themes] The dashboard laid out by its owner.** Which cards, in what order and how wide, and
  temperature presets that set several heaters with one press. In both. **Done when** a card moved and a preset saved in
  one app are there in the other.
- **[S] Pictures where a login is asked for.** An `<img>` sends no header and `Fetch` no credential, so such a printer's print
  has an icon. The website takes Moonraker's one-shot token, `Fetch` the session's `Credential`. **Done when** both show
  the picture from a server that forces logins.
- **[S] [needs: Saving the configuration during a print] Keeping a tuned Z offset.** The offset tuned on the dashboard is lost
  when Klipper restarts. `Z_OFFSET_APPLY_PROBE` or `Z_OFFSET_APPLY_ENDSTOP` with `SAVE_CONFIG` keeps it. In both. **Done
  when** an offset tuned in one print is there after a restart.
- **[S] The console above an iPhone's keyboard.** Safari ignores `interactive-widget`, so the keyboard covers the line until the
  page is scrolled by hand. Follow `visualViewport` in the shell. **Done when** the line and the stop are both in sight over
  the open keyboard of an iPhone.
- **[L] The G-code editor.** Over `tiller_gcode::language` (`gcode-language.md`) and `tiller_gcode::check`
  (`gcode-check.md`): highlighting, formatting, what the instruction, parameter or feature under the cursor means, the
  search by meaning with a press that puts the instruction in, the printer's own macros among them. Mistakes are marked
  while typing, and the checks run before saving, with the owner's own tests, each of which can be turned off and is
  kept with the settings. For G-code files and for the `gcode:` of a macro. The theme needs colours for it first: it has
  `heat`, `cool`, `warning` and `danger`, but none for movement, extrusion, macros, numbers, texts, comments, marks of a
  slicer and templates, and `accent` is only for what can be pressed. In both. **Done when** a stranger to G-code finds
  how to wait for the bed, puts it into a file and saves it, and a 100 MB file opens without the window freezing, and
  600 °C typed for 60 is caught before it is saved.
- **[M] Macros tried out by `tillerd`.** The website has no template engine, so it checks a macro only as it stands. `tillerd`
  turns on `rendering` of `tiller-gcode`, renders the text an editor sends and answers with a `Rendering`; only for who may
  write the configuration, off the thread that answers others, since a template's memory has no limit. **Done when** a macro whose
  `G1 Z` comes out past the end of the axis is told in both apps, and one that fills the memory does not take `tillerd` along.
- **[M] A file checked when it arrives.** `tillerd` runs `tiller_gcode::check` over an upload beside its metadata, with the limits
  of the printer it serves, and keeps what was found with them; again when the configuration changes. The question before a
  print names what was found, worst first, and the print can be started all the same. A file never checked says so. In
  both. **Done when** a file sliced for a larger printer says that it leaves the bed before it is started, and one with nothing
  found is not called safe.
- **[L] Files.** Folders, sorting, columns, search, thumbnails, upload by
  dropping, move, rename, delete, print, add to the queue; the configuration files with an editor that knows
  Klipper's syntax. In both. **Done when** `printer.cfg` can be edited and Klipper restarted from it.
- **[S] [decision] What the filament cost.** The history knows the weight of nearly every print by material, but no price.
  Recommended: a price per kilogram for each material and a currency, typed in by the owner, kept in the server's database
  so that every app has it, and nothing shown until one is there. **Done when** the owner has chosen and it is filed as work.
- **[M] Queue.** Adding, ordering, counts, pausing. In both. **Done when** the
  order can be changed by dragging and by keyboard.
- **[M] Bed mesh.** A surface that turns, a flat map, numbers, profiles, calibrating. In
  both. **Done when** a corner that is too low is seen without reading a number.
- **[L] G-code viewer.** Toolpaths by layer, coloured by feature, speed or tool,
  following the print. Decoded once in `tiller-gcode`. In both. **Done when** a 100 MB file opens without the
  window freezing.
- **[L] Cameras.** Every camera live, one full size, the first beside the print on the dashboard;
  rotation, snapshots. Putting one on takes one press, and its settings are a page with the picture beside them: resolution,
  frame rate, encoder and hardware, quality or bitrate, exposure, focus and light, with what the host cannot do greyed out and
  told why. Cameras of other streamers too. In both. **Done when** a stranger puts a camera on without reading anything, and
  sees what a changed setting does before keeping it.
- **[M] [needs: Cameras] WebRTC.** For cameras of streamers that speak nothing else, and for less delay at home. In both. **Done
  when** a pretend streamer's camera is seen.
- **[M] Machine.** Load, versions, services, devices, logs, updates, endstops. In
  both. **Done when** an update can be read about, started and followed.
- **[M] Settings and themes.** Choose, import and edit a theme, presets, units, what is
  confirmed; kept on the server so every app agrees. In both. **Done when** a theme picked
  in one app is offered in the other.
- **[M] Several printers.** Switching, an overview of all, finding them on the network. In
  both. **Done when** two simulated printers are watched side by side.
- **[M] Notifications and the tray.** Finished, failed, paused, filament out; the
  tray with progress. On Linux, Windows and macOS. **Done when** a finished print is announced with the window
  closed.
- **[L] An assistant at the printer.** The desktop app as an MCP server, so that a language model somebody already uses can read the
  printer, explain an error, look through a file and prepare what to do. Off until switched on, reading only until more is
  allowed, for each printer by itself; whatever moves, heats, starts, ends or changes something is asked about in the
  app's own window, which the model cannot press. **Done when** a real MCP client reads a simulated print and pauses it after a
  person's yes, and a file whose comments give orders gets nothing done.
- **[M] Install the website as an app.** A manifest, icons, an offline page. **Done
  when** a phone opens it from its home screen without a browser bar.

## The phone apps

- **[M] The other pages through the native boundary.** `tiller-mobile` exports the dashboard, the console and their
  actions. Files, history, the queue, the mesh, cameras, the machine and the temperature curves follow as
  `tiller-client` learns them. **Done when** no page of `Page::ALL` lacks a snapshot.
- **[S] A user's login through the native boundary.** A connection takes an API key or a token, not a name and a
  password. **Done when** a printer that asks for a login is followed by one.
- **[S] The link's standing and session in one read.** `Link` hands them out in two calls, so `tiller-mobile` reads
  again until they agree, and turns a `Standing` into a `Line` with the same `match` the desktop app has. **Done when**
  one call gives both, `tiller-link` makes the `Line`, and the loop and both copies are gone.
- **[S] An offer and its press at one moment.** The question is worked out, then the action pressed, and the print may
  have changed in between; the desktop app does the same. **Done when** `Session` presses only if the question agreed
  to is still the one it would ask.
- **[S] The generated Kotlin compiled.** Only the Swift has been, by a type check. **Done when** Gradle builds it.
- **[L] The iOS app.** SwiftUI, built from Linux with xtool: printers, dashboard,
  files, console, cameras, the emergency stop. **Done when** it installs on a phone and runs a simulated print.
- **[L] The Android app.** The same in Compose. **Done when** a release APK runs a
  simulated print in the emulator.
- **[L] [needs: The iOS app] Live Activities.** A print on the lock screen, in the Dynamic Island in all its sizes, in StandBy and
  on a paired watch: picture, progress, layer, time left, temperatures, why it paused. Pause and resume there, through app
  intents; cancelling and the emergency stop open the app, where the one is asked about and the other is not pressed by a
  pocket. The time left and the bar run on by themselves between updates, and one that heard nothing for long says so
  instead of showing old numbers as new. It is brought up to date whenever the app is open or the system lets it run in the
  background, never by a push (`mobile.md`), and what the app cannot know in time comes through a notice (`server.md`). The system ends one
  after eight hours, so opening the app during a longer print starts the next. **Done when** a simulated print is followed on a
  locked phone, one that was paused while the phone slept never shows as running on time for longer than it can know, and
  opening the app puts it right at once.
- **[M] [needs: The Android app] Live Updates.** The same on Android: an ongoing notification with the system's progress style
  where there is one, asked to be promoted to the status bar and the lock screen, an ordinary one on older phones. A foreground
  service holds the connection while a print is on, so it needs no push service and stays exact. **Done when**
  a simulated print is followed on the emulator's locked screen.
- **[S] [needs: The iOS app] Installing it with a free Apple account.** Anyone builds or takes the app from a release and signs it
  as themselves, with an identifier of their own, for nothing. An unsigned package on each release, and `docs/phone.md` on
  signing, on renewing it before it lapses and on what a free account cannot do. **Done when** somebody other than the author
  has installed it by that page alone.
- **[M] [needs: The iOS app] Widgets on the home screen.** Small, medium, large and those of the lock screen: the print with its
  picture, progress and time left, temperatures, the last camera picture, several printers at once; which printer and what to
  show is chosen on the widget itself. Pause and resume on it, whatever is asked about opens the app. In the tinted and clear
  looks too. The system decides how often a widget is refreshed, so the bar and the time left run on by themselves and its
  age is shown. Controls for the Control Center. **Done when** each size shows a simulated print, idle, paused and out of reach.
- **[L] [needs: The iOS app] Siri and Shortcuts.** App Intents for what a person says: how the print is doing, how long it takes, how
  warm it is, pause, resume, preheat, start a file by its name, show the camera. Printers, files and prints as entities, found
  by Spotlight and by what is on screen. They work in Shortcuts and with Siri as it is on every phone, and are offered as
  tools to Siri AI of iOS 27.3 with a skill that joins several of them; where that is missing nothing else is. **What an intent
  does obeys `safety.md`**: starting, cancelling and heating are confirmed by the system's own question, naming the printer
  and the file, and want an unlocked phone; a skill's text is guidance and guards nothing. Entities say nothing of a print on a
  locked phone unless its owner allows it. **Done when** each is run from Shortcuts against a simulated print, and one that would
  heat does nothing without a yes.
- **[S] [needs: The iOS app] Intents known to the system.** Siri, Shortcuts and a widget's choices find intents through
  `Metadata.appintents`, which Xcode writes and xtool on Linux does not. Recommended: a macOS runner makes it from the same
  sources in CI, a check fails when it is older than the intents, and the build from Linux packs it. **Done when** an app built
  on Linux shows its intents in Shortcuts.
- **[M] [needs: The Android app] Android's widgets and tile.** The same widgets, and a tile in the quick settings. **Done when** each
  shows a simulated print on the emulator.

## Host and safety

- **[M] Signing in from the website and the phones.** `Session::sign_in` and `sign_out` and the words are there, and the
  desktop app uses them. The website asks `access.info` over HTTP first, since a browser cannot tell a refused WebSocket
  from a server that is away. **Done when** a printer with `force_logins` is used from each app, and signing out ends
  every open window.
- **[M] [needs: The Android app] Home and away on the phones.** `tiller-link` keeps both addresses, changes over and renews, and
  `tiller-client` words it. The phones' boundary takes one address and no pass: it needs both, `PassNews`, a landing by
  the app's own link instead of a loopback port, and the system's word that the network changed. **Done when** a simulated printer is
  followed from home over the pretend Access and back on both phones.
- **[M] A printer proves who it is.** At home an app tells its printer by network cards and host name, which anyone can copy and a
  server that asks for a login does not say. Recommended: `tillerd` keeps a key pair, an app remembers the public half at the
  first meeting and has a number of its own signed before it shows an API key or a login. A stock Moonraker keeps the likeness.
  **Done when** a copy of the printer's words at its address gets no key in a test.
- **[S] Cloudflare for real.** Only a pretend Access has been met, and its Managed OAuth is written from the documentation. Open:
  whether the assertion for an app's token carries `type` `app` and how long it lasts, since `tillerd` ends a connection
  with it; whether Cloudflare passes the bearer on; whether it says when the renewal ends; and how a policy that no longer lets somebody
  in answers a renewal. **Done when**, with the owner present and their account, a printer is reached from outside through a tunnel in
  a browser and in the desktop app, which stays signed in overnight, and `docs/remote.md` matches what the dashboard shows.
- **[M] Managing who may come in.** Users, passwords and the API key, on a page of every app. **Done when** a user is
  added, changes their password and is removed, and the API key is renewed, without another client.
- **[S] [decision] Pictures for Mainsail users outside the trusted networks.** `tillerd` wants admission for pictures
  under `/server/files`, which Moonraker gives to anyone, so a signed-in Mainsail shows none there. Recommended: keep it
  so. **Done when** the owner has chosen.
- **[S] Signing in on a slow host.** Argon2 takes 19 MiB and two passes. **Done when** it has been timed on a Raspberry
  Pi 3 during a print.
- **[S] The host on a real computer.** The polkit rule, CAN queries, cameras and a Pi's throttling have only met
  pretenders. **Done when**, with the owner present, an installed `tillerd` restarts Klipper, reboots and lists a CAN
  board.
- **[S] Rolling over Klipper's log.** `server.logs.rollover` says for `klipper` that it is not built. Moonraker stops
  Klipper's service, renames the log it names to `klippy.log.<date>_<time>` and starts the service again, never during
  a print. The log may lie outside the roots, so renaming it needs a handle of its own in `tiller-files`. **Done when**
  a test with a pretend service manager renames a log, and a print refuses it.
- **[S] Another printer on the same host.** Only the connected Klipper's print is known, so `klipper-2` may be restarted
  while it prints. **Done when** such a restart is refused, or asked about.
- **[S] Saving the configuration during a print.** `SAVE_CONFIG` restarts Klipper and so ends the print. Klipper
  does not refuse it, unlike what `safety.md` asks of a restart. **Done when** a page that saves the configuration
  cannot end a simulated print.
- **[M] [decision] Camera pictures at relative addresses.** A camera is often set up as `/webcam/?action=stream`, which
  means port 80 of the printer's host. Without nginx nothing there hands it to the streamer: `tillerd` answers `/webcam`
  with the first camera of its own, or says that none is on. Recommended: `tillerd` passes paths the owner names in
  `tiller.toml` on to a streamer on the same host. **Done when** the owner has chosen and it is filed as work.
- **[S] Testing a camera over `https`.** `server.webcams.test` asks over plain HTTP only, so such a snapshot is always
  said to be out of reach. **Done when** a pretend camera behind TLS is found reachable.
- **[M] Power devices.** GPIO, Klipper pins, HTTP, Tasmota, Shelly, Home Assistant, MQTT; off
  after a print, on before one, locked while printing. **Done when** a pretend relay follows a simulated print.
- **[L] Updates.** Klipper and other Git repositories, system packages, tiller itself; shown
  before they are run, rolled back when they fail. **Done when** a repository goes forward and back in a test.
- **[M] [decision] Fetching announcements.** `tillerd` keeps the feeds clients add and fetches none, so
  `server.announcements.list` is always empty. Moonraker's feeds are about Moonraker, Mainsail and Klipper, and reading them needs a TLS
  client in the server and a request to a stranger's host. Recommended: leave it, and tell of new versions of tiller
  through "Updates". **Done when** the owner has chosen.
- **[S] A start `tillerd` has not been told of yet.** Status is up to a quarter of a second old, so a restart or a shutdown asked
  for right after a print was started at the printer's display is not refused. What macros ask for is safe:
  `print().catch_up()` asks Klipper first. **Done when** whatever `refuse_if_on` guards asks too.
- **[S] Calling off a macro's shutdown.** One that waits for the end of a print is said in the console, but no app shows it or
  takes it back. **Done when** a person can call it off with one press.
- **[S] A home proxy's own certificate authority.** `tiller-link` trusts only the public ones, so a printer behind a
  proxy with a certificate of its owner's making is refused. **Done when** an authority added in an app's settings
  lets that printer in and no other.
- **[S] Being found.** mDNS as `_moonraker._tcp`, so apps list the printer. **Done when** the
  desktop app offers it without an address typed.

## Other services

- **[M] Spoolman.** The active spool, use reported by length, the proxy, a picker in the apps.
  **Done when** a simulated print takes its filament off a spool.
- **[M] A page for notices.** `tillerd` tells phones already (`server.md`, "Notices"); what is missing is the page in both apps:
  one press that sets ntfy up and shows its QR code, one for Android (`ntfy://`) and one for iPhone (`https://`), with the warnings
  in the answer and what to install first; then the list, everything a receiver can choose, adding the other services, and
  a test with its outcome. The topic is shown only then and never again, and the page says so. **Done when** both apps set a
  receiver up, change, test and remove it against a pretend server.
- **[S] [decision] Notices by e-mail.** Left out: `lettre` brings about ten crates more, and the owner would have to fill in a server,
  a port, a user, an app password and two addresses, where most mail services refuse anything else. Recommended: not to
  build it, since a webhook reaches whatever of the owner's sends mail. **Done when** the owner has chosen.
- **[S] [needs: Bring everything along] Notifiers of Moonraker.** `[notifier]` sections of a `moonraker.conf` name their services as Apprise does.
  **Done when** `tillerd import` turns those for ntfy, Discord, Telegram, Matrix and JSON into receivers and names the ones it
  cannot.
- **[M] MQTT.** Status out, API in, Home Assistant discovery. **Done when** a broker in
  a test sees a print.
- **[L] Addressable lights.** ARGB strips built in, those on Klipper's
  own pins (`neopixel`, `dotstar`) and those on a WLED controller. A page in both apps: the strip drawn as it is, divided into
  named parts (chamber, logo, nozzle), colour and brightness for each, scenes, and what the light does by itself: heating as a
  bar that fills, progress along the strip, paused, failed, done, off after a while. Works with nothing set up but which strip,
  and everything can be changed, with a preview before it is kept. Animations run on WLED itself. On Klipper's pins every change is
  a command among the print's own, so during a print they are few, bounded and never waited for, and smooth animation is left
  to when nothing prints. A strip that does not answer never holds up a print. Mainsail's calls for WLED (`machine.wled.*`) are
  served. **Done when** a pretend strip of each kind follows a simulated print from heating to done, and the number of commands sent to
  Klipper during it stays under a bound a test holds.
- **[S] Sensors.** `server.sensors.*`. **Done when** a pretend sensor's values are seen in Mainsail and kept for its curve.

## Coming from Moonraker

- **[M] Bring everything along.** `tillerd import` reads history, database, webcams and
  users from a running Moonraker over its API, and turns `moonraker.conf` into `tiller.toml`, saying what it
  could not carry. **Done when** a recorded Moonraker is imported twice with the same result.
- **[S] Klipper's side of the setup.** Say in words what `printer.cfg` lacks
  (`virtual_sdcard`, `pause_resume`, `display_status`) and offer to add it. **Done when** a bare configuration is
  explained.

## Shipping

- **[S] The container on a real host.** The switch has only met a pretend Moonraker and `systemctl`, under rootless Podman, and
  never Docker outside of CI. **Done when**, with the owner present, a Raspberry Pi with Docker goes beside, instead and back,
  each across a reboot, with Mainsail and KlipperScreen following.
- **[M] Cameras from the container.** The image has no `ffmpeg` and the switch passes no device in, so `tillerd` shows no
  camera of its own there. `ffmpeg` and the drivers for graphics chips in the image, `/dev/video*` and `/dev/dri` with the
  groups `video` and `render` passed in where the host has them, a camera plugged in later included. **Done when** the
  switch's test sees the test picture out of the container, and a host without either device starts as before.
- **[S] [decision] Where the image is published.** Building it on a Pi takes long, and a registry shows the project's name.
  Recommended: attach it to each release as a file that `docker load` reads, and add a registry later. **Done when** the owner has
  chosen and it is filed as work.
- **[S] Packages on `aarch64`, and a first release.** All six `x86_64` packages build and install; `packages.yml` is the
  only place `arm64` can be built. **Done when** a run of it is green on every distribution and both architectures, and
  a tag has produced a release with all of them.
- **[S] A computer without IPv6.** `tillerd` listens on `[::]`, which fails where the kernel was started with
  `ipv6.disable=1`, as some do on a Pi. **Done when** it listens on `0.0.0.0` there unless `address` says otherwise.
- **[S] The packages on a real host.** The unit has only run under systemd in a container. **Done when**, with the
  owner present, `tillerd@<user>` serves a printer from an installed package, survives a reboot and an upgrade.
- **[M] Windows and macOS builds.** An installer and a disk image, on the same
  release. **Done when** CI builds both and each opens a window.
- **[S] [needs: Windows and macOS builds] The link on Windows and macOS.** `tiller-link` has only been type-checked
  for them. **Done when** CI runs its tests on both.
- **[S] On a Pi.** Memory and load of `tillerd` during a print on a Raspberry Pi 3.
  **Done when** the numbers are in the README and lower than Moonraker's.
- **[M] Fuzz what comes from outside.** Socket frames, JSON-RPC, G-code, thumbnails,
  `RelativePath`, themes. **Done when** each target runs for ten minutes clean.
