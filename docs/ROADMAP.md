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
what has to land first. `[deferred]` marks what is wanted one day and not worked on until the owner says so. Sections are in the order to work through them, and so are the entries in one.

## Foundations

- **[S] Printer endpoints on a real Klipper.** Only the simulator has been tried. **Done when**, with the owner present,
  Mainsail and KlipperScreen run a print through `tillerd`, and
  "upload and print" prints from OrcaSlicer, PrusaSlicer and Cura.
- **[S] Keep the prior subscription when Klipper leaves mid-call.** `printer.objects.subscribe` calls `start_over()` before
  awaiting Klipper, so a disconnect during the await kills the earlier subscription instead of leaving it in place (`server.md`).
  **Done when** the previous follower stays alive if Klipper drops while a new subscription is in flight, covered by a test.
- **[S] Per-strip errors in batch WLED calls.** `wled.rs` records `strip_not_found` per strip, but a controller error aborts the
  whole batch instead of reporting the failure for that strip alone. **Done when** a failing strip returns its own error beside
  the strips that succeeded.

- **[L] [deferred] Our own in place of Klipper.** Motion planning, heaters, the boards' protocol and G-code in Rust, behind
  the seam `.claude/rules/firmware.md` describes, so that a printer runs without Klipper. Deferred: nothing of it is begun, and no
  choice elsewhere is made for its sake. Klipper stays supported beside it. **Done when** the owner has taken it up and it is broken
  down into entries of its own.

## Files and jobs

- **[S] Metadata and thumbnails out of a slicer's own window.** OrcaSlicer, PrusaSlicer, SuperSlicer, BambuStudio, CuraEngine and Kiri:Moto have been read as run from
  the command line, which draws no thumbnail. Simplify3D, ideaMaker and IceSL want a payment or a licence accepted. **Done when**, with files the owner has or
  makes, each gives what Moonraker gives, thumbnails too, or a rule says why not.
- **[S] The time-lapse of the real ffmpeg on a starved machine.** `a_print_filmed_by_the_real_ffmpeg_plays_in_a_browser`
  runs at the usual priority, and beside 6 busy processes a core with other builds on top (load 45 to 60 on 16 cores) 3 of
  94 runs still ran into its 20 s wait for an event or nextest's 30 s. **Done when** it passes 50 times in a row beside 6 busy
  processes a core, or what it waits for is found and shortened.
- **[S] Our cameras on real hardware.** `tillerd`'s own cameras have met ffmpeg's test picture, VAAPI on one AMD chip and
  a pretend network camera. Also fix `raspberry_pi.rs` passing `RPICAM_VID` as the label when running `rpicam-hello`, and
  populate formats/controls for `CameraSource::RaspberryPi` in `tiller.cameras.options` if supported. **Done when**, with the owner present, a USB camera with its controls, a Raspberry Pi's
  camera and the encoder of its board are watched as pictures and as video, and NVENC and Quick Sync where there is one.
- **[S] Time-lapse on a real Klipper.** `TIMELAPSE_TAKE_FRAME` has only met our own model of Klipper's checks. Run it in Klipper's batch
  mode, then on a printer with its owner present and a real camera. **Done when** a parked print has a frame at every layer with the nozzle in
  its place, and stopping `tillerd` in the middle costs only frames.

## Purging and Klipper macros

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
- **[S] The desktop app on Windows and macOS, and with an input method.** CI opens its window on both and no more.
  **Done when** on each a second start has raised its window, a closed one has come back from macOS's
  dock, and Japanese was typed into a field.
- **[S] Keys in a real secret store.** The Secret Service code has only met the desktop skill's pretender, the one for
  the Keychain and the Credential Manager has only been compiled. **Done when**, with the owner present, a printer that
  asks for a login is followed after a restart on GNOME, KDE, Windows and macOS, and a dismissed prompt is told in words.
- **[S] The console above an iPhone's keyboard, seen on one.** The shell follows `visualViewport` (`web.md`), tried only with a
  pretended one in Firefox. **Done when**, with the owner present, an iPhone in Safari shows the console's line with its newest
  lines and the stop above the open keyboard, also after the page was dragged, a temperature field low on the dashboard stays in
  sight, closing the keyboard gives the whole page back, and pinching does not squeeze it.
