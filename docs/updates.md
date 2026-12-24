# Updates

`tillerd` updates Klipper and other programs that live in a Git repository, shows you what is new before anything runs, and goes back by
itself when a step fails. In tiller's own apps it is on the page **Machine**. Mainsail, Fluidd and KlipperScreen show it in the places you know.

Nothing is looked for or updated by itself. You press.

## On the page Machine

- **Look for updates** asks the internet what is new. What you see before is from the last look.
- **Details** of a program lists its new commits, what keeps it from being updated, and the ways back.
- Every button asks before it does anything, and says what will happen: which version it goes to, whether Klipper restarts, and before a recovery what
  is thrown away.
- The steps show as they come, also those of an update begun in another app. If the connection drops, the page looks again once it is back. It
  tells you if it did not hear how an update ended.
- An update that waits is not marked in the navigation. One that went wrong and could not be undone is, until it is put right.

With a stock Moonraker the same page works through what Moonraker offers. It cannot say what a recovery throws away, and it does not undo an update that
failed. The questions tell you so.

## Klipper

Klipper needs no settings. Its folder and its Python environment are found once it runs. An update

1. goes to the version you were shown, never to a newer one,
2. installs its Python packages if their list changed,
3. restarts Klipper and waits for it.

If one of these fails, `tillerd` goes back to the version before, packages and restart included, and tells you what went wrong. It does so too
when `tillerd` or the computer went away in the middle: it notices at its next start and says so in the console.

**Your boards may want new firmware after an update.** Klipper then says so and does not start printing. Flash them, or roll back.

If several printers run from one Klipper folder, name all of their services, or the others go on with the old version:

```toml
[repository.klipper]
services = ["klipper-1", "klipper-2"]
```

## Other programs

Each needs a few lines in `tiller.toml`. `tillerd import` writes them for the Git repositories your `moonraker.conf` named
([`moonraker.md`](moonraker.md)):

```toml
[repository.KlipperScreen]
path = "/home/pi/KlipperScreen"
virtualenv = "/home/pi/.KlipperScreen-env"
requirements = "scripts/KlipperScreen-requirements.txt"
services = ["KlipperScreen"]

[machine]
services = ["KlipperScreen"]
```

- **`path`**: the whole path of its folder. It has to belong to the user `tillerd` runs as.
- **`virtualenv`** and **`requirements`**: its Python environment, and the file in the repository that lists its packages. Leave both out if it has none.
- **`services`**: what is restarted afterwards. A service `tillerd` does not know by itself has to be named under `[machine]` too.

A program that is installed from a downloaded file, such as Mainsail, is not updated by `tillerd`.

`git` has to be installed. A repository with Git LFS, or one that fetches over `http://`, is refused.

## When it is refused

- **During a print**, also one of another printer on the same computer, or while something else is being updated.
- **If you changed files** of the program, or made commits of your own. The files are named. Nothing of yours is thrown away unless you ask for a
  recovery, which tells you first what goes.

A **soft recovery** throws your changes away and keeps files Git does not know. A **hard recovery** fetches everything anew and keeps
the old folder beside the new one, as `klipper.before-` and a number. Files you had added, such as extensions of Klipper's, are in the old one;
copy them over. Delete the old folder yourself.

**Rolling back** returns to the version before the last update.

## Packages of the system

They are listed and not installed, since `tillerd` has no right to. Install them in a terminal, on a Raspberry Pi with
`sudo apt update && sudo apt upgrade`, and not during a print. The list is as fresh as the last `apt update`. To leave it out:

```toml
[updates]
system_packages = false
```

## tiller itself

It is updated with the package you installed it from. If you know an address that tells of its newest release, as the forges of
GitHub and Gitea have one for every project, `tillerd` asks there when you look for updates and shows the version:

```toml
[updates]
tiller_release = "https://forge.example.com/api/v1/repos/someone/something/releases/latest"
```

Without it nobody is asked.
