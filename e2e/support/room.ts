// R9598000: whether a screen's words have room. A screen is read in English and again in the stretched language
// (apps/web/src/test/stretched.ts), and what the second reading finds and the first does not is what the longer words broke:
// some text is cut in English too, by design (a deck's name, a card's rules on the board).

import sentences from "../../apps/web/src/i18n/zh-CN.json";
import { CARD_TABLES } from "../../apps/web/src/cards/chinese.ts";
import { getLocale } from "../../apps/web/src/i18n/i18n.ts";
import { stretch } from "../../apps/web/src/test/stretched.ts";

/** Past a clip's edge, in CSS pixels, before a text counts as cut: a rounded box and a letter's side bearing pass. */
const CUT_SLACK_PX = 1.5;
/** How far a line's box may stand past a clip above and below, over its font size: a line set tight keeps its ink inside. */
const LINE_SLACK_EM = 0.35;
/** How much of two texts' boxes must cross before they count as one over the other. */
const CROSS_PX = 3;
/** A box this small holds words for a screen reader alone. */
const HIDDEN_BOX_PX = 2;
/** The controls whose words must stay inside them. */
const CONTROLS = 'button, [role="tab"], a[class*="button"], select';
/** What a native picker's arrow takes of its width. */
const SELECT_ARROW_PX = 16;
/** The words of a failure, cut to a length one line holds. */
const WORDS_MAX = 40;

type Box = { left: number; top: number; right: number; bottom: number };
type Text = { element: Element; box: Box; size: number; words: string };

function nameOf(element: Element): string {
  const at = element.closest("[data-testid]");
  const own = `${element.tagName.toLowerCase()}${[...element.classList].map((name) => `.${name}`).join("")}`;
  // A card's or a deck's id in a test id is one of many alike.
  return `${at === null ? "" : `[${(at.getAttribute("data-testid") ?? "").replace(/\b[a-z]{1,20}-\d{3}.*$|\d+/, "#")}] `}${own}`;
}

function textsIn(root: Element): Text[] {
  const doc = root.ownerDocument;
  const found = new Map<Element, Text>();
  const walker = doc.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
    const element = node.parentElement;
    const words = (node.textContent ?? "").trim();
    if (element === null || words === "" || element.closest("option, script, style, svg") !== null) continue;
    if (!element.checkVisibility({ opacityProperty: true, visibilityProperty: true, contentVisibilityAuto: true })) continue;
    const range = doc.createRange();
    range.selectNodeContents(node);
    const rect = range.getBoundingClientRect();
    if (rect.width === 0 || rect.height === 0) continue;
    const known = found.get(element);
    const box = known?.box ?? { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom };
    found.set(element, {
      element,
      box: {
        left: Math.min(box.left, rect.left),
        top: Math.min(box.top, rect.top),
        right: Math.max(box.right, rect.right),
        bottom: Math.max(box.bottom, rect.bottom),
      },
      size: Number.parseFloat(getComputedStyle(element).fontSize),
      words: known === undefined ? words : `${known.words} ${words}`,
    });
  }
  return [...found.values()];
}

/** What cuts `text`: the nearest box over it that hides what passes its edge; "hidden" for words only a screen reader reads. */
function cutBy(text: Text, window: Window): Element | "hidden" | null {
  let cut: Element | null = null;
  let acrossScrolls = false;
  let downScrolls = false;
  for (let up: Element | null = text.element; up !== null; up = up.parentElement) {
    const style = window.getComputedStyle(up);
    const box = up.getBoundingClientRect();
    if (style.display !== "contents" && (box.width <= HIDDEN_BOX_PX || box.height <= HIDDEN_BOX_PX)) return "hidden";
    if (style.display === "inline" || style.display === "contents") continue;
    const across = text.box.right > box.right + CUT_SLACK_PX || text.box.left < box.left - CUT_SLACK_PX;
    const line = Math.max(CUT_SLACK_PX, text.size * LINE_SLACK_EM);
    const down = text.box.bottom > box.bottom + line || text.box.top < box.top - line;
    const hides = (overflow: string): boolean => overflow === "hidden" || overflow === "clip";
    if (cut === null && ((across && !acrossScrolls && hides(style.overflowX)) || (down && !downScrolls && hides(style.overflowY)))) cut = up;
    acrossScrolls ||= style.overflowX === "auto" || style.overflowX === "scroll";
    downScrolls ||= style.overflowY === "auto" || style.overflowY === "scroll";
  }
  return cut;
}