- **[S] The website's editor on real phones.** Only a headless Firefox with a pretended finger has been tried. **Done when**, with the owner
  present, a line is typed, corrected and pasted in Chrome on Android and in Safari on an iPhone, with their keyboards' suggestions and a
  language that is composed, and a screen reader tells the line, the suggestions and the mistakes.
- **[S] The editor's mouse menu in real browsers.** A right press lays the field under the pointer (`web.md`), checked only in a headless
  Firefox, which opens no menu. **Done when** Cut, Copy, Paste and Select all have been chosen from the menu in Firefox and Chrome, on
  Windows too, and the menu key opens it at the caret.
- **[S] The viewer on real files and phones.** Only made-up files, a headless Firefox and one desktop computer have been tried. **Done when**, with
  the owner present, a large file of a slicer of theirs has been turned in a phone's browser, Safari's too, and what stutters is mended.
- **[S] The website's cameras in other browsers.** Only a headless Firefox has watched them. **Done when**, with the owner present, a
  camera was watched as video in Chrome, in Safari on a Mac and on an iPhone, which has only `ManagedMediaSource`, and as
  pictures on an iPhone older than that, and an HLS camera behind a forced login in Safari.
- **[S] The desktop app's cameras elsewhere.** They were seen on Linux alone, with video from VAAPI and x264. **Done when** video from OpenH264
  and from the encoder of a Pi is watched, and the page is seen on Windows and macOS.
- **[S] WebRTC at real streamers.** It has only met a pretend streamer and Firefox. **Done when**, with the owner present, a real camera-streamer,
  go2rtc and MediaMTX are watched in Firefox, Chrome, Safari and the desktop app, also on Windows and macOS, and through a named path.
- **[M] [deferred] More of WebRTC.** Janus, a STUN or TURN server the owner names for watching from outside, and Mainsail's own clients for go2rtc (a
  WebSocket) and MediaMTX (`OPTIONS` and `PATCH`) through a named path. Until somebody asks: single pictures are shown instead.
- **[S] The settings at a real Moonraker.** Themes, presets and units, and taking over the presets of Mainsail and Fluidd, have only met
  `tillerd`'s database and a scripted one. **Done when**, with the owner present, a theme and a preset kept in one app are there in the
  other at a stock Moonraker, and the presets of a Mainsail and a Fluidd in use are read right.
- **[S] The tray and the notifications on real desktops.** The desktop app has only met a pretend tray on Linux, and its code for Windows and macOS has never run. **Done
  when**, with the owner present, KDE, GNOME with and without its extension, Windows and macOS each show the icon with its progress, announce a finished print with the window
  closed, and open the window from the notification. KDE and GNOME also start it in the tray at login, with a printer whose key is in
  the secret store asking for nothing until the window opens. On macOS that needs the app out of its disk image.
- **[S] The website on real home screens.** Its manifest, icons and offline page have only met a headless Firefox. Open: whether Android's Chrome
  installs it over plain `http://` or makes a shortcut that keeps its bar; whether an iPhone's status bar stays readable with a theme unlike the
  phone's own light or dark; and whether the stop and the bottom bar clear the notch and the home bar both ways up. **Done when**, with the owner present, an
  iPhone and an Android phone open it from the home screen without a browser bar, at home and behind Cloudflare Access, and `web.md` says what was seen.

## The phone apps

- **[S] [decision] Setting up Klipper on a phone.** `PrinterAction::SetUp` is refused there, since `/setup` is no page of `Page::ALL`. Recommended: leave it to the website, which any
  phone opens, and say so in the app. **Done when** the owner has ruled and `mobile.md` says so, or it is filed as work.
- **[S] The iOS app seen on an iPhone.** It is built and its logic tested on Linux, and nobody has seen it run. **Done when**, with the owner present, it is installed
  (the `ios` skill), a printer is added with the local network allowed and refused, a print is started, paused and cancelled, one press stops from every page with a question
  or the keyboard open and right before going home, typed text outlives the app, and what was wrong is fixed or filed.
- **[S] [needs: The iOS app seen on an iPhone] The iOS app on an iPad and with VoiceOver.** **Done when** every page is used once by ear and once in a split
  window, with the stop reachable in both.
- **[M] Queue and history on iOS.** The boundary has both. **Done when** a job is queued, moved and started, and a past print is opened and printed again.
- **[L] The other pages on iOS.** Files as a whole, machine, settings, mesh, time-lapse, viewer, moving pictures, one unit each, after Android's. **Done when** both apps have the same pages.
- **[S] The Swift tests in CI.** `ios/build.sh test` runs by hand only. **Done when** a push that breaks it fails.
- **[S] The Android app on a real phone.** Only an emulator has run it, with one printer. **Done when**, with the owner present, it is installed on an arm64 phone,
  follows a print at home, and the stop is reached with the keyboard open and with TalkBack.
