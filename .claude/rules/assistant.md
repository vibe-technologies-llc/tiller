---
paths:
  - "crates/tiller-desktop/src/assistant.rs"
  - "crates/tiller-desktop/src/assistant/**"
  - "crates/tiller-desktop/src/instance.rs"
  - "crates/tiller-desktop/src/ui/assistant.rs"
  - "crates/tiller-desktop/src/ui/pages/settings/**"
  - "crates/tiller-client/src/action/effect.rs"
  - "docs/assistant.md"
---

# The assistant

`tiller mcp` is an MCP server over stdio that a language model's client starts. It is a bridge: the running app holds the
printers, their logins and the person's eyes, and decides everything. For the owner: `docs/assistant.md`.

```
client <-stdio, MCP-> bridge.rs + mcp.rs <-the app's door-> visitors.rs -> host.rs (Assistant) -> Connection
```

- **The model is not trusted, and neither is what the printer says.** What protects the printer is that nothing acts without a
  press in our window, not that a text is marked as data. A new tool is judged as if a stranger called it.
- **The bridge enforces nothing**, since anybody could write another. Tool list, prompts and the protocol live there, so they
  answer without the app; levels, limits, the question and the record are in `host.rs`.

# The way in

- **It comes through the door of `instance.rs`**, with the wish `assistant` in place of `raise`: loopback only, the key of a file
  only the owner can read, compared in constant time. A web page cannot send that first line, since its own begins with
  `GET` or `POST`, so `Origin` and DNS rebinding never come up. Nothing listens on the network, and `tillerd` knows nothing of it.
- **The bridge looks whether `desktop.lock` is held before it shows the key**, or a foreign program on the port of a crashed
  app would get it.
- The app answers `welcome`, `off` or `full`; after that both sides write JSON, one line each (`wire.rs`), of a bounded
  length. A line that is not understood ends the visit.
- A visitor has a thread for reading and one for writing, and both channels are bounded: a flood waits at the socket, and one
  who does not read is hung up on. The main thread never waits.
- **A lost link answers every waiting call in words**, and never sends one again.

# Levels

- `Allowed` for each printer: `Nothing`, `Reading` (the default), `Asking`. **There is no level that acts unasked, and none is to
  be added.** `assistant_gcode` is a switch beside `Asking` and falls with it. The whole is off by default.
- **A printer at `Nothing` is refused in the words for one that does not exist.**
  No tool lists it, and naming it opens no connection. One set to `Nothing` meanwhile ends what is read or asked of it.
- **The emergency stop goes without a question at `Reading` and `Asking`**, past the limits on calls and an open question. It is
  the one tool that passes over arguments it does not know: a stop is not refused for one word too many.
- **A stop never picks a printer.** Left out, the name means the only visible one; with several, or with a name that fits none, it is
  refused at once and names them, also where one is open in the window. It waits up to `SETTLED_WITHIN` for a connection only
  just being opened, and one out of reach is said not to have been stopped. It is never sent later.
- **It is the desktop app's alone.** A browser and a phone run nothing that an assistant's client could start.

# Which printer

- **Reading tools take a name or mean the printer open in the window; acting tools have to name one.** Every answer says which it
  is about, in `printer` or in its words (`Reply::naming`), refusals too, but none once that printer may no longer be seen. The two about G-code itself take one for its macros and answer without any.
- **Each visible printer is followed over one lean connection while an assistant is connected** (`in_touch.rs`), the one of
  `Desk::follow` that the tray and the overview share, so nothing is opened a second time where they follow it already. A stop
  goes at once, and the list has a state for each.
- **A tool that reads or asks widens that connection over the same socket** (`Session::read_everything`, `apps.md`), and
  `READ_NO_MORE_AFTER` the last use, or when the assistant leaves, it is narrowed again. Rejected: a full session for each printer
  all the time costs every host the whole status four times a second for something seldom asked, and a lean session with
  single questions beside it has no job, macros or limits to work out a `Ground` from, so a question could not lapse by itself.
  Closing the lean one to open a full one would lose what is under way.
- **A question, and an order until it is answered, hold the connection they began on.** A person who opens or leaves that printer
  meanwhile gets the window's own; there are two for as long as the question stands, and no press is lost with either.
- **Nothing asks for a secret because of an assistant**: a printer that wants a key or a sign-in not in memory is told as that, and
  the person opens it once (`desktop.md`).
- **Printers of one name get numbers**, “Ender (1)” and “Ender (2)”, kept while tiller runs and never given to another
  (`names.rs`). Only visible ones count, so a number betrays no hidden one. The bare name is refused with the full ones. The person sees the
  address beside the name wherever any saved printer shares it; the assistant never gets an address.
- **The limits hold over all printers together**, and the record names the printer, also for what was refused.

- **An assistant may read the bed mesh but is offered no `MeshDeed`.** Measuring sends the nozzle to the bed, which somebody has to have
  cleared, and a wrong profile shows only in the next first layer.

# The question

- A deed becomes a `Ground`: the `Proposal` (title, words, the very script, the orders) and the job it was made in. **It is worked
  out anew on every `Heard`, every change of the `Desk` and in the update that sends**, and one that differs lapses.
  `Session::effect` words an action that asks nothing by itself in the app.
