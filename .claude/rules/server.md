---
paths:
  - "crates/tiller-server/**"
  - "crates/tiller-config/**"
---

# The server

- **`Registry` is the one list of endpoints.** `registry.add(METHOD, route, handler)` serves a handler
  over HTTP, WebSocket and anything added later. A handler takes `Context` and typed parameters and returns
  a typed reply. A name or route added twice stops the start.
- **`Context` says who is asking**: the `App`, the `Visitor` and, when there is one, the `Connection`. Over
  plain HTTP a connection is there only if the query names it (`connection_id`), as in Moonraker. A handler
  that makes no sense without one goes in with `add_for_connections` and is handed it.
- **A feature is a file under `components/`** with a `register` function, listed in `components.rs`.
- **What is not JSON in and out is no `Endpoint`.** Uploads and downloads are plain axum handlers, returned as a
  `Router<App>` by their component and merged in `components::transfers`, so `origin.rs` stands before them too.
  They take a `Caller`, which gives up the `App` only through `Caller::admitted`, asking `Access::admit` with a
  method name of their own (`server.files.upload`, `server.files.download`). A wildcard route that means a
  registered method calls it through `Context::call`.
- **`App` is a cheap clone** holding what components share: `app.firmware()` is the link to what runs the printer (`firmware.md`), `app.print()`
  knows whether a print is on. It starts the link, so it is made inside a tokio runtime. Without `klippy.socket`
  the link looks at `/tmp/klippy_uds`, and without `files.data` the store is made in `~/printer_data`, so a test
  always sets both. `~/klipper` is assumed only by a `Host` with a home, which `App::new` alone gives it. `gcodes().until_looked_over()` waits for the files to be settled.
- **`app.host()` is the computer `tillerd` runs on** (`machine.md`). `App::new` alone looks at the real one;
  `App::assemble` takes `Machine::absent()`, which knows nothing, samples nothing and has no D-Bus, and a test about
  the host brings its own through `App::assemble_on`. So no test can reach the owner's services.
- **`WayOut` is the one way to the internet**, held by `Host`: `App::new` alone has a real one, `App::assemble` has none, and
  a test brings a pretender's address and certificate through `Host::with_way_out`. So no test can reach a real service.
- **Every queue is bounded.** A WebSocket client that stops reading is disconnected; it never slows
  Klipper's reader or another client.
- **`Limits` holds every bound**, so a test can shrink them. Replies wait for room in a connection's queue;
  a notification that finds it full drops the client. The two are counted apart, so a burst of calls never
  costs a client its connection.
- **`App::notify` tells everyone**, `Connection::notify` one client. Both only queue, so any code may call them.
- **`server.restart` starts again in the same process**, which systemd does not notice and a print does not feel, so it
  is not refused during one. The configuration is read before anything is stopped, and one that does not load, or whose
  `[files] linked` or `[cameras.paths]` would keep `tillerd` from starting, refuses the restart. Then every client is hung up on
  without a close frame, as after a restore, the one that asked after its answer.
  `serve` returns `Ended::ToStartAgain`, and `main.rs` makes a new runtime. `Release` is over once nothing of the old
  `App` is left, the thread that watches the files included; until then the store is locked. Signals are watched on a
  thread that outlives every round, so none is missed between two.
- **Klipper being away is normal.** The server starts, serves and says `disconnected` without it.
- **Blocking work** (files, `redb`, hashing) runs in `spawn_blocking`.
- **Files are worked on through `FileWork::run`**, which moves it off the runtime. `Pace::Long` (copying, zipping)
  waits for one of `Limits::long_file_work` turns, so it cannot use up the threads everything else needs.
- **What a component does without being asked** runs in `components::run`, which `serve` polls beside the server, so it
  ends with it.
- **The store is worked on through `app.store()`**, `read` or `write`, off the runtime. They get their turn in the order
  they asked, so a client's saves land as sent; a handler therefore asks before any other `await`. Whatever needs
  the store to itself (compacting, backups) is a `write` too.
- **The store is mended in the turn that meets the fault's traces** (`store.rs`): each turn asks whether it is in order and
  opens it again first if not, alone with it, so the order of saves stays. The call that met the fault is told that it failed and is
  never repeated for its caller, since its commit may have landed. Opening checks every page, so it is tried once per
  `Limits::reopen_store_every`; until then, and while it fails, calls are refused with a 503 that names the likely full disk.
- **What saves without a client to tell of it tries again itself**, every `Limits::save_again_after`: `print/follow.rs`,
  the history, the job queue, the time-lapse's recordings, what notices told, the filament used, and the metadata, images, packages and Klipper's folders of the files component. An
  answer that a save failed means that nobody knows what is on disk.
- **What may take all the memory or time it gets is done by a program apart** (`apart.rs`), `tillerd` started again with a hidden
  argument: checking G-code and trying macros out (`gcode-check.md`).
- **The website is embedded** by `web.rs` from `dist/web` in a release build and read from there while
  developing. An unknown path under an API prefix is a 404, any other gets `index.html`.

