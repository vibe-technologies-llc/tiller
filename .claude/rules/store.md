---
paths:
  - "crates/tiller-store/**"
---

# The store

One `redb` file. `items` maps `(namespace, key)` to JSON, which is what Moonraker's database API
exposes; everything with a shape of its own gets its own table in `schema.rs`.

- `about/schema` holds the version. `Store::open` upgrades an older file in one transaction and refuses
  a newer one untouched.
- **A change of shape raises `SCHEMA` and ships its step and a test that opens the older shape.** A
  committed step is never edited.
- A key or namespace may be any text an outsider sends; it is data, never part of a path.
- A write is one transaction. Nothing is acknowledged before it is committed.
- Nothing is deleted by age unless the owner configured it.
