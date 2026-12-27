const escaped = (text) =>
  text.replace(/[&<>"]/g, (letter) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[letter]);

const grouped = (all, keyOf) => {
  const groups = new Map();

  for (const one of all) groups.set(keyOf(one), [...(groups.get(keyOf(one)) ?? []), one]);
  return groups;
};

const STYLE = `
  :root { color-scheme: dark; font: 14px/1.5 system-ui, sans-serif; background: #202020; color: #eee; }
  body { margin: 0; }
  header { position: sticky; top: 0; z-index: 1; display: flex; flex-wrap: wrap; gap: 8px 20px; align-items: center; padding: 10px 20px; background: #181818; border-bottom: 1px solid #444; }
  h1 { font-size: 16px; margin: 0; }
  h2 { font-size: 15px; margin: 0 0 10px; }
  main > section { padding: 20px; border-bottom: 1px solid #383838; }
  .looks { display: flex; flex-wrap: wrap; gap: 20px; align-items: flex-start; }
  figure { margin: 0; }
  figcaption { color: #b5b5b5; margin-bottom: 4px; }
  figure[data-state=changed] figcaption, figure[data-state=new] figcaption { color: #ffc861; }
  figure[data-state=gone] figcaption { color: #ff8d8d; }
  .views { display: flex; gap: 8px; align-items: flex-start; }
  img { display: block; max-width: 100%; }
  .difference { position: relative; isolation: isolate; background: #000; }
  .difference img + img { position: absolute; inset: 0 auto auto 0; mix-blend-mode: difference; }
  .difference { filter: brightness(4); }
  ul { margin: 0 0 12px; padding-left: 20px; }
  .fresh { color: #ffc861; }
  [hidden] { display: none !important; }
`;

const SCRIPT = `
  const form = document.querySelector("form");
  const sift = () => {
    const chosen = Object.fromEntries(new FormData(form));
    for (const figure of document.querySelectorAll("figure")) {
      const { app, theme, size, state } = figure.dataset;
      figure.hidden = (chosen.app && app !== chosen.app) || (chosen.theme && theme !== chosen.theme)
        || (chosen.size && size !== chosen.size) || (chosen.only && state === "same");
    }
    for (const part of document.querySelectorAll("main > section")) {
      part.hidden = !part.id.includes(chosen.part.toLowerCase()) || !part.querySelector("figure:not([hidden])");
    }
  };
  form.addEventListener("input", sift);
  form.addEventListener("submit", (event) => event.preventDefault());
  sift();
`;

const image = (folder, { path, part }, scale = 0.5) =>
  `<img loading="lazy" src="${folder}/${escaped(path)}" alt="${escaped(part)}, ${folder}" onload="this.width = this.naturalWidth * ${scale}">`;

const views = (picture) => {
  const [now, kept] = [image("now", picture), image("kept", picture)];

  switch (picture.state) {
    case "changed":
      return `${kept}${now}<div class="difference">${kept}${now}</div>`;
    case "gone":
      return kept;
    default:
      return now;
  }
};

const figure = (picture) => {
  const { app, theme, size, state } = picture;
  const said = state === "changed" ? "changed: before, now, difference" : state;

  return `<figure data-app="${app}" data-theme="${theme}" data-size="${size}" data-state="${state}">
    <figcaption>${app}, ${theme}, ${size}, ${said}</figcaption><div class="views">${views(picture)}</div></figure>`;
};

const list = (faults) => {
  if (!faults.length) return "";

  const lines = [...grouped(faults, ({ fault }) => fault)].map(([fault, all]) => {
    const looks = all.map(({ theme, size }) => `${theme} ${size}`).join(", ");

    return `<li${all.some(({ isNew }) => isNew) ? ' class="fresh"' : ""}>${escaped(fault)} (${looks})</li>`;
  });

  return `<ul>${lines.join("")}</ul>`;
};

const choice = (name, all) =>
  `<label>${name} <select name="${name}"><option value="">all</option>${[...new Set(all)]
    .map((one) => `<option>${one}</option>`)
    .join("")}</select></label>`;

export const report = (pictures, faults) => {
  const parts = [...grouped(pictures, ({ part }) => part)].sort(([one], [other]) => one.localeCompare(other));
  const inOrder = (all) =>
    all.toSorted((one, other) => `${one.theme}${one.size}${one.app}`.localeCompare(`${other.theme}${other.size}${other.app}`));
  const sections = parts.map(
    ([part, all]) => `<section id="${escaped(part)}"><h2>${escaped(part)}</h2>
      ${list(faults.filter((fault) => fault.part === part))}
      <div class="looks">${inOrder(all).map(figure).join("")}</div></section>`,
  );
  const of = (key) => pictures.map((picture) => picture[key]);
  const hasABaseline = pictures.some(({ state }) => state !== "new");

  return `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>UI lab</title><style>${STYLE}</style></head><body>
<header><h1>UI lab</h1><form class="views">
  <label>part <input name="part" type="search"></label>
  ${choice("app", of("app"))} ${choice("theme", of("theme"))} ${choice("size", of("size"))}
  <label><input name="only" type="checkbox"${hasABaseline && pictures.some(({ state }) => state !== "same") ? " checked" : ""}> only what differs</label>
</form></header>
${list(faults.filter(({ part }) => part === null))}
<main>${sections.join("\n")}</main>
<script>${SCRIPT}</script></body></html>
`;
};
