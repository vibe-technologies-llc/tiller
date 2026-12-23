---
paths:
  - "crates/tiller-store/**"
  - "crates/tiller-server/src/store.rs"
  - "crates/tiller-server/src/components/database.rs"
---

# The store

One `redb` file. `items` maps `(namespace, key)` to JSON, which is what Moonraker's database API
exposes; everything with a shape of its own gets its own table in `schema.rs`.

- `about/schema` holds the version. `Store::open` upgrades an older file in one transaction and refuses
  a newer one untouched.
- **A change of shape raises `SCHEMA` and ships its step and a test that opens the older shape.** A
  committed step is never edited. Steps are listed in `STEPS`, and `SCHEMA` is how many there are.
- A key or namespace may be any text an outsider sends; it is data, never part of a path.
- A write is one transaction. Nothing is acknowledged before it is committed.
- **The file and its backups are their owner's alone** (0600), since they hold password hashes and signing keys. An
  older store is closed to others on opening.
- Nothing is deleted by age unless the owner configured it.
- **`Store::open` takes the data folder** and keeps `tiller.redb` in it. A store that cannot be read stops the start
  and is left as it is. Every page is checked on opening, since `redb` may panic later on a damaged one, and its
  cache is ours to set: by default it grows to 1 GiB.

- `gcode_files` maps a path in `gcodes` to the file's stamp, uuid and metadata as JSON (files.md).
- `last_print` holds one row while a print is on: its file, Klipper's process, and since when Klipper is out of reach
  (server.md).

## Items

- **A row is a top-level key** with everything below it, so a nested write reads, changes and writes the row in one
  transaction. A row whose last field is removed goes too, and a namespace is there as long as it has a row.
- **`serde_json`'s `float_roundtrip` stays on.** Without it one number in eight changes in its last digit when a row
  is read, and every write to a neighbouring field would move it on.
- **Nothing is stored deeper than 100 levels**, a key's parts counted: `serde_json` reads no more than 128, and one
  such row would make its whole namespace unreadable.
- `Bounds` holds the size of a row and the number of namespaces. Namespaces are listed by leaping from one to the
  first key after it.

## Users

- `users` holds a row per user: the Argon2 hash, and the seed their tokens are signed with while they are signed in.
  `access` holds the API key. No database call reaches either.
- **Restoring never brings an ended session back**: a signing key out of a backup is kept only if it is the one in use
  now. A backup older than these tables leaves the users and the API key as they are.

## Backups

- **A new table goes into `replace_all_but_about`**, or backups lose it. A test compares the two.
  `last_print` is emptied there instead, both ways: a print in a backup is no print now.
- They are in `backup/database`, Moonraker's folder, so its SQLite files may lie beside ours: listed and deletable, but
  not restored. `BackupName` is the only way an outside name gets there; a link in there is no backup.
- A backup is written from one read transaction into a new file and renamed into place.
- **Restoring works on a copy**, checked and brought to this schema, then replaces every table in one transaction. The
  store stays open. What a component remembers of it is stale afterwards: `Access` reads its users again in the same
  turn (`follow_a_restore`), and the restore asks for `gcodes().look_over()`.
