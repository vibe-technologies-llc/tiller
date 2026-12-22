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

- **[S] A dropped link during a print.** Until `tillerd` is connected to Klipper again, `print()` knows of no print, so
  the file being printed is unprotected and what `safety.md` refuses is allowed. A print that was on when the link
  dropped counts as one until Klipper says otherwise, or its process is known to be gone. **Done when** a simulated
  print keeps its file and refuses a reboot while the link is cut and `tillerd` restarts.
- **[S] Printer endpoints on a real Klipper.** Only the simulator has been tried. **Done when**, with the owner present,
  Mainsail and KlipperScreen run a print through `tillerd`, and
  OrcaSlicer's "upload and print" prints.
- **[S] What the simulator does not know yet.** `SAVE_CONFIG`, `SET_VELOCITY_LIMIT`, `SET_PRESSURE_ADVANCE`,
  `RESPOND` and `M118`, `M114`, `M115` and adaptive meshing. **Done when** a page that uses one can be worked on
  without a printer.

## Files and jobs

- **[M] The file manager's metadata.** `server.files.*` lists, moves and transfers. Still
  missing: metadata from `read_metadata`, completed with size, times, uuid and the images written to `.thumbs`, a
  32x32 PNG among them even when the file has none; `metadata`, `metascan`, `thumbnails`; noticing changes made
  elsewhere. **Done when** an edit over SSH shows up by itself, once, and a listing of ten thousand files is quick.
- **[S] [decision] Links out of the roots.** Installers link `mainsail.cfg` and KAMP's macros into `config` from folders
  beside it, and those links are refused. Recommended: `[files] linked`, a list of folders such links may lead to,
  read only, empty by default, with the refusal naming the setting. **Done when** the owner has chosen and it is filed
  as work.
- **[S] Uploads of `.ufp` packages.** Cura's format, unpacked into its G-code and picture as Moonraker does. **Done
  when** one uploaded from Cura is listed as a G-code file.
- **[S] A log behind `moonraker.log`.** The route answers 404, since `tillerd` writes no file. **Done when** it serves
  the journal's lines of `tillerd`, or a bounded file where there is no journal.
- **[S] Klipper's folders from Klipper.** `info` names its source and its log; `[files]`
  assumes `~/klipper` and `logs/klippy.log`. **Done when** an installation elsewhere works unconfigured.
- **[S] The store after a full disk.** After one failed read or write `redb` refuses everything until it is opened again,
  so nothing is saved until `tillerd` restarts. **Done when** saving works again by itself once there is room.
- **[S] Telling clients about a restore.** Connected apps, and components that remember what they read, go on with the
  old settings. **Done when** a restore makes both read again.
- **[M] History.** Every job with its metadata, totals, reset,
  `notify_history_changed`; a job cut off by a crash is closed at the next start. **Done when** a simulated print
  is listed with its duration, filament and outcome.
- **[M] [needs: history] The job queue.** `server.job_queue.*`, transition delay, pausing, loading the next print.
  **Done when** three queued files print one after another in the simulator.
- **[S] Temperature and console stores.** `server.temperature_store` and
  `server.gcode_store`, sized by configuration. **Done when** a client that just connected draws twenty minutes of
  curve.
- **[M] Uploads from slicers that speak OctoPrint.** `/api/version`, `/api/files/local`,
  `/api/job`, `/api/printer`. **Done when** PrusaSlicer's test button is green and its upload starts.
- **[M] Cancelling one object.** Add object definitions to files whose slicer left only
  comments, streamed. **Done when** a Cura file without labels can have one object cancelled.
- **[S] Mainsail against `tillerd`.** It asks for `machine.*` and
  `server.database.list` when it starts, so it has never been tried. **Done when** it loads and stays connected
  through a simulated print.
- **[S] Metadata against real files.** Only OrcaSlicer's own output has been read; the other fixtures were written
  from Moonraker's patterns. Slice one model in each of Cura, PrusaSlicer, SuperSlicer, BambuStudio, Simplify3D,
  ideaMaker, KiriMoto and IceSL. **Done when** each gives what Moonraker gives, or a rule says why not.
- **[L] Time-lapse.** Frames on layer change, `ffmpeg` run as a program, the `timelapse`
  root. **Done when** a simulated print yields a video.

## Purging and Klipper macros

- **[M] First-layer bounds for the macro.** Before starting a print, `tillerd` leaves
  the file's name, bounds and the `[purge]` settings in the macro's variables as `purge.md` describes, and starts the
  print anyway if the macro is not installed. `[purge]` is checked against the macro's own ranges when it is loaded,
  since a value outside them ends the print. **Done when** an unlabelled file is
  purged beside its part.
