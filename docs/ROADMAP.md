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
  94 runs ran into its 20 s wait for an event or nextest's 30 s. Beside 96 busy processes alone 50 of 50 passed, the slowest in 17 s, of which the end of the
  print to the video took 2 to 3.3 s: most of the test is spent before the render, and where is not known. Where only OpenH264 works, as with Fedora's own ffmpeg, a render still tries
  Quick Sync and NVENC first, about 0.3 s each there. **Done when** it is known where the time before the render goes, and the test, still
  without a chosen encoder, passes 100 times in a row under the load it failed under.
- **[S] Our cameras on real hardware.** `tillerd`'s own cameras have met ffmpeg's test picture, VAAPI on one AMD chip and
  a pretend network camera. The sizes of a Raspberry Pi's camera are read from a listing of `rpicam-hello` written from memory. **Done when**, with the
  owner present, a USB camera with its controls, a Raspberry Pi's camera in the sizes it is offered and the encoder of its board are watched as pictures and as video, and NVENC and Quick Sync where there is one.
- **[S] Time-lapse on a real Klipper.** `TIMELAPSE_TAKE_FRAME` has run in Klipper's batch mode, never on a printer. **Done when**, with the owner present and a
  real camera, a parked print has a frame at every layer with the nozzle in
  its place, and stopping `tillerd` in the middle costs only frames.

## Purging and Klipper macros

- **[S] Purging and pausing on a real Klipper.** `TILLER_PURGE`, `TILLER_PARK`, `TILLER_MESH` and our `PAUSE`, `RESUME` and `CANCEL_PRINT` have run in Klipper's batch mode, never on a
  printer. **Done when**, with the owner present, a mesh, a park, a line and a blob work cleanly on a rectangular bed and on a
  delta, a print is paused, resumed without a mark on the part, and cancelled out of a pause and out of printing on each, and a cold nozzle is refused, which batch mode cannot show.
- **[M] The Cartographer probe.** `[cartographer]` and the older `[scanner]` count as probes (`PROBES_OF_OTHER_NAMES` in `tiller-client`) and get nothing more, although its plugin measures a mesh by `scan`,
  its default, or by `METHOD=touch`. Open: both ways on the mesh page of every app (`ProbeWay::all_of` knows only `[probe_eddy_current]`); a question before measuring that says what a scan and a touch do
  in place of "goes to" each point, with the nozzle no hotter for a touch than its plugin allows; its commands (`CARTOGRAPHER_TOUCH_HOME`, the calibrations, the models) in the reference of the G-code language and
  known to the check; and what its plugin prints while it measures, for the progress. By the owner's ruling its plugin stays the driver and ours is the layer above it: nothing of ours runs inside Klipper but macros.
  It is built as probes that can scan or touch, Cartographer the first of them, so that Beacon can follow without a second design. Names, parameters and lines are read from the plugin's source, with both generations told apart. **Done when** a simulated printer
  with each section is measured in each way it has, with fitting words and either right progress or none, the editor explains the commands, and `TILLER_MESH` passes on only parameters the plugin takes.
- **[M] [needs: The Cartographer probe] Homing by touch before the mesh.** A step of ours for a print's start, off until turned on: the nozzle is brought to a temperature safe for touching, Z is homed by the plugin's own touch, then `TILLER_MESH`
  measures around the part, and the heat the print wants is left as it was asked for. It comes after levelling, which stays the owner's. Without such a probe, or with one not calibrated for touch, nothing touches the bed and the console says why. **Done when** the macros are driven
  through the model of Klipper and its batch mode in that order, a nozzle too hot never touches, one that cannot cool in time ends in words and not in a wait without end, and `docs/purging.md` explains it.
- **[M] [needs: The Cartographer probe] Calibrating the Cartographer probe.** Its calibrations for scan and touch and its models, step by step on the page of the bed mesh in every app, each step the plugin's own command with a question that says what moves and
  how warm the nozzle may be, refused during a print, and saved through `Action::SaveConfig`. **Done when** a simulated printer is taken through each calibration, one that fails or is left in the middle says where it stands, and nothing is saved without a yes.
- **[S] [needs: The Cartographer probe] The Cartographer probe on a real printer.** **Done when**, with the owner present and somebody's probe, it is calibrated from an app, a bed is homed by touch, measured by scan and by touch from an app and by
  `TILLER_MESH` in a print's start, also with our step that homes by touch, and the progress and words fit what happens.

## The apps

- **[L] [deferred] Other languages.** Every word is English and written into the code, mostly in `tiller-client`; Mainsail and Fluidd come in many languages. **Done when** the owner has taken it up
  and it is broken down into entries, beginning with one language and the words of `tiller-client`.
- **[S] A real drop on the website.** A driven Firefox tells no `drop`, so drops were made as events sent to the elements. **Done when**, with the owner present, a file from a file manager and a row
  of the files were dropped on a folder, on the page and on Queue in Firefox and in Chrome, and nothing was left behind by a drag that ended outside the window.
- **[S] Our own window edges on real desktops.** Each edge and corner resized the window in a KWin without a screen, and maximising and going back were pressed in labwc. **Done when** the
  window is moved by its header and tiled on GNOME's and KDE's Wayland, resized by each edge on GNOME's, and a file is dropped from their file managers.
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
  window, with the stop reachable in both. With a part of a print left out by ear, VoiceOver goes on at the summary of the parts once the question is closed.
- **[L] The other pages on iOS.** Files as a whole, a selection or a folder as one archive among them (`CAN_CHOOSE_A_FILE` in `tiller-mobile` holds it
  back there), moving pictures, one unit each, after Android's, and the height under the finger on the bed mesh. **Done when** both apps have the same pages.
- **[S] The Android app on a real phone.** Only an emulator has run it. **Done when**, with the owner present, it is installed on an arm64 phone,
  follows a print at home, and the stop is reached with the keyboard open and with TalkBack.
- **[S] WebRTC video seen on a phone.** The phones' watch plays WebRTC against the pretend streamer in the tests. In the emulator
  ICE found no way to the streamer, so only the stills it falls back to were seen. **Done when**, with the owner present, a camera of
  go2rtc or MediaMTX moves on an Android phone and on an iPhone.
- **[S] Sharper moving pictures on the phones.** A frame is halved until it fits, so 720p in a view 912 pixels wide is drawn from 640x360. Halving
  only while the longest side stays at least as long as asked would do, as `sampleFor` in the Android app has it for JPEG, at up to four times the pixels. **Done when** a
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

## Shipping

- **[S] The guide to installing on a real Pi.** The commands of `docs/install.md` ran in x86_64 containers with a pretend Klipper, from packages built there. **Done when**, with the owner present, a Raspberry Pi with Klipper is taken
  through it with the arm64 package of a release: checksum, socket, start, sign-in, upgrade during a print, back and removal, and the guide says what was seen.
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
- **[S] The link on macOS.** Its tests run on Windows in CI. On macOS all but one of 143 passed, and that one is mended; since then GitHub had no machine for it. **Done when** `macos.yml` is green.
- **[S] On a Pi.** Memory and load of `tillerd` during a print on a Raspberry Pi 3.
  **Done when** the numbers are in the README and lower than Moonraker's.
