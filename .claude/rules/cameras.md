---
paths:
  - "crates/tiller-camera/**"
  - "crates/tiller-config/src/streamer.rs"
  - "crates/tiller-protocol/src/calls/cameras.rs"
  - "crates/tiller-protocol/src/calls/cameras/**"
  - "crates/tiller-protocol/src/calls/webcams/**"
  - "crates/tiller-client/src/cameras/webrtc.rs"
  - "crates/tiller-link/src/webrtc.rs"
  - "crates/tiller-link/src/webrtc/**"
  - "crates/tiller-link/src/pretend_streamer.rs"
  - "crates/tiller-web/src/browser/calling.rs"
  - "crates/tiller-server/src/cameras.rs"
  - "crates/tiller-server/src/cameras/**"
  - "crates/tiller-server/src/components/cameras.rs"
  - "crates/tiller-server/src/components/cameras/**"
  - "docs/cameras.md"
---

# Cameras of our own

`tiller-camera` reads a camera with a program, `ffmpeg` and for a Raspberry Pi's own `rpicam-vid` before it, and hands
what it writes to whoever watches. The server adds the calls, the store and the routes. The list with the cameras of
other streamers is in `webcams.rs` (server.md); passing their pictures on is below.

- **No build, test or trial opens this computer's cameras.** Pictures come from `testsrc2` (`CameraSource::TestPicture`)
  or from `tests/engine/ffmpeg.sh`, which pretends to be ffmpeg. A `tillerd` run by hand is put where `/dev/video*` and
  `/sys/class/video4linux` are hidden: ffmpeg's `h264_v4l2m2m` opens every video device it finds, so it is tried only
  where sysfs names an encoder of the board.
- **Nothing streams that nobody put on.** What is plugged in is listed under `found`; `tiller.cameras.add` with nothing but the
  source is enough to put it on.

## One program for each camera

- **It starts with the first viewer and ends `Bounds::linger` after the last.** Pictures and video come out of the
  same one, over pipes it inherits (`pipe:<n>`), so the camera is opened once.
- **`choice.rs` makes a `Plan`** from the settings, who is watching, whether a print is on, the camera's formats and the
  encoders tried, and asks nobody else. `arguments.rs` makes the command line of it. A plan that changed replaces the
  program: viewers stay and see a short pause. Controls are set in the running camera and are no part of the plan.
- **What comes from outside is never an argument as text.** Numbers, choices and encoders are types with their bounds in
  `tiller-protocol`; a device is one the computer lists; an address is parsed, `http`, `https`, `rtsp` or `rtsps`, and
  ffmpeg gets a `-protocol_whitelist` for that scheme.
- **`child.rs` puts it in the background**: its own session, the lowest priority for it and its autogroup (I/O priority
  follows from it), and killed by the kernel when `tillerd` dies, however that dies. This is a place where `unsafe` is
  allowed, for `pre_exec`.
- **The kernel lowers one group in 100 ms, whoever asks**, and refuses the next with `EAGAIN`. The first try is made at the start; one refused is made
  again by a task every 100 ms until it is taken or the program is gone. It holds `/proc/<pid>/autogroup` open, so it never means another
  process that got the number since.
- **The priority is given with the programs** (`Programs::at_priority`, `Host::with_programs_at`), `Priority::Lowest` unless
  said otherwise, and no setting of the owner's reaches it. Tests start theirs at `Priority::Inherited`: at the lowest one
  an `ffmpeg`, pretended or real, gets too little of a busy machine to answer within any limit. One test keeps the default
  and reads it from `/proc`.
- **A program that ends, gives no first frame or falls silent is replaced** after a pause that doubles up to
  `Bounds::longest_pause`; the reason, in the program's own words, is the camera's `trouble`. If only the video cannot be
  made, the pictures go on and `trouble` says why the video does not.
- **A password is taken out of everything ffmpeg says** (`Secrets`), is never told to a client (`has_password`) and is kept on
  saving only while user, scheme, host and port stay the same, so it cannot be sent to a host of somebody else's choosing.
  It is among ffmpeg's arguments, where users of the same computer can see it.

## What costs least

- **`automatic` takes, in this order**: MJPEG as the camera sends it, hardware, `x264` or OpenH264 at 480p on four cores or
  fewer and 720p above, with two threads at most. What a person chose is taken as chosen, or refused with the reason.
