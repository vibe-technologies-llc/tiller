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
- **[S] What Klipper lacks, in Moonraker's own field.** Moonraker's `server.info` lists the sections Klipper has not loaded in
  `missing_klippy_requirements`; ours says it only among the warnings (`printer_cfg.rs`). **Done when** `ServerInfo` has the field, filled from the same
  look at Klipper's objects, and a client at `tillerd` reads what it would at Moonraker.
- **[S] `GET /api/currentuser` for OctoPrint's clients.** Moonraker answers it like `/api/login`, and `octoprint_compat.rs` has no such route, so a client
  that asks gets a 404. **Done when** it answers as Moonraker's does, with a test against its shape.

- **[L] [deferred] Our own in place of Klipper.** Motion planning, heaters, the boards' protocol and G-code in Rust, behind
  the seam `.claude/rules/firmware.md` describes, so that a printer runs without Klipper. Deferred: nothing of it is begun, and no
  choice elsewhere is made for its sake. Klipper stays supported beside it. **Done when** the owner has taken it up and it is broken
  down into entries of its own.

## Files and jobs

- **[S] Metadata and thumbnails out of a slicer's own window.** OrcaSlicer, PrusaSlicer, SuperSlicer, BambuStudio, CuraEngine and Kiri:Moto have been read as run from
  the command line, which draws no thumbnail. Simplify3D, ideaMaker and IceSL want a payment or a licence accepted. **Done when**, with files the owner has or
  makes, each gives what Moonraker gives, thumbnails too, or a rule says why not.
- **[S] The phones' camera tests right after a build.** The first run of `tiller-mobile`'s `camera_watch` after a build takes 11 to 12 s, every later one 1.5 s, and at times `video_comes_decoded_no_larger_than_asked_and_stopping_ends_the_stream_at_the_server`
  or `a_protected_printer_is_watched_with_one_shot_tokens` then gives up with "never came: a frame of the video". **Done when** it is known what is slow the first time, and ten first runs in a row pass.
- **[S] The time-lapse of the real ffmpeg on a starved machine.** `a_print_filmed_by_the_real_ffmpeg_plays_in_a_browser`
  runs at the usual priority, and beside 6 busy processes a core with other builds on top (load 45 to 60 on 16 cores) 3 of
  94 runs still ran into its 20 s wait for an event or nextest's 30 s. Most of an idle render there is `Trials::find_out` trying six encoders,
  0.49 s against 0.15 s for the video itself; beside 96 busy processes the whole test takes 5 to 16 s. Naming an encoder in the test
  only steps around that, and a film that tries the chosen encoder alone loses the next one (`timelapse.md`). **Done when** the test, still
  without a chosen encoder, passes 50 times in a row beside 6 busy processes a core.
- **[S] Our cameras on real hardware.** `tillerd`'s own cameras have met ffmpeg's test picture, VAAPI on one AMD chip and
  a pretend network camera. The sizes of a Raspberry Pi's camera are read from a listing of `rpicam-hello` written from memory. **Done when**, with the
  owner present, a USB camera with its controls, a Raspberry Pi's camera in the sizes it is offered and the encoder of its board are watched as pictures and as video, and NVENC and Quick Sync where there is one.
- **[S] Time-lapse on a real Klipper.** `TIMELAPSE_TAKE_FRAME` has run in Klipper's batch mode, never on a printer. **Done when**, with the owner present and a
  real camera, a parked print has a frame at every layer with the nozzle in
  its place, and stopping `tillerd` in the middle costs only frames.

## Purging and Klipper macros

- **[S] Purging on a real Klipper.** `TILLER_PURGE`, `TILLER_PARK` and `TILLER_MESH` have run in Klipper's batch mode, never on a
  printer. **Done when**, with the owner present, a mesh, a park, a line and a blob work cleanly on a rectangular bed and on a
  delta, and a cold nozzle is refused, which batch mode cannot show.

- **[M] Parking on pause and cancel without Mainsail's macros.** Setting Klipper up adds `[pause_resume]` and nothing more, so without `mainsail.cfg` a pause leaves
  the hot nozzle on the part, and a cancel leaves it there with the heaters on. By the owner's ruling we ship macros of our own that lift, park and go back, and on a cancel switch the heaters off. They are offered
  where nobody has defined `PAUSE`, `RESUME` or `CANCEL_PRINT`, never over somebody's own. **Done when** setting Klipper up offers them, `klipper-batch` shows the moves, and a macro already there is left alone.

## The apps

- **[M] Leaving out one part of a running print.** `Action::ExcludeObject` has its question and its refusals in `tiller-client`, and the phones' boundary carries it
  (`ShownPart`), but no app draws it: Mainsail does, and a single part that came loose costs the whole plate here. **Done when** the card of the print lists the parts of a labelled file, with the
  one being printed and those left out, and each can be left out, on the website, the desktop app and both phones.
- **[S] Filament sensors to look at.** `Printer::filament_sensors` feeds only the notice of an empty spool, so nobody sees whether a sensor is on or finds filament
  before a print, nor can switch one off, as Mainsail offers. **Done when** both apps show each sensor's state and switch it with `SET_FILAMENT_SENSOR`.
