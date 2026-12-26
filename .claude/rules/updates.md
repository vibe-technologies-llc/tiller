---
paths:
  - "crates/tiller-config/src/updates.rs"
  - "crates/tiller-protocol/src/calls/updates.rs"
  - "crates/tiller-store/src/update.rs"
  - "crates/tiller-machine/src/updates.rs"
  - "crates/tiller-machine/src/updates/**"
  - "crates/tiller-machine/tests/host/repositories.rs"
  - "crates/tiller-server/src/updates.rs"
  - "crates/tiller-server/src/updates/**"
  - "crates/tiller-server/src/components/updates.rs"
  - "crates/tiller-server/tests/server/printer/updates.rs"
  - "crates/tiller-client/src/updates.rs"
  - "crates/tiller-client/src/updates/**"
  - "crates/tiller-client/src/session/updating.rs"
  - "crates/tiller-client/tests/client/updates.rs"
  - "crates/tiller-web/src/pages/machine/updates.rs"
  - "crates/tiller-web/src/pages/machine/updates/**"
  - "crates/tiller-desktop/src/ui/pages/machine/updates.rs"
  - "crates/tiller-desktop/src/ui/pages/machine/updates/**"
  - "docs/updates.md"
---

# Updates

Git repositories go forward and back. The packages of the system are listed. tiller itself is shown with its version.

- **`Tools` is the one door to programs**: `git`, `pip`, `apt-get` and PackageKit, held by `Host`. `Tools::none()` finds nothing, and only `App::new`
  has the real ones, so no test reaches a repository or a package of the computer it runs on. A test brings `git` with a `HOME` of its own
  through `Host::with_tools`, and scripts for the rest.
- **What is there**: Klipper, found by itself, and every `[repository.<name>]`. Klipper's folder is `[repository.klipper] path`, else
  `[files] klipper`, else what Klipper says while its process is one of this computer, else what was known last, so that a Klipper that no longer
  starts can still be rolled back. It counts only with `klippy/klippy.py` in it.
- **Updating Klipper restarts the unit its process runs in.** Several Klippers out of one folder need `services` with all of them.

## Programs

- **Arguments, never a shell**, an environment made from nothing, no input, a bound on time and output (`ToolBounds`), and a process group of its own
  that is killed when nobody waits for it any more.
- **A repository is somebody else's configuration.** `git.rs` leaves out the owner's and the system's configuration, sets what could run a program or
  reach further (hooks, `fsmonitor`, credential helpers, protocols other than `https`, `ssh` and a folder), and refuses a repository whose own
  configuration names a program we cannot switch off, such as a filter (`NAMES_A_PROGRAM`), or turns off the check of certificates. A new key of
  Git's that runs something belongs into that list. Git LFS is refused by it.
- `http://` and `git://` are not fetched, since whoever sits between would write what runs next.
- **A commit's words, a file's name and Git's own errors are an outsider's text**: signs that steer a terminal or turn the text go, and lengths are
  bounded. Logins in addresses go before anything is told or saved.
- A folder has to belong to the user `tillerd` runs as, and to be the top of its repository.

## Forward and back

- **Only what was listed is run.** An update goes to the commit of the last look, never to a newer one, and fetches nothing. A look that
  fetches happens when somebody asks (`machine.update.refresh`), never by itself. A look at a start reads the disk only.
- **Dirty, diverged, detached or following nothing: refused**, with the files or the number of commits named. `merge --ff-only` goes forward,
  `reset --keep` back, and neither writes over anything changed.
- **What is about to happen is in the store before it does** (`unfinished_updates`), with its stage: moving, packages, restarting. Settling writes
  the way back and removes that row in one transaction.
- **A step that fails goes back at once**, the Python packages and the restart included as far as it had come. Klipper has to come back over its socket
  within `UpdateLimits::klipper_back_within`; the state it comes back in is not judged, since boards that want new firmware put it into an error.
- **A `tillerd` that ended in between finds the row at its start**: it says so in the console, the log and the updater's warnings, waits until Klipper is
  met and nothing prints, undoes it and restarts the services, since Klipper may have been started out of half an update.
- **Undoing takes only what is ours.** Each file that differs has to be as it was before or after the update, gone, or the beginning of one of the two, as
  a write cut short leaves it. Anything else was changed by a person: nothing is touched and it is said (`undo.rs`). So is a branch or commit that is
  neither. A lock Git left behind is removed once no `git` works in the folder.
- What cannot be undone is given up after a few tries and stands as a warning until an update or a recovery goes well.
- **An update cut short, given up or recovered in part is among `warnings` of `server.info` too** (`updates::warnings`), so every client's page of the
  machine says it without having asked for the updates. Nothing else about updates is put there. While something changes none is called cut short,
  since its row in the store is that of the one under way.
