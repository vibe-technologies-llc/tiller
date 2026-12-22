---
paths:
  - "crates/tiller-files/**"
  - "crates/tiller-gcode/**"
  - "crates/tiller-server/src/files.rs"
  - "crates/tiller-server/src/components/files*"
  - "crates/tiller-server/src/components/files/**"
---

# Files

- **`RelativePath::parse` is the only way an outside name becomes a path**, and `Address` (root and path) what it
  is used as. It refuses `..`, NUL and backslashes. Joining a raw string to a root is a defect.
- **Open first, then ask where it is.** `Handle` opens with `O_PATH`, which touches nothing, and reads the real path
  of what it holds from `/proc/self/fd`; `Files::standing` judges that path. Everything after goes through the
  handle, so a folder swapped for a link in between changes nothing. Never check a path and then open it.
- **A symlink is followed only to somewhere inside a root**, and gets the narrower access of the two roots. Owners
  do link folders, so a refusal names the link. A listing shows a link leading out with permissions `""`; an archive
  leaves it out; a copy of a folder copies links as links.
- **Reserved folders** (`.git`, Klipper's source, secrets, the store) are never served or written. The deepest of
  roots and reserved paths wins, so `docs` is served out of Klipper's reserved source.
- **Every write is a `Scratch` renamed into place** (`.tiller-<run>-<n>.part`, hidden from every listing), so a file or
  folder is whole or absent. Dropping one removes it; `Files::sweep` removes those of earlier runs at the start.
  A folder is deleted by renaming it to one first. 64 MiB of the disk always stay free.
- **The file being printed cannot be replaced, moved or deleted**, nor any folder above it.
  `Files` keeps no copy of which it is: `Files::unheld` asks the `Usage` given to `Files::open`, in `tillerd` the
  `PrintWatch`, right before each rename or unlink, and its guard is kept until after. While the file is not known,
  everything there is in `gcodes` is in use, and something new may still be put there.
- **A change is in hand before the question is asked**, and a start counts before it looks at what is in hand
  (`Files::refuse_if_in_hand`). So of a change and a `print.start` of the same file at least one is refused, and
  neither waits for the other: a start runs on a thread the emergency stop may need. A start from the printer's own
  display is not ours to refuse and can still come between.
- **A file in use is recognised by its name and by where it really is**, so a link to it or another root holds it too.
  A name not on the disk as written is compared without case, as Klipper looks it up.
- **An upload over it is refused before the body is stored only if both `root` and `path` came first.** Otherwise a
  later field may still say it goes elsewhere, and it is refused at the end.
- **A new name has no control characters**, since names end up in G-code commands. Old ones can still be read and
  deleted.
- **Every change goes through `announce`** in `components/files/announce.rs`, on the thread that made it, once it is
  on disk. What notices changes made elsewhere must go through it too, and is where one of ours is recognised.
- **A file from a root never runs as our website**: always an attachment, `nosniff`, and a policy that allows nothing.
- **An upload's fields come in any order**; Mainsail sends the file before saying where it goes. So it starts in the
  best folder known and is copied over if that turns out to be another disk.
- **Differs from Moonraker on purpose**: an archive holds whole folders, not only their first level, and names them by
  root; a linked file is as writable as the root it is in.
- **G-code is read as a stream.** Files are hundreds of megabytes on a machine with one gigabyte.
  Metadata reads the ends of the file and only as much of the middle as a question needs.
- **`read_metadata` passes over a file once**: the first MiB beside its thumbnails, on to the end of the
  first layer if that is further (16 MiB at most), then the last MiB. It goes back from there only for a
  height set before the last MiB. `tests/large_file.rs` counts what is read; a new question about the
  middle is counted there too.
- **Notes are gathered before the slicer is known**, since Cura signs below its values. A new key goes in
  `notes::KEYS`, sorted, and is given its field in that slicer's file under `slicer/`.
- **Where a slicer says nothing, the moves do**: heights, and the temperatures waited for.
- **Metadata differs from Moonraker's on purpose** where Moonraker drops or misreads what is there: every
  filament of BambuStudio is added up, its bed temperature is that of the chosen plate, an empty list is
  left out, a purge or the final lift is not the print's height.
- **What the caller adds to `Metadata`**: size, times, uuid, job, file name, and `thumbnails` with their
  paths. Moonraker also makes a 32x32 PNG of the largest image when a file has none that size.
- A QOI comes out as PNG, up to 1024x1024; a larger one stays QOI.
- Everything in a G-code file is untrusted: counts and sizes are capped before anything is allocated.