- **[S] Android's untried corners.** The picker for a certificate authority, renaming, deleting, a new folder, searching and two printers at once are built and
  have never been pressed. **Done when** each has been in the emulator.
- **[S] The phones and the owner's units.** Temperatures and dials come from `tiller-mobile` in °C, whatever is set, and
  `PrinterArea::TemperatureCurves` omits `Topic::Units` so unit changes do not refresh curves. **Done when** temperatures,
  dials and curves all follow the setting.
- **[S] Dashboard cards, sensor curves and live questions on both phones.** `DashboardPage` drops `PrinterCard::Spool`,
  `LightsCard` omits `ShownLight.channels` and `leds`, `TemperaturesCard` and `Curves` ignore `temperature_curves().traces`,
  and `Showing` ignores `PrinterArea::Questions` so provisional confirmation sheets never update when a file check finishes.
  **Done when** Android and iOS render the spool card, light controls, sensor spark lines and refreshed check questions.
- **[M] The rest of `tiller-mobile` for settings, history and the console.** Expose `OfferedPreset`, `OwnTest` and `OwnTestForm`,
  `Arranging` and `dashboard_as_seen`, `PriceForm`, `ThemeChoice::One`, and console suggestions, history and filters
  (`CommandLine`, `Vocabulary`, `ConsoleFilters`) across the boundary. **Done when** `tiller-mobile` offers them with tests
  and the phone settings, history and console pages can build on them.
- **[M] Queue and history on Android.** The boundary has both. **Done when** a job is queued, moved and started, and a past print is opened and printed again.
- **[M] Files on Android, the rest.** Uploading from the phone, downloading, moving, choosing several. **Done when** a file shared from another app is uploaded and printed.
- **[M] The machine and updates on Android.** **Done when** a service is restarted and an update runs against the simulator.
- **[M] Settings on Android.** Themes, presets, notices, spools, arranging the dashboard. **Done when** each is changed there and seen on the website.
- **[M] The mesh and time-lapse on Android.** **Done when** a mesh is drawn and a film is played.
- **[M] The viewer on Android.** The boundary paints already. **Done when** a file is turned and followed during a print.
- **[M] Moving pictures on Android.** Cameras show stills there. **Done when** one is watched as video, and as stills where that fails.
- **[S] The console on Android, the rest.** Suggestions, earlier commands, filters. **Done when** a macro is completed and an earlier command sent again.
- **[L] Live Activities.** A print on the lock screen, in the Dynamic Island in all its sizes, in StandBy and
  on a paired watch: picture, progress, layer, time left, temperatures, why it paused. Pause and resume there, through app
  intents; cancelling and the emergency stop open the app, where the one is asked about and the other is not pressed by a
  pocket. The time left and the bar run on by themselves between updates, and one that heard nothing for long says so
  instead of showing old numbers as new. It is brought up to date whenever the app is open or the system lets it run in the
  background, never by a push (`mobile.md`), and what the app cannot know in time comes through a notice (`server.md`). The system ends one
  after eight hours, so opening the app during a longer print starts the next. **Done when** a simulated print is followed on a
  locked phone, one that was paused while the phone slept never shows as running on time for longer than it can know, and
  opening the app puts it right at once.
- **[M] Live Updates.** The same on Android: an ongoing notification with the system's progress style
  where there is one, asked to be promoted to the status bar and the lock screen, an ordinary one on older phones. A foreground
  service holds the connection while a print is on, so it needs no push service and stays exact. **Done when**
  a simulated print is followed on the emulator's locked screen.
- **[S] Installing it with a free Apple account.** Anyone builds or takes the app from a release and signs it
  as themselves, with an identifier of their own, for nothing. An unsigned package on each release, and `docs/phone.md` on
  signing, on renewing it before it lapses and on what a free account cannot do. **Done when** somebody other than the author
  has installed it by that page alone.
- **[M] Widgets on the home screen.** Small, medium, large and those of the lock screen: the print with its
  picture, progress and time left, temperatures, the last camera picture, several printers at once; which printer and what to
  show is chosen on the widget itself. Pause and resume on it, whatever is asked about opens the app. In the tinted and clear
  looks too. The system decides how often a widget is refreshed, so the bar and the time left run on by themselves and its
  age is shown. Controls for the Control Center. **Done when** each size shows a simulated print, idle, paused and out of reach.
