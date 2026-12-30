// Polish 1 (https://github.com/Jlore-Studios/JackiOh/blob/41a9e93012f74da140de19a0da2d1a7af53e49d4/docs/polish/1-animations.md, S10): the stylesheets, B40's text half (the browser half is
// e2e/cypress/component/fx-layer.cy.tsx). Vitest stubs CSS imports, so both files are read as text with
// `node:fs` and parsed into rules, and the tests ask questions of those rather than of raw substrings, so
// formatting, ordering and grouping are the stylesheet author's choice.

import { describe, expect, it } from "vitest";
import { keyframeBodies, parseDecls, parseSheet, rulePairs, type Rule, type Sheet } from "../test/cssSheet.ts";
import { readSheet } from "../test/setup.ts";
import { ANIMATIONS } from "../game/animations.ts";
import { FX_LUNGE_CONTACT_AT, FX_LUNGE_STRIKE_AT } from "./constants.ts";
import { FX_FIGURES } from "./figures.ts";
import { TAKEOVER_ART_PARTS } from "./takeoverArt.ts";

/* Reading and parsing: src/test/cssSheet.ts */

/**
 * Whitespace collapsed to one space (#4009: `/\s+/g` on its own is linear; the helpers below cover
 * the adjacent-quantifier shapes around operators and brackets).
 */
function collapseSpaces(value: string): string {
  let out = "";
  let i = 0;
  while (i < value.length) {
    const char = value.charAt(i);
    if (/\s/.test(char)) {
      out += " ";
      while (i < value.length && /\s/.test(value.charAt(i))) i++;
    } else {
      out += char;
      i++;
    }
  }
  return out;
}

/**
 * Whitespace touching any of `chars` dropped, as the `\s*([>,+~=])\s*` to `"$1"` rewrite does
 * (#4009: the class plus whitespace rescans from every position).
 */
function tightenAround(value: string, chars: string): string {
  let out = "";
  let i = 0;
  while (i < value.length) {
    const char = value.charAt(i);
    if (/\s/.test(char)) {
      let end = i;
      while (end < value.length && /\s/.test(value.charAt(end))) end++;
      const left = i > 0 && chars.includes(value.charAt(i - 1));
      const right = end < value.length && chars.includes(value.charAt(end));
      if (!left && !right) out += value.slice(i, end);
      i = end;
    } else {
      out += char;
      i++;
    }
  }
  return out;
}

/**
 * Whitespace directly before any of `chars` dropped, as `/\s+\)/g` with `")"` does (#4009: the
 * class plus bracket rescans from every position).
 */
function dropWsBefore(value: string, chars: string): string {
  let out = "";
  let i = 0;
  while (i < value.length) {
    const char = value.charAt(i);
    if (/\s/.test(char)) {
      let end = i;
      while (end < value.length && /\s/.test(value.charAt(end))) end++;
      if (end >= value.length || !chars.includes(value.charAt(end))) out += value.slice(i, end);
      i = end;
    } else {
      out += char;
      i++;
    }
  }
  return out;
}

