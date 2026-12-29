---
paths:
  - "crates/*/tests/**"
  - "crates/tiller-desktop/src/**/tests/**"
  - "crates/tiller-desktop/src/**/tests.rs"
  - ".config/nextest.toml"
  - "fuzz/**"
---

# Tests

The whole suite takes seconds, and stays that way.

- **Integration tests of a crate share a binary**, `tests/<name>/main.rs` with a module per subject. Each binary links
  everything again, about 80 MB for `tiller-server`. nextest runs every test in a process of its own regardless.
- **No test waits for a timer it could shorten.** Limits are passed in, so a test gives its own. A client that is
  still open keeps `tillerd` waiting for its farewell: drop it before stopping or restarting.
- **A test that shows nothing happens** waits for something sent after it, not for a time. Where only time can tell,
  the wait is as short as the machine allows.
- **A test may not count on what happens beside it**: many run at once, and then another task or process comes first.
  - A pretend server that goes away and comes back listens at a `HeldPort`, and so does whatever a test needs nobody to
    listen at. A socket bound with `SO_REUSEADDR` that never listens keeps the port from everybody else, refuses connections
    like an absent server, and lets our own listener bind beside it. Only Linux allows both (macOS lets connections to a
    bound, unlistening socket time out instead of refusing), so elsewhere the socket is dropped and the port is free meanwhile.
    A port let go of and bound again later may be another test's by then.
  - A thread paused longer than `WatchLimits::quiet` splits one burst of filesystem changes into several settlings:
    unrelated changes then arrive in the order they ran rather than sorted by path, and a recursive creation or `remove_dir_all`
    tells of children created or removed before the pause. Only an atomic `rename` is guaranteed to settle as one; compare
    independent changes without order and allow earlier child deletions (or later child creations) when testing a recursive step.
  - Notifications of different kinds have no order (klippy.md). `Client::hears` drops what comes before the one it waits for, so a test
    that also follows a status uses `hears_while_following`.
  - A state that passes by itself cannot be waited for after it has passed. Hold it with `NEVER`, or wait for a state that stays true.
  - A row may not be there when the first notification arrives. Consume notifications while polling, and make the predicate safe for empty rows.
  - What is to happen while `tillerd` is away goes into `Printer::stopped_while`. Before the stop it is still seen.
  - A Klipper is ended in a test only after `knows_the_process_that_prints`: one nobody has looked at yet is out of sight, not gone.
  - A request heard by a pretend server is not yet an answer the app has. Wait for what the app shows.
- **A number worked out from rounded G-code allows for what the rounding makes of it**, not for the rounding alone: a thousandth
  on a path of a quarter of a millimetre is several thousandths on the bead's width.
- **What is costly to make is made once**: a `LazyLock` for a compiled template or a pattern of `proptest`, the primes in
  `tests/server/access/primes.rs` for RSA keys. Those keys are for tests alone and sign nothing real.
- **A test named `within_a_second` measures**, so nextest runs it alone, and first, while nothing has to be waited for.
- **No test speaks to the session bus of whoever runs it.** `PretendDesktop` (`tiller-tray`, feature `pretend`) starts a `dbus-daemon` of
  its own with a pretend tray and notification daemon, and `Bus` names it; a window opened with no `Bus` has no tray.
- **Nothing is left in the temporary folder.** The desktop app saves its settings as it quits, after the test's own values
  are gone, so its folder comes from `test_folder::that_outlives_the_app`.

- **`the_lab_draws_every_part` is ignored**: it makes the pictures of the skill `ui-lab`, which runs it with the nextest profile `lab`.

## Fuzzing what comes from outside

`fuzz/` is a project of its own outside the workspace, for `cargo-fuzz`, which needs nightly. `cargo xtask check` formats and lints it.

- **Run one from `fuzz/`**: `nice cargo +nightly fuzz run toolpaths corpus/toolpaths seeds/toolpaths -- -dict=dictionaries/gcode.dict
  -max_total_time=600 -rss_limit_mb=2048 -timeout=10`. The first folder is the one written to, so `seeds/` stays as it is.
  `corpus/` and `artifacts/` are ignored by git.
- **Dictionaries** are by kind of input: `json` for `json_rpc`, `rpc_batches` and `klippy_*`, `form` for `multipart`, `address` for `paths`,
  `requests` and `camera_places`, `template` for `macro_check`, `theme` for `themes`, `klipper_config` for that target, `macro_setup` and the configuration lines in `colouring`,
  `moonraker` for `moonraker_conf`, none for `thumbnails`, `packages`, `session`, `camera_parts` and `video`, `gcode` for the
  rest.
- **A crash, or an input that takes long, is mended in its crate with an ordinary test beside its kin.** Nothing in `fuzz/` stands in for one.
- **A target checks what is promised beyond not panicking**: read in pieces as read at once, written and read again the same, formatted
  twice as once, places on bounds of characters, limits kept.
- **A new target** is a file in `fuzz_targets/`, its `[[bin]]` in `fuzz/Cargo.toml` and small made-up seeds in `seeds/<target>/`.
- **What is private stays private** and is reached from outside: Klipper's frames through `Klippy::bridge()`, its messages through a pretend
  socket on a paused clock, forms and named paths through the router of `tillerd` called in process. `rpc_batches` calls only what looks.
- **A target keeps its folders under `tiller-fuzz` in the temporary folder.** libFuzzer ends without destructors, so the next start sweeps up.
- **`packages`** uploads and unpacks a `.ufp`, made up or raw, and bounds what one costs in memory. A `.3mf` is not a package `tillerd`
  reads.
- **`session`** drives one `Session` through frames, lost links, presses and moments. Its `Ledger` holds that nothing goes out but what was
  pressed in this link and the reads of `ONLY_READS`: a read the session learns is added there.
- **The replies of `session` and `camera_places`** are `fuzz/replies.json`, recorded from `tiller-sim` behind `tillerd`, with a made-up
  machine. A call whose reply opens more of an app belongs there.
- **`camera_parts`** reads a stream of pictures at once and in small pieces, which must come to the same. **`video`** plays
  its input as a camera's video, and again between a good head and a good keyframe, which must still be shown.
- **`moonraker_conf`** goes through `tiller_server::import`, **`camera_places`** through `NetworkCamera`, `CameraAddress` and what a
  `Session` shows of webcams. Inputs starting with `hls` on a line of its own go through a pretend streamer behind
  the router with forced logins. The streamer hears no token and the signed pieces stay in the camera's folder. Those starting with `signalling` are posted to
  or deleted from a pretend streamer's cameras, which must hear nothing but signalling that receives.
- **A target may start several `tillerd`**: each `Scratch` is a folder of its own below that of the run.