- **[L] Siri and Shortcuts.** App Intents for what a person says: how the print is doing, how long it takes, how
  warm it is, pause, resume, preheat, start a file by its name, show the camera. Printers, files and prints as entities, found
  by Spotlight and by what is on screen. They work in Shortcuts and with Siri as it is on every phone, and are offered as
  tools to Siri AI of iOS 27.3 with a skill that joins several of them; where that is missing nothing else is. **What an intent
  does obeys `safety.md`**: starting, cancelling and heating are confirmed by the system's own question, naming the printer
  and the file, and want an unlocked phone; a skill's text is guidance and guards nothing. Entities say nothing of a print on a
  locked phone unless its owner allows it. **Done when** each is run from Shortcuts against a simulated print, and one that would
  heat does nothing without a yes.
- **[S] Intents known to the system.** Siri, Shortcuts and a widget's choices find intents through
  `Metadata.appintents`, which Xcode writes and xtool on Linux does not. Recommended: a macOS runner makes it from the same
  sources in CI, a check fails when it is older than the intents, and the build from Linux packs it. **Done when** an app built
  on Linux shows its intents in Shortcuts.
- **[M] Android's widgets and tile.** The same widgets, and a tile in the quick settings. **Done when** each
  shows a simulated print on the emulator.

## Host and safety

- **[M] Signing in from the phones.** `Session::sign_in` and `sign_out`, `LoginWall`, `SigningWay` and the words are
  in `tiller-client`, and the desktop app and the website use them. The phones need a login in the place of the page, the refresh token in
  the Keychain or Keystore, and pictures with one-shot tokens. **Done when** a printer with `force_logins` is used from each phone app, its
  print's picture shown, and signing out ends every open window.
- **[M] Home and away on the phones.** `tiller-link` keeps both addresses, changes over and renews, and
  `tiller-client` words it. The phones' boundary takes one address and no pass: it needs both, `PassNews`, a landing by
  the app's own link instead of a loopback port, and the system's word that the network changed. **Done when** a simulated printer is
  followed from home over the pretend Access and back on both phones.
- **[S] Cloudflare for real.** Only a pretend Access has been met, and its Managed OAuth is written from the documentation. Open:
  whether the assertion for an app's token carries `type` `app` and how long it lasts, since `tillerd` ends a connection
  with it; whether Cloudflare passes the bearer on; whether it says when the renewal ends; and how a policy that no longer lets somebody
  in answers a renewal. **Done when**, with the owner present and their account, a printer is reached from outside through a tunnel in
  a browser and in the desktop app, which stays signed in overnight, and `docs/remote.md` matches what the dashboard shows.
- **[S] Signing in on a slow host.** Argon2 takes 19 MiB and two passes. **Done when** it has been timed on a Raspberry
  Pi 3 during a print.
- **[S] The host on a real computer.** The polkit rule, CAN queries, cameras and a Pi's throttling have only met
  pretenders. **Done when**, with the owner present, an installed `tillerd` restarts Klipper, rolls its log over, reboots and
  lists a CAN board.
- **[S] Power devices on real hardware.** Shelly, Tasmota, Home Assistant and pins have only met pretenders. Open: whether a Shelly told
  `on` forgets a `timer` still running, what a pin does when `tillerd` ends on a Raspberry Pi 4 and 5, and whether the names of
  its chips are the documented ones. **Done when**, with the owner present, a plug and a relay on a pin each follow a print and
  `docs/power.md` says what a pin does.
- **[M] [decision] Rights to install packages of the system.** They are listed and not installed: the unit has `NoNewPrivileges`, and the polkit rule
  allows nothing of PackageKit's. Recommended: a second rule the owner copies into place by hand, allowing `org.freedesktop.packagekit.system-update` and
  `system-sources-refresh` to `tillerd@<user>` alone, and `UpdatePackages` with only trusted ones. It installs signed updates of configured sources and nothing
  else, unlike a line in `sudoers`. Against it: whoever may use the printer could then restart services of the computer and fill its disk.
  **Done when** the owner has ruled, and `updates.md` says so or `tillerd` installs what it lists, in a test with a pretender.
