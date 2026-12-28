---
paths:
  - "crates/tiller-server/src/import.rs"
  - "crates/tiller-server/src/import/**"
  - "crates/tiller-server/src/printer_cfg.rs"
  - "crates/tiller-store/src/import.rs"
  - "crates/tiller-store/src/import/**"
  - "docs/moonraker.md"
---

# Coming from Moonraker

`tillerd import` brings a Moonraker over: `--from` over its API into the store, `--config` out of its files into a `tiller.toml`.
What the store does with what is brought is in `store.md`, "What came from a Moonraker".

- **Only `GET` is ever sent** (`their_api.rs`), and a test holds it against the recorded Moonraker. What comes back is an outsider's: each answer,
  all of them together, the prints and the namespaces have a bound in `Bounds`, each answer a time.
- **It opens the store itself, and `redb`'s lock keeps it out while a `tillerd` runs.** That refusal is the design: a second writer
  could not damage the store, but the running server would remember the old one. A print goes on without `tillerd`, so stopping it costs
  nothing. `--config` alone needs the store only where there are notifiers or time-lapse settings.
- **Everything is read before anything is written**, then written in one transaction, so a Moonraker that goes away halfway changed nothing.
  The `tiller.toml` comes last: a second run finds the store as it left it and writes what is missing.
- **It runs as the data folder's owner.** Files of root's in there would keep `tillerd` out, so anybody else is refused.
- **A `moonraker.conf` in the `config` of another data folder is refused**, or one printer's settings would go into another's store.
- **`tiller.history.import` (`POST /tiller/history/import`) brings the prints alone into a running `tillerd`**, for the History page. It reads
  everything first, then writes within the store's turn, refused during a print. Prints get new numbers when older ones come in between, so
  every client connects again, as after a restore. What differs or was deleted here stays. A `tillerd` is refused as the source, itself above all, or
  its totals would count twice. Its words name no option of the command line (`words_for_an_app`).

## Out of the API

- Moonraker's own namespaces and those `components/database.rs` keeps from clients are left out; `webcams` comes from
  `server.webcams.list`, which names what older versions stored otherwise. A call that Moonraker refuses costs only what it was for.
- **A file shows the last print that was brought** (`gcodes/record.rs`), if that was of this version of the file, by size and time of change as the
  job's metadata has them. One read before the import learns it from the import, one read later from the history.
- A camera of its configuration goes into the store only without `--config`, else it would be there twice. One with the name of
  another one here stays out.
- **What sensors measured comes with each job**, of whatever shape, up to 64 KiB. Its totals do not: they are of fields Moonraker
  has configured, and ours begin anew. The import says so.
- The time-lapse settings come one by one, those of `[timelapse]` over those of the database, as the plugin has it. The plugin is on unless
  told otherwise and ours off, so `enabled` comes only where it is written, and else the owner is told.
- **No password is ever made up.** Moonraker gives no hashes, so users are named and nothing is stored for them. The API key and the active
  spool stay behind as well, named.

## Out of `moonraker.conf`

- **Its dialect is not Klipper's** (`conf.rs`): a comment behind a value needs a space before it, a deeper line goes on with a value, files are taken in
  where they are named and later ones win, an option of an older Moonraker may stand in `[server]`.
- **`carrying/known.rs` is the list**: what is taken and how it is called here, what is not and why. An option in neither is told
  as unknown, so nothing disappears in silence. What is built later moves from one to the other.
- **`tiller-config` judges**, not a copy of its checks: each option is tried against `ConfigFile::read`, and one that is refused stays out with the reason. A
  device or a camera is taken whole or not at all, as half of one might switch something it should not.
- **`[mqtt]` is taken before all others**, since a device or a sensor behind the broker is refused without it. The port is always written, as Moonraker's stays 1883 with TLS.
  Commands stay off, and that is told unless they were off before.
- **Templates are not run.** `{secrets.…}` and `{data_path}` are filled in where Moonraker takes a template; anything else is told.
- **The templates of plugs and sensors over MQTT are read** (`carrying/templates.rs`) for what our options say as well: a text for each command, the place of
  a state, and for each `set_result` a place and a factor. Whatever is beyond that small part of Jinja, a condition on the payload above all, is told with the option that takes its
  place and never guessed. A plug is then left out whole, of a sensor only that number.
- **A command that says `off` to switch on stays out**, since `payload_on` is also read as a state (`mqtt.md`).
- **Each `history_field_*` is judged by `tiller-config`** and stays out by itself.
- The table is written, never a `Config`, whose secrets serialise as "hidden". A reason never repeats a secret.
- **Nobody is let in who was not before**: without `trusted_clients` only this computer is trusted, not the home as by default.
- **`tiller.toml` is written beside, 0600 and `create_new`**, in the data folder, which no root serves. The same text again is no new file.
- **`[update_manager <name>]` of the type `git_repo` becomes `[repository.<name>]`** (`carrying/repository.rs`) if its folder is there and holds a
  `.git`; other types are told. `requirements` comes only where Moonraker had an environment, or an update that changes it is taken for one that needs
  none; one that changes it without a `virtualenv` is refused, so an `env` is told and not guessed from. Services are those Moonraker would restart: by
  default the section's name, only where `moonraker.asvc` or `tillerd` itself knows it. `klipper` is written as it is, and where the data folder is not
  the usual one the owner is told to check the unit's name. `klipper` and `moonraker` themselves get no section.
- **`[wled NAME]` becomes `[wled.NAME]`** if it is reached over HTTP; one on a serial port is told. `chain_count` and `color_order` stay behind, as the WLED says those itself.
- A `[notifier]` becomes a receiver whose id is made of its name, so it is the same one each time. One that posts JSON
  becomes the service `apprise_json`, which sends Apprise's fields, with its login. Headers, other methods and renamed fields, which Apprise reads
  behind a `?`, are not taken, and then the notifier stays out, or it would be refused at every notice.

## What `printer.cfg` lacks

`printer_cfg.rs` says in `server.info` (both `missing_klippy_requirements` and `warnings`) which of `[virtual_sdcard]`, `[pause_resume]` and `[display_status]` Klipper has not loaded, by
its own list of objects, and when it prints out of another folder than our `gcodes`. The folder is asked for once each time Klipper gets ready.
