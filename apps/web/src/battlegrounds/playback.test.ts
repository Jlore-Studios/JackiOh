// The playback of a fight (R9261000), on the engine module: what its views hold, what they leave out, and its pace.

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { GameEvent, PlayerView, UnitView } from "@jackioh/shared";

import { newEventsSince } from "../game/animations.ts";
import { freshCauses } from "../game/causes.ts";
import { logLines } from "../game/logLines.ts";
import { battlegrounds, practiceConstants } from "../wasm/index.ts";
import { COMBAT_SUM_MS } from "./config.ts";
import { bgConstants, bgContent } from "./content.ts";
import { momentsOf } from "./fight/moments.ts";
import { paceOf } from "./fight/pace.ts";
import { intensityOf } from "./intensity.ts";
import { playbackEnds, playbackOf, slotOf, withoutTurns } from "./playback.ts";
import { everyFight, fightFrom, someFights } from "./test/fixtures.ts";

/** Core #66, The Rock: Indestructible, so two of them fight on to the cap. */
const ROCK = "core-066";
const VANILLA = "core-008";
/** Core #9, Moths to the Flame: at the start of combat every enemy Unit attacks it. */
const MOTHS = "core-009";
/** Battlegrounds #42, Salvage Tug: a Starship Piece. */
const TUG = "battlegrounds-042";
/** Felinors vs Humans #124, which answers an attack, and Training Grounds #13, which waits for one on a hero. */
const FALSE_POSITIVE = "felinorsvshumans-124";
const EXPLOSIVE_TRAP = "traininggrounds-013";
/** Boulderfist Ogre, 4/5 in Battlegrounds and 6/7 in 1v1. */
const OGRE = "traininggrounds-004";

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

/** What the host's clock gives `fight` (`BgFacts::of`, crates/shared/src/host/battlegrounds.rs), its longest time aside. */
function clockOf({ result }: Parameters<typeof playbackOf>[0]): number {
  const { BG_PLAYBACK_LEAD_MS: lead, BG_PLAYBACK_ATTACK_MS: attack } = practiceConstants() as unknown as Record<string, number>;
  if (lead === undefined || attack === undefined) throw new Error("no clock");
  return lead + attack * (result.attacks + result.others);
}

/** The attacks the fight's turns made, which the result counts, or those a card's text forced, which it does not. */
const attacksIn = (events: readonly GameEvent[], forced = false): number =>
  events.filter((event) => event.type === "attackDeclared" && event.forced === forced).length;

const total = (steps: readonly number[]): number => steps.reduce((sum, attacks) => sum + attacks, 0);

/** The attacks a card forced, by the engine's own steps: each view's newest events are its step's. */
function forcedByEngine({ input, side }: Parameters<typeof playbackOf>[0]): number[] {
  const answer = battlegrounds({ replayCombat: { input, seat: side } });
  if (answer.answer !== "replay") throw new Error("no replay");
  const { steps, fresh } = answer.replay;
  return steps.map(({ view }, at) => attacksIn(view.events.slice(view.events.length - (fresh[at] ?? 0)), true));
}

type Standing = { card: string; lane: number; attack: number; health: number };

/** `player`'s Units in the fight, by lane, the unit row before the backrow, where a Starship may launch (R9253000). */
function standingIn(view: PlayerView | undefined, player: "p1" | "p2"): Standing[] {
  const side = view?.you.player === player ? view.you : view?.opponent;
  const at = (unit: UnitView | null | undefined, lane: number): Standing[] =>
    // A Dormant Unit holds its lane and is in no fight (§18.3).
    unit === null || unit === undefined || unit.slumber !== undefined
      ? []
      : [{ card: unit.defId, lane, attack: unit.attack, health: unit.health }];
  return (side?.units ?? []).flatMap((unit, index) => {
    const behind = side?.backrow[index];
    return [...at(unit, index + 1), ...at(behind?.faceDown === false ? behind.unit : null, index + 1)];
  });
}

