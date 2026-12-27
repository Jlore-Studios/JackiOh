// The playback of a fight (R9261000), on the engine module: what its views hold, what they leave out, and its pace.

import { describe, expect, it } from "vitest";

import type { GameEvent, PlayerView } from "@jackioh/shared";

import { newEventsSince } from "../game/animations.ts";
import { battlegrounds } from "../wasm/index.ts";
import { COMBAT_SUM_MS } from "./config.ts";
import { bgConstants } from "./content.ts";
import { playbackEnds, playbackOf, slotOf, withoutTurns } from "./playback.ts";
import { everyFight, fightFrom, someFights } from "./test/fixtures.ts";

/** Core #66, The Rock: Indestructible, so two of them fight on to the cap. */
const ROCK = "core-066";
const VANILLA = "core-008";
/** Felinors vs Humans #124, which answers an attack, and Training Grounds #13, which waits for one on a hero. */
const FALSE_POSITIVE = "felinorsvshumans-124";
const EXPLOSIVE_TRAP = "traininggrounds-013";

const TWO_SECONDS = 2000;

/** Played as the file loads, once for all of its tests. */
const FIGHTS = someFights();

function viewsOf(fight: Parameters<typeof playbackOf>[0]): readonly PlayerView[] {
  const playback = playbackOf(fight);
  if (playback.kind !== "steps") throw new Error(playback.kind);
  return playback.views;
}

/** What the board, its sounds and its log are each handed as the views change. */
function handed(views: readonly PlayerView[]): GameEvent[][] {
  return views.slice(1).map((view, index) => newEventsSince(views[index]?.events ?? [], view.events));
}

const attacksIn = (events: readonly GameEvent[]): number => events.filter((event) => event.type === "attackDeclared").length;

