// #185 Unit Slam in the effects layer: the board under a landing Unit, by its tier (R701).

import type { GameEvent } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import { planEntries, slamEntries, type AnimationEntry, type EntrySlam } from "../game/animations.ts";
import { testid } from "../game/contract.ts";
import { playTier, UNIT_SLAM, type SlamTier } from "../game/damageFeel.ts";
import { createSlamResolver } from "../game/slamResolver.ts";
import { baseView } from "../test/fixtures.ts";
import { FX_INTENSITY_SCALE, FX_SLAM_AT } from "./constants.ts";
import { planFx, slamLandMs, traumaForShakePx } from "./cues.ts";
import { createFxMemory } from "./memory.ts";
import type { FxCue, FxPlanEnv } from "./types.ts";

const D = 250;
const EVENT: Extract<GameEvent, { type: "summoned" }> = { type: "summoned", player: "p2", instanceId: "slammer", defId: "core-004", row: "units", lane: 3 };
const ZONE = testid.zone("opponent", "units", 3);

function slamOf(tier: SlamTier): EntrySlam {
  const feel = UNIT_SLAM[tier];
  return { instanceId: "slammer", side: "opponent", zone: ZONE, tier, hitStopMs: feel.hitStopMs, shakePx: feel.shakePx, shakeMs: feel.shakeMs, anticipationMs: feel.anticipationMs };
}

function cuesFor(slam: EntrySlam | undefined, lane = 3): { cues: FxCue[]; entry: AnimationEntry } {
  const view = baseView();
  const wait = slam?.anticipationMs ?? 0;
  const event: GameEvent = { ...EVENT, lane };
  const placed = slam === undefined ? undefined : { ...slam, zone: testid.zone("opponent", "units", lane) };
  const entry: AnimationEntry = { events: [event], type: "summoned", durationMs: D + wait, frames: new Map(), view, ...(placed === undefined ? {} : { slam: placed }) };
  const env: FxPlanEnv = { intensity: FX_INTENSITY_SCALE.normal, card: () => ({ rarity: "Common", attack: 3, health: 4, type: "Unit" }), memory: createFxMemory() };
  return { cues: planFx(entry, view, env), entry };
}

const dust = (cues: readonly FxCue[]): number =>
  cues.reduce((total, cue) => total + (cue.kind === "burst" && cue.preset === "dust" ? cue.count : 0), 0);