describe("the playback of a fight", () => {
  it("R9261000 the same attack made again and again is a step each time", () => {
    const fight = fightFrom({
      seed: "again",
      p1: { units: [{ card: VANILLA, lane: 1, stats: { attack: 1, health: 9 } }] },
      p2: { units: [{ card: VANILLA, lane: 1, stats: { attack: 0, health: 9 } }] },
    });
    expect(fight.result.attacks).toBe(9);
    const views = viewsOf(fight);
    const steps = handed(views).map((step) => attacksIn(step));
    expect(steps.filter((attacks) => attacks > 0)).toEqual(Array.from({ length: 9 }, () => 1));
    const health = views.map((view) => view.opponent.units[0]?.health ?? 0);
    expect([...new Set(health)]).toEqual([9, 8, 7, 6, 5, 4, 3, 2, 1, 0]);
  });

  it("R9261000 every attack of a fight reaches the board, one a step", () => {
    for (const { fight } of everyFight()) {
      const events = handed(viewsOf(fight));
      const steps = events.map((step) => attacksIn(step));
      expect(Math.max(0, ...steps)).toBeLessThanOrEqual(1);
      expect(total(steps)).toBe(fight.result.attacks);
      const forced = events.map((step) => attacksIn(step, true)).filter((attacks) => attacks > 0);
      expect(forced).toEqual(forcedByEngine(fight).filter((attacks) => attacks > 0));
    }
  });

  it("R10337000 each step's view has its own events alone, and all the steps together tell all the engine's do", () => {
    const told = (view: PlayerView): string[] => logLines(view, "en", "battlegrounds").flatMap((line) => (line === null ? [] : [line.text.full]));
    for (const { fight } of everyFight()) {
      const views = viewsOf(fight);
      for (const view of views) {
        expect(new Set(view.events.map((event) => (event as { playbackStep?: number }).playbackStep)).size).toBeLessThanOrEqual(1);
        if (view.causes !== undefined) expect(view.causes).toHaveLength(view.events.length);
      }
      const answer = battlegrounds({ replayCombat: { input: fight.input, seat: fight.side } });
      if (answer.answer !== "replay") throw new Error("no replay");
      const { steps, fresh } = answer.replay;
      const whole = steps.flatMap(({ view }, at) => {
        const events = view.events.slice(view.events.length - (fresh[at] ?? 0)).filter(({ type }) => type !== "turnStarted");
        return told({ ...view, events, causes: undefined });
      });
      expect(views.flatMap(told)).toEqual(whole);
    }
  });

  it("R9261000 the attacks a card forces all reach the board in that card's step", () => {
    const fight = fightFrom({
      seed: "moths",
      p1: { units: [{ card: MOTHS, lane: 1, stats: { attack: 0, health: 9 } }] },
      p2: { units: [1, 2, 3].map((lane) => ({ card: VANILLA, lane, stats: { attack: 1, health: 9 } })) },
    });
    const events = handed(viewsOf(fight));
    expect(events.map((step) => attacksIn(step, true)).filter((attacks) => attacks > 0)).toEqual([3]);
    // Before the first turn to attack, and beside the result's count: 6 of its 9 Health were left for the turns.
    const firstTurn = events.findIndex((step) => attacksIn(step) > 0);
    expect(events.findIndex((step) => attacksIn(step, true) > 0)).toBeLessThan(firstTurn);
    expect(total(events.map((step) => attacksIn(step)))).toBe(fight.result.attacks);
  });

  it("R9261000 the last view holds the result's survivors", () => {
    expect(FIGHTS.length).toBeGreaterThan(15);
    expect(new Set(FIGHTS.map(({ fight }) => fight.side)).size).toBe(2);
    for (const { fight } of FIGHTS) {
      const last = viewsOf(fight).at(-1);
      for (const player of ["p1", "p2"] as const) {
        expect(standingIn(last, player)).toEqual(
          fight.result.survivors[player].map(({ card, lane, attack, health }) => ({ card, lane, attack, health })),
        );
      }
    }
  });

  it("R9253000 a Starship that launched and won stands in the last view's backrow", () => {
    const fight = fightFrom({
      seed: "ship",
      p1: { units: [1, 2, 3].map((lane) => ({ card: TUG, lane })) },
      p2: { units: [{ card: VANILLA, lane: 1, stats: { attack: 3, health: 7 } }] },
    });
    expect(fight.result.winner).toBe("p1");
    const last = viewsOf(fight).at(-1);
    expect(last?.you.units.every((unit) => unit === null)).toBe(true);
    const ship = standingIn(last, "p1");
    expect(ship).toHaveLength(1);
    expect(ship).toEqual(fight.result.survivors.p1.map(({ card, lane, attack, health }) => ({ card, lane, attack, health })));
  });

  it("R9261000 a fight at the attack cap fits its time", () => {
    // A point of damage an attack, so no quiet end comes first (R9264005).
    const wall = { units: [{ card: VANILLA, lane: 1, stats: { attack: 1, health: 999 } }] };
    const fight = fightFrom({ seed: "walls", p1: wall, p2: wall });
    expect(fight.result.end).toBe("attackCap");
    const views = viewsOf(fight);
    const steps = views.length;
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
      const plan = paceOf({ curve: intensityOf(views), moments: momentsOf(views), given: ends, speed: 1 });
      let now = 0;
      for (let at = 0; at < steps; at += 1) now += slotOf(now, ends, plan, at);
      expect(now).toBeCloseTo(ends, 3);
      expect(ends).toBeLessThanOrEqual(given);
      if (given > 0) expect(ends).toBeLessThan(given);
    }
    expect(playbackEnds(0, null)).toBe(whole - COMBAT_SUM_MS);
  });

  it("R9262005 the host's clock has a second for each step, but for a fight as long as the clock may be", () => {
    const whole = bgConstants().combatSecondsMax * 1000;
    let timed = 0;
    for (const { fight } of FIGHTS) {
      const given = clockOf(fight);
      if (fight.unplayed === true || given >= whole) continue;
      timed += 1;
      const steps = viewsOf(fight).length;
      expect(playbackEnds(0, given) / steps, `${String(fight.result.attacks)} attacks in ${String(steps)} steps`).toBeGreaterThanOrEqual(1000);
    }
    expect(timed).toBeGreaterThan(FIGHTS.length / 2);
  });

  it("R9261000 a step seen sooner leaves its time to the others", () => {
    const plan = [400, 200, 400];
    expect(plan.map((_, at) => slotOf(plan.slice(0, at).reduce((sum, ms) => sum + ms, 0), 1000, plan, at))).toEqual(plan);
    // With half of the time gone, each has half of its own.
    expect(slotOf(500, 1000, plan, 0)).toBe(200);
    expect(slotOf(900, 1000, plan, 1)).toBeCloseTo(100 / 3);
    // No longer than its own where there is time to spare.
    expect(slotOf(0, 9000, plan, 0)).toBe(400);
    expect(slotOf(2000, 1000, plan, 0)).toBe(0);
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

  it("R9947000 each Field Trap that springs is named in its step, with what it did after it", () => {
    const traps = Object.values(bgContent().backrow).filter((entry) => entry.kind === "fieldTrap");
    expect(traps).toHaveLength(6);
    const units = [1, 2, 3].map((lane) => ({ card: VANILLA, lane, stats: { attack: 3, health: 9 } }));
    const did: Record<string, GameEvent["type"]> = { "bg-siphon-squad": "buffed", "bg-intern-stimmy": "summoned", "bg-plagiarized-core-dump": "summoned" };
    for (const { id, def } of traps) {
      const backrow = [{ card: def, lane: 1, memory: { tavernTier: 6 } }];
      const views = viewsOf(fightFrom({ seed: `named ${id}`, p1: { units }, p2: { units, backrow } }));
      const steps = handed(views);
      const step = steps.findIndex((events) => events.some((event) => event.type === "trapFired"));
      expect(step, id).toBeGreaterThanOrEqual(0);
      const at = steps[step]?.findIndex((event) => event.type === "trapFired" && event.defId === def) ?? -1;
      expect(at, id).toBeGreaterThanOrEqual(0);
      expect(steps[step]?.slice(at + 1).map((event) => event.type), id).toContain(did[id] ?? "damage");
      const view = views[step + 1];
      const side = view?.you.player === "p2" ? view.you : view?.opponent;
      expect(side?.backrow[0], id).toMatchObject({ faceDown: false });
      expect(steps.flat().filter((event) => event.type === "trapFired"), id).toHaveLength(1);
    }
  });

  it("R9254000 the Spells a warband opens with are steps of their own, the side that attacks first going first", () => {
    const unit = (lane: number) => ({ card: VANILLA, lane, stats: { attack: 1, health: 20 } });
    const views = viewsOf(
      fightFrom({
        seed: "opening",
        p1: { units: [unit(1)], opening: [{ card: "battlegrounds-059" }] },
        p2: { units: [unit(1), unit(2)], opening: [{ card: "battlegrounds-060" }] },
      }),
    );
    const cast = handed(views).map((events) => events.flatMap((event) => (event.type === "cardPlayed" ? [event.defId] : [])));
    expect(cast.slice(0, 2)).toEqual([["battlegrounds-060"], ["battlegrounds-059"]]);
    expect(cast.flat()).toHaveLength(2);
    expect(JSON.stringify(views[0])).not.toMatch(/battlegrounds-0(?:59|60)/u);
  });

  it("R9254008 a fight that opens with Spells and is soon over still has a second for each step", () => {
    const side = {
      units: [1, 2, 3].map((lane) => ({ card: VANILLA, lane, stats: { attack: 1, health: 1 } })),
      opening: [{ card: "battlegrounds-060" }, { card: "battlegrounds-060" }],
    };
    const fight = fightFrom({ seed: "hit jobs", p1: side, p2: side });
    expect(fight.result.attacks).toBe(1);
    const steps = viewsOf(fight).length;
    expect(steps).toBeGreaterThan(5);
    expect(playbackEnds(0, clockOf(fight)) / steps).toBeGreaterThanOrEqual(1000);
  });

  it("R10317002 no board is shown on which nothing is seen to happen", () => {
    const row = [1, 2, 3, 4, 5].map((lane) => ({ card: VANILLA, lane, stats: { attack: 2, health: 9 } }));
    // Core #58, Rush Token Farm: "Start of combat: Summon a Rush Token.", for which a full board has no room.
    const farmed = (p1: typeof row): readonly PlayerView[] => viewsOf(fightFrom({ seed: "farm", p1: { units: p1, backrow: [{ card: "core-058", lane: 1 }] }, p2: { units: row } }));
    const firstOf = (views: readonly PlayerView[]): string[] => (handed(views)[0] ?? []).map(({ type }) => type);
    expect(firstOf(farmed(row))).toContain("attackDeclared");
    expect(firstOf(farmed(row.slice(1)))).toContain("summoned");
    const looks = ({ you, opponent }: PlayerView): string => JSON.stringify([you.units, you.backrow, opponent.units, opponent.backrow]);
    for (const { fight } of FIGHTS) {
      const views = viewsOf(fight);
      handed(views).forEach((fresh, at) => {
        const silent = fresh.every(({ type }) => type === "hookResolving" || type === "manaChanged");
        expect(silent && looks(views[at] as PlayerView) === looks(views[at + 1] as PlayerView)).toBe(false);
      });
    }
  });

  it("R10317002 each effect still names the card behind it, though the fight's first board has no cause to name", () => {
    // Battlegrounds #35, Twin Tyrant: "Start of combat: Deal 4 damage to 2 random enemy Units."
    const views = viewsOf(
      fightFrom({
        seed: "start",
        p1: { units: [{ card: "battlegrounds-035", lane: 3 }] },
        p2: { units: [1, 4].map((lane) => ({ card: VANILLA, lane, stats: { attack: 1, health: 20 } })) },
      }),
    );
    expect(views[0]?.causes).toBeUndefined();
    const tyrant = views[0]?.you.units[2]?.instanceId;
    expect(tyrant).toBeDefined();
    const [first = []] = handed(views);
    const causes = freshCauses(views[1] as PlayerView, first);
    const hits = first.flatMap((event, at) => (event.type === "damage" ? [causes?.[at]?.sourceId] : []));
    expect(hits).toEqual([tyrant, tyrant]);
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

  it("R10022000 a fight's views define its cards at the fight's numbers", () => {
    const printed = structuredClone(CATALOG[OGRE]);
    const numbers = { [OGRE]: { base: { attack: 4, health: 5 }, radiant: { attack: 8, health: 10 } } };
    const fight = fightFrom({
      seed: "defined",
      p1: { units: [{ card: OGRE, lane: 1 }] },
      p2: { units: [{ card: VANILLA, lane: 1, stats: { attack: 1, health: 9 } }] },
      numbers,
    });
    const views = viewsOf(fight);
    const answer = battlegrounds({ replayCombat: { input: fight.input, seat: fight.side } });
    if (answer.answer !== "replay") throw new Error("no replay");
    const own = Object.assign({}, ...answer.replay.steps.map(({ view }) => view.defs ?? {})) as NonNullable<PlayerView["defs"]>;
    expect(views.length).toBeGreaterThan(1);
    for (const view of views) {
      expect(view.defs?.[OGRE]?.base).toEqual({ ...printed?.base, ...numbers[OGRE].base });
      expect(view.defs?.[OGRE]?.radiant).toEqual({ ...printed?.radiant, ...numbers[OGRE].radiant });
      // A card the fight gives no numbers is left to its catalog card.
      expect(view.defs?.[VANILLA]).toEqual(own[VANILLA]);
    }
    expect(new Set(views.map((view) => view.defs)).size).toBe(1);
    expect(CATALOG[OGRE]).toEqual(printed);

    // What the engine defines itself is kept: a Starship's definition.
    const ship = viewsOf(
      fightFrom({
        seed: "ship",
        p1: { units: [1, 2, 3].map((lane) => ({ card: TUG, lane })) },
        p2: { units: [{ card: VANILLA, lane: 1, stats: { attack: 3, health: 7 } }] },
        numbers,
      }),
    ).at(-1);
    const made = ship?.you.backrow.find((entry) => entry !== null);
    if (made?.faceDown !== false) throw new Error("no Starship in the backrow");
    expect(ship?.defs?.[made.defId]).toBeDefined();
    expect(ship?.defs?.[OGRE]?.base.attack).toBe(numbers[OGRE].base.attack);
  });

  it("R10354003 a launch is a board of its own, and what it does is the next one's", () => {
    const NORMALIZATION = "battlegrounds-098";
    const fight = fightFrom({
      seed: "launch",
      p1: { units: [{ card: NORMALIZATION, lane: 1 }, { card: TUG, lane: 2 }, { card: TUG, lane: 3 }] },
      p2: { units: [{ card: VANILLA, lane: 1, stats: { attack: 4, health: 8 }, buffs: { attack: 20, health: 70 } }] },
    });
    const views = viewsOf(fight);
    const at = views.findIndex(({ events }) => events.some(({ type }) => type === "starshipLaunched"));
    const [launch, after] = [views[at], views[at + 1]];
    if (launch === undefined || after === undefined) throw new Error("no launch");
    expect(launch.events.at(-1)?.type).toBe("starshipLaunched");
    expect(launch.you.backrow.some((slot) => slot !== null)).toBe(true);
    expect(launch.opponent.units[0]?.attack).toBe(24);
    expect(after.events.some(({ type }) => type === "buffed")).toBe(true);
    expect(after.opponent.units[0]?.attack).toBeLessThan(24);
    for (const [index, cause] of (after.causes ?? []).entries()) expect(cause.parent ?? -1).toBeLessThan(index);
    // Together they tell what the engine's one step did, and nothing twice.
    const told = views.flatMap(({ events }) => events);
    expect(told.filter(({ type }) => type === "starshipLaunched")).toHaveLength(1);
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
