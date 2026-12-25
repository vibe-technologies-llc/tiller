---
name: android
description: Build the Android app, run it in the emulator against tillerd and tiller-sim, press things in it and screenshot it. Use when checking a change to android/ or to what tiller-mobile gives it, or when asked to build an APK.
---

# Building and running the Android app

Needs a JDK 25, the SDK with `platforms;android-37.2`, `build-tools`, the NDK named in `android/app/build.gradle.kts`, and
`rustup target add aarch64-linux-android x86_64-linux-android`. `ANDROID_HOME` names the SDK, whose `platform-tools` and
`emulator` belong on `PATH`.

| From `android/` | What |
|---|---|
| `./gradlew assembleRelease` | `app/build/outputs/apk/release/app-release.apk`, native library and bindings included |
| `./gradlew test` | The Kotlin tests, on this computer |
| `./gradlew lintRelease` | Lint, whose warnings are errors |
| `java-formatter .` | Formats Kotlin, Gradle and the version catalogue |

An APK of your own: `-Ptiller.applicationId=…`, and `-Ptiller.signing.store=… -Ptiller.signing.storePassword=…
-Ptiller.signing.alias=…`, better in `~/.gradle/gradle.properties` than on a command line.

# In the emulator

1. A printer: `tiller-sim` behind `tillerd`, as the `website` skill sets them up. From inside the emulator the computer is
   `10.0.2.2`, so `127.0.0.1:17480` is `10.0.2.2:17480` there.
2. `.claude/skills/android/emulator.sh start FOLDER [AVD]` prints `ready as emulator-5580`. Only `-gpu swangle_indirect` has worked
   without a screen; the other modes crash. `… stop FOLDER` ends that one and no other.
3. `adb -s emulator-5580 install -r app-release.apk`, then `adb … shell am start -n tiller.phone/.MainActivity`.
4. What is on the screen: `adb … shell uiautomator dump /sdcard/u.xml`, `adb … exec-out cat /sdcard/u.xml |
   python3 .claude/skills/android/screen.py`. With a text it prints where to tap: `adb … shell input tap $(… screen.py Stop)`.
5. Screenshot: `adb … exec-out screencap -p > shot.png`, then look at it.

- **The first start asks for the local network**, a question of Android's own over the app. Press Allow.
- **Test the release APK**, since R8 takes away what only reflection finds, JNA's above all.
- `adb … logcat -d -b crash` after every run. A crash shows as the home screen and nothing else.
- Looks to go through: `shell cmd uimode night yes|no`, `shell settings put system font_scale 2.0`, and sideways with
  `accelerometer_rotation 0` and `user_rotation 1`, each with the keyboard open too.
- Losing the process: `shell input keyevent HOME`, wait, `shell am kill tiller.phone`, start again. What was typed is still there.
- **A pause waits while Klipper heats**, in the simulator as in a real one.
