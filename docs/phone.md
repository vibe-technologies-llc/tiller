# Putting tiller on your phone

There is no tiller in the App Store or Google Play. You build the app, or take it from a release that carries it, and put
it on your phone yourself. It costs nothing.

Both apps follow a printer and control it. When a printer asks for a login, the app asks for its API key, or for a user
name and password, and asks where the user is known if the printer has more than one place. The password is used once and
not kept. The key, or the pass the printer gives for the password, is kept in the phone's secure storage until you sign
out under "More" or remove the printer. Signing out ends every open window of that login.

The Android app also reaches a printer from outside, through Cloudflare. It offers the address it learns at home, or you
type it when you add or change the printer, and it asks you to sign in to Cloudflare in your browser when it needs to
([reaching a printer from outside](remote.md)). The iOS app cannot do that yet.

## iPhone and iPad

For iOS 17 and newer. **Nobody has run the app on an iPhone or iPad yet.** Its parts without a screen are tested and the
screens compile.

The app has to be signed by you, with your own Apple account. A free one is enough. You need a computer running Linux, a
cable, and [xtool](https://github.com/xtool-org/xtool). xtool's own guide also covers Windows through WSL, which has not
been tried with tiller.

### Get the app

A release may carry `tiller-<version>-ios-unsigned.ipa`. "Unsigned" means that no iPhone accepts it until you sign it,
which `xtool install` does. Check it against the release's `SHA256SUMS` as for the
[desktop app](desktop.md#check-the-file-first), and go on to [Sign it and install it](#sign-it-and-install-it).

To build it yourself instead, you need:

- Swift 6.4 from [swift.org](https://swift.org/install/linux)
- Rust from [rustup.rs](https://rustup.rs), with `rustup target add aarch64-apple-ios`
- `zip`
- xtool, and Apple's iOS SDK. You download `Xcode.xip` from
  [Apple](https://developer.apple.com/download/all/?q=Xcode) with your account, accepting Apple's licence, and run
  `xtool sdk install <Xcode.xip>`. [xtool's guide](https://xtool.sh/documentation/xtooldocs/installation-linux) says which
  Xcode to take.

Then, in a copy of tiller's source:

```sh
ios/build.sh
```

The app is in `dist/tiller.ipa`.

### Sign it and install it

xtool needs `usbmuxd` to reach the phone, which most Linux distributions package.

1. Once, sign in with `xtool auth login` and choose the password. An API key needs a paid account. Signing in with a
   password uses interfaces Apple has not published, so xtool's authors suggest an Apple account made for this alone. Your
   password goes to Apple and nowhere else.
2. Connect the phone with a cable, unlock it and press **Trust**.
3. In tiller's source, run `cargo xtask install-ios`, which builds the app and installs it. To install the file from a release
   instead, run `cargo xtask install-ios <file>`, or `xtool install <file>` without the source. xtool registers the phone
   with your account, signs the app and installs it. If it fails right after **Trust**, run it again.
4. On the phone, turn on **Settings › Privacy & Security › Developer Mode** and restart.
5. Open **Settings › General › VPN & Device Management**, choose your account and press **Trust**.
6. Open tiller. When asked, **allow it to find devices on your local network**, or it cannot reach a printer at home. If
   you refused, turn it on under **Settings › Privacy & Security › Local Network**.

xtool puts a prefix of your account before the app's identifier, so the app is yours and you have nothing to change. To
build it under another identifier, run `TILLER_BUNDLE_ID=org.example.printer ios/build.sh`.

### Every seven days

With a free account **the app stops opening after seven days**. Renew it before then, or whenever it has stopped: connect
the phone and install the app again, as in step 3, with the same account. Install it over the old one, without deleting it
first, and your printers stay.

### Downloading files

On the Files page, open a file and press **Download**, or press **Choose**, mark several files or folders and press
**Download**. A single file arrives as it is, and several files or a folder arrive as one zip archive. They go into the
app's own folder, which the Files app shows under **On My iPhone › tiller** (**On My iPad** on an iPad). A file is never
written over: a name already there gets a number, such as `benchy 2.gcode`. Leaving the app or the printer ends a
download that is still running; press Download again.

### Uploading files

First bring the file into tiller, in one of two ways:

- **From the Files app.** Copy or move it into **On My iPhone › tiller** (**On My iPad** on an iPad). Folders in there are
  looked through too.
- **From another app.** Share the file, or open its menu, and choose tiller (**Open in tiller**). tiller copies it into
  that folder, under a new name if the name is taken, and opens the upload sheet with it chosen.

Then, on the Files page, open the folder on the printer it should go into and press **Upload**. Choose one or several
files, newest first, and press **Upload** again. Nothing is sent before that press, and no print starts by itself: a
finished G-code has a **Print** button, which asks like any other. A name already on the printer is asked about.

Files go one after another. Stay in tiller until they are done: leaving the app or the printer ends an upload, those
still waiting too, and you press Upload again. While a file is sent the phone holds a second copy of it for a moment, so
it needs that much free space. The files stay in tiller's folder until you delete them in the Files app.

### What a free account cannot do

- Keep an app running for longer than seven days without installing it again.
- Have more than three apps installed this way on one phone.
- Use Apple's push notifications, or give the app to others through TestFlight or the App Store.

tiller uses no push notifications. It closes its connection when you leave it. To hear that a print finished or failed,
set up [notices](notices.md).

## Android

For Android 8 and newer.

### Build the APK

No release carries an APK yet. You need a JDK 25, Android's SDK with `platforms;android-37.2`, its build tools and the NDK
named in [`android/app/build.gradle.kts`](../android/app/build.gradle.kts), and Rust from [rustup.rs](https://rustup.rs)
with `rustup target add aarch64-linux-android x86_64-linux-android`. Set `ANDROID_HOME` to the SDK's folder. Then, in a copy
of tiller's source:

```sh
cd android
./gradlew assembleRelease
```

The app is in `app/build/outputs/apk/release/app-release.apk`.

### A key of your own

Android installs an update over an app only if both are signed with the same key. Without a key of yours, the APK is signed
with a debug key that Android's tools made on that computer. Build on another computer, or lose that key, and you have to
uninstall tiller first, which forgets your printers. So make a key once and keep it safe:

```sh
keytool -genkeypair -keystore ~/tiller.keystore -alias tiller -keyalg RSA -keysize 4096 -validity 10000
```

Name it in `~/.gradle/gradle.properties`, a file for your eyes only:

```properties
tiller.signing.store=/home/you/tiller.keystore
tiller.signing.storePassword=your password
tiller.signing.alias=tiller
```

Then build again. Back up the keystore and its password. An identifier other than `tiller.phone` can be given with
`-Ptiller.applicationId=org.example.printer`. Leave underscores out of it, or signing in to Cloudflare cannot come back to
the app.

### Install it

Copy the APK to the phone and open it. Android warns that the file does not come from a store, and asks you to let the
app you opened it with install unknown apps. Allow it for this once, and turn it off again afterwards. Google Play Protect may
also ask before installing it. With the phone connected to a computer, `adb install app-release.apk` does the same.

On Android 17 and newer, **allow the local network** when tiller asks, or it cannot reach a printer at home.

### Follow a print

When a print is on, tiller keeps its printer connection in an Android foreground service. Android shows a progress
notification on the status bar and lock screen. On Android 16.1 and newer, tiller asks for the promoted ongoing form. On
older Android versions it uses the ordinary ongoing notification with its progress bar.

The notification carries the print's name, progress, layer and remaining time, together with the heater temperatures and
the reason a print is paused. If the connection is old, it says that the numbers are not up to date. Pause and resume work
from the notification. Cancel and emergency stop open tiller so the app can show their safety question or control.

Android may ask for permission to post notifications when the first print starts. The foreground service still keeps the
connection while that permission is refused, but Android may leave its notification out of the notification drawer.
