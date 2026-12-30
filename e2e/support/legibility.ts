// The legibility watcher (#8518): opens a recorded clip on `/replays`, steps forward once under a virtual
// clock, and records only what a viewer could see (which cards and names are on screen, unfaded and on
// top, which targets are marked, which links are drawn). It reads no engine state and no hidden element;
// apps/web/src/perf/legibility.ts judges what it records.

import { MAX_SAMPLES, OPACITY_FLOOR, SAMPLE_MS } from "../../apps/web/src/perf/legibility.ts";
import type { Link, Mark, Ref, Sample, Timeline, TrueEvent } from "../../apps/web/src/perf/legibility.ts";
import { routes } from "./config.ts";
import {
  ANIMATING,
  FX_DOM,
  REPLAY_BACK_STEP,
  REPLAY_FORWARD_STEP,
  REPLAY_PLAYER,
  REPLAYS_OPEN_FILE,
  SHOWCASE,
  SHOWCASE_CAPTION,
  SHOWCASE_CAST_BY,
  SHOWCASE_FACE,
  heroId,
  ts,
} from "./testids.ts";
import { installVirtualClock, type VirtualClock } from "./virtualClock.ts";

/** What `cy.task("legibilityClip", name)` answers: a clip's replay file and true tree. */
export type LegibilityClip = { name: string; seed: number; step: number; replay: unknown; tree: TrueEvent[] };

/** Samples with nothing animating or on show before the clip is over. */
const QUIET_SAMPLES = 20;
/** How many times one sample lets ended animations start others before it is taken. */
const SYNC_ROUNDS = 3;
/** The most real time the warm-up step takes to play out. */
const PLAY_OUT_TIMEOUT_MS = 90_000;
/** The most real time a recording takes before the spec fails. */
const RECORD_TIMEOUT_MS = 180_000;
/** The clock the page's `onBeforeLoad` installs, per window. */
const clocks = new WeakMap<Window, VirtualClock>();

const NAME_TAGS = ".card-name, .cf-hand-name, .fx-takeover-signature, .fx-anomalyTitle-name, .fx-dom [data-text]";
/** The particle layers: their pixels name nothing, so they count as neither link nor cover. */
const EFFECT_CANVASES = ".fx-canvas, .aura-canvas";
const BUSY = `${ANIMATING}, ${ts(SHOWCASE)}`;

/** `element`'s opacity with every ancestor's multiplied in, kept in `seen` for one sample. */
function opacityOf(win: Window, element: Element, seen: Map<Element, number>): number {
  const known = seen.get(element);
  if (known !== undefined) return known;
  const style = win.getComputedStyle(element);
  const above = element.parentElement === null ? 1 : opacityOf(win, element.parentElement, seen);
  const opacity = style.visibility === "hidden" ? 0 : above * Number(style.opacity);
  seen.set(element, opacity);
  return opacity;
}

/** The alpha of a computed color: `rgba(…, a)` and `… / a)` carry one, any other is opaque. */
function alphaOf(color: string): number {
  if (color === "transparent") return 0;
  const written = /\/\s*([\d.]+)\)$/.exec(color) ?? /^rgba\((?:[^,]+,){3}\s*([\d.]+)\)$/.exec(color);
  return written === null ? 1 : Number(written[1]);
}

/** How solid a layer paints: a picture or a drawing wholly, else its background. */
function paintAlpha(win: Window, element: Element): number {
  const tag = element.tagName.toLowerCase();
  if (tag === "img" || tag === "canvas" || tag === "video" || element.closest("svg") !== null) return 1;
  const style = win.getComputedStyle(element);
  return style.backgroundImage === "none" ? alphaOf(style.backgroundColor) : 1;
}

/** Whether a layer hides what is under it: it paints a picture, a drawing or a background over the floor. */
function paints(win: Window, element: Element, seen: Map<Element, number>): boolean {
  if (element.matches(EFFECT_CANVASES)) return false;
  const alpha = paintAlpha(win, element);
  return alpha > 0 && alpha * opacityOf(win, element, seen) >= OPACITY_FLOOR;
}

