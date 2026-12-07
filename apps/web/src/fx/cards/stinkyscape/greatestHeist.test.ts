// R3395000: The Greatest Heist's signature (greatestHeist.ts), cue by cue, past what signatures.test.ts holds:
// its entrance's rope, lock rings, crash, dust, ring and shake in its cash green; each `questProgressed` of
// its own quest turning one small lock ring and its `questCompleted` swinging the vault open, both in place
// of the shared quest moment (R3395001), another quest's steps none of them; its Cry's pick flying to its
// caster's hand as a back, and no other seat's; under its reward's hook its caster's own Unit landing in a
// gold ring and sheen, and at Stage 3 the opponent's crystals streaming into the caster's mana bar, which
// takes a gold ring; nothing else of the caster's, nor anything outside that hook, draws; and its cash
// green as its module loads.

import type { GameEvent, PlayerId, PlayerView } from "@jackioh/shared";
import { describe, expect, it, vi } from "vitest";

import { animTestid, targetFor } from "../../../game/animations.ts";
import { testid } from "../../../game/contract.ts";
import { faceUpBackrow, fullBoardView } from "../../../test/fixtures.ts";
import { beatsOf } from "../../../test/signaturePass.ts";
import { played, tid } from "../../../test/signatures.ts";
import { frac } from "../../build.ts";
import { FX_INTENSITY_SCALE, FX_MAX_TAIL_MS, FX_RING_MS, FX_SLAM_AT } from "../../constants.ts";
import { figureTint } from "../../figures.ts";
import { FLAVOR_LOOKS, paletteLook, type FlavorLook } from "../../flavors.ts";
import type { FxAnchor, FxCue, FxPreset } from "../../types.ts";
import { ENTRANCE_TRAUMA, FOOT } from "../recipe.ts";
import { heistDrop, TIMING, TUNING } from "./greatestHeist.ts";
import { ENTRANCE_FIGURE_TAIL_MS } from "./signatureKit.ts";

const HEIST = "stinkyscape-007";
const D = 500;
const NORMAL = FX_INTENSITY_SCALE.normal;
/** Where the Heist stands: face up in your second backrow zone, as "ex". */
const LANE = 2;
const ZONE = testid.zone("you", "backrow", LANE);
const VAULT = tid(testid.card("ex"));

function lookOf(palette: string): FlavorLook {
  const look = paletteLook(palette);
  if (look === undefined) throw new Error(`no look ${palette}`);
  return look;
}

/** Hustle's cash sub-look: not the fallback a palette no look names gets. */
const CASH = lookOf("Hustle/cash");

/** The board with the Heist face up in your backrow zone LANE as "ex". */
function standing(): PlayerView {
  const view = fullBoardView();
  const backrow = view.you.backrow.map((slot, k) => (k === LANE - 1 ? faceUpBackrow("p1", { defId: HEIST, type: "Field Spell", instanceId: "ex" }) : slot));
  return { ...view, you: { ...view.you, backrow } };
}

const marker = (player: PlayerId = "p1"): GameEvent => ({ type: "hookResolving", sourceId: "ex", defId: HEIST, controller: player, hook: "whenever" });
const ring = (preset: FxPreset, at: FxAnchor, delayMs: number): FxCue => ({ kind: "ring", preset, at, delayMs, durationMs: Math.min(FX_RING_MS, D - delayMs + FX_MAX_TAIL_MS) });
const sheen = (at: FxAnchor): FxCue => ({ kind: "sheen", at, delayMs: 0, durationMs: D });
/** A bolt of its cash green from `from` to `to`, leaving at once and flying `flightMs`. */
const cashBolt = (from: FxAnchor, to: FxAnchor, flightMs: number): FxCue => ({
  kind: "shot",
  shot: { motion: "bolt", trail: CASH.particle },
  colors: CASH.colors,
  preset: CASH.particle,
  from,
  to,
  delayMs: 0,
  flightMs,
  density: NORMAL,
});

/** Its entrance over `tgt`, lasting D, cue by cue. */
function drop(tgt: string): FxCue[] {
  const slam = frac(FX_SLAM_AT, D);
  return [
    cashBolt(expect.objectContaining({ kind: "testid", testid: tgt }) as FxAnchor, tid(tgt), slam),
    { kind: "figure", figure: "lockRings", at: tid(tgt), tint: figureTint(CASH), delayMs: 0, durationMs: D + ENTRANCE_FIGURE_TAIL_MS },
    { kind: "burst", preset: "shard", at: tid(tgt), delayMs: slam, count: TUNING.crash.count, spread: "area", power: TUNING.crash.power, colors: CASH.colors },
    { kind: "burst", preset: "dust", at: tid(tgt, FOOT), delayMs: slam, count: TUNING.dust.count, spread: "area", power: TUNING.dust.power },
    ring("spark", tid(tgt), slam),
    { kind: "shake", trauma: ENTRANCE_TRAUMA.heistDrop, delayMs: slam },
  ];
}

