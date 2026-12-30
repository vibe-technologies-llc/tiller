---
name: ios
description: Build the iOS app from Linux, run its tests against tillerd and tiller-sim, check the finished .ipa, and tell its owner how to sign and install it. Use when checking a change to ios/ or to what tiller-mobile gives it, or when asked to build an .ipa.
---

# Building and testing the iOS app on Linux

Needs Swift 6.4 from swift.org with `swiftc` on `PATH`, `rustup target add aarch64-apple-ios`, `zip`, and
[xtool](https://github.com/xtool-org/xtool) with the iOS SDK in place (`swift sdk list` says `darwin`). The SDK comes out of the
`Xcode.xip` its owner downloads with their Apple account; `xtool sdk install <Xcode.xip>` puts it in place. The tests need neither xtool nor the SDK.

| Command | What |
|---|---|
| `ios/build.sh` | `dist/tiller.ipa`, unsigned, library and bindings included |
| `ios/build.sh test` | The Swift tests on this computer, against a `tillerd` and `tiller-sim` they start themselves |
| `ios/build.sh test --filter PrinterTests` | Some of them, with `swift test`'s own options |
| `TILLER_BUNDLE_ID=org.example.printer ios/build.sh` | Another identifier |

- **Run the tests several times after a change to threads or to the tests**, and on a busy computer too. What is told by a callback comes when it comes.
- **There is no simulator on Linux.** Without an iPhone, that the views compile is all that can be said of them. Say so in a report.
- Never run `xtool setup`, `auth`, `ds` or `install`, nor `cargo xtask install-ios`, for the owner: they ask for an Apple account and act in it.
  Where the owner allows it in that session, a build tried on their iPhone keeps its printers in a folder of its own (`TillerApp`) and knows only `tiller-sim`. `pymobiledevice3 developer dvt screenshot` takes its picture.

# Looking at the finished app

Unpack `dist/tiller.ipa` in a scratch folder. `file` says an arm64 Mach-O; the toolchain's `llvm-objdump --macho --private-headers` says
`platform ios`, `minos 17.0`, the version of the SDK, and no `LC_CODE_SIGNATURE`; `--dylibs-used` names nothing outside `/System` and `/usr/lib`.

# Signing and installing it, which its owner does

A free Apple account is enough. xtool signs in with a password through interfaces Apple has not published, so its authors suggest an account of its own.

1. Once: `usbmuxd` running, then `xtool auth login`, choosing the password. An API key needs a paid account.
2. Connect the iPhone with a cable, unlock it, and press **Trust**.
3. `cargo xtask install-ios`, which runs `ios/build.sh` and then `xtool install dist/tiller.ipa`; with a path it installs that file without building. xtool registers the phone with the account, makes the certificate and the profile, signs and installs. It puts a prefix of the
   account before the identifier. If it fails right after **Trust**, run it again.
4. On the phone: **Settings › Privacy & Security › Developer Mode** on, restart. Then **Settings › General › VPN & Device Management**, the account, **Trust**.
5. Open tiller and allow the local network when asked.

With a free account the app stops opening after 7 days, and installing it again over the old one brings it back with its printers. Such an account may have three
apps on a phone at a time.
