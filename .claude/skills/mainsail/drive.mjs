import { spawn } from "node:child_process";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";

const [control, remote, size = "1400x1000"] = process.argv.slice(2);

if (!remote) {
  console.error("usage: drive.mjs CONTROL_PORT FIREFOX_PORT [WIDTHxHEIGHT]");
  process.exit(2);
}

const CONNECT_ATTEMPTS = 150;
const EVENTS = ["log.entryAdded", "network.responseCompleted", "network.fetchError"];
const [width, height] = size.split("x").map(Number);

const pause = (ms) => new Promise((done) => setTimeout(done, ms));
const now = () => new Date().toISOString().slice(11, 23);

const profile = await mkdtemp(join(tmpdir(), "tiller-mainsail-"));
const firefox = spawn(
  "firefox",
  ["--headless", "--no-remote", "--profile", profile, `--remote-debugging-port=${remote}`],
  { stdio: "ignore" },
);

const leave = () => {
  firefox.once("exit", async () => {
    await rm(profile, { recursive: true, force: true });
    process.exit(0);
  });
  firefox.kill();
};

process.on("SIGTERM", leave);
process.on("SIGINT", leave);

const connect = async () => {
  for (let attempt = 0; attempt < CONNECT_ATTEMPTS; attempt += 1) {
    const socket = new WebSocket(`ws://127.0.0.1:${remote}/session`);
    const opened = await new Promise((done) => {
      socket.onopen = () => done(true);
      socket.onerror = () => done(false);
    });

    if (opened) return socket;
    await pause(100);
  }

  throw new Error("firefox did not open its remote port");
};

const socket = await connect();
const waiting = new Map();
const log = [];
let lastId = 0;

const note = ({ method, params }) => {
  if (method === "log.entryAdded") log.push(`${now()} ${params.level}: ${params.text}`);

  if (method === "network.fetchError") {
    log.push(`${now()} failed ${params.request.url} ${params.errorText}`);
  }

  if (method === "network.responseCompleted" && params.response.status >= 400) {
    log.push(`${now()} ${params.response.status} ${params.request.method} ${params.response.url}`);
  }
};

socket.onmessage = ({ data }) => {
  const message = JSON.parse(data);

  note(message);
  waiting.get(message.id)?.(message);
  waiting.delete(message.id);
};

const ask = (method, params) =>
  new Promise((done, failed) => {
    lastId += 1;
    waiting.set(lastId, (reply) => {
      if (reply.type === "error") failed(new Error(`${method}: ${reply.message}`));
      else done(reply.result);
    });
    socket.send(JSON.stringify({ id: lastId, method, params }));
  });

const recordFrames = () => {
  const Original = window.WebSocket;
  const now = () => new Date().toISOString().slice(11, 23);

  window.frames_seen = [];
  window.WebSocket = class extends Original {
    constructor(...address) {
      super(...address);
      window.frames_seen.push(`${now()} open ${address[0]}`);
      this.addEventListener("message", ({ data }) =>
        window.frames_seen.push(`${now()} in ${data}`),
      );
      this.addEventListener("close", ({ code, reason }) =>
        window.frames_seen.push(`${now()} close ${code} ${reason}`),
      );
    }

    send(data) {
      window.frames_seen.push(`${now()} out ${data}`);
      super.send(data);
    }
  };

  window.having = (selector, text = "") =>
    [...document.querySelectorAll(selector)].filter((element) =>
      element.textContent.toLowerCase().includes(text.toLowerCase()),
    );
};

await ask("session.new", { capabilities: {} });
await ask("session.subscribe", { events: EVENTS });

const { context } = await ask("browsingContext.create", { type: "tab" });

await ask("browsingContext.setViewport", { context, viewport: { width, height } });
await ask("script.addPreloadScript", { functionDeclaration: recordFrames.toString() });

const evaluate = async (script) => {
  const reply = await ask("script.evaluate", {
    expression: `(async () => { ${script} })().then((value) => JSON.stringify(value) ?? "")`,
    target: { context },
    awaitPromise: true,
    userActivation: true,
  });

  return reply.exceptionDetails?.text ?? reply.result.value;
};

const answers = {
  "/go": async (url) => {
    await ask("browsingContext.navigate", { context, url, wait: "complete" });
    return "ok";
  },

  "/eval": evaluate,

  "/shot": async (path) => {
    const { data } = await ask("browsingContext.captureScreenshot", { context });

    await writeFile(path, Buffer.from(data, "base64"));
    return path;
  },

  "/log": async () => log.splice(0).join("\n"),
};

const server = createServer(async (request, response) => {
  const chunks = [];

  for await (const chunk of request) chunks.push(chunk);

  try {
    const answer = answers[request.url];
    const said = answer ? await answer(Buffer.concat(chunks).toString()) : "no such thing";

    response.end(`${said}\n`);
  } catch (error) {
    response.end(`failed: ${error.message}\n`);
  }
});

server.listen(Number(control), "127.0.0.1", () => console.log("ready"));