describe("R3395000 The Greatest Heist's signature, cue by cue", () => {
  it("R3395000 its rope drops onto the vault's crash at the slam, its lock rings outlasting the entry, all in its cash green", () => {
    const cues = heistDrop({ D, tgt: ZONE, intensity: NORMAL });
    expect(cues).toEqual(drop(ZONE));
    // The rope drops from above its zone.
    const rope = cues[0];
    expect(rope?.kind === "shot" && rope.from.kind === "testid" ? rope.from.at?.y : undefined).toBeLessThan(0);
    expect(CASH.colors).not.toEqual(FLAVOR_LOOKS.Tech.colors);
    // As it lands through the dispatch, under its own play: its entrance alone, none of its text's beats.
    const view = standing();
    const landing: Extract<GameEvent, { type: "summoned" }> = { type: "summoned", player: "p1", instanceId: "ex", defId: HEIST, row: "backrow", lane: LANE };
    const tgt = targetFor(landing, view);
    if (tgt === null) throw new Error("no target for the Heist's landing");
    expect(beatsOf([landing], view, D, [played("p1", "ex", HEIST)])).toEqual([{ cues: drop(tgt), row: "replace" }]);
  });

  it("R3395000 R3395001 each step turns one small lock ring and its completion swings the vault open, both in place of the quest moment", () => {
    const view = standing();
    const step: GameEvent = { type: "questProgressed", player: "p1", instanceId: "ex", quest: "Comradery", progress: 1, goal: 2 };
    const done: GameEvent = { type: "questCompleted", player: "p1", instanceId: "ex", quest: "Comradery" };
    expect(beatsOf([step, done], view, D, [marker()])).toEqual([
      {
        cues: [{ kind: "figure", figure: "lockRings", at: VAULT, tint: figureTint(CASH), delayMs: 0, durationMs: D, size: "small" }, ring("spark", VAULT, 0)],
        row: "replace",
        moment: "replace",
      },
      {
        cues: [{ kind: "figure", figure: "lockRings", at: VAULT, tint: figureTint(CASH), delayMs: 0, durationMs: D }, ring("gold", VAULT, 0), sheen(VAULT)],
        row: "replace",
        moment: "replace",
      },
    ]);
    // Another quest's steps are not its own.
    expect(beatsOf([{ ...step, instanceId: "other" }, { ...done, instanceId: "other" }], view, D, [marker()])).toEqual([null, null]);
  });

  it("R3395000 its Cry's pick flies to its caster's hand as a back; another seat's card, and anything else of the caster's, draws nothing", () => {
    const view = standing();
    const pick: GameEvent = { type: "addedToHand", player: "p1", instanceId: "pick", defId: "stinkyscape-087" };
    const drawn: GameEvent = { type: "drawn", player: "p1", instanceId: "d1", defId: "core-002" };
    expect(beatsOf([pick], view, D, [played("p1", "ex", HEIST)])).toEqual([{ cues: [{ kind: "ghost", from: VAULT, to: tid(animTestid.hand("you")), delayMs: 0, durationMs: D }], row: "replace" }]);
    expect(beatsOf([{ ...pick, player: "p2" }, drawn], view, D, [played("p1", "ex", HEIST)])).toEqual([null, null]);
  });

  it("R3395000 under its reward's hook its caster's own Unit lands in a gold ring and sheen; the other seat's, a draw, and a Unit outside the hook draw nothing", () => {
    const view = standing();
    const loot: Extract<GameEvent, { type: "summoned" }> = { type: "summoned", player: "p1", instanceId: "loot", defId: "core-002", row: "units", lane: 3 };
    const at = tid(testid.zone("you", "units", 3));
    expect(beatsOf([loot], view, D, [marker()])).toEqual([{ cues: [ring("gold", at, 0), sheen(at)], row: "replace" }]);
    const drawn: GameEvent = { type: "drawn", player: "p1", instanceId: "d1", defId: "core-002" };
    expect(beatsOf([{ ...loot, player: "p2" }, drawn], view, D, [marker()])).toEqual([null, null]);
    expect(beatsOf([loot], view, D, [played("p1", "ex", HEIST)])).toEqual([null]);
  });

  it("R3395000 Stage 3: the opponent's crystals stream into the caster's mana bar, and the caster's bar takes a gold ring", () => {
    const view = standing();
    const theirs: GameEvent = { type: "manaChanged", player: "p2", current: 1, max: 4 };
    const mine: GameEvent = { type: "manaChanged", player: "p1", current: 5, max: 6 };
    const bar = tid(animTestid.mana("you"));
    expect(beatsOf([theirs, mine], view, D, [marker()])).toEqual([
      { cues: [cashBolt(tid(animTestid.mana("opponent")), bar, frac(TIMING.streamFlight, D))], row: "replace" },
      { cues: [ring("gold", bar, 0)], row: "replace" },
    ]);
  });
});

describe("R3395000 The Greatest Heist's signature as a page load builds it", () => {
  it("R3395000 its entrance is in its cash green, as its module loads", async () => {
    // Its palette is named as the module loads: read from a module loaded inside the test, as scornboi.test.ts does.
    vi.resetModules();
    const fresh = await import("./greatestHeist.ts");
    expect(fresh.heistDrop({ D, tgt: ZONE, intensity: NORMAL })).toEqual(drop(ZONE));
  });
});
