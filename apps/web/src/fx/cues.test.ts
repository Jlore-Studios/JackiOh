// https://github.com/Jlore-Studios/JackiOh/blob/41a9e93012f74da140de19a0da2d1a7af53e49d4/docs/polish/1-animations.md, behaviors B8 to B22: the cue planner (S6) and its recipe table (S7).
// R200 (the effects layer paces nothing) and R202 (effects draw from the redacted stream only) are
// named here; the rulings index points at this file for both.
// Burst `count` and `power` come from `cues.ts`'s own TUNING table, so recipe comparisons drop them (B9
// checks how counts scale); the rest of a cue is S7's, compared exactly and, within a recipe, as a set.

import type { GameEvent, PlayerView } from "@jackioh/shared";
import { describe, expect, it, vi } from "vitest";

import { ANIMATIONS, MIN_ENTRY_MS, planEntries, type AnimationEntry } from "../game/animations.ts";
import { testid, type Side } from "../game/contract.ts";
import { damageFeel, UNIT_CHARGE_MS } from "../game/damageFeel.ts";
import { baseView, emptySide, fullBoardView, withEvents } from "../test/fixtures.ts";
import { envOf } from "../test/signatures.ts";
import { must } from "../test/stubServer.ts";
import {
  FX_ARROWS_TAIL_MS,
  FX_BANNER_TAIL_MS,
  FX_BURN_AT,
  FX_CALLOUT_MS,
  FX_CENTER,
  FX_CRACK_TAIL_MS,
  FX_DEATH_EMBER_AT,
  FX_DEATH_SMOKE_AT,
  FX_FATIGUE_FLIGHT_FRACTION,
  FX_FATIGUE_STREAK_AT,
  FX_HANDOVER_BANNER_MS,
  FX_HEAL_SPLAT_AT,
  FX_INTENSITY_SCALE,
  FX_LETHAL_LEAD_MAX_MS,
  FX_MANA_MAX_SPARKS,
  FX_MAX_PARTICLE_LIFE_MS,
  FX_MAX_TAIL_MS,
  FX_MEMORY_LIMIT,
  FX_MIND_CONTROL_FLIGHT_FRACTION,
  FX_MOTIF_PHASES,
  FX_OVERFLOW_FIZZLE_AT,
  FX_PLAY_HEAVY_TRAUMA,
  FX_PLAY_MASSIVE_TRAUMA,
  FX_PROJECTILE_FLIGHT_FRACTION,
  FX_RADIANT_BURST_AT,
  FX_RAYS_TAIL_MS,
  FX_EXECUTION_LEAD_MS,
  FX_RESULT_MS,
  FX_RING_MS,
  FX_SHAKE_MAX_PX,
  FX_LUNGE_STRIKE_AT,
  FX_SPELL_SHOT_LAUNCH_AT,
  FX_SLAM_AT,
  FX_SPLAT_HOLD_MS,
  FX_TRAP_BURST_AT,
} from "./constants.ts";
import { FLAVOR_LOOKS, chaosFlavor, type FlavorLook } from "./flavors.ts";
import { delayCues, planExecution, planFx, planHandover, planLethal, planResult, playTrauma, traumaForShakePx } from "./cues.ts";
import { createFxMemory } from "./memory.ts";
import { sourceAnchor } from "./source.ts";
import { entranceEchoMs } from "./takeover.ts";
import type { FxAnchor, FxCardFacts, FxCue, FxPlanEnv, FxPoint } from "./types.ts";
import { stable } from "../test/fxPlan.ts";

/* Fixture ids, read off the M5-T1 board rather than guessed */

const VIEW: PlayerView = fullBoardView();

function unitId(side: Side, index: number): string {
  return must(VIEW[side].units[index], `${side} unit ${index}`).instanceId;
}

function handId(index: number): string {
  const hand = VIEW.you.hand;
  if (!Array.isArray(hand)) throw new Error("the viewer's own hand should be full cards");
  return must(hand[index], `hand card ${index}`).instanceId;
}

function backrowId(index: number): string {
  const slot = VIEW.you.backrow[index];
  if (slot === null || slot === undefined || slot.faceDown) throw new Error(`backrow ${index} is not face-up`);
  return slot.instanceId;
}

/** The viewer's lane-1 unit: Taunt only. */
const MINE = unitId("you", 0);
/** The viewer's lane-2 unit: every keyword, Poisonous included. */
const POISONER = unitId("you", 1);
const MINE_3 = unitId("you", 2);
/** The opponent's lane-1 unit: Divine Shield only. */
const ENEMY = unitId("opponent", 0);
const ENEMY_2 = unitId("opponent", 1);
const HAND = handId(0);
const HAND_2 = handId(1);
/** The viewer's face-up Field Spell in backrow lane 1. */
const FIELD_SPELL = backrowId(0);
/** The viewer's face-up Trap in backrow lane 5. */
const MY_TRAP = backrowId(4);
/** The viewer's face-up Field Trap in backrow lane 2. */
const MY_FIELD_TRAP = backrowId(1);

/* Anchors and expected cues, in S7's notation */

type Loose = Record<string, unknown>;

const T = FX_MAX_TAIL_MS;
/** A second D for every row: nothing it is multiplied by lands on a .5 tie. */
const ODD_D = 732;
const r = Math.round;

function tid(value: string, point?: FxPoint): FxAnchor {
  return point === undefined ? { kind: "testid", testid: value } : { kind: "testid", testid: value, at: point };
}

const FOOT: FxPoint = { x: 0.5, y: 1 };
const CENTER: FxAnchor = { kind: "viewport", at: { x: FX_CENTER.x, y: FX_CENTER.y } };
const cardT = (id: string, point?: FxPoint): FxAnchor => tid(testid.card(id), point);
const handCardT = (id: string): FxAnchor => tid(testid.handCard(id));
const heroT = (side: Side): FxAnchor => tid(testid.hero(side));
const zoneT = (side: Side, row: "units" | "backrow", lane: number): FxAnchor => tid(testid.zone(side, row, lane));
const crystal = (side: Side, index: number): FxAnchor => ({ kind: "crystal", side, index });

function round6(value: number): number {
  return Math.round(value * 1e6) / 1e6;
}

function burst(preset: string, at: FxAnchor, spread: string, delayMs: number, colors?: readonly string[]): Loose {
  return { kind: "burst", preset, at, spread, delayMs, ...(colors === undefined ? {} : { colors }) };
}
function ring(preset: string, at: FxAnchor, delayMs: number, D: number): Loose {
  return { kind: "ring", preset, at, delayMs, durationMs: Math.min(FX_RING_MS, D - delayMs + T) };
}
function rays(tone: string, at: FxAnchor, delayMs: number, D: number): Loose {
  return { kind: "rays", tone, at, delayMs, durationMs: D - delayMs + FX_RAYS_TAIL_MS };
}
function splat(tone: string, amount: number, at: FxAnchor, delayMs: number, D: number, link?: { from: string; to: string; play?: string }): Loose {
  return { kind: "splat", tone, amount, at, delayMs, durationMs: D - delayMs + FX_SPLAT_HOLD_MS, ...(link === undefined ? {} : { link }) };
}
function crack(at: FxAnchor, delayMs: number, D: number): Loose {
  return { kind: "crack", at, delayMs, durationMs: D - delayMs + FX_CRACK_TAIL_MS };
}
function sheen(at: FxAnchor, D: number): Loose {
  return { kind: "sheen", at, delayMs: 0, durationMs: D };
}
function ghost(from: FxAnchor, to: FxAnchor, D: number): Loose {
  return { kind: "ghost", from, to, delayMs: 0, durationMs: D };
}
function arrows(direction: "up" | "down", at: FxAnchor, D: number): Loose {
  return { kind: "arrows", direction, at, delayMs: 0, durationMs: D + FX_ARROWS_TAIL_MS };
}
function projectile(preset: string, from: FxAnchor, to: FxAnchor, flightMs: number): Loose {
  return { kind: "projectile", preset, from, to, delayMs: 0, flightMs, density: 1 };
}
function shot(look: FlavorLook, from: FxAnchor, to: FxAnchor, delayMs: number, flightMs: number): Loose {
  return {
    kind: "shot",
    shot: look.projectile,
    colors: look.colors,
    preset: look.particle,
    from,
    to,
    delayMs,
    flightMs,
    density: 1,
  };
}
function shake(trauma: number, delayMs: number): Loose {
  return { kind: "shake", trauma: round6(trauma), delayMs };
}
function banner(text: string, tone: string, durationMs: number): Loose {
  return { kind: "banner", text, tone, delayMs: 0, durationMs };
}

/** A cue minus the TUNING-owned burst fields, with trauma rounded so float order cannot matter. */
function shape(cue: FxCue): Loose {
  if (cue.kind === "burst") {
    const { count: _count, power: _power, ...rest } = cue;
    return rest;
  }
  if (cue.kind === "shake") return { ...cue, trauma: round6(cue.trauma) };
  return { ...cue };
}

function sortCues(cues: readonly Loose[]): Loose[] {
  return [...cues].sort((a, b) => (stable(a) < stable(b) ? -1 : stable(a) > stable(b) ? 1 : 0));
}

function expectCues(actual: readonly FxCue[], expected: readonly Loose[]): void {
  expect(sortCues(actual.map(shape))).toEqual(sortCues(expected));
}

function shakesOf(cues: readonly FxCue[]): number[] {
  return cues.flatMap((cue) => (cue.kind === "shake" ? [cue.trauma] : []));
}

/* Planning helpers */

function catalog(facts: Record<string, FxCardFacts>): FxPlanEnv["card"] {
  return (defId) => facts[defId];
}

function entryFor(events: readonly GameEvent[], view: PlayerView, D: number): AnimationEntry {
  const entries = planEntries(events, view, false);
  expect(entries, "these events should plan exactly one entry").toHaveLength(1);
  return { ...must(entries[0], "an entry"), durationMs: D };
}

type PlanOptions = { view?: PlayerView; env?: FxPlanEnv; prime?: readonly GameEvent[] };

/** What the FX layer does on `start`: remember the entry's events, then plan it (S6). */
function plan(events: readonly GameEvent[], D: number, options: PlanOptions = {}): FxCue[] {
  const view = withEvents(options.view ?? fullBoardView(), [...events]);
  const env = options.env ?? envOf();
  if (options.prime !== undefined) env.memory.remember(options.prime);
  const entry = entryFor(events, view, D);
  env.memory.remember(entry.events);
  return planFx(entry, view, env);
}

/** Runs `check` at the row's own table duration and at `ODD_D`. */
function forDs(type: GameEvent["type"], check: (D: number) => void): void {
  for (const D of [ANIMATIONS[type].durationMs, ODD_D]) check(D);
}

const dmg = (sourceId: string | null, targetId: string, amount: number, combat: boolean): GameEvent => ({
  type: "damage",
  sourceId,
  targetId,
  amount,
  combat,
});

const summon = (player: "p1" | "p2", instanceId: string, defId: string, row: "units" | "backrow", lane: number): GameEvent => ({
  type: "summoned",
  player,
  instanceId,
  defId,
  row,
  lane,
});

const played = (player: "p1" | "p2", instanceId: string, defId = "core-002"): GameEvent => ({
  type: "cardPlayed",
  player,
  instanceId,
  defId,
  costPaid: 1,
});

/* One sample per recipe branch, for the property checks */

type Sample = { name: string; events: GameEvent[]; prime?: GameEvent[]; card?: FxPlanEnv["card"] };

const FACTS: Record<string, FxCardFacts> = {
  "core-002": { rarity: "Common", attack: 1, health: 2 },
  "core-090": { rarity: "Legendary", attack: 6, health: 6 },
  "core-095": { rarity: "Mythic", attack: 12, health: 12 },
  "core-040": { rarity: "Epic", attack: 5, health: 5 },
};

function samples(): Sample[] {
  return [
    { name: "the viewer casts from hand", events: [played("p1", HAND)] },
    { name: "the opponent casts", events: [played("p2", "hidden", "hidden")] },
    { name: "a Legendary is played and summoned", events: [played("p1", HAND, "core-090"), summon("p1", HAND, "core-090", "units", 3)], card: catalog(FACTS) },
    { name: "a Mythic is summoned", events: [summon("p2", "n7", "core-095", "units", 2)], card: catalog(FACTS) },
    { name: "an Epic is summoned", events: [summon("p1", "n9", "core-040", "units", 4)], card: catalog(FACTS) },
    { name: "a backrow card is set", events: [summon("p2", "hidden", "hidden", "backrow", 3)] },
    { name: "a spell burns a hero", events: [dmg(HAND, "hero-p2", 6, false)] },
    { name: "a poisonous ping", events: [dmg(POISONER, ENEMY, 3, false)] },
    { name: "a remembered caster deals damage", events: [dmg("s42", ENEMY_2, 4, false)], prime: [played("p2", "s42", "core-070")] },
    {
      name: "a remembered trap deals damage",
      events: [dmg("t77", "hero-p2", 5, false)],
      prime: [{ type: "trapFired", instanceId: "t77", defId: "core-084", controller: "p1", row: "backrow", lane: 3 }],
    },
    { name: "combat damage to a hero", events: [dmg(MINE, "hero-p2", 20, true)] },
    { name: "health lost", events: [{ type: "healthLost", player: "p1", amount: 3 }] },
    { name: "a hero is healed", events: [{ type: "healed", targetId: "hero-p1", amount: 5 }] },
    { name: "divine shield lost", events: [{ type: "divineShieldLost", instanceId: ENEMY }] },
    { name: "a unit is destroyed", events: [{ type: "destroyed", instanceId: MINE_3, defId: "core-017", owner: "p1", controller: "p1", attack: 1, maxHealth: 6, killerId: null }] },
    { name: "a card is destroyed off the board", events: [{ type: "destroyed", instanceId: "gone", defId: "core-017", owner: "p2", controller: "p2", attack: 1, maxHealth: 1, killerId: null }] },
    { name: "a unit is exiled", events: [{ type: "exiled", instanceId: ENEMY_2, defId: "core-013", owner: "p2" }] },
    { name: "a unit is bounced", events: [{ type: "bounced", instanceId: MINE_3, defId: "core-017", owner: "p1" }] },
    { name: "a card is burned", events: [{ type: "burned", instanceId: "hidden", defId: "hidden", owner: "p2" }] },
    { name: "a readable card is burned", events: [{ type: "burned", instanceId: "cB", defId: "core-041", owner: "p1" }] },
    { name: "the viewer fatigues", events: [{ type: "fatigue", player: "p1", count: 1, amount: 1 }] },
    { name: "the opponent fatigues", events: [{ type: "fatigue", player: "p2", count: 7, amount: 7 }] },
    { name: "a full library refuses a copy", events: [{ type: "libraryOverflow", player: "p2", instanceId: "c80", defId: "token-super-virus", outcome: "notCreated" }] },
    { name: "a full library sends a card to the graveyard", events: [{ type: "libraryOverflow", player: "p1", instanceId: "c81", defId: "core-017", outcome: "graveyard" }] },
    { name: "a full library ends a hidden token", events: [{ type: "libraryOverflow", player: "p2", instanceId: "hidden", defId: "hidden", outcome: "ceased" }] },
    { name: "a hand card is discarded", events: [{ type: "discarded", instanceId: HAND, defId: "core-002", owner: "p1" }] },
    { name: "a card is drawn", events: [{ type: "drawn", player: "p1", instanceId: "cY", defId: "core-055" }] },
    { name: "a card is added to hand", events: [{ type: "addedToHand", player: "p2", instanceId: "hidden", defId: "hidden" }] },
    { name: "a card is shuffled in", events: [{ type: "shuffledIn", player: "p1", instanceId: "cW", defId: "core-070", position: 3 }] },
    { name: "a buff", events: [{ type: "buffed", instanceId: MINE_3, attack: 2, health: 1 }] },
    { name: "a debuff", events: [{ type: "buffed", instanceId: ENEMY, attack: -2, health: 0 }] },
    { name: "divine shield granted", events: [{ type: "keywordGranted", instanceId: MINE_3, keyword: { kind: "Divine Shield" } }] },
    { name: "poisonous granted", events: [{ type: "keywordGranted", instanceId: MINE_3, keyword: { kind: "Poisonous" } }] },
    { name: "taunt granted", events: [{ type: "keywordGranted", instanceId: MINE_3, keyword: { kind: "Taunt" } }] },
    { name: "rush granted", events: [{ type: "keywordGranted", instanceId: MINE_3, keyword: { kind: "Rush" } }] },
    { name: "taunt lost", events: [{ type: "keywordGranted", instanceId: ENEMY, keyword: { kind: "Taunt" }, lost: true }] },
    { name: "a plague counter", events: [{ type: "counterChanged", instanceId: ENEMY, counter: "plague", value: 2 }] },
    { name: "a grade counter", events: [{ type: "counterChanged", instanceId: MINE_3, counter: "grade", value: 1 }] },
    { name: "a cost change", events: [{ type: "costChanged", instanceId: HAND, cost: 0 }] },
    { name: "a modifier added", events: [{ type: "modifierChanged", player: "p2", modifierId: "m9", added: true }] },
    { name: "radiant on the field", events: [{ type: "radiantSet", instanceId: POISONER, defId: "core-011", zone: { z: "field", player: "p1", row: "units", lane: 2 } }] },
    { name: "radiant in the opponent's hand", events: [{ type: "radiantSet", instanceId: "hidden", defId: "hidden", zone: { z: "hand", player: "p2" } }] },
    { name: "a transform", events: [{ type: "transformed", instanceId: MINE_3, fromDefId: "core-017", toDefId: "token-sheep", newInstanceId: "c90" }] },
    { name: "a three-way fuse", events: [{ type: "fused", instanceIds: [MINE, POISONER, MINE_3], resultInstanceId: "c91", defId: "core-088" }] },
    { name: "mind control", events: [{ type: "controlChanged", instanceId: ENEMY, controller: "p1", row: "units", lane: 4 }] },
    { name: "a lock", events: [{ type: "locked", player: "p2", row: "units", lane: 2 }] },
    { name: "the viewer's trap fires", events: [{ type: "trapFired", instanceId: MY_TRAP, defId: "core-084", controller: "p1", row: "backrow", lane: 5 }] },
    { name: "a hidden trap fires", events: [{ type: "trapFired", instanceId: "hidden", defId: "hidden", controller: "p2", row: "backrow", lane: 4 }] },
    { name: "an attack is declared", events: [{ type: "attackDeclared", attackerId: MINE, targetId: ENEMY, forced: false }] },
    { name: "an attack is canceled", events: [{ type: "attackCancelled", attackerId: MINE, targetId: ENEMY, byInstanceId: "b5" }] },
    { name: "the opponent's mana refills", events: [{ type: "manaChanged", player: "p2", current: 3, max: 3 }] },
    { name: "mana far past the spark cap", events: [{ type: "manaChanged", player: "p1", current: 30, max: 30 }] },
    { name: "the viewer's turn starts", events: [{ type: "turnStarted", player: "p1", turn: 5 }] },
    { name: "the opponent's turn starts", events: [{ type: "turnStarted", player: "p2", turn: 6 }] },
    { name: "a turn auto-ends", events: [{ type: "turnAutoEnded", player: "p1", turn: 5 }] },
  ];
}

