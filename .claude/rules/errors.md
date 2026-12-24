# Errors

- Each crate has one public error enum in `src/error.rs`, derived with `thiserror`. `tiller-server`
  has more: `ApiError`, what a client is told, `ParamsError`, arguments a handler cannot take,
  `MultipartError`, a form that cannot be read, `AccessError` and `Refusal`, why somebody may not do that
  or come in, `DoorError`, why Cloudflare's word for somebody does not count, `WayOutError`, why nothing came back
  from the internet, `UnseenPrint`, why another printer could not be asked whether it prints, `NoticeError`, a receiver of
  notices that cannot be kept as asked, `NamedPathError`, a path that cannot be
  given to a streamer, `StreamerError`, why a streamer showed nothing, `DeliveryError`, why a notice did not arrive,
  `PowerError`, a power device that is not switched, with `DeviceTrouble`, why it did not answer, and `CalledOff`, why the print waiting for it
  was not started, `SpoolmanError`, why a request was not passed on to Spoolman, with `SpoolmanTrouble`, why it gave no
  answer, `MqttError`, why nothing went to or came from the broker, `BeaconError`, why the printer is not announced, `SensorTrouble`, why a sensor gave no value, `TimelapseError`, why a frame or a video was not made, `UpdateError`, why something was not updated, `StripError`, a strip, part or scene that cannot be lit or kept as asked, with `LightTrouble`, why a WLED did not answer, `ApartError`, why a file was not checked or a macro not tried out, `ImportError`, why nothing was brought from a Moonraker, and `RegistryError`, a mistake in our own wiring. `tiller-client` has `CloudflareError` beside
  `SessionError`, for a sign-in that did not come about, `ViewerError`, why a file's toolpaths cannot be seen, and `WebRtcTrouble`, why a camera's WebRTC shows nothing, in finished
  sentences. `tiller-protocol` has `SignallingError`, what is wrong with a message of a camera's signalling. `tiller-link` has `AuthorityError` beside `LinkError`, why a file is not taken for a certificate authority. `tiller-desktop` has
  `ErrandError`, why a file was not fetched or sent, and `PictureTrouble`, why a camera shows nothing.
- `tiller-protocol` has `LightsError`, settings of lights that do not fit, and `ColourError`, a text that is no colour.
- `FirmwareError` in `tiller-firmware` is why what runs the printer did not answer, in Moonraker's words. `KlippyError` in `tiller-klippy` is
  what went wrong at Klipper's socket, with the former among it.
- `TrayError` in `tiller-tray` is why there is no icon in the tray or no notification. The app says so on stderr and works without.
- `ToolError` in `tiller-machine` is why `git`, `pip`, `apt-get` or PackageKit did not do what they were asked, or a repository is not touched.
- `ConfigFault` in `tiller-macros` is what is wrong in a configuration read there. It is told beside what was found and ends nothing.
- One variant per failure, named for what went wrong, carrying typed data: `NewerSchema { found,
  supported }`. Never a catch-all holding a message (`Other(String)`).
- The strings that are a payload are the words of whoever refused: Klipper's in `FirmwareError::Refused`,
  systemd's in `MachineError::Refused`, ffmpeg's in `CameraError::Ended` and `NetworkCamera`, without passwords,
  Spoolman's in `SpoolmanTrouble::Refused`,
  those of `git` and `pip` in `ToolError::Failed`, without logins,
  the server's to an upload in `LinkError::RefusedInWords`. They reach the person unchanged, since "Must home axis first" is
  the answer.
- A source is kept with `#[source]` or `#[from]`, so the binaries can print the whole chain.
- Display strings are lowercase, have no full stop and do not repeat the source's text. The ones a
  Moonraker client sees use Moonraker's words. `MobileError` is written as finished sentences: Kotlin and Swift
  show its text as it is.
- No error or `Debug` output carries a token, an API key or a password.
