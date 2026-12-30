// R438: keyword visuals on the board (issue #40), for every keyword kind that acts on the field
// (R2577000). The pixel half (sizes, overlaps, the picture) is e2e/cypress/component/keyword-visuals.cy.tsx.
//
// Vitest stubs CSS imports, so keywords.css is read as text and parsed the way fx/css.test.ts reads
// fx.css: into rules (selectors, declarations, the @media they sit in) and keyframes bodies.

import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { KEYWORD_KINDS, UNPRINTED_KEYWORD_KINDS, type Keyword, type KeywordKind, type UnitView } from "@jackioh/shared";

import { keywordOf, unit } from "../test/fixtures.ts";
import { isFullArtCard } from "./fullArt.ts";
import { DRAWN_BY_MINION } from "./KeywordFx.tsx";
import { KEYWORD_MARK } from "./keywordMarks.ts";
import {
  AMBIENT_MAX,
  BRITTLE_CRACK_STAGES,
  KEYWORD_VISUALS,
  LAYER_CAP,
  TEMPORARY_LAST_COUNT,
  brittleStage,
  keywordFxPlan,
  temporaryLeft,
  treatedKinds,
  type KeywordLayer,
} from "./keywordVisuals.ts";
import { CardFace } from "./CardFace.tsx";
import { MinionFace, keywordChips } from "./MinionFace.tsx";
import { faceModel } from "./model.ts";
import { readSheet } from "../test/setup.ts";

afterEach(() => {
  cleanup();
});

/* Rendering */

/** A card that prints no full art, so the unit keeps the oval the treatments were drawn round (R3046000). */
const DEF_ID = "core-002";
/** Gary the Gambler, a full-art card (R1017001): its unit's art fills the face (R3046000). */
const FULL_ART_DEF_ID = "core-004";

function renderUnit(over: Partial<UnitView>, defId: string = DEF_ID): HTMLElement {
  const u = unit("p1", { defId, ...over });
  const face = faceModel({
    defId,
    def: CATALOG[defId],
    radiant: false,
    live: { attack: u.attack, health: u.health, maxHealth: u.maxHealth, keywords: u.keywords },
  });
  const { container } = render(<MinionFace face={face} unit={u} />);
  const cf = container.querySelector<HTMLElement>(".cf");
  if (cf === null) throw new Error("MinionFace rendered no .cf");
  return cf;
}

function treatments(cf: HTMLElement): HTMLElement[] {
  return [...cf.querySelectorAll<HTMLElement>("[data-keyword-fx]")];
}

function fxOf(cf: HTMLElement, kind: KeywordKind): HTMLElement | null {
  return cf.querySelector<HTMLElement>(`[data-keyword-fx="${kind}"]`);
}

const EVERY_KEYWORD: Keyword[] = KEYWORD_KINDS.map((kind) => keywordOf(kind));

/** R3572000: every kind the wire has, the three no card prints (R3535002) included: the map is total over them. */
const ALL_KINDS: KeywordKind[] = [...KEYWORD_KINDS, ...UNPRINTED_KEYWORD_KINDS];

/** R2577000: the kinds a unit on the field draws, and the ones it leaves to its preview. */
const FIELD_KINDS: KeywordKind[] = ALL_KINDS.filter((kind) => KEYWORD_VISUALS[kind].onField);
const OFF_FIELD_KINDS: KeywordKind[] = ALL_KINDS.filter((kind) => !KEYWORD_VISUALS[kind].onField);

/* ------------------------------------------------------------------------------------------- *
 * keywords.css, parsed
 * ------------------------------------------------------------------------------------------- */

type Rule = { selectors: string[]; decls: Map<string, string>; media: string | null };

function closingBrace(src: string, open: number): number {
  let depth = 0;
  for (let i = open; i < src.length; i += 1) {
    if (src[i] === "{") depth += 1;
    else if (src[i] === "}") {
      depth -= 1;
      if (depth === 0) return i;
    }
  }
  return src.length;
}

function splitTop(text: string, sep: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < text.length; i += 1) {
    const ch = text[i];
    if (ch === "(" || ch === "[") depth += 1;
    else if (ch === ")" || ch === "]") depth -= 1;
    else if (ch === sep && depth === 0) {
      out.push(text.slice(start, i));
      start = i + 1;
    }
  }
  out.push(text.slice(start));
  return out.map((part) => part.trim()).filter((part) => part !== "");
}

function parseDecls(text: string): Map<string, string> {
  const decls = new Map<string, string>();
  for (const part of splitTop(text, ";")) {
    const colon = part.indexOf(":");
    if (colon > 0) decls.set(part.slice(0, colon).trim().toLowerCase(), part.slice(colon + 1).trim().replace(/\s+/g, " "));
  }
  return decls;
}

type Sheet = { rules: Rule[]; keyframes: Map<string, string>; text: string };

function walk(src: string, media: string | null, sheet: Sheet): void {
  let i = 0;
  while (i < src.length) {
    const open = src.indexOf("{", i);
    if (open < 0) return;
    const head = src.slice(i, open);
    const prelude = head.slice(Math.max(head.lastIndexOf(";"), head.lastIndexOf("}")) + 1).trim();
    const close = closingBrace(src, open);
    const body = src.slice(open + 1, close);
    if (prelude.startsWith("@keyframes")) sheet.keyframes.set(prelude.replace(/^@keyframes\s+/, "").trim(), body);
    else if (prelude.startsWith("@media")) walk(body, prelude, sheet);
    else if (prelude.startsWith("@")) walk(body, media, sheet);
    else sheet.rules.push({ selectors: splitTop(prelude, ","), decls: parseDecls(body), media });
    i = close + 1;
  }
}

