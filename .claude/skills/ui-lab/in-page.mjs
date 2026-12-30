export const beforeTheApp = (moment, theme) => {
  const RealDate = Date;

  window.Date = class extends RealDate {
    constructor(...given) {
      super(...(given.length ? given : [moment]));
    }

    static now() {
      return moment;
    }
  };

  if (location.protocol === "http:") {
    localStorage.setItem("tiller-look", JSON.stringify({ shows: "one", one: theme }));
  }
};

export const nameTheParts = async (width) => {
  const style = document.createElement("style");

  style.textContent = `
    *, *::before, *::after { animation: none !important; transition: none !important; caret-color: transparent !important; scrollbar-width: none !important; }
    .shell > header, .shell nav, .page-inside > :not(.showcase) { display: none !important; }
    .behind-dialogs { grid-template: minmax(0, 1fr) / minmax(0, 1fr) !important; }
    .showcase { columns: 1 !important; ${width ? `width: ${width}px;` : ""} }
    .showcase > .card:not([data-lab-shown]) { display: none; }
  `;
  document.head.append(style);
  await document.fonts.ready;

  const seen = new Map();

  return [...document.querySelectorAll(".showcase > .card")].map((card) => {
    const slug = card
      .querySelector("h2")
      .textContent.toLowerCase()
      .split(/[^a-z0-9]+/)
      .filter(Boolean)
      .join("-");
    const count = (seen.get(slug) ?? 0) + 1;

    seen.set(slug, count);
    card.dataset.lab = count === 1 ? slug : `${slug}-${count}`;
    return card.dataset.lab;
  });
};

export const showThePart = async (part) => {
  for (const card of document.querySelectorAll("[data-lab]")) {
    card.toggleAttribute("data-lab-shown", card.dataset.lab === part);
  }

  document.activeElement?.blur();
  document.querySelector("main.page").scrollTop = 0;
  await new Promise((done) => setTimeout(done, 60));
  await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
};

export const middleOfTheButton = (part, words) => {
  const button = [...document.querySelectorAll(`[data-lab="${part}"] button`)].find(
    (button) => button.textContent.trim() === words,
  );

  if (!button) throw new Error(`${part} has no button ${words}`);

  const edge = button.getBoundingClientRect();

  return { x: Math.round(edge.x + edge.width / 2), y: Math.round(edge.y + edge.height / 2) };
};

export const pressTheButton = async (part, words) => {
  const button = [...document.querySelectorAll(`[data-lab="${part}"] button`)].find(
    (button) => button.textContent.trim() === words,
  );

  if (!button) throw new Error(`${part} has no button ${words}`);
  button.focus();
  button.click();
  await new Promise((done) => setTimeout(done, 100));
};

export const lookForFaults = (part, smallestTarget, coveredControls) => {
  const card = document.querySelector(`[data-lab="${part}"]`);
  const edge = card.getBoundingClientRect();
  const all = [...card.querySelectorAll("*")].filter((element) => element.checkVisibility());
  const faults = [];

  const calledAs = (element) => {
    const words = (element.getAttribute("aria-label") ?? element.textContent).trim().slice(0, 40);
    const kind = element.getAttribute("class") ?? element.getAttribute("role") ?? "";

    return `<${element.tagName.toLowerCase()}${kind && ` ${kind}`}> ${JSON.stringify(words)}`;
  };
  const isCutOffInside = (element) => {
    for (let box = element.parentElement; box && box !== card; box = box.parentElement) {
      if (getComputedStyle(box).overflowX !== "visible") return true;
    }

    return false;
  };
  const isUnseen = (element) => {
    const { width, height } = element.getBoundingClientRect();

    return width <= 1 || height <= 1 || getComputedStyle(element).opacity === "0";
  };

  const wide = all.filter(
    (element) =>
      !isUnseen(element) &&
      !(element instanceof SVGElement) &&
      element.getBoundingClientRect().right > edge.right + 1 &&
      !isCutOffInside(element),
  );

  for (const element of wide.filter((element) => !wide.includes(element.parentElement))) {
    const over = Math.round(element.getBoundingClientRect().right - edge.right);

    faults.push(`sticks out of its card by ${over} px: ${calledAs(element)}`);
  }

  const reachOf = (control) => {
    const { left, top, width, height } = control.getBoundingClientRect();
    const [x, y] = [left + width / 2, top + height / 2];
    const labels = [...(control.labels ?? [])];
    const isHit = (across, down) => {
      const hit = document.elementFromPoint(across, down);

      return control.contains(hit) || labels.some((label) => label.contains(hit));
    };
    const reach = (stepAcross, stepDown) => {
      let steps = 0;

      while (steps < smallestTarget && isHit(x + stepAcross * (steps + 1), y + stepDown * (steps + 1))) steps += 1;
      return steps;
    };

    if (!isHit(x, y)) return null;
    return { across: reach(-1, 0) + reach(1, 0) + 1, down: reach(0, -1) + reach(0, 1) + 1 };
  };

  const controls = all.filter(
    (element) =>
      element.matches(
        "button, a[href], input, select, textarea, [role=button], [role=slider], [role=switch], [role=tab], [role=radio]",
      ) && !element.closest("[aria-hidden=true], [inert]"),
  );

  for (const control of controls) {
    const labels = [...(control.labels ?? [])];
    const isNamed =
      control.getAttribute("aria-label")?.trim() ||
      control.getAttribute("aria-labelledby") ||
      control.textContent.trim() ||
      control.title ||
      labels.some((label) => label.textContent.trim());

    if (!isNamed) faults.push(`has no name for a screen reader: ${calledAs(control)}`);

    const isCovered = coveredControls.some((selector) => control.matches(selector));

    if (smallestTarget && !isCovered && !isUnseen(control)) {
      const reach = reachOf(control);

      if (reach && Math.min(reach.across, reach.down) < smallestTarget - 1) {
        const { across, down } = reach;
        const least = [across, down].map((length) => Math.min(length, smallestTarget));

        faults.push(`gives a finger ${least.join(" by ")} px, less than ${smallestTarget}: ${calledAs(control)}`);
      }
    }
  }

  return [...new Set(faults)];
};