describe("the playback of a fight", () => {
  it("R9261000 the same attack made again and again is a step each time", () => {
    const fight = fightFrom({
      seed: "again",
      p1: { units: [{ card: VANILLA, lane: 1, stats: { attack: 1, health: 9 } }] },
      p2: { units: [{ card: VANILLA, lane: 1, stats: { attack: 0, health: 9 } }] },
    });
    expect(fight.result.attacks).toBe(9);
    const views = viewsOf(fight);
    const steps = handed(views).map(attacksIn);
    expect(steps.filter((attacks) => attacks > 0)).toEqual(Array.from({ length: 9 }, () => 1));
    const health = views.map((view) => view.opponent.units[0]?.health ?? 0);
    expect([...new Set(health)]).toEqual([9, 8, 7, 6, 5, 4, 3, 2, 1, 0]);
  });

  it("R9261000 every attack of a fight reaches the board, one a step", () => {
    for (const { fight } of everyFight()) {
      const steps = handed(viewsOf(fight)).map(attacksIn);
      expect(Math.max(0, ...steps)).toBeLessThanOrEqual(1);
      expect(steps.reduce((sum, attacks) => sum + attacks, 0)).toBe(fight.result.attacks);
    }
  });

  it("R9261000 the last view holds the result's survivors", () => {
    expect(FIGHTS.length).toBeGreaterThan(15);
    expect(new Set(FIGHTS.map(({ fight }) => fight.side)).size).toBe(2);
    for (const { fight } of FIGHTS) {
      const last = viewsOf(fight).at(-1);
      for (const player of ["p1", "p2"] as const) {
        const side = last?.you.player === player ? last.you : last?.opponent;
        const standing = (side?.units ?? []).flatMap((unit, index) =>
          // A Dormant Unit holds its lane and is in no fight (§18.3).
          unit === null || unit.slumber !== undefined ? [] : [{ card: unit.defId, lane: index + 1, attack: unit.attack, health: unit.health }],
        );
        expect(standing).toEqual(fight.result.survivors[player].map(({ card, lane, attack, health }) => ({ card, lane, attack, health })));
      }
    }
  });

  it("R9261000 a fight at the attack cap fits its time", () => {
    const rock = { units: [{ card: ROCK, lane: 1 }] };
    const fight = fightFrom({ seed: "rocks", p1: rock, p2: rock });
    expect(fight.result.end).toBe("attackCap");
    const steps = viewsOf(fight).length;
    expect(steps).toBeGreaterThanOrEqual(fight.result.attacks);
    const whole = bgConstants().combatSecondsMax * 1000;
    // With the host's deadline, with none, and with one already past.
    for (const [deadline, given] of [
      [null, whole],
      [whole * 10, whole],
      [TWO_SECONDS, TWO_SECONDS],
      [-1, 0],
    ] as const) {
      const ends = playbackEnds(0, deadline);
      let now = 0;
      for (let left = steps; left > 0; left -= 1) now += slotOf(now, ends, left);
      expect(now).toBeCloseTo(ends, 3);
      expect(ends).toBeLessThanOrEqual(given);
      if (given > 0) expect(ends).toBeLessThan(given);
    }
    expect(playbackEnds(0, null)).toBe(whole - COMBAT_SUM_MS);
  });

  it("R9261000 a step seen sooner leaves its time to the others", () => {
    expect(slotOf(0, 1000, 10)).toBe(100);
    expect(slotOf(10, 1000, 9)).toBe(110);
    expect(slotOf(2000, 1000, 3)).toBe(0);
  });

  it("R9261000 no step names a face-down Trap before it springs", () => {
    const fight = fightFrom({
      seed: "sprung",
      p1: {
        units: [
          { card: VANILLA, lane: 1, stats: { attack: 1, health: 9 } },
          { card: VANILLA, lane: 2, stats: { attack: 3, health: 9 } },
        ],
      },
      p2: {
        units: [{ card: VANILLA, lane: 3, stats: { attack: 0, health: 9 } }],
        backrow: [
          { card: EXPLOSIVE_TRAP, lane: 1 },
          { card: FALSE_POSITIVE, lane: 2 },
        ],
      },
    });
    const views = viewsOf(fight);
    const sprung = views.findIndex((view) => view.events.some((event) => event.type === "trapFired"));
    expect(sprung).toBeGreaterThan(0);
    views.forEach((view, at) => {
      const text = JSON.stringify(view);
      expect(text).not.toContain(EXPLOSIVE_TRAP);
      expect(text).not.toContain("Explosive Trap");
      if (at < sprung) {
        expect(text).not.toContain(FALSE_POSITIVE);
        expect(text).not.toContain("False Positive");
      }
    });
    expect(JSON.stringify(views[sprung])).toContain(FALSE_POSITIVE);
  });

  it("R9261000 no turn is announced, and every cause still points at its event", () => {
    let turns = 0;
    let parents = 0;
    for (const { fight } of FIGHTS) {
      const answer = battlegrounds({ replayCombat: { input: fight.input, seat: fight.side } });
      if (answer.answer !== "replay") throw new Error("no replay");
      for (const { view } of answer.replay.steps) {
        const quiet = withoutTurns(view);
        const kept = view.events.filter((event) => event.type !== "turnStarted");
        turns += view.events.length - kept.length;
        expect(quiet.events).toEqual(kept);
        if (view.causes === undefined) continue;
        expect(quiet.causes).toHaveLength(kept.length);
        view.events.forEach((event, index) => {
          if (event.type === "turnStarted") return;
          const parent = view.causes?.[index]?.parent;
          const cause = quiet.causes?.[quiet.events.indexOf(event)];
          const wanted = parent === undefined ? undefined : view.events[parent];
          if (wanted === undefined || wanted.type === "turnStarted") {
            expect(cause?.parent).toBeUndefined();
            return;
          }
          parents += 1;
          expect(quiet.events[cause?.parent ?? -1]).toBe(wanted);
        });
      }
      expect(viewsOf(fight).some((view) => view.events.some((event) => event.type === "turnStarted"))).toBe(false);
    }
    expect(turns).toBeGreaterThan(0);
    expect(parents).toBeGreaterThan(0);
  });

  it("R9261000 another end than the host's is no playback, and neither is a warband no board takes", () => {
    const rock = { units: [{ card: ROCK, lane: 1 }] };
    const fight = fightFrom({ seed: "rocks", p1: rock, p2: { units: [] } });
    expect(playbackOf(fight).kind).toBe("steps");
    expect(playbackOf({ ...fight, result: { ...fight.result, hash: "another" } }).kind).toBe("mismatch");
    const unknown = { ...fight.input, p2: { units: [{ card: "no-such-card", lane: 1 }] } };
    expect(playbackOf({ ...fight, input: unknown }).kind).toBe("mismatch");
    expect(playbackOf({ ...fight, input: unknown, unplayed: true }).kind).toBe("unplayed");
  });
});