function parseSheet(css: string): Sheet {
  const text = css.replace(/\/\*[\s\S]*?\*\//g, "");
  const sheet: Sheet = { rules: [], keyframes: new Map(), text };
  walk(text, null, sheet);
  return sheet;
}

const norm = (selector: string): string => selector.replace(/\s+/g, " ").trim();
const REDUCED = /prefers-reduced-motion\s*:\s*reduce/;

const css = parseSheet(readSheet("src/cards/keywords.css"));
const cardsCss = parseSheet(readSheet("src/cards/cards.css"));

/** The property: value pairs a keyframes body animates, every stop together. */
function animatedProperties(body: string): string[] {
  const out: string[] = [];
  for (const match of body.matchAll(/\{([^{}]*)\}/g)) for (const name of parseDecls(match[1] ?? "").keys()) out.push(name);
  return out;
}

/* The map */

describe("R438 the keyword visuals map", () => {
  it("R438 every KeywordKind has a visual: a total map with a layer, a shape and a unique priority", () => {
    expect(new Set(Object.keys(KEYWORD_VISUALS))).toEqual(new Set(ALL_KINDS));
    const priorities = ALL_KINDS.map((kind) => KEYWORD_VISUALS[kind].priority).sort((a, b) => a - b);
    expect(priorities).toEqual(ALL_KINDS.map((_, index) => index + 1));
    for (const kind of ALL_KINDS) {
      const visual = KEYWORD_VISUALS[kind];
      expect(Object.keys(LAYER_CAP), kind).toContain(visual.layer);
      expect(visual.shape.length, kind).toBeGreaterThan(0);
    }
  });

  it("R438 every keyword but Taunt, Divine Shield and Armor loops, each on keyframes of its own", () => {
    const still: KeywordKind[] = ["Taunt", "Divine Shield", "Armor"];
    const names = new Set<string>();
    for (const kind of ALL_KINDS) {
      const motion = KEYWORD_VISUALS[kind].motion;
      if (still.includes(kind)) {
        expect(motion, kind).toBeNull();
        continue;
      }
      expect(motion, kind).not.toBeNull();
      if (motion === null) continue;
      expect(names.has(motion.keyframes), `${kind} shares ${motion.keyframes}`).toBe(false);
      names.add(motion.keyframes);
    }
    // Only the two speed keywords wait on `canAct`.
    const onCanAct = ALL_KINDS.filter((kind) => KEYWORD_VISUALS[kind].motion?.when === "canAct");
    expect(onCanAct.sort()).toEqual(["Charge", "Rush"]);
  });

  it("R438 R5264500 R5865000 the numbered keywords print their number: Armor, Brittle, Spell Damage, Lucky, Durability and Unlucky, and Crit", () => {
    const numbered = ALL_KINDS.filter((kind) => KEYWORD_VISUALS[kind].numbered);
    expect(numbered.sort()).toEqual(["Armor", "Brittle", "Crit", "Durability", "Lucky", "Spell Damage", "Unlucky"]);
  });

  it("R438 Divine Shield and Armor are MinionFace's own elements; every other kind is drawn by KeywordFx", () => {
    expect([...DRAWN_BY_MINION].sort()).toEqual(["Armor", "Divine Shield"]);
  });
});

/* One keyword at a time */

describe("R3046000 a full-art unit draws each keyword's treatment too", () => {
  for (const kind of FIELD_KINDS) {
    it(`R3046000 ${kind}: the same treatment on a unit whose art fills the face`, () => {
      const cf = renderUnit({ keywords: [keywordOf(kind, 3)], armor: kind === "Armor" ? 3 : 0 }, FULL_ART_DEF_ID);
      expect(cf.getAttribute("data-full-art")).toBe("true");
      expect(treatments(cf).map((el) => el.getAttribute("data-keyword-fx"))).toEqual([kind]);
      expect(cf.querySelectorAll(`.keywords > [data-keyword="${kind}"]`)).toHaveLength(1);
    });
  }
});

describe("R438 a unit with each keyword renders its treatment", () => {
  for (const kind of FIELD_KINDS) {
    it(`R438 ${kind}: one [data-keyword-fx] on its layer, drawn by keywords.css`, () => {
      const keyword = keywordOf(kind, 3);
      const cf = renderUnit({ keywords: [keyword], armor: kind === "Armor" ? 3 : 0 });
      const all = treatments(cf);
      expect(all.map((el) => el.getAttribute("data-keyword-fx"))).toEqual([kind]);
      const fx = all[0] as HTMLElement;
      const visual = KEYWORD_VISUALS[kind];
      expect(fx.getAttribute("data-kw-layer")).toBe(visual.layer);

      // Where it sits: the bubble and the plate are the minion's own elements, glyphs sit in their row.
      if (kind === "Divine Shield") expect(fx.classList.contains("shield-icon")).toBe(true);
      else if (kind === "Armor") expect(fx.classList.contains("stat-armor")).toBe(true);
      else {
        expect(fx.classList.contains("kw-fx")).toBe(true);
        expect(fx.parentElement?.classList.contains(visual.layer === "glyph" ? "kw-glyphs" : "cf-scale")).toBe(true);
        // A face is span, strong, img and aria-hidden SVG (B12), and the treatment adds no text: the
        // chip still names the keyword, and the unit's text content is what it was.
        for (const el of [fx, ...fx.querySelectorAll("*")]) {
          if (el.namespaceURI === "http://www.w3.org/1999/xhtml") expect(el.tagName.toLowerCase()).toBe("span");
          else {
            expect(el.closest("svg")?.getAttribute("aria-hidden")).toBe("true");
            expect(["text", "title"]).not.toContain(el.tagName.toLowerCase());
          }
          expect(el.hasAttribute("data-keyword"), "no second [data-keyword]").toBe(false);
        }
        expect(fx.textContent).toBe("");
      }

      if (visual.numbered) expect(fx.getAttribute("data-n")).toBe("3");
      else expect(fx.hasAttribute("data-n")).toBe(false);

      // It moves (or not) as its map entry says; a single keyword is always within the cap.
      if (visual.motion === null) expect(fx.hasAttribute("data-kw-motion")).toBe(false);
      else expect(fx.getAttribute("data-kw-motion")).toBe("on");

      // The chip is still there, one per keyword.
      expect(cf.querySelectorAll(`.keywords > [data-keyword="${kind}"]`)).toHaveLength(1);

      // keywords.css (or, for the bubble and the plate, cards.css) draws it.
      const sheet = DRAWN_BY_MINION.includes(kind) ? cardsCss : css;
      const hook = kind === "Divine Shield" ? ".shield-icon" : kind === "Armor" ? ".stat-armor" : `[data-keyword-fx="${kind}"]`;
      const drawn = sheet.rules.some((rule) => rule.selectors.some((s) => s.includes(hook)));
      const partsDrawn = [...fx.querySelectorAll(".kw-part")].every((part) =>
        [...part.classList]
          .filter((c) => c !== "kw-part" && c !== "kw-anim")
          .some((c) => sheet.rules.some((rule) => rule.selectors.some((s) => s.includes(`.${c}`)))),
      );
      expect(drawn || partsDrawn, `${kind} has its own rule`).toBe(true);
    });
  }

  it("R438 Taunt's shield is the Taunt treatment, and a unit without Taunt wears neither shield nor ring", () => {
    const cf = renderUnit({ keywords: [{ kind: "Taunt" }] });
    expect(cf.getAttribute("data-taunt")).toBe("true");
    expect(fxOf(cf, "Taunt")?.querySelector(".kw-taunt-shield")).not.toBeNull();
    // R5358000: no rectangular ring on the portrait any more; the shield is the treatment's.
    expect(cardsCss.rules.some((rule) => rule.selectors.some((s) => s.includes("data-taunt") && s.includes(".cf-portrait")))).toBe(false);
    const none = renderUnit({ keywords: [] });
    expect(none.hasAttribute("data-taunt")).toBe(false);
    expect(fxOf(none, "Taunt")).toBeNull();
  });

  it("R5358000 Taunt's shield is drawn on the oval, the art-first and the full-art face, and no rule hides it", () => {
    const ART_FIRST_DEF_ID = Object.values(CATALOG).find((def) => def.type === "Unit" && def.rarity === "Legendary" && !isFullArtCard(def.id))?.id;
    expect(ART_FIRST_DEF_ID).toBeDefined();
    const faces: [string, string][] = [
      ["oval", DEF_ID],
      ["full-art", FULL_ART_DEF_ID],
      ["art-first", ART_FIRST_DEF_ID ?? ""],
    ];
    for (const [look, id] of faces) {
      const cf = renderUnit({ keywords: [{ kind: "Taunt" }] }, id);
      const fx = fxOf(cf, "Taunt");
      expect(fx?.parentElement?.classList.contains("cf-scale"), look).toBe(true);
      expect(fx?.querySelector(".kw-taunt-shield"), look).not.toBeNull();
      expect(cf.hasAttribute("data-full-art"), look).toBe(look === "full-art");
      // A full-art face runs its art to the foot as well, so it is art-first too (R3339000).
      expect(cf.hasAttribute("data-art-first"), look).toBe(look !== "oval");
      cleanup();
    }
    const hiding = css.rules.filter((rule) => rule.decls.get("display") === "none");
    expect(hiding.some((rule) => rule.selectors.some((sel) => /Taunt|kw-taunt/.test(sel)))).toBe(false);
    expect(hiding.some((rule) => rule.selectors.some((sel) => sel.includes('[data-keyword-fx="Stack"]')))).toBe(true);
  });

  it("R5358000 Taunt's shield is the art's box, over the portrait and under the plate, gems and chips, and still", () => {
    const rulesFor = (selector: string): Rule[] => css.rules.filter((rule) => rule.media === null && rule.selectors.some((sel) => norm(sel) === selector));
    const box = rulesFor('.cf .kw-fx[data-keyword-fx="Taunt"]')[0]?.decls;
    expect(box?.get("z-index")).toBe("1");
    for (const side of ["top", "left", "right"]) expect(box?.get(side), side).toBe("0");
    expect(box?.get("bottom")).toBe("var(--kw-portrait-bottom)");
    expect(rulesFor('.cf[data-layout="minion"][data-art-first="true"] .kw-fx[data-keyword-fx="Taunt"]')[0]?.decls.get("bottom")).toBe("0");

    const zOf = (selector: string): number =>
      Number(
        cardsCss.rules
          .filter((rule) => rule.media === null && rule.decls.has("z-index") && rule.selectors.some((s) => norm(s) === selector))
          .at(-1)
          ?.decls.get("z-index"),
      );
    for (const over of [".cf .card-name", ".cf .stats", ".cf .cost-gem", ".cf .keywords"]) expect(1, over).toBeLessThan(zOf(over));

    const shield = rulesFor(".cf .kw-taunt-shield")[0]?.decls;
    expect(shield?.get("clip-path")).toBe("var(--kw-taunt-ring)");
    const background = shield?.get("background") ?? "";
    for (const stop of ["lit", "mid", "dark", "shade"]) expect(background, stop).toContain(`var(--kw-taunt-steel-${stop})`);
    expect(background).not.toContain("#");

    const tokens = rulesFor(".cf").find((rule) => rule.decls.has("--kw-taunt-ring"))?.decls;
    for (const name of ["--kw-taunt-steel-lit", "--kw-taunt-steel-mid", "--kw-taunt-steel-dark", "--kw-taunt-steel-shade", "--kw-taunt-ink", "--kw-taunt-outline"]) {
      expect(tokens?.has(name), name).toBe(true);
    }
    expect(box?.get("filter")).toBe("drop-shadow(0 0 var(--kw-taunt-outline) var(--kw-taunt-ink))");
    expect(tokens?.get("--kw-taunt-ring")).toMatch(/^polygon\(evenodd, 50% 0, 97% 9%, 95% 56%, 50% 100%, 5% 56%, 3% 9%/);

    const moving = css.rules.filter((rule) => rule.selectors.some((sel) => sel.includes("kw-taunt") || sel.includes('data-keyword-fx="Taunt"')));
    for (const rule of moving) for (const prop of ["animation", "animation-name", "transition"]) expect(rule.decls.has(prop), `${rule.selectors[0]} ${prop}`).toBe(false);
    expect(KEYWORD_VISUALS.Taunt.motion).toBeNull();
    const cf = renderUnit({ keywords: [{ kind: "Taunt" }] });
    expect(fxOf(cf, "Taunt")?.hasAttribute("data-kw-motion")).toBe(false);
  });

  it("R438 the Divine Shield bubble sits under the name plate, and the chip column stops above it", () => {
    // Measured in a browser by keyword-visuals.cy.tsx; here, the two rules that make it so.
    const zOf = (selector: string): number =>
      Number(
        cardsCss.rules
          .filter((rule) => rule.media === null && rule.decls.has("z-index") && rule.selectors.some((s) => norm(s) === selector))
          .at(-1)
          ?.decls.get("z-index"),
      );
    expect(zOf(".cf .shield-icon")).toBeLessThan(zOf(".cf .card-name"));
    const chips = cardsCss.rules.find((rule) => rule.selectors.some((s) => norm(s) === ".cf .keywords"));
    expect(chips?.decls.get("flex-wrap")).toBe("wrap");
    expect(chips?.decls.get("max-height")).toBe("calc(100% - 24cqmin - 2px - var(--mf-stat, 28cqmin) - var(--mf-plate, 11cqh))");
  });

  it("R438 Armor's plate carries its treatment only while the view's armor is above 0", () => {
    const plated = renderUnit({ keywords: [{ kind: "Armor", n: 2 }], armor: 2 });
    expect(fxOf(plated, "Armor")?.getAttribute("data-n")).toBe("2");
    const bare = renderUnit({ keywords: [{ kind: "Armor", n: 2 }], armor: 0 });
    expect(fxOf(bare, "Armor")).toBeNull();
    expect(bare.querySelector(".stat-armor")).toBeNull();
  });
});

/* Composition */

describe("R438 several keywords compose", () => {
  it("R438 a unit with every keyword draws each layer within its cap, in priority order, with at most AMBIENT_MAX loops", () => {
    const cf = renderUnit({ keywords: EVERY_KEYWORD, armor: 2 });
    const drawn = treatments(cf);
    const byLayer = (layer: KeywordLayer): KeywordKind[] =>
      drawn.filter((el) => el.getAttribute("data-kw-layer") === layer).map((el) => el.getAttribute("data-keyword-fx") as KeywordKind);

    for (const layer of Object.keys(LAYER_CAP) as KeywordLayer[]) {
      const kinds = FIELD_KINDS.filter((kind) => KEYWORD_VISUALS[kind].layer === layer).sort(
        (a, b) => KEYWORD_VISUALS[a].priority - KEYWORD_VISUALS[b].priority,
      );
      // Each layer draws exactly its first LAYER_CAP kinds by priority.
      expect(new Set(byLayer(layer)), layer).toEqual(new Set(kinds.slice(0, LAYER_CAP[layer])));
    }
    // The keywords that decide what the opponent may do are always drawn.
    for (const kind of ["Taunt", "Divine Shield", "Can't attack", "Immune to Spells", "Poisonous"] as const) {
      expect(fxOf(cf, kind), kind).not.toBeNull();
    }

    const looping = drawn.filter((el) => el.getAttribute("data-kw-motion") === "on");
    expect(looping.length).toBeLessThanOrEqual(AMBIENT_MAX);
    expect(looping.length).toBe(AMBIENT_MAX);
    // The loops that run are the highest-priority ones that loop.
    const loopers = drawn
      .filter((el) => el.hasAttribute("data-kw-motion"))
      .map((el) => el.getAttribute("data-keyword-fx") as KeywordKind)
      .sort((a, b) => KEYWORD_VISUALS[a].priority - KEYWORD_VISUALS[b].priority);
    expect(looping.map((el) => el.getAttribute("data-keyword-fx")).sort()).toEqual(loopers.slice(0, AMBIENT_MAX).sort());

    // Every keyword still has its chip badge, so nothing a capped layer leaves out is lost.
    expect(cf.querySelectorAll(".keywords > [data-keyword]")).toHaveLength(KEYWORD_KINDS.length);
  });

  it("R438 frames and veils draw in priority order, so a later one paints over an earlier one", () => {
    const plan = keywordFxPlan({ keywords: EVERY_KEYWORD, canAct: true, armor: 2 });
    const priorities = plan.map((entry) => entry.visual.priority);
    expect(priorities).toEqual([...priorities].sort((a, b) => a - b));
  });

  it("R438 Charge and Rush stream only while the view's canAct is true, and a still streak takes no loop", () => {
    const keywords: Keyword[] = [{ kind: "Charge" }, { kind: "Rush" }, { kind: "First Strike" }];
    const acting = renderUnit({ keywords, canAct: true });
    expect(fxOf(acting, "Charge")?.getAttribute("data-kw-motion")).toBe("on");
    expect(fxOf(acting, "Rush")?.getAttribute("data-kw-motion")).toBe("on");
    // Two loops are running, so First Strike's glint waits.
    expect(fxOf(acting, "First Strike")?.getAttribute("data-kw-motion")).toBe("off");
    cleanup();

    const resting = renderUnit({ keywords, canAct: false });
    expect(fxOf(resting, "Charge")?.getAttribute("data-kw-motion")).toBe("off");
    expect(fxOf(resting, "Rush")?.getAttribute("data-kw-motion")).toBe("off");
    expect(fxOf(resting, "First Strike")?.getAttribute("data-kw-motion")).toBe("on");
    // Still drawn: the streaks are the mark, only their motion follows canAct.
    expect(fxOf(resting, "Charge")?.querySelector(".kw-streaks")).not.toBeNull();
  });

  it("R438 Brittle reads the view's count, the keyword's number otherwise, and its cracks deepen as it falls", () => {
    expect(brittleStage(BRITTLE_CRACK_STAGES + 2)).toBe(1);
    expect(brittleStage(3)).toBe(1);
    expect(brittleStage(2)).toBe(2);
    expect(brittleStage(1)).toBe(3);
    expect(brittleStage(0)).toBe(BRITTLE_CRACK_STAGES);

    const printed = renderUnit({ keywords: [{ kind: "Brittle", n: 3 }] });
    expect(fxOf(printed, "Brittle")?.getAttribute("data-n")).toBe("3");
    expect(fxOf(printed, "Brittle")?.getAttribute("data-stage")).toBe("1");
    cleanup();
    const counted = renderUnit({ keywords: [{ kind: "Brittle", n: 3 }], brittle: 1 });
    expect(fxOf(counted, "Brittle")?.getAttribute("data-n")).toBe("1");
    expect(fxOf(counted, "Brittle")?.getAttribute("data-stage")).toBe("3");
    // Every stage's cracks are in the DOM; keywords.css shows the first `stage` of them.
    expect(fxOf(counted, "Brittle")?.querySelectorAll(".kw-crack")).toHaveLength(BRITTLE_CRACK_STAGES);
    const hides = (stage: number, crack: number): boolean =>
      css.rules.some(
        (rule) =>
          rule.decls.get("display") === "none" &&
          rule.selectors.some((s) => s.includes(`[data-stage="${String(stage)}"]`) && s.includes(`.kw-crack-${String(crack)}`)),
      );
    for (let stage = 1; stage <= BRITTLE_CRACK_STAGES; stage += 1) {
      for (let crack = 1; crack <= BRITTLE_CRACK_STAGES; crack += 1) expect(hides(stage, crack), `stage ${String(stage)} crack ${String(crack)}`).toBe(crack > stage);
    }
    expect(css.rules.some((rule) => rule.selectors.some((s) => s.includes('[data-keyword-fx="Brittle"]::after')) && rule.decls.get("content") === "attr(data-n)")).toBe(true);
  });

  it("R438 Lucky shows its stacked X and Spell Damage its bonus", () => {
    const cf = renderUnit({ keywords: [{ kind: "Lucky", n: 2 }, { kind: "Lucky", n: 1 }, { kind: "Spell Damage", n: 1 }] });
    expect(fxOf(cf, "Lucky")?.getAttribute("data-n")).toBe("3");
    expect(cf.querySelectorAll('[data-keyword-fx="Lucky"]')).toHaveLength(1);
    expect(fxOf(cf, "Spell Damage")?.getAttribute("data-n")).toBe("1");
    const bonus = css.rules.find((rule) => rule.selectors.some((s) => s.includes('[data-keyword-fx="Spell Damage"]::after')));
    expect(bonus?.decls.get("content")).toBe('"+" attr(data-n)');
  });

  it("R8396000 a unit whose Crit is summed in the view draws one Crit 60 chip, and the other keywords keep their places before the +n fold", () => {
    // The view sends Crit 5, Crit 5 and an aura's Crit 50 as the one entry at the first's place.
    const keywords: Keyword[] = [{ kind: "Crit", n: 60 }, { kind: "Poisonous" }, { kind: "Lifesteal" }];
    expect(keywordChips(keywords, 0)).toEqual({ shown: keywords, folded: [] });
    const cf = renderUnit({ keywords });
    const chips = [...cf.querySelectorAll<HTMLElement>(".keywords > [data-keyword]")];
    expect(chips.map((chip) => chip.getAttribute("data-keyword"))).toEqual(["Crit", "Poisonous", "Lifesteal"]);
    expect(chips.every((chip) => chip.getAttribute("data-chip") !== "hidden")).toBe(true);
    expect(chips[0]?.getAttribute("data-n")).toBe("60");
    expect(chips[0]?.getAttribute("aria-label")).toBe("Crit 60");
    expect(cf.querySelector(".cf-kw-more")).toBeNull();
  });

  it("R5264500 Durability shows the uses it has left and Unlucky its X, each on its corner, and Fragile crazes the portrait", () => {
    // R5236031: the view's Durability is the count left, one entry for all its Activates.
    const cf = renderUnit({ keywords: [{ kind: "Durability", n: 1 }, { kind: "Unlucky", n: 2 }, { kind: "Fragile" }] });
    expect(fxOf(cf, "Durability")?.getAttribute("data-n")).toBe("1");
    expect(fxOf(cf, "Durability")?.getAttribute("data-kw-layer")).toBe("glyph");
    expect(fxOf(cf, "Unlucky")?.getAttribute("data-n")).toBe("2");
    expect(fxOf(cf, "Unlucky")?.querySelector(".kw-cloud")).not.toBeNull();
    expect(fxOf(cf, "Fragile")?.getAttribute("data-kw-layer")).toBe("veil");
    expect(fxOf(cf, "Fragile")?.querySelector(".kw-pane")).not.toBeNull();
    expect(fxOf(cf, "Fragile")?.hasAttribute("data-n")).toBe(false);
    // Each acts on the field, so each keeps its chip there.
    for (const kind of ["Durability", "Fragile", "Unlucky"] as const) {
      expect(KEYWORD_VISUALS[kind].onField, kind).toBe(true);
      expect(cf.querySelectorAll(`.keywords > [data-keyword="${kind}"]`), kind).toHaveLength(1);
    }
    // A spent Durability still shows its 0, as a Brittle count does.
    cleanup();
    expect(fxOf(renderUnit({ keywords: [{ kind: "Durability", n: 0 }] }), "Durability")?.getAttribute("data-n")).toBe("0");
    // Their numbers sit on Lucky's badge, each kind's own color over it.
    const badge = css.rules.find((rule) => rule.selectors.some((s) => s.includes('[data-keyword-fx="Lucky"]::after')));
    for (const kind of ["Durability", "Unlucky"]) {
      expect(badge?.selectors.some((s) => s.includes(`[data-keyword-fx="${kind}"]::after`)), kind).toBe(true);
      expect(badge?.decls.get("content"), kind).toBe("attr(data-n)");
    }
  });

  it("R438 a backrow card standing as a Unit wears the Animated treatment from the view's animated", () => {
    expect(treatedKinds({ keywords: [], canAct: true, armor: 0, animated: {} })).toEqual(["Animated"]);
    expect(treatedKinds({ keywords: [], canAct: true, armor: 0, animated: { home: 2 } })).toEqual(["Animated on your turn"]);
    // Its own keyword already names it: drawn once.
    expect(treatedKinds({ keywords: [{ kind: "Animated on your turn" }], canAct: true, armor: 0, animated: { home: 2 } })).toEqual([
      "Animated on your turn",
    ]);
    const cf = renderUnit({ keywords: [], animated: {} });
    expect(fxOf(cf, "Animated")?.querySelectorAll(".kw-cog")).toHaveLength(2);
  });
});

/* Vanilla */

describe("R438 a Vanilla unit shows only what its view lists", () => {
  it("R438 a Vanilla unit with no keywords draws no treatment, not even from animated", () => {
    const cf = renderUnit({ vanilla: true, keywords: [], animated: {} });
    expect(treatments(cf)).toHaveLength(0);
    expect(cf.querySelector(".kw-fx, .kw-glyphs")).toBeNull();
  });

  it("R438 a Vanilla unit that kept a keyword draws that one and only that one", () => {
    const cf = renderUnit({ vanilla: true, keywords: [{ kind: "Poisonous" }] });
    expect(treatments(cf).map((el) => el.getAttribute("data-keyword-fx"))).toEqual(["Poisonous"]);
  });
});

/* Motion and reduced motion (keywords.css) */

describe("R438 motion is cheap, capped and stops under reduced motion", () => {
  /** Every rule that starts a loop: any animation declaration but the reduced-motion blocks' `none`. */
  const animationRules = css.rules.filter(
    (rule) =>
      ["animation", "animation-name", "animation-duration"].some((name) => rule.decls.has(name)) &&
      !(rule.decls.get("animation") ?? "").startsWith("none"),
  );

  it("R438 each loop's keyframes exist, move only transform and opacity, and run only on data-kw-motion=on", () => {
    for (const kind of ALL_KINDS) {
      const motion = KEYWORD_VISUALS[kind].motion;
      if (motion === null) continue;
      const body = css.keyframes.get(motion.keyframes);
      expect(body, `@keyframes ${motion.keyframes}`).toBeDefined();
      const moved = animatedProperties(body ?? "");
      expect(moved.length, motion.keyframes).toBeGreaterThan(0);
      for (const property of moved) expect(["transform", "opacity"], `${motion.keyframes} animates ${property}`).toContain(property);
      const runs = animationRules.some(
        (rule) =>
          (rule.decls.get("animation") ?? "").startsWith(motion.keyframes) &&
          rule.selectors.some((s) => s.includes(`[data-keyword-fx="${kind}"]`) && s.includes('[data-kw-motion="on"]')),
      );
      expect(runs, `${kind} runs ${motion.keyframes} under [data-kw-motion="on"]`).toBe(true);
    }
    // Nothing loops outside that gate, and every loop is a named period, never a bare number.
    for (const rule of animationRules) {
      for (const selector of rule.selectors) expect(selector, "gated on data-kw-motion").toContain('[data-kw-motion="on"]');
      const value = rule.decls.get("animation") ?? rule.decls.get("animation-duration") ?? "";
      expect(value, rule.selectors.join(", ")).toMatch(/var\(--kw-period-[a-z-]+\)/);
    }
  });

  it("R438 the media query stops every loop in a treatment", () => {
    const reduced = css.rules.filter((rule) => rule.media !== null && REDUCED.test(rule.media));
    const stops = reduced.find((rule) => (rule.decls.get("animation") ?? "").startsWith("none"));
    expect(stops).toBeDefined();
    expect(stops?.selectors.map(norm)).toEqual(expect.arrayContaining([".cf .kw-fx", ".cf .kw-fx *", ".cf .kw-fx::after"]));
  });

  it('R438 the settings panel\'s Reduce motion (<html data-reduce-motion="true">) stops them too', () => {
    const attribute = css.rules.find(
      (rule) => rule.media === null && rule.selectors.every((s) => s.startsWith(':root[data-reduce-motion="true"]')) && (rule.decls.get("animation") ?? "").startsWith("none"),
    );
    expect(attribute).toBeDefined();
    expect(attribute?.selectors.map(norm)).toEqual(
      expect.arrayContaining([
        ':root[data-reduce-motion="true"] .cf .kw-fx',
        ':root[data-reduce-motion="true"] .cf .kw-fx *',
        ':root[data-reduce-motion="true"] .cf .kw-fx::after',
      ]),
    );
  });

  it("R438 a still mark stays: no treatment is drawn only by parts that are invisible at rest", () => {
    // A part whose resting rule hides it (Immutable's glint) is no mark; each kind needs another part.
    const hidden = (className: string): boolean =>
      css.rules.some(
        (rule) =>
          rule.media === null &&
          rule.selectors.some((s) => norm(s) === `.cf .${className}`) &&
          (rule.decls.get("opacity") === "0" || rule.decls.get("display") === "none"),
      );
    for (const kind of FIELD_KINDS) {
      if (DRAWN_BY_MINION.includes(kind)) continue;
      const one = renderUnit({ keywords: [keywordOf(kind)] });
      const parts = [...(fxOf(one, kind)?.querySelectorAll<HTMLElement>(".kw-part") ?? [])];
      expect(parts.length, kind).toBeGreaterThan(0);
      const visible = parts.filter((part) => ![...part.classList].some((c) => c !== "kw-part" && c !== "kw-anim" && hidden(c)));
      expect(visible.length, `${kind} keeps a mark at rest`).toBeGreaterThan(0);
      cleanup();
    }
  });

  it("R438 a treatment never takes a pointer event", () => {
    const rule = css.rules.find((r) => r.selectors.some((s) => norm(s) === ".cf .kw-fx"));
    expect(rule?.decls.get("pointer-events")).toBe("none");
    const row = css.rules.find((r) => r.selectors.some((s) => norm(s) === ".cf .kw-glyphs"));
    expect(row?.decls.get("pointer-events")).toBe("none");
  });
});

describe("#2437 temporaryLeft: the count a card's Temporary keywords give it", () => {
  it("#2437 no Temporary is null, a plain one is 1, Temporary 2 is 2, and two entries give the largest", () => {
    expect(temporaryLeft([])).toBeNull();
    expect(temporaryLeft([{ kind: "Taunt" }])).toBeNull();
    expect(temporaryLeft([{ kind: "Temporary" }])).toBe(TEMPORARY_LAST_COUNT);
    expect(temporaryLeft([{ kind: "Temporary" }])).toBe(1);
    expect(temporaryLeft([{ kind: "Temporary", n: 2 }])).toBe(2);
    expect(temporaryLeft([{ kind: "Temporary", n: 2 }, { kind: "Temporary" }, { kind: "Temporary", n: 3 }])).toBe(3);
  });
});

describe("R2577000 a unit on the field draws only the keywords that can still act there", () => {
  it("R2577000 R5357000 R7760020 Equip, Tradable, Disenchant, Cloaked, Crater, Flashback, Stack, Temporary, GIGA, Flexible, Woozy, Evolve, Burn, Toxic, Two-Man-L and Two-Man-R are the kinds off the field", () => {
    expect([...OFF_FIELD_KINDS].sort()).toEqual([
      "Burn",
      "Cloaked",
      "Crater",
      "Disenchant",
      "Equip",
      "Evolve",
      "Flashback",
      "Flexible",
      "GIGA",
      "Stack",
      "Temporary",
      "Toxic",
      "Tradable",
      "Two-Man-L",
      "Two-Man-R",
      "Woozy",
    ]);
    for (const kind of ["Starship Piece", "Starship", "Can't Defend", "Charge", "Rush", "Brittle", "Frenzy", "Evasive"] as const) expect(KEYWORD_VISUALS[kind].onField, kind).toBe(true);
  });

  for (const kind of OFF_FIELD_KINDS) {
    it(`R2577000 ${kind}: no treatment and no chip on the field, its badge hidden in the DOM`, () => {
      const cf = renderUnit({ keywords: [keywordOf(kind)] });
      expect(treatments(cf)).toHaveLength(0);
      expect(cf.querySelector(".kw-fx, .kw-glyphs")).toBeNull();
      expect(cf.querySelector(`.keywords > [data-keyword="${kind}"]`)?.getAttribute("data-chip")).toBe("hidden");
      expect(cf.querySelector(".cf-kw-more")).toBeNull();
    });
  }

  it("R2577000 a unit with Equip and Taunt shows no EQ chip and no magnet, and keeps its Taunt shield", () => {
    const cf = renderUnit({ keywords: [{ kind: "Taunt" }, { kind: "Equip" }] });
    expect(treatments(cf).map((el) => el.getAttribute("data-keyword-fx"))).toEqual(["Taunt"]);
    expect(cf.querySelector(".kw-magnet")).toBeNull();
    expect(cf.querySelectorAll(".keywords > [data-keyword]:not([data-chip='hidden'])")).toHaveLength(0);
    expect(cf.querySelectorAll(".keywords > [data-keyword]")).toHaveLength(2);
  });

  it("R2577000 Equip, Cloaked and Tradable beside three live keywords leave the three live chips and no +n", () => {
    const keywords: Keyword[] = [{ kind: "Equip" }, { kind: "Poisonous" }, { kind: "Cloaked" }, { kind: "Lifesteal" }, { kind: "Tradable" }, { kind: "Windfury" }];
    expect(keywordChips(keywords, 0)).toEqual({ shown: [{ kind: "Poisonous" }, { kind: "Lifesteal" }, { kind: "Windfury" }], folded: [] });
    const cf = renderUnit({ keywords });
    const visible = [...cf.querySelectorAll<HTMLElement>(".keywords > [data-keyword]:not([data-chip='hidden'])")];
    // R4747000: the face draws them in the keyword line's order, Windfury before Poisonous and Lifesteal.
    expect(visible.map((chip) => chip.textContent)).toEqual(["WF", "PO", "LS"]);
    expect(cf.querySelector(".cf-kw-more")).toBeNull();
    expect(cf.querySelectorAll(".keywords > [data-keyword]")).toHaveLength(keywords.length);
  });

  it("R2577000 a dead keyword takes no live one's glyph slot or loop", () => {
    // Temporary (24) and Equip (27) used to fill both glyph slots and both loops.
    const plan = keywordFxPlan({ keywords: [{ kind: "Temporary" }, { kind: "Equip" }, { kind: "Starship Piece" }, { kind: "Starship" }], canAct: true, armor: 0 });
    expect(plan.map((entry) => [entry.kind, entry.motion])).toEqual([["Starship Piece", "on"], ["Starship", "on"]]);
    expect(treatedKinds({ keywords: [{ kind: "Stack" }, { kind: "Crater" }, { kind: "Flashback" }], canAct: true, armor: 0 })).toEqual([]);
  });

  it("R2577000 a Starship Piece unit still shows SP and its hull-plate glyph", () => {
    const cf = renderUnit({ keywords: [{ kind: "Starship Piece" }, { kind: "Equip" }] });
    const chip = cf.querySelector<HTMLElement>('.keywords > [data-keyword="Starship Piece"]');
    expect(chip?.hasAttribute("data-chip")).toBe(false);
    expect(chip?.textContent).toBe("SP");
    expect(fxOf(cf, "Starship Piece")?.querySelector(".kw-starship-piece")).not.toBeNull();
    expect(fxOf(cf, "Equip")).toBeNull();
  });

  it("R2657000 a Can't Defend unit shows CD and its split-shield glyph: it still acts on the field", () => {
    const cf = renderUnit({ keywords: [{ kind: "Can't Defend" }] });
    const chip = cf.querySelector<HTMLElement>(`.keywords > [data-keyword="Can't Defend"]`);
    expect(chip?.hasAttribute("data-chip")).toBe(false);
    expect(chip?.textContent).toBe("CD");
    expect(fxOf(cf, "Can't Defend")?.getAttribute("data-kw-layer")).toBe("glyph");
    expect(fxOf(cf, "Can't Defend")?.querySelector(".kw-split-shield")).not.toBeNull();
  });
});

describe("R3572000 the Stinkyscape+ keyword kinds", () => {
  it("R3572000 the new kinds draw on the field only where they act", () => {
    // Frenzy strikes again after a kill, Evasive slips an attack: each acts on the field (GIGA's frame shows it already, R5357000).
    for (const kind of ["Frenzy", "Evasive"] as const) {
      expect(KEYWORD_VISUALS[kind].onField, kind).toBe(true);
      const cf = renderUnit({ keywords: [keywordOf(kind)] });
      expect(treatments(cf).map((el) => el.getAttribute("data-keyword-fx")), kind).toEqual([kind]);
      expect(fxOf(cf, kind)?.getAttribute("data-kw-layer")).toBe("glyph");
      expect(cf.querySelector(`.keywords > [data-keyword="${kind}"]`)?.hasAttribute("data-chip"), `${kind}'s chip`).toBe(false);
    }
    // GIGA's four-zone frame shows it already (R5357000); Flexible and Woozy act as a card is played; Evolve, Burn and Toxic
    // are no printed keyword (R3535002, R3540000): their badge stays, hidden, and nothing is drawn or counted in the "+n".
    for (const kind of ["GIGA", "Flexible", "Woozy", "Evolve", "Burn", "Toxic"] as const) {
      expect(KEYWORD_VISUALS[kind].onField, kind).toBe(false);
      const cf = renderUnit({ keywords: [keywordOf(kind)] });
      expect(treatments(cf), kind).toHaveLength(0);
      expect(cf.querySelector(".kw-fx, .kw-glyphs"), kind).toBeNull();
      expect(cf.querySelector(`.keywords > [data-keyword="${kind}"]`)?.getAttribute("data-chip"), kind).toBe("hidden");
      expect(cf.querySelector(".cf-kw-more"), kind).toBeNull();
    }
    // Beside live keywords the dead ones take no slot, and a plan lists only the two that act.
    const all = (["GIGA", "Flexible", "Frenzy", "Evasive", "Woozy", "Evolve", "Burn", "Toxic"] as const).map((kind) => keywordOf(kind));
    expect(keywordFxPlan({ keywords: all, canAct: true, armor: 0 }).map((entry) => entry.kind)).toEqual(["Frenzy", "Evasive"]);
    expect(treatedKinds({ keywords: all, canAct: true, armor: 0 })).toEqual(["Frenzy", "Evasive"]);
    expect(keywordChips(all, 0).shown.map((keyword) => keyword.kind)).toEqual(["Frenzy", "Evasive"]);
    // The marks: two letters each, unique across the whole wire.
    const marks = ALL_KINDS.map((kind) => KEYWORD_MARK[kind]);
    expect(new Set(marks).size).toBe(marks.length);
  });
});

describe("R5357000 a GIGA unit's frame already shows GIGA, so the board draws no GIGA mark", () => {
  it("R5357000 a GIGA unit on the board draws no GIGA treatment and no GIGA chip, its badge kept hidden in the DOM", () => {
    expect(KEYWORD_VISUALS.GIGA.onField).toBe(false);
    for (const defId of [DEF_ID, FULL_ART_DEF_ID]) {
      const cf = renderUnit({ keywords: [keywordOf("GIGA")] }, defId);
      expect(treatments(cf)).toHaveLength(0);
      expect(fxOf(cf, "GIGA")).toBeNull();
      expect(cf.querySelector(".kw-fx, .kw-glyphs")).toBeNull();
      expect(cf.querySelector('.keywords > [data-keyword="GIGA"]')?.getAttribute("data-chip")).toBe("hidden");
      expect(cf.querySelectorAll(".keywords > [data-keyword]:not([data-chip='hidden'])")).toHaveLength(0);
      expect(cf.querySelector(".cf-kw-more")).toBeNull();
      cleanup();
    }
  });

  it("R5357000 GIGA takes no glyph slot, loop or chip place from the keywords beside it", () => {
    const beside: Keyword[] = [{ kind: "GIGA" }, { kind: "Frenzy" }, { kind: "Evasive" }];
    const plan = keywordFxPlan({ keywords: beside, canAct: true, armor: 0 });
    expect(plan.map((entry) => [entry.kind, entry.motion])).toEqual([
      ["Frenzy", "on"],
      ["Evasive", "on"],
    ]);
    expect(treatedKinds({ keywords: beside, canAct: true, armor: 0 })).toEqual(["Frenzy", "Evasive"]);
    const chips: Keyword[] = [{ kind: "GIGA" }, { kind: "Poisonous" }, { kind: "Lifesteal" }, { kind: "Windfury" }];
    expect(keywordChips(chips, 0)).toEqual({ shown: [{ kind: "Poisonous" }, { kind: "Lifesteal" }, { kind: "Windfury" }], folded: [] });
    const cf = renderUnit({ keywords: chips });
    expect(cf.querySelector(".cf-kw-more")).toBeNull();
    expect(cf.querySelectorAll(".keywords > [data-keyword]")).toHaveLength(chips.length);
    expect(cf.querySelector('.keywords > [data-keyword="GIGA"]')?.getAttribute("data-chip")).toBe("hidden");
  });
});

describe("R8394000 the Death and Durability icons are marks apart from the keyword chips", () => {
  const THREE: Keyword[] = [{ kind: "Rush" }, { kind: "Lifesteal" }, { kind: "Windfury" }];
  const visibleChips = (cf: HTMLElement): HTMLElement[] => [...cf.querySelectorAll<HTMLElement>(".keywords > [data-keyword]:not([data-chip='hidden'])")];
  const mark = (cf: HTMLElement, kind: "death" | "durability"): HTMLElement | null => cf.querySelector<HTMLElement>(`.board-marks > [data-mark="${kind}"]`);

  it("R8394000 a unit whose view says it has a Death ability shows the Death icon, and one without shows none", () => {
    const withDeath = mark(renderUnit({ hasDeath: true }), "death");
    expect(withDeath?.getAttribute("aria-label")).toBe("Death");
    expect(withDeath?.getAttribute("title")).toBe("Death");
    expect(mark(renderUnit({}), "death")).toBeNull();
  });

  it("R8394000 the Death icon follows the view's flag alone, never a guess from the card's text", () => {
    // A card that prints Death text, its view saying the unit has lost the ability (Vanilla, R115): no icon.
    const cf = renderUnit({ vanilla: true, keywords: [] });
    expect(mark(cf, "death")).toBeNull();
    expect(cf.querySelector(".board-marks")).toBeNull();
  });

  it("R8394000 three on-field keywords and a Death ability show all three chips, no +n, and the Death icon", () => {
    const cf = renderUnit({ keywords: THREE, hasDeath: true });
    expect(visibleChips(cf)).toHaveLength(3);
    expect(cf.querySelector(".cf-kw-more")).toBeNull();
    expect(mark(cf, "death")).not.toBeNull();
    expect(cf.querySelector(".keywords [data-mark]")).toBeNull();
  });

  it("R8394000 Durability is no chip: it reads the count left, 3, then 2, then 0, and keeps its hidden badge", () => {
    expect(keywordChips([{ kind: "Durability", n: 3 }], 0)).toEqual({ shown: [], folded: [] });
    for (const left of [3, 2, 0]) {
      const cf = renderUnit({ keywords: [{ kind: "Durability", n: left }] });
      const icon = mark(cf, "durability");
      expect(icon?.getAttribute("data-n")).toBe(String(left));
      expect(icon?.textContent).toContain(String(left));
      expect(icon?.getAttribute("aria-label")).toBe(`Durability ${left}`);
      expect(icon?.getAttribute("title")).toBe(`Durability ${left}`);
      expect(visibleChips(cf)).toHaveLength(0);
      expect(cf.querySelector(".keywords > [data-keyword='Durability']")?.getAttribute("data-chip")).toBe("hidden");
    }
  });

  it("R8394000 Durability beside three other on-field keywords leaves the three chips and no +n", () => {
    const keywords: Keyword[] = [...THREE, { kind: "Durability", n: 3 }];
    expect(keywordChips(keywords, 0).folded).toEqual([]);
    const cf = renderUnit({ keywords, hasDeath: true });
    expect(visibleChips(cf).map((chip) => chip.getAttribute("data-keyword")).sort()).toEqual(["Lifesteal", "Rush", "Windfury"]);
    expect(cf.querySelector(".cf-kw-more")).toBeNull();
    expect(mark(cf, "durability")?.getAttribute("data-n")).toBe("3");
    expect(mark(cf, "death")).not.toBeNull();
  });

  it("R9491000 the Death icon is drawn outside the clipped face and Durability inside it", () => {
    const cf = renderUnit({ keywords: [{ kind: "Durability", n: 2 }], hasDeath: true });
    expect(mark(cf, "death")?.closest(".cf-scale")).toBeNull();
    expect(mark(cf, "death")?.closest(".cf")).toBe(cf);
    expect(mark(cf, "durability")?.closest(".cf-scale")).not.toBeNull();
    expect(cf.getAttribute("data-death-mark")).toBe("true");
    cleanup();
    expect(renderUnit({}).getAttribute("data-death-mark")).toBeNull();
  });

  it("R9491000 a dying unit's card still clips its burn", () => {
    // Read from the sheet: jsdom applies none of board.css. The one rule that opens a Death unit's card leaves a destroyed one out.
    const sheet = readSheet("src/game/board.css").replace(/\/\*[\s\S]*?\*\//g, "");
    const opened = sheet
      .split("}")
      .map((rule) => rule.split("{"))
      .filter((parts) => parts.at(-2)?.includes("data-death-mark") === true && /overflow-y:\s*visible/.test(parts.at(-1) ?? ""))
      .map((parts) => (parts.at(-2) ?? "").trim());
    expect(opened).toEqual(['.card[data-death-mark]:not([data-animating="destroyed"])']);
  });

  it("R8394000 a face-up backrow card with Durability wears the Durability icon with its count left, and its hand card none", () => {
    const defId = "core-020";
    const source = { defId, def: CATALOG[defId], radiant: false, live: { attack: 0, health: 0, maxHealth: 0, keywords: [{ kind: "Durability", n: 2 }] as Keyword[] } };
    const { container } = render(<CardFace face={faceModel(source)} layout="compact" onBoard />);
    expect(container.querySelector('.board-marks > [data-mark="durability"]')?.getAttribute("data-n")).toBe("2");
    cleanup();
    const inHand = render(<CardFace face={faceModel(source)} layout="compact" />);
    expect(inHand.container.querySelector(".board-marks")).toBeNull();
    cleanup();
    const full = render(<CardFace face={faceModel(source)} />);
    expect(full.container.querySelector(".board-marks")).toBeNull();
  });
});

describe("R9659001 the attacks left on a Unit with more than one a turn", () => {
  const attacksMark = (cf: HTMLElement): HTMLElement | null => cf.querySelector<HTMLElement>('.board-marks > [data-mark="attacks"]');

  it("R9659001 the mark counts the attacks left of those the view sends, down to none", () => {
    for (const left of [6, 1, 0]) {
      const mark = attacksMark(renderUnit({ attacks: { left, of: 6 } }));
      expect(mark?.getAttribute("data-n")).toBe(String(left));
      expect(mark?.textContent).toBe(String(left));
      expect(mark?.getAttribute("aria-label")).toBe(`Attacks left: ${String(left)} of 6`);
      expect(mark?.getAttribute("title")).toBe(`Attacks left: ${String(left)} of 6`);
      cleanup();
    }
  });

  it("R9659001 a Unit the view sends no count for wears no mark, Windfury or not", () => {
    expect(renderUnit({}).querySelector(".board-marks")).toBeNull();
    cleanup();
    expect(attacksMark(renderUnit({ keywords: [{ kind: "Windfury" }] }))).toBeNull();
  });

  it("R9659001 it stands beside Durability, which keeps its corner, and never counts as a chip", () => {
    const cf = renderUnit({ keywords: [{ kind: "Windfury" }, { kind: "Durability", n: 3 }], attacks: { left: 2, of: 2 } });
    expect([...cf.querySelectorAll(".board-marks > [data-mark]")].map((mark) => mark.getAttribute("data-mark"))).toEqual(["durability", "attacks"]);
    expect(cf.querySelector(".keywords [data-mark]")).toBeNull();
  });
});