- **While only video is watched pictures are made twice a second**, so that a snapshot is there at once.
- **`idle_frame_rate` holds while no print is on.**
- **An encoder works if it encoded ten frames of `testsrc2`.** Tried once for each ffmpeg, boot and set of graphics
  devices, one at a time, `Bounds::encoder_trial` each. Only somebody who opened a camera's settings or wants its video has
  them tried, or the render of a time-lapse (`timelapse.md`), and during a print only the settings: a video wanted then with
  not all of them tried is made by `x264`, or by the chosen one, unchecked unless it was tried.
- **What cannot be there is not tried**: Quick Sync where no render device is Intel's, NVENC where there is no driver of NVIDIA
  (`/dev/nvidiactl`, `/dev/dxg` or `/sys/module/nvidia`), the board's own where sysfs names none. Each is refused with that reason, since a
  trial is a whole start of `ffmpeg`, which on a busy or small machine takes long.
- **A camera with a chosen encoder tries only that one, and the render only those it comes to**, as a row of trials before the
  first picture is what made a slow one slow on a busy machine. What was found out is remembered in memory, so whoever needs
  them all tries the rest, and what `ffmpeg -encoders` lists is asked once. Only a complete set is kept in `tiller`/`encoders`
  and told to the apps.
- **A slow viewer loses frames and holds up nobody.** Pictures: the newest is what everyone gets next. Video: a bounded
  queue, and whoever falls behind goes on at the next keyframe.

## What clients get

- Pictures at `/tiller/camera/<uid>?action=stream` and `?action=snapshot`, as every Moonraker client knows them.
  `/webcam` and `/webcam/` are the first camera that is on, for clients set up for a streamer behind nginx, unless the owner
  gave `/webcam` to a streamer.
- **Video is fragmented MP4 over a WebSocket**, `/tiller/camera/<uid>/video`: a text `{"begins":{"codec":"avc1…"}}`, the
  head, then a fragment a frame, from a keyframe on. Another `begins` means a new head: a player empties its buffer. It
  goes through any tunnel `tillerd` goes through. A page plays it with `MediaSource`, which unlike `WebCodecs` needs no
  secure context: `mode = "sequence"`, a little faster while it lags, a jump only when far behind. The desktop app and the phones' boundary
  decode it themselves, without B frames (`desktop.md`, `mobile.md`), so no encoder may be told to make any.
- **It is encoded in the colours a browser assumes** (BT.709, limited range), or red comes out orange, **and says so**:
  `setparams` puts matrix, primaries, transfer and range on every frame before the encoder, live and in a film. The
  `-colorspace` options alone leave primaries and transfer unsaid with `libopenh264`, and the bitstream filter
  `h264_metadata` writes them into the H.264 alone, so the MP4 has no `colr`.
- **Watching is admitted as `tiller.cameras.watch`**, and ends when the right to it does. An `<img>` sends no header, so
  where a login is needed it takes a one-shot token, `?token=`, or an address with a camera token.
- **`tiller.cameras.*` give paths, `server.webcams.*` whole addresses**, made for each asker from the `Host` they came by
  (`Visitor::came_to`). Mainsail takes a path to be on port 80 and would look for our pictures there.
- **A camera token stands in the address** (`&camera_token=`, `cameras/address.rs`) that `server.webcams.*` and `/api/settings`
  tell a user whose pictures would be refused without a login (server.md). Clients open an address again and again and put
  a cache buster behind it, so it lasts, and is read up to a `?`. Only the pictures of the camera it names look at it: not `/webcam` while that is ours,
  not the video, and no other route. Streamers' cameras have a kind of their own (below). Everybody else is told plain addresses, which users copy elsewhere.
- **It ends after `Limits::camera_addresses_last`**, a day, and what is watched with it ends then too. Once half of that has gone by, by
  the wall clock, whoever holds such addresses is sent `notify_webcams_changed` with new ones, so an open page goes on; one that slept
  reads the list as it connects. A client that listens to neither has to ask for the list again.
- **No token is kept or logged.** One is taken out of an address that a client writes back (`webcams/written_back.rs`), also when it makes another
  camera of it. The pictures say `Referrer-Policy: no-referrer`.
