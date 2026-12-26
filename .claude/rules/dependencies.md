---
paths:
  - "**/Cargo.toml"
  - "Cargo.lock"
---

# Dependencies

- Declared once in the root `[workspace.dependencies]` with a full three-part version, looked up on
  crates.io when added, and `default-features = false` when the defaults carry more than is used.
  Members use `name.workspace = true`. Cargo warns about a dependency nothing uses: remove it.
- No `authors`, `repository` or `homepage` field, and no personal detail in a manifest.
- **Raspberry Pis are the main target of `tillerd`**, so everything it links builds for `aarch64`
  without the crypto extensions a Pi 4 lacks, and `[profile.dev]` never sets `target-cpu`.
- **Pure Rust first.** Choices made:

| Need | Crate | Why |
|---|---|---|
| HTTP and WebSocket server | `axum` | On `tokio`, which the server uses anyway |
| Storage | `redb` | Pure Rust and transactional. `rusqlite` would build C SQLite |
| Website | `leptos`, client-side only | Rust, so it shares `tiller-client` with the desktop app |
| Website bindings | `wasm-bindgen`, `wasm-bindgen-cli-support` | One exact version for both, so no tool is installed |
| Desktop UI | `gpui`, `gpui_platform` | From git, pinned by `rev`, both at the same one |
| Letting the first window come forward and attaching to a parent console, on Windows | `windows-sys` | Two small `unsafe` calls (`foreground.rs`, `console.rs`), and `clap` brings the crate anyway |
| Windows executable icon and version resource | `embed-resource`, `resvg` (Windows `build-dependencies`) | Both are already in `Cargo.lock` via `gpui` / `gpui_platform_windows`; `embed-resource` emits raw `.res` files that MSVC `link.exe` merges with gpui's manifest without `LNK1241` |
| Secrets on Linux | `oo7` with `native_crypto` | Pure Rust, and `gpui` brings it anyway; its own calls there give no label and cannot tell a dismissed prompt. Elsewhere `gpui`'s are enough, so no `keyring` |
| QR codes for subscribing to notices | `qrcodegen` | Pure Rust with no dependencies, gives the modules alone, so each app draws them and no `image` comes along |
| Thumbnails | `png`, `qoi` | Pure Rust, only to turn a QOI into a PNG; `image` carries far more |
| Files relative to a handle, inotify, netlink, CAN, V4L2 | `rustix` | Pure Rust system calls. `cap-std` refuses the links between roots we follow |
| Pins of the computer | `gpiocdev` with `uapi_v2` alone | Pure Rust over the kernel's character device. `libgpiod` is C, and `rustix` has no calls for it |
| The `uuid` of a file or a camera | `uuid` | Moonraker's clients expect its form. Random, or from the name for a configured camera |
| Archives | `zip` over `flate2` with `rust_backend` | `flate2` is named by `tiller-files` only to choose its backend |
| Reading and encoding cameras | the program `ffmpeg` | Every binding links C libraries, and a program that crashes or hangs is only replaced |
| Decoding H.264 in the desktop and phone apps | `rusty_h264-decoder`, driven by `tiller-link` | Pure Rust, and gave the very pictures ffmpeg did on our streams. `openh264` builds C, `rust_h264` took three times as long. Every desktop package includes it, with no feature of the app to leave it out: the owner's decision, patents considered, and extended by the owner to the phones' libraries, which watch cameras as video. `tiller-link` has it behind `video`, off by default |
| WebRTC in the desktop and phone apps | `str0m` without features, `dimpl` with `rust-crypto` alone | Pure Rust, no I/O, 36 crates new to the lock, where `webrtc` brings 65 and `rtc` is an alpha. Its cryptography is wired up by ourselves (cameras.md), since its own `rust-crypto` brings `aws-lc-rs`. `dimpl` has the version `str0m` uses. Behind `webrtc` of `tiller-link`, so neither `tillerd` nor the website has it |
| D-Bus | `zbus`, with `tokio` in `tiller-machine` | Pure Rust. The `dbus` crate binds `libdbus`. `tiller-tray` names no runtime of its own |
| The tray on Windows and macOS | `tray-icon` without default features | The system's own calls. Its Linux half wants GTK and libappindicator, which is why ours is over `zbus`. `ksni` and `notify-rust` take the bus from the environment (`desktop.md`) |
| Local time in names, in the quiet time of notices, and in the desktop app | `jiff` | Pure Rust, reads the system's own zone. On Windows it carries the zones, which the system has in another form |
| Spoolman's events in `tillerd` | `tokio-tungstenite` | The one `tiller-link` uses. `axum` brings an older one with it, for the server's side, and does not offer it to us |
| MQTT | `rumqttc-v4-next` without features | Pure Rust, small, looked after, and takes a connection of ours, so TLS and what may be reached stay with `WayOut`. `rumqttc` does not and stands still, `paho-mqtt` is C, the others bring macros, UniFFI or are for microcontrollers |
| Reading the head of an HTTP answer | `httparse` | The WebSocket client brings it anyway; a whole HTTP client for one picture would not be worth it |
| Speaking MCP | our own `assistant/mcp.rs` | A dozen kinds of message on two threads. `rmcp` brings a `tokio` runtime, `schemars`, macros and `uuid` with it |
| Multipart forms | our own `multipart.rs` | `multer`, under `axum`'s, holds a part's head in memory however long it is |
| Password hashes | `argon2` | Pure Rust |
| Tokens | our own `tokens.rs` over `ed25519-dalek` | One algorithm, so nothing to be talked out of; `jsonwebtoken` brings many |
| The signature of Cloudflare Access | `rsa` with `pkcs1v15` | Pure Rust, and only verifies here, so its timing leaks nothing. `ring` is there for TLS alone |
| Fetching the keys of Cloudflare Access | `hyper`, `hyper-util` | `axum` brings both; the answer may come in chunks, which `httparse` alone does not undo |
| Comparing secrets | `subtle` | In constant time |
| Templates of macros | `minijinja`, `minijinja-contrib` with `pycompat` | Pure Rust, close to the Jinja2 Klipper uses, and the latter brings Python's methods on texts |
| Finding text, and where a character ends, in the editor | `memchr`, `unicode-segmentation` | Pure Rust, 8 and 37 KB of wasm. The text itself is our own: `ropey` and `crop` hold UTF-8 only (`editor.md`) |
| Randomness | `getrandom` | The system's own, no generator between |
| Being found, and finding, over mDNS | `mdns-sd` with `async` alone | Pure Rust, looks after conflicts of names and networks that change, one thread in `tillerd` and one in the open dialog, under a megabyte. `libmdns` only announces, and `zeroconf` binds Avahi and Bonjour |
| Reading a certificate of the owner's authority | `x509-parser` | Pure Rust, and `Cargo.lock` had it already. `rustls` and `webpki` tell no name, date or whether it is an authority |
| Telling why `rustls` refused a certificate | `rustls-webpki` | The one `rustls` uses, at its version: an authority shown as the server's own is only known by its error |
| Outgoing TLS | `rustls` with `ring` | `graviola` needs AES instructions a Pi 4 lacks; `aws-lc` is a heavier C build |
| Whom outgoing TLS trusts | `webpki-roots` | The same on every system, with nothing Unix-only |