- **[S] Purging on a real Klipper.** `TILLER_PURGE` has only met our own model of Klipper's checks. Run it in
  Klipper's batch mode, then on a printer with its owner present. **Done when** a line and a blob print cleanly on a
  rectangular bed and on a delta.
- **[M] Parking near the part and an adaptive mesh.** `TILLER_PARK` waits for the last
  degrees close to where the purge starts; `TILLER_MESH` probes only the part's area, over Klipper's own
  adaptive mesh. **Done when** both render safely for the same printers as the purge.
- **[M] Installing the macros.** Put the files in place, add the `[include]`, show the
  one line for `PRINT_START`, notice an older or edited copy, and offer to move from KAMP's settings. **Done
  when** a fresh Klipper configuration purges after two presses.

## The apps

- **[S] A key for the emergency stop on the website.** The desktop app has Shift+Esc, from any field and behind any
  dialog. **Done when** the same key on the website stops the simulator from a text field.
- **[S] Shared words and icons.** The website draws its own copies of `assets/icons`, and page descriptions, a banner's
  words, a slider's hold and the pile of toasts are written once for each app. **Done when** all of them come from
  `tiller-client` or one folder.
- **[S] An API key or a user for each saved printer.** In the desktop app, kept in the system's
  secret store, never in `desktop.toml`. **Done when** a printer that asks for a login is followed after a restart.
- **[S] One window.** A second start of the desktop app raises the open window, and a closed one comes back on macOS.
  **Done when** both hold.
- **[S] The desktop app on Windows and macOS, and with an input method.** CI only builds it for both.
  **Done when** each has been opened, and Japanese typed into a field.
- **[S] A refused jog leaves the printer in relative mode.** `Script::after` in `tiller-client` saves the state,
  sends `G91`, moves and restores; Klipper stops a script at the first refusal, so `G91` stays on and the next typed
  `G1` goes somewhere else. **Done when** a jog refused by the simulator leaves `absolute_coordinates` as it was.
- **[S] Output pins and lights in the session.** `tiller-client` reads fans and heaters but not `output_pin`, `led`
  and their kin. Typed views and actions for them. **Done when** a pin is set and a light coloured in a session test.
- **[L] Dashboard.** Job with thumbnail, progress, layers and times; temperatures with a
  chart, targets and presets; moving and homing; extruder, speed, flow, live Z offset; fans and outputs; macros;
  cameras. Laid out by its owner. In both. **Done when** a print can be started, tuned, paused and cancelled from
  it alone.
- **[M] Console.** Coloured output, history, completion from `gcode/help`, filters. In both.
  **Done when** a macro is found by typing part of it.
