# Cameras

`tillerd` shows a camera by itself. No streamer has to be installed beside it, and nothing runs until somebody looks.

It takes USB cameras, a Raspberry Pi's own camera, and network cameras at an `http`, `https`, `rtsp` or `rtsps` address.

## What it needs

- **`ffmpeg`**, which the packages recommend: `apt install ffmpeg`, `dnf install ffmpeg-free`, `pacman -S ffmpeg`.
- For a Raspberry Pi's own camera also `rpicam-apps-lite`.
- To encode on the graphics chip, its driver: `mesa-va-drivers` or `intel-media-va-driver` on Debian.

`tillerd` tells you if one is missing. The service has access to cameras and graphics chips through the groups `video` and
`render`. If you start `tillerd` yourself, your user has to be in both.

A container needs `ffmpeg` and the driver inside it, and `/dev/video*` and `/dev/dri` passed in.

## Putting one on

A camera that is plugged in is offered, not switched on. Until the apps have their page for it, one call does it. Look
for its name, then add it:

```
curl http://printer.local:7125/tiller/cameras/list
curl http://printer.local:7125/tiller/cameras/add -H 'Content-Type: application/json' \
  -d '{"source": {"device": "/dev/v4l/by-id/usb-camera-index0"}}'
```

A network camera is added with its address. Name and password stand beside it, not in it:

```
-d '{"source": {"network": {"address": "rtsp://camera.lan/live", "user": "viewer", "password": "..."}}}'
```

It then appears in Mainsail, Fluidd and the phone apps like any other camera. You can rename, turn and mirror it there;
its address stays `tillerd`'s.

## Pictures or video

- **Pictures** (MJPEG) work everywhere. Most USB cameras send them ready made, so they cost next to nothing.
- **Video** (H.264) needs far less of the network and is what you want from afar. The computer has to encode it.
  `tillerd` tries which encoders work, and takes a graphics chip before the processor.

Everything runs at the lowest priority, so a print does not notice.

## Good to know

- **Pictures ask for the same login as everything else.** If you force logins, or come from outside your network, whoever
  signs in, in Fluidd for example, is told an address that shows this one camera without a login and opens nothing else.
  It is good for a day at most and ends when that user signs out. An open page gets the next one by itself; one copied
  into another program stops working. Whoever has the address sees the camera until then, so do not pass it on. Mainsail has
  no login of its own.
- **Behind nginx** the path `/tiller/` has to be passed on like `/server/` and `/printer/`, WebSockets included.
- **A network camera's password** is kept in `tillerd`'s store and never shown or logged, but while the camera is
  watched other users of the same computer can see it in the list of programs.
- **Another ffmpeg**: name its folder in `tiller.toml`. It is looked in before `/usr/local/bin` and `/usr/bin`.

```toml
[cameras]
programs = "/opt/ffmpeg/bin"
```