- **`best_shown_as` says how an app should show it** when the settings leave it open.

## Paths of other streamers

`[cameras.paths]` names paths which `tillerd` passes on to a streamer on the same host (`cameras/streamers.rs`,
`components/cameras/passing_on.rs`), and nothing else is passed on.

- **A target is a port of this host and at most a folder there** (`StreamerSection`), so its type refuses any other host. What stands
  behind the name is appended, as nginx does: `/webcam/?action=stream` asks for `/?action=stream`. Of two names that fit the
  longer one counts. A path with `.` or `..` in it, however it is encoded, is a 404.
- **A name that would hide ours, or our own port, stops the start** and refuses `server.restart` (`refuse_unfit_paths`). What is ours
  is read out of the registry and the website's files; the first names of plain axum routes stand in
  `SERVED_BESIDE_THE_REGISTRY`, so a new one is added there, and the pages in `web.rs`, which a test compares with `Page::ALL`.
- **The streamer gets a request we wrote**: `GET`, path, query, our name. No header of the client's goes along, so neither a credential nor
  an address can, and `token`, `access_token`, `camera_token` and `hls_token` are taken out of the query. A `HEAD` asks with a `GET`, which
  streamers know. Anything else is a 405, but for the signalling of WebRTC (below).
- **Only a 200 with pictures, video or a playlist comes back**, also audio and binary pieces with the right HLS token.
  The head is ours. We keep the type and length unless we rewrite the playlist, and drop cookies and redirects.
  Any other type or status is a 502.
- **It still says `Content-Security-Policy: sandbox` and `nosniff`**, since Firefox shows a page of HTML that comes as a part of
  `multipart/x-mixed-replace`, and would run its scripts with the rights of whoever is signed in. With `sandbox` it runs none.
- **It ends like our own pictures**, with the right to `tiller.cameras.watch` and with `tillerd`. Only a few pieces of at most
  64 KiB wait in between, and each viewer has a connection of their own, so a slow one slows only themselves. A streamer or a viewer silent for
  `Limits::silence` ends the stream. `Limits::streams_passed_on` bounds all of them together, which also ends a ring of
  proxies that leads back to us. No answer within `Limits::camera_picture` is a 504, a streamer that is gone a 502.
- **What a streamer does on a GET it does for any page a browser at home shows**, as behind nginx: mjpg-streamer turns its camera's
  knobs. `path` keeps the rest of a streamer out of reach.

### Where a login is needed

- **A stored path below a named path is told whole and with a camera token** (`webcams::seen_by`), from the `Host` the asker
  came by, and only to a user whose pictures would be refused without a login. Everybody else is told what is stored,
  letter by letter. `//webcam/` names a host and a browser can read a backslash or a control sign another way (`PassedOnHere`).
- **A whole address must start with the very same scheme and authority**, port and spelling included, as
  `Visitor::came_to`. Only its path and query go into the address we build at that site. A name accepted by `hosts.rs`
  or `server.allowed_hosts` tells us nothing about where the viewer would go. Their localhost, local addresses,
  the machine's name and its `.local` name may lead elsewhere. Behind a proxy even the scheme and ports can differ.
  The Cloudflare door still checks each request and a visitor vouched for there needs no camera token.
- **A stream gets one for `SERVICES_SEEN_WITH_ONE_REQUEST` or `hlsstream`.** WebRTC takes several requests and our apps bring a one-shot token to each,
  so its address is told as it is stored; pages are not passed on. The snapshots of both still get one.
- **The token is bound to what the streamer is asked for**: port, path and the whole query (`AtStreamer::as_signed`), not to a record in the list. go2rtc
  tells its cameras apart by the query alone. So two records with one address share it, and an edited or deleted record leaves the old
  address good until it ends with the login or by age: its user may watch every named path anyway. A path that is given another port ends it.
- **For a single request what stands before the token was signed and is all the streamer hears.** What a client puts behind it, a cache buster in Mainsail, Fluidd and OctoPrint's
  clients, is dropped, so nobody adds `action=command`. It is signed decoded, since Mainsail decodes a whole address before it asks and
  `URLSearchParams` writes `?stream` as `?stream=`.