- **[L] [needs: the file manager's metadata] Files.** Folders, sorting, columns, search, thumbnails, upload by
  dropping, move, rename, delete, print, add to the queue; the configuration files with an editor that knows
  Klipper's syntax. In both. **Done when** `printer.cfg` can be edited and Klipper restarted from it.
- **[M] [needs: history] History and statistics.** The list, its filters, totals, charts, reprinting.
  In both. **Done when** the last month's filament is one look away.
- **[M] [needs: the job queue] Queue.** Adding, ordering, counts, pausing. In both. **Done when** the
  order can be changed by dragging and by keyboard.
- **[M] Bed mesh.** A surface that turns, a flat map, numbers, profiles, calibrating. In
  both. **Done when** a corner that is too low is seen without reading a number.
- **[L] G-code viewer.** Toolpaths by layer, coloured by feature, speed or tool,
  following the print. Decoded once in `tiller-gcode`. In both. **Done when** a 100 MB file opens without the
  window freezing.
- **[M] [needs: webcams] Cameras.** MJPEG, snapshots and WebRTC, rotation, several at once. In both.
  **Done when** a camera is seen on the dashboard and full size.
- **[M] Machine.** Load, versions, services, devices, logs, updates, endstops. In
  both. **Done when** an update can be read about, started and followed.
- **[M] Settings and themes.** Choose, import and edit a theme, presets, units, what is
  confirmed, the dashboard's layout; kept on the server so every app agrees. In both. **Done when** a theme picked
  in one app is offered in the other.
- **[M] Several printers.** Switching, an overview of all, finding them on the network. In
  both. **Done when** two simulated printers are watched side by side.
- **[M] Notifications and the tray.** Finished, failed, paused, filament out; the
  tray with progress. On Linux, Windows and macOS. **Done when** a finished print is announced with the window
  closed.
- **[M] Install the website as an app.** A manifest, icons, an offline page. **Done
  when** a phone opens it from its home screen without a browser bar.

## The phone apps

- **[L] The native boundary.** `tiller-mobile` lists the pages. Export a
  printer to connect to, snapshots of what is shown, every action, and a callback when something changed.
  **Done when** a test drives a simulated print through the exported functions alone.
- **[L] [needs: the native boundary] The iOS app.** SwiftUI, built from Linux with xtool: printers, dashboard,
  files, console, cameras, the emergency stop. **Done when** it installs on a phone and runs a simulated print.
- **[L] [needs: the native boundary] The Android app.** The same in Compose. **Done when** a release APK runs a
  simulated print in the emulator.
- **[M] [needs: the iOS app, the Android app] A print on the lock screen.** A Live Activity on iOS, an ongoing
  notification on Android. **Done when** progress is seen without unlocking.
- **[M] [decision] Pushes while the app is closed.** They need a relay that holds Apple's and Google's keys.
  Recommended: `tillerd` posts to an `ntfy`-compatible address of the owner's choosing first, and a relay of our
  own later. **Done when** the owner has chosen and it is filed as work.

## Host and safety

- **[M] Signing in from the apps.** `access.*` is served, but no app has a page for it. The website asks `access.info`
  over HTTP first, since a browser cannot tell a refused WebSocket from a server that is away; tokens are renewed before
  they end. Users, passwords and the API key are managed there too. In both. **Done when** a printer with
  `force_logins` is used from both apps, and signing out ends every open window.
- **[S] [decision] Pictures for Mainsail users outside the trusted networks.** `tillerd` wants admission for pictures
  under `/server/files`, which Moonraker gives to anyone, so a signed-in Mainsail shows none there. Recommended: keep it
  so. **Done when** the owner has chosen.
- **[S] Signing in on a slow host.** Argon2 takes 19 MiB and two passes. **Done when** it has been timed on a Raspberry
  Pi 3 during a print.
- **[S] The host on a real computer.** The polkit rule, CAN queries, cameras and a Pi's throttling have only met
  pretenders. **Done when**, with the owner present, an installed `tillerd` restarts Klipper, reboots and lists a CAN
  board.
- **[S] Another printer on the same host.** Only the connected Klipper's print is known, so `klipper-2` may be restarted
  while it prints. **Done when** such a restart is refused, or asked about.
- **[M] Webcams.** `server.webcams.*`, from configuration and from clients. **Done when**
  Mainsail's camera page works against it.
- **[M] Power devices.** GPIO, Klipper pins, HTTP, Tasmota, Shelly, Home Assistant, MQTT; off
  after a print, on before one, locked while printing. **Done when** a pretend relay follows a simulated print.
- **[L] Updates.** Klipper and other Git repositories, system packages, tiller itself; shown
  before they are run, rolled back when they fail. **Done when** a repository goes forward and back in a test.
- **[M] Announcements, extensions and agents.** `server.announcements.*`,
  `server.extensions.*`, remote methods (`shutdown_machine` and
  `reboot_machine` among them), `connection.send_event`. **Done when** KlipperScreen and an agent run
  against it.
- **[S] A home proxy's own certificate authority.** `tiller-link` trusts only the public ones, so a printer behind a
  proxy with a certificate of its owner's making is refused. **Done when** an authority added in an app's settings
  lets that printer in and no other.
- **[S] Being found.** mDNS as `_moonraker._tcp`, so apps list the printer. **Done when** the
  desktop app offers it without an address typed.

## Other services

- **[M] [needs: history] Spoolman.** The active spool, use reported by length, the proxy, a picker in the apps.
  **Done when** a simulated print takes its filament off a spool.
- **[M] Notices.** Webhooks, ntfy, Discord, Telegram, Matrix and e-mail on print
  events, with a camera picture. **Done when** each is tested against a pretend service.
- **[M] MQTT.** Status out, API in, Home Assistant discovery. **Done when** a broker in
  a test sees a print.
- **[S] Sensors and lights.** `server.sensors.*` and WLED. **Done when** a pretend strip
  follows a print's state.

## Coming from Moonraker

- **[M] [needs: history, webcams] Bring everything along.** `tillerd import` reads history, database, webcams and
  users from a running Moonraker over its API, and turns `moonraker.conf` into `tiller.toml`, saying what it
  could not carry. **Done when** a recorded Moonraker is imported twice with the same result.
- **[S] Klipper's side of the setup.** Say in words what `printer.cfg` lacks
  (`virtual_sdcard`, `pause_resume`, `display_status`) and offer to add it. **Done when** a bare configuration is
  explained.

## Shipping

- **[S] Packages on `aarch64`, and a first release.** All six `x86_64` packages build and install; `packages.yml` is the
  only place `arm64` can be built. **Done when** a run of it is green on every distribution and both architectures, and
  a tag has produced a release with all of them.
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
