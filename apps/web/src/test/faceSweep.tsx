// The one sweep over every catalog face (issue #8959): cards/faceSweep1.test.tsx and faceSweep2.test.tsx draw each
// card once between them, base and Radiant, and hold every whole-catalog rule of a face on that one drawing: the
// markup a face may carry (B12), bold terms and the words reading back (B10), the name tier (B15), the set mark
// (R503), no placeholder (R386), references (R279) and Radiant marks (R277). A new rule for every face joins
// `drawFace` here rather than draw the catalog again. Full art is off, so every face prints its words (R1017001).

import { cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, expect } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { GLITCH_DEF_ID } from "@jackioh/engine/config";
import { fillParams, type CardDef } from "@jackioh/shared";

import { CardFace, faceText } from "../cards/CardFace.tsx";
import { flushFits, nameTier } from "../cards/fit.ts";
import { Extended } from "../cards/inspect/Extended.tsx";
import { faceModel, type RichText } from "../cards/model.ts";
import { CardDefsProvider } from "../cards/refContext.tsx";
import { RulesText } from "../cards/RulesText.tsx";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../cards/settings.ts";
import { __resetSettingsForTests } from "../settings/store.ts";
import type { Span } from "../wire/generated/Span.ts";
import { def } from "./catalog.ts";
import { findRefs, markedText, radiantMarks, termsIn } from "./faceData.ts";
import { withoutHeroicOptions } from "./heroicText.ts";
import { FACES_PER_TEST, SWEEP_FILES } from "./lookSweep.tsx";

const XHTML = "http://www.w3.org/1999/xhtml";

/**
 * Everything B12 and the "Forbidden inside a face" list rule out. A face must sit inside a `<button>`,
 * so its HTML is span, strong and img only; the Surface gives the icons as "aria-hidden SVG, no <text>".
 */
export function faceProblems(cf: Element): string[] {
  const problems: string[] = [];
  for (const el of [cf, ...cf.querySelectorAll("*")]) {
    const tag = el.tagName.toLowerCase();
    const label = `<${tag} class="${el.getAttribute("class") ?? ""}">`;
    if (el.namespaceURI === XHTML) {
      if (!["span", "strong", "img"].includes(tag)) problems.push(`${label} is not span, strong or img`);
    } else {
      const svg = el.closest("svg");
      if (svg === null || svg.getAttribute("aria-hidden") !== "true") problems.push(`${label} is outside an aria-hidden svg`);
      if (tag === "text" || tag === "title") problems.push(`${label} is SVG text`);
    }
    for (const attribute of ["data-attack", "data-health", "data-keyword", "data-testid"]) {
      if (el.hasAttribute(attribute)) problems.push(`${label} carries ${attribute}`);
    }
    if (el.classList.contains("card")) problems.push(`${label} carries the card class token`);
    const style = (el as HTMLElement).style as CSSStyleDeclaration | undefined;
    if (style !== undefined && (style.width !== "" || style.minWidth !== "")) {
      problems.push(`${label} has an inline width or min-width`);
    }
  }
  return problems;
}

/** R503: the face's one set mark; `at` names the face where a caller draws many. */
export function setMark(cf: HTMLElement, at?: string): HTMLElement {
  const marks = cf.querySelectorAll<HTMLElement>(".cf-set");
  expect(marks, at).toHaveLength(1);
  const mark = marks[0];
  if (mark === undefined) throw new Error("no .cf-set");
  return mark;
}

/** The runs of marked text in `root`, in reading order: consecutive text inside a `.cf-mark` is one run. */
function markedStretches(root: Element): string[] {
  const out: string[] = [];
  let current: string | null = null;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
    const marked = node.parentElement?.closest(".cf-mark") !== null;
    if (marked) current = (current ?? "") + (node.textContent ?? "");
    else if (current !== null && (node.textContent ?? "") !== "") {
      out.push(current);
      current = null;
    }
  }
  if (current !== null) out.push(current);
  return out;
}

/** The glossary ids of the terms `selector` finds bold in `root`, each once, in reading order. */
function boldTerms(root: Element, selector: string): (string | null)[] {
  return [...new Set([...root.querySelectorAll(selector)].map((term) => term.getAttribute("data-term")))];
}

/** The glossary ids of the keyword spans outside every card's name: a term inside a name is not bold (R279). */
function termsOutsideNames(spans: readonly Span[]): string[] {
  return spans.flatMap((span): string[] => {
    if (span.kind === "keyword") return [span.entry.id];
    return span.kind === "mark" ? termsOutsideNames(span.children) : [];
  });
}

/** B10 (#85): every term the printed words name is bold, the face's keywords among them. */
function expectTermsBold(drawn: (string | null)[], shown: RichText, card: CardDef, radiant: boolean, at: string): void {
  expect(drawn, at).toEqual(termsIn(shown.full));
  for (const keyword of (radiant ? card.radiant : card.base).keywords) expect(drawn, `${at} ${keyword.kind}`).toContain(keyword.kind);
}

/** Every face this file has drawn, so that none is drawn twice. */
const DRAWN = new Set<string>();