- **Written back, an address becomes what the owner wrote.** One with a token whose path and query are those stored in that field keeps
  the stored text, whatever host it names and whether or not the token still holds, as long as it looks like one of ours. Any other below a named path is
  stored as a path if it names the host the writer came by or our key signed its token. Another printer's address for the very same path cannot be
  told from a renamed host once its camera is edited here, and would have ended within a day.

### HLS

- **Each address in a playlist is a new request.** Mainsail's `Hlsstreamer` and Fluidd's `HlsstreamCamera` pass an
  address to hls.js without a loader that adds login headers, or set the video's `src` for native playback as in Safari.
  hls.js resolves references against the containing playlist (`M3U8Parser.resolve`), as HLS specifies.
  A non-empty relative path replaces the last name and loses the query. A reload uses the playlist address again.
  Same-site cookies can travel with a request, but there is no login cookie of ours and no reliance on cross-site cookies.
- **`hls_token` stays in the address.** Our website sets the video's `src` where the browser plays HLS. The client
  takes `camera_token` out to ask for pictures with its own login, which a video element cannot do. The desktop app
  plays no HLS. For an HLS request the signature covers the kind (playlist, media or key), public path, port and exact
  path and query sent on, with the same user's key and end throughout. Only a playlist can have reload directives
  appended, decimal `_HLS_msn` and `_HLS_part`, and `_HLS_skip` of `YES` or `v2`. They are passed on after verification.
- **Only a signed playlist with a playlist type and `#EXTM3U` is rewritten** (`cameras/playlist.rs`). Other viewers
  get the streamer's bytes. Each variant, segment and supported `URI` attribute gets a signed path at this site,
  inside the playlist's folder and under the same longest named path. Only simple names are accepted, with no
  escapes, other hosts, variable substitution, steering or action queries. A token opens only the request signed for it.
- **The body and rewrite together get `Limits::camera_picture`** after the head, at most 256 KiB in, 256 references
  and 512 KiB out. The signing runs off the runtime, without holding the roster, and keeps a stream's place to the end.
  Sliding playlists are signed anew on every reload with the original end. `notify_webcams_changed` gives a fresh
  starting address halfway through. A player that ignores it has to reopen the camera when the old address ends.
  Signing out stops the next request, including for a piece already listed.

## WebRTC

A streamer's camera set up in Mainsail or Fluidd as `webrtc-camerastreamer`, `webrtc-go2rtc` or `webrtc-mediamtx` is seen over WebRTC in both apps.
`webrtc-janus` is not: a session of many calls and a plugin's own language, for one streamer few still run.

- **`Signalling` in `tiller-protocol` is what the three say**, shared by both apps and `tillerd`. camera-streamer is asked first and makes
  the offer; go2rtc (`POST /api/webrtc?src=…`) and mediamtx (WHEP, `POST …/whep`) answer ours. A message is read into `FromAViewer` or `FromAStreamer`
  and written anew, so nothing but `type`, `id` and `sdp` gets through.
- **The viewer only receives.** A description from a viewer needs `recvonly` or `inactive` in every section, and no data channel. No microphone or
  camera is ever asked for. Of go2rtc's query only `src` is kept, since `dst` publishes to it.
- **No STUN and no TURN, whoever's**, and a streamer that names some is not listened to: no address leaves the home. So it works at home and hardly
  anywhere else, which is what the falling back is for. An owner naming a server of their own is not built.
- **Everything is told at once.** Neither app sends addresses later: a browser waits `KNOWS_ITS_ADDRESSES_WITHIN` for its own, the desktop app has them.

### Through a named path

- **`POST` and `DELETE` on a named path are signalling or a 405** (`components/cameras/signalling.rs`): an enabled camera in the list has to have one of the three
  services and the very same port, path and query. Nothing else can be posted to a streamer, and no other camera of it.
- **The same care as for pictures**: admitted as `tiller.cameras.watch`, a request we wrote with our name alone, no credential, a place among
  `Limits::streams_passed_on` while it lasts, all within `Limits::camera_picture`, at most `Signalling::LARGEST_MESSAGE` either way, no redirect followed.
