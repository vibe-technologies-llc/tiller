---
paths:
  - "crates/*/tests/**"
  - "crates/tiller-desktop/src/**/tests/**"
  - "crates/tiller-desktop/src/**/tests.rs"
  - ".config/nextest.toml"
---

# Tests

The whole suite takes seconds, and stays that way.

- **Integration tests of a crate share a binary**, `tests/<name>/main.rs` with a module per subject. Each binary links
  everything again, about 80 MB for `tiller-server`. nextest runs every test in a process of its own regardless.
- **No test waits for a timer it could shorten.** Limits are passed in, so a test gives its own. A client that is
  still open keeps `tillerd` waiting for its farewell: drop it before stopping or restarting.
- **A test that shows nothing happens** waits for something sent after it, not for a time. Where only time can tell,
  the wait is as short as the machine allows.
- **What is costly to make is made once**: a `LazyLock` for a compiled template or a pattern of `proptest`, the primes in
  `tests/server/access/primes.rs` for RSA keys. Those keys are for tests alone and sign nothing real.
- **A test named `within_a_second` measures**, so nextest runs it alone, and first, while nothing has to be waited for.
- **Nothing is left in the temporary folder.** The desktop app saves its settings as it quits, after the test's own values
  are gone, so its folder comes from `test_folder::that_outlives_the_app`.
