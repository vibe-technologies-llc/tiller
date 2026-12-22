---
paths:
  - "klipper/**"
  - "crates/tiller-gcode/**"
  - "crates/tiller-config/**"
---

# Adaptive purging

Our own answer to KAMP: prime the nozzle right beside the part about to be printed, so the first
travel is short, the bed wears evenly and the filament is ready. Written from the idea, not from KAMP's
files.

- **It is a Klipper macro, `TILLER_PURGE`, in `klipper/tiller-purge.cfg`**, called from the owner's
  `PRINT_START` after heating. Everything it decides is worked out inside Klipper: calling out to
  `tillerd` cannot be waited for, and a print never depends on us.
- **Where the part is** comes from `printer.exclude_object.objects` when the slicer labelled objects, and
  otherwise from the first layer's bounds, which `tillerd` reads from the file and leaves in the
  macro's variables just before it starts a print. A variable names the file it was measured from, so
  a stale one is never used. With neither, it purges at the front edge of the bed.
- **The first layer's bounds are the part's**: outlines of labelled objects when every one has them,
  otherwise extruding moves without the start code and the skirt. Slicers that call a brim a skirt
  (PrusaSlicer, Cura) are told apart by their settings, and a brim counts as part. Without layer marks a
  layer ends where the nozzle prints higher, and a lone line narrower than 5 mm before that is a purge.
- **No bounds rather than wrong ones**: unlabelled parts printed one after another, or a first layer longer
  than is read, give none, and the macro purges at the bed's edge.
- **Settings are `[purge]` in `tiller.toml`**, written into the macro's variables; a parameter on the
  call wins over them. Amounts are lengths of filament and flows in mm³/s, so a nozzle or filament
  change needs no retuning; the feed rate follows from them.
- **It never leaves the bed or crosses the part.** The front of the part is tried first, then left,
  right and back; every candidate is held inside `axis_minimum`/`axis_maximum` with a margin. Where none
  fits it says so in the console and does not purge.
- **It refuses to extrude cold or unhomed** in words, before moving.
- **It leaves the G-code state as it found it**: `SAVE_GCODE_STATE` and `RESTORE_GCODE_STATE` around
  everything, extruder mode included.
- The macro is rendered in tests with a Jinja engine against described printers, and the moves that come
  out are checked against the bed, the part and the amount of filament.