function prepare(sample: Sample, intensity: number = FX_INTENSITY_SCALE.normal) {
  const view = withEvents(fullBoardView(), sample.events);
  const env = envOf({ intensity, card: sample.card ?? (() => undefined) });
  if (sample.prime !== undefined) env.memory.remember(sample.prime);
  const entry = entryFor(sample.events, view, ANIMATIONS[must(sample.events[0], "an event").type].durationMs);
  env.memory.remember(entry.events);
  return { entry, view, env };
}

function planSample(sample: Sample, D: number, intensity: number = FX_INTENSITY_SCALE.normal): FxCue[] {
  const { entry, view, env } = prepare(sample, intensity);
  return planFx({ ...entry, durationMs: D }, view, env);
}

/* B8: R200, every cue lands inside its entry */

describe("B8 timing bounds", () => {
  it("R200 every planned cue starts inside its entry and ends within FX_MAX_TAIL_MS of the entry's end, for every D from MIN_ENTRY_MS to 1400 ms", () => {
    const problems: string[] = [];
    for (const sample of samples()) {
      const { entry, view, env } = prepare(sample);
      for (let D = MIN_ENTRY_MS; D <= 1400 && problems.length < 20; D += 1) {
        for (const cue of planFx({ ...entry, durationMs: D }, view, env)) {
          const where = `${sample.name} at D=${D}: ${JSON.stringify(cue)}`;
          if (!(cue.delayMs >= 0 && cue.delayMs <= D)) problems.push(`delay outside [0, D]: ${where}`);
          if (cue.kind === "projectile" && !(cue.delayMs + cue.flightMs <= D)) problems.push(`lands after the entry ends: ${where}`);
          if ("durationMs" in cue && !(cue.delayMs + cue.durationMs <= D + T)) problems.push(`outlives the tail: ${where}`);
        }
      }
    }
    expect(problems).toEqual([]);
  });

  it("B8 every sample plans at least one cue, so the bounds above are not vacuous", () => {
    for (const sample of samples()) {
      expect(planSample(sample, MIN_ENTRY_MS).length, sample.name).toBeGreaterThan(0);
      expect(planSample(sample, 1400).length, sample.name).toBeGreaterThan(0);
    }
  });

  it("B8 every planned delay, flight and duration is a whole number of milliseconds", () => {
    for (const sample of samples()) {
      for (const D of [MIN_ENTRY_MS, 333, ODD_D, 1399]) {
        for (const cue of planSample(sample, D)) {
          const times = [cue.delayMs];
          if (cue.kind === "projectile") times.push(cue.flightMs);
          if ("durationMs" in cue) times.push(cue.durationMs);
          for (const ms of times) expect(Number.isInteger(ms), `${sample.name} at D=${D}: ${JSON.stringify(cue)}`).toBe(true);
        }
      }
    }
  });

  it("B8 every tail constant fits inside the tail bound T", () => {
    expect(FX_MAX_PARTICLE_LIFE_MS).toBeLessThanOrEqual(T);
    for (const tail of [FX_SPLAT_HOLD_MS, FX_RAYS_TAIL_MS, FX_ARROWS_TAIL_MS, FX_CRACK_TAIL_MS, FX_BANNER_TAIL_MS, FX_RING_MS]) {
      expect(tail).toBeLessThanOrEqual(T);
    }
  });
});

/* B9: intensity */

describe("B9 intensity", () => {
  const LEVELS = [FX_INTENSITY_SCALE.low, FX_INTENSITY_SCALE.normal, FX_INTENSITY_SCALE.high] as const;

  it("B9 burst counts grow with intensity: every burst low <= normal <= high, and the totals strictly", () => {
    const totals = [0, 0, 0];
    for (const sample of samples()) {
      const [low, normal, high] = LEVELS.map((level) => planSample(sample, 400, level));
      expect(low?.map((c) => c.kind), sample.name).toEqual(normal?.map((c) => c.kind));
      expect(high?.map((c) => c.kind), sample.name).toEqual(normal?.map((c) => c.kind));
      (normal ?? []).forEach((cue, index) => {
        if (cue.kind !== "burst") return;
        const lo = low?.[index];
        const hi = high?.[index];
        if (lo?.kind !== "burst" || hi?.kind !== "burst") throw new Error(`${sample.name}: bursts do not line up`);
        expect(lo.count, sample.name).toBeLessThanOrEqual(cue.count);
        expect(cue.count, sample.name).toBeLessThanOrEqual(hi.count);
        totals[0] = (totals[0] ?? 0) + lo.count;
        totals[1] = (totals[1] ?? 0) + cue.count;
        totals[2] = (totals[2] ?? 0) + hi.count;
      });
    }
    expect(totals[0]).toBeLessThan(totals[1] ?? 0);
    expect(totals[1]).toBeLessThan(totals[2] ?? 0);
  });

  it("B9 every burst count is a whole number of at least 1, even at low intensity", () => {
    for (const sample of samples()) {
      for (const level of LEVELS) {
        for (const cue of planSample(sample, 400, level)) {
          if (cue.kind !== "burst") continue;
          expect(Number.isInteger(cue.count), sample.name).toBe(true);
          expect(cue.count, sample.name).toBeGreaterThanOrEqual(1);
        }
      }
    }
  });

  it("B9 shake trauma is the normal trauma times the intensity, capped at 1", () => {
    let checked = 0;
    for (const sample of samples()) {
      const normal = shakesOf(planSample(sample, 400, FX_INTENSITY_SCALE.normal));
      const low = shakesOf(planSample(sample, 400, FX_INTENSITY_SCALE.low));
      const high = shakesOf(planSample(sample, 400, FX_INTENSITY_SCALE.high));
      expect(low.length, sample.name).toBe(normal.length);
      expect(high.length, sample.name).toBe(normal.length);
      normal.forEach((trauma, index) => {
        expect(low[index], sample.name).toBeCloseTo(Math.min(1, trauma * FX_INTENSITY_SCALE.low), 6);
        expect(high[index], sample.name).toBeCloseTo(Math.min(1, trauma * FX_INTENSITY_SCALE.high), 6);
        checked += 1;
      });
    }
    expect(checked, "some samples must shake").toBeGreaterThan(3);
  });

  it("B9 damage-tier board shake is separate from the effects director's intensity shake", () => {
    const cues = plan([dmg(MINE, "hero-p2", 6, true)], 300, { env: envOf({ intensity: FX_INTENSITY_SCALE.high }) });
    expect(shakesOf(cues)).toEqual([]);
  });

  it("B9 intensity 0 plans nothing for any sample", () => {
    for (const sample of samples()) {
      expect(planSample(sample, 400, FX_INTENSITY_SCALE.off), sample.name).toEqual([]);
    }
  });

  it("B9 a negative intensity plans nothing", () => {
    for (const sample of samples()) {
      expect(planSample(sample, 400, -1), sample.name).toEqual([]);
    }
  });
});

/* B10 to B12: impact */

describe("B10 spell projectiles", () => {
  it("B10 a non-combat damage from a rendered unit fires its flavor's shot and lands every impact at the landing", () => {
    forDs("damage", (D) => {
      const launch = r(FX_SPELL_SHOT_LAUNCH_AT * D);
      const hustle = FLAVOR_LOOKS.Hustle;
      expectCues(plan([dmg(MINE, ENEMY, 4, false)], D), [
        shot(hustle, cardT(MINE), cardT(ENEMY), launch, D - launch),
        burst("spark", cardT(ENEMY), "point", D),
        splat("damage", 4, cardT(ENEMY), D, D, { from: testid.card(MINE), to: testid.card(ENEMY) }),
        burst(hustle.particle, cardT(ENEMY), "area", D),
      ]);
    });
  });

  it("B10 combat damage flies nothing and impacts at 0", () => {
    forDs("damage", (D) => {
      const cues = plan([dmg(MINE, ENEMY, 4, true)], D);
      expect(cues.some((c) => c.kind === "projectile")).toBe(false);
      expectCues(cues, [burst("spark", cardT(ENEMY), "point", 0), splat("damage", 4, cardT(ENEMY), 0, D, { from: testid.card(MINE), to: testid.card(ENEMY) })]);
    });
  });

  it("B10 a source that resolves to its own target flies nothing", () => {
    expectCues(plan([dmg(ENEMY, ENEMY, 4, false)], 300), [
      burst("spark", cardT(ENEMY), "point", 0),
      splat("damage", 4, cardT(ENEMY), 0, 300, { from: testid.card(ENEMY), to: testid.card(ENEMY) }),
    ]);
  });

  it("B10 a null or unknown source flies nothing and impacts at 0", () => {
    for (const source of [null, "nowhere"]) {
      expectCues(plan([dmg(source, ENEMY, 4, false)], 300), [
        burst("spark", cardT(ENEMY), "point", 0),
        splat("damage", 4, cardT(ENEMY), 0, 300),
      ]);
    }
  });

  it("B10 damage to a target the view does not render plans nothing", () => {
    expect(plan([dmg(MINE, "nowhere", 6, false)], 300)).toEqual([]);
    expect(plan([dmg(MINE, "nowhere", 6, true)], 300)).toEqual([]);
  });

  it("Issue #9800 links a damage splat to its cause and target", () => {
    const linkOf = (sourceId: string | null, targetId: string): { from: string; to: string } | undefined => {
      const found = plan([dmg(sourceId, targetId, 4, true)], 300).find((cue) => cue.kind === "splat");
      if (found === undefined || found.kind !== "splat") throw new Error("a damage splat");
      return found.link;
    };
    expect(linkOf(MINE, ENEMY)).toEqual({ from: testid.card(MINE), to: testid.card(ENEMY) });
    expect(linkOf(MINE, "hero-p2")).toEqual({ from: testid.card(MINE), to: testid.hero("opponent") });
    // A hidden, null or unknown source stamps nothing (R202).
    expect(linkOf("hidden", ENEMY)).toBeUndefined();
    expect(linkOf(null, ENEMY)).toBeUndefined();
    expect(linkOf("nowhere", ENEMY)).toBeUndefined();
  });

  it("Issue #9800 links each sweep fog-hit splat to the sweep source", () => {
    const foes = [0, 1, 2, 3, 4].map((index) => unitId("opponent", index));
    const cues = plan(foes.map((target) => dmg(MINE, target, 4, false)), 400);
    const splats = cues.filter((cue) => cue.kind === "splat");
    expect(splats).toHaveLength(foes.length);
    for (const [at, target] of foes.entries()) {
      const splat = splats[at];
      if (splat === undefined || splat.kind !== "splat") throw new Error("a fog-hit splat");
      expect(splat.link).toEqual({ from: testid.card(MINE), to: testid.card(target) });
    }
  });

  it("B10 a hand card fires from its hero and a backrow card from its zone, in their flavors", () => {
    const launch = r(FX_SPELL_SHOT_LAUNCH_AT * 300);
    const physical = FLAVOR_LOOKS.Physical;
    expectCues(plan([dmg(HAND, "hero-p2", 2, false)], 300), [
      shot(physical, heroT("you"), heroT("opponent"), launch, 300 - launch),
      burst("spark", heroT("opponent"), "point", 300),
      splat("damage", 2, heroT("opponent"), 300, 300, { from: testid.handCard(HAND), to: testid.hero("opponent") }),
      burst(physical.particle, heroT("opponent"), "area", 300),
    ]);
    expectCues(plan([dmg(FIELD_SPELL, ENEMY_2, 2, false)], 300), [
      shot(physical, cardT(FIELD_SPELL), cardT(ENEMY_2), launch, 300 - launch),
      burst("spark", cardT(ENEMY_2), "point", 300),
      splat("damage", 2, cardT(ENEMY_2), 300, 300, { from: testid.card(FIELD_SPELL), to: testid.card(ENEMY_2) }),
      burst(physical.particle, cardT(ENEMY_2), "area", 300),
    ]);
  });
});

describe("B11 damage splats and tier particles", () => {
  it("B11 damage plans a damage splat with the event's amount and a spark burst at the target", () => {
    for (const amount of [1, 3, 6, 20]) {
      for (const [targetId, anchor, to] of [
        [ENEMY, cardT(ENEMY), testid.card(ENEMY)],
        ["hero-p2", heroT("opponent"), testid.hero("opponent")],
        ["hero-p1", heroT("you"), testid.hero("you")],
      ] as const) {
        const cues = plan([dmg(MINE, targetId, amount, true)], 300);
        const shapes = cues.map(shape);
        expect(shapes, `${amount} on ${targetId}`).toContainEqual(splat("damage", amount, anchor, 0, 300, { from: testid.card(MINE), to }));
        expect(shapes, `${amount} on ${targetId}`).toContainEqual(burst("spark", anchor, "point", 0));
      }
    }
  });

  it("B11 B35 a Tiny or Normal hit leaves the board still; from Moderate up it shakes by DAMAGE_FEEL's shakePx", () => {
    for (const amount of [1, 2, 3, 6]) {
      expect(shakesOf(plan([dmg(MINE, ENEMY, amount, true)], 300)), `unit ${amount}`).toEqual([]);
      expect(shakesOf(plan([dmg(MINE, "hero-p2", amount, true)], 300)), `hero ${amount}`).toEqual([]);
    }
    for (const amount of [7, 10, 20]) {
      const want = traumaForShakePx(damageFeel(amount).shakePx);
      expect(want, `amount ${amount} has a shake`).toBeGreaterThan(0);
      expect(shakesOf(plan([dmg(MINE, ENEMY, amount, true)], 300)), `unit ${amount}`).toEqual([want]);
      expect(shakesOf(plan([dmg(MINE, "hero-p2", amount, true)], 300)), `hero ${amount}`).toEqual([want]);
    }
    expect(traumaForShakePx(FX_SHAKE_MAX_PX), "the largest shake is full trauma").toBe(1);
  });

  it("B11 Moderate adds dust, Big makes a heavier spark burst, and GIGA adds a board-wide shockwave", () => {
    const moderate = plan([dmg(MINE, ENEMY, 8, true)], 300);
    expect(moderate.some((cue) => cue.kind === "burst" && cue.preset === "dust")).toBe(true);
    const big = plan([dmg(MINE, ENEMY, 15, true)], 300);
    const bigSpark = big.find((cue) => cue.kind === "burst" && cue.preset === "spark");
    const normalSpark = plan([dmg(MINE, ENEMY, 5, true)], 300).find((cue) => cue.kind === "burst" && cue.preset === "spark");
    expect(bigSpark?.kind === "burst" && normalSpark?.kind === "burst" ? bigSpark.count > normalSpark.count : false).toBe(true);
    const giga = plan([dmg(MINE, ENEMY, 25, true)], 300);
    expect(giga.some((cue) => cue.kind === "ring" && cue.at.kind === "viewport")).toBe(true);
  });

  it("B11 zero damage plans no splat and no shake", () => {
    const cues = plan([dmg(MINE, ENEMY, 0, true)], 300);
    expect(cues.some((c) => c.kind === "splat")).toBe(false);
    expect(shakesOf(cues)).toEqual([]);
    expectCues(cues, [burst("spark", cardT(ENEMY), "point", 0)]);
  });
});