/** On screen, over the opacity floor, and the thing under its own center (click-through layers counted). */
function visible(win: Window, element: Element, seen: Map<Element, number>): boolean {
  const box = element.getBoundingClientRect();
  if (box.width < 2 || box.height < 2) return false;
  const x = box.left + box.width / 2;
  const y = box.top + box.height / 2;
  if (x < 0 || y < 0 || x >= win.innerWidth || y >= win.innerHeight) return false;
  if (opacityOf(win, element, seen) < OPACITY_FLOOR) return false;
  for (const hit of win.document.elementsFromPoint(x, y)) {
    if (element.contains(hit)) return true;
    if (paints(win, hit, seen)) return false;
  }
  return false;
}

const textOf = (element: Element | null | undefined): string | null => {
  const text = element?.getAttribute("data-text") ?? element?.textContent ?? "";
  return text.trim() === "" ? null : text.trim();
};

const nameIn = (element: Element): string | null => textOf(element.querySelector(".card-name, .cf-hand-name"));

/** Turns pointer events on for every layer, so hit testing sees the click-through ones; returns the undo. */
function forcePointerEvents(doc: Document): () => void {
  const force = doc.createElement("style");
  force.textContent = "*, *::before, *::after { pointer-events: auto !important; }";
  doc.head.appendChild(force);
  return () => force.remove();
}

/** One sample at virtual time `t`, the page's pointer events already forced on (`forcePointerEvents`). */
function sample(win: Window, t: number): Sample {
  const doc = win.document;
    const opacity = new Map<Element, number>();
    const seen = (element: Element): boolean => visible(win, element, opacity);
    const faces = new Map<string, Ref>();
    const see = (ref: Ref): void => {
      faces.set(`${ref.testid ?? ""}|${ref.name ?? ""}`, ref);
    };
    const all = (selector: string): Element[] => [...doc.querySelectorAll(selector)];
    for (const card of all(".card[data-testid][data-def-id]")) {
      if (seen(card)) see({ testid: card.getAttribute("data-testid"), name: nameIn(card) });
    }
    for (const side of ["you", "opponent"] as const) {
      const hero = doc.querySelector(ts(heroId(side)));
      if (hero !== null && seen(hero)) see({ testid: heroId(side), name: null });
    }
    for (const tag of all(NAME_TAGS)) {
      const name = textOf(tag);
      if (name !== null && seen(tag)) {
        see({ testid: tag.closest(".card[data-testid]")?.getAttribute("data-testid") ?? null, name });
      }
    }

    const links: Link[] = [];
    const face = doc.querySelector(ts(SHOWCASE_FACE));
    const shown = face !== null && seen(face) ? { testid: null, name: nameIn(face) } : null;
    if (shown !== null) see(shown);
    const caption = doc.querySelector(ts(SHOWCASE_CAPTION));
    const said = textOf(caption);
    if (caption !== null && said?.startsWith(SHOWCASE_CAST_BY) === true && seen(caption)) {
      const by: Ref = { testid: null, name: said.slice(SHOWCASE_CAST_BY.length) };
      see(by);
      if (shown !== null) links.push({ from: by, to: shown });
    }
    // The link part 3 draws to: both ends' test ids on any visible element.
    const refAt = (id: string): Ref => {
      const end = doc.querySelector(ts(id));
      return { testid: id, name: end === null ? null : nameIn(end) };
    };
    // A link that prints its cause's name (`data-text`) is read by that name alone: its `from` test id is
    // not what the viewer read.
    for (const drawn of all("[data-link-from][data-link-to]")) {
      if (!seen(drawn)) continue;
      const printed = drawn.getAttribute("data-text")?.trim() ?? "";
      links.push({
        from: printed === "" ? refAt(drawn.getAttribute("data-link-from") ?? "") : { testid: null, name: printed },
        to: refAt(drawn.getAttribute("data-link-to") ?? ""),
      });
    }

    const marks: Mark[] = [];
    for (const marked of all(ANIMATING)) {
      const testid = marked.closest("[data-testid]")?.getAttribute("data-testid");
      if (testid != null && seen(marked)) marks.push({ testid, cue: marked.getAttribute("data-animating") ?? "" });
    }
    return { t, faces: [...faces.values()], marks, links };
}

/** One sample on its own. */
export function sampleVisible(win: Window, t: number): Sample {
  const undo = forcePointerEvents(win.document);
  try {
    return sample(win, t);
  } finally {
    undo();
  }
}