/** Selector text with quotes dropped and the whitespace that carries no meaning removed. */
function normSelector(selector: string): string {
  return dropWsBefore(
    dropWsBefore(
      tightenAround(collapseSpaces(selector.replace(/['"]/g, "")), ">,+~=").replace(/\(\s+/g, "(").replace(/\[\s+/g, "["),
      ")",
    ),
    "]",
  ).trim();
}

function normValue(value: string): string {
  return dropWsBefore(tightenAround(collapseSpaces(value), ",").replace(/\(\s+/g, "("), ")").trim().toLowerCase();
}

/**
 * Whether `selector` is `.fx-dom`, alone or parenting everything (`*`), as `/^\.fx-dom\s*>?\s*\*$/`
 * reads it (#4009: the whitespace runs trade characters super-linearly).
 */
function isFxDomChild(selector: string): boolean {
  const head = ".fx-dom";
  if (!selector.startsWith(head)) return false;
  let i = head.length;
  while (i < selector.length && /\s/.test(selector.charAt(i))) i++;
  if (selector.charAt(i) === ">") i++;
  while (i < selector.length && /\s/.test(selector.charAt(i))) i++;
  return selector.charAt(i) === "*" && i + 1 === selector.length;
}

/**
 * Whether `selector` opens with `.fx-dom` parenting everything: the head, whitespace, an optional
 * `>` and whitespace, then `*` (#4009: the whitespace runs trade characters super-linearly).
 */
function startsFxDom(selector: string): boolean {
  const head = ".fx-dom";
  if (!selector.startsWith(head)) return false;
  let i = head.length;
  while (i < selector.length && /\s/.test(selector.charAt(i))) i++;
  if (selector.charAt(i) === ">") i++;
  while (i < selector.length && /\s/.test(selector.charAt(i))) i++;
  return selector.charAt(i) === "*";
}

const REDUCED = /prefers-reduced-motion\s*:\s*reduce/;

function isReduced(rule: Rule): boolean {
  return rule.media !== null && REDUCED.test(rule.media);
}

/** Rules outside the reduced-motion block that list `selector` (compared normalized). */
function rulesListing(sheet: Sheet, selector: string): Rule[] {
  const wanted = normSelector(selector);
  return sheet.rules.filter((rule) => !isReduced(rule) && rule.selectors.some((s) => normSelector(s) === wanted));
}

/** The declarations those rules give `selector`, later rules winning. */
function declsFor(sheet: Sheet, selector: string): Map<string, string> {
  const merged = new Map<string, string>();
  for (const rule of rulesListing(sheet, selector)) for (const [k, v] of rule.decls) merged.set(k, v);
  return merged;
}

const isZero = (value: string | undefined): boolean => value !== undefined && /^0(px)?( 0(px)?){0,3}$/.test(normValue(value));

/* The two sheets, and what animations.css carried before this task */

const fx = parseSheet(readSheet("src/fx/fx.css"));
const anim = parseSheet(readSheet("src/game/animations.css"));
const surfaces = parseSheet(readSheet("src/surfaces.css"));
const tile = parseSheet(readSheet("src/fx/aura/tile.css"));

/** A `z-index` as its number: a layer token (`var(--z-…)`, #2109) reads through surfaces.css. */
function layerOf(value: string | undefined): string | undefined {
  const token = /^var\((--z-[\w-]+)\)$/.exec(value ?? "")?.[1];
  return token === undefined ? value : declsFor(surfaces, ":root").get(token);
}

/** Every `@keyframes` animations.css defined before this task (BUILD M5-T4's Animation column). */
const EXISTING_KEYFRAMES = [
  "jk-card-played", "jk-summon-scale", "jk-lunge", "jk-snap-back", "jk-damage-shake", "jk-number-pop",
  "jk-heal-pop", "jk-loss-pop", "jk-shield-shatter", "jk-dissolve", "jk-pile-pulse", "jk-card-resolved",
  "jk-exile-fade", "jk-bounce-to-hand", "jk-burn-away", "jk-discard-drop", "jk-draw-slide", "jk-hand-edge",
  "jk-shuffle-in", "jk-stat-tick", "jk-icon-pop", "jk-badge-tick", "jk-gem-tick", "jk-badge-fade",
  "jk-radiant-pulse", "jk-spin-face", "jk-fuse-merge", "jk-rotate-def", "jk-cross-center", "jk-lane-slide",
  "jk-swap-cross", "jk-chain-close", "jk-trap-flip", "jk-trap-flip-hold", "jk-crystal-fill", "jk-banner",
  "jk-grey-out", "jk-fade-in", "jk-fade-out", "jk-toast-in", "jk-toast-resolve", "jk-result-overlay",
];

/** The `<n>ms` in every `animation-duration: calc(<n>ms * var(--anim-scale))` before this task. */
const EXISTING_DURATION_LITERALS = [
  400, 250, 350, 350, 350, 300, 300, 300, 300, 250, 350, 150, 150, 350, 350, 400, 300, 250, 250, 300, 250,
  200, 200, 200, 200, 400, 400, 500, 250, 450, 500, 500, 250, 700, 150, 600, 150, 150, 150, 150, 300, 220,
];

const DOM_KINDS = {
  splat: "fx-splat-pop",
  causeTag: "fx-cause-tag-in",
  rays: "fx-rays-spin",
  sheen: "fx-sheen-sweep",
  ghost: "fx-ghost-fly",
  arrows: "fx-arrows-rise",
  banner: "fx-banner-in",
  result: "fx-result-in",
  fracture: "fx-fracture-crack",
  walls: "fx-walls-close",
  brand: "fx-brand-slam",
  shield: "fx-shield-flash",
  callout: "fx-callout-pop",
  chaos: "fx-chaos-in",
  roll: "fx-roll-in",
  fog: "fx-fog-roll",
  zone: "fx-zone-wave",
  takeover: "fx-takeover-in",
  setPiece: "fx-set-piece-in",
  launch: "fx-launch-in",
  module: "fx-module-in",
  weld: "fx-weld-in",
  cinematic: "fx-cinematic-in",
  doctrine: "fx-doctrine-in",
  wreck: "fx-wreck-in",
  scorch: "fx-scorch-in",
  rift: "fx-rift-in",
  anomalyTitle: "fx-anomaly-title-in",
  radar: "fx-radar-in",
  ship: "fx-ship-in",
  figure: "fx-figure-in",
  link: "fx-link-in",
  spellExit: "fx-spell-exit-rise",
} as const;

const POP_GATE = normSelector('.game[data-fx-layer][data-fx-layer="on"]');
const COCOON = '.game[data-fx-layer][data-fx-layer="on"] [data-testid^="card-"]:has([data-keyword="Divine Shield"])::after';

/** The property: value pairs a keyframes body animates, every stop together. */
function animatedDecls(body: string): { name: string; value: string }[] {
  const out: { name: string; value: string }[] = [];
  const stop = /\{([^{}]*)\}/g;
  for (let match = stop.exec(body); match !== null; match = stop.exec(body)) {
    for (const [name, value] of parseDecls(match[1]!)) out.push({ name, value: normValue(value) });
  }
  return out;
}

/**
 * What Chrome's compositor can animate off the main thread: transforms, opacity, and a filter that
 * moves no pixels (drop-shadow and blur do: compositeFailed 4096; box-shadow, mask-position,
 * background-position and letter-spacing are main-thread, 8192). `animation-timing-function` is a per-stop easing.
 */
function compositorOnly(decl: { name: string; value: string }): boolean {
  if (["transform", "translate", "scale", "rotate", "opacity", "animation-timing-function"].includes(decl.name)) return true;
  if (decl.name === "filter") return !/drop-shadow|blur|url\(/.test(decl.value);
  return false;
}

/** Every `animation-duration` value outside the reduced-motion block, and every `animation` shorthand. */
function durationValues(sheet: Sheet): string[] {
  return sheet.rules
    .filter((rule) => !isReduced(rule))
    .flatMap((rule) => ["animation-duration", "animation"].flatMap((name) => {
      const value = rule.decls.get(name);
      return value === undefined ? [] : [normValue(value)];
    }));
}

/* fx.css */

describe("B40 — fx.css", () => {
  it("B40 .fx-layer is fixed over the whole viewport at z-index 38, clips its overflow and takes no pointer event", () => {
    const layer = declsFor(fx, ".fx-layer");
    expect(layer.get("position")).toBe("fixed");
    const inset = isZero(layer.get("inset")) || ["top", "right", "bottom", "left"].every((side) => isZero(layer.get(side)));
    expect(inset, ".fx-layer is at inset: 0").toBe(true);
    expect(layer.get("z-index")).toBe("38");
    expect(normValue(layer.get("pointer-events") ?? "")).toBe("none");
    expect(normValue(layer.get("overflow") ?? "")).toBe("hidden");
  });

  it("B40 every descendant of .fx-layer takes no pointer event either", () => {
    const all = declsFor(fx, ".fx-layer *");
    expect(normValue(all.get("pointer-events") ?? "")).toBe("none");
  });

  it("B40 no rule in fx.css hands pointer events back to anything inside the layer", () => {
    const offenders = fx.rules.filter(
      (rule) =>
        rule.selectors.some((selector) => selector.includes("fx-")) &&
        rule.decls.has("pointer-events") &&
        !normValue(rule.decls.get("pointer-events") ?? "").startsWith("none"),
    );
    expect(offenders.map((rule) => rule.selectors.join(", "))).toEqual([]);
  });

  it("B40 .fx-canvas fills the layer", () => {
    const canvasRules = fx.rules.filter(
      (rule) => !isReduced(rule) && rule.selectors.some((s) => /\.fx-canvas\b/.test(s)),
    );
    expect(canvasRules.length).toBeGreaterThan(0);
    const decls = new Map<string, string>();
    for (const rule of canvasRules) for (const [k, v] of rule.decls) decls.set(k, normValue(v));
    const sized = decls.get("width") === "100%" && decls.get("height") === "100%";
    const pinned = ["absolute", "fixed"].includes(decls.get("position") ?? "") && isZero(decls.get("inset"));
    expect(sized || pinned, ".fx-canvas is 100% x 100% or pinned at inset: 0").toBe(true);
  });

  it("B40 the children of .fx-dom are absolutely positioned", () => {
    const childRule = fx.rules.some(
      (rule) =>
        !isReduced(rule) &&
        rule.selectors.some((s) => isFxDomChild(normSelector(s))) &&
        normValue(rule.decls.get("position") ?? "") === "absolute",
    );
    const everyKind = Object.keys(DOM_KINDS).every((kind) =>
      fx.rules.some(
        (rule) =>
          !isReduced(rule) &&
          rule.selectors.some((s) => normSelector(s).includes(`.fx-${kind}`)) &&
          normValue(rule.decls.get("position") ?? "") === "absolute",
      ),
    );
    expect(childRule || everyKind, "`.fx-dom > *`, or every .fx-<kind>, is position: absolute").toBe(true);
  });

  it("B40 every DOM kind has its own keyframes, run for var(--fx-ms)", () => {
    for (const [kind, keyframes] of Object.entries(DOM_KINDS)) {
      expect(fx.keyframes, `@keyframes ${keyframes}`).toContain(keyframes);
      const rules = fx.rules.filter(
        (rule) =>
          !isReduced(rule) &&
          rule.selectors.some((s) => {
            const n = normSelector(s);
            return n.includes(`.fx-${kind}`) || n.includes(`[data-fx=${kind}]`) || startsFxDom(n);
          }),
      );
      const values = rules.flatMap((rule) =>
        ["animation", "animation-name", "animation-duration"].flatMap((name) => {
          const value = rule.decls.get(name);
          return value === undefined ? [] : [{ name, value: normValue(value) }];
        }),
      );
      expect(
        values.some((v) => (v.name === "animation" || v.name === "animation-name") && v.value.includes(keyframes)),
        `.fx-${kind} runs ${keyframes}`,
      ).toBe(true);
      expect(
        values.some((v) => (v.name === "animation" || v.name === "animation-duration") && v.value.includes("var(--fx-ms")),
        `.fx-${kind} runs for var(--fx-ms)`,
      ).toBe(true);
    }
  });

  it("R3400001 every figure and art part has a rule", () => {
    // Each figure is drawn by its own ::before (and maybe ::after), animated by keyframes fx.css defines.
    for (const figure of FX_FIGURES) {
      const before = declsFor(fx, `.fx-figure[data-figure="${figure}"]::before`);
      expect(before.size, `${figure}'s ::before`).toBeGreaterThan(0);
      for (const [, value] of before) expect(value, figure).not.toMatch(/url\(/);
    }
    // R3400000: each takeover look's art parts, at rest under `.takeover-art-<part>` and the motion only under `.fx-takeover`.
    const parts = Object.values(TAKEOVER_ART_PARTS).flat();
    expect(parts.length).toBeGreaterThan(0);
    for (const part of parts) expect(declsFor(fx, `.takeover-art-${part}`).size, part).toBeGreaterThan(0);
    const still = fx.rules.filter((rule) => !isReduced(rule) && rule.selectors.some((s) => /^\.takeover-art-[\w-]+$/.test(normSelector(s))));
    for (const rule of still) expect(rule.decls.has("animation"), rule.selectors.join(", ")).toBe(false);
    for (const look of Object.keys(TAKEOVER_ART_PARTS)) {
      expect(declsFor(fx, `.fx-takeover[data-look="${look}"] .fx-takeover-sweep`).get("display"), look).toBe("none");
    }
    // Under the mirror and the second card's size the figure scales, flipped for the other seat.
    expect(declsFor(fx, '.fx-figure[data-side="opponent"]').get("scale")).toBe("1 -1");
    expect(declsFor(fx, '.fx-figure[data-size="small"]').get("scale")).toBe("0.6");
  });

  it("B40 the splat is a clip-path starburst and the rays a repeating conic gradient", () => {
    expect(fx.text).toMatch(/clip-path\s*:/);
    expect(fx.text).toMatch(/repeating-conic-gradient\(/);
  });

  it("Issue #2790 an absorb splat paints grey steel, not a damage, heal or loss color", () => {
    const absorb = declsFor(fx, '.fx-splat[data-tone="absorb"]');
    const color = normValue(absorb.get("--fx-splat-color") ?? "");
    expect(color).not.toBe("");
    expect(color).not.toContain("var(--fx-damage)");
    expect(color).not.toContain("var(--fx-heal)");
    expect(color).not.toContain("var(--fx-loss)");
    expect(color).toBe("var(--fx-steel)");
  });

  it("B40 the Divine Shield cocoon hangs off the card root's ::after with a radial gradient and a slow pulse", () => {
    const rules = rulesListing(fx, COCOON);
    expect(rules.length, COCOON).toBeGreaterThan(0);
    const values = rules.flatMap((rule) => [...rule.decls.values()].map(normValue));
    expect(values.some((v) => v.includes("radial-gradient("))).toBe(true);
    expect(values.some((v) => v.includes("fx-shield-pulse"))).toBe(true);
    expect(fx.keyframes).toContain("fx-shield-pulse");
  });

  it("B40 the classic number pops are hidden, not removed, while the layer is on", () => {
    for (const pop of [".damage-pop", ".heal-pop", ".loss-pop"]) {
      const rules = fx.rules.filter(
        (rule) =>
          !isReduced(rule) &&
          rule.selectors.some((s) => {
            const n = normSelector(s);
            return n.startsWith(POP_GATE) && n.includes(pop);
          }),
      );
      expect(rules.length, `${POP_GATE} … ${pop}`).toBeGreaterThan(0);
      const decls = new Map<string, string>();
      for (const rule of rules) for (const [k, v] of rule.decls) decls.set(k, normValue(v));
      expect(decls.get("visibility"), `${pop} is visibility: hidden`).toBe("hidden");
      // Removing it would take its text out of the layout tree and out of BUILD's `.damage-pop`
      // assertions; only `visibility` may hide it.
      expect(decls.has("display"), `${pop} keeps its display`).toBe(false);
    }
  });

  it("B40 the pop-hiding rule is gated on the layer being on, so an off layer hides nothing", () => {
    const hidingPops = fx.rules.filter(
      (rule) =>
        !isReduced(rule) &&
        normValue(rule.decls.get("visibility") ?? "") === "hidden" &&
        rule.selectors.some((s) => /\.(damage|heal|loss)-pop\b/.test(s)),
    );
    expect(hidingPops.length).toBeGreaterThan(0);
    for (const rule of hidingPops) {
      for (const selector of rule.selectors.filter((s) => /\.(damage|heal|loss)-pop\b/.test(s))) {
        expect(normSelector(selector).startsWith(POP_GATE), selector).toBe(true);
      }
    }
  });

  it("R200 the cocoon, its pop and its shell are drawn only while the layer is on: nothing under the reduce setting or intensity off", () => {
    // The reduce setting and intensity "off" only set the layer's root to data-fx="off": a cocoon gated
    // on the media query alone pulsed forever on every Divine Shield card.
    const cocoonRules = fx.rules.filter(
      (rule) => !isReduced(rule) && rule.selectors.some((s) => s.includes('data-keyword="Divine Shield"')),
    );
    expect(cocoonRules.length).toBeGreaterThanOrEqual(3);
    for (const rule of cocoonRules) {
      for (const selector of rule.selectors) expect(normSelector(selector).startsWith(POP_GATE), selector).toBe(true);
    }
    const pop = declsFor(fx, '.game[data-fx-layer][data-fx-layer="on"] [data-testid^="card-"][data-animating="divineShieldLost"]:has([data-keyword="Divine Shield"])::after');
    expect(pop.get("animation")).toContain("fx-shield-pop");
  });

  it("B40 the cocoon reads at a glance: a bright rim inside the card and a shell outside it that leaves a focus ring alone", () => {
    const shell = declsFor(fx, '.game[data-fx-layer][data-fx-layer="on"] [data-testid^="card-"]:has([data-keyword="Divine Shield"]):not(:focus-visible)');
    expect(shell.get("outline")).toMatch(/^2px solid/);
    expect(normValue(shell.get("outline-offset") ?? "")).toBe("2px");
    const bubble = declsFor(fx, COCOON);
    expect(bubble.get("box-shadow")).toMatch(/inset 0 0 0 2px/);
  });

  it("B40 while a layer banner is up, the classic turn status steps aside (hidden, still in the DOM)", () => {
    const rule = declsFor(fx, '.game[data-fx-layer][data-fx-banner] > .turn-banner');
    expect(rule.get("visibility")).toBe("hidden");
    expect(rule.has("display")).toBe(false);
  });

  it("B46 a stand-in's copy is still, except for what the board plays on the card it carries", () => {
    expect(declsFor(fx, ".fx-hold > .fx-hold-card:not([data-animating])").get("animation")).toBe("none");
    expect(declsFor(fx, ".fx-hold > .fx-hold-card").has("animation")).toBe(false);
  });

  const holdFrames = (name: string): Map<string, Map<string, string>> => {
    const out = new Map<string, Map<string, string>>();
    for (const [sel, body] of rulePairs(keyframeBodies(fx).get(name) ?? "")) out.set(sel.trim(), parseDecls(body));
    return out;
  };

  it("R10183000 the flight never fills backwards over the charge, and the stats stay", () => {
    // The flight is delayed by the charge without a backwards fill, or its first frame would hide it.
    // (One rule carries all three layers, so an uncharged hold draws exactly as it did.)
    const flying = normValue(declsFor(fx, ".fx-dom > .fx-hold").get("animation") ?? "");
    const flyAt = flying.indexOf("fx-hold-fly");
    expect(flyAt).toBeGreaterThanOrEqual(0);
    const nextAt = flying.indexOf("fx-hold-", flyAt + 1);
    const flyPart = flying.slice(flyAt, nextAt < 0 ? undefined : nextAt);
    expect(flyPart).toContain("--fx-charge-ms");
    expect(flyPart).toContain("forwards");
    expect(flyPart).not.toContain("both");
    // The charged copy keeps its picture and its Attack and Health and nothing else (dom.ts marks it).
    expect(declsFor(fx, ".fx-hold > .fx-hold-picture").get("visibility")).toBe("hidden");
    const shown = fx.rules.filter(
      (rule) => rule.decls.get("visibility") === "visible" && rule.selectors.some((sel) => sel.includes(".fx-hold-picture")),
    );
    expect(shown).toHaveLength(1);
    const kept = shown[0]?.selectors.join(",") ?? "";
    expect(kept).toContain(".cf-art-frame");
    expect(kept).toContain(".cf-stats");
    for (const gone of [".card-name", ".cost-gem", ".card-type", ".card-text", ".cf-scale"]) expect(kept).not.toContain(gone);
  });

  it("R10183000 the whole card over the picture, frame and words, fades out over the charge", () => {
    const frame = declsFor(fx, ".fx-dom > .fx-hold[data-charge] > .fx-hold-frame");
    expect(frame.get("position")).toBe("absolute");
    expect(normValue(frame.get("animation") ?? "")).toContain("fx-hold-frame-fade var(--fx-charge-ms)");
    expect(normValue(frame.get("animation") ?? "")).toContain("both");
    const fade = holdFrames("fx-hold-frame-fade");
    expect(fade.get("0%")?.get("opacity")).toBe("1");
    expect(fade.get("100%")?.get("opacity")).toBe("0");
  });

  it("R10183000 the charge swells and lights the card from its resting look to the flight's first frame", () => {
    const charge = holdFrames("fx-hold-charge");
    const fly = holdFrames("fx-hold-fly");
    // It starts as the card rests in the hand: its own size and light.
    expect(normValue(charge.get("0%")?.get("transform") ?? "")).toContain("scale(var(--fx-s))");
    expect(normValue(charge.get("0%")?.get("filter") ?? "")).toBe("brightness(1)");
    // It ends bigger and brighter, by the factors a charged stand-in declares.
    expect(normValue(charge.get("100%")?.get("transform") ?? "")).toContain(normValue("scale(calc(var(--fx-s) * var(--fx-swell, 1)))"));
    expect(normValue(charge.get("100%")?.get("filter") ?? "")).toBe(normValue("brightness(var(--fx-lit, 1.05))"));
    const charged = declsFor(fx, ".fx-dom > .fx-hold[data-charge]");
    expect(Number(charged.get("--fx-swell"))).toBeGreaterThan(1);
    expect(Number(charged.get("--fx-lit"))).toBeGreaterThan(1);
    // Nothing in between shrinks or dims it, and the flight takes over unseen.
    expect([...charge.keys()]).toEqual(["0%", "100%"]);
    for (const prop of ["transform", "rotate", "opacity", "filter"]) {
      expect(normValue(charge.get("100%")?.get(prop) ?? ""), `charge 100% ${prop}`).toBe(normValue(fly.get("0%")?.get(prop) ?? ""));
    }
  });

  it("R502 the lasting crystal mark is drawn whether or not the layer is on, and holds still under the media query and the setting", () => {
    const mark = '.mana-crystal[data-fx-hindered]';
    // Not gated on `.fx-layer[data-fx="on"]`: it is information, drawn in every mode.
    expect(fx.rules.some((rule) => !isReduced(rule) && rule.selectors.some((s) => normSelector(s) === normSelector(`${mark}::before`)))).toBe(true);
    expect(fx.rules.some((rule) => rule.selectors.some((s) => s.includes("data-fx-hindered") && s.includes('data-fx="on"')))).toBe(false);
    const stops = (rule: Rule): boolean => normValue(rule.decls.get("animation") ?? "").startsWith("none");
    expect(fx.rules.some((rule) => isReduced(rule) && stops(rule) && rule.selectors.some((s) => normSelector(s) === normSelector(`${mark}::after`)))).toBe(true);
    expect(declsFor(fx, `:root[data-reduce-motion="true"] ${mark}::after`).get("animation")).toBe("none");
  });

  it("B40 a reduced-motion block stops every fx animation and the cocoon's pulse", () => {
    const reduced = fx.rules.filter(isReduced);
    expect(reduced.length).toBeGreaterThan(0);
    const stops = (rule: Rule): boolean => {
      const animation = normValue(rule.decls.get("animation") ?? "");
      const name = normValue(rule.decls.get("animation-name") ?? "");
      return animation.startsWith("none") || name.startsWith("none");
    };
    // A universal selector (`*`, `*::after`) covers both, so it counts for both.
    const universal = (s: string): boolean => /^\*(::?(before|after))?$/.test(normSelector(s));
    expect(
      reduced.some((rule) => stops(rule) && rule.selectors.some((s) => s.includes("fx-") || universal(s))),
      "animation: none on the .fx-* elements",
    ).toBe(true);
    expect(
      reduced.some((rule) => stops(rule) && rule.selectors.some((s) => s.includes("Divine Shield") || universal(s))),
      "animation: none on the cocoon",
    ).toBe(true);
  });
});

/* animations.css */

describe("B40 — animations.css follows the squeeze and loses nothing", () => {
  it("B40 every existing @keyframes name survives", () => {
    const missing = EXISTING_KEYFRAMES.filter((name) => !anim.keyframes.has(name));
    expect(missing).toEqual([]);
  });

  it("B40 every table duration multiplies by var(--anim-squeeze, 1) as well as var(--anim-scale)", () => {
    const scaled = durationValues(anim).filter((value) => value.includes("var(--anim-scale)"));
    expect(scaled.length).toBeGreaterThanOrEqual(EXISTING_DURATION_LITERALS.length);
    for (const value of scaled) expect(value).toContain("var(--anim-squeeze,1)");
  });

  it("B40 the squeeze is never read without its fallback of 1, so an entry with no squeeze set keeps its full duration", () => {
    // `var(--anim-squeeze)` with no fallback is invalid wherever it is unset, which zeroes the whole
    // calc(): every motion outside a runner entry would vanish.
    expect(anim.text).not.toMatch(/var\(\s*--anim-squeeze\s*\)/);
    const withSqueeze = durationValues(anim).filter((value) => value.includes("--anim-squeeze"));
    expect(withSqueeze.length).toBeGreaterThan(0);
    for (const value of withSqueeze) expect(value).toContain("var(--anim-squeeze,1)");
  });

  it("B40 every existing duration literal is still there", () => {
    const counts = new Map<number, number>();
    for (const value of durationValues(anim)) {
      for (const match of value.matchAll(/calc\((\d+)ms/g)) {
        const n = Number(match[1]);
        counts.set(n, (counts.get(n) ?? 0) + 1);
      }
    }
    const expected = new Map<number, number>();
    for (const n of EXISTING_DURATION_LITERALS) expected.set(n, (expected.get(n) ?? 0) + 1);
    for (const [n, count] of expected) {
      expect(counts.get(n) ?? 0, `calc(${n}ms …) occurrences`).toBeGreaterThanOrEqual(count);
    }
  });

  it("R8519001 a cause's line passes over a wipe's name plates, never under one", () => {
    const plate = Number(layerOf(declsFor(fx, ".fx-causeTag").get("z-index")));
    const line = Number(layerOf(declsFor(fx, ".fx-causeTag ~ .fx-link").get("z-index")));
    expect(plate).toBeGreaterThan(0);
    expect(line).toBeGreaterThanOrEqual(plate);
  });

  it("B50 the result overlay is a panel fixed on screen, and a finished game shows no turn", () => {
    // Else the result sequence leaves an unstyled line below the fold, under a status saying "Your turn".
    const overlay = declsFor(anim, '[data-testid="result-overlay"]');
    expect(overlay.get("position")).toBe("fixed");
    expect(layerOf(overlay.get("z-index"))).toBe("39");
    expect(normValue(overlay.get("max-width") ?? "")).toBe("calc(100vw - 32px)");
    expect(overlay.get("animation-name")).toBe("jk-result-overlay");
    const banner = declsFor(anim, '.game[data-game-over] > [data-testid="turn-banner"]');
    expect(banner.get("visibility")).toBe("hidden");
  });

  it("B40 the reduced-motion block still zeroes every duration", () => {
    const reduced = anim.rules.filter(isReduced);
    expect(reduced.length).toBeGreaterThan(0);
    expect(
      reduced.some((rule) => /^0(s|ms)?\b/.test(normValue(rule.decls.get("animation-duration") ?? "x"))),
    ).toBe(true);
  });
});

/* B45: the summon silhouette and the burn-away (visual pass 1) */

describe("B45 — a summon lands a silhouette, a dying card burns away", () => {
  it("B45 a zone being summoned into glows without scaling the zone box itself", () => {
    const zone = declsFor(anim, '.zone[data-animating="summoned"]');
    expect(zone.get("animation-name")).toBe("none");
    // The glow is drawn once on the ::before and faded in and out by opacity.
    const glow = declsFor(anim, '.zone[data-animating="summoned"]::before');
    expect(glow.get("animation-name")).toBe("jk-zone-landing");
    expect(glow.get("box-shadow")).toBeDefined();
    const landing = keyframeBodies(anim).get("jk-zone-landing") ?? "";
    expect(new Set(animatedDecls(landing).map((d) => d.name))).toEqual(new Set(["opacity"]));
  });

  it("B46 with the layer on, the silhouette steps aside for the stand-in, so the card is never in two places", () => {
    const hidden = declsFor(anim, '.game[data-fx-layer][data-fx-layer="on"] .zone[data-animating="summoned"]::after');
    expect(hidden.get("content")).toBe("none");
  });

  it("B45 a card-sized silhouette drops into that zone on jk-summon-scale, under the squeeze", () => {
    const after = declsFor(anim, '.zone[data-animating="summoned"]::after');
    expect(after.get("content")).toBe('""');
    expect(after.get("animation-name")).toBe("jk-summon-scale");
    expect(normValue(after.get("animation-duration") ?? "")).toContain("var(--anim-squeeze,1)");
    expect(after.get("pointer-events")).toBe("none");
  });

  it("B45 played from a hand, the silhouette waits for the card to leave it", () => {
    const delayed = declsFor(anim, '.game[data-card-played] .zone[data-animating="summoned"]::after');
    expect(normValue(delayed.get("animation-delay") ?? "")).toContain("var(--anim-squeeze,1)");
  });

  it("B45 a destroyed card burns from the bottom up: a charred front climbs it by transform, under the squeeze", () => {
    const front = declsFor(anim, '[data-testid^="card-"][data-animating="destroyed"]::before');
    expect(front.get("content")).toBe('""');
    expect(front.get("background")).toMatch(/linear-gradient\(\s*to top/);
    expect(front.get("animation-name")).toBe("jk-burn-climb");
    expect(normValue(front.get("animation-duration") ?? "")).toContain("var(--anim-squeeze,1)");
    expect(front.get("pointer-events")).toBe("none");
    const climb = animatedDecls(keyframeBodies(anim).get("jk-burn-climb") ?? "");
    expect(climb.length).toBeGreaterThan(0);
    expect(climb.every((d) => d.name === "transform")).toBe(true);
    // mask-position is not compositable.
    expect(anim.text).not.toMatch(/mask-position/);
  });
});

describe("Every motion runs on the compositor (review: lunge, splat, dissolve, hold, sheen, zone glow and result word did not)", () => {
  /** BUILD's own jk-chain-close: its motion is the inset ring closing on a locked zone. */
  const MAIN_THREAD_ALLOWED = new Set(["jk-chain-close"]);

  for (const [label, sheet] of [
    ["fx.css", fx],
    ["animations.css", anim],
  ] as const) {
    it(`B55 ${label}: every @keyframes animates only transform, opacity and pixel-preserving filters`, () => {
      const bodies = keyframeBodies(sheet);
      expect(bodies.size).toBeGreaterThan(5);
      const offenders: string[] = [];
      for (const [name, body] of bodies) {
        if (MAIN_THREAD_ALLOWED.has(name)) continue;
        for (const decl of animatedDecls(body)) {
          if (!compositorOnly(decl)) offenders.push(`${name}: ${decl.name}: ${decl.value}`);
        }
      }
      expect(offenders).toEqual([]);
    });
  }

  it("the check itself catches what the review found", () => {
    expect(compositorOnly({ name: "filter", value: "brightness(1.2) drop-shadow(0 4px 4px black)" })).toBe(false);
    expect(compositorOnly({ name: "letter-spacing", value: "0.4em" })).toBe(false);
    expect(compositorOnly({ name: "mask-position", value: "0 100%" })).toBe(false);
    expect(compositorOnly({ name: "box-shadow", value: "0 0 4px red" })).toBe(false);
    expect(compositorOnly({ name: "filter", value: "brightness(1.2) sepia(40%)" })).toBe(true);
  });
});

describe("R3342000 tile.css", () => {
  it("R3342000 tile.css keyframes pass compositorOnly", () => {
    const bodies = keyframeBodies(tile);
    expect(bodies.size).toBeGreaterThan(0);
    const offenders: string[] = [];
    for (const [name, body] of bodies) {
      for (const decl of animatedDecls(body)) {
        if (!compositorOnly(decl)) offenders.push(`${name}: ${decl.name}: ${decl.value}`);
      }
    }
    expect(offenders).toEqual([]);
  });

  it("R3342000 both reduced-motion blocks set animation: none", () => {
    const mediaReduced = tile.rules.filter((rule) => rule.media !== null && REDUCED.test(rule.media));
    expect(mediaReduced.length).toBeGreaterThan(0);
    for (const rule of mediaReduced) {
      expect(rule.decls.get("animation")).toMatch(/^none/);
    }

    const rootReduced = tile.rules.filter((rule) => rule.selectors.some((s) => s.includes(':root[data-reduce-motion="true"]')));
    expect(rootReduced.length).toBeGreaterThan(0);
    for (const rule of rootReduced) {
      expect(rule.decls.get("animation")).toMatch(/^none/);
    }
  });
});

describe("R10182000 jk-lunge", () => {
  it("R10182000 the strike is shorter than the wind-up and under 100 ms, and the contact stop is FX_LUNGE_CONTACT_AT", () => {
    const body = keyframeBodies(anim).get("jk-lunge") ?? "";
    const stops = [...body.matchAll(/(\d{1,3}(?:\.\d{1,2})?)%\s{0,4}\{([^{}]*)\}/g)].map((m) => ({ at: Number(m[1]) / 100, decls: parseDecls(m[2] ?? "") }));
    const at = stops.map((s) => s.at);
    const holds = (share: number): boolean => at.some((stop) => Math.abs(stop - share) < 1e-9);
    expect(holds(FX_LUNGE_STRIKE_AT)).toBe(true);
    expect(holds(FX_LUNGE_CONTACT_AT)).toBe(true);
    const ms = ANIMATIONS.attackDeclared.durationMs;
    const strike = (FX_LUNGE_CONTACT_AT - FX_LUNGE_STRIKE_AT) * ms;
    expect(strike).toBeLessThan(100);
    expect(strike).toBeLessThan(FX_LUNGE_STRIKE_AT * ms);
    // The contact stop is where the white flash is.
    expect(stops.find((s) => Math.abs(s.at - FX_LUNGE_CONTACT_AT) < 1e-9)?.decls.get("filter")).toBe("brightness(2.4)");
    const rule = declsFor(anim, '[data-animating="attackDeclared"]');
    expect(rule.get("animation-duration")).toBe("var(--lunge-ms)");
    expect(rule.get("--lunge-ms")).toContain(`calc(${String(ms)}ms`);
  });
});
