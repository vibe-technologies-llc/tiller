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

- `configured_type` is `git_repo`, `system` or `zip`. Unknown texts are `?`. KlipperScreen fails on an empty updater, so what is not known is left out: `system` until
  it was listed once. `github_*` are null, since no forge is asked about its limits.
- `moonraker` means tiller, which is shown under `tiller`.
- `full` updates every other repository first and Klipper last, leaves out what cannot be updated and says so, and ends at the first that fails.

## What needs rights or a release

- **Packages of the system are listed only**, by `apt-get --simulate` or PackageKit's `GetUpdates`, neither of which needs rights or refreshes anything. The polkit rule
  allows no more, and installing is refused with `PackagesNotPermitted`. Which rights to give is the owner's to decide.
- **tiller is not updated from here** (`ComesAsAPackage`), as there is no signed release to check a download against. `[updates] tiller_release` names an address that
  answers with a `tag_name`; it is empty, and nobody is asked, until the owner writes one.