## Calls

- **Calls of one connection start in the order they came** and then run side by side: `start_in_turn` polls
  each once before the next is read, and spawns what is left. A handler that must keep the order of two
  G-code scripts therefore hands its script on before its first `await` that can wait. A batch is the same as
  its calls sent one by one, its answers gathered; Moonraker runs them one after another.
- **A call once started is finished**, even if the client leaves, so no handler stops halfway. A panic in one
  is a 500 for that call alone.
- **1024 calls may run per connection**, further ones are refused with 429. `printer.emergency_stop` is not
  counted.

## Parameters

A handler declares the types it wants and never converts. `params.rs` is a deserializer that turns what came
into them, over every transport, as Moonraker's `get_int` and its siblings do: `"5"` into a number, `"true"`
into a bool, `"a,b"` into a list, a number into text. So a plain `?count=5` works, and the type hints matter
only for a parameter typed `Value`, which gets what was sent.

- `Option` or `#[serde(default)]` makes a parameter optional; without either, leaving it out is refused.
- `#[serde(flatten)]`, untagged and internally tagged enums see the raw JSON: serde buffers them, and the
  conversion is lost. Do without them in parameters.
- NaN and infinity are refused, unlike in Moonraker. So is a JSON body that cannot be read, which Moonraker
  ignores: a call would run without what the client meant to say.

## Who may come in

- **`Access::admit` is the one gate**: connecting, identifying, hearing notifications and every call go through
  it with a `Visitor` and a `Purpose`. The website itself is not behind it. Signing in, `access.refresh_jwt`,
  `access.info`, `tiller.access.prove_identity` and an `identify` that brings a credential are open to a stranger.
  Other calls are refused with a 401, `-32602` over JSON-RPC, as in Moonraker.
- **A stranger may ask the printer to prove itself.** `tiller.access.prove_identity` or
  `POST /tiller/access/prove_identity` takes `{"challenge":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"}`
  for 32 zero bytes and answers `{"public_key":"…","signature":"…"}`, all three in unpadded base64url.
  Only the bytes `tiller printer proof v1`, a zero byte and exactly 32 decoded bytes are signed, never a JWT
  or a camera token. The key is separate from all users' keys. `Access` reads or creates it on first need
  in one store turn and holds it for the life of the app. `Limits::proofs_per_second` and `proofs_per_address`
  bound the work and the address book independently of logins, with one count for an IPv6 /64.
- **Whoever calls through the MQTT broker is a `Visitor` too**, with fewer rights than any other (`mqtt.md`).
- **A `Visitor` is judged once**, by `Access::visitor`, when the request or the connection comes in, so a one-shot
  token is spent once and an expiring token ends no open connection. In Moonraker's order: access token, one-shot
  token, API key, forced logins, trusted network. A wrong access token or API key is refused even at home.
- **`admit` hashes nothing, waits for nothing and takes no time**: it stands before the emergency stop. The stop is let
  through from a trusted address whatever stale credential came along, unless logins are forced. Passwords are
  hashed in two lines, for those already inside and for strangers, so strangers never fill the owner's.
- **Rights end at once.** Each user signs with a key of their own, kept in the store. Signing out drops it, deleting
  drops the user, and `admit` looks it up at every call, notification and status update; the bridge is closed. A new
  API key leaves open connections alone, as documented. A restore has everybody judged again.
- **The address of a streamed archive is its own credential** (`components/files/pack.rs`, files.md), since a browser's
  download sends no header. `GET /tiller/files/packed/<secret>` takes no login but admits whoever asked again, so signing out
  ends it. It is 256 random bits, kept in memory only, good once and for `Limits::packed_address_lasts`; a HEAD does not spend
  it, the oldest goes when `packed_waiting` are kept, and unknown, spent and expired are one 404. The guard for origins and
  hosts stands before it and does not log the secret. `packed_at_once` archives are made at a time, on their own turns and
  not `Pace::Long`'s; one more gets 503 and keeps its address. A reader that stops for `packed_stall` or leaves ends the work.
  The body ends only when the worker says it is whole, so anything else breaks the chunked reply off.
- **A camera token opens the pictures of one camera and nothing else** (`access/camera_token.rs`, cameras.md): the ID of a user's
  signing key, an end, and that key's signature over both and the camera's `uid`. So nothing is listed anywhere, and it ends with the
  login as the user's other tokens do. It does not name the user, since addresses get around. That of a streamer's camera holds what the
  streamer is asked for in place of the `uid`, under a name of its own (`CameraSeen`). HLS signs the kind and public path
  too, and every piece keeps the first playlist's end (cameras.md). What is signed is a JSON list, which no
  access token's `header.claims` can be, nor the other way round. It makes no `Visitor`: only the routes of the pictures ask
  `Access::camera_pass`, after `admit` refused. Users get one where `without_a_credential` would not let them in; a holder of the API key
  can send that with the picture, and whoever came through Cloudflare has every picture signed there. It is not tied to an
  IP address, since a browser may take IPv4 for one request and IPv6 for the next.
