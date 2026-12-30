// R10184000 (issue #10184): a Spell's exit from the hand, planned from real event runs through `planEntries`, `planFx` and
// `planStage`, as the effects layer plans an entry. The card facts carry `type`, which decides what is a Spell.

import type { CardView, GameEvent, PlayerView } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import { MIN_ENTRY_MS, planEntries, TAKEOVER_SET_PIECE, type AnimationEntry } from "../game/animations.ts";
import { fullBoardView, withEvents } from "../test/fixtures.ts";
import { envOf } from "../test/signatures.ts";
import { planCardFx } from "./cardFx.ts";
import { FX_FOG_HIT_AT, FX_SPELL_BURST_AT } from "./constants.ts";
import { planFx } from "./cues.ts";
import { FLAVOR_LOOKS } from "./flavors.ts";
import { planStage } from "./stage.ts";
import type { FxBurstCue, FxCardFacts, FxCue, FxPlanEnv, FxSpellExitCue } from "./types.ts";

const FACTS: Record<string, FxCardFacts> = {
  "core-006": { type: "Field Spell", rarity: "Common" },
  "core-019": { type: "Unit", rarity: "Common" },
  "core-035": { type: "Spell", rarity: "Rare" },
  "core-041": { type: "Trap", rarity: "Epic" },
  "classicplus-021": { type: "Spell", rarity: "Common" },
  "meditative-042": { type: "Spell", rarity: "Legendary" },
  "stinkyscapeplus-076": { type: "Spell", rarity: "Common" },
  "vainglorious-078-2": { type: "Spell", rarity: "Common" },
};

/** fullBoardView's hand is c11..c14 and its enemy units u6..u10. */
const SPELL = "c11";
const ENEMIES = ["u6", "u7", "u8", "u9", "u10"] as const;

const env = (over: Partial<FxPlanEnv> = {}): FxPlanEnv => envOf({ card: (defId) => FACTS[defId], ...over });

/** The board with `defId` as the first card in the viewer's hand. */
function holding(defId: string): PlayerView {
  const view = fullBoardView();
  const hand = view.you.hand as CardView[];
  hand[0] = { ...hand[0]!, defId };
  return view;
}

const played = (defId: string, over: Partial<Extract<GameEvent, { type: "cardPlayed" }>> = {}): GameEvent => ({
  type: "cardPlayed",
  player: "p1",
  instanceId: SPELL,
  defId,
  costPaid: 1,
  ...over,
});
const hit = (targetId: string, amount = 3): GameEvent => ({ type: "damage", sourceId: SPELL, targetId, amount, combat: false });

type Planned = { entry: AnimationEntry; cues: FxCue[] };

/** Each entry `events` plan into, with the cues the layer plays for it. `change` edits an entry before it is planned. */
function plan(events: readonly GameEvent[], view: PlayerView, e: FxPlanEnv = env(), change: (entry: AnimationEntry) => AnimationEntry = (entry) => entry): Planned[] {
  return planEntries(events, withEvents(view, [...events]), false).map((planned) => {
    const entry = change(planned);
    e.memory.remember(entry.events);
    return { entry, cues: [...planFx(entry, entry.view, e), ...planStage(entry, entry.view, e)] };
  });
}

const all = (planned: readonly Planned[]): FxCue[] => planned.flatMap((p) => p.cues);
const exits = (cues: readonly FxCue[]): FxSpellExitCue[] => cues.filter((cue) => cue.kind === "spellExit");
const bursts = (cues: readonly FxCue[]): FxBurstCue[] => cues.filter((cue) => cue.kind === "burst");

/** The entry that plays the card: its `cardPlayed`. */
function playEntry(planned: readonly Planned[]): Planned {
  const found = planned.find((p) => p.entry.events.some((event) => event.type === "cardPlayed"));
  if (found === undefined) throw new Error("no cardPlayed entry");
  return found;
}

const burstAt = (D: number, startMs = 0): number => startMs + Math.round(FX_SPELL_BURST_AT * (D - startMs));

