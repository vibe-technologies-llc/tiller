import { spawn } from "node:child_process";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

const [url, output, size = "1280x800", script] = process.argv.slice(2);

if (!output) {
  console.error("usage: shot.mjs URL OUTPUT.png [WIDTHxHEIGHT] [SCRIPT]");
  process.exit(2);
}

const SETTLE_MS = 1500;
const CONNECT_ATTEMPTS = 100;
const [width, height] = size.split("x").map(Number);

const pause = (ms) => new Promise((done) => setTimeout(done, ms));

const freePort = () =>
  new Promise((done) => {
    const server = createServer();
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => done(port));
    });
  });

const port = await freePort();
const profile = await mkdtemp(join(tmpdir(), "tiller-shot-"));
const firefox = spawn(
  "firefox",
  ["--headless", "--no-remote", "--profile", profile, `--remote-debugging-port=${port}`],
  { stdio: "ignore" },
);

const connect = async () => {
  for (let attempt = 0; attempt < CONNECT_ATTEMPTS; attempt += 1) {
    const socket = new WebSocket(`ws://127.0.0.1:${port}/session`);
    const opened = await new Promise((done) => {
      socket.onopen = () => done(true);
      socket.onerror = () => done(false);
    });

    if (opened) return socket;
    await pause(100);
  }

  throw new Error("firefox did not open its remote port");
};

try {
  const socket = await connect();
  const waiting = new Map();
  let lastId = 0;
  let page;

  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data);

    if (message.method === "log.entryAdded") {
      const from = message.params.source.context;

      if (!from || from === page) console.log(`${message.params.level}: ${message.params.text}`);
    } else if (waiting.has(message.id)) {
      waiting.get(message.id)(message);
      waiting.delete(message.id);
    }
  };

  const ask = (method, params) =>
    new Promise((done, failed) => {
      lastId += 1;
      waiting.set(lastId, (reply) =>
        reply.type === "error" ? failed(new Error(`${method}: ${reply.message}`)) : done(reply.result),
      );
      socket.send(JSON.stringify({ id: lastId, method, params }));
    });

  await ask("session.new", { capabilities: {} });
  await ask("session.subscribe", { events: ["log.entryAdded"] });

  const { context } = await ask("browsingContext.create", { type: "tab" });
  page = context;

  await ask("browsingContext.navigate", { context, url, wait: "complete" });
  await ask("browsingContext.setViewport", { context, viewport: { width, height } });
  await pause(SETTLE_MS);

  if (script) {
    const { result, exceptionDetails } = await ask("script.evaluate", {
      expression: script,
      target: { context },
      awaitPromise: true,
    });
    console.log(exceptionDetails?.text ?? JSON.stringify(result.value ?? null));
    await pause(SETTLE_MS);
  }

  const { data } = await ask("browsingContext.captureScreenshot", { context });
  await writeFile(output, Buffer.from(data, "base64"));
  socket.close();
} finally {
  const gone = new Promise((done) => firefox.once("exit", done));

  firefox.kill();
  await gone;
  await rm(profile, { recursive: true, force: true, maxRetries: 5 });
}