- **Sign-ins are slowed per address** (an IPv6 /64), never per user, or a stranger could lock the owner out. An unknown
  user costs the same hashing and hears the same words as a wrong password.
- **`caller.rs` makes the `Visitor`** of every request, as an extractor, so no handler reads an address by itself.
- **`X-Forwarded-For` counts only from `access.trusted_proxies`**, loopback by default, read from the right. From
  anybody else it does not change the address, and takes away the trust their network would have given.
- **A stranger's WebSocket takes one of `Limits::strangers` places** until they sign in, so strangers cannot use up
  `Limits::connections`.
- **`hosts.rs` refuses a `Host` that is not ours**, before anything else: a rebound DNS name passes the same-origin
  test. Ours are addresses, single words, `.local` names, this host's name, `server.allowed_hosts` and `cloudflare.host`.
- **Differs from Moonraker on purpose**: a failed sign-in is a 401 with the same words for every cause, and pictures
  under `/server/files` need admission too, so a signed-in client outside the trusted networks that sends no login with them
  shows none. LDAP is not there. Fluidd has a login; Mainsail has none, and says `Unauthorized` where one is needed.
- **`origin.rs` stands before every route.** A request with an `Origin` that is neither our own host nor in
  `server.allowed_origins` is refused with 403, plain HTTP included: a form on any page can post to a printer
  without asking CORS first. No `Origin` passes, since slicers and apps send none.
- **A GET changes nothing.** An `<img>` on a foreign page sends no `Origin` and cannot be told apart. Under
  `/printer` only `info`, `objects/list`, `objects/query`, `gcode/help` and `query_endstops/status` answer one, and
  a POST as well. Everything else there is POST alone, what is passed through included, since we cannot know what
  it does. Moonraker takes a GET for some of it; clients that send one get a 405.
- **A credential is a `Secret`**, which does not print. Parameters and error texts are not logged.

## Being found

`beacon.rs` announces `tillerd` as `_moonraker._tcp.local`, as Moonraker's component `zeroconf` does (`zeroconf.py` is the
reference), so that apps list the printer without an address typed.

- **`Host` says where**, as it does for `WayOut`: `Announcing::TheNetwork` for `App::new` alone, `Nowhere` for `App::assemble`, and a
  test brings `OnlyThisComputer` with a UDP port of its own, over loopback. So no test announces anything to anybody. By hand it is tried
  in a network of its own: `unshare -rn`, an interface of the kind `dummy`, and both ends in there.
- **Announced where it listens**: on every network but loopback, over IPv4 alone behind `0.0.0.0`, on the one network of a
  single address, and not at all behind a loopback address or with `server.announce = false`.
- **The name is `Tiller @ HOST`, or `Tiller PORT @ HOST` on another port than 7125**, so two printers of one host differ. One that is taken gets a
  number from the library, as mDNS asks. The records are Moonraker's: `uuid`, `https_port`, `version`, `route_prefix`.
- **The host behind it is `tiller-HOST.local`, one for each `tillerd`**, never `HOST.local`. That one belongs to the computer's own
  responder, which would take ours for a rival and rename the computer; and one `tillerd` leaving would take a shared one away from the other.
- **Nothing of the person's is told but the host's name.** `uuid` is a hash of the machine's ID and the data folder, the same after each start and
  kept nowhere.
- **No failure stops anything**: no multicast, a container without it, a port held by somebody else are warnings. The
  library watches for networks that come and go.
- **It says goodbye at the end**, within `Limits::farewell` and after everything worth more, so apps drop the printer at once.
- Being found lets nobody in: `Access` and `hosts.rs` decide as ever.

## The door to Cloudflare

`cloudflared`, the owner's, carries requests from Cloudflare to `tillerd`. Cloudflare Access signs each one it let through,
WebSocket upgrades included, in `Cf-Access-Jwt-Assertion`. `docs/remote.md` is the owner's guide.

- **`origin.rs` stands at the door for every route**, the website, `access.info` and the emergency stop included: with
  `[cloudflare]` set, a request whose `Host` is `cloudflare.host` needs a good assertion or is a 403 that says what is wrong,
  and a 503 while the keys cannot be had. No 401, which clients answer with a login that would not help. An API key or a
  token does not stand in for the assertion. The cookie `CF_Authorization` is not read, since Cloudflare does not promise it.
- **Good means**: RS256 and nothing else, a key of the team's by its `kid`, `iss` the team, `aud` naming the application, `exp`
  ahead, `nbf` (or `iat`) not more than a minute ahead, `type` not another than `app`, one header, and a name in it. What
  costs nothing is asked first, so that only what looks right can have keys fetched.
- **Under any other name the assertion means nothing**, and is not looked at.
- **What came through Cloudflare is never trusted by its address**: any header `cf-*` or `cdn-loop` takes that trust away, with
  or without `[cloudflare]`, whatever `Host`, `X-Forwarded-For` and the peer say. Cloudflare always sends some, a client
  outside cannot take them off, and at home they only cost whoever forged them. So an app sends no header `cf-*` to
  the address at home. A tiller credential still works there.
