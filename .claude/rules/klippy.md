---
paths:
  - "crates/tiller-klippy/**"
  - "crates/tiller-sim/**"
---

# Klipper's socket and the simulator

- A Unix socket carrying JSON objects ended by `0x03`, both ways. Replies are matched by `id` and come
  out of order; an object without an `id` is an update shaped by the `response_template` we subscribed
  with.
- Klipper refuses a request with `{"error": {"error", "message"}}`; the message is for the person.
- After connecting: `info`, `gcode/subscribe_output`, the remote methods, `list_endpoints`, `objects/list`,
  `objects/subscribe`. The last three are done again when Klipper turns `ready`. Klipper forgets all of it on a
  restart, so it is done again.
- `gcode/script` answers when the script is finished, which for a heat-up is minutes. It has no timeout,
  and nothing waits behind it.

## The link

`Klippy` is a cloneable handle on one connection and the one `Firmware` there is (`firmware.md` says what it owes). It is kept by a task that ends with the last handle, subscription,
listener or call.

- **`Link` is the state machine**: bytes in, requests queued in `Calls`, no socket and no clock. `connection.rs`
  moves the bytes. A reply to one of the link's own requests is dealt with where it is read, never in a task of its
  own, or an update read after it would be overwritten by the older answer.
- **`call` queues at once**, before it is awaited, so two calls keep their order. Dropping it takes back what is not
  written yet. The stop has a queue of its own, ahead of the other and without a limit, and dropping its call does
  not take it back. When Klipper goes, whatever has no answer ends in `HungUp`, sent or not, and nothing is sent later;
  what is asked while it is away ends in `Disconnected`.
- **Locks are taken in the order snapshot, board, calls**, so whoever holds a borrowed `Snapshot` stalls the reader and must not
  `follow`; calling and stopping are safe. Copy out what is needed.
- **Before `ready` only `webhooks`, `configfile` and `gcode` are subscribed to**, whatever was asked: `get_status` of
  a half-loaded object can take Klipper down. A stop during startup stays that way until the restart.
- **`Ready` is announced together with the full status**, so whoever hears it finds the printer's objects there. The
  state always comes from `webhooks`, never from `info`.
- **`Snapshot::process` is there only if the process listening on the socket is the one Klipper says it is.**
  Otherwise the socket is forwarded or in another container, and the number may be somebody else's here.
- **`Snapshot::before_the_link_went` is the last one before the hang-up**, there until Klipper speaks again. A word of Klipper's and the
  hang-up may be read in one go, and a watcher sees only the newest snapshot. `print/memory.rs` hears it out first, also before it takes a
  start whose answer was lost for a print, which the older word would else take back.
- **`subscribe` never fails.** While Klipper is away its initial status is empty; everything follows as an update
  once Klipper is ready. After a restart a subscriber gets its whole status again, with null for what is gone. The
  snapshot's status is empty while Klipper is away, so a print that ended with it is not taken for a running one.
- **`hold` keeps objects in the snapshot** with nobody reading updates; **`query`** asks once, and like a subscription
  only for what is safe before `ready`.
- **A slow subscriber has its updates merged into one**: the newest value is all a status is for, and the size stays
  that of the status. Output and state changes cannot be merged; `Events` keeps 1024 and answers `Missed` with the
  count, after which the state is in the snapshot. Events and status are separate queues, with no order between them.
- **A remote method has one holder here**, freed when its `Registration` is dropped; `split` parts that from the calls. Klipper
  never refuses a name: it calls everyone who registered it, and tells nobody who else did.
- **A macro calls a remote method while its template is rendered**, before any of the macro's own commands run and without
  waiting. From a file `print_stats` always still says `printing` then.
- Python writes `NaN` and `Infinity` into its JSON; they are read as null. A message that still cannot be read, or a
  refusal of one of the link's own requests, ends the connection, which is then made again.
- `Snapshot::runs_as` is the user behind the socket, as the kernel says. Everything in `info` is only Klipper's word.
- **`glance_at` asks a Klipper once and hangs up**, without a link: `info` and, only if that says `ready`, the objects. It is for the other
  printers of the host, and the caller bounds the time.
- `bridge` is a second connection, untouched in both directions, for `/klippysocket`.
- Tests run on tokio's paused clock (`start_paused = true`), so waiting to reconnect takes no time. Waiting for a
  state the simulator has not been advanced to spins until nextest ends it.

## The simulator

`tiller-sim` is that socket with a pretend printer behind it: heaters that warm, moves that take time, a
file that prints. It answers in Klipper's own shapes and words. It is a library so tests start one in
process, with time they control, and a binary for working by hand
(`cargo run -p tiller-sim -- --gcodes <folder> --speed 10`). A behaviour of Klipper's that a test needs is
added to the simulator, never mocked in the test.

- **Time moves only in `Simulator::advance`.** What was written to the socket before the call is read
  before time moves, so a test needs no settling. Awaiting a script that waits on heat, or on more than a
  second of queued moves, hangs until something advances: send it, advance, then read the reply.
- **An object that did not change costs nothing.** `Klippy::edition` tells the big ones apart by a count of their
  changes, and `Sight` builds each at most once a tick. The configuration, the mesh and the macros' variables are
  `Counted`, changed only through `change()`; a new big object joins them.
