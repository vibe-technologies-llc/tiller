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

- **[S] Metadata against real files.** Only OrcaSlicer's own output has been read; the other fixtures were written
  from Moonraker's patterns. Slice one model in each of Cura, PrusaSlicer, SuperSlicer, BambuStudio, Simplify3D,
  ideaMaker, KiriMoto and IceSL. **Done when** each gives what Moonraker gives, or a rule says why not.
- **[S] A camera's program may keep its group's priority.** The kernel takes one write to any `/proc/<pid>/autogroup` in
  100 ms from a process without privilege and answers the next with `EAGAIN`, which `child.rs` only logs. So of
  `rpicam-vid` and `ffmpeg`, started one after the other, the second competes as a group of the usual priority. **Done when**
  every program's group is at the lowest priority however closely they start, and a test reads two from `/proc`.
- **[S] The time-lapse of the real ffmpeg on a starved machine.** `a_print_filmed_by_the_real_ffmpeg_plays_in_a_browser`
  runs at the usual priority, and beside 6 busy processes a core with other builds on top (load 45 to 60 on 16 cores) 3 of
  94 runs still ran into its 20 s wait for an event or nextest's 30 s. **Done when** it passes 50 times in a row beside 6 busy
  processes a core, or what it waits for is found and shortened.
- **[S] Our cameras on real hardware.** `tillerd`'s own cameras have met ffmpeg's test picture, VAAPI on one AMD chip and
  a pretend network camera. **Done when**, with the owner present, a USB camera with its controls, a Raspberry Pi's
  camera and the encoder of its board are watched as pictures and as video, and NVENC and Quick Sync where there is one.
- **[S] Time-lapse on a real Klipper.** `TIMELAPSE_TAKE_FRAME` has only met our own model of Klipper's checks. Run it in Klipper's batch
  mode, then on a printer with its owner present and a real camera. **Done when** a parked print has a frame at every layer with the nozzle in
  its place, and stopping `tillerd` in the middle costs only frames.

## Purging and Klipper macros

- **[S] Cura's brim when nobody chose one.** Cura writes only the settings that were changed, and a brim is what it makes
  by default, under the name of a skirt, so such a brim may be taken for a skirt. **Done when** a file of Cura's own with an
  untouched profile has been looked at and its brim is within the bounds.
- **[S] Purging on a real Klipper.** `TILLER_PURGE`, `TILLER_PARK` and `TILLER_MESH` have only met our own model of
  Klipper's checks. Run them in Klipper's batch mode, then on a printer with its owner present. **Done when** a mesh, a
  park, a line and a blob work cleanly on a rectangular bed and on a delta.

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
- **[M] [needs: Settings and themes] The dashboard laid out by its owner.** Which cards, in what order and how wide, and
  temperature presets that set several heaters with one press. In both. **Done when** a card moved and a preset saved in
  one app are there in the other.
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
- **[S] [needs: The G-code editor] A macro tried out from an editor.** `tillerd` tries a macro out and answers with what it comes out as
  and what the checks find (`tiller.macros.try_out`), but no app asks yet. The website's editor asks it; beside a
  stock Moonraker it checks the text only as it stands and says so. **Done when** a macro whose `G1 Z` comes out past the
  end of the axis is told in both apps.
- **[S] A macro without `G28` that leaves the axis.** The checks say nothing of `G90` and `G1 Z255` in a macro that does not home first,
  since an offset may be in force, although a macro that parks seldom homes. **Done when** it is told as possible,
  and our own macros still have nothing told of them.
- **[S] Everything a check found, in the apps.** The question before a print names the three worst; the rest, with the
  explanations, is only in the answer to `tiller.files.check`. **Done when** a file's own page or menu shows it all in both.
- **[L] Configuration files.** The files page lists, uploads, renames and deletes them; opening one gets an editor that knows
  Klipper's syntax, and offers to restart Klipper after saving. A file changed by somebody else meanwhile is not written
  over unasked. In both. **Done when** `printer.cfg` can be edited and Klipper restarted from it.
- **[S] Who queued a job.** The server knows it and hands it to the history, but the shape of a queued job is Moonraker's and has no
  field for it, so it needs a call of our own. In both. **Done when** the queue page names the person beside each print.
- **[S] A bed measurement begun elsewhere.** The bed mesh page counts the points only of a measurement pressed in the same app.
  One from a macro, a print or another app is silent until its mesh is there. **Done when** its points are counted too,
  and a probe used for something else is not taken for one.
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
- **[M] Settings and themes.** Choose, import and edit a theme, presets, units, what is
  confirmed; kept on the server so every app agrees. In both. **Done when** a theme picked
  in one app is offered in the other.
