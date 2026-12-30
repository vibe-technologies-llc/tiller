# Safety

A printer is a heater and motors in someone's home. These hold over convenience everywhere.

- **The emergency stop has its own way out.** In an app it goes ahead of everything queued; in
  `tillerd` it is written to Klipper without waiting for any other call; on the socket Klipper takes it
  out of order. It asks no question and has no cooldown. Its button is on every page.
- **The owner may have the desktop app's stop buttons ask first**, by their ruling: `emergency_stop = "ask-first"`, one click unless chosen. Shift+Esc,
  the tray's menu and an assistant never ask, so there is always a stop without a question, and the question names the key. A stop that
  cannot go is not asked about.
- **A stop is always for one printer.** With several printers the header names the one open. Its stop and
  Shift+Esc stay with that printer on All printers, wherever the focus is. The page says so. Each tile has a
  named stop of its own, bound to that connection, with the same priority and no question. So has the menu in the desktop's tray.
  An unavailable stop never falls back to another printer, nor does an assistant's with a name missing or unknown (`assistant.md`). One pressed there that cannot go is said in a notification.
- **Nothing is replayed.** `Session::closed` empties what was not sent. A person presses again.
  Reconnecting only reads: identify, list, subscribe. Calls in flight are told they were lost.
- **Refused during a print** (`printing` or `paused`): updates, reboot, shutdown, restarting Klipper or
  its service, looking for updates, rolling back and recovering, rolling over Klipper's log, restoring a store, switching a power device marked `locked_while_printing`, also for a macro that says `force`. The
  server decides, not the button, through `print().refuse_if_on()`. So is starting
  another print. The emergency stop, cancelling and `FIRMWARE_RESTART` after a shutdown stay allowed.
- **`SAVE_CONFIG` restarts Klipper, which does so even during a print.** What we build saves only through
  `tiller.printer.save_config`, in an app `Action::SaveConfig` or `Action::KeepZOffset`. The server refuses it during a print and
  behind other work, which may be about to start one (server.md). A stock Moonraker is sent the script, so there the app's
  own refusal is the only guard. What a person types is not looked into.
- **While an update changes something, a print is not started** by us, nor `tillerd` restarted nor the power switched (`updates.md`). A failed or interrupted
  one goes back by itself, and that restarts Klipper only once nothing prints.
- **Klipper itself is asked before anything that a print forbids**, since status is up to a quarter of a second old and a print may have been
  started at the display. One that is gone, or does not answer within `Limits::klipper_says_whether_it_prints`, holds nothing
  up beyond that: what was known before counts, and a restart is the way out. The emergency stop asks nobody.
- **The print of another printer on the same host is protected too** (`machine.md`, "Another printer"), and there silence counts as a
  print: whoever cannot be asked may be printing, and its own `tillerd` or a terminal is the way out.
- **A print starts by itself only after a complete one.** The job queue goes on when Klipper says the last print is
  complete and nothing else happened since. After anything else it pauses, says why, and waits for a person
  (`server.md`, "The job queue"). So does a queue from before `tillerd` started again. `automatic_transition`,
  `load_on_startup` and `queue_gcode_uploads` are off by default.
- **A print that waits for its power never starts late** (`power.md`): it is sent only once Klipper is ready within a minute and nobody
  stopped, cancelled, restarted, sent a command or switched the device off since.
- **Through an MQTT broker nobody commands unless the owner names what** (`mqtt.md`), nothing the broker had kept is carried out, and the stop always is.
- **Power asked for by a macro during a print waits for its end**, the computer's as that of a locked device, since a macro at the end of a file runs while Klipper
  still says `printing`. The console says so. It is done once the print is complete, cancelled or reset and
  `Limits::rest_before_power` has passed, in which the last moves are made. Any other print, a failed one, Klipper going away or
  shutting down, and `Limits::power_waits_for_a_print` call it off, and so does a person with one press at the print
  (`tiller.power.call_off`), also in that rest. Klipper is asked again right before.
- **A restore of the store leaves the apps without a socket for a moment** (server.md), ours for half a second, Mainsail
  for one. That is accepted because a restore is refused during a print, somebody just asked for it, and
  `POST /printer/emergency_stop` is served throughout. What has arrived by then, a stop above all, is still carried out.