- **What cannot be seen**: a tunnel that carries bare TCP or a whole network, and a proxy between that strips those
  headers and names no address. Both look like the peer they come from, as any port forwarding does.
- **`cloudflare.host` cannot be a name used at home** (a single word, `.local`, an address), or the setting would shut the home out.
- **A bearer beginning with `oauth:` is Cloudflare's own**, shown to it by an app that signed in with Managed OAuth, and not
  taken for a login of ours on a request that came through Cloudflare. Anywhere else it is refused like any other.
- **A `Voucher` is what an assertion comes to**: a name and an end. It lets in where at home the network would, in the same
  place of Moonraker's order, and `force_logins` does not ask such a visitor again: a credential sent along counts first
  and a wrong one is refused, but never keeps the emergency stop from them.
- **Who it is**: `access.get_user` gives the e-mail address as `username`, or the client ID of a service token, with the source
  `cloudflare`. It is no user of ours: not listed, no password, and signing out is Cloudflare's, which the refusal says.
  `access.info` tells them `trusted` and no `login_required`, since a client shows its login page by those.
- **The address is stored in one place**, `user` of the jobs they started and of those they queued until these leave the queue, and
  held in memory with a connection. `Voucher` prints without it, and no log line carries it.
- **A connection ends when its assertion does**, the bridge too, whatever other credential it brought. Cloudflare looks only at the
  upgrade, so nobody else would ever end it, and somebody taken off the list would keep the printer for as long as a
  window stays open. It is broken off without a close frame, after what has arrived is carried out, as after a restore.
  Someone shut out before that keeps an open connection until then: an assertion cannot be taken back.
- **Keys are fetched when an assertion names one we do not know**, never at the start: one look at a time, at most one per
  `Limits::look_for_cloudflare_keys_every`, failed ones counted, each within `Limits::cloudflare_answer`. Only those at the door
  wait for it. They are kept in memory, looked at anew in the background after `Limits::cloudflare_keys_stay_fresh`, so
  that one taken back is forgotten, and stay good while that fails.
- **The website's files say `no-cache`**, or Cloudflare would keep those of an older `tillerd` for hours.

## Slicers that speak OctoPrint

- **`components/octoprint_compat.rs` is Moonraker's component of that name**: plain axum handlers under `/api/`, since
  they answer bare JSON and have no JSON-RPC method. It answers what PrusaSlicer, OrcaSlicer and Cura ask, and says
  of the printer only what Moonraker says.
- **There is one upload.** `POST /api/files/local` belongs to the files component and is `/server/files/upload` with a
  `Location` under `api/files/moonraker`, where Cura then posts `select` to print what it sent.
- **Each is admitted under the method it amounts to**: `printer.gcode.script` for a command, `printer.print.start`
  for `select`, `printer.print.pause`, `resume` or `cancel` for `POST /api/job`, `octoprint_compat` for what only reads.
- **`/api/printer/command` runs each of its commands** and answers `{}`, refused or not, as Moonraker does: Cura's jog
  ends in the `G90` that must still run when the move before it was refused.
- **`POST /api/job` is ours, not Moonraker's**: Cura's OctoPrint plugin (`fieldOfView/Cura-OctoPrintPlugin`) has its
  monitor's buttons there. It posts `{"command": "pause"}` to pause, the same to resume a job `GET /api/job` called
  `Paused` and `start` for one it did not, and `{"command": "cancel"}` to abort. A `pause` without an `action` is
  OctoPrint's `toggle`, decided from what Klipper reports. With nothing printing or paused it is a 409. A refusal is
  told in Klipper's words. `start` and `restart` are unsupported in every state: there is no selected file, and no print
  starts from here.

## The printer

- **`print.rs` is the one place that says whether a print is on**, and which file. `print().refuse_if_on()` stands in
  front of whatever safety.md refuses: it asks Klipper itself, then takes either its answer or what `current()` knows for a print. `current()`
  asks nobody, and `Files` uses it through `Usage` (files.md). What Klipper
  has not told yet counts as a print. A start of ours counts from the call on, not from the status that shows it a
  quarter of a second later; check and mark are one step, so of two starts at once one is refused.
- **`print/memory.rs` remembers the last print Klipper told of**, for when Klipper is out of reach; `current()` learns
  from the snapshot at each call, so nothing remembered outlives a word from Klipper. A start whose answer was lost with
  the link is remembered too. `print/follow.rs` keeps it in the store as it changes, and looks for
  Klipper's process every second while the link is down. A process still there holds the print without end: the
  way out is ending it on the host. One out of sight is given `Limits::print_out_of_sight`, by the wall clock, which a
  restart does not extend.
- **What of it is not in the store yet when `tillerd` stops is written then** (`print::keep_at_the_end`), after everything else has
  ended and for `Limits::farewell` at most: a print that began as we were stopped would else be unknown to the next `tillerd`, and a
  reboot be let through while Klipper is out of reach. It counts as saved once the write is done, not once it is asked for.
