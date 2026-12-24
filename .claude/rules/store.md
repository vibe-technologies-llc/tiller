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
- A write is one transaction. Nothing is acknowledged before it is committed, but for changes of the job queue (server.md).
- **The file and its backups are their owner's alone** (0600), since they hold password hashes and signing keys. An
  older store is closed to others on opening.
- Nothing is deleted by age unless the owner configured it.
- **`Store::open` takes the data folder** and keeps `tiller.redb` in it. A store that cannot be read stops the start
  and is left as it is. Every page is checked on opening, since `redb` may panic later on a damaged one, and its
  cache is ours to set: by default it grows to 1 GiB.

- **After one failed read or write `redb` refuses everything until the file is opened again.** `must_be_opened_again` asks
  it, by beginning a transaction and dropping it, which touches no disk and sees also what a panic or a swallowed
  error left behind. `StorePlace::open_again` never makes a file, so a store that is gone or damaged is not begun
  anew, and a store already at this schema is opened without a write of ours, so that it can be read on a full disk.
- **A commit that failed may have landed all the same.** Whoever tries again must write what cannot count twice:
  `keep_job` knows the newest job again by its file and start.

- `gcode_files` maps a path in `gcodes` to the file's stamp, uuid and metadata as JSON. The highest bit of the stamp's reader
  says that images are owed (files.md).
- `gcode_checks` maps the uuid of a record in `gcode_files` to what its check found, as JSON, with the checker's version and the
  fingerprint of the printer it was made for (`gcode-check.md`). `keep_gcode_files` drops the row of a uuid that is gone. It is in the
  backups, like the files' records.
- `last_print` holds one row while a print is on: its file, Klipper's process, and since when Klipper is out of reach.
  One that was let go stays, over by any clock, until Klipper speaks (server.md).
- `job_queue` holds one row, the queued jobs in their order as JSON: a field added later needs a default and no step. A job handed
  to Klipper is no longer in it (server.md).
- `stopped_klipper` holds one row while Klipper's service is stopped to roll its log over: the unit, systemd's name for the run
  and the boot (`machine.md`). It is in no backup, and a restore leaves it as it is.
- `spool_use` holds one row: the active spool and the filament not yet reported (`spoolman.md`). It is in no backup, and a restore leaves it as it
  is, since what it says of a spool Spoolman has taken by now. Its JSON gets a default for a field added later, and no step.
- `known_updates` holds a row per repository, and one for the packages of the system and for tiller: what was seen last, where it is and the way back
  (`updates.md`). `unfinished_updates` holds one while a repository is being moved. Both are JSON: a field added later needs a default and no step.
  They are in no backup, and a restore leaves them as they are, since they speak of folders on this disk.
- `lights` holds one row, from schema 14: strips, looks and scenes as JSON (`lights.md`). A field added later needs a default and no step. It is in the backups, and a
  restore is followed at once.
- `jobs`, `job_details`, `job_totals`, `last_job` and `newest_job_of_file` are the history, below.
- `imported_items`, `imported_jobs` and `imported_totals` remember what was last brought from a Moonraker, below.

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

- **`tiller_identity` holds just this printer's Ed25519 seed** in a table of its own from schema 13. It starts
  empty. The namespace is `FORBIDDEN`, so an import cannot supply it either. A backup leaves the table empty
  and a restore leaves the live row alone, even from a whole file. Otherwise two hosts could prove the same
  identity. Copying the live database itself copies the key.
- `users` holds a row per user: the Argon2 hash, and the seed their tokens are signed with while they are signed in.
  `access` holds the API key. No database call reaches either.
- **Restoring never brings an ended session back**: a signing key out of a backup is kept only if it is the one in use
  now. A backup older than these tables leaves the users and the API key as they are.

## The history

- **`jobs` holds a small row per job, `job_details` its metadata**, so passing over thousands to find a page of fifty reads
  little. Both are JSON: a field added later needs a default and no step. What others say of a job goes
  into `JobDetails`: the spools it used, and what sensors measured (`Measured`).
- **While a job goes on, a `Measured` has its `Tally`**: the unrounded value, the last one heard, how many, and what of it is reported. That
  is enough to go on after a restart, and for the store to add up a job it interrupts itself. It is dropped when the job ends.
- **`job_totals` has the totals of the sensors beside those of the jobs** (`Totals`). They are those of the job that ended last: a field it no longer
  had is gone, as Moonraker has it, one without a value keeps its own.
- **`last_job` holds the newest number given and the job in progress.** A number is never given again, unlike in
  Moonraker, or a file would show another one's job. At most one job is in progress: a new one interrupts one left over.
- **`newest_job_of_file` maps a file's name to its newest job**, so what a file was last printed as is one look, however long the history is.
  `write_rows` and the deletions keep it. An import, which moves numbers, and the step that made the table read every job once.
- **Totals are kept, not computed**, so deleting a job leaves them, as in Moonraker. A job counts once, when it ends.
- `keep_job` writes over a row only if it is the same job, so what was begun before a restore spoils nothing after it.

## What came from a Moonraker

- **`Store::import` is one transaction**: everything comes or nothing. What does not fit (too deep, too large) is
  told for that item, a fault of the disk ends it all.
- **Three are compared: ours, theirs, and what was last brought.** Of an item only a fingerprint is kept, of its JSON with sorted
  keys. What was not touched here follows Moonraker; what was changed or deleted here stays, and is told, unless
  `WhenDifferent::TakeTheirs`.
- **A job is known by its file and start**, and `imported_jobs` remembers it also once it is deleted here. One that both recorded, side by
  side, has the same file and ran at the same time: ours stays and it is not counted again.
- **Lists go by number, so older jobs need smaller ones.** Ours from the first later one on get new numbers above all given so far, as no
  number is given twice, and with them `last_job` and the records in `gcode_files`, whose JSON the caller changes. It is given the newest
  job of a file with it, where one of that file was brought.
- Of the totals only what Moonraker added since the last time is added to ours. Fewer jobs than then means that they were reset there.

## Backups

- **A new table goes into `replace_all_but_about`**, or backups lose it. A test compares the two.
  `last_print` is emptied there instead, both ways: a print in a backup is no print now. A job in progress in one is
  interrupted when it is restored.
- **`job_queue` is in no backup, and a restore leaves it as it is**: most of what was queued then has been printed since, and would be
  printed again by somebody who trusts the list.
- **What a backup is too old to know stays as it is** (`Knows`): accounts and the history are not emptied by it.
- They are in `backup/database`, Moonraker's folder, so its SQLite files may lie beside ours: listed and deletable, but
  not restored. `BackupName` is the only way an outside name gets there; a link in there is no backup.
- A backup is written from one read transaction into a new file and renamed into place.
- **Restoring works on a copy**, checked and brought to this schema, then replaces every table in one transaction. The
  store stays open. What a component remembers of it is stale afterwards: `Access` reads its users again in the same
  turn (`follow_a_restore`), the restore asks for `gcodes().look_over()`, and every client connects again (server.md).