- **[M] Several files downloaded at once.** With several chosen, Files offers to queue, move and delete them, and a download of one only, though the server
  has `server.files.zip`. **Done when** both apps download a selection as one archive and leave no archive behind on the printer.
- **[L] [deferred] Other languages.** Every word is English and written into the code, mostly in `tiller-client`; Mainsail and Fluidd come in many languages. **Done when** the owner has taken it up
  and it is broken down into entries, beginning with one language and the words of `tiller-client`.
- **[S] A file dropped on Files in the desktop app's navigation.** Held there, a file from another program is told "Upload to G-codes", but letting go at once takes nothing; only holding until
  the page opens and dropping there does. On the website it uploads. **Done when** the desktop app uploads it too, with a test in `ui/shell/tests/dropping.rs`.
- **[S] A real drop on the website.** A driven Firefox tells no `drop`, so drops were made as events sent to the elements. **Done when**, with the owner present, a file from a file manager and a row
  of the files were dropped on a folder, on the page and on Queue in Firefox and in Chrome, and nothing was left behind by a drag that ended outside the window.
- **[S] The website's editor inside a middling window.** With a file open in the editor the page scrolls sideways, by 287 px in a window of 700 px and by 57 px in one of 1050 px.
  At 390 px it fits. **Done when** the page scrolls sideways at no width from 320 px up, only the code within its field.
- **[S] A camera's card in the UI lab that waits.** Once in many captures of the website a camera's card said "The picture does not come" where it otherwise says "Getting the picture".
  **Done when** what the card waits for is over before the lab takes its picture, and ten captures in a row are the same.
- **[S] Our own window edges on real desktops.** They were seen in labwc without a screen, where maximising and going back were pressed. **Done when** the
  window is moved by its header, resized by each edge and tiled on GNOME's and KDE's Wayland, and a file is dropped from their file managers.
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

- **[S] Typed values on an iPhone.** The fields for a step, a length, speed and flow are built and their logic is tested, their views were never seen. **Done when**, with the owner present,
  each is typed in at the largest text and by VoiceOver, and the keyboard, which has no key to end it, goes away and never covers the stop.
- **[S] The iOS app seen on an iPhone.** It is built and its logic tested on Linux, and nobody has seen it run. **Done when**, with the owner present, it is installed
  (the `ios` skill), a printer is added with the local network allowed and refused, a print is started, paused and cancelled, one press stops from every page with a question
  or the keyboard open and right before going home, typed text outlives the app, and what was wrong is fixed or filed.
- **[S] [needs: The iOS app seen on an iPhone] The iOS app on an iPad and with VoiceOver.** **Done when** every page is used once by ear and once in a split
  window, with the stop reachable in both.
- **[L] The other pages on iOS.** Files as a whole, moving pictures, one unit each, after Android's, and the height
  under the finger on the bed mesh. **Done when** both apps have the same pages.
- **[S] The Android app on a real phone.** Only an emulator has run it. **Done when**, with the owner present, it is installed on an arm64 phone,
  follows a print at home, and the stop is reached with the keyboard open and with TalkBack.
- **[S] WebRTC video seen on a phone.** The phones' watch plays WebRTC against the pretend streamer in the tests. In the emulator
  ICE found no way to the streamer, so only the stills it falls back to were seen. **Done when**, with the owner present, a camera of
  go2rtc or MediaMTX moves on an Android phone and on an iPhone.
- **[S] Sharper moving pictures on the phones.** A frame is halved until it fits, so 720p in a view 912 pixels wide is drawn from 640x360. **Done when** a
  picture is never drawn from fewer pixels than its view has while the camera sends more, and what a frame costs on a phone is measured.
- **[L] Live Activities.** A print on the lock screen, in the Dynamic Island in all its sizes, in StandBy and
  on a paired watch: picture, progress, layer, time left, temperatures, why it paused. Pause and resume there, through app
  intents; cancelling and the emergency stop open the app, where the one is asked about and the other is not pressed by a
  pocket. The time left and the bar run on by themselves between updates, and one that heard nothing for long says so
  instead of showing old numbers as new. It is brought up to date whenever the app is open or the system lets it run in the
  background, never by a push (`mobile.md`), and what the app cannot know in time comes through a notice (`server.md`). The system ends one
  after eight hours, so opening the app during a longer print starts the next. **Done when** a simulated print is followed on a
  locked phone, one that was paused while the phone slept never shows as running on time for longer than it can know, and
  opening the app puts it right at once.
- **[S] Live Updates on a real Android phone.** A print is followed and paused from the locked screen of the emulator. Not
  seen: a phone asleep for hours, where the system may hold the connection back, and an Android before 16 with its ordinary
  notification. **Done when**, with the owner present, a long print is followed on a locked phone, and one on an older Android.
- **[M] [decision] A print that starts while the Android app is closed.** It is followed only once the app has seen it, since
  Android lets no app start a foreground service from the background and nothing is pushed (`mobile.md`). Recommended: leave
  it so, and let a notice (`server.md`) say that a print began. **Done when** the owner has ruled.