describe("R5865550 a critical strike's splat", () => {
  it("R5865550 a crit's damage plans its splat marked crit, a combat hit's and a spell's alike, and a plain hit's unmarked", () => {
    const splats = (event: GameEvent): Loose[] => plan([event], 300).filter((cue) => cue.kind === "splat").map(shape);
    const crit = (event: GameEvent): GameEvent => ({ ...event, crit: true }) as GameEvent;
    expect(splats(crit(dmg(MINE, ENEMY, 6, true)))).toEqual([
      { ...splat("damage", 6, cardT(ENEMY), 0, 300, { from: testid.card(MINE), to: testid.card(ENEMY) }), crit: true },
    ]);
    expect(splats(crit(dmg(null, "hero-p2", 4, false)))).toEqual([{ ...splat("damage", 4, heroT("opponent"), 0, 300), crit: true }]);
    expect(splats(dmg(MINE, ENEMY, 6, true))).toEqual([splat("damage", 6, cardT(ENEMY), 0, 300, { from: testid.card(MINE), to: testid.card(ENEMY) })]);
    expect(splats(dmg(MINE, ENEMY, 6, true))[0]).not.toHaveProperty("crit");
  });
});

describe("B12 poison", () => {
  it("B12 the fixture's second unit is Poisonous and the first is not", () => {
    const [first, second] = VIEW.you.units;
    expect(second?.keywords.some((k) => k.kind === "Poisonous")).toBe(true);
    expect(first?.keywords.some((k) => k.kind === "Poisonous")).toBe(false);
  });

  it("R2789000 B12 a Poisonous source's hit plans no poison burst: it fires its flavor's shot as any source does", () => {
    forDs("damage", (D) => {
      const launch = r(FX_SPELL_SHOT_LAUNCH_AT * D);
      const physical = FLAVOR_LOOKS.Physical;
      expectCues(plan([dmg(POISONER, ENEMY, 3, false)], D), [
        shot(physical, cardT(POISONER), cardT(ENEMY), launch, D - launch),
        burst("spark", cardT(ENEMY), "point", D),
        splat("damage", 3, cardT(ENEMY), D, D, { from: testid.card(POISONER), to: testid.card(ENEMY) }),
        burst(physical.particle, cardT(ENEMY), "area", D),
      ]);
    });
  });

  it("R2789000 B12 a Poisonous source in combat plans no poison burst either: the view's keywords are no longer read", () => {
    expectCues(plan([dmg(POISONER, ENEMY, 7, true)], 300), [
      burst("spark", cardT(ENEMY), "point", 0),
      splat("damage", 7, cardT(ENEMY), 0, 300, { from: testid.card(POISONER), to: testid.card(ENEMY) }),
      burst("dust", cardT(ENEMY, FOOT), "area", 0),
      shake(traumaForShakePx(damageFeel(7).shakePx), 0),
    ]);
  });

  it("B12 a source without Poisonous adds no poison burst and fires its flavor", () => {
    const cues = plan([dmg(MINE, ENEMY, 3, false)], 300);
    expect(cues.some((c) => "preset" in c && c.preset === "poison")).toBe(false);
    expect(cues.find((c) => c.kind === "shot")).toMatchObject({ preset: FLAVOR_LOOKS.Hustle.particle });
  });

  it("R2789000 B12 a death keyed `via: Poisonous` plans the poison burst at 0, and one with no `via` plans none", () => {
    const died = (via?: "Poisonous"): GameEvent => ({
      type: "destroyed",
      instanceId: ENEMY,
      defId: "core-008",
      owner: "p2",
      controller: "p2",
      attack: 4,
      maxHealth: 4,
      killerId: POISONER,
      ...(via === undefined ? {} : { via }),
    });
    const poisons = (cues: readonly FxCue[]): FxCue[] => cues.filter((c) => c.kind === "burst" && c.preset === "poison");
    for (const D of [ANIMATIONS.destroyed.durationMs, ODD_D]) {
      expect(poisons(plan([died("Poisonous")], D)).map((c) => `${c.kind}@${String(c.delayMs)}`)).toEqual(["burst@0"]);
      expect(poisons(plan([died()], D))).toEqual([]);
    }
  });
});

/* B13: sources and memory */

describe("B13 sourceAnchor and memory", () => {
  it("B13 a rendered instance comes first: a unit, a face-up backrow card or a card in the viewer's hand", () => {
    const memory = createFxMemory();
    expect(sourceAnchor(MINE, VIEW, memory)).toEqual({ anchor: cardT(MINE), kind: "unit" });
    expect(sourceAnchor(ENEMY, VIEW, memory)).toEqual({ anchor: cardT(ENEMY), kind: "unit" });
    expect(sourceAnchor(FIELD_SPELL, VIEW, memory)).toEqual({ anchor: cardT(FIELD_SPELL), kind: "backrow" });
    expect(sourceAnchor(HAND, VIEW, memory)).toEqual({ anchor: handCardT(HAND), kind: "hand" });
  });

  it("B13 then the zone of a trap remembered from an earlier trapFired", () => {
    const memory = createFxMemory();
    memory.remember([{ type: "trapFired", instanceId: "t77", defId: "core-084", controller: "p1", row: "backrow", lane: 3 }]);
    expect(sourceAnchor("t77", VIEW, memory)).toEqual({ anchor: zoneT("you", "backrow", 3), kind: "trap" });
    memory.remember([{ type: "trapFired", instanceId: "t78", defId: "core-085", controller: "p2", row: "backrow", lane: 4 }]);
    expect(sourceAnchor("t78", VIEW, memory)).toEqual({ anchor: zoneT("opponent", "backrow", 4), kind: "trap" });
  });

  it("B13 then the hero of the player remembered from its cardPlayed", () => {
    const memory = createFxMemory();
    memory.remember([played("p2", "s42", "core-070"), played("p1", "s43", "core-071")]);
    expect(sourceAnchor("s42", VIEW, memory)).toEqual({ anchor: heroT("opponent"), kind: "hero" });
    expect(sourceAnchor("s43", VIEW, memory)).toEqual({ anchor: heroT("you"), kind: "hero" });
  });

  it("B13 then nothing: a null or unknown source has no anchor", () => {
    const memory = createFxMemory();
    expect(sourceAnchor(null, VIEW, memory)).toBeNull();
    expect(sourceAnchor("nowhere", VIEW, memory)).toBeNull();
    expect(sourceAnchor(MINE, baseView(), memory)).toBeNull();
  });

  it("B13 a rendered instance beats a remembered trap, and a remembered trap beats a remembered caster", () => {
    const memory = createFxMemory();
    memory.remember([
      { type: "trapFired", instanceId: MY_TRAP, defId: "core-084", controller: "p1", row: "backrow", lane: 5 },
      played("p2", "x1", "core-070"),
      { type: "trapFired", instanceId: "x1", defId: "core-071", controller: "p2", row: "backrow", lane: 2 },
    ]);
    expect(sourceAnchor(MY_TRAP, VIEW, memory)).toEqual({ anchor: cardT(MY_TRAP), kind: "backrow" });
    expect(sourceAnchor("x1", VIEW, memory)).toEqual({ anchor: zoneT("opponent", "backrow", 2), kind: "trap" });
  });

  it("B13 planFx flies arcane from a remembered trap zone and fire from a remembered caster's hero", () => {
    const flight = r(FX_PROJECTILE_FLIGHT_FRACTION * 300);
    expectCues(
      plan([dmg("t77", "hero-p2", 5, false)], 300, {
        prime: [{ type: "trapFired", instanceId: "t77", defId: "core-084", controller: "p1", row: "backrow", lane: 3 }],
      }),
      [
        projectile("arcane", zoneT("you", "backrow", 3), heroT("opponent"), flight),
        burst("spark", heroT("opponent"), "point", flight),
        splat("damage", 5, heroT("opponent"), flight, 300, { from: testid.zone("you", "backrow", 3), to: testid.hero("opponent") }),
      ],
    );
    // #2793: a Spell whose table entry draws no motif on damage (Core #70 now bolts); Classic+'s pass keeps it so, or re-points this.
    expectCues(plan([dmg("s42", ENEMY_2, 4, false)], 300, { prime: [played("p2", "s42", "classicplus-015")] }), [
      projectile("fire", heroT("opponent"), cardT(ENEMY_2), flight),
      burst("spark", cardT(ENEMY_2), "point", flight),
      splat("damage", 4, cardT(ENEMY_2), flight, 300, { from: testid.hero("opponent"), to: testid.card(ENEMY_2), play: "s42" }),
    ]);
  });

  it("B13 without memory the same spell damage flies nothing", () => {
    const cues = plan([dmg("s42", ENEMY_2, 4, false)], 300);
    expect(cues.some((c) => c.kind === "projectile")).toBe(false);
  });

  it("B13 memory records the caster of each cardPlayed and the zone of each trapFired, and nothing else", () => {
    const memory = createFxMemory();
    memory.remember([
      played("p1", "a1"),
      { type: "trapFired", instanceId: "t1", defId: "core-084", controller: "p2", row: "backrow", lane: 4 },
      { type: "drawn", player: "p1", instanceId: "d1", defId: "core-055" },
      summon("p2", "s1", "core-040", "units", 1),
    ]);
    expect(memory.casterOf("a1")).toBe("p1");
    expect(memory.trapZoneOf("t1")).toEqual({ player: "p2", row: "backrow", lane: 4 });
    expect(memory.casterOf("t1")).toBeUndefined();
    expect(memory.trapZoneOf("a1")).toBeUndefined();
    expect(memory.casterOf("d1")).toBeUndefined();
    expect(memory.casterOf("s1")).toBeUndefined();
  });

  it("B13 memory.clear forgets every caster and trap", () => {
    const memory = createFxMemory();
    memory.remember([played("p1", "a1"), { type: "trapFired", instanceId: "t1", defId: "core-084", controller: "p2", row: "backrow", lane: 4 }]);
    memory.clear();
    expect(memory.casterOf("a1")).toBeUndefined();
    expect(memory.trapZoneOf("t1")).toBeUndefined();
    expect(sourceAnchor("a1", VIEW, memory)).toBeNull();
  });

  it("B13 memory evicts the oldest entry of a map once it holds its limit", () => {
    const memory = createFxMemory(2);
    memory.remember([played("p1", "a1")]);
    memory.remember([played("p2", "a2"), played("p1", "a3")]);
    expect(memory.casterOf("a1")).toBeUndefined();
    expect(memory.casterOf("a2")).toBe("p2");
    expect(memory.casterOf("a3")).toBe("p1");

    const traps = createFxMemory(2);
    for (const [id, lane] of [["t1", 1], ["t2", 2], ["t3", 3]] as const) {
      traps.remember([{ type: "trapFired", instanceId: id, defId: "core-084", controller: "p1", row: "backrow", lane }]);
    }
    expect(traps.trapZoneOf("t1")).toBeUndefined();
    expect(traps.trapZoneOf("t3")).toEqual({ player: "p1", row: "backrow", lane: 3 });
  });

  it("B13 the default memory keeps FX_MEMORY_LIMIT casters", () => {
    const memory = createFxMemory();
    for (let i = 0; i <= FX_MEMORY_LIMIT; i += 1) memory.remember([played("p1", `k${i}`)]);
    expect(memory.casterOf("k0")).toBeUndefined();
    expect(memory.casterOf("k1")).toBe("p1");
    expect(memory.casterOf(`k${FX_MEMORY_LIMIT}`)).toBe("p1");
  });
});

/* B14, B15: summon and cast */

describe("B14 summon", () => {
  const ZONE = testid.zone("you", "units", 3);

  function summonCues(facts: FxCardFacts | undefined, D: number, row: "units" | "backrow" = "units"): FxCue[] {
    const zoneLane = 3;
    // R2791000: a plain summon needs an empty zone (§3.2); lane 3 stands occupied, which would
    // draw the Stack beat over its occupant instead of the arrival alone.
    const empty = fullBoardView();
    if (row === "units") empty.you.units[zoneLane - 1] = null;
    else empty.you.backrow[zoneLane - 1] = null;
    return plan([summon("p1", "n1", "core-500", row, zoneLane)], D, {
      view: empty,
      env: envOf({ card: (defId) => (defId === "core-500" ? facts : undefined) }),
    });
  }

  it("B14 a Common unit plans a dust ring and a dust burst at the zone's foot at the slam, and no shake under 10 stats", () => {
    forDs("summoned", (D) => {
      const slam = r(FX_SLAM_AT * D);
      expectCues(summonCues({ rarity: "Common", attack: 2, health: 3 }, D), [
        ring("dust", tid(ZONE), slam, D),
        burst("dust", tid(ZONE, FOOT), "ring", slam),
      ]);
    });
  });

  it("B14 R2722001 R2803000 a Legendary adds legendary rays from 0, a gold burst and ring with its echo at the slam and FX_LEGENDARY_TRAUMA", () => {
    forDs("summoned", (D) => {
      const slam = r(FX_SLAM_AT * D);
      expectCues(summonCues({ rarity: "Legendary", attack: 1, health: 1 }, D), [
        ring("dust", tid(ZONE), slam, D),
        burst("dust", tid(ZONE, FOOT), "ring", slam),
        rays("legendary", tid(ZONE), 0, D),
        burst("gold", tid(ZONE), "area", slam),
        ring("gold", tid(ZONE), slam, D),
        // R2803000: the ring carries its echo, the same wave behind as the takeover's second shockwave.
        ring("gold", tid(ZONE), entranceEchoMs(D, slam), D),
        shake(0.7, slam),
      ]);
    });
  });

  it("B14 R2722001 a Mythic adds mythic rays, a prismatic burst and ring and FX_LEGENDARY_TRAUMA", () => {
    forDs("summoned", (D) => {
      const slam = r(FX_SLAM_AT * D);
      expectCues(summonCues({ rarity: "Mythic", attack: 2, health: 2 }, D), [
        ring("dust", tid(ZONE), slam, D),
        burst("dust", tid(ZONE, FOOT), "ring", slam),
        rays("mythic", tid(ZONE), 0, D),
        burst("prismatic", tid(ZONE), "area", slam),
        ring("prismatic", tid(ZONE), slam, D),
        shake(0.7, slam),
      ]);
    });
  });

  it("B14 slam trauma starts at 10 printed stats, grows 0.06 per stat and caps at 0.5", () => {
    const trauma = (attack: number, health: number) =>
      shakesOf(summonCues({ rarity: "Epic", attack, health }, 250)).map(round6);
    expect(trauma(4, 5)).toEqual([]);
    expect(trauma(5, 5)).toEqual([0.06]);
    expect(trauma(6, 6)).toEqual([0.18]);
    expect(trauma(10, 10)).toEqual([0.5]);
    expect(trauma(20, 20)).toEqual([0.5]);
  });

  it("B14 Legendary and Mythic trauma stacks on the slam trauma", () => {
    const slam = r(FX_SLAM_AT * 250);
    expect(shakesOf(summonCues({ rarity: "Legendary", attack: 5, health: 5 }, 250)).map(round6)).toEqual([0.76]);
    expect(shakesOf(summonCues({ rarity: "Mythic", attack: 6, health: 6 }, 250)).map(round6)).toEqual([0.88]);
    // A big Mythic slams as hard as a shake goes.
    expect(shakesOf(summonCues({ rarity: "Mythic", attack: 20, health: 20 }, 250)).map(round6)).toEqual([1]);
    expect(summonCues({ rarity: "Mythic", attack: 20, health: 20 }, 250).find((c) => c.kind === "shake")?.delayMs).toBe(slam);
  });

  it("B14 missing attack and health count as 0", () => {
    forDs("summoned", (D) => {
      const slam = r(FX_SLAM_AT * D);
      expectCues(summonCues({ rarity: "Epic" }, D), [ring("dust", tid(ZONE), slam, D), burst("dust", tid(ZONE, FOOT), "ring", slam)]);
      expectCues(summonCues({ attack: 30 }, D), [
        ring("dust", tid(ZONE), slam, D),
        burst("dust", tid(ZONE, FOOT), "ring", slam),
        shake(0.5, slam),
      ]);
    });
  });

  it("B14 a backrow set plans only the dust burst, even for a readable Legendary", () => {
    forDs("summoned", (D) => {
      const slam = r(FX_SLAM_AT * D);
      const zone = testid.zone("you", "backrow", 3);
      expectCues(summonCues({ rarity: "Legendary", attack: 9, health: 9 }, D, "backrow"), [burst("dust", tid(zone, FOOT), "ring", slam)]);
    });
  });

  it("B14 a def the catalog does not know plans only the dust burst", () => {
    forDs("summoned", (D) => {
      const slam = r(FX_SLAM_AT * D);
      expectCues(summonCues(undefined, D), [burst("dust", tid(ZONE, FOOT), "ring", slam)]);
    });
  });

  it("B14 Common, Rare, Epic and Token rarities get no rays and no rarity burst", () => {
    for (const rarity of ["Common", "Rare", "Epic", "Token"] as const) {
      const cues = summonCues({ rarity, attack: 1, health: 1 }, 250);
      expect(cues.some((c) => c.kind === "rays"), rarity).toBe(false);
      expect(cues.some((c) => c.kind === "burst" && (c.preset === "gold" || c.preset === "prismatic")), rarity).toBe(false);
      expect(shakesOf(cues), rarity).toEqual([]);
    }
  });

  it("B14 the opponent's summon lands on the opponent's zone", () => {
    const slam = r(FX_SLAM_AT * 250);
    const zone = testid.zone("opponent", "units", 2);
    // R2791000: lane 2 stands occupied; a plain summon needs it empty (§3.2), else the Stack
    // beat lands on the occupant too.
    const empty = fullBoardView();
    empty.opponent.units[1] = null;
    expectCues(plan([summon("p2", "n2", "core-002", "units", 2)], 250, { view: empty, env: envOf({ card: catalog(FACTS) }) }), [
      ring("dust", tid(zone), slam, 250),
      burst("dust", tid(zone, FOOT), "ring", slam),
      // #1445: core-002 is Physical, so its entrance is a spark burst at the zone's foot.
      burst("spark", tid(zone, FOOT), "point", slam),
    ]);
  });
});

