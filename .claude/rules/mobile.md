---
paths:
  - "crates/tiller-mobile/**"
  - "crates/tiller-bindgen/**"
  - "android/**"
  - "ios/**"
---

# The phone apps

Compose on Android, SwiftUI on iOS, over one native boundary.

```
tiller-client + tiller-link -> tiller-mobile (UniFFI) -> Kotlin, Swift
```

- **`tiller-mobile` is the only native boundary.** Front ends ask it for a snapshot when it says something
  changed, and draw it. No protocol, G-code or formatting is written in Kotlin or Swift.
- **A thread of ours waits in `Updates::next_blocking`** and makes the callback. The app calls `check_now`
  when it wakes, since a socket that died in a pocket looks alive until it is asked.
- It is the one crate that allows `unsafe`, for UniFFI's scaffolding; nothing in it is written by hand.
- **It is built with the `mobile` profile, which unwinds**, so a panic becomes an error in the app instead
  of ending it.
- **Bindings are generated**, by `tiller-bindgen`, and never committed or edited.
- **iOS is built from Linux with xtool**, Android with Gradle, as the owner's other apps are.
- **The connection closes in the background** and opens again in front. What a person must hear while the
  app is closed comes as a push, never from a socket held open.
- Controls are native to each phone. Targets are at least 44 points on iOS and 48 dp on Android, text
  follows the system's size.