/**
 * The rules of a face that prints less than its text, which the card's preview prints whole (R1017000): they end in "…", and
 * do so too in a language with no words of its own for the face's short form (R3941001).
 */
const ENDS_IN_DOTS = '.card-text[data-less="true"][data-clamped="true"]';

function cross(a: Box, b: Box): boolean {
  return (
    Math.min(a.right, b.right) - Math.max(a.left, b.left) > CROSS_PX && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > CROSS_PX
  );
}

/** Whether a box that scrolls holds `text` out of view: it stands where other words are drawn, and shows none of its own. */
function scrolledOut(text: Text, window: Window): boolean {
  for (let up = text.element.parentElement; up !== null; up = up.parentElement) {
    const style = window.getComputedStyle(up);
    if (!/auto|scroll/.test(`${style.overflowX} ${style.overflowY}`)) continue;
    const box = up.getBoundingClientRect();
    if (text.box.bottom > box.bottom + 1 || text.box.top < box.top - 1 || text.box.left > box.right || text.box.right < box.left) return true;
  }
  return false;
}

/** A line's box is taller than its letters: this much of the font's size comes off its top and its bottom. */
function ink({ box, size }: Text): Box {
  const spare = size * 0.2;
  return { left: box.left, right: box.right, top: box.top + spare, bottom: box.bottom - spare };
}

/**
 * The pickers whose picked option is wider than their room, which no box says. A search field's placeholder is left out: it
 * is a hint, cut on a phone in English too, and the field's own name is whole.
 */
