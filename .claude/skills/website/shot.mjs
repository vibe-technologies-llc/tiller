import { writeFile } from "node:fs/promises";

import { pause, withFirefox } from "./firefox.mjs";

const [url, output, size = "1280x800", script] = process.argv.slice(2);

if (!output) {
  console.error("usage: shot.mjs URL OUTPUT.png [WIDTHxHEIGHT] [SCRIPT]");
  process.exit(2);
}

const SETTLE_MS = 1500;
const [width, height] = size.split("x").map(Number);

let page;

const onLog = ({ level, text, source }) => {
  if (!source.context || source.context === page) console.log(`${level}: ${text}`);
};

await withFirefox(
  async (ask) => {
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
  },
  { onLog },
);
