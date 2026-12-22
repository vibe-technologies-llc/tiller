# Code style

- **No comments, in any language**, doc comments, TOML, CSS, YAML, shell and Klipper configuration
  included. What a comment would say becomes a name, a type or a function; rationale goes into these
  rules. `cargo xtask comments` checks `.rs`, `.toml` and `.css`, and the `PostToolUse` hook
  `.claude/hooks/rust-edit.sh` rejects an edit that adds one.
- **Paragraphs by kind**: bindings, then assertions, then the next bindings, a blank line between. The
  subject of a test is its own paragraph.
- **Imports** are std, external, then `crate`/`super`, one merged `use` per crate. `rust-formatter`
  enforces it; never run `cargo fmt`.
- **Edition 2024, no `rust-version`** in any manifest.
- **Locks come from `parking_lot`**, enforced by `clippy.toml`; one held across an `await` is
  `tokio::sync::Mutex`.
- **`ahash`** only for maps whose keys no outsider controls. Object names, file names, namespaces and
  anything else off the wire keep the standard hasher.
- **Clippy pedantic** warns workspace-wide and fails the lint command. An `#[allow]` is local and on the
  narrowest item.
- **Modules are `name.rs` beside `name/`**, never `mod.rs`. A crate's `lib.rs` holds only `mod` and
  `pub use`.
- **Unbuilt paths return an error that names what is missing** (`GcodeError::MetadataNotBuilt`). No
  `todo!()`, `unimplemented!()` or panic stands in for one.
- **Time is passed in.** Logic takes the current moment as an argument, so tests never sleep.
- **Tests run under `cargo nextest`.** A test names the behaviour it holds, as a sentence.