- **[S] A printer that moved.** The desktop app keeps the IP address it found a printer under, and a router may give that to another. The
  `uuid` in the announcement tells it again. **Done when** a saved printer announced under a new address is offered as the same one,
  and never changed without a press.
- **[M] Several printers.** Switching, an overview of all. In both. **Done when** two simulated printers are watched side by side.
- **[M] Notifications and the tray.** Finished, failed, paused, filament out; the
  tray with progress. On Linux, Windows and macOS. **Done when** a finished print is announced with the window
  closed.
- **[M] [needs: Several printers] An assistant at any printer.** An assistant reads and asks only for the printer open in the
  window, since only that one is followed. **Done when** it reads one of two simulated printers while the other is shown, and
  a question about it names it and can be allowed without switching.
- **[S] [needs: Checking G-code before it runs] An assistant checks a file.** It can have a line explained, not a file checked.
  **Done when** a tool of `tiller mcp` gives what the check finds in a simulated printer's file, with the lines.
- **[M] Install the website as an app.** A manifest, icons, an offline page. **Done
  when** a phone opens it from its home screen without a browser bar.

## The phone apps

- **[M] The other pages through the native boundary.** `tiller-mobile` exports the dashboard, the console and their
  actions. Files, history, the queue, the mesh, cameras, the machine and the temperature curves follow as
  `tiller-client` learns them. **Done when** no page of `Page::ALL` lacks a snapshot.
- **[S] A user's login through the native boundary.** A connection takes an API key or a token, not a name and a
  password. **Done when** a printer that asks for a login is followed by one.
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
  from a server that is away. **Done when** a printer with `force_logins` is used from each app, its print's picture shown, and signing out ends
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
- **[S] Signing in on a slow host.** Argon2 takes 19 MiB and two passes. **Done when** it has been timed on a Raspberry
  Pi 3 during a print.
- **[S] The host on a real computer.** The polkit rule, CAN queries, cameras and a Pi's throttling have only met
  pretenders. **Done when**, with the owner present, an installed `tillerd` restarts Klipper, rolls its log over, reboots and
  lists a CAN board.
- **[M] Streamers' cameras where a login is needed.** A path of `[cameras.paths]` takes a one-shot or an access token, but an
  `<img>` at the stored address brings neither, so with forced logins only our own cameras are seen. A camera token (`cameras.md`)
  cannot simply stand in such an address: a relative one may lead to nginx on port 80 rather than to us, which would then read
  the token. Whole addresses have to be told first, per asker, and taken back when a client writes them. **Done when** a
  signed-in user sees a pretend streamer's camera where logins are forced, and no longer after signing out.
- **[S] Power devices on real hardware.** Shelly, Tasmota, Home Assistant and pins have only met pretenders. Open: whether a Shelly told
  `on` forgets a `timer` still running, what a pin does when `tillerd` ends on a Raspberry Pi 4 and 5, and whether the names of
  its chips are the documented ones. **Done when**, with the owner present, a plug and a relay on a pin each follow a print and
  `docs/power.md` says what a pin does.
- **[M] Updates in the apps.** `tillerd` updates (`updates.md`), and only other clients show it. On the Machine page of both apps: every updater with
  its version and what is new, the commits to read before a press, dirty and diverged told in words, forward, back, both recoveries with what
  `tiller.updates.recovery` says is thrown away in the question, all of them asked about, and the steps followed as they come
  (`notify_update_response`, `notify_update_refreshed`, which the session passes over today). Against a stock Moonraker too, which has no such question.
  **Done when** both apps bring a repository of a test forward and back and show a step that failed.
- **[M] [decision] Rights to install packages of the system.** They are listed and not installed: the unit has `NoNewPrivileges`, and the polkit rule
  allows nothing of PackageKit's. Recommended: a second rule the owner copies into place by hand, allowing `org.freedesktop.packagekit.system-update` and
  `system-sources-refresh` to `tillerd@<user>` alone, and `UpdatePackages` with only trusted ones. It installs signed updates of configured sources and nothing
  else, unlike a line in `sudoers`. Against it: whoever may use the printer could then restart services of the computer and fill its disk.
  **Done when** the owner has ruled, and `updates.md` says so or `tillerd` installs what it lists, in a test with a pretender.
