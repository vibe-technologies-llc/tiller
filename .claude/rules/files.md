---
paths:
  - "crates/tiller-files/**"
  - "crates/tiller-gcode/**"
  - "crates/tiller-server/src/files.rs"
  - "crates/tiller-server/src/gcodes.rs"
  - "crates/tiller-server/src/components/files*"
  - "crates/tiller-server/src/components/files/**"
---

# Files

- **`RelativePath::parse` is the only way an outside name becomes a path**, and `Address` (root and path) what it
  is used as. It refuses `..`, NUL and backslashes. Joining a raw string to a root is a defect.
- **Open first, then ask where it is.** `Handle` opens with `O_PATH`, which touches nothing, and reads the real path
  of what it holds from `/proc/self/fd`; `Files::standing` judges that path. Everything after goes through the
  handle, so a folder swapped for a link in between changes nothing. Never check a path and then open it.
- **A symlink is followed only to somewhere inside a root**, and gets the narrower access of the two roots, **or into a
  folder of `[files] linked`, read only.** Owners do link folders, so a refusal names the link and the setting, never where
  the link leads. A listing shows a link leading out with permissions `""`; an archive leaves it out; a copy of a folder
  copies links as links.
- **A listed folder is no root** (`linked.rs`). It has no name and no address, so only a link in a root leads there, and it
  is judged by the real path of what was opened, like all else. Installers link `mainsail.cfg` and KAMP's macros from
  folders beside `config`, whose files are updated by their own `git pull`: so nothing in them is written, moved or deleted
  through us, while the link itself is moved, replaced and deleted as one into a read-only root is. Where a root and a
  listed folder overlap, the root's access counts. A link in it that leads out again is refused, unless to a root or another listed one.
- **What is reserved wins over a listed folder, whichever is deeper**, `.git` in its own path included. A folder that holds the
  home, a root, a reserved place of ours or `tiller.toml`, `/` above all, would open more than its owner can mean, and one
  that lies in a reserved place of ours opens nothing: `Linked::apart_from` refuses both, at the start and at a
  `server.restart`. Klipper's source is not asked about there, since Klipper may name another later; it is closed all the same.
- **A listed folder that is not there is a warning in `server.info` until the next start**, and is followed once it comes, since Mainsail
  may be installed later.
- **A listed folder is not watched**, and nothing of ours goes stale by it: listings and downloads read the disk, and metadata counts
  only while it is the file's. Its G-code has metadata but no images, which cannot be written beside it.
