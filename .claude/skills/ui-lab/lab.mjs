import { spawn } from "node:child_process";
import { cp, mkdir, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

import { report } from "./report.mjs";
import { captureTheWebsite } from "./web.mjs";

const REPOSITORY = join(dirname(fileURLToPath(import.meta.url)), "../../..");
const LAB = join(REPOSITORY, "dist/lab");
const [NOW, KEPT] = [join(LAB, "now"), join(LAB, "kept")];
const FAULTS = "faults.json";
const APPS = ["web", "desktop"];
const THEMES = ["glacier", "midnight", "fjord", "snowfield"];
const SIZES = ["wide", "phone"];
const USAGE = `usage: lab.mjs [capture] [--app ${APPS}] [--part WORD,...] [--theme ${THEMES}] [--size ${SIZES}] [--as-built]
       lab.mjs keep [--app ...] [--part WORD,...] [--theme ...] [--size ...]`;

const giveUp = (words) => {
  console.error(`${words}\n${USAGE}`);
  process.exit(2);
};

const read = () => {
  try {
    return parseArgs({
      allowPositionals: true,
      options: {
        app: { type: "string", default: APPS.join() },
        part: { type: "string", default: "" },
        theme: { type: "string", default: "glacier,snowfield" },
        size: { type: "string", default: SIZES.join() },
        "as-built": { type: "boolean", default: false },
      },
    });
  } catch (problem) {
    return giveUp(problem.message);
  }
};

const { values, positionals } = read();
const deed = positionals[0] ?? "capture";
const listed = (text) => text.split(",").filter(Boolean);
const chosen = (name, known) => {
  const words = listed(values[name]);
  const unknown = words.find((word) => !known.includes(word));

  if (unknown || !words.length) giveUp(`--${name} takes ${known}, not ${unknown ?? "nothing"}`);
  return words;
};

const apps = chosen("app", APPS);
const themes = chosen("theme", THEMES);
const sizes = chosen("size", SIZES);
const words = listed(values.part);
const looks = themes.flatMap((theme) => sizes.map((size) => ({ theme, size })));
const has = (part) => !words.length || words.some((word) => part.includes(word));
const isCovered = ({ app, theme, size, part }) =>
  apps.includes(app) && themes.includes(theme) && sizes.includes(size) && (part === null || has(part));

const run = (program, given, environment = {}) =>
  new Promise((done, failed) => {
    const child = spawn(program, given, {
      cwd: REPOSITORY,
      env: { ...process.env, ...environment },
      stdio: ["ignore", "pipe", "pipe"],
    });
    const said = [];

    child.stdout.on("data", (piece) => said.push(piece));
    child.stderr.on("data", (piece) => said.push(piece));
    child.once("error", failed);
    child.once("exit", (code) => {
      if (code === 0) done();
      else failed(new Error(`${program} ${given.join(" ")} ended with ${code}\n${Buffer.concat(said)}`));
    });
  });

const picturesIn = async (folder) => {
  const names = await readdir(folder, { recursive: true }).catch((problem) => {
    if (problem.code === "ENOENT") return [];
    throw problem;
  });

  return names
    .filter((name) => name.endsWith(".png"))
    .map((path) => {
      const [app, look, file] = path.split("/");
      const [theme, size] = look.split("-");

      return { path, app, theme, size, part: file.slice(0, -".png".length) };
    });
};

const faultsIn = async (folder) => {
  try {
    return JSON.parse(await readFile(join(folder, FAULTS), "utf8"));
  } catch (problem) {
    if (problem.code === "ENOENT") return [];
    throw problem;
  }
};

const write = (folder, faults) => writeFile(join(folder, FAULTS), `${JSON.stringify(faults, null, 2)}\n`);

const removeWhatIsCovered = async (folder) => {
  const pictures = await picturesIn(folder);

  await Promise.all(pictures.filter(isCovered).map(({ path }) => rm(join(folder, path))));
};

const drawTheWebsite = async () => {
  if (!values["as-built"]) await run("cargo", ["xtask", "web", "debug"]);

  return captureTheWebsite({
    website: join(REPOSITORY, "dist/web"),
    folder: join(NOW, "web"),
    looks,
    has,
  });
};

const drawTheDesktop = () =>
  run(
    "cargo",
    ["nextest", "run", "--profile", "lab", "-p", "tiller-desktop", "--run-ignored", "only", "-E", "test(the_lab_draws_every_part)"],
    {
      TZ: "UTC",
      TILLER_LAB_FOLDER: NOW,
      TILLER_LAB_THEMES: themes.join(),
      TILLER_LAB_SIZES: sizes.join(),
      TILLER_LAB_PARTS: words.join(),
    },
  );

const compare = async () => {
  const [now, kept] = await Promise.all([picturesIn(NOW), picturesIn(KEPT)]);
  const before = new Set(kept.map(({ path }) => path));
  const after = new Set(now.map(({ path }) => path));

  const drawn = await Promise.all(
    now.map(async (picture) => {
      if (!before.has(picture.path)) return { ...picture, state: "new" };

      const [is, was] = await Promise.all([NOW, KEPT].map((folder) => readFile(join(folder, picture.path))));

      return { ...picture, state: is.equals(was) ? "same" : "changed" };
    }),
  );
  const gone = kept.filter(({ path }) => !after.has(path)).map((picture) => ({ ...picture, state: "gone" }));

  return [...drawn, ...gone];
};

const wordsOf = ({ app, theme, size, part, fault }) => `${app} ${theme}-${size} ${part ?? "the page"} ${fault}`;

const capture = async () => {
  await mkdir(NOW, { recursive: true });
  await removeWhatIsCovered(NOW);

  const found = apps.includes("web") ? await drawTheWebsite() : [];

  if (apps.includes("desktop")) await drawTheDesktop();

  const faults = [...(await faultsIn(NOW)).filter((fault) => !isCovered(fault)), ...found];

  await write(NOW, faults);

  const pictures = await compare();

  if (!pictures.some(isCovered)) throw new Error(`no part is called ${words}`);

  const known = new Set((await faultsIn(KEPT)).map(wordsOf));
  const told = faults.map((fault) => ({ ...fault, isNew: !known.has(wordsOf(fault)) }));
  const hasABaseline = pictures.some(({ state }) => state !== "new");

  await writeFile(join(LAB, "index.html"), report(pictures, told));

  for (const { state, path } of pictures.filter(isCovered)) {
    if (state === "gone" || (hasABaseline && state !== "same")) {
      console.log(`${state}: ${relative(process.cwd(), join(state === "gone" ? KEPT : NOW, path))}`);
    }
  }

  const fresh = told.filter((fault) => fault.isNew && isCovered(fault));

  for (const fault of fresh) console.log(`fault: ${wordsOf(fault)}`);

  const count = (wanted) => pictures.filter((picture) => isCovered(picture) && picture.state === wanted).length;

  console.log(
    `${count("same")} the same, ${count("changed")} changed, ${count("new")} new, ${count("gone")} gone, ${fresh.length} new faults`,
  );
  console.log(`see ${relative(process.cwd(), join(LAB, "index.html"))}`);

  if (hasABaseline && fresh.length) process.exitCode = 1;
};

const keep = async () => {
  const pictures = (await picturesIn(NOW)).filter(isCovered);

  if (!pictures.length) giveUp("there is nothing to keep, capture first");

  await mkdir(KEPT, { recursive: true });
  await removeWhatIsCovered(KEPT);

  for (const { path } of pictures) await cp(join(NOW, path), join(KEPT, path));

  const [now, kept] = await Promise.all([faultsIn(NOW), faultsIn(KEPT)]);

  await write(KEPT, [...kept.filter((fault) => !isCovered(fault)), ...now.filter(isCovered)]);
  await writeFile(join(LAB, "index.html"), report(await compare(), now.map((fault) => ({ ...fault, isNew: false }))));
  console.log(`${pictures.length} pictures are what the next capture is compared with`);
};

const deeds = { capture, keep };

if (!Object.hasOwn(deeds, deed) || positionals.length > 1) giveUp(`there is no ${positionals.join(" ")}`);

await deeds[deed]().catch((problem) => {
  console.error(`lab: ${problem.message}`);
  process.exitCode = 2;
});