- **[M] [needs: Rights to install packages of the system] tiller updating itself.** There is no release that a download could be checked against, so `machine.update.moonraker` is
  refused. Needs signed releases, the key in the program, and a package that is handed to the package manager; an owner's own package source needs only
  the rights. **Done when** a pretend release with a good signature goes in, and one with a bad one does not.
- **[S] Updates on a real computer.** `git` has met repositories in a folder of a test; `pip`, `apt-get` and PackageKit only pretenders. Open: how long a look and an update of
  Klipper take on a Raspberry Pi 3 with a slow card, a package that is built there under the unit's hardening, and Fedora's and Arch's PackageKit. **Done when**, with the owner
  present, Klipper goes forward and back on a Raspberry Pi.
- **[S] Being found in a real home.** `tillerd` announces itself and the desktop app lists it (`server.md`, "Being found"), tried only
  between two programs in a network of their own. Open: beside Avahi on a Raspberry Pi, over Wi-Fi, from Windows and macOS with their firewalls,
  a stock Moonraker in the list, and an app for phones that looks for `_moonraker._tcp`. **Done when**, with the owner present, each
  finds the printer and the computer keeps its own name.

## Other services

- **[S] A real Spoolman.** Only pretenders have been tried, with the real Mainsail before them. **Done when**, with the owner present, a print through
  `tillerd` lowers a spool by what the file says, with Spoolman restarted in its middle.
- **[S] MQTT with a real broker.** `tillerd` has only met the broker of its tests, written from the standard. **Done when**, with the owner present, it is connected to a
  Mosquitto with a login and with TLS under a certificate of its own, Home Assistant shows a print and the camera and forgets a sensor that is gone, and a plug and a meter with Tasmota or
  Zigbee2MQTT are switched and read, with the broker restarted in the middle.
- **[M] Lights on the phones.** The page for lights is in the desktop app and on the website. The phones' boundary has no snapshot and no `PrinterArea` for it,
  nor its drafts and previews. **Done when** a strip is set up, previewed and lit in a colour from a phone, and it follows the print again.
- **[S] Lights on real strips.** They have only met the simulator and a pretend WLED. **Done when**, with the owner present, a strip on Klipper's pins and one on a WLED follow
  a real print with no stutter in it, the order of the colours is right, and a macro's `SET_LED` and WLED's own app are left alone until the next stage.
- **[S] [decision] Smooth animation on Klipper's pins while nothing prints.** What breathes, blinks or runs is shown still there. Recommended: leave it, since each step is a command to
  Klipper and a WLED animates by itself. **Done when** the owner has ruled and `lights.md` says so, or it is filed as work.
- **[S] [deferred] Other lights.** Klipper's `led` and `pca9533`, a WLED on a serial port, lights over MQTT. **Done when** somebody asks for one, and it follows a print like a strip.

## Coming from Moonraker

- **[S] A real Moonraker.** `tillerd import` has only met a recorded one, written from Moonraker's documentation. **Done when**, with the
  owner present, a copy of a printer's `printer_data` with its own Moonraker is brought over and Mainsail shows its history, settings and
  cameras as before.

## Shipping

- **[S] The container on a real host.** The switch has only met a pretend Moonraker and `systemctl`, under rootless Podman, and
  never Docker outside of CI. Nor has a camera been plugged into a computer while it ran, or a Pi's encoder been tried from it. **Done when**,
  with the owner present, a Raspberry Pi with Docker goes beside, instead and back, each across a reboot, with Mainsail and KlipperScreen
  following, and shows a USB camera plugged in after the start.
- **[S] [decision] Where the image is published.** Building it on a Pi takes long, and a registry shows the project's name.
  Recommended: attach it to each release as a file that `docker load` reads, and add a registry later. **Done when** the owner has
  chosen and it is filed as work.
- **[S] A first release.** `packages.yml` builds and tries every package, on both architectures, on Windows and on macOS. **Done when** a tag has produced a release
  with all of them and `SHA256SUMS`.
- **[S] The packages on a real host.** The unit has only run under systemd in a container. **Done when**, with the
  owner present, `tillerd@<user>` serves a printer from an installed package, survives a reboot and an upgrade.
- **[S] The link on macOS.** Its tests run on Windows in CI. For macOS the step is there, and GitHub has had no machine for it yet. **Done when** `macos.yml` is green.
- **[S] On a Pi.** Memory and load of `tillerd` during a print on a Raspberry Pi 3.
  **Done when** the numbers are in the README and lower than Moonraker's.