- **[M] [needs: Rights to install packages of the system] tiller updating itself.** There is no release that a download could be checked against, so `machine.update.moonraker` is
  refused. Needs signed releases, the key in the program, and a package that is handed to the package manager; an owner's own package source needs only
  the rights. **Done when** a pretend release with a good signature goes in, and one with a bad one does not.
- **[S] Repositories out of `moonraker.conf`.** `tillerd import` says that `[update_manager <name>]` does not come over, although those of the type
  `git_repo` with `path`, `virtualenv`, `requirements` and `managed_services` have a counterpart in `[repository.<name>]`. **Done when** one is carried, and one of the type
  `web` or `zip` is told.
- **[S] Updates on a real computer.** `git` has met repositories in a folder of a test; `pip`, `apt-get` and PackageKit only pretenders. Open: how long a look and an update of
  Klipper take on a Raspberry Pi 3 with a slow card, a package that is built there under the unit's hardening, and Fedora's and Arch's PackageKit. **Done when**, with the owner
  present, Klipper goes forward and back on a Raspberry Pi.
- **[S] A home proxy's own certificate authority.** `tiller-link` trusts only the public ones, so a printer behind a
  proxy with a certificate of its owner's making is refused. **Done when** an authority added in an app's settings
  lets that printer in and no other.
- **[S] Being found in a real home.** `tillerd` announces itself and the desktop app lists it (`server.md`, "Being found"), tried only
  between two programs in a network of their own. Open: beside Avahi on a Raspberry Pi, over Wi-Fi, from Windows and macOS with their firewalls,
  a stock Moonraker in the list, and an app for phones that looks for `_moonraker._tcp`. **Done when**, with the owner present, each
  finds the printer and the computer keeps its own name.

## Other services

- **[M] Spools in our apps.** `tillerd` speaks to Spoolman already (`spoolman.md`); what is missing is the picker in both apps: the
  active spool with its colour, material and what is left, a list to choose from and to search, none, what is not reported yet,
  and that Spoolman is away. It works against a stock Moonraker too, so it uses the proxy with `use_v2_response` and follows
  `notify_active_spool_set` and `notify_spoolman_status_changed`, which the session passes over today.
  **Done when** both apps choose, change and take away a spool against a pretend Spoolman.
- **[S] A real Spoolman.** Only pretenders have been tried, with the real Mainsail before them. **Done when**, with the owner present, a print through
  `tillerd` lowers a spool by what the file says, with Spoolman restarted in its middle.
- **[M] A page for notices.** `tillerd` tells phones already (`server.md`, "Notices"); what is missing is the page in both apps:
  one press that sets ntfy up and shows its QR code, one for Android (`ntfy://`) and one for iPhone (`https://`), with the warnings
  in the answer and what to install first; then the list, everything a receiver can choose, adding the other services, and
  a test with its outcome. The topic is shown only then and never again, and the page says so. **Done when** both apps set a
  receiver up, change, test and remove it against a pretend server.
- **[M] MQTT.** Status out, API in, Home Assistant discovery, and power devices and sensors with `type = "mqtt"`, which are refused as not built. **Done when** a broker in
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
- **[S] Sensors in our apps.** `tillerd` reads them (`sensors.md`), and only other clients show them. Their values and curves among the
  temperatures of both apps, against a stock Moonraker too, from `server.sensors.*` and `notify_sensor_update`, which the session passes
  over today. **Done when** both apps show a pretend sensor with its unit and its curve.
- **[S] Sensors in the history.** Moonraker's `history_field_*`: what a print drew in kWh, the warmest the enclosure got. **Done
  when** Mainsail's history shows a pretend meter's use for each job.

## Coming from Moonraker

- **[S] JSON notifiers of Moonraker.** `tillerd import` names a `[notifier]` that posts JSON and does not carry it, since Apprise's fields
  are not ours (`notices.md` for the owner lists ours). **Done when** one becomes a receiver that sends the fields Apprise sends.
- **[S] A real Moonraker.** `tillerd import` has only met a recorded one, written from Moonraker's documentation. **Done when**, with the
  owner present, a copy of a printer's `printer_data` with its own Moonraker is brought over and Mainsail shows its history, settings and
  cameras as before.
- **[S] When a file was last printed, from brought history.** Mainsail marks files by their last print, which a file's record learns only from
  prints `tillerd` followed (`gcodes/record.rs`, `last_job`). A file read for the first time could look into the history for it, by name and by
  the time it was changed. **Done when** a file that only an imported print knows shows that print's time and status.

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