function shortPickers(root: Element, window: Window): { element: Element; words: string }[] {
  const pen = root.ownerDocument.createElement("canvas").getContext("2d");
  if (pen === null) throw new Error("no canvas to measure words with");
  return [...root.querySelectorAll("select")].flatMap((element) => {
    const words = element.selectedOptions[0]?.textContent ?? "";
    if (!element.checkVisibility({ visibilityProperty: true })) return [];
    const style = window.getComputedStyle(element);
    pen.font = `${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
    const arrow = style.appearance === "none" ? 0 : SELECT_ARROW_PX;
    const room = element.clientWidth - Number.parseFloat(style.paddingLeft) - Number.parseFloat(style.paddingRight) - arrow;
    return pen.measureText(words).width > room + CUT_SLACK_PX ? [{ element, words }] : [];
  });
}

/**
 * Every way the words under `root` lack room, each by a key that is the same in every language: cut off by a box, past the
 * edge of their button, off the window's side, or over other words.
 */
export function roomProblems(root: Element): Map<string, string> {
  const window = root.ownerDocument.defaultView;
  if (window === null) throw new Error("the screen is in no window");
  const problems = new Map<string, string>();
  const add = (key: string, words: string): void => {
    if (!problems.has(key)) problems.set(key, `${key}: "${words.slice(0, WORDS_MAX)}"`);
  };
  for (const { element, words } of shortPickers(root, window)) add(`cut ${nameOf(element)}`, words);
  const shown: Text[] = [];
  for (const text of textsIn(root)) {
    const cut = cutBy(text, window);
    if (cut === "hidden") continue;
    if (cut !== null) {
      if (cut.matches(ENDS_IN_DOTS)) continue;
      add(`cut ${nameOf(text.element)}`, text.words);
      continue;
    }
    if (!scrolledOut(text, window)) shown.push(text);
    const control = text.element.closest(CONTROLS)?.getBoundingClientRect();
    if (control !== undefined && (text.box.right > control.right + CUT_SLACK_PX || text.box.left < control.left - CUT_SLACK_PX)) {
      add(`spills ${nameOf(text.element)}`, text.words);
    }
  }
  for (const [at, a] of shown.entries()) {
    for (const b of shown.slice(at + 1)) {
      if (!cross(ink(a), ink(b)) || a.element.contains(b.element) || b.element.contains(a.element)) continue;
      add(`over ${nameOf(a.element)} + ${nameOf(b.element)}`, `${a.words}" + "${b.words}`);
    }
  }
  return problems;
}

/** Whether `element` is in the rules of a card the language in force has no words for, which read in English (R9596000). */
function owedNothing(element: Element): boolean {
  const id = element.closest(".card-text")?.closest("[data-card]")?.getAttribute("data-card") ?? "";
  const words = CARD_TABLES[getLocale()]?.cards[id];
  return id !== "" && words?.base === undefined && words?.radiant === undefined;
}

/** The sentences `root` still shows in English: a screen that never took the language up would have room for anything. */
function unspoken(root: Element, untranslated: (words: string) => boolean): string[] {
  return textsIn(root)
    .filter(({ element }) => !owedNothing(element))
    .map(({ words }) => words)
    .filter((words) => Object.hasOwn(sentences, words) && untranslated(words));
}

const formsOf = (entry: string | { readonly other: string }): string[] => (typeof entry === "string" ? [entry] : Object.values(entry));

/**
 * Tells an English sentence left as it was from a word the language spells the same way: French's "Sort" is a Spell,
 * "Exile" its verb. `dictionary` and `terms` are the two files the language ships.
 */
export function unsaidIn(
  dictionary: Readonly<Record<string, string | { readonly other: string }>>,
  terms: { readonly types: Readonly<Record<string, string>>; readonly spellings: Readonly<Record<string, readonly string[]>> },
): (words: string) => boolean {
  const said: ReadonlySet<string> = new Set([
    ...Object.values(dictionary).flatMap(formsOf),
    ...Object.values(terms.types),
    ...Object.values(terms.spellings).flat(),
  ]);
  return (words) => !said.has(words);
}

/** What `now` holds that `before` does not, a line each. */
export function newProblems(before: ReadonlyMap<string, string>, now: ReadonlyMap<string, string>): string[] {
  return [...now].filter(([key]) => !before.has(key)).map(([, line]) => line);
}

/** How many frames in a row must read alike before a screen counts as settled: the fits and the late boxes have run. */
const STILL_FRAMES = 6;
/** The most frames waited for that: a screen that never settles is measured as it is. */
const FRAMES_MAX = 240;

async function settledProblems(selector: string, doc: Document): Promise<Map<string, string>> {
  const window = doc.defaultView;
  if (window === null) throw new Error("the screen is in no window");
  await doc.fonts.ready;
  let last = "";
  let still = 0;
  let read = new Map<string, string>();
  for (let frame = 0; frame < FRAMES_MAX && still < STILL_FRAMES; frame += 1) {
    await new Promise((done) => {
      window.requestAnimationFrame(done);
    });
    const root = doc.querySelector(selector);
    if (root === null) continue;
    read = roomProblems(root);
    const keys = [...read.keys()].join("\n");
    still = keys === last ? still + 1 : 0;
    last = keys;
  }
  return read;
}

/**
 * That `selector`, drawn in English, has as much room for its words once `speak` puts the stretched language in force, or
 * a real one, in which `untranslated` tells an English sentence left as it was.
 */
export function expectRoomInStretched(
  selector: string,
  speak: () => Promise<void>,
  untranslated: (words: string) => boolean = (words) => stretch(words) !== words,
): void {
  cy.get(selector).should("be.visible");
  cy.document().then(async (doc) => {
    const before = await settledProblems(selector, doc);
    await speak();
    const problems = newProblems(before, await settledProblems(selector, doc));
    const root = doc.querySelector(selector);
    expect(root === null ? ["the screen itself"] : unspoken(root, untranslated), `what ${selector} still says in English`).to.deep.eq([]);
    expect(problems.join("\n"), `what ${selector} has no room for`).to.eq("");
  });
}