- **A print that was let go stays in the store until Klipper speaks again**, marked as over by any clock. The history and the notices
  write its end on their own, and `tillerd` may stop before they have: the next one lets it go again at its first look, so
  no job is left open until Klipper is back. The process that told of a print counts as its own even if it was identified
  only after the link was gone.
- **`print.start` is refused while a print is on**, by us: Klipper's `SD busy` waits behind the command being
  printed, and would become a late start if the print ended with it.
- **An upload with `print=true` calls `printer.print.start`** once it is stored, gate included. Whatever refuses the
  start is logged and leaves `print_started: false`, never a failed upload. Klipper may answer a start only after minutes
  of heating, so after `Limits::start_answer` the reply says `true`: the start is with Klipper and nobody refused it.
  Moonraker waits. A client that has left before the file was stored gets no print.
- **A file name reaches Klipper quoted**, as a `RelativePath` in `gcodes`. Klipper splits commands at a newline before
  it looks at quotes, so control characters are refused. An empty name would shut the printer down.
- **`printer.gcode.restart` and `printer.gcode.firmware_restart` are ours**, or passing them through would go around
  the refusal. A script a person typed is not looked into, `RESTART` included, nor is what goes over the bridge.
- **`tiller.printer.save_config` saves the configuration** and refuses during a print. A start that waits in Klipper's queue
  would be ended by a save behind it, so an empty script goes first: if Klipper has not come to it within
  `Limits::klipper_gets_to_a_save` the save is refused as busy and never sent, and then the print is asked about again.
  `z_offset` (`probe` or `endstop`) puts the tuned offset into the configuration first. The script is `SaveConfig::script`,
  shared with the apps. Every page that saves uses this call.
- **What Klipper lists and we do not know is passed through**, looked up at each call by a resolver
  (`resolve_at_call_time`), after our own names. Never the three endpoints the link itself depends on, nor a call with
  a `response_template`: both would put strangers' messages into the link.
- **A subscription is one task per connection** (`following.rs`). Each call takes a ticket, and takes over only once Klipper
  has answered it, is still there and no later call has taken over, after which the older cannot send. It waits for
  `Context::answered`, so the first update never overtakes the reply. Without Klipper, also when it leaves while being
  asked, a subscription is refused and the one before stays.
- **`announcements.rs` turns the link's events into notifications**, and gives way after each line of output: a stop
  amid a thousand scripts is two thousand lines at once, and clients that read would be dropped for not reading.
- **`/klippysocket` is a connection of its own to Klipper**, untouched both ways. It passes the same gate
  (`Purpose::Bridge`) and takes one of the connections `Limits` allows.

- **`start_file` in `print/starting.rs` is the one way a file is started**, by a person, an upload or the queue: it switches on
  what the print needs and waits for Klipper (`power.md`), marks the start, does what has to come before the command, asks `may_still_start` and in the same step hands the command to
  Klipper, behind what `TILLER_PURGE` is told of the file (`purge.md`). Other new work goes between the mark and that question,
  never after it, and is bounded in time.

## The job queue

- **`job_queue/queue.rs` is the state machine**, without clock, printer or connection. `job_queue::change` is the only way
  to change it, and announces what changed while it still holds the lock, so clients hear changes in their order.
  `components/job_queue.rs` serves it, watches the printer and runs the one `Loading` there may be.
- **It goes on only when `Recorder`, the history's own judgement, says `Completed`.** Any other ending, Klipper leaving
  `ready` for whatever reason, words of Klipper's that were missed, an emergency stop or a cancel sent through us: the queue
  halts. A print that completes after the link was lost in its middle is not followed by the next.
- **During the delay and `job_transition_gcode`** a pause, the deletion of the job that is due, a `reset`, somebody else's
  print and `printer.print.pause` call the start off too. A printer left paused (`pause_resume`) gets no job by itself.
  All of it is asked again by `may_still_start`. Another job jumped to the front meanwhile is the one that starts.
- **Once the command is handed to Klipper it cannot be taken back** (`starting`). A pause then holds what comes after.
- **After a halt only `start` lets go of the brake**; adding jobs does not. A `start` is dropped if the queue was called off
  after it was asked for, and one while Klipper is away or may be printing out of reach is not kept for later.
- **Differs from Moonraker on purpose**, which goes on after a print that completes once the link is back, loads after an
  emergency stop or a lost link if `load_on_startup` is set, resumes when a job is added after a cancel, loads the job
  behind a deleted one, and starts whatever now has the queued name. A jump is announced (`state_changed` with the queue),
  which Moonraker leaves out.
- **`tiller.queue.order` (`POST /tiller/queue/order`) changes the order**, and is ours, since Moonraker has only the jump. `seen` is every id in the
  order the app showed, `wanted` the same ids as they shall be. Is the queue another by now, the answer is a 409 with the queue as it
  is in `data`, and nothing changes. It never adds, drops, starts or renames a job, and one handed to Klipper stays first
  (409). Ids, users and what is kept of the files stay with the jobs.