- **Rolling back is one step**, to where the last update began, while the repository is still where it left it.
- **Python packages are installed only if their list changed** between the two commits, by the environment's own `python -m pip`. Without
  a known environment such an update is refused before anything moves.

## Recovering

- `tiller.updates.recovery` says what a recovery throws away. The recovery itself says it too, before it does it.
- **Soft** throws away changed files and commits of one's own, and does not go forward unless it has to: the branch's own commit stays if the remote has it.
  Files Git does not know stay.
- **`hard` clones anew beside the folder and swaps the two in one step.** The old folder is kept as `<name>.before-<time>`. It stays at the commit that ran, if
  the remote still has it.

## When

- **One at a time**, `Updates::take_turn`. Our own look on starting makes a caller wait a moment, anything else refuses, with 503 as in Moonraker.
- **Refused during a print**, ours and that of every other Klipper here, asked freshly (safety.md), looking for updates included. While something changes, a
  print, `server.restart` and the power are refused in turn. A start marks itself before it asks for the turn, and an update takes the turn before
  it asks about a print, so one of the two always sees the other.
- A print begun at the display amid an update is not stopped. The restart is refused then, and the undoing waits for its end.

## Moonraker's shapes

- **The sentences an app reads the end and the state out of are constants of the protocol** (`UpdateResponse`, `GitRepository`), since Moonraker's shapes
  have no field for them. Reword them there, for the server and the apps at once.
- `configured_type` is `git_repo`, `system` or `zip`. A stock Moonraker has more: `web` is read beside them, and what nobody knows as `Updater::Other`. Unknown texts are `?`. KlipperScreen fails on an empty updater, so what is not known is left out: `system` until
  it was listed once. `github_*` are null, since no forge is asked about its limits.
- `moonraker` means tiller, which is shown under `tiller`.
- `full` updates every other repository first and Klipper last, leaves out what cannot be updated and says so, and ends at the first that fails.

## What needs rights or a release

- **Packages of the system are listed only**, by `apt-get --simulate` or PackageKit's `GetUpdates`, neither of which needs rights or refreshes anything. The polkit rule
  allows no more, and installing is refused with `PackagesNotPermitted`. The owner has ruled: `tillerd` never installs, updates or removes a package, and no
  rule, setting or right that would let it is offered.
- **tiller is not updated from here** (`ComesAsAPackage`), since that is a change of packages too. `[updates] tiller_release` names an address that
  answers with a `tag_name`; it is empty, and nobody is asked, until the owner writes one.

## In the apps

- **`Updates` in the session is read once the Machine page wants it** (`Session::read_updates`), kept right by `notify_update_refreshed`, and read again after
  an end, an answer, a reconnect and when the window or tab comes back. Reading fetches nothing: only `UpdateDeed::Look` does, on a press.
  Where `server.info` names no `update_manager` the card is left out.
- **`UpdateDeed` is all that can be done**, behind `Action::Update`, and each one asks a question, looking included. `UpdateReason` greys out what is known to be
  refused, what lasts before what passes: a repository that was changed says so also during a print. All else comes in the server's words.
- **A recovery is agreed to only once its question says what is lost.** A press asks `tiller.updates.recovery` anew, the question stands provisional until
  the answer came, and `Session::refuses_a_yes` holds the yes back, in the dialog and in `press`. If `tillerd` cannot tell, the question says why
  and a yes counts, or a damaged repository could never be recovered. A stock Moonraker is not asked, and the question says that it cannot tell.
- **`Run` follows the steps by `application` and `proc_id`**, whoever began them. Its end is read out of the last message (`Ending`): well, failed, undone, not
  undone, recovered in part. An answer to our own call ends it only if no last step came. Its end is told quietly on every page.
- **After a lost link nothing is guessed.** The run stands as out of sight until a step comes or the status says that the server is not busy, and then its end is "not heard".
  Our own call counts as lost and is never sent again. While the server is busy with something unseen the status is read every five seconds.
- **Steps have a topic of their own** (`Topic::UpdateSteps`), so a line that comes draws the run and not the rows. The last twelve lines are kept, a download in one.
- **An update that waits marks nothing in the navigation.** Something is nearly always newer, a mark that is always there is read by nobody, and pressing it
  is no duty. Only what went wrong marks, by the warnings of `server.info`. A stock Moonraker tells nothing there, so with it the row alone says so.
- **Beside a stock Moonraker the questions say what it does differently**: a failed step is not undone, commits of one's own are thrown away by an update and changes by
  going back, the folder is deleted by a hard recovery. `web`, `zip` and unknown kinds go forward as it does them, and back where it tells a way.
- **Whatever comes out of a repository goes through `readable()`** and is drawn as text only.