- What must first cross another task, such as `tillerd`, is awaited with `Simulator::until`.
- **`SimulatedPrinter` is the state machine**, without sockets or clocks: requests and elapsed time in,
  `Effect`s out. `Klippy` in it is one run of the host and is thrown away at a restart; `Plant` is what
  outlives it: temperatures, filament, an MCU still shut down, the configuration as saved. `Socket` moves the bytes.
- A command's refusal is a variant of `Refusal`, whose text is Klipper's, to the letter.
- Klipper's surprises, kept: a move is answered when queued, not when made; an unknown command is output and
  no error; a last line without a newline is not printed; a shutdown leaves the targets and turns a print
  to `paused`; after a shutdown `RESTART` ends in `error` and only `FIRMWARE_RESTART` helps; `gcode_move.speed`
  is in mm/min; `SDCARD_PRINT_FILE` with an empty name is an internal error and shuts the printer down, and so is
  `BED_MESH_CALIBRATE ADAPTIVE=1` over an object without a polygon; an adapted mesh is not saved to a profile,
  takes its area from the objects and scales the `PROBE_COUNT` asked for; a refused calibration has already cleared the mesh;
  `SAVE_CONFIG` with no saved section left does nothing, though the removal is still pending; `M114`, `M115`,
  `M118` and `RESPOND` still work after a shutdown; `SAVE_CONFIG` is not refused during a print, and ends it.
- Before `ready` only `gcode`, `webhooks` and `configfile` exist, and no `pause_resume/*`, as in a Klipper whose
  configuration has not loaded. A restart is 1 s without a socket, then 2 s of `startup`.
- Not as in Klipper: a query is answered at once rather than at the next quarter second, moves have no
  acceleration, the mesh does not bend them and is interpolated linearly, `SET_LED` does not wait for the moves
  before it, and a client that does not read is never hung up on.
- `CALL_REMOTE_METHOD METHOD=<name>` is a macro of the simulator's own, which calls that method with its other parameters.
- `Simulator::include` takes the text of a file of `[gcode_macro]` sections, there from Klipper's next start on, and
  `tiller-sim --include FILE` does so for a page with many of them. Their variables are real; called, they do nothing,
  as no template engine is here.
- `Simulator::read_config` names a `printer.cfg` on the disk, read with its includes at every start from then on. Its macros and the
  sections `virtual_sdcard`, `pause_resume`, `display_status` and `exclude_object` count, the rest of the printer stays the
  simulator's own. A missing include or a macro defined twice keeps it from starting, and `info` names the file. Only `*` is a
  pattern to it: it is a reader apart from the one in `tiller-macros`, so that one is not tested against itself.
  `tiller-sim --config FILE` is the same from the command line, for the page that sets Klipper up.
- Mesh profiles, the Z endstop (`Z_OFFSET_APPLY_ENDSTOP`), and Cartographer scan and touch models can be pending. The saved ones live as long as the
  simulator, and the one way `SAVE_CONFIG` fails is a configuration that cannot be written (`Simulator::protect_config`).
- `Simulator::dent_the_bed`, `tiller-sim --dent X,Y,DEPTH`, gives the bed a low spot that the next measurement finds. Measuring tells
  each point on the console as Klipper's probe does, `// probe: at X,Y bed will contact at z=Z`.
- `Simulator::without_probe`, `tiller-sim --no-probe`, removes `[probe]` and the `probe` object. The simulator implements `manual_probe`, `MANUAL_PROBE`, `TESTZ` (numeric steps and `+`/`-`/`++`/`--` bisection with `Z_BOB_MINIMUM = 0.5` and `BISECT_MAX = 0.2`), `ACCEPT`/`NEXT`, `ABORT`, and `BED_MESH_CALIBRATE` stepping point by point by hand without a probe (or with `METHOD=manual`), in Klipper's exact words and refusals.
- `Simulator::with_cartographer`, `tiller-sim --cartographer`, exposes `[cartographer]`, `[cartographer scan]`, `[cartographer touch]` (`unsafe_max_touch_temperature = 150`), `bed_mesh.zero_reference_position`, and the `cartographer` status object (`scan` and `touch` with `current_model` and comma-joined `models`). It implements `CARTOGRAPHER_SCAN_CALIBRATE` (`manual` answering at once with forced Z and post-`ACCEPT` sweep / post-`ABORT` unhoming, and `touch` requiring Z homed, a loaded touch model, and nozzle temperature/target within `150 + 2` °C), `CARTOGRAPHER_TOUCH_CALIBRATE`, `CARTOGRAPHER_TOUCH_HOME`, `CARTOGRAPHER_SCAN_MODEL`, and `CARTOGRAPHER_TOUCH_MODEL` with the plugin's exact v1.11.0 console lines (including `<a class="command">` formatting) and refusals, pending `cartographer scan_model`/`touch_model` items kept across `SAVE_CONFIG` (auto-loading only `default` on startup), and `Simulator::fail_cartographer_touch` / `--cartographer-touch-fails` for a touch calibration that answers `ok` while printing `"Failed to find reliable threshold in range …"`.
- `tiller-sim --no-filament` starts with the runout sensor finding nothing. `SET_FILAMENT_SENSOR` switches it, and one switched off
  pauses nothing.
- `Simulator::allow_extrusions_of`, `tiller-sim --longest-extrusion MM`, sets `max_extrude_only_distance`, 50 mm without it, from the
  next restart on.
- `Simulator::fall_silent` is a Klipper that hangs: its socket stays open and takes in nothing until `speak_again`.
- `Simulator::install` says which folder and log `info` names; without it they are those of a Raspberry Pi.
