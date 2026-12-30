// 69 — an effect chain shows each of its causes (#8519, part 3 of #8516): the recorded Radiant Jogg's Box
// (fixtures/legibility/joggs-box.json) is stepped on `/replays` under spec 64's virtual clock, and each card
// it casts must be held up in order, with its counter, long enough to read: at the default settings, with the
// effects off and under reduced motion. The seat watching may not read the first card, so that one is a back.
// A frozen clip, so no card change deals it again. No server: only `build:e2e`.

import { READABLE_MS } from "../../../apps/web/src/perf/legibility.ts";
import { openClip, recordStep, type LegibilityClip } from "../../support/legibility.ts";
import { SHOWCASE, SHOWCASE_BACK, SHOWCASE_FACE, SHOWCASE_ORDINAL, ts } from "../../support/testids.ts";

/** What the showcase held up, from when to when: a card (null for a back) and its counter. */
type Held = { defId: string | null; counter: string; from: number; to: number };
type Played = { type: string; defId?: string };
type Replay = { steps: { view: { events: Played[] } }[] };

/** The sentinel a card the seat may not read carries for its definition (R97). */
const HIDDEN = "hidden";
/** The card whose casts these are, Jogg's Box. */
const CASTER = "classicplus-047";

/** Each way a viewer may have set the game, as the browser stores it (fx/settings.ts, settings/store.ts). */
const SETTINGS: Readonly<Record<string, Readonly<Record<string, unknown>>>> = {
  "at the default settings": {},
  "with the effects off": { "jackioh.fx.v1": { speed: 1, intensity: "off", motion: "system" } },
  "under reduced motion": { "jackioh.settings": { reduceMotion: true } },
};

/** The cards the box casts in the recorded action, in order. */
function castsOf(clip: LegibilityClip): (string | null)[] {
  const events = (clip.replay as Replay).steps[1]?.view.events ?? [];
  const box = events.findIndex((event) => event.type === "cardPlayed" && event.defId === CASTER);
  return events.slice(box + 1).flatMap(({ type, defId }) => (type === "cardPlayed" ? [defId === HIDDEN || defId === undefined ? null : defId] : []));
}

/** Adds what the showcase holds up at `t` to `held`: a new entry when the card or its counter changed. */
function look(win: Window, t: number, held: Held[]): void {
  const root = win.document.querySelector(ts(SHOWCASE));
  const counter = root?.querySelector(ts(SHOWCASE_ORDINAL))?.textContent ?? null;
  if (root === null || counter === null) return;
  const back = root.querySelector(ts(SHOWCASE_BACK)) !== null;
  expect(back || root.querySelector(ts(SHOWCASE_FACE)) !== null, `a card is held up at ${String(t)} ms`).to.equal(true);
  const defId = back ? null : root.getAttribute("data-showcase-def");
  const last = held.at(-1);
  if (last !== undefined && last.defId === defId && last.counter === counter) last.to = t;
  else held.push({ defId, counter, from: t, to: t });
}

describe("69 — an effect chain shows each of its causes (#8519)", () => {
  for (const [name, stored] of Object.entries(SETTINGS)) {
    it(`R8519000 R8519003 a Radiant Jogg's Box holds up each card it casts, in order with its counter, ${name}`, () => {
      cy.task<LegibilityClip>("legibilityClip", "joggs-box").then((clip) => {
        const casts = castsOf(clip);
        expect(casts, "the recorded casts").to.have.length(16);
        const held: Held[] = [];
        openClip(clip, stored);
        recordStep((win, t) => look(win, t, held)).then(() => {
          expect(held.map(({ defId, counter }) => ({ defId, counter }))).to.deep.equal(
            casts.map((defId, i) => ({ defId, counter: `${String(i + 1)}/${String(casts.length)}` })),
          );
          for (const { counter, from, to } of held) expect(to - from, `${counter} is up long enough to read`).to.be.at.least(READABLE_MS);
        });
      });
    });
  }
});