describe("R701 the board under a landing Unit, by its tier", () => {
  it("R701 a Tiny Unit throws up nothing, and each tier up throws up more dust", () => {
    const tiers: SlamTier[] = ["tiny", "small", "medium", "large", "huge"];
    const amounts = tiers.map((tier) => dust(cuesFor(slamOf(tier)).cues));
    expect(amounts[0]).toBe(0);
    for (let i = 1; i < amounts.length; i += 1) expect(amounts[i], tiers[i]).toBeGreaterThan(amounts[i - 1] ?? 0);
  });

  it("R701 only Huge and MASSIVE shake the board, by UNIT_SLAM's shakePx, on the landing beat after the anticipation", () => {
    for (const tier of ["tiny", "small", "medium", "large"] as const) {
      expect(cuesFor(slamOf(tier)).cues.some((cue) => cue.kind === "shake"), tier).toBe(false);
    }
    for (const tier of ["huge", "massive"] as const) {
      const { cues, entry } = cuesFor(slamOf(tier));
      const shake = cues.find((cue) => cue.kind === "shake");
      expect(shake?.kind === "shake" ? shake.trauma : 0, tier).toBeCloseTo(traumaForShakePx(UNIT_SLAM[tier].shakePx) * FX_INTENSITY_SCALE.normal);
      const land = UNIT_SLAM[tier].anticipationMs + Math.round(FX_SLAM_AT * D);
      expect(slamLandMs(entry, entry.durationMs)).toBe(land);
      expect(shake?.delayMs).toBe(land);
    }
  });

  it("R701 a MASSIVE Unit sends a shockwave across the board; nothing smaller does", () => {
    const rings = (tier: SlamTier) => cuesFor(slamOf(tier)).cues.filter((cue) => cue.kind === "ring" && cue.at.kind !== "testid").length;
    expect(rings("massive")).toBe(1);
    expect(rings("huge")).toBe(0);
  });

  it("R701 a shake the action's cap took away is not played", () => {
    const capped = { ...slamOf("massive"), shakePx: 0 };
    expect(cuesFor(capped).cues.some((cue) => cue.kind === "shake")).toBe(false);
  });

  it("R701 without a slam (no resolver), a summon keeps its plain dust ring", () => {
    expect(dust(cuesFor(undefined).cues)).toBeGreaterThan(0);
  });

  it("R10183000 a Large Unit's dust reaches the lanes beside it, an edge lane's only one, a Small Unit's none", () => {
    const zone = (lane: number): string => testid.zone("opponent", "units", lane);
    const dustAt = (cues: readonly FxCue[], lane: number): FxCue[] =>
      cues.filter((cue) => cue.kind === "burst" && cue.preset === "dust" && cue.at.kind === "testid" && cue.at.testid === zone(lane));
    // A middle lane washes over both neighbors, on the landing beat, played or summoned.
    const { cues, entry } = cuesFor(slamOf("large"), 3);
    const land = slamLandMs(entry, entry.durationMs);
    for (const lane of [2, 4]) {
      const dust = dustAt(cues, lane);
      expect(dust.length, `lane ${String(lane)}`).toBeGreaterThan(0);
      for (const cue of dust) if (cue.kind === "burst") expect(cue.delayMs, `lane ${String(lane)}`).toBe(land);
    }
    // A played Unit's landing washes over its neighbors too.
    const view = baseView();
    const playedEvent: GameEvent = { type: "cardPlayed", player: "p2", instanceId: "slammer", defId: "core-004", costPaid: 3 };
    const pair: AnimationEntry = {
      events: [playedEvent, { ...EVENT, lane: 3 }],
      type: "cardPlayed",
      durationMs: 400,
      frames: new Map(),
      view,
      slam: slamOf("large"),
    };
    const pairEnv: FxPlanEnv = {
      intensity: FX_INTENSITY_SCALE.normal,
      card: () => ({ rarity: "Common", attack: 3, health: 4, type: "Unit" }),
      memory: createFxMemory(),
    };
    const pairCues = planFx(pair, view, pairEnv);
    expect(dustAt(pairCues, 2).length, "played").toBeGreaterThan(0);
    expect(dustAt(pairCues, 4).length, "played").toBeGreaterThan(0);
    // An edge lane reaches only the one that exists.
    const edge = cuesFor(slamOf("large"), 1).cues;
    expect(dustAt(edge, 2).length).toBeGreaterThan(0);
    expect(dustAt(edge, 3)).toHaveLength(0);
    // Tiny to Medium stay where they are.
    for (const tier of ["tiny", "small", "medium"] as const) {
      const kept = cuesFor(slamOf(tier), 3).cues;
      expect(dustAt(kept, 2), tier).toHaveLength(0);
      expect(dustAt(kept, 4), tier).toHaveLength(0);
    }
  });

  it("R10183000 a landing's weight follows the stats, never the mana cost: a cheap Huge Unit washes its neighbors, an expensive Tiny one none", () => {
    const view = baseView();
    const landing = (costPaid: number, attack: number, health: number) => {
      const events: GameEvent[] = [{ type: "cardPlayed", player: "p2", instanceId: "slammer", defId: "core-004", costPaid }, EVENT];
      const lookup = () => ({ name: "Weighed", type: "Unit" as const, tags: [], text: "", attack, health });
      const [entry] = slamEntries(planEntries(events, view, false), createSlamResolver(() => view, () => lookup), false);
      const env: FxPlanEnv = { intensity: FX_INTENSITY_SCALE.normal, card: () => ({ rarity: "Common", attack, health, type: "Unit" }), memory: createFxMemory() };
      const beside = planFx(entry!, view, env).filter(
        (cue) => cue.kind === "burst" && cue.preset === "dust" && cue.at.kind === "testid" && cue.at.testid !== ZONE,
      );
      return { impact: playTier(costPaid), tier: entry!.slam?.tier, beside: beside.length };
    };
    const cheapHuge = landing(1, 16, 16);
    expect(cheapHuge).toMatchObject({ impact: "light", tier: "huge" });
    expect(cheapHuge.beside).toBeGreaterThan(0);
    expect(landing(10, 1, 1)).toEqual({ impact: "massive", tier: "tiny", beside: 0 });
  });
});
