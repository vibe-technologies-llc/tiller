---
paths:
  - "crates/tiller-files/**"
  - "crates/tiller-gcode/**"
  - "crates/tiller-server/src/components/files*"
---

# Files

- **`RelativePath::parse` is the only way an outside name becomes a path.** It refuses `..`, NUL and
  backslashes. Joining a raw string to a root is a defect.
- **A symlink is followed only to somewhere inside a root**, checked on the resolved path at the moment
  of use. Owners do link folders, so a refusal names the link.
- **Reserved folders** (Klipper's and tiller's own source, `.git`, secrets) are never served or written.
- **An upload is written beside its target and renamed**, so a file is whole or absent. The file being
  printed cannot be replaced, moved or deleted.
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