- **The answer is written anew too.** A WHEP session is told as a `Location` below the named path, its name checked, and only such a name can be deleted.
- **The media does not pass through `tillerd`**, so signing out does not end a picture somebody sees at home. The apps end it with the link.
- **Mainsail's client for camera-streamer works through a path.** Its one for go2rtc wants a WebSocket and its one for mediamtx `OPTIONS` and `PATCH`,
  which stay refused.
- `tests/server/access/signalling.rs` and the part `camera_places/signalling.rs` of the fuzz target hold all this.

### In the apps

- **The desktop and phone apps speak it themselves** (`tiller-link`, `webrtc`), with `str0m`: no I/O and no threads of its own, on the camera's thread. The phone watch falls back to single pictures when signalling or video fails. Weighed against
  `tillerd` doing it once and handing on its own video: that puts the same crates and a writer of MP4 on every Raspberry Pi, costs it
  work for each viewer, helps nobody at a stock Moonraker, and the website needs none of it. Measured by crates new to `Cargo.lock`: `str0m` 36, `rtc` 42
  and an alpha, `webrtc` 65.
- **`webrtc/crypto.rs` is the provider of its cryptography**, over RustCrypto's crates and `rcgen` with `ring`. The ready one, `str0m`'s `rust-crypto`,
  switches on `rcgen` with `aws-lc-rs`, which builds C.
- **It opens a socket only at the address that leads to the streamer**, so no other network of the computer is told. H.264 alone is offered, as the
  decoder knows nothing else; the browser offers what it has.
- **`WebRtcHope` has the times and says what comes next**, the same in both: no way found within `CONNECTS_WITHIN`, five seconds, and a camera never seen
  gives way at once to its single pictures, with a sentence of `WebRtcTrouble`. One that was seen is tried three times before. Without single pictures it is tried again and again,
  except for what stays as it is. A new link, opening the page and another address at home or away try the video once more.
- **HLS and MJPEG of the same streamer are not guessed.** A record holds one stream and a snapshot, so the snapshot is the next best there is.
- **A session ends when nobody sees it or the link is lost**: a WHEP session is deleted, the others hear the goodbye of DTLS. One left while it connects
  is connected first and then left, or its streamer would send into the void until it notices. One that shows no video known here is ended too.
- **One picture, one session.** The dashboard's small picture and the one in full size hand it over, as with every feed (`Eyes`).
- **A page at https cannot ask a streamer at `http`**, but it can through a named path, and its single pictures too.
- **`PretendStreamer` is the streamer of the tests** (feature `test-support` of `tiller-link`): every kind, films in red and blue, and each way to fail.
  For a page run it by hand at the address of the network card, since browsers leave out 127.0.0.1.
- **Not met yet**: a real camera-streamer, go2rtc and mediamtx, Chrome and Safari, the desktop app on Windows and macOS.

## Settings

- **`CameraSettings` in `tiller-protocol` is the one type**, for the store, the calls and the pages, and builds for wasm.
  `CameraOptions` carries what a page needs: ranges, defaults, formats, controls, every encoder with why it does not work.
- **`tiller.cameras.try` runs unsaved settings for one connection.** They fall back when it ends the trial, saves, or goes.
  A new camera on trial is in the list with `is_saved: false` and is not in `server.webcams.list`. Removing a kept camera ends
  every trial on it, and `tiller.cameras.save` or `try` with an existing camera's uid refuses with `CameraMissing` once it is gone
  rather than creating it anew.
- **Kept in the namespace `cameras`**, closed to the database's calls: `settings`, and `shown` for what only Moonraker's
  clients know (icon, location, `extra_data`). An edit made in Mainsail lands in the same record. Addresses are ours: one
  that is changed there is refused, its token apart.
- **A Raspberry Pi camera is offered the usual sizes (`FrameSize::usual`) beside the `Modes:` of `rpicam-hello --list-cameras`**,
  since `rpicam-vid` scales. A usual size needs a mode at least as large both ways, also one larger than a `FrameSize`,
  and each size has the fastest rate of the modes covering it. The one format is `yuv420`, which `rpicam-vid` sends. It
  lists no controls, and with no modes read no formats are told.
- **A device is saved under its stablest name** (`/dev/v4l/by-id`), so it is found again in another socket. One already saved
  can be changed while it is unplugged.
- **Not met yet**: a real USB camera through this path, a Raspberry Pi's camera, a board's own encoder, NVENC and Quick Sync.
