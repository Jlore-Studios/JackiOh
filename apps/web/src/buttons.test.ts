// #3219: the buttons' five roles (buttons.css), each drawn the same on every screen, and no other
// sheet restating one's skin. #8771: no hover rule redraws a pressed or selected control.

import { readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { afterAll, beforeAll, describe, expect, it } from "vitest";

import { readSheet } from "./test/setup.ts";
import { rulePairs } from "./test/cssSheet.ts";
import { cssFiles } from "./test/sourceFiles.ts";

const SRC = dirname(fileURLToPath(import.meta.url));

const SHEETS = cssFiles(SRC).map((path) => relative(SRC, path).replaceAll("\\", "/")).sort();
const read = (sheet: string): string => readFileSync(join(SRC, sheet), "utf8");
const code = (sheet: string): string => read(sheet).replace(/\/\*[\s\S]*?\*\//g, " ");

const ROLES = ["button-primary", "button-secondary", "button-danger", "link-button", "button-plaque"];
/** The one-offs #3219 pointed at a role: none keeps a skin of its own. */
const ONE_OFFS = [
  "control-end-turn",
  "concede-dialog__stay",
  "concede-dialog__concede",
  "draw-offer__accept",
  "prompt-submit",
  "practice-play",
  "practice-result__secondary",
  "account-delete__confirm",
  "ws-history-button",
  "ws-cosmetics-button",
  "ws-action",
  "db-chip",
  "sandbox-panel__button",
  "power-button",
];
/** A declaration of a background or a border's color, with its value. */
const SKIN = /(?<![\w-])(?:background(?:-color|-image)?|border(?:-(?:top|right|bottom|left))?(?:-color)?)\s*:\s*([^;}]+)/g;
const INK = /(?<![\w-])color\s*:\s*([^;}]+)/g;
const PLAIN = /^(?:none|0|inherit|initial|unset|transparent|currentcolor)$/i;

function splitTop(text: string, separators: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let part = "";
  for (const char of text) {
    if (char === "(") depth += 1;
    if (char === ")") depth -= 1;
    if (depth === 0 && separators.includes(char)) {
      parts.push(part);
      part = "";
    } else part += char;
  }
  parts.push(part);
  return parts.map((p) => p.trim()).filter((p) => p !== "");
}

/** A selector's subject, its last compound, with its :not() arguments cut. */
function subject(selector: string): string {
  let kept = "";
  let depth = 0;
  for (let at = 0; at < selector.length; at += 1) {
    if (depth === 0 && selector.startsWith(":not(", at)) {
      depth = 1;
      at += 4;
      continue;
    }
    if (depth > 0) {
      if (selector[at] === "(") depth += 1;
      if (selector[at] === ")") depth -= 1;
      continue;
    }
    kept += selector[at];
  }
  return splitTop(kept, " >+~").at(-1) ?? "";
}

const names = (compound: string, name: string): boolean => new RegExp(String.raw`\.${name}(?![\w-])`).test(compound);
const role = (compound: string): boolean => ROLES.some((name) => names(compound, name));
const oneOff = (compound: string): boolean =>
  ONE_OFFS.some((name) => names(compound, name)) || compound.includes('[data-testid="prompt-submit"]');
