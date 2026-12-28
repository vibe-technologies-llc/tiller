# Coming from Moonraker

`tillerd import` brings over what Moonraker knows: your prints and their totals, the settings of Mainsail and Fluidd, cameras,
who gets notices, and the configuration. Moonraker is only read, never changed, so you can go back at any time.

## In a minute

You need `tillerd` installed but not running, and Moonraker still running. Replace `pi` with your user. Run this as that user, not
with `sudo`:

```sh
sudo systemctl stop tillerd@pi
tillerd import --from 127.0.0.1:7125 --config ~/printer_data/config/moonraker.conf
```

It says what came, what did not and why, and what is left for you to do. Read it to the end. Then:

1. Look through `~/printer_data/tiller.toml`, which it wrote, and put it in place. **It may hold passwords** of plugs and the like,
   and in its place everybody with a login on that computer can read it:

   ```sh
   sudo install -m 644 ~/printer_data/tiller.toml /etc/tiller/tiller.toml
   ```

2. Change from one to the other once no print is on. Both want the same port, so only one can run:

   ```sh
   sudo systemctl disable --now moonraker
   sudo systemctl enable --now tillerd@pi
   ```

3. Add your users again, from that computer. Moonraker gives no passwords away, so they cannot come along:

   ```sh
   curl -X POST http://127.0.0.1:7125/access/user -H "Content-Type: application/json" \
     -d '{"username": "ada", "password": "a new password"}'
   ```

To go back, `sudo systemctl disable --now tillerd@pi` and `sudo systemctl enable --now moonraker`.

**If Moonraker asks for a sign-in**, give the import its API key, which Mainsail shows under Settings, General. Put a space in front of the
line, and most shells leave it out of their history:

```sh
 MOONRAKER_API_KEY=... tillerd import --from 127.0.0.1:7125
```

## Only the prints

Already running `tillerd`? In the desktop app or on the website, open History and press "Import prints". Give it the address of the Moonraker that Mainsail
uses, such as `printer.local:7125`, and its API key if it asks for a sign-in. Moonraker has to be running, on another computer or another
port, and no print may be on. Nothing is there twice.

## Doing it again

You can import as often as you like, to fetch the prints made since. Nothing is there twice, and a print that both recorded side by
side counts once. What you changed or deleted in `tillerd` stays as you left it, and the import names it. `--replace` takes Moonraker's
instead.

It is all or nothing: if Moonraker goes away halfway, nothing was changed.

## What comes over

| | |
|---|---|
| Prints | All that are over, with their metadata, spools and what sensors measured, in their order, and each file shows when it was last printed. A print that is on comes with the next import |
| Totals | As Moonraker counted them, with those `tillerd` counted meanwhile |
| Settings | Everything Mainsail, Fluidd and other apps keep, such as presets, macros and the layout |
| Cameras | Those added in an app into the store, those of `moonraker.conf` into `tiller.toml` |
| `moonraker.conf` | With every file it includes and the values of `moonraker.secrets`: server, access, job queue, cameras, power devices, WLED strips, the MQTT broker, sensors with what the history keeps of them, Spoolman |
| Services | Those in `moonraker.asvc` that `tillerd` does not know by itself |
| `[update_manager]` | Each Git repository whose folder is there, with its Python environment and the services restarted after it. Klipper needs no settings |
| `[notifier]` | ntfy, Discord, Telegram, Matrix and JSON become receivers of notices ([`notices.md`](notices.md)). The words are `tillerd`'s own. A JSON address with a `?` stays behind |
| Time-lapse | The plugin's settings. It is off until you turn it on ([`timelapse.md`](timelapse.md)) |

Your files need no import: `tillerd` uses the same `printer_data`.

## What does not

The import names each with its reason. The usual ones:

- **Passwords and the API key.** Give slicers and phones the new key of `tillerd`.
- **A WLED on a serial port.** Only one in the network is supported ([`lights.md`](lights.md)).
- **Buttons, a PanelDue, SimplyPrint, LDAP**: not built into `tillerd`.
- **Commands over MQTT.** Moonraker takes them from whoever may write to the broker, `tillerd` from nobody until you name what may be called
  ([`mqtt.md`](mqtt.md)).
- **Templates that work something out.** Those of plugs and sensors over MQTT come along as the usual ones are written: a word for on and off, a place in a
  message, a factor. One that does more is named, with the option that takes its place.
- **The totals of what sensors measured.** They begin anew.
- **Programs under `[update_manager]` that are installed from a release**, such as Mainsail. `tillerd` updates Git repositories
  only ([`updates.md`](updates.md)). Of a repository, what `tillerd` cannot do is named too: a pinned commit, packages of the
  system, `npm`, and the older `env` in place of `virtualenv`.
- **Power devices of the type `http`**, since Moonraker reads their answers with a template. [`power.md`](power.md) says how to write
  one for `tillerd`.
- **`trusted_clients` given by name.** Name the address or the network, such as `192.168.1.0/24`.
- **Forbidding changes to the configuration files** (`enable_config_write_access: False`). `tillerd` cannot do that.

If nobody was trusted without a login, only the printer's own computer is until you have added a user, so that you cannot lock yourself
out and nobody else gets in.

## The file it writes

`tiller.toml` goes into the data folder, readable by you alone. **A file that is there is never written over**: it becomes
`tiller-2.toml`. `--write-to <file>` puts it elsewhere. Nothing in it holds before you put it in place.

## Several printers, or an unusual place

`--data` goes before `import`, and has to be the folder of the printer whose `moonraker.conf` you name:

```sh
tillerd --data ~/printer_2_data import --from 127.0.0.1:7126 --config ~/printer_2_data/config/moonraker.conf
```

`--from` may also be another computer at home, such as `voron.local`. Without a port, 7125 is meant.

## In a container

With [`tillerd` in a container](container.md) running beside Moonraker, let its image do it:

```sh
sudo docker stop tiller
sudo docker run --rm --network host --user "$(id -u):$(id -g)" --env TILLER_DATA="$HOME/printer_data" \
  --volume "$HOME/printer_data:$HOME/printer_data" tiller import --from 127.0.0.1:7125
sudo docker start tiller
```

Add `--config "$HOME/printer_data/config/moonraker.conf"` for the configuration, too. Then `instead` switches over.

## When it refuses

- **"tillerd is running"**: only one program at a time writes the store. Stop `tillerd`; a print goes on without it.
- **"belongs to somebody else"**: you ran it with `sudo`, or as another user. The files would then be out of `tillerd`'s reach.
- **"asks for a sign-in"**: give it the API key, see above.

## If Klipper lacks something

Printing needs `[virtual_sdcard]`, `[pause_resume]` and `[display_status]` in `printer.cfg`. Mainsail's own `mainsail.cfg` has them. If one is
missing, or Klipper prints out of another folder than the one your files are in, `tillerd` says so when you open an app. "Set up
Klipper" on the Machine page adds what is missing. Without `mainsail.cfg` a pause leaves the nozzle on the part: [pausing.md](pausing.md).
