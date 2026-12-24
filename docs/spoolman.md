# Spoolman

[Spoolman](https://github.com/Donkie/Spoolman) keeps a list of your spools and how much is left on each. `tillerd` tells it
what your printer used, so the list stays right by itself.

You need a Spoolman that runs already, on the printer's computer or another one at home. Name it in `tiller.toml` and restart
`tillerd`:

```toml
[spoolman]
server = "http://192.168.1.50:7912"
```

The names are Moonraker's, so a `[spoolman]` of a `moonraker.conf` moves over with quotes around the address. `sync_rate = 5`
is how many seconds pass at least between two reports, and can be left out.

An address over `http://` has to be at home. One that is reached from outside needs `https://` and a certificate that browsers
trust. A Spoolman that asks for a login of its own is not supported.

## Choosing a spool

Press "Change" on the "Spool" card of the dashboard, in the website or the desktop app, or choose it in Mainsail's Spoolman panel,
in Fluidd or in KlipperScreen. It stays chosen until you choose another one, also over a restart. The phone apps have no spools yet.

Macros can do it too, for a printer that changes filament by itself. Put these into your `printer.cfg`:

```
[gcode_macro SET_ACTIVE_SPOOL]
gcode:
  {action_call_remote_method("spoolman_set_active_spool", spool_id=params.ID|int)}

[gcode_macro CLEAR_ACTIVE_SPOOL]
gcode:
  {action_call_remote_method("spoolman_set_active_spool", spool_id=None)}
```

`SET_ACTIVE_SPOOL ID=3` then takes spool 3, the number Spoolman shows.

## What is counted

- **Everything the extruder pushes forward while a spool is chosen**: prints, purging, loading by hand. Pulling back and pushing the
  same piece in again counts once.
- **A spool changed in the middle of a print** leaves what was used until then to the old one. The history lists every spool a print
  used.
- **What was cut off or pulled out is not counted**, since the printer cannot know. Correct the weight in Spoolman.

Without a chosen spool nothing is counted, and it is not made up for later.

## When something is away

Your print never waits for Spoolman.

- **Spoolman does not answer**: what is used is kept and sent once it is back.
- **`tillerd` restarts, also in the middle of a print**: it goes on where it was. What the printer does between two prints
  while `tillerd` is off is not counted.
- **The power fails**: up to five minutes of use may be missing if Spoolman was away as well, a few seconds if it was not.
- **You delete the chosen spool in Spoolman**: the console says so, and no spool is chosen until you choose one.

Change a spool's used weight in Spoolman at any time, best not in the very seconds a report of the running print is due: it might be
taken for that report, which is then off by those few millimetres.

If you point `server` at another Spoolman, choose the spool again: its numbers mean other spools there.

## Beside Moonraker

While `tillerd` runs beside Moonraker, write `[spoolman]` into only one of the two. Both would take the same filament off your
spool.
