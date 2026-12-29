# Cameras

`tillerd` shows a camera by itself. No streamer has to be installed beside it, and nothing runs until somebody looks.

It takes USB cameras, a Raspberry Pi's own camera, and network cameras at an `http`, `https`, `rtsp` or `rtsps` address.

## What it needs

- **`ffmpeg`**, which the packages recommend: `apt install ffmpeg`, `dnf install ffmpeg-free`, `pacman -S ffmpeg`.
- For a Raspberry Pi's own camera also `rpicam-apps-lite`.
- To encode on the graphics chip, its driver: `mesa-va-drivers` or `intel-media-va-driver` on Debian.

`tillerd` tells you if one is missing. The service has access to cameras and graphics chips through the groups `video` and
`render`. If you start `tillerd` yourself, your user has to be in both.

[In a container](container.md#cameras) all of it is there already, except for a Raspberry Pi's own camera and NVIDIA's encoder.

## Putting one on

Open the page Cameras of the website or the desktop app. A camera that is plugged in is offered there, not switched on: press "Put on" and it is
live. For one on the network press "Network camera" and enter the address from its manual, like `rtsp://192.168.1.30/live`,
with its user and password if it asks for them.

No camera at hand? The test picture is offered too, so you can try everything on it.

It then appears in Mainsail, Fluidd and the phone apps like any other camera. You can rename, turn and mirror it there too;
its address stays `tillerd`'s.

## Watching

- **The first camera is beside the print on the dashboard.** You can move or hide its card under "Arrange".
- **"Full size"** makes one as large as the window and stops the others meanwhile. The emergency stop stays in sight.
- **"Take a snapshot"** saves the picture of this moment, named after the camera and the time. It is saved as the camera sees
  it, so a camera you turned on the page is not turned in the file.
- **It rests while nobody looks**: in another tab, in a hidden window, scrolled out of sight or on another page nothing is sent.
- With many cameras that show pictures, a browser shows two smoothly at a time and the others change about once a second. Those shown as video
  are all smooth, and in the desktop app all are.
- **The Android and iOS apps show them moving** while the camera is on the screen and the app open.

## Its settings

Press "Settings" at a camera. The picture stands beside them, and what you change is seen at once. **"Keep"** makes it last;
**"Take back"**, or leaving the page, puts everything back as it was. What your computer or your camera cannot do is grey and
says why.

Everything is automatic to begin with. The most useful are the size, the pictures a second and how it is turned. Light, focus and
exposure are there if your camera has them, and so is which chip or program encodes the video.

## Pictures or video

- **Pictures** (MJPEG) work everywhere. Most USB cameras send them ready made, so they cost next to nothing.
- **Video** (H.264) needs far less of the network and is what you want from afar. The computer has to encode it.
  `tillerd` tries which encoders work, and takes a graphics chip before the processor. Where a browser cannot play it, as on
  older iPhones, or it does not arrive, the page shows pictures instead and says so.

Everything runs at the lowest priority, so a print does not notice.

## Cameras of another streamer

A streamer you already have, such as crowsnest, ustreamer, mjpg-streamer, camera-streamer or go2rtc, can stay. If its
camera is set up in Mainsail or Fluidd, the page Cameras shows it beside the others. It is turned and renamed there, where it was
set up.

If its address is `/webcam/?action=stream`, nginx used to hand that to the streamer. Without nginx `tillerd` does it,
once you name the path and the streamer's port in `tiller.toml`:

```toml
[cameras.paths]
"/webcam" = { port = 8080 }
"/go2rtc" = { port = 1984, path = "/api" }
```

`/webcam/?action=stream` then shows `/?action=stream` of port 8080, and `/go2rtc/stream.mjpeg?src=bed` shows
`/api/stream.mjpeg?src=bed` of port 1984. With a `path`, nothing outside it can be reached.

- **The streamer has to run on the same computer.** For a camera elsewhere, enter its whole address in Mainsail or Fluidd,
  or let `tillerd` show it as a network camera.
- **Mainsail looks for such a path on port 80.** Without forced logins, if `tillerd` serves another port, enter the
  whole address, for example `http://printer.local:7125/webcam/?action=stream`.
- **`/webcam` is otherwise `tillerd`'s own first camera.** Once you name it here, it is the streamer's.
- **Only pictures and video are passed on**, and only for watching: no pages of the streamer.
- **What a browser cannot show by itself has a link to its own address**: HLS outside Safari, and a camera at a
  plain `http` address while you came by `https`. For smoother video of such a camera, let `tillerd` show it as a network camera.
- **If you force logins, store the path alone**, for example `/webcam/?action=stream`. Whoever signs in gets a
  whole address at the site they came by. The streamer never sees the login. If you store a whole address, it
  gets a camera token only where the scheme, host and port match that site exactly.
- **For HLS**, choose HLS in the camera settings and give the path to the playlist, for example
  `/go2rtc/stream.m3u8?src=bed`. Where a login is needed, keep the other playlists, keys and pieces in the
  same folder as the playlist that names them or below it. Use simple file names and paths without a host.
  If a player stops after a day, reopen the camera to get a fresh address.
- **A path `tillerd` uses itself**, such as `/server`, or its own port keeps it from starting, and it says so.

### WebRTC

A camera set up in Mainsail or Fluidd as WebRTC of **camera-streamer**, **go2rtc** or **MediaMTX** is shown in the browser and in the desktop app, with
hardly any delay. The phone apps show its single pictures. Janus is not supported.

- **The video goes straight from the streamer to you, so it works at home.** From elsewhere, through Cloudflare for example, it usually finds no way.
  You then see single pictures after a few seconds, and a sentence that says why. Give the camera a snapshot address for that.
- **Nobody outside is asked for help.** Many programs ask a server of Google's for your address on the internet; this does not.
- **Your microphone and camera are never used.** It only receives.
- **If you come by `https` or force logins, name the streamer's path** as above, and enter the path as the camera's address:

```toml
[cameras.paths]
"/go2rtc" = { port = 1984 }
"/camera" = { port = 8080 }
"/mediamtx" = { port = 8889 }
```

  Then the address is `/go2rtc/api/webrtc?src=bed`, `/camera/webrtc` or `/mediamtx/bed`. `tillerd` passes on what has to be said to start the video and
  nothing else. Without a path, go2rtc answers a page of another address only with `origin: "*"` under `api:` in its own settings.
- **The desktop app plays H.264 alone.** A streamer that sends only VP8 or H.265 is shown there as single pictures.

## Good to know

- **Pictures ask for the same login as everything else.** If you force logins, or come from outside your network, whoever
  signs in, in Fluidd for example, is told an address that shows this one camera without a login and opens nothing else.
  It is good for a day at most and ends when that user signs out. An open page gets the next one by itself; one copied
  into another program stops working. Whoever has the address sees the camera until then, so do not pass it on. Mainsail has
  no login of its own.
- **Behind nginx** the path `/tiller/` has to be passed on like `/server/` and `/printer/`, WebSockets included. So does every path
  you name under `[cameras.paths]`: remove nginx's own rule for it, or nginx hands the streamer the address meant for `tillerd`.
- **A network camera's password** is kept in `tillerd`'s store and never shown or logged, but while the camera is
  watched other users of the same computer can see it in the list of programs.
- **Another ffmpeg**: name its folder in `tiller.toml`. It is looked in before `/usr/local/bin` and `/usr/bin`.

```toml
[cameras]
programs = "/opt/ffmpeg/bin"
```