- **`tiller.queue.people` (`GET /tiller/queue/people`) tells who queued each job**, by job id, since Moonraker's shape has
  no field for it. Only people are named: not `_TRUSTED_USER_`, `_API_KEY_USER_` or `_MQTT_USER_`. Whoever may read the queue
  may ask.
- **`load_on_startup` starts only what was queued while Klipper was away and `tillerd` was not**, on a Klipper that has
  printed nothing yet, and never after a print that was cut off or a halt.
- **A queued file is started only as it was**: its size and time are kept with the job and compared after the mark. Moved,
  deleted or replaced, the job stays in the queue and the queue halts.
- **Why it halted is a line in the console** (`// Job queue paused: ...`), since every client shows that and Moonraker's
  shapes have no place for it. Said only if jobs are waiting. The notice `queue_waits` goes out with it.
- **Macros have `pause_job_queue` and `start_job_queue`**, which do what the two buttons do. Called during a print, `start`
  only makes the queue ready for its end.
- **Commands take turns** in the order they were sent, since adding looks at the disk; a pause and a halt wait for nobody.
- **The queue outlives `tillerd`**, unlike in Moonraker, with its order, ids and users, and comes back paused with the brake on,
  so that nothing but `start` moves it, whatever the settings say. `server.restart` is no different. Once Klipper is ready the
  console says why, and the notice goes out: `tillerd started again`. A file changed or gone meanwhile is found at the start of its job.
- **`job_queue/kept.rs` writes the newest state after each change**, so no request waits for the disk, and once more when `serve`
  ends. A power cut in between loses that change: what was added is missing, what was deleted is back.
- **A job is taken off the disk before its command goes to Klipper** (`give_away_next`, without which `may_start` refuses), so none
  comes back that may have been printed. Ending in the half second between the two loses the job, which is better than a
  print started again by somebody who trusts the list. If it cannot be taken off, it is not started and the queue halts.
  It stays listed while Klipper has not answered, and is written again if it was not started.
- **A job whose answer was lost with the link leaves the queue**, since it may be printing.
- It holds `Limits::queued_jobs`, as each change sends all of it.
- **Who queued a job started it**, in the history. With `[files] queue_gcode_uploads` an upload with `print=true` that could
  not be started is queued, whatever refused it, as in Moonraker. One whose answer was lost with the link is not: it may
  be printing.

## Agents

- **`agents.rs` holds who is an agent**: a connection that identified as one, with a name nobody else here has. A name whose
  holder is gone or no longer admitted is free, so a user signed out loses it. Being admitted is asked at each use, as
  `Purpose::Listen`.
- **An agent is an outsider with a socket.** A call to it carries an id of ours, looked up only among the calls put to that
  agent; any other answer is dropped and logged. It speaks under its own name alone, and `connected` and
  `disconnected` are ours to say.
- **Nobody waits on an agent but who asked it**: a call to it is queued like any reply, and its answer is matched in
  `rpc.rs` in the turn it arrives. `Limits` bounds the calls waiting (`calls_per_agent`), the time (`agent_answer`), the size
  (`agent_answer_bytes`) and the methods it offers. When it goes, `Leaving` ends its calls at once and nothing is asked again.
- **An agent's error keeps its words**: a 424 with the agent's own error as `data`, as in Moonraker, over HTTP too.
- **A method offered to macros is one of ours to give once.** Ours and other agents' are refused; what Klipper's other
  clients hold cannot be known (`klippy.md`).

## Announcements

- **No feed is fetched**, on purpose: Moonraker's are about Moonraker, Mainsail and Klipper, and each reading asks a stranger's host. New
  versions of tiller are told of by its updates. The list is empty, `update` answers 501 and says why, and the feeds a client adds are kept under
  Moonraker's own key. The component is listed all the same: Mainsail and Fluidd ask only for the list, and take an empty one.

## The history

- **A job ends when `print.rs` says the print is over, never by a judgement of the history's own.** `PrintWatch::sight` is
  that judgement with Klipper's numbers beside it. A print only out of reach goes on; one that was let go has ended.
- **A restart of `tillerd` does not end a job**, on purpose unlike Moonraker, which writes `server_exit` or `interrupted`
  and begins another. It is the same job if the file is the same, the time has not gone back, and it began at the same
  moment of Klipper's clock (`eventtime` less `total_duration`). The wall clock does not count: a Pi without a battery
  sets it in the middle of a print.
- **`Recorder` in `print/` is the state machine**, without store or clock: a `Sight` in, one `Entry` out at a time until there is none.
- **A job gets the best end that is known.** Klipper's last `print_stats` tell it even if it ended while we were away.
  Where nobody knows, it is `klippy_disconnect` if we were there when Klipper went, and `interrupted`, without an end time,
  if we were not. A job left open with Klipper out of reach and no print remembered waits for Klipper's word.
- **Durations are `print_stats`'s**, and so are the times: a job began `total_duration` before it was first seen and ended
  `total_duration` after it began.
