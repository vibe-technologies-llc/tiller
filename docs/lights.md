# Lights

`tillerd` makes strips of coloured lights follow a print: a bar that fills while the printer heats, another that shows how far the print is, amber while
it is paused, red when it failed, green when it is done, and dark ten minutes later. It knows two kinds:

- strips on the printer's own board, `[neopixel ...]` and `[dotstar ...]` in Klipper's configuration. They are found by themselves.
- strips on a [WLED](https://kno.wled.ge) in your network, named in `tiller.toml`.

Nothing lights up until you turn a strip on.

## In the app

The desktop app and the website have a page **Lights** as soon as there is a strip. The phone apps offer it too, but so far it only
lists the strips, turns them on and off and lets them follow the print again.

1. Turn on **Follow prints** at a strip. That is all it needs.
2. **Show a colour** lights the strip, or one part of it, in a colour of your choice. It stays until you press **Follow the print again** or the next print begins.
3. **Set up** is for the brightness, the end the bars begin at, and dividing the strip into parts, such as a logo that is always white.
4. **What a print looks like** has the colour of each stage, and how long after a print the lights go out.
5. A **scene** lights several strips and parts with one press. Scenes and the switches are on the dashboard too, in the card Lights.

While you set something up, the page draws how it will look, at any stage you pick. **Preview on the lights** shows it on the strip itself. It ends when you leave the page, and
otherwise by itself 20 seconds after your last change. Nothing is kept until you press **Keep**.

## A WLED

```toml
[wled.chamber]
address = "192.168.1.80"
```

`tillerd` reads the file when it starts. A port goes behind the address, `192.168.1.80:8080`. The number of lights is set in WLED itself.
`initial_preset`, or `initial_red`, `initial_green`, `initial_blue` and `initial_white` from 0 to 1, are what Moonraker's own calls switch it on with. A WLED on a
serial port is not supported.

## With calls

Everything the page does can be done from a script as well.

### Turning a strip on

The name of a strip is that of its section, `neopixel case` or `wled chamber`. This lists them all, with what each shows now:

```sh
curl http://printer.local:7125/tiller/lights/status
```

And this turns one on:

```sh
curl http://printer.local:7125/tiller/lights/strip -H "Content-Type: application/json" \
  -d '{"strip": "neopixel case", "settings": {"is_used": true, "brightness": 60}}'
```

`is_reversed` lets the bars begin at the other end.

### Parts

A strip can be divided. Lights are counted from 1, and a part may have a look of its own, always or for each stage of a print. Here the first
twenty stay white and the rest shows the print:

```json
{"strip": "neopixel case", "settings": {"is_used": true, "parts": [
  {"name": "chamber", "first": 1, "last": 20, "always": {"shows": "still", "color": "#ffffff"}},
  {"name": "front", "first": 21, "last": 40}
]}}
```

A look `shows` one of `dark`, `still`, `bar`, `breathe`, `blink`, `chase` and `rainbow`. A colour is `#rrggbb`, or `#rrggbbww` for a strip with white lights.

## Who decides

- A colour you choose in tiller stays until you give the strip back or the next print begins.
- A colour set by a macro, in the console, in Mainsail or in WLED's own app stays until the print gets to its next stage, such as from heating to printing.
- To keep a strip for your own macros, leave it turned off here.

## Good to know

- **On the printer's own board nothing is animated**, and the bar moves every ten seconds at most. Each change is a command for Klipper, and the print comes first. A WLED animates by
  itself.
- **While the file waits for a temperature, a strip on the printer's board stands still**, since Klipper takes no other command then. A WLED goes on.
- A WLED that is switched off or out of reach holds up nothing. It is painted when it is back.
- Lights are no warning device. Do not rely on them to say that something is hot.
