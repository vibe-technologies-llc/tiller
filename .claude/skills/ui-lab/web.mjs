import { mkdir, readFile, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join, normalize } from "node:path";

import { pause, withFirefox } from "../website/firefox.mjs";
import { beforeTheApp, lookForFaults, middleOfTheButton, nameTheParts, pressTheButton, showThePart } from "./in-page.mjs";

const A_FIXED_MOMENT = Date.UTC(2026, 0, 1, 12);
const TALLEST = 4000;
const PIXELS_A_POINT = 2;
const PARTS_APPEAR_WITHIN_MS = 30_000;
const NO_PRINTER_HERE = "/websocket";
const SIZES = {
  wide: { window: 1280, card: 520, low: 844 },
  phone: { window: 390, card: null, low: 844, smallestTarget: 44 },
};
const COVERED_BY_A_DRAGGED_EXAMPLE = [
  { part: "cards-of-the-dashboard-being-arranged", control: '[aria-label^="Lights: "]' },
  { part: "what-is-lined-up", control: '[aria-label="What can be done with benchy.gcode"]' },
  { part: "what-is-lined-up", control: '.showcase-wide a[href$="benchy.gcode"]' },
];
const SCENES = [
  { part: "dialog-and-toast", name: "dialog", pressed: "Open a dialog" },
  { part: "dialog-and-toast", name: "refusal", pressed: "Refuse something" },
  { part: "dialog-and-toast", name: "news", pressed: "Tell some news" },
  { part: "choices", name: "menu", pressed: "Menu" },
  { part: "buttons", name: "held", held: "With an icon" },
  { part: "buttons", name: "held-bare", held: "Bare" },
  { part: "empty-state", name: "held-primary", held: "Upload" },
];
const KINDS = {
  ".css": "text/css",
  ".html": "text/html",
  ".js": "text/javascript",
  ".png": "image/png",
  ".wasm": "application/wasm",
  ".webmanifest": "application/manifest+json",
  ".woff2": "font/woff2",
};

const serve = async (folder) => {
  const server = createServer(async ({ url }, reply) => {
    const path = normalize(decodeURIComponent(new URL(url, "http://lab").pathname));
    const isAPage = !extname(path);

    if (isAPage && path !== "/parts") {
      reply.writeHead(404).end();
      return;
    }

    try {
      const name = isAPage ? "index.html" : path;
      const contents = await readFile(join(folder, name));

      reply.writeHead(200, { "content-type": KINDS[extname(name)] ?? "application/octet-stream" }).end(contents);
    } catch {
      reply.writeHead(404).end();
    }
  });

  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  return server;
};

const captureOne = async (ask, address, look, { folder, has, faults, logged }) => {
  const { theme, size } = look;
  const { window, card, low, smallestTarget } = SIZES[size];
  const place = join(folder, `${theme}-${size}`);
  const { context } = await ask("browsingContext.create", { type: "tab" });
  const inPage = async (work, ...given) => {
    const reply = await ask("script.evaluate", {
      expression: `Promise.resolve((${work})(...${JSON.stringify(given)})).then((found) => JSON.stringify(found ?? null))`,
      target: { context },
      awaitPromise: true,
    });

    if (reply.type === "exception") throw new Error(reply.exceptionDetails.text);
    return JSON.parse(reply.result.value);
  };
  const resize = (height) =>
    ask("browsingContext.setViewport", {
      context,
      viewport: { width: window, height },
      devicePixelRatio: PIXELS_A_POINT,
    });
  const shoot = async (name, clip) => {
    const { data } = await ask("browsingContext.captureScreenshot", { context, ...(clip && { clip }) });

    await writeFile(join(place, `${name}.png`), Buffer.from(data, "base64"));
  };
  const holdDown = (place) =>
    ask("input.performActions", {
      context,
      actions: [
        {
          type: "pointer",
          id: "mouse",
          actions: [{ type: "pointerMove", ...place }, { type: "pointerDown", button: 0 }, { type: "pause", duration: 100 }],
        },
      ],
    });
  const open = async (height) => {
    await resize(height);
    await ask("browsingContext.navigate", { context, url: address, wait: "complete" });

    const patience = Date.now() + PARTS_APPEAR_WITHIN_MS;

    while (!(await inPage(() => document.querySelector(".showcase > .card") !== null))) {
      if (Date.now() > patience) throw new Error("the page of parts did not appear, is dist/web a debug build?");
      await pause(100);
    }

    return inPage(nameTheParts, card);
  };

  await mkdir(place, { recursive: true });

  const { script } = await ask("script.addPreloadScript", {
    functionDeclaration: `() => (${beforeTheApp})(${A_FIXED_MOMENT}, ${JSON.stringify(theme)})`,
    contexts: [context],
  });
  const parts = (await open(TALLEST)).filter(has);

  for (const part of parts) {
    await inPage(showThePart, part);

    const { nodes } = await ask("browsingContext.locateNodes", {
      context,
      locator: { type: "css", value: `[data-lab="${part}"]` },
    });

    await shoot(part, { type: "element", element: { sharedId: nodes[0].sharedId } });

    const covered = COVERED_BY_A_DRAGGED_EXAMPLE.filter((entry) => entry.part === part).map(({ control }) => control);

    for (const fault of await inPage(lookForFaults, part, smallestTarget ?? null, covered)) {
      faults.push({ app: "web", theme, size, part, fault });
    }
  }

  for (const { part, name, pressed, held } of SCENES.filter(({ part }) => parts.includes(part))) {
    await open(low);
    await inPage(showThePart, part);

    if (held) {
      await holdDown(await inPage(middleOfTheButton, part, held));
    } else {
      await inPage(pressTheButton, part, pressed);
    }

    await shoot(`${part}--${name}`);
    await ask("input.releaseActions", { context });
  }

  for (const { level, text, source } of logged.splice(0)) {
    if (source.context === context && level === "error" && !text.includes(NO_PRINTER_HERE)) {
      faults.push({ app: "web", theme, size, part: null, fault: `the page logged: ${text}` });
    }
  }

  await ask("script.removePreloadScript", { script });
  await ask("browsingContext.close", { context });
};

export const captureTheWebsite = async ({ website, folder, looks, has }) => {
  const server = await serve(website);
  const address = `http://127.0.0.1:${server.address().port}/parts`;
  const faults = [];
  const logged = [];

  try {
    await withFirefox(
      async (ask) => {
        for (const look of looks) {
          await captureOne(ask, address, look, { folder, has, faults, logged });
        }
      },
      {
        environment: { TZ: "UTC" },
        preferences: { "ui.prefersReducedMotion": 1, "widget.gtk.overlay-scrollbars.enabled": false, "intl.accept_languages": "en-GB" },
        onLog: (entry) => logged.push(entry),
      },
    );
  } finally {
    server.closeAllConnections();
    server.close();
  }

  return faults;
};