- **What a fault of the store kept from being written is owed** (`history/owed.rs`), in order, until there is room: a job's
  beginning and its end, but not the numbers between, which the next ones replace. At most 256, lost with `tillerd`.
- **Few writes**: when a job begins, when it ends, and every `Limits::keep_job_every` between, so that a power cut leaves
  numbers. A job deleted while it prints stays away until it ends, then comes back, as in Moonraker.
- **Who started it is asked of `print.rs`** (`take_starter_of`), once: a start from the printer's display is `No User`.
- Metadata is as it was when the job began, or as soon as it had been read.

## What is kept in memory

- **`RecentLog` holds `tillerd`'s last log lines**, 1 MiB at most, filled by a `tracing` layer in `main.rs`. It is what
  `moonraker.log` serves where the journal cannot be read (`machine.md`). There is no log file, so
  `server.logs.rollover` answers for `moonraker` what Moonraker does without one: "File Logging Disabled".
- **`data_store.rs` is Moonraker's `data_store`**: the temperature curve and the console's past, gone with the server.
  `[data_store]` sizes both, at most 21600 readings and 10000 lines, and a line is cut at `Limits::stored_line_bytes`.
- **The curve takes one reading every `Limits::temperature_every`**, connected or not, of what `heaters` lists as
  sensors and monitors, rounded to two places. While Klipper is away the last reading goes on. A sensor no longer
  listed is forgotten.
- **The sampler holds every field of every sensor**, as Moonraker subscribes, so what clients ask about a sensor never
  narrows or widens what Klipper is asked.
- **A command is kept where `klipper.rs` hands a script to Klipper**, before it is queued, so it stands
  before its response: scripts, restarts, print starts and `job_transition_gcode`, but not pause, resume, cancel, the bridge or
  what `TILLER_PURGE` is told, and nothing while Klipper is away. A response is kept in `announcements.rs`, before anybody is told.
- **Only blank commands are left out.** Temperature reports are responses like any other, as in Moonraker.

## Webcams

- **`webcams.rs` is the one list of cameras**: those of `tiller.toml` by name, then our own (`cameras.md`) and
  the database's together by name, read from the store at each call, so a write through `server.database.*` counts too.
  A name taken by the configuration, by a camera of ours or by an earlier record hides the later one. A configured camera's `uid` is made from its name.
- **The `webcams` namespace keeps Moonraker's shape** (`urlStream`, `flipX`), which Mainsail and Fluidd wrote to as
  well: `rotate` and numbers written as text are read, and a record that cannot be a camera is left where it is.
- **`server.webcams.test` asks only for a stored camera's snapshot**, never an address from the call: one `GET`
  within `Limits::camera_answer`, no redirect followed, nothing read past the head. Whoever may add a
  camera can name any address, so the answer says that a picture's address answers there and no more.
- **Over `https` it goes through `WayOut`, which checks the certificate** as everywhere. One nobody vouches for, as most cameras at home
  have, means out of reach, and the log says why: a notice would not get that picture, nor a browser before
  somebody told it to trust the camera. A login in the address is not sent there,
  so a 401 to one that carries a login counts as an answer.
- **A relative address means port 80 of this host**, as Moonraker's documentation says, unless it is below a path of `[cameras.paths]`:
  then the test and the notices ask its streamer directly, and the test names the streamer's address. While `tillerd` holds port 80
  itself any other relative snapshot is not asked for: we would be asking ourselves. Our own
  cameras are therefore told with whole addresses, per asker (`webcams::seen_by`), with a camera token where one is needed. Those of
  streamers are told as they were written, but whole and with a token to whoever needs one for a path served here
  or a whole address at the very site the asker came by (cameras.md).
  `Writer::meant_by` takes that back when a client saves the list.
- **`/api/settings` names the first camera that is on**, where Moonraker takes one from `[octoprint_compat]`. OctoPrint
  turns a picture counter-clockwise, so a clockwise rotation is told as `rotate90` and both flips.

## Notices

What reaches a phone while no app is open (`docs/notices.md`). `notices.rs` holds the receivers and sends,
`components/notices.rs` has the calls, `components/notices/printer.rs` looks at the printer.

- **A service is one file in `notices/services/`** and a variant of `Service`: it reads its settings out of `Wanted`, and
  delivers a `Notice` through `Courier`. What to tell, when and in which words is decided before it (`watcher.rs`,
  `notice.rs`), so all of them say the same.
- **Whoever may change settings names the address**, any address, and `tillerd` sends there, into the home network too. So it
  sends only what a notice holds; a redirect is never followed; `http` goes only to an address that is at home, looked up
  again for every notice; and the answer to a test says no more than whether it arrived, the status and, from the
  known services alone, up to 200 characters of their reason. A webhook's words are not repeated.
- **Tokens, topics, rooms' keys and the path of a webhook are secrets.** `Address` prints only where it leads, a list says
  `has_token`, and a reason that repeats part of one is dropped. The topic is told once, in the answer to `add`, or to the
  `change` that made a new one. A stored token never goes to another address than the one it was given for.