describe("B15 cast", () => {
  it("B15 a cardPlayed paired with its own summoned plans only the summon", () => {
    for (const D of [ANIMATIONS.cardPlayed.durationMs, ODD_D]) {
      const slam = r(FX_SLAM_AT * D);
      const zone = testid.zone("you", "units", 3);
      // R2791000: lane 3 stands occupied; a plain summon needs it empty (§3.2), else the Stack
      // beat lands on the occupant too.
      const empty = fullBoardView();
      empty.you.units[2] = null;
      const cues = plan([played("p1", HAND), summon("p1", HAND, "core-002", "units", 3)], D, {
        view: empty,
        env: envOf({ card: catalog(FACTS) }),
      });
      expectCues(cues, [
        ring("dust", tid(zone), slam, D),
        burst("dust", tid(zone, FOOT), "ring", slam),
        burst("spark", tid(zone, FOOT), "point", slam),
      ]);
    }
  });

  it("B15 the viewer's unpaired cardPlayed plans a flavor area burst and an arcane ring at the played card", () => {
    forDs("cardPlayed", (D) => {
      expectCues(plan([played("p1", HAND)], D), [burst("spark", handCardT(HAND), "area", 0), ring("arcane", handCardT(HAND), 0, D)]);
    });
  });

  it("B15 the viewer's cardPlayed of a card the view no longer holds still marks its hand-card testid", () => {
    const ghostCard = "c999";
    expectCues(plan([played("p1", ghostCard)], 400), [
      burst("spark", handCardT(ghostCard), "area", 0),
      ring("arcane", handCardT(ghostCard), 0, 400),
    ]);
  });

  it("B15 the opponent's cardPlayed plans one flavor point burst at hand-opponent and no ring", () => {
    forDs("cardPlayed", (D) => {
      expectCues(plan([played("p2", "hidden", "hidden")], D), [burst("arcane", tid("hand-opponent"), "point", 0)]);
      expectCues(plan([played("p2", "sp9", "core-070")], D), [burst("spark", tid("hand-opponent"), "point", 0)]);
    });
  });

  it("B15 #1444 a face-up play casts in its card type's flavor particle", () => {
    expectCues(plan([played("p1", HAND, "core-002")], 400), [
      burst("spark", handCardT(HAND), "area", 0),
      ring("arcane", handCardT(HAND), 0, 400),
    ]);
    expectCues(plan([played("p1", HAND, "classic-036")], 400), [
      burst("fire", handCardT(HAND), "area", 0),
      ring("arcane", handCardT(HAND), 0, 400),
    ]);
    expectCues(plan([played("p1", HAND, "core-084")], 400), [
      burst("holy", handCardT(HAND), "area", 0),
      ring("arcane", handCardT(HAND), 0, 400),
    ]);
    expectCues(plan([played("p1", HAND, "core-041")], 400), [
      burst("shard", handCardT(HAND), "area", 0),
      ring("arcane", handCardT(HAND), 0, 400),
    ]);
    expectCues(plan([played("p1", HAND, "core-018")], 400), [
      burst("crumb", handCardT(HAND), "area", 0),
      ring("arcane", handCardT(HAND), 0, 400),
    ]);
  });

  it("B15 #1444 a face-up play casts in its flavor's particle, one per look", () => {
    const rows: Array<[string, string]> = [
      ["core-001", "spark"],
      ["core-019", "dust"],
      ["core-007", "shard"],
      ["core-035", "fire"],
      ["core-021", "void"],
      ["core-026", "holy"],
      ["core-010", "arcane"],
      ["core-013", "circuit"],
      ["core-017", "leaf"],
      ["core-022", "poison"],
      ["core-018", "crumb"],
      ["core-004", "gold"],
      ["core-050", "confetti"],
      ["core-037", "sparkle"],
    ];
    for (const [defId, particle] of rows) {
      expectCues(plan([played("p1", HAND, defId)], 400), [
        burst(particle, handCardT(HAND), "area", 0),
        ring("arcane", handCardT(HAND), 0, 400),
      ]);
    }
    const chaosParticle = FLAVOR_LOOKS[chaosFlavor(HAND)].particle;
    expectCues(plan([played("p1", HAND, "core-023")], 400), [
      burst(chaosParticle, handCardT(HAND), "area", 0),
      ring("arcane", handCardT(HAND), 0, 400),
    ]);
  });

  it("B15 #1444 a face-down or hidden play keeps today's arcane cast", () => {
    const setDown: GameEvent = { type: "cardPlayed", player: "p1", instanceId: "set-1", defId: "core-002", costPaid: 1, formerId: HAND };
    expectCues(plan([setDown], 400), [
      burst("arcane", handCardT(HAND), "area", 0),
      ring("arcane", handCardT(HAND), 0, 400),
    ]);
    expectCues(plan([played("p1", "hidden", "hidden")], 400), [
      burst("arcane", handCardT("hidden"), "area", 0),
      ring("arcane", handCardT("hidden"), 0, 400),
    ]);
  });
});

/* B16: one test per S7 row */