/** A compound that draws a button: the element, a class named for one, or a one-off. */
const buttonish = (compound: string): boolean =>
  /(?<![\w.#-])button(?![\w-])/.test(compound) || /\.(?:[\w-]*[-_])?(?:button|btn)(?:[-_][\w-]*)?(?![\w-])/.test(compound) || oneOff(compound);

function rules(sheet: string): [string[], string][] {
  return rulePairs(code(sheet)).map(([selector, body]) => [
    splitTop(selector, ",")
      .filter((part) => !part.includes("::") && !part.startsWith("@"))
      .map(subject),
    body,
  ]);
}

const stated = (body: string, pattern: RegExp): number => [...body.matchAll(pattern)].filter((d) => !PLAIN.test((d[1] ?? "").trim())).length;

/** The button skins outside buttons.css that are no role's, per sheet: frozen, so one only falls. */
const UNROLED: Record<string, number> = {
  // Google's and Roblox's own sign-in buttons, drawn to their brands' rules.
  "auth/auth.css": 7,
  // The collection's strip and tiles' states, and a variant ladder's dashed next rung.
  "collection/collection.css": 12,
  // The dev bar's owed and pressed toggles.
  "duos/duos.css": 2,
  // An open modifier badge's edge.
  "game/board.css": 1,
  // The pressed filter chips and `.db-actions`' green, which no component renders now.
  "game/deckbuilder/deckbuilder.css": 4,
  // A compared deck's chip, which takes it out of the comparison.
  "game/deckbuilder/workshop.css": 2,
  // A reward's pick, a tile more than a button.
  "game/prompt.css": 2,
  // The landing's quests and news panels' wood.
  "routes/landing.css": 2,
  // The stats page's retry and its pager.
  "routes/stats.css": 3,
  // The top bar's buttons (#3189), which draw themselves.
  "routes/top-bar.css": 4,
  // A lesson's unlocked edge and the field guide's clear button.
  "tutorial/tutorial.css": 2,
};

describe("#3219 the button roles", () => {
  it("#3219 index.css imports buttons.css seventh, after the token sheets, and only buttons.css declares the role tokens", () => {
    expect(read("index.css")).toMatch(/^@import "\.\/fonts\.css";\n(?:@import "[^"]+";\n){5}@import "\.\/buttons\.css";\n/);
    for (const token of ["--primary-face", "--danger"]) {
      const declaring = SHEETS.filter((sheet) => new RegExp(String.raw`${token}\s*:`).test(code(sheet)));
      expect(declaring, token).toEqual(["buttons.css"]);
    }
  });

  describe("#3219 on every screen", () => {
    const styles: HTMLStyleElement[] = [];
    beforeAll(() => {
      // The page's order (index.css imports palette.css and buttons.css); the imports are cut.
      for (const sheet of ["src/palette.css", "src/buttons.css", "src/index.css", "src/auth/tavern.css"]) {
        const style = document.createElement("style");
        style.textContent = readSheet(sheet).replace(/^@import [^;]+;$/gm, "");
        document.head.append(style);
        styles.push(style);
      }
    });
    afterAll(() => {
      for (const style of styles) style.remove();
    });

    /** The skin of `control`, computed inside `classes`. */
    function drawnIn(classes: string, control: HTMLElement): string {
      const host = document.createElement("div");
      host.className = classes;
      host.append(control);
      document.body.append(host);
      const style = getComputedStyle(control);
      const skin = `${style.getPropertyValue("background")} / ${style.getPropertyValue("color")}`;
      host.remove();
      return skin;
    }

    const SKINS: Record<string, [string, string]> = {
      "button-primary": ["var(--primary-face)", "var(--primary-ink)"],
      "button-secondary": ["var(--bg-raised)", "var(--text)"],
      "button-danger": ["color-mix(in srgb, var(--danger) 22%, var(--bg-raised))", "var(--text)"],
      "link-button": ["none", "var(--pal-gold-400)"],
      "button-plaque": ["var(--plaque-face)", "var(--plaque-ink)"],
    };
    const HOSTS = ["app-shell tavern", "app-shell tavern deckbuilder", "app-shell", "board"];

    it("#3219 R9987001 each role, the plaque among them, draws the same background and color inside and outside .tavern", () => {
      const drawn: string[] = [];
      const expected: string[] = [];
      for (const [name, [background, color]] of Object.entries(SKINS)) {
        // What the role's tokens resolve to outside .tavern, since a computed style resolves each var().
        const probe = document.createElement("span");
        probe.style.setProperty("background", background);
        probe.style.setProperty("color", color);
        const skin = drawnIn("app-shell", probe);
        for (const tag of ["button", "a"] as const) {
          for (const classes of HOSTS) {
            const control = document.createElement(tag);
            control.className = name;
            if (tag === "a") control.setAttribute("href", "/");
            else control.setAttribute("type", "button");
            control.textContent = name;
            drawn.push(`${name} <${tag}> in "${classes}": ${drawnIn(classes, control)}`);
            expected.push(`${name} <${tag}> in "${classes}": ${skin}`);
          }
        }
      }
      expect(drawn).toEqual(expected);
      expect(new Set(expected.map((line) => line.split(": ")[1])).size, "each role its own skin").toBe(ROLES.length);
    });
  });

  it("#3219 no other sheet restates a role's skin, nor that of a one-off it replaced", () => {
    const found: string[] = [];
    for (const sheet of SHEETS) {
      if (sheet === "buttons.css") continue;
      for (const [subjects, body] of rules(sheet)) {
        for (const compound of subjects) {
          if (compound.includes("[aria-pressed")) continue;
          const named = role(compound);
          if (!named && !oneOff(compound)) continue;
          if (stated(body, SKIN) > 0 || (named && stated(body, INK) > 0)) found.push(`${sheet}: ${compound}`);
        }
      }
    }
    expect(found, "name the role (buttons.css) and keep only the layout").toEqual([]);
  });

  it("#3219 no stylesheet but buttons.css names --primary-face", () => {
    expect(SHEETS.filter((sheet) => code(sheet).includes("--primary-face"))).toEqual(["buttons.css"]);
  });

  it("#3219 every other button skin is a frozen exception, never a new one", () => {
    const counts: Record<string, number> = {};
    for (const sheet of SHEETS) {
      if (sheet === "buttons.css") continue;
      let own = 0;
      for (const [subjects, body] of rules(sheet)) if (subjects.some(buttonish)) own += stated(body, SKIN);
      if (own > 0) counts[sheet] = own;
    }
    expect(counts, "draw it with a role (buttons.css); a sheet that loses some lowers its number in UNROLED").toEqual(UNROLED);
  });
});

describe("#9524 the dungeon's art buttons", () => {
  const styles: HTMLStyleElement[] = [];
  beforeAll(() => {
    // The page's order, as below: the components' sheets first, then index.css's imports and itself.
    const sheets = ["dungeon/dungeon.css", "dungeon/map/run.css", "palette.css", "buttons.css", "index.css", "auth/tavern.css"];
    for (const sheet of sheets) {
      const style = document.createElement("style");
      style.textContent = readSheet(`src/${sheet}`).replace(/^@import [^;]+;$/gm, "");
      document.head.append(style);
      styles.push(style);
    }
  });
  afterAll(() => {
    for (const style of styles) style.remove();
  });

  /** `properties` of a button with `className` on a tavern screen. */
  function boxOf(className: string, properties: readonly string[]): string {
    const host = document.createElement("div");
    host.className = "app-shell tavern";
    const control = document.createElement("button");
    control.type = "button";
    control.className = className;
    host.append(control);
    document.body.append(host);
    const style = getComputedStyle(control);
    const box = properties.map((property) => style.getPropertyValue(property)).join(" / ");
    host.remove();
    return box;
  }

  /** What `value` resolves to, since a computed style resolves each var(). */
  function resolved(property: string, value: string): string {
    const probe = document.createElement("span");
    probe.style.setProperty(property, value);
    document.body.append(probe);
    const computed = getComputedStyle(probe).getPropertyValue(property);
    probe.remove();
    return computed;
  }

  it("#9524 the dungeon's art buttons keep their own padding in the tavern", () => {
    const own = {
      "dungeon-card": "0",
      "dungeon-run-card": "0",
      "dungeon-run-pack-pick": "var(--space-5) var(--space-6)",
      "dungeon-run-pack-tear": "var(--space-4) var(--space-7)",
    };
    for (const [className, padding] of Object.entries(own)) {
      expect(boxOf(className, ["padding"]), className).toBe(resolved("padding", padding));
    }
    // Every other button keeps the tavern's size.
    expect(boxOf("", ["padding", "min-height"])).toBe(`${resolved("padding", "8px 18px")} / 44px`);
  });

  it("#9524 the pack buttons keep the tavern's type", () => {
    const type = { "font-family": "var(--font-display)", "font-size": "var(--type-lg)", "font-weight": "var(--weight-bold)" };
    const expected = Object.entries(type)
      .map(([property, value]) => resolved(property, value))
      .join(" / ");
    for (const className of ["dungeon-run-pack-pick", "dungeon-run-pack-tear"]) {
      expect(boxOf(className, Object.keys(type)), className).toBe(expected);
    }
  });
});

describe("#8771 hover leaves a picked control alone", () => {
  // jsdom never matches :hover, but it does apply selector weight: each :hover becomes a class of
  // the same weight, so putting the class on a control draws it as the pointer resting on it would.
  const HOVERED = "is-hovered";
  const styles: HTMLStyleElement[] = [];
  beforeAll(() => {
    // The page's order: the components' sheets first, then index.css's imports and itself.
    const sheets = [
      "dungeon/dungeon.css",
      "tabs/tabs.css",
      "routes/stats.css",
      "game/craft/craft.css",
      "practice/sandbox.css",
      "palette.css",
      "buttons.css",
      "index.css",
      "auth/tavern.css",
    ];
    for (const sheet of sheets) {
      const style = document.createElement("style");
      style.textContent = readSheet(`src/${sheet}`)
        .replace(/^@import [^;]+;$/gm, "")
        .replaceAll(/:hover(?![\w-])/g, `.${HOVERED}`);
      document.head.append(style);
      styles.push(style);
    }
  });
  afterAll(() => {
    for (const style of styles) style.remove();
  });

  type Control = { name: string; className: string; attribute: string };
  const CONTROLS: Control[] = [
    ...["dungeon-relic", "dungeon-preset", "dungeon-card", "segmented__item", "stats-chip", "craft-block", "sandbox-panel__pick"].map(
      (className) => ({ name: className, className, attribute: "aria-pressed" }),
    ),
    // R9217000: alone and on a role.
    ...["button-toggle", "button-secondary button-toggle"].map((className) => ({ name: className, className, attribute: "aria-pressed" })),
    { name: "tabs__tab", className: "tabs__tab", attribute: "aria-selected" },
    // A bare button is what the generic rule alone draws.
    ...["aria-pressed", "aria-selected", "data-selected"].map((attribute) => ({
      name: `button[${attribute}]`,
      className: "",
      attribute,
    })),
  ];

  /** The border and background of a button, at rest or hovered. */
  function drawn(className: string, attribute: string | null, value: string, hovered: boolean): string {
    const host = document.createElement("div");
    host.className = "app-shell tavern stats-page";
    const control = document.createElement("button");
    control.type = "button";
    control.className = className;
    if (attribute !== null) control.setAttribute(attribute, value);
    if (hovered) control.classList.add(HOVERED);
    host.append(control);
    document.body.append(host);
    const style = getComputedStyle(control);
    // A tab has only a bottom border.
    const skin = `${style.getPropertyValue("border-bottom-color")} / ${style.getPropertyValue("background")}`;
    host.remove();
    return skin;
  }

  it("#8771 a pressed or selected control draws the same border and background hovered as at rest", () => {
    const hovered = CONTROLS.map((c) => `${c.name}: ${drawn(c.className, c.attribute, "true", true)}`);
    const rest = CONTROLS.map((c) => `${c.name}: ${drawn(c.className, c.attribute, "true", false)}`);
    expect(hovered).toEqual(rest);
  });

  it("#8771 a control that is not selected keeps its hover look", () => {
    // What the hover's tokens resolve to, since a computed style resolves each var().
    const probe = document.createElement("span");
    probe.style.setProperty("border-bottom-color", "var(--text-dim)");
    probe.style.setProperty("background", "color-mix(in srgb, var(--bg-raised) 70%, var(--line-bright))");
    document.body.append(probe);
    const expected = `${getComputedStyle(probe).getPropertyValue("border-bottom-color")} / ${getComputedStyle(probe).getPropertyValue("background")}`;
    probe.remove();
    for (const c of [...CONTROLS, { name: "button", className: "", attribute: null }]) {
      const hovered = drawn(c.className, c.attribute, "false", true);
      expect(hovered, c.name).not.toBe(drawn(c.className, c.attribute, "false", false));
      expect(hovered, c.name).toBe(expected);
    }
  });

  type Toggle = { tag?: string; host?: string; className: string; pressed: "true" | "false"; hovered?: boolean };

  /** The border, background and ink of a control with `aria-pressed`, inside `host`. */
  function skinOf({ host = "app-shell tavern", className, pressed, hovered = false }: Toggle): string {
    const wrapper = document.createElement("div");
    wrapper.className = host;
    const control = document.createElement("button");
    control.type = "button";
    control.className = className;
    control.setAttribute("aria-pressed", pressed);
    if (hovered) control.classList.add(HOVERED);
    wrapper.append(control);
    document.body.append(wrapper);
    const style = getComputedStyle(control);
    const skin = ["border-bottom-color", "background", "color"].map((property) => style.getPropertyValue(property)).join(" / ");
    wrapper.remove();
    return skin;
  }

  const TOGGLES = ["button-toggle", "button-secondary button-toggle"];

  it("R9217000 a button-toggle that is on draws the Segmented's chosen border, background and ink", () => {
    const chosen = skinOf({ className: "segmented__item", pressed: "true" });
    for (const className of TOGGLES) {
      expect(skinOf({ className, pressed: "true" }), className).toBe(chosen);
      const off = skinOf({ className, pressed: "false" }).split(" / ");
      const [border, background] = chosen.split(" / ");
      expect(off[0], `${className}: border when off`).not.toBe(border);
      expect(off[1], `${className}: background when off`).not.toBe(background);
    }
  });

  it("R9217000 on the board a button-toggle takes the board's own selected color", () => {
    const board = document.createElement("style");
    board.textContent = readSheet("src/game/board.css").replace(/^@import [^;]+;$/gm, "");
    document.head.prepend(board);
    try {
      const chosen = skinOf({ host: "board", className: "segmented__item", pressed: "true" });
      expect(chosen, "the board's --selected is not the menus'").not.toBe(skinOf({ className: "segmented__item", pressed: "true" }));
      for (const className of TOGGLES) expect(skinOf({ host: "board", className, pressed: "true" }), className).toBe(chosen);
    } finally {
      board.remove();
    }
  });

  it("R9217000 the lobby's Ready button keeps the secondary look, hovered or not", () => {
    for (const hovered of [false, true]) {
      const off = skinOf({ className: "button-secondary", pressed: "false", hovered });
      expect(skinOf({ className: "button-secondary", pressed: "true", hovered }), `hovered: ${String(hovered)}`).toBe(off);
    }
  });
});