- **Changing between home and the tunnel is a reconnect** (`apps.md`, "At home and away"): nothing is replayed and nothing sent
  twice. A stop goes over the connection that stands, before a change; one pressed while none stands is dropped like all else.
- **What does not look like the printer known is sent no stop either** (`apps.md`, "At home and away"): there is no connection to it, and the
  button says so as it does without one. Looking first costs one round trip on connecting, and at most
  `Timing::home_answers_within` where a server answers only a part.
- **A window from outside loses its socket, and with it the stop, when its session at Cloudflare ends** (server.md, "The door
  to Cloudflare"), until the person logs in again. That is accepted, since somebody shut out must not keep the printer. The
  desktop app renews its sign-in and connects again by itself, for as long as Cloudflare lets it.
- **A print outlasts the link.** One that was on when the link to Klipper dropped counts as on, also after `tillerd`
  restarts, until Klipper says otherwise or its process is known to be gone. Where the process cannot be seen
  (a socket forwarded from elsewhere, another container) it counts for a day. The stop and cancelling are not refused.
- **A dangerous press is confirmed**: starting a print, cancel, restart, reboot, power off, delete. The question names
  the thing ("Cancel benchy.gcode?"). Pause, resume and stop are not asked about. The session itself sends nothing without a
  yes to the very question it would ask at that moment (`apps.md`), so an app cannot forget to ask.
- **Manual Z probing (`Action::ByHand`) asks no question**, since each press is a small move somebody is watching in a probe begun on purpose, nor do accepting or aborting; a press that could not be sent is dropped and never replayed.
- **Cartographer probe calibration (`Action::Cartographer`) asks first** for every calibration step and model removal, naming what moves and the nozzle temperature limit for steps that touch. Calibration and model changes are refused while printing or paused and while another calibration runs, a calibration also while a manual probe is open, and one that touches the bed while the nozzle's temperature or target exceeds the touch limit; we never lower a nozzle target by ourselves, never home Z for the first scan calibration, and save only through `Action::SaveConfig`.
- **A temperature preset pressed during a print asks first**, since one press changes several heaters under it. Idle, it does not.
- **Choosing another spool, or none, while a print runs and is not paused asks first**: what is used from then on is taken off
  the other spool, or not counted. In a pause, where filament is changed, it does not.
- **A stop before signing in is refused** where a printer has `force_logins`, by the owner's ruling and as at Moonraker, or anybody on the network could stop a
  print. The app says that it was refused; the print goes on.
- **No theme hides the stop**: one in which it can hardly be seen is refused (`look.md`). No layout of the dashboard hides the card of the print,
  where it is paused and cancelled (`apps.md`).
- **Klipper is the authority on limits.** An app greys out what `toolhead` says cannot be done, but
  never relies on it: a refusal from Klipper is shown in its own words.
- **Paused is not idle.** Homing Z, or all axes, and jogging Z down are refused: the nozzle would run into the print.
  Resuming brings it back to its height.
- **Text from a person goes to Klipper as they wrote it.** A script we build ourselves takes numbers
  from typed values, never from formatted input, and finite ones only.
- **Parking for a time-lapse is Klipper's alone** (`timelapse.md`): off until turned on, never paused or unhomed, back to the very place it
  left, and held for a fixed time, never until a picture came.
- **Our `PAUSE` always pauses and our `CANCEL_PRINT` always cancels** (`pause.md`), cold, unhomed or with nonsense in the settings: Klipper's own command comes
  before any move, and on a cancel the heaters go off before one too. Somebody's own macros of those names are never replaced.
- **Lights come after the print** (`lights.md`): what they send Klipper by themselves is few, bounded for a whole print and spaced out, one script at a time,
  and nothing waits for it. They are no safety device, and nothing is decided by them.
- **A print outlives us.** Nothing in `klipper/` calls `tillerd` and waits, and `tillerd` going away
  leaves every heater and motor as it was.
- **Only `tiller-sim` in tests and development.** Never point a build at a printer on the network
  unless the owner asks for exactly that, in that session.
