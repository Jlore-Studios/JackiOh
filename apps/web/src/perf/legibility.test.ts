// The legibility reader and scorer (#8518): a fully visible timeline scores 1, an empty one 0, and the
// short, the covered and the unread cause recover nothing.

import { describe, expect, it } from "vitest";

import {
  LEGIBILITY_FLOORS,
  READABLE_MS,
  SAMPLE_MS,
  floorFailure,
  markdownReport,
  readTimeline,
  recallOf,
  refShows,
  scoreClip,
} from "./legibility.ts";
import type { Link, Ref, Sample, Subject, Timeline, TrueClip, TrueEvent } from "./legibility.ts";

const BOX: Subject = { instance: "i1", side: null, name: "Box" };
const SPELL: Subject = { instance: "i2", side: null, name: "Spell" };
const HERO: Subject = { instance: null, side: "you", name: null };

const boxFace: Ref = { testid: "card-i1", name: "Box" };
const spellName: Ref = { testid: null, name: "Spell" };
const heroRef: Ref = { testid: "hero-you", name: null };

const event = (over: Partial<TrueEvent> & Pick<TrueEvent, "at">): TrueEvent => ({
  kind: "damage",
  depth: 0,
  parent: null,
  scored: over.parent !== undefined && over.parent !== null,
  cause: null,
  target: null,
  ...over,
});

const CLIP: TrueClip = {
  name: "test",
  seed: 7,
  step: 3,
  tree: [
    event({ at: 0, kind: "cardPlayed", cause: null, target: BOX }),
    event({ at: 1, kind: "cardPlayed", depth: 1, parent: 0, cause: BOX, target: SPELL }),
    event({ at: 2, depth: 2, parent: 1, cause: SPELL, target: HERO }),
  ],
};

const LINKS: Link[] = [
  { from: boxFace, to: spellName },
  { from: spellName, to: heroRef },
];

/** A timeline of `ms`, every sample alike. */
function held(ms: number, over: Partial<Sample> = {}): Timeline {
  return Array.from({ length: Math.floor(ms / SAMPLE_MS) + 1 }, (_, index) => ({
    t: index * SAMPLE_MS,
    faces: [boxFace, spellName, heroRef],
    marks: [],
    links: LINKS,
    ...over,
  }));
}

describe("the legibility reader and scorer", () => {
  it("scores 1 when every cause and link is visible", () => {
    const score = scoreClip(CLIP, held(READABLE_MS));
    expect(recallOf(score.total)).toBe(1);
    expect(score.causes).toEqual({ recovered: 2, total: 2 });
    expect(score.missed).toEqual([]);
  });

  it("scores 0 on an empty timeline", () => {
    const score = scoreClip(CLIP, []);
    expect(recallOf(score.total)).toBe(0);
    expect(score.causes.recovered).toBe(0);
    expect(score.missed).toEqual([
      "seed 7 step 3, event 1: cardPlayed > cardPlayed",
      "seed 7 step 3, event 2: cardPlayed > cardPlayed > damage",
    ]);
  });

  it("does not recover a cause visible for less than the readable minimum", () => {
    const score = scoreClip(CLIP, held(READABLE_MS - SAMPLE_MS));
    expect(recallOf(score.total)).toBe(0);
    expect(score.causes.recovered).toBe(0);
  });

  it("does not recover a cause whose visible time is broken", () => {
    const timeline = held(READABLE_MS * 1.5);
    const middle = timeline[Math.floor(timeline.length / 2)];
    if (middle === undefined) throw new Error("an empty timeline");
    middle.faces = [];
    expect(recallOf(scoreClip(CLIP, timeline).total)).toBe(0);
  });

  it("does not recover a covered face", () => {
    // A covered card is not sampled at all, though its link is.
    const score = scoreClip(CLIP, held(READABLE_MS, { faces: [spellName, heroRef] }));
    expect(score.total).toEqual({ recovered: 1, total: 2 });
    expect(score.byKind["cardPlayed"]).toEqual({ recovered: 0, total: 1 });
  });

  it("does not recover an effect whose linked target is neither visible nor marked", () => {
    const score = scoreClip(CLIP, held(READABLE_MS, { faces: [boxFace, spellName] }));
    expect(score.total).toEqual({ recovered: 1, total: 2 });
    expect(score.missed).toEqual(["seed 7 step 3, event 2: cardPlayed > cardPlayed > damage"]);
  });

  it("recovers a marked target whose card is not otherwise sampled", () => {
    const marks = [{ testid: "hero-you", cue: "damage" }];
    const score = scoreClip(CLIP, held(READABLE_MS, { faces: [boxFace, spellName], marks }));
    expect(recallOf(score.total)).toBe(1);
  });

  it("does not take a namesake for the covered card a link ends at", () => {
    const covered: Link = { from: spellName, to: { testid: "card-i1", name: "Box" } };
    const namesake: Ref = { testid: null, name: "Box" };
    expect(readTimeline(held(READABLE_MS, { faces: [spellName, namesake], links: [covered] }))).toEqual([]);
  });

  it("does not recover an effect whose link starts at an unrecovered cause", () => {
    const stray: Link = { from: { testid: null, name: "Nobody" }, to: heroRef };
    const timeline = held(READABLE_MS, { links: [stray] });
    expect(readTimeline(timeline)).toEqual([]);
    expect(recallOf(scoreClip(CLIP, timeline).total)).toBe(0);
  });

  it("counts a cause read after its link was drawn as too late", () => {
    const early: Timeline = [
      { t: 0, faces: [], marks: [], links: [LINKS[0] as Link] },
      ...held(READABLE_MS).map((sample) => ({ ...sample, t: sample.t + SAMPLE_MS, links: [] })),
    ];
    expect(readTimeline(early)).toEqual([]);
  });

  it("matches a card by instance where its test id gives one, a hand card too", () => {
    expect(refShows({ testid: "hand-card-i1", name: "Other" }, BOX)).toBe(true);
    expect(refShows({ testid: "card-i9", name: "Box" }, BOX)).toBe(false);
    expect(refShows({ testid: "hero-opponent", name: null }, HERO)).toBe(false);
  });

  it("per-kind and per-depth counts add up to the total", () => {
    const score = scoreClip(CLIP, held(READABLE_MS, { links: [LINKS[0] as Link] }));
    expect(score.total).toEqual({ recovered: 1, total: 2 });
    for (const tallies of [Object.values(score.byKind), Object.values(score.byDepth)]) {
      expect(tallies.reduce((sum, t) => sum + t.total, 0)).toBe(score.total.total);
      expect(tallies.reduce((sum, t) => sum + t.recovered, 0)).toBe(score.total.recovered);
    }
    expect(markdownReport([score])).toContain("| test | 7 | 3 | 0.50 | 1/2 |");
  });

  it("refuses an empty true tree", () => {
    expect(() => scoreClip({ ...CLIP, tree: [CLIP.tree[0] as TrueEvent] }, [])).toThrow(/no caused event/);
  });

  it("fails a scenario whose floor is above its recall, and one with no floor", () => {
    const score = scoreClip(CLIP, held(READABLE_MS, { links: [LINKS[0] as Link] }));
    expect(floorFailure(score, { test: 0.5 })).toBeNull();
    expect(floorFailure(score, { test: 0.51 })).toContain("under its floor 0.51");
    expect(floorFailure(score, {})).toContain("no floor");
    for (const floor of Object.values(LEGIBILITY_FLOORS)) expect(floor).toBeGreaterThanOrEqual(0);
  });
});