async function record(win: Window, watch?: (win: Window, t: number) => void): Promise<Timeline> {
  const clock = clocks.get(win);
  if (clock === undefined) throw new Error("the page has no virtual clock");
  let cued = false;
  const observer = new MutationObserver((changes) => {
    cued ||= changes.some((change) => {
      if (change.type === "attributes") return true;
      const at = change.target instanceof Element ? change.target : change.target.parentElement;
      if (at?.closest(ts(FX_DOM)) != null) return true;
      return [...change.addedNodes, ...change.removedNodes].some(
        (node) => node instanceof Element && node.getAttribute("data-testid") === SHOWCASE,
      );
    });
  });
  clock.freeze();
  observer.observe(win.document.body, {
    subtree: true,
    childList: true,
    attributes: true,
    attributeFilter: ["data-animating"],
  });
  const timeline: Timeline = [];
  const undo = forcePointerEvents(win.document);
  const take = async (): Promise<void> => {
    await clock.settle(cued);
    // An animation that ended fires its events on a real frame, which may start others; the last sync
    // places those too, and nothing yields between it and the sample.
    for (let round = 0; round < SYNC_ROUNDS && clock.syncAnimations() > 0; round += 1) await clock.settle(true);
    clock.syncAnimations();
    cued = false;
    if (timeline.length >= MAX_SAMPLES) {
      throw new Error(`still animating after ${String(MAX_SAMPLES)} samples, ${String(clock.now())} virtual ms`);
    }
    timeline.push(sample(win, Math.round(clock.now())));
    watch?.(win, Math.round(clock.now()));
  };
  try {
    const forward = win.document.querySelector<HTMLElement>(ts(REPLAY_FORWARD_STEP));
    if (forward === null) throw new Error("the replay has no forward button");
    forward.click();
    await take();
    let next = SAMPLE_MS;
    let quiet = 0;
    while (quiet < QUIET_SAMPLES) {
      // Each cue's start and end is sampled as it happens, and every SAMPLE_MS between.
      await clock.runTo(next, async () => {
        if (cued) await take();
      });
      await take();
      next += SAMPLE_MS;
      quiet = win.document.querySelector(BUSY) === null ? quiet + 1 : 0;
    }
  } finally {
    observer.disconnect();
    undo();
  }
  return timeline;
}

/** Waits for the board at `step` with nothing playing and every image and font in. */
function quietAt(step: number): void {
  cy.get(`${ts(REPLAY_PLAYER)}[data-step="${String(step)}"]`).should("exist");
  cy.get("body", { timeout: PLAY_OUT_TIMEOUT_MS }).should((body) => {
    expect(body.find(BUSY).length, "nothing animating").to.equal(0);
  });
  cy.window().then((win) => win.document.fonts.ready);
  cy.document().should((doc) => {
    const loading = [...doc.images].filter((image) => !image.complete);
    expect(loading.length, "images still loading").to.equal(0);
  });
}

/**
 * Opens `clip` on `/replays` at its first step. One forward step is begun and taken back first, so the
 * chunks, fonts and art a step needs are in before time is stopped. `stored` is what the browser's storage holds
 * before the client loads: a viewer's settings.
 */
export function openClip(clip: LegibilityClip, stored: Readonly<Record<string, unknown>> = {}): void {
  cy.visit(routes.replays(), {
    onBeforeLoad: (win) => {
      for (const [key, value] of Object.entries(stored)) win.localStorage.setItem(key, JSON.stringify(value));
      clocks.set(win, installVirtualClock(win));
    },
  });
  cy.get(ts(REPLAYS_OPEN_FILE)).should("not.be.disabled");
  cy.get(ts(REPLAYS_OPEN_FILE)).selectFile(
    { contents: Cypress.Buffer.from(JSON.stringify(clip.replay)), fileName: `${clip.name}.json`, mimeType: "application/json" },
    { force: true },
  );
  quietAt(0);
  cy.get(ts(REPLAY_FORWARD_STEP)).click();
  cy.get(`${ts(REPLAY_PLAYER)}[data-step="1"]`).should("exist");
  cy.get(ts(REPLAY_BACK_STEP)).click();
  quietAt(0);
}

/** Steps the open clip forward under the virtual clock and yields what a viewer saw; `watch` looks at the page at each sample too. */
export function recordStep(watch?: (win: Window, t: number) => void): Cypress.Chainable<Timeline> {
  return cy.window().then({ timeout: RECORD_TIMEOUT_MS }, (win) => record(win, watch));
}
