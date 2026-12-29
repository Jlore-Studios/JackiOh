// 64 — the legibility benchmark (#8518, part 2 of #8516): each recorded scenario is stepped on `/replays`
// under a virtual clock, a watcher records only what a viewer could see, and a fixed reader rebuilds what
// caused what from that alone. Its recall against the engine's true causes is held to a floor that only
// goes up (apps/web/src/perf/legibility.ts). No model, no server: only `build:e2e`.
//
// Daily only: a pull request's `e2e smoke` plays SMOKE in scripts/shard-specs.mjs, which does not hold 64.

import { floorFailure, markdownReport, recallOf, scoreClip } from "../../../apps/web/src/perf/legibility.ts";
import type { Sample, ScenarioScore, Timeline } from "../../../apps/web/src/perf/legibility.ts";
import { openClip, recordStep, sampleVisible, type LegibilityClip } from "../../support/legibility.ts";

/** The fixtures of e2e/fixtures/legibility/, in the order they play (`cargo jackioh legibility record`). */
const SCENARIOS = ["plain-turn", "trap-chain", "board-wipe", "death-chain", "joggs-box", "worst-1", "worst-2", "worst-3"];
/** The one sampled twice: short, and its trap's card is on the board to cover. */
const REPEATED = "trap-chain";
/** The one whose every cause must be read (#8519): a Radiant Jogg's Box and the cards it casts. */
const EVERY_CAUSE = "joggs-box";

const scores: ScenarioScore[] = [];
let repeated: Timeline | null = null;

function scored(name: string): Cypress.Chainable<{ clip: LegibilityClip; timeline: Timeline }> {
  return cy.task<LegibilityClip>("legibilityClip", name).then((clip) => {
    openClip(clip);
    return recordStep().then((timeline) => ({ clip, timeline }));
  });
}

describe("64 — the legibility benchmark (#8518)", () => {
  after(() => {
    const markdown = markdownReport(scores);
    cy.task("legibilityReport", { json: scores, markdown });
    cy.task("log", `legibility\n${markdown}`);
  });

  for (const name of SCENARIOS) {
    it(`${name}: recall is at least its floor`, () => {
      scored(name).then(({ clip, timeline }) => {
        const score = scoreClip(clip, timeline);
        const at = scores.findIndex((known) => known.name === score.name);
        scores.splice(at === -1 ? scores.length : at, 1, score);
        if (name === REPEATED) repeated = timeline;
        cy.task("log", `legibility ${name}: ${recallOf(score.total).toFixed(4)} over ${String(timeline.length)} samples`);
        cy.then(() => expect(floorFailure(score)).to.equal(null));
        if (name === EVERY_CAUSE) cy.then(() => expect(score.causes.recovered, "every cause read").to.equal(score.causes.total));
      });
    });
  }

  it("the same scenario sampled twice gives the same timeline", () => {
    scored(REPEATED).then(({ timeline }) => {
      expect(repeated, "the first sampling").to.not.equal(null);
      expect(timeline).to.deep.equal(repeated);
    });
  });

  it("a face under a painted click-through layer is not visible", () => {
    cy.task<LegibilityClip>("legibilityClip", REPEATED).then((clip) => {
      openClip(clip);
      cy.window().then((win) => {
        const seen = (sample: Sample, id: string): boolean => sample.faces.some((face) => face.testid === id);
        const card = sampleVisible(win, 0).faces.find((face) => face.testid?.startsWith("card-"));
        const id = card?.testid ?? "";
        expect(id, "a card on the board").to.not.equal("");
        const box = win.document.querySelector(`[data-testid="${id}"]`)?.getBoundingClientRect();
        const cover = win.document.createElement("div");
        cover.style.cssText = `position:fixed;left:${String(box?.left)}px;top:${String(box?.top)}px;width:${String(box?.width)}px;height:${String(box?.height)}px;background:rgb(0,0,0);z-index:2147483647;pointer-events:none`;
        win.document.body.appendChild(cover);
        expect(seen(sampleVisible(win, 0), id), "covered").to.equal(false);
        cover.style.background = "transparent";
        expect(seen(sampleVisible(win, 0), id), "under a layer that paints nothing").to.equal(true);
        cover.remove();
      });
    });
  });

  it("a link that prints its cause's name is read by that name alone", () => {
    cy.task<LegibilityClip>("legibilityClip", REPEATED).then((clip) => {
      openClip(clip);
      cy.window().then((win) => {
        const card = sampleVisible(win, 0).faces.find((face) => face.testid?.startsWith("card-"));
        const id = card?.testid ?? "";
        expect(id, "a card on the board").to.not.equal("");
        const box = win.document.querySelector(`[data-testid="${id}"]`)?.getBoundingClientRect();
        const tag = win.document.createElement("div");
        tag.setAttribute("data-link-from", "hero-p1");
        tag.setAttribute("data-link-to", id);
        tag.setAttribute("data-text", "A cause's name");
        tag.style.cssText = `position:fixed;left:${String(box?.left)}px;top:${String(box?.top)}px;width:40px;height:10px;background:rgb(0,0,0);z-index:2147483647`;
        win.document.body.appendChild(tag);
        const drawn = sampleVisible(win, 0).links.find((link) => link.to.testid === id);
        expect(drawn?.from, "the printed name, and no test id").to.deep.equal({ testid: null, name: "A cause's name" });
        tag.remove();
      });
    });
  });

  it("a floor above the measured recall fails", () => {
    const score = scores.find((known) => known.name === REPEATED);
    expect(score, "the trap chain's score").to.not.equal(undefined);
    if (score === undefined) return;
    const above = recallOf(score.total) + 0.01;
    expect(floorFailure(score, { [REPEATED]: above })).to.contain("under its floor");
  });
});