- **[S] Installing it with a free Apple account.** `docs/phone.md` says how, and `packages.yml` builds the unsigned package on a
  runner with Xcode, which has never run. **Done when** the workflow, started by hand, has built the package, and somebody other
  than the author has installed it by that page alone.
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

- **[M] Home and away in the Android app.** The boundary takes both addresses and the pass, signs in through the app's own link, tells news of the pass and gives the headers for the app's own requests
  (`mobile.md`), but the app passes neither. Open: the address outside, offered and typed; the pass in the secret store; `PrinterCloudflareSignIn` with the browser and an intent for the link; `headers_for_url`
  on every request of `Pictures` and `Transfers`, not followed to another host; `network_changed` from the system; the words of `ShownStanding`. **Done when** in the emulator a simulated
  printer is followed from home over the pretend Access and back, with a picture, a camera and a transfer on the way outside.
- **[M] Home and away in the iOS app.** The same over the same boundary, in `ios/Core` as far as it goes. **Done when** the tests on Linux follow a simulated printer from home over the pretend Access and back,
  with a picture and a transfer on the way outside, and `ios/build.sh` builds the app.
- **[S] Cloudflare for real.** Only a pretend Access has been met, and its Managed OAuth is written from the documentation. Open:
  whether the assertion for an app's token carries `type` `app` and how long it lasts, since `tillerd` ends a connection
  with it; whether Cloudflare passes the bearer on; whether it says when the renewal ends; and how a policy that no longer lets somebody
  in answers a renewal; and whether it registers a phone app's own link to come back to, or only loopback ones, as `CloudflareError::NotRegistered` words it. **Done when**, with the owner present and their account, a printer is reached from outside through a tunnel in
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
- **[M] Lights on the phones.** The boundary has the whole page, drafts and previews too (`mobile.md`, "Lights"), and both apps have a first page that lists the
  strips, turns them on and off and follows the print again, never looked at in the emulator. Open in both: the strip drawn for its real width, colours, parts, scenes, looks and drafts,
  the strips on the dashboard (`ShownDashboard::quick_lights`), `leave_lights` called on leaving and on going to the back, an icon of its own on Android, and a test that
  `read_lights_again` reads after a failure. **Done when** a strip is set up, previewed and lit in a colour from each app, and it follows the print again,
  in light and dark, at a font scale of 2.0 and by a screen reader alone.
- **[S] Lights on real strips.** They have only met the simulator and a pretend WLED. **Done when**, with the owner present, a strip on Klipper's pins and one on a WLED follow
  a real print with no stutter in it, the order of the colours is right, and a macro's `SET_LED` and WLED's own app are left alone until the next stage.
- **[S] [deferred] Other lights.** Klipper's `led` and `pca9533`, a WLED on a serial port, lights over MQTT. **Done when** somebody asks for one, and it follows a print like a strip.

## Coming from Moonraker

- **[S] A real Moonraker.** `tillerd import` has only met a recorded one, written from Moonraker's documentation. **Done when**, with the
  owner present, a copy of a printer's `printer_data` with its own Moonraker is brought over and Mainsail shows its history, settings and
  cameras as before.

- **[S] Importing prints on the website and the phones.** The desktop app's History page brings a Moonraker's prints over through
  `tiller.history.import`; `PrintImport` in `tiller-client` has the form and the words. **Done when** the website and both phones offer it too.

## Shipping

- **[S] A guide to installing `tillerd` from its package.** The README tries it out of the source and `docs/desktop.md` covers the app alone. Nothing tells a new owner without Moonraker which
  package a Pi takes, that `tillerd@<user>` has to be enabled, where its settings are, or what an upgrade, going back and removing do to them. **Done when** `docs/` has it for Debian, Ubuntu, Fedora
  and Arch, linked from the README, and its commands were run in a clean container of each.
- **[S] The container on a real host.** The switch has only met a pretend Moonraker and `systemctl`, under rootless Podman, and
  never Docker outside of CI. Nor has a camera been plugged into a computer while it ran, or a Pi's encoder been tried from it. **Done when**,
  with the owner present, a Raspberry Pi with Docker goes beside, instead and back, each across a reboot, with Mainsail and KlipperScreen
  following, and shows a USB camera plugged in after the start.
- **[S] [deferred] The image in a registry.** It is attached to each release as a file for `docker load`. **Done when** the owner has named a registry and
  `packages.yml` puts both architectures there on a tag.
- **[S] A first release.** `packages.yml` builds and tries every package, on both architectures, on Windows and on macOS. **Done when** a tag has produced a release
  with all of them and `SHA256SUMS`.
- **[S] The packages on a real host.** The unit has only run under systemd in a container. **Done when**, with the
  owner present, `tillerd@<user>` serves a printer from an installed package, survives a reboot and an upgrade.
- **[S] The link on macOS.** Its tests run on Windows in CI. For macOS the step is there, and GitHub has had no machine for it yet. **Done when** `macos.yml` is green.
- **[S] On a Pi.** Memory and load of `tillerd` during a print on a Raspberry Pi 3.
  **Done when** the numbers are in the README and lower than Moonraker's.