- **Reserved folders** (`.git`, Klipper's source, secrets, the store) are never served or written. The deepest of
  roots and reserved paths wins, so `docs` is served out of Klipper's reserved source.
- **Klipper's folder is the owner's `[files] klipper`, else what `info` names, else what it named last, else `~/klipper`.**
  Its roots and its reserved source are one `Places` behind an `Arc`, replaced in one step, so every look-up sees
  the old ones or the new ones, never none. Our own places never change after the start. A root that is new is told as a
  `root_update`, as Moonraker does. What was named is kept in the item `tiller`/`klipper`, saved again after a fault, and checked
  again when read.
- **Whoever holds the socket is not trusted with paths.** `serve_klipper_where_it_says` takes only a folder with
  `klippy/klippy.py` in it that holds neither the home folder nor a place of ours and lies in nothing reserved, and
  only roots really inside it. `open_klippers_log` takes only a regular file named `*.log`, before and after links,
  owned by the user at the other end of the socket (`Snapshot::runs_as`, from the kernel) unless that is root. What is
  refused is logged, and `klippy.log` is then the one in `logs`. Rolling it over (`machine.md`) asks the same of it again,
  may rename it where no root is, and leaves the watcher to tell of it, as of Klipper's own rotation.
- **`moonraker.log` is `tillerd`'s own log**, never a file: a `moonraker.log` in `logs` is another program's.
- **`timelapse` and `timelapse_frames` are roots of ours** (`timelapse.md`), the second read only to everybody but `Files::keep`.
- **Every write is a `Scratch` renamed into place** (`.tiller-<run>-<n>.part`, hidden from every listing), so a file or
  folder is whole or absent. Dropping one removes it; `Files::sweep` removes those of earlier runs at the start.
  A folder is deleted by renaming it to one first. 64 MiB of the disk always stay free (`Limits::left_free_on_disk`), which a
  test changes with `Files::leave_free` to pretend a full disk.
- **`Files::rewrite` changes several small files as one** (`rewrite.rs`, for Klipper's configuration): each is written beside the old
  one first, compared once more with what the caller read, and renamed in the order given, a copy of the old one before it.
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
- **Every change goes through `announce`** in `components/files/announce.rs`, on the thread that made it or noticed it,
  once it is on disk. `metadata::follow` comes after it, and a reply waits for that.
- **A file from a root never runs as our website**: always an attachment, `nosniff`, and a policy that allows nothing.
- **An upload is finished at `Pace::Long` if it is rewritten** (`Files::is_rewritten_on_arrival`): unpacked or labelled.
- **An upload's fields come in any order**; Mainsail sends the file before saying where it goes. So it starts in the
  best folder known and is copied over if that turns out to be another disk.
- **Differs from Moonraker on purpose**: an archive holds whole folders, not only their first level, and names them by
  root; a linked file is as writable as the root it is in, and one in a listed folder is not.
- **`tiller.files.pack` is an archive streamed and never written**, ours, since `server.files.zip` leaves its file behind.
  The call checks the selection and refuses in zip's words; `Files::stream_archive` then shares `Archive` with `archive`,
  so links, reserved places, duplicates and names are the same. What differs: it breaks off rather than leave something out
  that was there and went, shrank or was replaced, where `archive` carries on. Nothing is looked for on the disk, so a full
  one holds nothing up. `severable.rs` swallows what a dropped `ZipWriter` still writes, so a broken archive never gets the
  end that would make it look whole. Deflate at its fastest; what is compressed already is stored.
- **G-code is read as a stream.** Files are hundreds of megabytes on a machine with one gigabyte.
  Metadata reads the ends of the file and only as much of the middle as a question needs.
- **`read_metadata` passes over a file once**: the first MiB beside its thumbnails, on to the end of the
  first layer if that is further (16 MiB at most), then the last MiB. It goes back from there only for a
  height set before the last MiB, and for the first layers of labelled parts printed one after another, found by halving
  with their labels and outlines (`purge.md`), 64 MiB at most. `tests/files/large_file.rs` in `tiller-gcode` counts what is
  read; a new question about the middle is counted there too.
- **Notes are gathered before the slicer is known**, since Cura signs below its values. A new key goes in
  `notes::KEYS`, sorted, and is given its field in that slicer's file under `slicer/`.
- **Where a slicer says nothing, the moves do**: heights, and the temperatures waited for (or a commented `; M109`,
  `; M190` or `; M191` before the first extrusion when no real wait appears, as Cura's Klipper start G-code writes).
- **Metadata differs from Moonraker's on purpose** where Moonraker drops or misreads what is there: every
  filament of BambuStudio is added up and kept in `filament_weights`, its `model printing time` total is read on Bambu
  printers too, its bed temperature is that of the chosen plate, Kiri:Moto's zero `firstLayerNozzleTemp` or
  `firstLayerBedTemp` falls back to `outputTemp` or `outputBedTemp`, an empty list or text is left out, and a purge or
  the final lift is not the print's height.
- **What the server adds to `Metadata`**: size, times, uuid, file name, `thumbnails` with their paths, and the file's last
  job as `job_id` and `print_start_time`.
- A QOI comes out as PNG, up to 1024x1024; a larger one stays QOI.
- Everything in a G-code file is untrusted: counts and sizes are capped before anything is allocated.

## Metadata and images

- **What is stored is always checked against the file.** A record counts only while its `GcodeStamp` (size, time and
  `READER`) is the file's. Nothing is remembered beside the store. A parser that reads more raises `READER` in
  `gcodes/record.rs`, and every file is read again.
- **A file's last job is part of its record** (`last_job`), written by the history. So it goes along with a move and is
  gone with what it belonged to when the file is replaced; a copy starts without one. Reading the same file again keeps it. A file
  without one is looked up in the history by its name (`Store::newest_job_of`), and that job counts if its metadata has this size and time.
- **Record and images change together, inside one `store.write` turn that looks at the disk again**, so a reading and a
  deletion cannot pass each other. Images are staged before the turn and renamed in it.
- **An image's name comes from the G-code's own path and its checked size**: `.thumbs/<stem>-<w>x<h>.<ext>`, beside the
  file. Without a 32x32 one we make it, padded to a square; Moonraker's can be narrower than its name says.
- A move carries the record, uuid included, and renames the images. A copy is read anew.
- **`Turns` lets two files be read at a time**, the newest request first, the look-over last. When the line is full the
  look-over reads the file later.
- **`metadata::look_over`** drops records whose file is gone, reads what has none, and then sends one `root_update`. It
  runs at the start, after a restore, when a folder arrives, and when an extended listing meets an unread file.
- **What a fault of the store kept out is owed** (`gcodes/owed.rs`, paid by `components/files/owed.rs`): the files to read, to
  forget and to carry along. One is tried every `Limits::save_again_after`, and only once it is kept come the others, so a
  full disk costs one reading at a time. While anything is owed the look-over reads nothing and adds to what is owed. Of
  more than 256 only that is remembered, and a look-over finds the rest once those are paid. Each payment looks at the
  disk again, so their order does not matter; a `root_update` follows once all are paid, since what a move carries along may
  come after the file was read anew. Lost with `tillerd`, whose start looks everything over.
- **Of two readings of a file the first one kept counts**, and the slower one is dropped with its images: two can run at once,
  when the watcher and a client ask. Otherwise it would write images the first owed, and nobody would be told.
- **Images a full disk kept out are owed by the record itself**, so a restart, a move and a restore keep the debt: the record
  lists them (`kept_out`) and its stamp carries `OWES_PICTURES` beside `READER`, which finds them without reading any JSON. The
  record counts as the file's all the same, and only `FilesError::NoRoom` makes such a debt.
- **`components/files/room.rs` is the one place that looks for room**, every `Limits::save_again_after` and only while something
  waits for it: images (`pictures.rs`) and packages (`packages.rs`). It is apart from what a fault of the store left owed,
  which would hold up the look-over for as long as the disk is full.
- **Images are paid by `pictures.rs`.** The file is read again only after all its images, those
  already there included, were found to fit by writing as many bytes beside it (`refuse_unless_pictures_fit`), since a quota or
  a lack of inodes does not show in the free space. Where one does not fit, the rest of its folder waits for the next time. A
  file that cannot be read is given up until it changes or `tillerd` restarts. A `root_update` follows, also where a
  `metascan` wrote them.
- What cannot be stored or written is still answered. An empty file, a `.ufp` still packed and anything else have no
  metadata: 404.

- **What the check of a G-code file found** hangs on its record's uuid (`gcode_checks`, `gcode-check.md`): it goes along with a move and is
  gone with the record.

## Packages

- **A `.ufp` uploaded to `gcodes` is unpacked as it arrives** (`package.rs`) into `<name>.gcode`, and the package is
  dropped. The G-code is what is announced once, refused over a file in use and started by `print=true`.
- **Its picture goes into the head of the G-code** the way a slicer writes one (`thumbnail_comments`), so it is read,
  moved and deleted like any thumbnail. Only a whole PNG of at most `LARGEST_PICTURE_IN_COMMENTS` bytes; without one
  the package is unpacked all the same.
- **A package is held to the size it says, and that is not believed.** One that says more than 100 times its own size and 16 MiB,
  or more than the largest upload, is refused, and `zip` ends one that yields more than it says as damaged. So what it says is
  the most it needs: there must be room for all of it before the first byte is written, and that is asked again before every
  write. `zip` holds the whole index in memory, so reading it is rationed to 1 MiB and a zip64 index is refused. A refused
  upload leaves nothing behind, and what was there stays.
- **One that arrives any other way is unpacked where it lies, by the look-over alone** (`Files::unpack_in_place`,
  `components/files/packages.rs`): copied, moved, in a folder that arrives, written by others, or there at the start. It
  is announced as the package it is, then as a `move_file` from the package to its G-code, so every name told was there
  when it was told. As in Moonraker, the G-code replaces a file of its name, and a copy's reply names the package.
- **It waits until the watcher has told of it as it is now** (`Known`), so one still being written is left alone, and it is
  looked at again before it is dropped. A link is dropped and what it leads to stays.
- **A refused package stays as it is, listed as a `.ufp`, and is not tried again** until it changes or `tillerd` restarts;
  the log says why.
- **Only `FilesError::NoRoom` is not a refusal but a wait** (`gcodes/short_of_room.rs`): our own limit, a full disk, a quota. The
  look-over leaves such a package alone until `room.rs` finds that it fits (`refuse_unless_package_fits`), which reads its index and
  picture and writes nothing, so one that never fits costs no writes. Where the disk seemed to have room and had not, as with a quota,
  it rests twice as long each time, since unpacking wears a card Klipper may be printing from. Lost with `tillerd`, whose start
  tries every package.
- **One whose G-code is in use is not refused but waits** (`Packages::left_while`): once `print.rs` names another file in use, or
  none, a look-over takes it. That is asked every `Limits::look_for_a_print_every`, and only while one waits, since a start
  that Klipper refused ends without a word from it.

## Objects without labels

- **`[files] enable_object_processing` has uploads labelled as they arrive**, under Moonraker's name and off by default
  as there: it rewrites a person's file, costs two passes on a Pi and room for the file twice, and a Klipper without
  `[exclude_object]` does not know the commands. Only G-code uploaded to `gcodes`, after a package is unpacked and
  before the file is announced. What arrives any other way (SMB, copied, moved) is left as it is.
- **Two passes, nothing kept but objects.** `ObjectLabels::missing_from` finds the objects and their outlines,
  `added_to` is a `Read` that gives the file with the labels in it. Both follow the same `ObjectMarks`, so they number
  the objects alike. An outline is the farthest point in each of 32 directions, not a list of points.
- **Only whole lines are added**, in the file's own line ending. The bytes that came never change, and a last line
  without a newline stays so: Klipper does not run it. A labelling that fails leaves the upload as it came, stores it
  and logs why.
- **One `EXCLUDE_OBJECT...` or `M486` command anywhere and the file is left alone**, as it is with no object found or
  more than 512, whose definitions would not fit where metadata looks for them.
- **The first mark of an object says whose marks count.** Cura: `;MESH:name`, which holds only within its layer, so
  `;LAYER:` and `;TIME_ELAPSED:` end it like `;MESH:NONMESH`. PrusaSlicer, SuperSlicer, OrcaSlicer, Slic3r:
  `; printing object NAME id:N copy M` and `; stop printing object`. ideaMaker: `;PRINTING:` names what
  `;PRINTING_ID:` numbers, -1 being no object, and `;PRINTING_TIME:` ends its layer. Kiri:Moto:
  `; start object id: N` and `; end object id: N`. Simplify3D and IceSL leave none.
- **What is outside every mark is no object**: skirt, brim, wipe tower, Cura's supports, start and end code. Moves
  swallowed there would leave the nozzle in the print. An object nobody ends is ended after the last line it draws,
  and no tool is changed inside one.
- **`EXCLUDE_OBJECT_START` stands before the travel to the object**, so that is left out with it. Retractions need
  nothing: Klipper makes up for one that an excluded object swallowed.
- **Two meshes of one name in a Cura file are one object**, cancelled together. Cura 4.10 numbers copies
  (`cube.stl(1)`); where one does not, nothing in a layer says which is which, and a guess would cancel the wrong one.
- **A name is letters, digits and `_`**, at most 60, numbered where Klipper, which upper-cases, would take two for one.
  An object that draws nothing is not defined.

## Changes made elsewhere

- **`Known` is what clients have been told is there.** `Files::watch` waits for quiet (250 ms, at most 2 s), then compares
  the disk to it and tells the difference, so events only say where to look.
- **Our own changes are silent because they update `Known`.** Every system call that changes a root runs in `as_ours`
  with the `Step` it takes, which the watcher cannot come between. One outside `as_ours` is announced twice.
- A move is recognised by inode, and by an arrival event or an equal size and time, since inodes are reused. A folder is
  told as one, what came with it is not.
- A file still being written waits until it is closed, or silent for a minute.
- **Losing events is normal**: an overflow or too much unsettled compares everything. Running out of watches or items, or
  a root that vanishes, is told once in `server.info`'s `warnings`; the rest stays watched.
- Only writable roots are watched, never `.thumbs`, `.git`, scratches or reserved folders.
- **What Klipper gives up is watched from then on.** `Step::Opened` puts what is in it into `Known` in the step that
  replaces the `Places`, untold since listings showed the folder all along, and rings the watcher, which adds its watches
  and compares the folder. So nothing changed between the two is missed.