- **An order to press carries the `Question` the app itself would ask**, and the yes hands it to the session, which sends nothing
  if it would ask another by then (`apps.md`). The assistant is told so; the person is not asked anew.
- `Start` and `WriteFile` also look at the files, before the question and again after the yes, since the print file may be another one
  by then or the new one exist.
- **It begins with the name of its printer**, says so if that is not the one open in the window, and changes neither printer nor page when it
  is allowed. Its ground is that printer's alone: what another does leaves it standing.
- **With no window nobody is asked.** A deed is refused at once, and closing the last window withdraws an open question without counting
  it as a refusal. A notification says so once (`Herald::an_assistant_found_nobody`), if notifications are on; pressing it only opens the
  window. Nothing can be allowed from it, since it shows neither the script nor what changed.
- **It takes no focus, stands above dialogs, and `Allow` is dead for the first second.** Each question has focus handles of its own:
  an Enter still held from the last one finds nothing.
- The line under the name begins with “An assistant asks”, before the name the client gives itself, which may be any. A text that does
  not fit says how many lines it has: what matters could stand below the edge.
- One at a time, ten in five minutes, 45 seconds each, which is less than the minute clients wait for a tool. Two that were
  refused or ran out in a row end it until a person presses “Let it ask again”. One that lapsed by itself does not count.
- **`forbidden.rs` holds what is never run**, looked for in G-code, in new files, in the values of a macro's parameters and in the
  macros it calls, read as Klipper reads a line: `N5SAVE_CONFIG` and `M 112` count. A template can still put a command together
  that nobody finds; the person sees the macro's text.
- **`Action::Files` is not offered**: moving, renaming and deleting files is a person's, and so is filling the queue, which may
  go on to print it unasked.
- **Nor is `Action::Queue`**, for the same reason: an order somebody chose decides what prints next.
- **Nor is `Action::SetUp`**: the lines it writes are to be read by a person on the page that shows them.
- **Nor is `Action::Machine`**: switching the computer, a service or a device off cuts the assistant's own way back, and a device may be more
  than the printer. `asking.rs` names the actions it offers one by one, so a new one stays out until somebody lists it.
- **Nor is `Action::Update`**, and no tool tells of updates: what a repository says of its commits is an outsider's text, and an update runs an
  outsider's program. The warnings of `server.info` go without those of updates (`GitRepository::went_wrong_in`).
- **Nor is `Action::Timelapse`**: its settings can make the nozzle leave the print at every layer, and it deletes videos.
- **Nor are `Action::Heat` and `Action::Settings`**: a target it wants it proposes itself, by number, and what every app shows is
  not for it to change.
- **Nor is `Action::Receiver`**, and no tool tells of receivers: where a printer's news goes is a person's to say, and
  what a phone subscribes with is a secret.
- **Never offer `Action::Users`.** No tool may read the user list or API key or change a user, password or key.
- **A new file goes through the G-code switch** and never replaces one: replacing is deleting. In `config` it may hold
  `[gcode_macro …]` sections only.

# Answers

- **`get_temperatures` gives the sensors beside Klipper too**, as `other_sensors`: name, value and unit, temperatures in °C, no past.
- **Every answer leaves through `Reply::fit_to_leave`**: known keys, values named like a secret, logins in addresses and home folders
  are taken out, a webhook's address and one of a notifier's own scheme (`tgram://…`) whole, and what cannot be seen is shown as `⟨U+200B⟩`. Our words and the printer's go in two blocks, the second
  introduced as data. A text of the printer's never goes into `words`.
- **A piece of a file begins at the start of a line, and a configuration file is cleaned whole before it is cut**: a piece that began
  behind `password:` would show what follows it.
- **`check_file` gives what the check of a file found** (`gcode-check.md`), in the words of the file's page, in pages, with the byte each line begins at
  for `read_file`. One in line or under way is awaited for `CHECK_AWAITED_FOR`, less than `READ_WITHIN`, and then told as it stands. Titles hold names
  out of the file, so all of it is data.
- `LinkError` is worded anew, since its path carries the one-shot token.
- Units are in the names of the fields, moments carry their zone, lists have pages.

# The protocol

- Our own, on threads (`dependencies.md`). It serves the revision of 2026-07-28, which has no handshake and puts version and client into
  each request's `_meta`, and the older ones that begin with `initialize`.
- **A refusal is a result with `isError`, in words that say what a person can do.** JSON-RPC errors are for a malformed
  request alone.
- **Descriptions are the interface**: when to use the tool, its units, what it does not do, that it asks. A test holds each schema to the
  arguments that are taken.
- **A client hands on almost nothing of the environment**, so the lines to paste name the folder of the settings with `--folder`
  where `XDG_CONFIG_HOME` has moved it.
- It is tried with a real client, the inspector: `npx @modelcontextprotocol/inspector --cli tiller mcp --folder
  FOLDER/config/tiller --method tools/list`, with the `FOLDER` of the `desktop` skill.
  `--protocol-era modern` makes it speak the newest revision, or it speaks an older one.
