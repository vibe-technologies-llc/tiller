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
- Everything in a G-code file is untrusted: counts and sizes are capped before anything is allocated.
