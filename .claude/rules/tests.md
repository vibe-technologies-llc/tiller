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
    like an absent server, and lets our own listener bind beside it. Only Linux allows the two, so elsewhere the port is
    free meanwhile. A port let go of and bound again later may be another test's by then.
  - Notifications of different kinds have no order (klippy.md). `Client::hears` drops what comes before the one it waits for, so a test
    that also follows a status uses `hears_while_following`.
  - What is to happen while `tillerd` is away goes into `Printer::stopped_while`. Before the stop it is still seen.
  - A Klipper is ended in a test only after `knows_the_process_that_prints`: one nobody has looked at yet is out of sight, not gone.
  - A request heard by a pretend server is not yet an answer the app has. Wait for what the app shows.
- **A number worked out from rounded G-code allows for what the rounding makes of it**, not for the rounding alone: a thousandth
  on a path of a quarter of a millimetre is several thousandths on the bead's width.
- **What is costly to make is made once**: a `LazyLock` for a compiled template or a pattern of `proptest`, the primes in
  `tests/server/access/primes.rs` for RSA keys. Those keys are for tests alone and sign nothing real.
- **A test named `within_a_second` measures**, so nextest runs it alone, and first, while nothing has to be waited for.
- **Nothing is left in the temporary folder.** The desktop app saves its settings as it quits, after the test's own values
  are gone, so its folder comes from `test_folder::that_outlives_the_app`.

## Fuzzing what comes from outside

`fuzz/` is a project of its own outside the workspace, for `cargo-fuzz`, which needs nightly. `cargo xtask check` formats and lints it.

- **Run one from `fuzz/`**: `nice cargo +nightly fuzz run toolpaths corpus/toolpaths seeds/toolpaths -- -dict=dictionaries/gcode.dict
  -max_total_time=600 -rss_limit_mb=2048 -timeout=10`. The first folder is the one written to, so `seeds/` stays as it is.
  `corpus/` and `artifacts/` are ignored by git.
- **Dictionaries** are by kind of input: `json` for `json_rpc`, `rpc_batches` and `klippy_*`, `form` for `multipart`, `address` for `paths` and
  `requests`, `template` for `macro_check`, `theme` for `themes`, `klipper_config` for that target and `macro_setup`, none for `thumbnails`,
  `gcode` for the rest.
- **A crash, or an input that takes long, is mended in its crate with an ordinary test beside its kin.** Nothing in `fuzz/` stands in for one.
- **A target checks what is promised beyond not panicking**: read in pieces as read at once, written and read again the same, formatted
  twice as once, places on bounds of characters, limits kept.
- **A new target** is a file in `fuzz_targets/`, its `[[bin]]` in `fuzz/Cargo.toml` and small made-up seeds in `seeds/<target>/`.
- **What is private stays private** and is reached from outside: Klipper's frames through `Klippy::bridge()`, its messages through a pretend
  socket on a paused clock, forms and named paths through the router of `tillerd` called in process. `rpc_batches` calls only what looks.
- **A target keeps its folders under `tiller-fuzz` in the temporary folder.** libFuzzer ends without destructors, so the next start sweeps up.
- **Not reached**: `.ufp` and `.3mf` packages, the `Session` of the apps, the reader of `moonraker.conf`, the addresses of cameras.
