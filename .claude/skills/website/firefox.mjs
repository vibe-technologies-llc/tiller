import { spawn } from "node:child_process";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

const CONNECT_ATTEMPTS = 100;

export const pause = (ms) => new Promise((done) => setTimeout(done, ms));

const freePort = () =>
  new Promise((done) => {
    const server = createServer();
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => done(port));
    });
  });

const connect = async (port) => {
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

const conversation = (socket, onLog) => {
  const waiting = new Map();
  let lastId = 0;

  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data);

    if (message.method === "log.entryAdded") {
      onLog(message.params);
    } else if (waiting.has(message.id)) {
      waiting.get(message.id)(message);
      waiting.delete(message.id);
    }
  };

  return (method, params) =>
    new Promise((done, failed) => {
      lastId += 1;
      waiting.set(lastId, (reply) =>
        reply.type === "error" ? failed(new Error(`${method}: ${reply.message}`)) : done(reply.result),
      );
      socket.send(JSON.stringify({ id: lastId, method, params }));
    });
};

export const withFirefox = async (work, { environment = {}, preferences = {}, onLog = () => {} } = {}) => {
  const port = await freePort();
  const profile = await mkdtemp(join(tmpdir(), "tiller-shot-"));
  const lines = Object.entries(preferences).map(
    ([name, value]) => `user_pref(${JSON.stringify(name)}, ${JSON.stringify(value)});\n`,
  );

  await writeFile(join(profile, "user.js"), lines.join(""));

  const firefox = spawn(
    "firefox",
    ["--headless", "--no-remote", "--profile", profile, `--remote-debugging-port=${port}`],
    { stdio: "ignore", env: { ...process.env, ...environment } },
  );
  const gone = new Promise((done) => {
    firefox.once("exit", done);
    firefox.once("error", done);
  });

  try {
    const socket = await connect(port);
    const ask = conversation(socket, onLog);

    await ask("session.new", { capabilities: {} });
    await ask("session.subscribe", { events: ["log.entryAdded"] });

    const result = await work(ask);

    socket.close();
    return result;
  } finally {
    firefox.kill();
    await gone;
    await rm(profile, { recursive: true, force: true, maxRetries: 5 });
  }
};