describe("B16 the recipe table, row by row", () => {
  it("B16 healed: holy rays and a holy burst at 0, a heal splat at 0.2 D", () => {
    forDs("healed", (D) => {
      const at = r(FX_HEAL_SPLAT_AT * D);
      expectCues(plan([{ type: "healed", targetId: "hero-p1", amount: 4 }], D), [
        rays("holy", heroT("you"), 0, D),
        burst("holy", heroT("you"), "area", 0),
        splat("heal", 4, heroT("you"), at, D),
      ]);
      expectCues(plan([{ type: "healed", targetId: MINE_3, amount: 2 }], D), [
        rays("holy", cardT(MINE_3), 0, D),
        burst("holy", cardT(MINE_3), "area", 0),
        splat("heal", 2, cardT(MINE_3), at, D),
      ]);
    });
  });

  it("B16 healed on a target the view does not render plans nothing", () => {
    expect(plan([{ type: "healed", targetId: "nowhere", amount: 4 }], 300)).toEqual([]);
  });

  it("B16 healthLost: a void burst and a loss splat at the hero, both at 0", () => {
    forDs("healthLost", (D) => {
      expectCues(plan([{ type: "healthLost", player: "p2", amount: 3 }], D), [
        burst("void", heroT("opponent"), "area", 0),
        splat("loss", 3, heroT("opponent"), 0, D),
      ]);
      expectCues(plan([{ type: "healthLost", player: "p1", amount: 5 }], D), [
        burst("void", heroT("you"), "area", 0),
        splat("loss", 5, heroT("you"), 0, D),
      ]);
    });
  });

  it("B16 divineShieldLost: a gold ring at gather and a shard burst where it lands, as the folded ward, plus the Divine Shield callout", () => {
    forDs("divineShieldLost", (D) => {
      const land = r(FX_MOTIF_PHASES.land * D);
      expectCues(plan([{ type: "divineShieldLost", instanceId: ENEMY }], D), [
        ring("gold", cardT(ENEMY), 0, D),
        burst("shard", cardT(ENEMY), "ring", land, FLAVOR_LOOKS.Holy.colors),
        shake(0.2, land),
        { kind: "callout", keyword: "Divine Shield", at: cardT(ENEMY), delayMs: 0, durationMs: FX_CALLOUT_MS },
      ]);
    });
  });

  it("B16 divineShieldLost on a card the view does not render plans nothing", () => {
    expect(plan([{ type: "divineShieldLost", instanceId: "nowhere" }], 250)).toEqual([]);
  });

  it("B16 destroyed on the board: a crack at 0, embers at 0.3 D and smoke at 0.5 D, plus its flavor's exit (#1446)", () => {
    forDs("destroyed", (D) => {
      expectCues(
        plan([{ type: "destroyed", instanceId: MINE_3, defId: "core-017", owner: "p1", controller: "p1", attack: 1, maxHealth: 6, killerId: ENEMY }], D),
        [
          crack(cardT(MINE_3), 0, D),
          burst("ember", cardT(MINE_3), "area", r(FX_DEATH_EMBER_AT * D)),
          burst("smoke", cardT(MINE_3), "area", r(FX_DEATH_SMOKE_AT * D)),
          // #1446: core-017 is Nature, so it wilts.
          burst("poison", cardT(MINE_3), "area", r(FX_DEATH_EMBER_AT * D)),
          burst("dust", cardT(MINE_3, FOOT), "point", r(FX_DEATH_SMOKE_AT * D)),
        ],
      );
    });
  });

  it("B16 destroyed off the board: one smoke puff at the graveyard pile and no crack", () => {
    forDs("destroyed", (D) => {
      expectCues(
        plan([{ type: "destroyed", instanceId: "gone", defId: "core-017", owner: "p2", controller: "p2", attack: 1, maxHealth: 1, killerId: null }], D),
        [burst("smoke", tid("graveyard-opponent"), "point", 0)],
      );
    });
  });

  it("B16 exiled: a void ring and a void burst, at the card or at the exile pile", () => {
    forDs("exiled", (D) => {
      expectCues(plan([{ type: "exiled", instanceId: ENEMY_2, defId: "core-013", owner: "p2" }], D), [
        ring("void", cardT(ENEMY_2), 0, D),
        burst("void", cardT(ENEMY_2), "area", 0),
      ]);
      expectCues(plan([{ type: "exiled", instanceId: "gone", defId: "core-013", owner: "p1" }], D), [
        ring("void", tid("exile-you"), 0, D),
        burst("void", tid("exile-you"), "area", 0),
      ]);
    });
  });

  it("R318 burned: fire and embers over the owner's hand at 0.25 D, and embers at its graveyard at D", () => {
    forDs("burned", (D) => {
      const at = r(FX_BURN_AT * D);
      expectCues(plan([{ type: "burned", instanceId: "hidden", defId: "hidden", owner: "p2" }], D), [
        burst("fire", tid("hand-opponent"), "area", at),
        burst("ember", tid("hand-opponent"), "area", at),
        burst("ember", tid("graveyard-opponent"), "point", D),
      ]);
      expectCues(plan([{ type: "burned", instanceId: "cX", defId: "core-041", owner: "p1" }], D), [
        burst("fire", tid("hand-you"), "area", at),
        burst("ember", tid("hand-you"), "area", at),
        burst("ember", tid("graveyard-you"), "point", D),
      ]);
    });
  });

  it("R318 fatigue: dust and smoke out of the owner's library at 0, void wisps from it to the owner's hero, landing at 0.95 D", () => {
    forDs("fatigue", (D) => {
      for (const [player, side] of [["p1", "you"], ["p2", "opponent"]] as const) {
        const leave = r(FX_FATIGUE_STREAK_AT * D);
        const flight = r(FX_FATIGUE_FLIGHT_FRACTION * D);
        const library = tid(`library-${side}`);
        expectCues(plan([{ type: "fatigue", player, count: 2, amount: 2 }], D), [
          burst("dust", library, "area", 0),
          burst("smoke", library, "point", 0),
          { kind: "projectile", preset: "void", from: library, to: heroT(side), delayMs: leave, flightMs: flight, density: 1 },
          burst("void", heroT(side), "point", leave + flight),
        ]);
        expect(leave + flight).toBeLessThanOrEqual(D);
      }
    });
  });

  it("R318 libraryOverflow: a refusal ring on the owner's library, then a fizzle, or a card back to the graveyard", () => {
    forDs("libraryOverflow", (D) => {
      const fizzle = r(FX_OVERFLOW_FIZZLE_AT * D);
      for (const outcome of ["notCreated", "ceased"] as const) {
        expectCues(plan([{ type: "libraryOverflow", player: "p2", instanceId: "c80", defId: "token-super-virus", outcome }], D), [
          ring("fire", tid("library-opponent"), 0, D),
          burst("smoke", tid("library-opponent"), "point", fizzle),
        ]);
      }
      expectCues(plan([{ type: "libraryOverflow", player: "p1", instanceId: "c81", defId: "core-017", outcome: "graveyard" }], D), [
        ring("fire", tid("library-you"), 0, D),
        ghost(tid("library-you"), tid("graveyard-you"), D),
        burst("ember", tid("graveyard-you"), "point", D),
      ]);
    });
  });

  it("R318 the overflow recipes plan the same cues for a hidden card as for a readable one (R202)", () => {
    const readable = plan([{ type: "libraryOverflow", player: "p2", instanceId: "c80", defId: "core-090", outcome: "ceased" }], 500, {
      env: envOf({ card: catalog(FACTS) }),
    });
    const hidden = plan([{ type: "libraryOverflow", player: "p2", instanceId: "hidden", defId: "hidden", outcome: "ceased" }], 500, {
      env: envOf({ card: catalog(FACTS) }),
    });
    expect(hidden).toEqual(readable);
    const burnedReadable = plan([{ type: "burned", instanceId: "cX", defId: "core-090", owner: "p2" }], 700);
    const burnedHidden = plan([{ type: "burned", instanceId: "hidden", defId: "hidden", owner: "p2" }], 700);
    expect(burnedHidden).toEqual(burnedReadable);
  });

  it("B16 radiantSet on a board card: a sheen, radiant rays and a gold burst at 0.4 D", () => {
    forDs("radiantSet", (D) => {
      expectCues(
        plan([{ type: "radiantSet", instanceId: POISONER, defId: "core-011", zone: { z: "field", player: "p1", row: "units", lane: 2 } }], D),
        [sheen(cardT(POISONER), D), burst("gold", cardT(POISONER), "area", r(FX_RADIANT_BURST_AT * D)), rays("radiant", cardT(POISONER), 0, D)],
      );
    });
  });

  it("B16 radiantSet off the board gets the sheen and burst but no rays", () => {
    forDs("radiantSet", (D) => {
      const at = r(FX_RADIANT_BURST_AT * D);
      expectCues(plan([{ type: "radiantSet", instanceId: HAND_2, defId: "core-019", zone: { z: "hand", player: "p1" } }], D), [
        sheen(handCardT(HAND_2), D),
        burst("gold", handCardT(HAND_2), "area", at),
      ]);
      expectCues(plan([{ type: "radiantSet", instanceId: "hidden", defId: "hidden", zone: { z: "hand", player: "p2" } }], D), [
        sheen(tid("hand-opponent"), D),
        burst("gold", tid("hand-opponent"), "area", at),
      ]);
      expectCues(plan([{ type: "radiantSet", instanceId: "gone", defId: "core-003", zone: { z: "graveyard", player: "p1" } }], D), [
        sheen(tid("graveyard-you"), D),
        burst("gold", tid("graveyard-you"), "area", at),
      ]);
    });
  });

  it("B16 transformed: smoke and sparks as one transmute, phased", () => {
    forDs("transformed", (D) => {
      const travel = r(FX_MOTIF_PHASES.travel * D);
      const land = r(FX_MOTIF_PHASES.land * D);
      const linger = r(FX_MOTIF_PHASES.linger * D);
      const nerd = FLAVOR_LOOKS.Nerd;
      expectCues(plan([{ type: "transformed", instanceId: MINE_3, fromDefId: "core-017", toDefId: "token-sheep", newInstanceId: "c90" }], D), [
        burst("smoke", cardT(MINE_3), "point", 0, nerd.colors),
        { kind: "sheen", at: cardT(MINE_3), delayMs: travel, durationMs: land - travel },
        burst("arcane", cardT(MINE_3), "area", land, nerd.colors),
        burst("smoke", cardT(MINE_3), "point", linger, nerd.colors),
        shake(0.3, land),
      ]);
    });
  });

  it("B16 transformed with neither instance rendered plans nothing", () => {
    expect(
      plan([{ type: "transformed", instanceId: "gone", fromDefId: "core-017", toDefId: "token-sheep", newInstanceId: "also-gone" }], 400),
    ).toEqual([]);
  });

  it("B16 fused: one transmute where it lands, no projectiles", () => {
    forDs("fused", (D) => {
      const travel = r(FX_MOTIF_PHASES.travel * D);
      const land = r(FX_MOTIF_PHASES.land * D);
      const linger = r(FX_MOTIF_PHASES.linger * D);
      const nerd = FLAVOR_LOOKS.Nerd;
      expectCues(plan([{ type: "fused", instanceIds: [MINE, POISONER], resultInstanceId: "c91", defId: "core-088" }], D), [
        burst("smoke", cardT(MINE), "point", 0, nerd.colors),
        { kind: "sheen", at: cardT(MINE), delayMs: travel, durationMs: land - travel },
        burst("arcane", cardT(MINE), "area", land, nerd.colors),
        burst("smoke", cardT(MINE), "point", linger, nerd.colors),
        shake(0.3, land),
      ]);
    });
  });

  it("B16 fused lands where its first rendered ingredient stands", () => {
    forDs("fused", (D) => {
      const travel = r(FX_MOTIF_PHASES.travel * D);
      const land = r(FX_MOTIF_PHASES.land * D);
      const linger = r(FX_MOTIF_PHASES.linger * D);
      const nerd = FLAVOR_LOOKS.Nerd;
      expectCues(plan([{ type: "fused", instanceIds: ["gone", POISONER, MINE_3], resultInstanceId: "c91", defId: "core-088" }], D), [
        burst("smoke", cardT(POISONER), "point", 0, nerd.colors),
        { kind: "sheen", at: cardT(POISONER), delayMs: travel, durationMs: land - travel },
        burst("arcane", cardT(POISONER), "area", land, nerd.colors),
        burst("smoke", cardT(POISONER), "point", linger, nerd.colors),
        shake(0.3, land),
      ]);
      expectCues(plan([{ type: "fused", instanceIds: [MINE, "gone"], resultInstanceId: "c91", defId: "core-088" }], D), [
        burst("smoke", cardT(MINE), "point", 0, nerd.colors),
        { kind: "sheen", at: cardT(MINE), delayMs: travel, durationMs: land - travel },
        burst("arcane", cardT(MINE), "area", land, nerd.colors),
        burst("smoke", cardT(MINE), "point", linger, nerd.colors),
        shake(0.3, land),
      ]);
    });
  });

  it("B16 trapFired: an arcane ring, a ring burst in the card's flavor and a shake on Land, as snap", () => {
    forDs("trapFired", (D) => {
      const b = r(FX_TRAP_BURST_AT * D);
      const land = r(FX_MOTIF_PHASES.land * D);
      const holy = FLAVOR_LOOKS.Holy;
      expectCues(plan([{ type: "trapFired", instanceId: MY_TRAP, defId: "core-084", controller: "p1", row: "backrow", lane: 5 }], D), [
        ring("arcane", cardT(MY_TRAP), 0, D),
        burst(holy.particle, cardT(MY_TRAP), "ring", b, holy.colors),
        shake(0.4, land),
      ]);
    });
  });

  it("R2657001 a Field Trap firing again plans an activation's flare on its card: no reveal burst and no shake", () => {
    // R2797000: a firing plays its card's own `cast` first, so this names the card the view shows there,
    // whose entry has none, and the row plays alone.
    const again: GameEvent = { type: "trapFired", instanceId: MY_FIELD_TRAP, defId: "core-061", controller: "p1", row: "backrow", lane: 1, again: true };
    for (const D of [ANIMATIONS.activated.durationMs, ODD_D]) {
      const cues = plan([again], D);
      expectCues(cues, [ring("arcane", cardT(MY_FIELD_TRAP), 0, D), burst("arcane", cardT(MY_FIELD_TRAP), "point", 0, FLAVOR_LOOKS.Dark.colors)]);
      expect(shakesOf(cues)).toEqual([]);
    }
  });

  it("R154 R202 a readable trap reveal bursts in the view's card's flavor, whatever defId the event names", () => {
    forDs("trapFired", (D) => {
      const b = r(FX_TRAP_BURST_AT * D);
      const land = r(FX_MOTIF_PHASES.land * D);
      const holy = FLAVOR_LOOKS.Holy;
      for (const defId of ["core-001", "core-019", "core-035", "core-021", "core-026", "core-023"]) {
        const fired: GameEvent = { type: "trapFired", instanceId: MY_TRAP, defId, controller: "p1", row: "backrow", lane: 5 };
        expectCues(plan([fired], D), [
          ring("arcane", cardT(MY_TRAP), 0, D),
          burst(holy.particle, cardT(MY_TRAP), "ring", b, holy.colors),
          shake(0.4, land),
        ]);
      }
    });
  });

  it("R154 R202 a trap absent from PlayerView reveals in the default look on its zone", () => {
    forDs("trapFired", (D) => {
      const b = r(FX_TRAP_BURST_AT * D);
      const land = r(FX_MOTIF_PHASES.land * D);
      const dark = FLAVOR_LOOKS.Dark;
      const zone = zoneT("opponent", "backrow", 4);
      // The catalog knows the card, but the view shows no such instance (an opponent's face-down trap).
      const fired: GameEvent = { type: "trapFired", instanceId: "face-down-1", defId: "core-021", controller: "p2", row: "backrow", lane: 4 };
      expectCues(plan([fired], D), [ring("arcane", zone, 0, D), burst(dark.particle, zone, "ring", b, dark.colors), shake(0.4, land)]);
    });
  });

  it("B16 trapFired the viewer may not read plays on its zone", () => {
    forDs("trapFired", (D) => {
      const b = r(FX_TRAP_BURST_AT * D);
      const land = r(FX_MOTIF_PHASES.land * D);
      const dark = FLAVOR_LOOKS.Dark;
      const zone = zoneT("opponent", "backrow", 4);
      expectCues(plan([{ type: "trapFired", instanceId: "hidden", defId: "hidden", controller: "p2", row: "backrow", lane: 4 }], D), [
        ring("arcane", zone, 0, D),
        burst(dark.particle, zone, "ring", b, dark.colors),
        shake(0.4, land),
      ]);
    });
  });

  it("B16 locked: a dust ring at gather and a dust burst where it lands, as bind", () => {
    forDs("locked", (D) => {
      const land = r(FX_MOTIF_PHASES.land * D);
      const zone = zoneT("opponent", "units", 2);
      expectCues(plan([{ type: "locked", player: "p2", row: "units", lane: 2 }], D), [
        ring("dust", zone, 0, D),
        burst("dust", zone, "area", land, FLAVOR_LOOKS.Dark.colors),
        shake(0.2, land),
      ]);
    });
  });

  it("B16 unlocked: a gold ring at gather and gold shards where it releases, as bind", () => {
    forDs("unlocked", (D) => {
      const land = r(FX_MOTIF_PHASES.land * D);
      const zone = zoneT("opponent", "units", 2);
      expectCues(plan([{ type: "unlocked", player: "p2", row: "units", lane: 2 }], D), [
        ring("gold", zone, 0, D),
        burst("shard", zone, "ring", land, FLAVOR_LOOKS.Dark.colors),
        shake(0.2, land),
      ]);
    });
  });

  it("B16 attackDeclared: a flavor kick at the attacker's foot", () => {
    forDs("attackDeclared", (D) => {
      expectCues(plan([{ type: "attackDeclared", attackerId: MINE, targetId: ENEMY, forced: false }], D), [
        burst("gold", tid(testid.card(MINE), FOOT), "point", Math.round(FX_LUNGE_STRIKE_AT * D)),
      ]);
    });
  });

  it("B16 attackDeclared by an attacker the view does not render plans nothing", () => {
    expect(plan([{ type: "attackDeclared", attackerId: "nowhere", targetId: ENEMY, forced: true }], 350)).toEqual([]);
  });

  it("B16 #1444 a melee attacker kicks up its flavor particles at its foot", () => {
    const beastView = fullBoardView();
    const first = must(beastView.you.units[0], "your first unit");
    beastView.you.units[0] = { ...first, defId: "core-007" };
    expectCues(plan([{ type: "attackDeclared", attackerId: MINE, targetId: ENEMY, forced: false }], 350, { view: beastView }), [
      burst("shard", tid(testid.card(MINE), FOOT), "point", Math.round(FX_LUNGE_STRIKE_AT * 350)),
    ]);
  });

  it("B16 #1444 a Ranged attacker keeps today's dust, and a hidden one kicks dust", () => {
    const rangedView = fullBoardView();
    const first = must(rangedView.you.units[0], "your first unit");
    rangedView.you.units[0] = { ...first, keywords: [...first.keywords, { kind: "Ranged" }] };
    expectCues(plan([{ type: "attackDeclared", attackerId: MINE, targetId: ENEMY, forced: false }], 350, { view: rangedView }), [
      burst("dust", tid(testid.card(MINE), FOOT), "point", Math.round(FX_LUNGE_STRIKE_AT * 350)),
      // R2789000: its beat adds the keyword's callout over the shooter.
      { kind: "callout", keyword: "Ranged", at: cardT(MINE), delayMs: 0, durationMs: FX_CALLOUT_MS },
    ]);
    const hiddenView = fullBoardView();
    const hiddenFirst = must(hiddenView.you.units[0], "your first unit");
    hiddenView.you.units[0] = { ...hiddenFirst, defId: "hidden" };
    expectCues(plan([{ type: "attackDeclared", attackerId: MINE, targetId: ENEMY, forced: false }], 350, { view: hiddenView }), [
      burst("dust", tid(testid.card(MINE), FOOT), "point", Math.round(FX_LUNGE_STRIKE_AT * 350)),
    ]);
  });

  it("B16 attackCancelled: a smoke puff at the attacker", () => {
    forDs("attackCancelled", (D) => {
      expectCues(plan([{ type: "attackCancelled", attackerId: MINE, targetId: ENEMY, byInstanceId: "b5" }], D), [
        burst("smoke", cardT(MINE), "point", 0),
      ]);
    });
  });

  it("B16 keywordGranted: every grant blesses the same, as bless", () => {
    forDs("keywordGranted", (D) => {
      const travel = r(FX_MOTIF_PHASES.travel * D);
      const land = r(FX_MOTIF_PHASES.land * D);
      const holy = FLAVOR_LOOKS.Holy;
      const grant = (keyword: Extract<GameEvent, { type: "keywordGranted" }>["keyword"]) =>
        plan([{ type: "keywordGranted", instanceId: MINE_3, keyword }], D);
      for (const keyword of [
        { kind: "Divine Shield" },
        { kind: "Poisonous" },
        { kind: "Rush" },
        { kind: "Charge" },
        { kind: "Armor", n: 2 },
        { kind: "Lucky", n: 3 },
      ] as const) {
        expectCues(grant(keyword), [
          arrows("up", cardT(MINE_3), D),
          { kind: "sheen", at: cardT(MINE_3), delayMs: travel, durationMs: land - travel },
          burst("holy", cardT(MINE_3), "area", land, holy.colors),
          shake(0.2, land),
        ]);
      }
    });
  });

  it("B16 keywordGranted Taunt: the bless, a dust-ring shield wall and the Taunt callout", () => {
    forDs("keywordGranted", (D) => {
      const travel = r(FX_MOTIF_PHASES.travel * D);
      const land = r(FX_MOTIF_PHASES.land * D);
      const holy = FLAVOR_LOOKS.Holy;
      expectCues(plan([{ type: "keywordGranted", instanceId: MINE_3, keyword: { kind: "Taunt" } }], D), [
        arrows("up", cardT(MINE_3), D),
        { kind: "sheen", at: cardT(MINE_3), delayMs: travel, durationMs: land - travel },
        burst("holy", cardT(MINE_3), "area", land, holy.colors),
        shake(0.2, land),
        ring("dust", cardT(MINE_3), travel, D),
        { kind: "callout", keyword: "Taunt", at: cardT(MINE_3), delayMs: 0, durationMs: FX_CALLOUT_MS },
      ]);
    });
  });

  it("#1598 keywordGranted with lost set curses the same, whatever the keyword", () => {
    forDs("keywordGranted", (D) => {
      const land = r(FX_MOTIF_PHASES.land * D);
      const dark = FLAVOR_LOOKS.Dark;
      for (const keyword of [{ kind: "Taunt" }, { kind: "Divine Shield" }, { kind: "Poisonous" }, { kind: "Rush" }] as const) {
        expectCues(plan([{ type: "keywordGranted", instanceId: ENEMY, keyword, lost: true }], D), [
          arrows("down", cardT(ENEMY), D),
          burst("void", cardT(ENEMY), "area", land, dark.colors),
          shake(0.25, land),
        ]);
      }
    });
  });

  it("B16 keywordGranted and counterChanged on a card the view does not render plan nothing", () => {
    expect(plan([{ type: "keywordGranted", instanceId: "nowhere", keyword: { kind: "Divine Shield" } }], 200)).toEqual([]);
    expect(plan([{ type: "keywordGranted", instanceId: "nowhere", keyword: { kind: "Rush" } }], 200)).toEqual([]);
    expect(plan([{ type: "counterChanged", instanceId: "nowhere", counter: "plague", value: 1 }], 200)).toEqual([]);
    expect(plan([{ type: "counterChanged", instanceId: "nowhere", counter: "grade", value: 1 }], 200)).toEqual([]);
  });

  it("B16 counterChanged: plague clouds poison, grade sparkles", () => {
    forDs("counterChanged", (D) => {
      expectCues(plan([{ type: "counterChanged", instanceId: ENEMY, counter: "plague", value: 2 }], D), [
        burst("poison", cardT(ENEMY), "area", 0),
      ]);
      expectCues(plan([{ type: "counterChanged", instanceId: MINE_3, counter: "grade", value: 1 }], D), [
        burst("sparkle", cardT(MINE_3), "point", 0),
      ]);
    });
  });

  it("B16 costChanged: an arcane glint at the card, and nothing when it is not rendered", () => {
    expectCues(plan([{ type: "costChanged", instanceId: HAND, cost: 0 }], 200), [burst("arcane", handCardT(HAND), "point", 0)]);
    expectCues(plan([{ type: "costChanged", instanceId: ENEMY, cost: 1 }], 200), [burst("arcane", cardT(ENEMY), "point", 0)]);
    expect(plan([{ type: "costChanged", instanceId: "nowhere", cost: 1 }], 200)).toEqual([]);
  });

  it("B16 modifierChanged: an arcane glint when added", () => {
    expectCues(plan([{ type: "modifierChanged", player: "p2", modifierId: "m9", added: true }], 200), [
      burst("arcane", tid("modifiers-opponent"), "point", 0),
    ]);
    expectCues(plan([{ type: "modifierChanged", player: "p1", modifierId: "m9", added: true }], 200), [
      burst("arcane", tid("modifiers-you"), "point", 0),
    ]);
  });

  it("B16 modifierChanged plans nothing when a modifier is removed", () => {
    expect(plan([{ type: "modifierChanged", player: "p2", modifierId: "m3", added: false }], 200)).toEqual([]);
  });

  it("B16 addedToHand: a sparkle burst over the player's hand", () => {
    forDs("addedToHand", (D) => {
      expectCues(plan([{ type: "addedToHand", player: "p2", instanceId: "hidden", defId: "hidden" }], D), [
        burst("sparkle", tid("hand-opponent"), "area", 0),
      ]);
      expectCues(plan([{ type: "addedToHand", player: "p1", instanceId: "cZ", defId: "core-060" }], D), [
        burst("sparkle", tid("hand-you"), "area", 0),
      ]);
    });
  });

  it("B16 controlChanged: arcane motes fly from the card's old place to its new zone over 0.7 D", () => {
    forDs("controlChanged", (D) => {
      const f = r(FX_MIND_CONTROL_FLIGHT_FRACTION * D);
      const zone = zoneT("you", "units", 4);
      expectCues(plan([{ type: "controlChanged", instanceId: ENEMY, controller: "p1", row: "units", lane: 4 }], D), [
        projectile("arcane", cardT(ENEMY), zone, f),
        burst("arcane", zone, "area", f),
      ]);
    });
  });

  it("B16 controlChanged of a card the view does not render bursts at the new zone at 0", () => {
    forDs("controlChanged", (D) => {
      const zone = zoneT("opponent", "units", 1);
      expectCues(plan([{ type: "controlChanged", instanceId: "gone", controller: "p2", row: "units", lane: 1 }], D), [
        burst("arcane", zone, "area", 0),
      ]);
    });
  });

  it("B16 the 11 rows without an fx recipe plan nothing", () => {
    const bare: GameEvent[] = [
      { type: "cardResolved", player: "p1", instanceId: HAND, defId: "core-002", permanent: false, costPaid: 1 },
      { type: "enteredGraveyard", instanceId: MINE, defId: "core-004", owner: "p1" },
      { type: "positionSwitched", instanceId: MINE_3, position: "ATK" },
      { type: "rotated", direction: "right" },
      { type: "swapped", what: "board" },
      { type: "turnEnded", player: "p1", turn: 3, unspentMana: 1 },
      { type: "promptOpened", player: "p1", choiceId: "ch1", kind: "target" },
      { type: "promptAnswered", player: "p1", choiceId: "ch1" },
      { type: "drawOffered", player: "p2" },
      { type: "drawAnswered", player: "p1", accept: true },
      { type: "gameOver", winner: "p2", reason: "concede" },
    ];
    for (const event of bare) expect(plan([event], 300), event.type).toEqual([]);
  });

  it("an unknown event type plans no cues", () => {
    // Issue #769: a tab left open on an older build can receive a type a newer patch added.
    const unknown = { type: "not_a_real_event" } as unknown as GameEvent;
    const view = fullBoardView();
    const entry: AnimationEntry = { events: [unknown], type: unknown.type, durationMs: 0, frames: new Map(), view };
    expect(planFx(entry, view, envOf())).toEqual([]);
  });
});