/** Mounts the one face inside the catalog, holds every face rule on it and unmounts it. */
function drawFace(card: CardDef, radiant: boolean): void {
  const at = `${card.id} ${radiant ? "Radiant" : "base"}`;
  if (DRAWN.has(at)) throw new Error(`drawn twice: ${at}`);
  DRAWN.add(at);
  const model = faceModel({ defId: card.id, def: card, radiant });
  // The words the face prints: its short form where it has one (#1017).
  const { shown } = faceText(model);
  const { container } = render(
    <CardDefsProvider defs={CATALOG}>
      <CardFace face={model} layout="full" />
    </CardDefsProvider>,
  );
  flushFits();
  const cf = container.querySelector<HTMLElement>(".cf");
  if (cf === null) throw new Error(`no face for ${at}`);
  expect(container.firstElementChild, at).toBe(cf);

  // B12: only span, strong and img, and nothing a face may not carry.
  expect(faceProblems(cf), at).toEqual([]);
  // B15: the name's length tier.
  expect(cf.getAttribute("data-name-tier"), at).toBe(nameTier(card.name));
  // R503: one mark, its own set's. Glitch is blank, set mark and all (glitch.test.tsx).
  if (card.id !== GLITCH_DEF_ID) expect(setMark(cf, at).getAttribute("data-set"), at).toBe(card.set);
  // R386: every `{key}` number is filled in.
  expect(container.textContent, at).not.toContain("{");

  // B10: the words read back unchanged, and the face's catalog text fills its `{key}` numbers in with its printed
  // values (B3.4 rule 5).
  const printed = fillParams(card, radiant ? "radiant" : "base");
  expect(cf.querySelector(".cf-text-base")?.textContent, at).toBe(shown.full);
  expect(model.text.full, at).toBe(withoutHeroicOptions(printed));
  if (shown.unlinked === undefined) {
    expectTermsBold(boldTerms(cf, ".card-text strong.cf-term"), shown, card, radiant, at);
  } else {
    // The words name a card: inside the catalog the name is a reference, and a term inside it is not bold.
    expect(boldTerms(cf, ".card-text strong.cf-term"), at).toEqual([...new Set(termsOutsideNames(shown.spans))]);
  }

  // R279, R277: a face that prints less than its whole text has it in its extended description (#1017).
  const panel =
    shown.full === model.text.full
      ? null
      : render(
          <CardDefsProvider defs={CATALOG}>
            <Extended face={model} />
          </CardDefsProvider>,
        );
  const whole = panel?.container ?? container;
  const refs = [...whole.querySelectorAll(".cf-ref")].map((ref) => ref.getAttribute("data-ref"));
  expect(refs, at).toEqual(findRefs(printed, (card.refs ?? []).map(def)).map((match) => match.id));
  // A face on its own is not a control, and neither is its extended description.
  expect(container.querySelector(".cf-ref[tabindex]"), at).toBeNull();
  expect(whole.querySelector(".cf-ref[tabindex]"), at).toBeNull();
  if (radiant) {
    // A mark a reference's end splits ("Rush Tokens. Each": the mark runs out of the name) is one stretch of marked
    // text still, so the stretches are read off the text nodes in order. A Heroic card's marks are the ones on the
    // lines its face prints: its options' numbers are in its detail view (`withoutHeroicOptions`).
    const base = withoutHeroicOptions(fillParams(card, "base"));
    const face = withoutHeroicOptions(printed);
    expect(markedStretches(whole).join("|"), at).toBe(markedText(face, radiantMarks(base, face)).join("|"));
  } else {
    expect(cf.querySelector(".cf-mark"), at).toBeNull();
  }
  cleanup();

  // B10, where the words name a card: with no catalog to read the name is plain words, whose terms are bold (R279).
  if (shown.unlinked !== undefined) {
    // In a span as the face's rules box holds it, so B12 reads this markup too.
    const plain = render(
      <span>
        <RulesText rich={shown} />
      </span>,
    ).container;
    const box = plain.firstElementChild;
    if (box === null) throw new Error(`no words for ${at}`);
    expect(faceProblems(box), at).toEqual([]);
    expectTermsBold(boldTerms(box, "strong.cf-term"), shown, card, radiant, at);
    expect(box.textContent, at).toBe(shown.full);
    cleanup();
  }
}

export interface SweepTest {
  readonly set: string;
  readonly ids: readonly string[];
}

/** Base and Radiant. */
const FACES_PER_CARD = 2;

export function facesIn(ids: readonly string[]): number {
  return FACES_PER_CARD * ids.length;
}

/** Every drawing test: each set's cards in the catalog's order, a new test whenever one holds FACES_PER_TEST faces. */
const TESTS: readonly SweepTest[] = (() => {
  const bySet = new Map<string, string[]>();
  for (const card of Object.values(CATALOG)) bySet.set(card.set, [...(bySet.get(card.set) ?? []), card.id]);
  const cards = FACES_PER_TEST / FACES_PER_CARD;
  return [...bySet].flatMap(([set, ids]) =>
    Array.from({ length: Math.ceil(ids.length / cards) }, (_, at) => ({ set, ids: ids.slice(at * cards, (at + 1) * cards) })),
  );
})();

/** The tests file `file` (from 0) runs: a run of TESTS, each file's an equal share of the faces, to within one test. */
export function testsOfFile(file: number): readonly SweepTest[] {
  const total = TESTS.reduce((sum, test) => sum + facesIn(test.ids), 0);
  let before = 0;
  return TESTS.filter((test) => {
    const mine = Math.floor((before * SWEEP_FILES) / total) === file;
    before += facesIn(test.ids);
    return mine;
  });
}

/** Full art off and the same storage and settings before and after each drawing test. */
export function registerSweepHooks(): void {
  beforeEach(() => {
    localStorage.clear();
    writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, fullArt: false });
  });
  afterEach(() => {
    cleanup();
    writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
    localStorage.clear();
    __resetSettingsForTests();
  });
}

/** Draws each of `ids` once, base and Radiant; how many faces that was. */
export function drawSweep(ids: readonly string[]): number {
  let drawn = 0;
  for (const id of ids) {
    for (const radiant of [false, true]) {
      drawFace(def(id), radiant);
      drawn += 1;
    }
  }
  return drawn;
}
