# Being told on your phone

`tillerd` can tell your phone that a print finished, failed or paused, wherever you are and without any app of ours being
open. The easiest way is **ntfy**, a free app that needs no account.

There is no page for this in the apps yet. Until there is, the calls below set it up; run them on a computer at home, with
your printer's address in place of `printer.local:7125`. If your printer asks for a login, add
`-H "X-Api-Key: <your key>"`.

## ntfy, in a minute

1. Install **ntfy** on your phone, from the App Store, Google Play or F-Droid.
2. Ask `tillerd` for an address:

   ```sh
   curl -X POST http://printer.local:7125/tiller/notices/receiver
   ```

3. The answer holds an `address` such as `https://ntfy.sh/k3b9...`. In the app, press **+**, and enter the last part of it as
   the topic. Write it down now: it is not shown again.
4. Send yourself a test, with the `id` from the same answer:

   ```sh
   curl -X POST "http://printer.local:7125/tiller/notices/test?id=<id>"
   ```

**Whoever knows the address reads the notices**, so show it to nobody else. It is made at random and cannot be guessed. The
notices go through `ntfy.sh`, whose operators can read them: the name of the file, how long it took, Klipper's message, the
address a press opens, and the picture if you ask for one. Nobody can do anything to your printer with it: a notice has no
buttons, and a press only opens your printer's page.

If you run a server of ntfy's yourself, name it: `-H "Content-Type: application/json" -d '{"address": "https://ntfy.example.com",
"token": "tk_..."}'`. On your home network it may begin with `http://`; anywhere else it has to be `https://`.

## What you are told

| Event | Name | At first |
|---|---|---|
| The print finished | `finished` | on |
| It failed, with Klipper's words | `failed` | on |
| It paused, and why, such as filament that ran out | `paused` | on |
| Klipper shut down | `shutdown` | on |
| Somebody cancelled it | `cancelled` | off |
| The first layer is done | `first_layer` | off |
| A share of the print is done | `share` | off |
| The job queue waits for you, also after `tillerd` started again | `queue_waits` | off |

Each receiver has its own choice. Change one with its `id` and only what is to change:

```sh
curl -X POST http://printer.local:7125/tiller/notices/change -H "Content-Type: application/json" -d '{
  "id": "<id>",
  "events": ["finished", "failed", "paused", "shutdown", "share"],
  "shares": [50, 90],
  "quiet": {"enabled": true, "from": "22:00", "until": "07:00"},
  "picture": "preview"
}'
```

- **`quiet`** is a time in which only failures and shutdowns come through. The rest is not sent later.
- **`picture`** is `none`, `preview` (the slicer's picture of the file) or `camera` (a snapshot of the first camera). It leaves your
  house with the notice, so it is `none` until you choose otherwise.
- **`opens`** is the page a press opens. Without it, that is your name at Cloudflare if you have one (`docs/remote.md`), else
  the printer's address at home.
- **`enabled`** switches a receiver off without forgetting it, and **`name`** names it.

A pause is told after ten seconds, so the short ones of timelapse macros stay quiet. If the service or your internet is
down, `tillerd` tries again for three hours. A print never waits for any of it.

`GET /tiller/notices/list` lists the receivers, and `DELETE /tiller/notices/receiver?id=<id>` removes one.

## Other services

Had you `[notifier]` sections for Moonraker? [`tillerd import`](moonraker.md) turns those for ntfy, Discord, Telegram, Matrix and JSON into receivers.

Add them with the same call as ntfy, `POST /tiller/notices/receiver`, and one of these:

| Service | What it needs |
|---|---|
| Discord | `{"service": "discord", "address": "https://discord.com/api/webhooks/..."}`, from the channel's settings, **Integrations** |
| Telegram | `{"service": "telegram", "token": "123456:ABC...", "to": "123456789"}`: the token from `@BotFather`, and the number of your chat with the bot. Write to the bot first |
| Matrix | `{"service": "matrix", "address": "https://matrix.example.com", "token": "...", "to": "!room:example.com"}`, in a room without encryption |
| What Moonraker posted JSON to | `{"service": "apprise_json", "address": "https://example.com/hook", "token": "..."}`, the token only if it wants one |
| Anything else | `{"service": "webhook", "address": "https://example.com/hook", "token": "..."}`, the token only if it wants one |

Tokens and addresses are kept in the printer's store and never shown again.

### What a webhook gets

A `POST` with JSON, and `Authorization: Bearer <token>` if there is a token. Any answer from 200 to 299 will do; a redirect is not
followed.

```json
{
  "version": 1,
  "id": "0f8fad5bd9cb469fa16570867728950e",
  "time": 1766480000.5,
  "event": "finished",
  "urgency": "normal",
  "title": "Finished: benchy.gcode",
  "text": "It took 1 h 12 min and 4.2 m of filament.",
  "file": "parts/benchy.gcode",
  "seconds": 4325,
  "filament_mm": 4210.7,
  "share": null,
  "opens": "http://192.168.1.20:7125",
  "picture": {"type": "image/png", "data": "<base64>"}
}
```

`event` is one of the names above, `macro` or `test`; `urgency` is `normal`, `high` or `urgent`; what does not apply is `null`.

### What a JSON notifier of Moonraker's gets

Moonraker sends its notices through Apprise, and whatever took those from `json://` or `jsons://` can go on doing so. It gets a `POST`
with the fields Apprise sends, and the `Authorization` it had: the user and password of the old address, or `Bearer <token>`.

```json
{
  "version": "1.0",
  "title": "Finished: benchy.gcode",
  "message": "It took 1 h 12 min and 4.2 m of filament.",
  "attachments": [{"filename": "print.png", "base64": "<base64>", "mimetype": "image/png"}],
  "type": "success"
}
```

`type` is `success` when a print finished, `failure` when one failed or Klipper shut down, `warning` for a pause, a cancel or a queue that
waits, and `info` for the rest. From Moonraker it was always `info`. `attachments` is empty without a `picture`. What is
new is better told with a webhook, whose fields say more.

## From a macro

```
[gcode_macro CHANGE_TO_RED]
gcode:
  {action_call_remote_method("notify", name="ntfy", message="Change the filament to red")}
  PAUSE
```

`name` is the receiver's name.