/* B17, B18: flights and buffs */

describe("B17 card flights", () => {
  it("B17 drawn: a card back flies library to hand over Travel to Land, and a sparkle lands with it, as flight", () => {
    forDs("drawn", (D) => {
      const travel = r(FX_MOTIF_PHASES.travel * D);
      const land = r(FX_MOTIF_PHASES.land * D);
      const spirit = FLAVOR_LOOKS.Spirit;
      expectCues(plan([{ type: "drawn", player: "p1", instanceId: "cY", defId: "core-055" }], D), [
        { kind: "ghost", from: tid("library-you"), to: tid("hand-you"), delayMs: travel, durationMs: land - travel },
        burst("sparkle", tid("hand-you"), "point", land, spirit.colors),
      ]);
      expectCues(plan([{ type: "drawn", player: "p2", instanceId: "hidden", defId: "hidden" }], D), [
        { kind: "ghost", from: tid("library-opponent"), to: tid("hand-opponent"), delayMs: travel, durationMs: land - travel },
        burst("sparkle", tid("hand-opponent"), "point", land, spirit.colors),
      ]);
    });
  });

  it("R10185000 a marked draw flies no card back and keeps its sparkle", () => {
    forDs("drawn", (D) => {
      const land = r(FX_MOTIF_PHASES.land * D);
      const view = fullBoardView();
      const events: GameEvent[] = [{ type: "drawn", player: "p1", instanceId: "cY", defId: "core-055" }];
      const env = envOf();
      env.memory.remember(events);
      const entry: AnimationEntry = { ...entryFor(events, view, D), drawReveal: ["cY"] };
      expectCues(planFx(entry, view, env), [burst("sparkle", tid("hand-you"), "point", land, FLAVOR_LOOKS.Spirit.colors)]);
    });
  });

  it("B17 bounced: smoke at the card and a card back flying to the owner's hand", () => {
    forDs("bounced", (D) => {
      expectCues(plan([{ type: "bounced", instanceId: MINE_3, defId: "core-017", owner: "p1" }], D), [
        burst("smoke", cardT(MINE_3), "area", 0),
        ghost(cardT(MINE_3), tid("hand-you"), D),
      ]);
      expectCues(plan([{ type: "bounced", instanceId: ENEMY_2, defId: "core-013", owner: "p2" }], D), [
        burst("smoke", cardT(ENEMY_2), "area", 0),
        ghost(cardT(ENEMY_2), tid("hand-opponent"), D),
      ]);
    });
  });

  it("B17 bounced off the board: smoke at the hand region and no ghost", () => {
    forDs("bounced", (D) => {
      const cues = plan([{ type: "bounced", instanceId: "gone", defId: "core-013", owner: "p2" }], D);
      expect(cues.some((c) => c.kind === "ghost")).toBe(false);
      expectCues(cues, [burst("smoke", tid("hand-opponent"), "area", 0)]);
    });
  });

  it("B17 discarded: a card back flies from the hand card to the owner's graveyard, with embers at D", () => {
    forDs("discarded", (D) => {
      expectCues(plan([{ type: "discarded", instanceId: HAND, defId: "core-002", owner: "p1" }], D), [
        ghost(handCardT(HAND), tid("graveyard-you"), D),
        burst("ember", tid("graveyard-you"), "point", D),
      ]);
      expectCues(plan([{ type: "discarded", instanceId: "hidden", defId: "hidden", owner: "p2" }], D), [
        ghost(tid("hand-opponent"), tid("graveyard-opponent"), D),
        burst("ember", tid("graveyard-opponent"), "point", D),
      ]);
    });
  });

  it("B17 shuffledIn: a card back flies from the viewport center into the library, with an arcane burst at D", () => {
    forDs("shuffledIn", (D) => {
      expectCues(plan([{ type: "shuffledIn", player: "p1", instanceId: "cW", defId: "core-070", position: 3 }], D), [
        ghost(CENTER, tid("library-you"), D),
        burst("arcane", tid("library-you"), "point", D),
      ]);
      expectCues(plan([{ type: "shuffledIn", player: "p2", instanceId: "hidden", defId: "hidden", position: 0 }], D), [
        ghost(CENTER, tid("library-opponent"), D),
        burst("arcane", tid("library-opponent"), "point", D),
      ]);
    });
  });
});

describe("B18 buff arrows", () => {
  it("B18 a net-positive buff blesses: arrows up, a sheen and a holy burst", () => {
    forDs("buffed", (D) => {
      const travel = r(FX_MOTIF_PHASES.travel * D);
      const land = r(FX_MOTIF_PHASES.land * D);
      const holy = FLAVOR_LOOKS.Holy;
      for (const [attack, health] of [[2, 1], [0, 1], [3, -1]] as const) {
        expectCues(plan([{ type: "buffed", instanceId: MINE_3, attack, health }], D), [
          arrows("up", cardT(MINE_3), D),
          { kind: "sheen", at: cardT(MINE_3), delayMs: travel, durationMs: land - travel },
          burst("holy", cardT(MINE_3), "area", land, holy.colors),
          shake(0.2, land),
        ]);
      }
    });
  });

  it("B18 a net-negative buff curses: arrows down and a void burst", () => {
    forDs("buffed", (D) => {
      const land = r(FX_MOTIF_PHASES.land * D);
      const dark = FLAVOR_LOOKS.Dark;
      for (const [attack, health] of [[-2, 0], [-1, -1], [1, -3]] as const) {
        expectCues(plan([{ type: "buffed", instanceId: ENEMY, attack, health }], D), [
          arrows("down", cardT(ENEMY), D),
          burst("void", cardT(ENEMY), "area", land, dark.colors),
          shake(0.25, land),
        ]);
      }
    });
  });

  it("B18 a buff that nets to zero plans nothing", () => {
    for (const [attack, health] of [[0, 0], [2, -2], [-3, 3]] as const) {
      expect(plan([{ type: "buffed", instanceId: MINE_3, attack, health }], 250)).toEqual([]);
    }
  });

  it("B18 a buff on a card the view does not render plans nothing", () => {
    expect(plan([{ type: "buffed", instanceId: "nowhere", attack: 2, health: 2 }], 250)).toEqual([]);
  });
});

/* B19, B20: mana and banners */