- **`apprise_json` sends the fields of Apprise's `json://`** (`custom_json.py` there is the reference) for whoever took Moonraker's. `type` is
  Apprise's own word for how it went. New fields go into `webhook`, never there.
- **There is no service for e-mail.** It would bring about ten crates and a form of six fields, and a webhook reaches whatever of the
  owner's sends mail.
- **No notice carries an action.** A press opens a page; whoever reads the topic could press the rest.
- **At most once.** What was told is saved in the store before it is sent (`Watcher::kept`), so a restart does not repeat
  it, and what waited to be sent is lost with the process. An end learnt after a restart is told with its age by Klipper's clock,
  and not at all after `Limits::notice_too_old_after`. A print that is followed by another before we looked is left out,
  since nobody knows how it ended. A service that would show a repeated notice twice is not asked again once it may have it.
- **A pause counts after `Limits::pause_worth_a_notice`**, since timelapse macros pause for a moment at every layer.
- **The first layer is done** when the slicer's `SET_PRINT_STATS_INFO` says layer 2, else when filament was laid above the
  height the file's metadata gives for it. Where neither is known it is not told.
- **Sending never holds anything up.** `tell` only queues. Each receiver has its own queue of `Limits::notices_waiting` and its own
  worker, so one that hangs delays no other; pauses between attempts grow, and a notice is given up after
  `Limits::notice_given_up_after`, with a line in the log. Only the first attempt carries the picture.
- **A camera of our own gives its picture straight from the streamer** (`webcams::snapshot`), any other over HTTP.
- **Receivers are kept in memory and written through** to the `notices` namespace, which is `FORBIDDEN`. One that cannot be read
  is left where it is, and a restore reads them anew.
- **For Moonraker's clients** `server.notifiers.list` names them without their secrets, and a macro reaches one with
  `action_call_remote_method("notify", name=..., message=...)`. `[notifier]` sections of a `moonraker.conf` come
  in through `tillerd import` (`import.md`).

## The database

- **`PROTECTED` namespaces are only read from outside, `FORBIDDEN` ones not even listed.** A component that keeps
  something of its own in a namespace adds it to one of them. `webcams` is open, as in Moonraker,
  and so are `tiller_prices` and `tiller_settings`, which our apps keep (`apps.md`) and of which `tillerd` reads only `checks`
  (`gcode-check.md`), and `timelapse`, as the plugin left it (`timelapse.md`): what a client writes there counts at once.
- **A write to `tiller_settings` or `tiller_prices` is told to every client** that may hear, the writer included, as
  `notify_tiller_settings_changed` with `{"namespace"}` and nothing of the content, ours and not Moonraker's: after every write
  and delete that succeeded, and for both after a restore, ahead of the hang-up. It is sent in the store's turn, so ahead of the
  reply, and each write is told by itself: the apps join a burst (`apps.md`).
- **The lights are read anew after a restore** (`follow_a_restore`, `lights.md`).
- **Compacting, backing up and restoring are refused during a print**, asked by `StoreWork::write_if` once the turn has come
  and the store is mended, so that nothing long lies between the answer and the work.
- **Differs from Moonraker on purpose**: null is stored, where Moonraker answers that it was and keeps the old value; a
  protected namespace with nothing in it is missing, not empty; restoring does not restart the server.
- **A restore has every WebSocket connect again**, as Moonraker's restart does, since every client reads its settings when
  it connects and at no other time. Each is hung up on once all queued for it is sent, the one that asked after its answer. **There is
  no close frame**: Mainsail before 2.20 stays away after a clean close and comes back only from a broken link. The
  bridge to Klipper holds nothing of ours and stays.

## Configuration

`tiller.toml`, `/etc/tiller/tiller.toml` when installed. Every key has a default that works, so an empty
or missing file runs; only a `[webcam.name]`, once written, needs its `stream_url`, a `[power.name]` its `type` and where the device is, and `[spoolman]` its `server`. An unknown key is refused by name, since that is what catches a typo; a key we
retire stays accepted and warns. `server.config` shows clients the whole configuration, so a secret in it
needs a type that serialises as something else. A fault in the file is told by line and column, without what is written there. A path is taken as it is written, best a whole one: `~` stands for nothing,
and a relative one starts where `tillerd` was started.

**Without IPv6, IPv4** (`listening.rs`): where the default `[::]` fails because a kernel has no such family
(`EAFNOSUPPORT`, `EADDRNOTAVAIL`), as with `ipv6.disable=1`, `0.0.0.0` is listened on and the log says so. An `address`
that is written, `::` included, is taken at its word, and any other failure, a port in use above all, ends the start.

`--port`, `--socket` and `--data`, or `TILLER_PORT`, `TILLER_SOCKET` and `TILLER_DATA`, win over the file (`Overrides`), also after `server.restart` reads it again. `--healthcheck`
asks the `tillerd` started the same way over HTTP; a 401 is an answer too, so a server that asks for a sign-in is well.
`import` is a program of its own under the same options (`import.md`).
