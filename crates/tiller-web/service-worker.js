const OF_THE_SERVER = [
  "access/",
  "api/",
  "klippysocket",
  "machine/",
  "printer/",
  "server/",
  "tiller/",
  "webcam/",
];

const OFFLINE = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="color-scheme" content="dark light">
<title>tiller</title>
<style>
  :root {
    --ground: #0a0a0a;
    --text: #ededed;
    --muted: #a3a3a3;
    --accent: #4c9dff;
    --accent-ink: #0a0a0a;
  }

  @media (prefers-color-scheme: light) {
    :root {
      --ground: #eef2f7;
      --text: #142030;
      --muted: #4d5f75;
      --accent: #1b62c4;
      --accent-ink: #ffffff;
    }
  }

  body {
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 12px;
    box-sizing: border-box;
    min-height: 100vh;
    min-height: 100dvh;
    margin: 0;
    padding: calc(24px + env(safe-area-inset-top)) calc(24px + env(safe-area-inset-right))
      calc(24px + env(safe-area-inset-bottom)) calc(24px + env(safe-area-inset-left));
    background: var(--ground);
    color: var(--text);
    font: 16px/1.5 system-ui, sans-serif;
    text-align: center;
  }

  h1 {
    margin: 0;
    font-size: 22px;
    line-height: 1.3;
  }

  p {
    max-width: 34ch;
    margin: 0;
    color: var(--muted);
  }

  a {
    display: grid;
    place-content: center;
    min-width: 160px;
    min-height: 48px;
    margin-top: 12px;
    border-radius: 6px;
    background: var(--accent);
    color: var(--accent-ink);
    font-weight: 600;
    text-decoration: none;
  }
</style>
</head>
<body>
<h1>The printer cannot be reached</h1>
<p>The emergency stop does not reach it either. To stop it now, use the printer's own screen or power switch.</p>
<p>See that this device is on the printer's network and that the printer is on.</p>
<a href="">Try again</a>
</body>
</html>`;

function offline() {
  return new Response(OFFLINE, {
    status: 503,
    headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" },
  });
}

self.addEventListener("install", () => self.skipWaiting());

self.addEventListener("fetch", (event) => {
  const { request } = event;

  if (request.mode !== "navigate" || request.method !== "GET") return;

  const path = new URL(request.url).pathname.slice(1);

  if (OF_THE_SERVER.some((prefix) => path.startsWith(prefix))) return;

  event.respondWith(fetch(request).catch(offline));
});