describe("B19 mana sparks", () => {
  function manaCues(player: "p1" | "p2", current: number, D: number, view?: PlayerView): FxCue[] {
    return plan([{ type: "manaChanged", player, current, max: Math.max(current, 1) }], D, view === undefined ? {} : { view });
  }

  it("B19 one sparkle per crystal that fills, from the planning view's current mana up, landing on Land, as mana", () => {
    expect(VIEW.you.mana.current).toBe(2);
    expect(VIEW.opponent.mana.current).toBe(0);
    const D = ANIMATIONS.manaChanged.durationMs;
    const travel = r(FX_MOTIF_PHASES.travel * D);
    const land = r(FX_MOTIF_PHASES.land * D);
    const holy = FLAVOR_LOOKS.Holy;
    expectCues(manaCues("p1", 4, D), [
      burst("sparkle", tid("mana-you"), "point", 0, holy.colors),
      burst("sparkle", crystal("you", 2), "point", travel, holy.colors),
      burst("sparkle", crystal("you", 3), "point", travel + Math.round((land - travel) / 2), holy.colors),
      burst("sparkle", tid("mana-you"), "point", land, holy.colors),
    ]);
    const step3 = (land - travel) / 3;
    expectCues(manaCues("p2", 3, D), [
      burst("sparkle", tid("mana-opponent"), "point", 0, holy.colors),
      burst("sparkle", crystal("opponent", 0), "point", travel, holy.colors),
      burst("sparkle", crystal("opponent", 1), "point", travel + Math.round(step3), holy.colors),
      burst("sparkle", crystal("opponent", 2), "point", travel + Math.round(2 * step3), holy.colors),
      burst("sparkle", tid("mana-opponent"), "point", land, holy.colors),
    ]);
  });

  it("B19 at most FX_MANA_MAX_SPARKS sparks, however far mana rises", () => {
    const cues = manaCues("p1", 30, 150);
    const crystals = cues.filter((c) => c.kind === "burst" && c.at.kind === "crystal");
    expect(crystals).toHaveLength(FX_MANA_MAX_SPARKS);
    expect(crystals.map((c) => (c.kind === "burst" && c.at.kind === "crystal" ? c.at.index : -1))).toEqual([2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
  });

  it("B19 delays increase and stay inside D, spreading Travel to Land however short D is", () => {
    for (const D of [MIN_ENTRY_MS, 150, 400, ODD_D]) {
      const cues = manaCues("p2", 10, D);
      const delays = cues.map((c) => c.delayMs);
      expect(delays, `D=${D}`).toHaveLength(FX_MANA_MAX_SPARKS + 2);
      expect(delays[0], `D=${D}`).toBe(0);
      expect(delays[delays.length - 1], `D=${D}`).toBe(r(FX_MOTIF_PHASES.land * D));
      for (let i = 1; i < delays.length; i += 1) expect(delays[i], `D=${D}`).toBeGreaterThan(delays[i - 1] ?? 0);
      for (const delay of delays) expect(delay).toBeLessThanOrEqual(D);
    }
  });

  it("B19 mana that does not rise plans nothing", () => {
    expect(manaCues("p1", 2, 150)).toEqual([]);
    expect(manaCues("p1", 1, 150)).toEqual([]);
    expect(manaCues("p1", 0, 150)).toEqual([]);
    expect(manaCues("p2", 0, 150)).toEqual([]);
  });

  it("B19 the old value comes from the planning view, not the event's max", () => {
    const view = fullBoardView();
    view.you = emptySide("p1", { mana: { current: 5, max: 7 } });
    const travel = r(FX_MOTIF_PHASES.travel * 150);
    const land = r(FX_MOTIF_PHASES.land * 150);
    const holy = FLAVOR_LOOKS.Holy;
    expectCues(manaCues("p1", 6, 150, view), [
      burst("sparkle", tid("mana-you"), "point", 0, holy.colors),
      burst("sparkle", crystal("you", 5), "point", travel, holy.colors),
      burst("sparkle", tid("mana-you"), "point", land, holy.colors),
    ]);
    expect(manaCues("p1", 5, 150, view)).toEqual([]);
  });
});

describe("B20 turn banners", () => {
  it("B20 the viewer's turnStarted plans a gold Your turn banner and victory rays", () => {
    forDs("turnStarted", (D) => {
      expectCues(plan([{ type: "turnStarted", player: "p1", turn: 5 }], D), [
        banner("Your turn", "you", D + FX_BANNER_TAIL_MS),
        rays("victory", CENTER, 0, D),
      ]);
    });
  });

  it("B20 the opponent's turnStarted plans an Opponent's turn banner and no rays", () => {
    forDs("turnStarted", (D) => {
      const cues = plan([{ type: "turnStarted", player: "p2", turn: 6 }], D);
      expect(cues.some((c) => c.kind === "rays")).toBe(false);
      expectCues(cues, [banner("Opponent's turn", "opponent", D + FX_BANNER_TAIL_MS)]);
    });
  });

  it("B20 turnAutoEnded plans a muted No moves left banner for either player", () => {
    forDs("turnAutoEnded", (D) => {
      for (const player of ["p1", "p2"] as const) {
        expectCues(plan([{ type: "turnAutoEnded", player, turn: 5 }], D), [banner("No moves left", "muted", D + FX_BANNER_TAIL_MS)]);
      }
    });
  });

  it("B20 the banner follows the viewer: p2's turn is Your turn when p2 is viewing", () => {
    const view = baseView({ viewer: "p2", active: "p2", you: emptySide("p2"), opponent: emptySide("p1", { hand: { count: 3 } }) });
    expectCues(plan([{ type: "turnStarted", player: "p2", turn: 4 }], 600, { view }), [
      banner("Your turn", "you", 600 + FX_BANNER_TAIL_MS),
      rays("victory", CENTER, 0, 600),
    ]);
  });

  it("B20 an extra turnStarted plans the extra turn banner", () => {
    forDs("turnStarted", (D) => {
      expectCues(plan([{ type: "turnStarted", player: "p1", turn: 5, extra: true }], D), [
        banner("Your extra turn", "you", D + FX_BANNER_TAIL_MS),
        rays("victory", CENTER, 0, D),
      ]);
      expectCues(plan([{ type: "turnStarted", player: "p2", turn: 6, extra: true }], D), [
        banner("Opponent's extra turn", "opponent", D + FX_BANNER_TAIL_MS),
      ]);
    });
  });
});

/* B21: R202, the redacted stream only */

/**
 * Fields a cue may leave out: a burst's `scale` and, from #1447, its `colors`, a callout's, a launch's or an Anomaly's
 * title card's `still` (R2789000, R2801000, R3337003), a ghost's `spin` (R3337003), and a figure's `side` and `size`
 * (R3400001).
 */
const CUE_OPTIONAL_KEYS: Partial<Record<FxCue["kind"], readonly string[]>> = {
  burst: ["scale", "colors"],
  callout: ["still"],
  launch: ["still"],
  cinematic: ["still"],
  figure: ["side", "size"],
  anomalyTitle: ["still"],
  ghost: ["spin"],
  // Issue #9800: a damage splat may stamp its cause-to-target edge for the legibility reader.
  splat: ["crit", "link"],
};

const CUE_KEYS: Record<FxCue["kind"], readonly string[]> = {
  burst: ["kind", "preset", "at", "delayMs", "count", "spread", "power"],
  projectile: ["kind", "preset", "from", "to", "delayMs", "flightMs", "density"],
  shot: ["kind", "shot", "colors", "preset", "from", "to", "delayMs", "flightMs", "density"],
  crack: ["kind", "at", "delayMs", "durationMs"],
  ring: ["kind", "preset", "at", "delayMs", "durationMs"],
  shake: ["kind", "trauma", "delayMs"],
  splat: ["kind", "tone", "amount", "at", "delayMs", "durationMs"],
  link: ["kind", "link", "from", "to", "delayMs", "durationMs"],
  causeTag: ["kind", "text", "at", "link", "delayMs", "durationMs"],
  rays: ["kind", "tone", "at", "delayMs", "durationMs"],
  sheen: ["kind", "at", "delayMs", "durationMs"],
  ghost: ["kind", "from", "to", "delayMs", "durationMs"],
  callout: ["kind", "keyword", "at", "delayMs", "durationMs"],
  arrows: ["kind", "direction", "at", "delayMs", "durationMs"],
  banner: ["kind", "text", "tone", "delayMs", "durationMs"],
  result: ["kind", "outcome", "text", "delayMs", "durationMs"],
  hold: ["kind", "from", "to", "delayMs", "landMs", "durationMs"],
  conceal: ["kind", "testid", "mode", "delayMs", "durationMs"],
  lunge: ["kind", "attacker", "target", "delayMs", "durationMs"],
  fracture: ["kind", "at", "delayMs", "durationMs"],
  walls: ["kind", "at", "reach", "delayMs", "durationMs"],
  brand: ["kind", "at", "tint", "delayMs", "durationMs"],
  shield: ["kind", "size", "at", "delayMs", "durationMs"],
  chaos: ["kind", "title", "lines", "delayMs", "durationMs"],
  roll: ["kind", "title", "die", "items", "delayMs", "durationMs"],
  fog: ["kind", "tone", "from", "to", "tint", "icon", "delayMs", "durationMs"],
  zone: ["kind", "at", "tint", "text", "direction", "delayMs", "durationMs"],
  takeover: ["kind", "stage", "look", "tint", "at", "landMs", "delayMs", "durationMs"],
  setPiece: ["kind", "shape", "tint", "spin", "side", "at", "holdMs", "delayMs", "durationMs"],
  launch: ["kind", "at", "tint", "size", "countsMs", "igniteMs", "delayMs", "durationMs"],
  ship: ["kind", "move", "at", "tint", "count", "lit", "delayMs", "durationMs"],
  figure: ["kind", "figure", "at", "tint", "delayMs", "durationMs"],
  pull: ["kind", "testid", "to", "delayMs", "durationMs"],
  rift: ["kind", "at", "side", "tint", "tearMs", "flareMs", "delayMs", "durationMs"],
  anomalyTitle: ["kind", "at", "text", "picture", "tint", "delayMs", "durationMs"],
  radar: ["kind", "at", "side", "tint", "delayMs", "durationMs"],
  // R3334000–R3334003: the Starship's moments.
  module: ["kind", "uri", "motion", "from", "to", "share", "landMs", "spin", "delayMs", "durationMs"],
  weld: ["kind", "at", "hum", "delayMs", "durationMs"],
  cinematic: [
    "kind", "art", "name", "lettering", "letters", "size", "tint", "at", "cameraFrom", "cameraTo", "panAtMs", "panEndMs", "zoom",
    "stops", "engines", "sparks", "stampMs", "climbMs", "delayMs", "durationMs",
  ],
  doctrine: ["kind", "doctrine", "text", "tint", "at", "delayMs", "durationMs"],
  wreck: ["kind", "art", "at", "breakMs", "turn", "delayMs", "durationMs"],
  scorch: ["kind", "at", "delayMs", "durationMs"],
  spellExit: ["kind", "at", "form", "tint", "delayMs", "durationMs"],
};

const ANCHOR_KEYS: Record<FxAnchor["kind"], { required: readonly string[]; optional: readonly string[] }> = {
  testid: { required: ["kind", "testid"], optional: ["at", "art"] },
  crystal: { required: ["kind", "side", "index"], optional: [] },
  handCard: { required: ["kind", "side", "pick"], optional: [] },
  viewport: { required: ["kind", "at"], optional: [] },
};

function definedKeys(value: object): string[] {
  return Object.entries(value)
    .filter(([, v]) => v !== undefined)
    .map(([k]) => k)
    .sort();
}

function checkAnchor(anchor: unknown, where: string): void {
  expect(anchor !== null && typeof anchor === "object", where).toBe(true);
  const kind = (anchor as { kind?: unknown }).kind as FxAnchor["kind"];
  const allowed = ANCHOR_KEYS[kind];
  expect(allowed, `${where}: unknown anchor kind ${String(kind)}`).toBeDefined();
  const keys = definedKeys(anchor as object);
  for (const key of allowed.required) expect(keys, where).toContain(key);
  for (const key of keys) expect([...allowed.required, ...allowed.optional], where).toContain(key);
}

function checkCue(cue: FxCue, where: string): void {
  const allowed = CUE_KEYS[cue.kind];
  expect(allowed, `${where}: unknown cue kind`).toBeDefined();
  const optional = CUE_OPTIONAL_KEYS[cue.kind] ?? [];
  const keys = definedKeys(cue);
  for (const key of allowed) expect(keys, `${where}: missing ${key}`).toContain(key);
  for (const key of keys) expect([...allowed, ...optional], `${where}: undeclared ${key}`).toContain(key);
  for (const field of ["at", "from", "to"] as const) {
    if (field in cue) checkAnchor((cue as Record<string, unknown>)[field], `${where}.${field}`);
  }
}

const HIDDEN_EVENTS: GameEvent[] = [
  { type: "cardPlayed", player: "p2", instanceId: "hidden", defId: "hidden", costPaid: 2 },
  { type: "summoned", player: "p2", instanceId: "hidden", defId: "hidden", row: "backrow", lane: 2 },
  { type: "summoned", player: "p2", instanceId: "hidden", defId: "hidden", row: "units", lane: 2 },
  { type: "drawn", player: "p2", instanceId: "hidden", defId: "hidden" },
  { type: "addedToHand", player: "p2", instanceId: "hidden", defId: "hidden" },
  { type: "discarded", instanceId: "hidden", defId: "hidden", owner: "p2" },
  { type: "burned", instanceId: "hidden", defId: "hidden", owner: "p2" },
  { type: "shuffledIn", player: "p2", instanceId: "hidden", defId: "hidden", position: 0 },
  { type: "radiantSet", instanceId: "hidden", defId: "hidden", zone: { z: "hand", player: "p2" } },
  { type: "trapFired", instanceId: "hidden", defId: "hidden", controller: "p2", row: "backrow", lane: 4 },
  { type: "damage", sourceId: "hidden", targetId: "hero-p1", amount: 4, combat: false },
];

describe("B21 the redacted stream only", () => {
  it("R202 a hidden def plans the same cues whatever the catalog would say, and never gets rarity rays", () => {
    const lookup = vi.fn((_defId: string): FxCardFacts | undefined => ({ rarity: "Legendary", attack: 9, health: 9 }));
    for (const D of [ANIMATIONS.summoned.durationMs, ODD_D]) {
      const slam = r(FX_SLAM_AT * D);
      const zone = testid.zone("opponent", "units", 2);
      // R2791000: lane 2 stands occupied; a plain summon needs it empty (§3.2), else the Stack
      // beat lands on the occupant too.
      const empty = fullBoardView();
      empty.opponent.units[1] = null;
      const cues = plan([summon("p2", "hidden", "hidden", "units", 2)], D, { view: empty, env: envOf({ card: lookup }) });
      expect(cues.some((c) => c.kind === "rays")).toBe(false);
      expectCues(cues, [burst("dust", tid(zone, FOOT), "ring", slam)]);
    }
    expect(lookup).not.toHaveBeenCalledWith("hidden");
  });

  it("B21 an event with hidden ids plans deep-equal cues whatever the catalog and memory hold", () => {
    const catalogs: FxPlanEnv["card"][] = [
      () => undefined,
      () => ({ rarity: "Legendary", attack: 9, health: 9 }),
      () => ({ rarity: "Mythic", attack: 1, health: 1 }),
    ];
    const primes: GameEvent[][] = [
      [],
      [played("p2", "hidden", "hidden"), { type: "trapFired", instanceId: "hidden", defId: "hidden", controller: "p2", row: "backrow", lane: 1 }],
      // #2793: plays whose table entries are `none` (Core #71 now snaps on its cast).
      [played("p1", "s1", "core-070"), played("p2", "s2", "core-020")],
    ];
    for (const event of HIDDEN_EVENTS) {
      const D = ANIMATIONS[event.type].durationMs;
      const baseline = plan([event], D);
      expect(baseline.length, `${event.type} should plan something`).toBeGreaterThan(0);
      for (const card of catalogs) {
        for (const prime of primes) {
          expect(plan([event], D, { env: envOf({ card }), prime }), event.type).toEqual(baseline);
        }
      }
    }
  });

  it("B21 the planner never looks up a hidden defId", () => {
    const lookup = vi.fn((_defId: string): FxCardFacts | undefined => ({ rarity: "Mythic", attack: 5, health: 5 }));
    for (const event of HIDDEN_EVENTS) plan([event], ANIMATIONS[event.type].durationMs, { env: envOf({ card: lookup }) });
    expect(lookup).not.toHaveBeenCalledWith("hidden");
  });

  it("B21 memory ignores hidden ids, so a hidden source never flies a projectile", () => {
    const memory = createFxMemory();
    memory.remember([
      played("p2", "hidden", "hidden"),
      { type: "trapFired", instanceId: "hidden", defId: "hidden", controller: "p2", row: "backrow", lane: 3 },
    ]);
    expect(memory.casterOf("hidden")).toBeUndefined();
    expect(memory.trapZoneOf("hidden")).toBeUndefined();
    expect(sourceAnchor("hidden", VIEW, memory)).toBeNull();
    const cues = plan([dmg("hidden", "hero-p1", 4, false)], 300, { env: envOf({ memory }) });
    expect(cues.some((c) => c.kind === "projectile")).toBe(false);
  });

  it("B21 every cue has exactly the fields of its S1 type, and none names a card", () => {
    const cues: { cue: FxCue; where: string }[] = [];
    const defIds = new Set<string>();
    for (const sample of samples()) {
      for (const event of sample.events) {
        for (const key of ["defId", "fromDefId", "toDefId"] as const) {
          const value = (event as Record<string, unknown>)[key];
          if (typeof value === "string" && value !== "hidden") defIds.add(value);
        }
      }
      for (const cue of planSample(sample, 400)) cues.push({ cue, where: sample.name });
    }
    for (const winner of ["p1", "p2", "draw"] as const) {
      const view = fullBoardView({ result: { winner, reason: "hero-death" }, phase: "over" });
      for (const cue of planResult(view, { intensity: 1 })) cues.push({ cue, where: `result ${winner}` });
    }
    for (const cue of planHandover(baseView(), { intensity: 1 })) cues.push({ cue, where: "handover" });
    for (const cue of planExecution({ intensity: 1 })) cues.push({ cue, where: "execution" });

    expect(cues.length).toBeGreaterThan(50);
    for (const { cue, where } of cues) {
      checkCue(cue, where);
      const text = JSON.stringify(cue);
      for (const defId of defIds) expect(text.includes(defId), `${where} leaks ${defId}: ${text}`).toBe(false);
    }
  });

  it("B21 planFx reads only its arguments: the DOM changes nothing, and its inputs are left untouched", () => {
    const events: GameEvent[] = [dmg(MINE, ENEMY, 5, false)];
    const bare = plan(events, 300);

    const target = document.createElement("div");
    target.setAttribute("data-testid", testid.card(ENEMY));
    document.body.appendChild(target);
    try {
      expect(plan(events, 300)).toEqual(bare);
    } finally {
      target.remove();
    }

    const view = withEvents(fullBoardView(), events);
    const entry = entryFor(events, view, 300);
    const env = envOf();
    env.memory.remember(entry.events);
    const viewBefore = JSON.stringify(view);
    const eventsBefore = JSON.stringify(entry.events);
    const first = planFx(entry, view, env);
    const second = planFx(entry, view, env);
    expect(second).toEqual(first);
    expect(first).toEqual(bare);
    expect(JSON.stringify(view)).toBe(viewBefore);
    expect(JSON.stringify(entry.events)).toBe(eventsBefore);
    expect(entry.durationMs).toBe(300);
  });

  it("B21 planFx works on frozen inputs", () => {
    function deepFreeze<V>(value: V): V {
      if (value !== null && typeof value === "object" && !Object.isFrozen(value)) {
        Object.freeze(value);
        for (const inner of Object.values(value)) deepFreeze(inner);
      }
      return value;
    }
    for (const sample of samples()) {
      const { entry, view, env } = prepare(sample);
      const expected = planFx(entry, view, env);
      const frozenView = deepFreeze(JSON.parse(JSON.stringify(view)) as PlayerView);
      const frozenEvents = deepFreeze(JSON.parse(JSON.stringify(entry.events)) as GameEvent[]);
      const frozenEntry = deepFreeze({ ...entry, events: frozenEvents, view: frozenView });
      expect(() => planFx(frozenEntry, frozenView, env), sample.name).not.toThrow();
      expect(planFx(frozenEntry, frozenView, env), sample.name).toEqual(expected);
    }
  });
});

/* B22: game over and hand-over */

describe("B22 planResult and planHandover", () => {
  const over = (winner: "p1" | "p2" | "draw", extra: Partial<PlayerView> = {}) =>
    fullBoardView({ result: { winner, reason: "hero-death" }, phase: "over", ...extra });

  it("R8360001 a submitted puzzle plays no result: its goal says how it went", () => {
    expect(planResult(over("draw", { result: { winner: "draw", reason: "puzzle-submitted" } }), { intensity: 1 })).toEqual([]);
  });

  it("R9269003 a solved puzzle's execution is a volley that hits harder each time, then the enemy hero shattering under the word", () => {
    const cues = planExecution({ intensity: 1 });
    const lands = cues.flatMap((cue) => (cue.kind === "projectile" ? [cue.delayMs + cue.flightMs] : []));
    expect(lands.length).toBeGreaterThan(1);
    expect(lands.at(-1)).toBe(FX_EXECUTION_LEAD_MS);
    for (const cue of cues) {
      if (cue.kind === "projectile") expect([cue.from, cue.to]).toEqual([heroT("you"), heroT("opponent")]);
    }
    expect(cues.find((cue) => cue.kind === "result")).toEqual({ kind: "result", outcome: "victory", text: "Solved!", delayMs: FX_EXECUTION_LEAD_MS, durationMs: FX_RESULT_MS });
    expect(cues.find((cue) => cue.kind === "crack")).toMatchObject({ at: heroT("opponent"), delayMs: FX_EXECUTION_LEAD_MS });
    const shakes = shakesOf(cues);
    expect(shakes).toEqual([...shakes].sort((left, right) => left - right));
    expect(planExecution({ intensity: 0 })).toEqual([]);
  });

  it("B22 victory: the Victory overlay, rays, confetti, and the enemy hero cracking and bursting", () => {
    expectCues(planResult(over("p1"), { intensity: 1 }), [
      { kind: "result", outcome: "victory", text: "Victory", delayMs: 0, durationMs: FX_RESULT_MS },
      { kind: "rays", tone: "victory", at: CENTER, delayMs: 0, durationMs: FX_RESULT_MS },
      burst("confetti", CENTER, "area", 0),
      { kind: "crack", at: heroT("opponent"), delayMs: 0, durationMs: 900 },
      burst("shard", heroT("opponent"), "ring", 200),
      burst("smoke", heroT("opponent"), "area", 300),
      shake(0.9, 200),
    ]);
  });

  it("B22 defeat: the Defeat overlay and the viewer's own hero cracking, bursting and smouldering", () => {
    expectCues(planResult(over("p2"), { intensity: 1 }), [
      { kind: "result", outcome: "defeat", text: "Defeat", delayMs: 0, durationMs: FX_RESULT_MS },
      { kind: "crack", at: heroT("you"), delayMs: 0, durationMs: 900 },
      burst("shard", heroT("you"), "ring", 200),
      burst("smoke", heroT("you"), "area", 300),
      burst("ember", heroT("you"), "area", 300),
      shake(0.9, 200),
    ]);
  });

  it("B22 draw: the Draw overlay and a dust puff on both heroes", () => {
    expectCues(planResult(over("draw"), { intensity: 1 }), [
      { kind: "result", outcome: "draw", text: "Draw", delayMs: 0, durationMs: FX_RESULT_MS },
      burst("dust", heroT("you"), "area", 0),
      burst("dust", heroT("opponent"), "area", 0),
    ]);
  });

  it("B22 a draw never shakes, cracks or throws confetti", () => {
    const cues = planResult(over("draw"), { intensity: FX_INTENSITY_SCALE.high });
    expect(shakesOf(cues)).toEqual([]);
    expect(cues.some((c) => c.kind === "crack")).toBe(false);
    expect(cues.some((c) => c.kind === "burst" && c.preset === "confetti")).toBe(false);
  });

  it("B22 the outcome is relative to the viewer", () => {
    const asP2 = over("p2", { viewer: "p2", you: emptySide("p2"), opponent: emptySide("p1", { hand: { count: 2 } }) });
    const cues = planResult(asP2, { intensity: 1 });
    expect(cues.find((c) => c.kind === "result")).toMatchObject({ outcome: "victory", text: "Victory" });
    expect(cues.find((c) => c.kind === "crack")).toMatchObject({ at: heroT("opponent") });
  });

  it("B22 every result cue ends by FX_RESULT_MS", () => {
    for (const winner of ["p1", "p2", "draw"] as const) {
      const cues = planResult(over(winner), { intensity: FX_INTENSITY_SCALE.high });
      expect(cues.length).toBeGreaterThan(0);
      for (const cue of cues) {
        const end = cue.delayMs + ("durationMs" in cue ? cue.durationMs : 0);
        expect(end, `${winner}: ${JSON.stringify(cue)}`).toBeLessThanOrEqual(FX_RESULT_MS);
        expect(cue.delayMs).toBeGreaterThanOrEqual(0);
      }
    }
  });

  it("B22 a view without a result plans no result sequence", () => {
    expect(planResult(fullBoardView(), { intensity: 1 })).toEqual([]);
    expect(planResult(baseView(), { intensity: FX_INTENSITY_SCALE.high })).toEqual([]);
  });

  it("B22 planResult at intensity 0 plans nothing, and scales its shake otherwise", () => {
    expect(planResult(over("p1"), { intensity: 0 })).toEqual([]);
    expect(shakesOf(planResult(over("p1"), { intensity: FX_INTENSITY_SCALE.low })).map(round6)).toEqual([round6(0.9 * 0.45)]);
    expect(shakesOf(planResult(over("p1"), { intensity: FX_INTENSITY_SCALE.high }))).toEqual([1]);
  });

  it("B22 planHandover plans a Your turn banner with rays when the viewer is active", () => {
    expectCues(planHandover(baseView({ active: "p1", phase: "main" }), { intensity: 1 }), [
      banner("Your turn", "you", FX_HANDOVER_BANNER_MS),
      { kind: "rays", tone: "victory", at: CENTER, delayMs: 0, durationMs: FX_HANDOVER_BANNER_MS },
    ]);
  });

  it("B22 planHandover plans nothing when the viewer is not the active player", () => {
    expect(planHandover(baseView({ active: "p2" }), { intensity: 1 })).toEqual([]);
  });

  it("B22 planHandover plans nothing during the mulligan", () => {
    expect(planHandover(baseView({ active: "p1", phase: "mulligan" }), { intensity: 1 })).toEqual([]);
  });

  it("B22 planHandover plans nothing once the game has a result", () => {
    expect(planHandover(baseView({ active: "p1", phase: "over", result: { winner: "p1", reason: "concede" } }), { intensity: 1 })).toEqual([]);
  });

  it("B22 planHandover plans nothing at intensity 0", () => {
    expect(planHandover(baseView({ active: "p1" }), { intensity: 0 })).toEqual([]);
  });
});

/* The killing blow, and projectiles that scale with intensity */

describe("R200 planLethal: the killing blow a drained game over never drew", () => {
  const finished = (winner: "p1" | "p2" | "draw") =>
    fullBoardView({ result: { winner, reason: "hero-death" }, phase: "over" });
  const entriesOf = (events: GameEvent[], D: number): AnimationEntry[] =>
    planEntries(events, withEvents(fullBoardView(), events), false).map((entry) => ({ ...entry, durationMs: D }));

  it("R200 the last entry that hits the losing hero is planned again, and the result waits for it (B49)", () => {
    const entries = entriesOf(
      [
        { type: "attackDeclared", attackerId: MINE, targetId: "hero-p2", forced: false },
        dmg(MINE, "hero-p2", 5, true),
        { type: "turnEnded", player: "p1", turn: 3, unspentMana: 0 },
      ],
      300,
    );
    const env = envOf();
    const lethal = planLethal(entries, finished("p1"), env);
    expect(lethal.leadMs).toBe(300);
    expectCues(lethal.cues, [
      burst("spark", heroT("opponent"), "point", 0),
      splat("damage", 5, heroT("opponent"), 0, 300, { from: testid.card(MINE), to: testid.hero("opponent") }),
    ]);
  });

  it("R200 a spell's lethal bolt flies again from the caster the drained entries remember", () => {
    // #2793: a Spell whose table entry draws no motif on damage (Core #70 now bolts); Classic+'s pass keeps it so, or re-points this.
    const entries = entriesOf([played("p2", "s9", "classicplus-015"), dmg("s9", "hero-p1", 6, false)], 300);
    const env = envOf();
    for (const entry of entries) env.memory.remember(entry.events);
    const lethal = planLethal(entries, finished("p2"), env);
    const bolt = lethal.cues.find((cue) => cue.kind === "projectile");
    expect(bolt).toMatchObject({ preset: "fire", from: heroT("opponent"), to: heroT("you") });
    expect(lethal.cues.some((cue) => cue.kind === "splat" && cue.at.kind === "testid" && cue.at.testid === testid.hero("you"))).toBe(true);
  });

  it("R200 the replay never takes longer than FX_LETHAL_LEAD_MAX_MS, whatever the entry had", () => {
    const entries = entriesOf([dmg(MINE, "hero-p2", 9, true)], 2_000);
    const lethal = planLethal(entries, finished("p1"), envOf());
    expect(lethal.leadMs).toBe(FX_LETHAL_LEAD_MAX_MS);
    for (const cue of lethal.cues) expect(cue.delayMs).toBeLessThanOrEqual(FX_LETHAL_LEAD_MAX_MS);
  });

  it("R200 health loss counts, a hit on the winner does not, and a draw takes either hero", () => {
    const loss: GameEvent = { type: "healthLost", player: "p2", amount: 3 };
    expect(planLethal(entriesOf([loss], 300), finished("p1"), envOf()).leadMs).toBe(300);
    expect(planLethal(entriesOf([dmg(ENEMY, "hero-p1", 3, true)], 300), finished("p1"), envOf())).toEqual({ cues: [], leadMs: 0 });
    expect(planLethal(entriesOf([dmg(ENEMY, "hero-p1", 3, true)], 300), finished("draw"), envOf()).leadMs).toBe(300);
  });

  it("R200 nothing is replayed for a concession, at intensity 0, without a result, or for entries planned for the other seat", () => {
    expect(planLethal(entriesOf([{ type: "turnEnded", player: "p1", turn: 3, unspentMana: 0 }], 150), finished("p1"), envOf())).toEqual({ cues: [], leadMs: 0 });
    const hit = entriesOf([dmg(MINE, "hero-p2", 5, true)], 300);
    expect(planLethal(hit, finished("p1"), envOf({ intensity: 0 }))).toEqual({ cues: [], leadMs: 0 });
    expect(planLethal(hit, fullBoardView(), envOf())).toEqual({ cues: [], leadMs: 0 });
    const otherSeat = fullBoardView({ viewer: "p2", result: { winner: "p1", reason: "hero-death" }, phase: "over" });
    expect(planLethal(hit, otherSeat, envOf())).toEqual({ cues: [], leadMs: 0 });
  });

  it("R318 a lethal fatigue hit is replayed with the empty library it came out of, inside the same lead", () => {
    const entries = entriesOf([{ type: "fatigue", player: "p1", count: 7, amount: 7 }, dmg(null, "hero-p1", 7, false)], 600);
    expect(entries.map((entry) => entry.type)).toEqual(["fatigue", "damage"]);
    const lethal = planLethal(entries, finished("p2"), envOf());
    expect(lethal.leadMs).toBe(FX_LETHAL_LEAD_MAX_MS);
    const empty = r(FX_LETHAL_LEAD_MAX_MS / 2);
    expect(lethal.cues.some((cue) => cue.kind === "burst" && cue.preset === "dust" && cue.delayMs === 0)).toBe(true);
    const streak = lethal.cues.find((cue) => cue.kind === "projectile");
    expect(streak).toMatchObject({ preset: "void", from: tid("library-you"), to: heroT("you") });
    if (streak?.kind === "projectile") expect(streak.delayMs + streak.flightMs).toBeLessThanOrEqual(empty);
    const hit = lethal.cues.find((cue) => cue.kind === "splat");
    expect(hit).toMatchObject({ tone: "damage", amount: 7, at: heroT("you"), delayMs: empty });
    for (const cue of lethal.cues) expect(cue.delayMs).toBeLessThanOrEqual(FX_LETHAL_LEAD_MAX_MS);
    // A fatigue of the winner's, or one that is not just before the hit, is not replayed.
    const other = entriesOf([{ type: "fatigue", player: "p2", count: 1, amount: 1 }, dmg(null, "hero-p1", 7, false)], 600);
    expect(planLethal(other, finished("p2"), envOf()).cues.some((cue) => cue.kind === "projectile")).toBe(false);
  });

  it("R200 delayCues moves every cue later by the lead and changes nothing else", () => {
    const cues = planResult(finished("p1"), { intensity: 1 });
    const later = delayCues(cues, 300);
    expect(later.map((cue) => cue.delayMs)).toEqual(cues.map((cue) => cue.delayMs + 300));
    expect(later.map((cue) => ({ ...cue, delayMs: 0 }))).toEqual(cues.map((cue) => ({ ...cue, delayMs: 0 })));
    expect(delayCues(cues, 0)).toEqual(cues);
  });
});

describe("B9 projectiles carry the intensity as their density", () => {
  it("B9 a shot's density is the intensity, so a low setting thins its trail as it thins a burst", () => {
    const at = (intensity: number) =>
      plan([dmg(MINE, ENEMY, 4, false)], 300, { env: envOf({ intensity }) }).find((cue) => cue.kind === "shot");
    expect(at(FX_INTENSITY_SCALE.low)).toMatchObject({ density: FX_INTENSITY_SCALE.low });
    expect(at(FX_INTENSITY_SCALE.normal)).toMatchObject({ density: 1 });
    expect(at(FX_INTENSITY_SCALE.high)).toMatchObject({ density: FX_INTENSITY_SCALE.high });
  });
});

/* R3346000 (#3346): the board answers a heavy play */

describe("R3346000 a heavy play shakes the board by the mana it cost, a massive one hard", () => {
  const D = ANIMATIONS.cardPlayed.durationMs;
  const COMMON: Record<string, FxCardFacts> = { "core-002": { rarity: "Common", attack: 1, health: 2, type: "Unit" } };
  const playedAt = (costPaid: number, extra: Partial<Extract<GameEvent, { type: "cardPlayed" }>> = {}): GameEvent => ({ ...played("p1", HAND), costPaid, ...extra }) as GameEvent;
  const shakes = (event: GameEvent, intensity: number = FX_INTENSITY_SCALE.normal, facts: Record<string, FxCardFacts> = COMMON, prime?: readonly GameEvent[]): number[] =>
    shakesOf(plan([event], D, { env: envOf({ intensity, card: catalog(facts) }), ...(prime === undefined ? {} : { prime }) }));

  it("R3346000 a play of cost 0 to 5 shakes nothing, 6 to 8 shakes FX_PLAY_HEAVY_TRAUMA and 9 or more FX_PLAY_MASSIVE_TRAUMA", () => {
    for (const cost of [0, 2, 3, 5]) expect(shakes(playedAt(cost)), `cost ${String(cost)}`).toEqual([]);
    for (const cost of [6, 7, 8]) expect(shakes(playedAt(cost)), `cost ${String(cost)}`).toEqual([FX_PLAY_HEAVY_TRAUMA]);
    for (const cost of [9, 10, 14]) expect(shakes(playedAt(cost)), `cost ${String(cost)}`).toEqual([FX_PLAY_MASSIVE_TRAUMA]);
    expect(FX_PLAY_MASSIVE_TRAUMA).toBeGreaterThan(FX_PLAY_HEAVY_TRAUMA);
    expect(FX_PLAY_HEAVY_TRAUMA).toBeGreaterThan(0);
    expect(FX_PLAY_MASSIVE_TRAUMA).toBeLessThanOrEqual(1);
  });

  it("R3346000 playTrauma is the trauma of each tier before the setting: none under heavy", () => {
    expect([playTrauma("light"), playTrauma("medium"), playTrauma("heavy"), playTrauma("massive")]).toEqual([0, 0, FX_PLAY_HEAVY_TRAUMA, FX_PLAY_MASSIVE_TRAUMA]);
  });

  it("R3346000 the intensity setting scales the shake, capped at 1, and off gives none", () => {
    const { low, normal, high, off } = FX_INTENSITY_SCALE;
    expect(shakes(playedAt(7), low)).toEqual([Math.min(1, FX_PLAY_HEAVY_TRAUMA * low)]);
    expect(shakes(playedAt(7), normal)).toEqual([FX_PLAY_HEAVY_TRAUMA]);
    expect(shakes(playedAt(7), high)).toEqual([Math.min(1, FX_PLAY_HEAVY_TRAUMA * high)]);
    expect(shakes(playedAt(10), low)).toEqual([Math.min(1, FX_PLAY_MASSIVE_TRAUMA * low)]);
    expect(shakes(playedAt(10), high)).toEqual([Math.min(1, FX_PLAY_MASSIVE_TRAUMA * high)]);
    expect(shakes(playedAt(7), off)).toEqual([]);
    expect(shakes(playedAt(10), off)).toEqual([]);
    for (const level of [low, normal, high]) expect(shakes(playedAt(10), level)[0] ?? 0).toBeLessThanOrEqual(1);
  });

  it("R3346000 a Spell and a Field Spell shake as a Unit does, by the same tiers", () => {
    for (const type of ["Spell", "Field Spell"] as const) {
      const facts = { "core-002": { rarity: "Common", type } } satisfies Record<string, FxCardFacts>;
      expect(shakes(playedAt(5), FX_INTENSITY_SCALE.normal, facts), type).toEqual([]);
      expect(shakes(playedAt(6), FX_INTENSITY_SCALE.normal, facts), type).toEqual([FX_PLAY_HEAVY_TRAUMA]);
      expect(shakes(playedAt(9), FX_INTENSITY_SCALE.normal, facts), type).toEqual([FX_PLAY_MASSIVE_TRAUMA]);
    }
  });

  it("R3346000 a Trap, a Field Trap, a card set face-down, the sentinel, a cast on draw and an unnamed card shake nothing, at any cost", () => {
    for (const type of ["Trap", "Field Trap"] as const) {
      expect(shakes(playedAt(10), FX_INTENSITY_SCALE.normal, { "core-002": { rarity: "Common", type } }), type).toEqual([]);
    }
    expect(shakes(playedAt(10, { formerId: "h1" })), "a set face-down").toEqual([]);
    expect(shakes(playedAt(10, { defId: "hidden", instanceId: "hidden", player: "p2" }), FX_INTENSITY_SCALE.normal, { hidden: { rarity: "Common", type: "Unit" } }), "the sentinel").toEqual([]);
    expect(shakes(playedAt(10), FX_INTENSITY_SCALE.normal, {}), "a card with no catalog row").toEqual([]);
    expect(shakes(playedAt(10, { type: "cardPlayed" }), FX_INTENSITY_SCALE.normal, { "core-002": { rarity: "Common" } }), "a card with no type").toEqual([]);
    const drawn: GameEvent = { type: "drawn", player: "p1", instanceId: HAND, defId: "core-002" };
    // A cast on draw keeps its own shake (cardFx.ts castOnDrawCues): its cost adds none to it.
    expect(shakes(playedAt(10), FX_INTENSITY_SCALE.normal, COMMON, [drawn]), "a cast on draw").toEqual(shakes(playedAt(0), FX_INTENSITY_SCALE.normal, COMMON, [drawn]));
    expect(shakes(playedAt(10), FX_INTENSITY_SCALE.normal, COMMON, [drawn])).not.toContain(FX_PLAY_MASSIVE_TRAUMA);
  });

  it("R3346000 the other seat's heavy play shakes the board too", () => {
    expect(shakes(playedAt(7, { player: "p2" }))).toEqual([FX_PLAY_HEAVY_TRAUMA]);
    expect(shakes(playedAt(9, { player: "p2" }))).toEqual([FX_PLAY_MASSIVE_TRAUMA]);
  });

  it("R10183000 a heavy play's shake waits for the charge", () => {
    const view = withEvents(fullBoardView(), [playedAt(7)]);
    const charged: AnimationEntry = { ...entryFor([playedAt(7)], view, D), charge: { ms: UNIT_CHARGE_MS } };
    const env = envOf({ intensity: FX_INTENSITY_SCALE.normal, card: catalog(COMMON) });
    env.memory.remember(charged.events);
    const cues = planFx(charged, view, env);
    const delayed = cues.filter((cue) => cue.kind === "shake");
    expect(delayed).toHaveLength(1);
    expect(delayed[0]).toMatchObject({ delayMs: UNIT_CHARGE_MS });
  });
});

describe("#3347 a mulligan's returned cards fly into the deck from their hand", () => {
  const returned: GameEvent = { type: "shuffledIn", player: "p1", instanceId: "cW", defId: "core-070", position: 3 };

  it("#3347 planned against a mulligan view, a shuffledIn's ghost starts at the hand of its seat", () => {
    const cues = plan([returned], 300, { view: { ...fullBoardView(), phase: "mulligan" } });
    expect(cues).toContainEqual(ghost(tid("hand-you"), tid("library-you"), 300));
  });

  it("#3347 the opponent's returned cards fly from their hand, a back", () => {
    const theirs: GameEvent = { type: "shuffledIn", player: "p2", instanceId: "hidden", defId: "hidden", position: 0 };
    const cues = plan([theirs], 300, { view: { ...fullBoardView(), phase: "mulligan" } });
    expect(cues).toContainEqual(ghost(tid("hand-opponent"), tid("library-opponent"), 300));
  });

  it("#3347 outside the mulligan a shuffledIn still comes from the middle of the screen", () => {
    const cues = plan([returned], 300, { view: { ...fullBoardView(), phase: "main" } });
    expect(cues).toContainEqual(ghost(CENTER, tid("library-you"), 300));
  });
});

describe("R10182000 the number and the shots", () => {
  it("R10182000 a damage number outlasts its entry by FX_SPLAT_HOLD_MS, within FX_MAX_TAIL_MS", () => {
    expect(FX_SPLAT_HOLD_MS).toBeLessThanOrEqual(FX_MAX_TAIL_MS);
    const D = ANIMATIONS.damage.durationMs;
    const cue = plan([dmg(MINE, ENEMY, 3, true)], D).find((c) => c.kind === "splat");
    expect(cue && cue.delayMs + cue.durationMs).toBe(D + FX_SPLAT_HOLD_MS);
  });

  it("R10182000 a non-combat shot still leaves at 0.24 of its entry", () => {
    expect(FX_SPELL_SHOT_LAUNCH_AT).toBe(0.24);
  });
});