describe("R10184000 a Spell's exit from the hand", () => {
  const targeted: GameEvent[] = [played("core-035"), hit("u6")];

  it("R10184000 a targeted Spell outlines, fills and bursts in its flavor's colors, and its damage is a later entry", () => {
    const planned = plan(targeted, holding("core-035"));
    const play = playEntry(planned);
    const D = play.entry.durationMs;
    const colors = FLAVOR_LOOKS.Fire.colors;
    const [exit] = exits(play.cues);
    expect(exits(all(planned))).toHaveLength(1);
    expect(exit).toEqual({
      kind: "spellExit",
      at: { kind: "testid", testid: `hand-card-${SPELL}` },
      form: "card",
      tint: { core: colors[0], rim: colors[1], glow: colors[2] },
      delayMs: 0,
      durationMs: burstAt(D),
    });
    const spray = bursts(play.cues).filter((cue) => cue.colors !== undefined);
    expect(spray).toHaveLength(1);
    expect(spray[0]).toMatchObject({ preset: FLAVOR_LOOKS.Fire.particle, delayMs: burstAt(D), colors, at: exit!.at });
    // Nothing of the old flare at the card at 0: the burst, its accent and the ring are at the burst.
    expect(bursts(play.cues).filter((cue) => cue.delayMs < burstAt(D))).toEqual([]);
    expect(play.cues.filter((cue) => cue.kind === "ring").map((cue) => cue.delayMs)).toEqual([burstAt(D)]);
    // The card goes under the layer at once and is taken at the burst.
    expect(play.cues.filter((cue) => cue.kind === "conceal").map((cue) => cue.kind === "conceal" && [cue.mode, cue.delayMs])).toEqual([
      ["under", 0],
      ["now", burstAt(D)],
    ]);
    // The damage lands in the entry after, once the exit has burst.
    expect(play.cues.filter((cue) => cue.kind === "splat")).toEqual([]);
    const after = planned.slice(planned.indexOf(play) + 1);
    expect(all(after).filter((cue) => cue.kind === "splat")).toHaveLength(1);
  });

  it("R10184000 the burst keeps its share of a squeezed entry", () => {
    const squeezed = (entry: AnimationEntry): AnimationEntry => ({ ...entry, durationMs: MIN_ENTRY_MS });
    const play = playEntry(plan(targeted, holding("core-035"), env(), squeezed));
    expect(exits(play.cues)[0]?.durationMs).toBe(burstAt(MIN_ENTRY_MS));
    expect(burstAt(MIN_ENTRY_MS)).toBeLessThan(MIN_ENTRY_MS);
  });

  // A plain sweep draws these hits (Volcanic Potion's `wipe` motif draws none); Whirlwind Pierce's `nova` draws its own.
  it.each(["vainglorious-078-2", "classicplus-021"])("R10184000 an area Spell bursts once, then one wave lands every number on one beat (%s)", (defId) => {
    const planned = plan([played(defId), ...ENEMIES.map((id) => hit(id, 2))], holding(defId));
    expect(exits(all(planned))).toHaveLength(1);
    const wave = planned.filter((p) => p.entry.sweep !== undefined);
    expect(wave).toHaveLength(1);
    const splats = wave[0]!.cues.filter((cue) => cue.kind === "splat");
    expect(splats).toHaveLength(ENEMIES.length);
    expect(new Set(splats.map((cue) => cue.delayMs)).size).toBe(1);
    expect(planned.indexOf(wave[0]!)).toBeGreaterThan(planned.indexOf(playEntry(planned)));
    if (defId === "vainglorious-078-2") {
      expect(wave[0]!.cues.filter((cue) => cue.kind === "fog")).toHaveLength(1);
      expect(splats[0]?.delayMs).toBe(Math.round(wave[0]!.entry.durationMs * FX_FOG_HIT_AT));
    }
  });

  it("R10184000 a Spell cast by another card has no exit from the hand and keeps its flare", () => {
    const events: GameEvent[] = [
      { type: "cardPlayed", player: "p1", instanceId: "box", defId: "classicplus-047", costPaid: 8 },
      { type: "cardAnnounced", player: "p1", instanceId: SPELL, defId: "core-035", cardType: "Spell", costPaid: 0, targets: [] },
      played("core-035", { costPaid: 0 }),
    ];
    const planned = plan(events, holding("core-035"));
    const cast = planned.find((p) => p.entry.cast !== undefined);
    expect(cast, "a cast entry").toBeDefined();
    expect(exits(all(planned))).toEqual([]);
    const flare = bursts(cast!.cues).filter((cue) => cue.at.kind === "testid" && cue.at.testid === "hero-you");
    expect(flare.length).toBeGreaterThan(0);
    expect(cast!.cues.filter((cue) => cue.kind === "conceal").map((cue) => cue.kind === "conceal" && cue.mode)).not.toContain("under");
  });

  // No play is open around these, so the runner marks no `cast` entry: only the missing payment tells them from a hand play.
  const seats = [{ player: "p1" }, { player: "p2" }] as const;
  const announced = (player: "p1" | "p2", instanceId: string, costPaid = 0): GameEvent => ({
    type: "cardAnnounced", player, instanceId, defId: "core-035", cardType: "Spell", costPaid, targets: [],
  });
  const resolved = (player: "p1" | "p2", instanceId: string): GameEvent => ({
    type: "cardResolved", player, instanceId, defId: "core-035", permanent: false, costPaid: 0,
  });
  const mana = (player: "p1" | "p2"): GameEvent => ({ type: "manaChanged", player, current: 3, max: 5 });

  it.each(seats)("R10184000 a Spell a hook casts, with no play open, has no exit ($player)", ({ player }) => {
    const cast = (id: string): GameEvent[] => [announced(player, id), played("core-035", { player, instanceId: id, costPaid: 0 }), resolved(player, id)];
    const marker = (hook: "activate" | "death" | "startOfTurn"): GameEvent => ({ type: "hookResolving", sourceId: "u1", defId: "core-019", controller: player, hook });
    const runs: Record<string, GameEvent[]> = {
      // The Activate's own cost is paid before it, and is no payment for what it casts.
      activate: [mana(player), { type: "activated", player, instanceId: "u1", defId: "core-019", ability: "pour" }, marker("activate"), ...cast("x1")],
      // The second cast of one hook, whose first closed the hook's entry.
      death: [marker("death"), ...cast("x1"), ...cast("x2")],
      // The turn's refresh is no payment either, marked hook or not.
      startOfTurn: [{ type: "turnStarted", player, turn: 5 }, mana(player), ...cast("x1"), marker("startOfTurn"), ...cast("x2")],
      trap: [{ type: "trapFired", instanceId: "b1", defId: "core-041", controller: player, row: "backrow", lane: 1 }, ...cast("x1")],
    };
    for (const [name, events] of Object.entries(runs)) {
      const planned = plan(events, fullBoardView());
      const plays = planned.filter((p) => p.entry.events.some((event) => event.type === "cardPlayed"));
      expect(plays.length, name).toBeGreaterThan(0);
      expect(plays.every((p) => p.entry.cast === undefined), `${name}: the premise`).toBe(true);
      expect(exits(all(planned)), name).toEqual([]);
      // Today's flare, at once.
      for (const play of plays) expect(bursts(play.cues).some((cue) => cue.delayMs === 0), name).toBe(true);
    }
  });

  it.each(seats)("R10184000 a 0-cost Spell played from the hand has its exit, whatever hook ran before ($player)", ({ player }) => {
    const events: GameEvent[] = [
      // An Activate that cast nothing leaves its entry open.
      { type: "hookResolving", sourceId: "u1", defId: "core-019", controller: player, hook: "activate" },
      mana(player),
      { type: "hookResolving", sourceId: "u2", defId: "core-019", controller: player, hook: "onPlayHook" },
      announced(player, SPELL),
      // A Trap answering the announce, before the `cardPlayed`.
      { type: "trapFired", instanceId: "b1", defId: "core-041", controller: player === "p1" ? "p2" : "p1", row: "backrow", lane: 1 },
      played("core-035", { player, costPaid: 0 }),
    ];
    expect(exits(all(plan(events, holding("core-035"))))).toHaveLength(1);
  });

  it("R10184000 a card set face-down keeps today's cues on both seats", () => {
    const set = (defId: string, row: "backrow"): GameEvent[] => [
      played(defId, { instanceId: "c99", formerId: SPELL }),
      { type: "summoned", player: "p1", instanceId: "c99", defId, row, lane: 2, formerId: SPELL },
    ];
    // A Trap and a Cloaked Spell, its owner reading it: the stand-in flies, the hand card goes at once, and no exit.
    for (const defId of ["core-041", "stinkyscapeplus-076"]) {
      const cues = all(plan(set(defId, "backrow"), holding(defId)));
      expect(exits(cues), defId).toEqual([]);
      expect(cues.filter((cue) => cue.kind === "conceal").map((cue) => cue.kind === "conceal" && [cue.mode, cue.delayMs]), defId).toEqual([["now", 0]]);
      expect(cues.some((cue) => cue.kind === "hold"), defId).toBe(true);
    }
    // The lone `cardPlayed` of a face-down card is no exit either.
    expect(exits(all(plan([played("stinkyscapeplus-076", { formerId: SPELL })], holding("stinkyscapeplus-076"))))).toEqual([]);
    // The other seat reads the sentinel: the same cues whatever the card is, and no exit.
    const hidden: GameEvent[] = [
      { type: "cardPlayed", player: "p2", instanceId: "hidden", defId: "hidden", costPaid: 2 },
      { type: "summoned", player: "p2", instanceId: "hidden", defId: "hidden", row: "backrow", lane: 2 },
    ];
    const cues = all(plan(hidden, fullBoardView()));
    expect(exits(cues)).toEqual([]);
    expect(cues).toEqual(all(plan(hidden, fullBoardView(), env({ card: () => ({ type: "Spell" }) }))));
  });

  it("R10184000 a Unit, a Field Spell, a cast on draw and a play from the graveyard have no exit", () => {
    const unit = [played("core-019"), { type: "summoned", player: "p1", instanceId: SPELL, defId: "core-019", row: "units", lane: 3 } satisfies GameEvent];
    expect(exits(all(plan(unit, holding("core-019"))))).toEqual([]);
    expect(exits(all(plan([played("core-006")], holding("core-006"))))).toEqual([]);
    const drawn: GameEvent[] = [{ type: "drawn", player: "p1", instanceId: SPELL, defId: "core-035" }, played("core-035")];
    expect(exits(all(plan(drawn, holding("core-035"))))).toEqual([]);
    expect(exits(all(plan([played("core-035", { from: "graveyard" })], holding("core-035"))))).toEqual([]);
    expect(exits(all(plan([played("core-035", { onDraw: true })], holding("core-035"))))).toEqual([]);
  });

  it("R10184000 a Mythic Spell's exit waits for its takeover's hold", () => {
    const hold = 1000;
    const held = (entry: AnimationEntry): AnimationEntry => ({ ...entry, durationMs: hold + 400, setPiece: { key: TAKEOVER_SET_PIECE, holdMs: hold } });
    const play = playEntry(plan([played("core-035")], holding("core-035"), env(), held));
    const [exit] = exits(play.cues);
    expect(exit?.delayMs).toBe(hold);
    expect(exit!.delayMs + exit!.durationMs).toBe(burstAt(hold + 400, hold));
    expect(bursts(play.cues).find((cue) => cue.colors !== undefined)?.delayMs).toBe(burstAt(hold + 400, hold));
  });

  it("R10184000 a Spell whose own recipe replaces its row still has its exit", () => {
    const view = holding("meditative-042");
    const e = env();
    const events = [played("meditative-042")];
    const play = playEntry(plan(events, view, e));
    // The premise: its signature claims the `cardPlayed` and replaces the generic row.
    expect(planCardFx(events[0]!, { entry: play.entry, view: play.entry.view, env: e, D: play.entry.durationMs })?.row).toBe("replace");
    expect(exits(play.cues)).toHaveLength(1);
    expect(bursts(play.cues).some((cue) => cue.colors !== undefined && cue.delayMs === burstAt(play.entry.durationMs))).toBe(true);
  });

  it("R10184000 the other seat's readable Spell exits card-sized at its hand", () => {
    const theirs: GameEvent[] = [{ type: "cardPlayed", player: "p2", instanceId: "h1", defId: "core-035", costPaid: 1 }];
    const play = playEntry(plan(theirs, fullBoardView()));
    const [exit] = exits(play.cues);
    expect(exit).toMatchObject({ form: "hand", at: { kind: "testid", testid: "hand-opponent" } });
    // No card of theirs is in the page to hide, and nothing is stretched over the hand's region.
    expect(play.cues.filter((cue) => cue.kind === "conceal" || cue.kind === "ring")).toEqual([]);
    expect(bursts(play.cues).map((cue) => cue.spread)).toEqual(expect.arrayContaining(["point"]));
    expect(bursts(play.cues).every((cue) => cue.spread === "point")).toBe(true);
  });

  it("R10184000 with the effects off nothing is planned", () => {
    expect(all(plan([played("core-035"), hit("u6")], holding("core-035"), env({ intensity: 0 })))).toEqual([]);
  });
});