- **A development build optimises only what the tests spend their time in**: hashing, RSA, templates, JSON, pictures, H.264,
  `tiller-gcode` and `tiller-sim`, each named in the root `Cargo.toml`. Everything at `opt-level = 2` took three times as
  long to build. A crate joins the list when a profile of the tests shows it, measured both ways.
- **The website is built for size, `tiller-gcode` in it for speed** (`profile.web.package`): 10 KB more, and a file of 100 MB opens in the
  viewer in half the time.
- **No `wgpu` and no `image` of our own for the viewer**: it is painted by ourselves (`viewer.md`).
- **No debug information in a development build**; a panic still says its file and line. For line numbers in a backtrace
  or for a debugger, `CARGO_PROFILE_DEV_DEBUG=line-tables-only` or `full`.
- **A heavy dependency of a tool is optional**, behind the `required-features` of its binary: `web-bindings` of `xtask`,
  `tiller-bindgen`. `--workspace` leaves those out, so `cargo xtask check` lints them by name.
- A `gpui` bump is its own commit, with gpui's recommended `[patch.crates-io]` entries kept in step.
- **`rustls` deprecates its `ring` provider** for lacking post-quantum key exchange. `trust.rs` in
  `tiller-link` and `way_out.rs` in `tiller-server`, which cannot use the former, are the places that name it, behind an
  `#[expect(deprecated)]`.
- `cargo tree -p tiller-server -i aws-lc-sys` must find nothing; likewise `openssl-sys`.
