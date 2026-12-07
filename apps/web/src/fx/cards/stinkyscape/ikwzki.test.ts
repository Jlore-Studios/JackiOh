// R3407000: iKwzki's signature (ikwzki.ts, duoBond.ts), planned as FxLayer plans it: after her own
// takeover's hold the scene folds into her zone as motes from the board's four corners and dawn rises there;
// her Duo's ribbon ties its knot on the permanent it marks (duoBond, flourishes.test.ts), and at her next turn
// the knot blooms on the card it made Radiant. Her gallery play within a Mythic's ceiling, R200 at any length,
// nothing with the effects off; the bloom anchors on the shown card or its zone and names no card (R202).

import type { GameEvent, PlayerId } from "@jackioh/shared";
import { describe, expect, it, vi } from "vitest";

import { FLAVOR_FALLBACK } from "../../../cards/flavor.ts";
import { testid } from "../../../game/contract.ts";
import { fullBoardView } from "../../../test/fixtures.ts";
import { beatsOf, cuesOfRun, envOf, expectCuesR200, expectGalleryWithinCeiling, expectNoCard, planWithOffsets } from "../../../test/signaturePass.ts";
import { frac } from "../../build.ts";
import { FX_INTENSITY_SCALE, FX_MAX_TAIL_MS, FX_RAYS_TAIL_MS, FX_RING_MS, FX_SLAM_AT } from "../../constants.ts";
import { ENTRANCES } from "../../entrances.ts";
import { FLAVOR_LOOKS, paletteLook, type FlavorLook } from "../../flavors.ts";
import type { FxAnchor, FxCue, FxPoint } from "../../types.ts";
import { ENTRANCE_TRAUMA } from "../recipe.ts";
import { FX_CARD_TABLE } from "../tables.ts";
import { landMsAfter } from "./signature.ts";

const IKWZKI = "stinkyscape-110";
const DS = [120, 200, 400, 732, 1400] as const;

const tid = (value: string, at?: { x: number; y: number }): FxAnchor => (at === undefined ? { kind: "testid", testid: value } : { kind: "testid", testid: value, at });
const kinds = (cues: readonly FxCue[] | undefined): string[] => (cues ?? []).map((cue) => cue.kind);
const landing = (player: PlayerId): Extract<GameEvent, { type: "summoned" }> => ({ type: "summoned", player, instanceId: "ik", defId: IKWZKI, row: "units", lane: 3 });
const turn = (player: PlayerId): GameEvent => ({ type: "hookResolving", sourceId: "ik", defId: IKWZKI, controller: player, hook: "startOfTurn" });

function lookOf(palette: string): FlavorLook {
  const look = paletteLook(palette);
  if (look === undefined) throw new Error(`no look ${palette}`);
  return look;
}

/** Her two palettes: Spirit's cyan and sparkle, and Clout's rose. */
const SPIRIT = lookOf("Spirit");
const CLOUT = lookOf("Clout");
const NORMAL = FX_INTENSITY_SCALE.normal;

/** The quarter of the board `point` lies in, strictly: a point on a midline, or none, is in no quarter. */
function quarterOf(point: FxPoint | undefined): string {
  if (point === undefined || !(point.x > 0 && point.x < 1 && point.y > 0 && point.y < 1)) return "off the board";
  const across = point.x < 0.5 ? "left" : point.x > 0.5 ? "right" : "middle";
  const down = point.y < 0.5 ? "top" : point.y > 0.5 ? "bottom" : "middle";
  return `${down} ${across}`;
}

/**
 * Her dawn over the zone `tgt`, an entry lasting D whose motion starts after a hold of `wait`, cue by cue: her
 * offer, then one burst at each of the board's four corners, all of rose motes thrown as Spirit's sparkle;
 * from each corner Spirit's bolt leaving after her offer to land on her zone at the slam; there at the slam
 * holy rays, a holy ring and a settling burst of rose motes; Spirit's ring after the slam; and the shake.
 */
function expectDawn(cues: readonly FxCue[], D: number, tgt: string, wait: number): void {
  const zone = tid(tgt);
  const slam = wait === 0 ? frac(FX_SLAM_AT, D) : landMsAfter(wait, D);
  const rose = { kind: "burst", preset: SPIRIT.particle, colors: CLOUT.colors } as const;
  const corners = cues.slice(1, 5).map((cue) => (cue.kind === "burst" ? cue.at : undefined));
  const fold = cues[5]?.delayMs ?? Number.NaN;
  expect(cues).toMatchObject([
    { ...rose, at: zone, spread: "point", delayMs: wait },
    ...corners.map(() => ({ ...rose, spread: "point", delayMs: wait })),
    ...corners.map((corner) => ({
      kind: "shot",
      shot: { motion: "bolt", trail: SPIRIT.particle },
      colors: SPIRIT.colors,
      preset: SPIRIT.particle,
      from: corner,
      to: zone,
      delayMs: fold,
      flightMs: slam - fold,
      density: NORMAL,
    })),
    { kind: "rays", tone: "holy", at: zone, delayMs: slam, durationMs: D - slam + FX_RAYS_TAIL_MS },
    { kind: "ring", preset: "holy", at: zone, delayMs: slam, durationMs: Math.min(FX_RING_MS, D - slam + FX_MAX_TAIL_MS) },
    { kind: "ring", preset: SPIRIT.particle, at: zone },
    { ...rose, at: zone, spread: "area", delayMs: slam },
    { kind: "shake", trauma: ENTRANCE_TRAUMA.ikwzkiDawn, delayMs: slam },
  ]);
  // The corners are the board's own, one in each of its quarters.
  expect(corners.map((corner) => (corner?.kind === "testid" && corner.testid === testid.board ? quarterOf(corner.at) : "not the board"))).toEqual(["top left", "top right", "bottom left", "bottom right"]);
  // The bolts leave after her offer, and Spirit's ring spreads after the slam, inside the entry.
  expect(fold).toBeGreaterThan(wait);
  expect(fold).toBeLessThan(slam);
  const cyan = cues[11];
  expect(cyan?.delayMs).toBeGreaterThan(slam);
  expect(cyan?.delayMs).toBeLessThan(D);
  expect(SPIRIT.colors).not.toEqual(FLAVOR_LOOKS[FLAVOR_FALLBACK].colors);
  expect(CLOUT.colors).not.toEqual(FLAVOR_LOOKS[FLAVOR_FALLBACK].colors);
}

describe("R3407000 iKwzki's signature", () => {
  it("R3407000 her table entry is her signature, with her own takeover look", () => {
    expect(FX_CARD_TABLE.get(IKWZKI)).toEqual({ kind: "bespoke", key: "duoBond", entrance: "ikwzkiDawn", aura: { look: "duohalo", palette: "Spirit", scope: "tile" }, takeover: "ikwzki", signature: true });
  });

  it("R3407000 she offers her hand and the scene folds into her zone from the board's four corners, dawn rising there at the slam", () => {
    const D = 400;
    const tgt = testid.zone("you", "units", 3);
    const slam = frac(FX_SLAM_AT, D);
    const cues = ENTRANCES.ikwzkiDawn({ D, tgt, intensity: 1, view: fullBoardView(), landing: landing("p1") });
    expect(kinds(cues)).toEqual(["burst", "burst", "burst", "burst", "burst", "shot", "shot", "shot", "shot", "rays", "ring", "ring", "burst", "shake"]);
    expect(cues[0]).toMatchObject({ at: tid(tgt) });
    for (const shot of cues.filter((cue) => cue.kind === "shot")) expect(shot).toMatchObject({ to: tid(tgt) });
    expect(cues[9]).toMatchObject({ kind: "rays", at: tid(tgt), delayMs: slam });
    expect(cues.at(-1)).toEqual({ kind: "shake", trauma: ENTRANCE_TRAUMA.ikwzkiDawn, delayMs: slam });
    const wait = 1000;
    const held = ENTRANCES.ikwzkiDawn({ D: 1400, tgt, intensity: 1, landMs: landMsAfter(wait, 1400) });
    for (const cue of held) expect(cue.delayMs, cue.kind).toBeGreaterThanOrEqual(wait);
    expect(held.at(-1)?.delayMs).toBe(wait + frac(FX_SLAM_AT, 1400 - wait));
  });

  it("R3407000 her dawn, cue by cue, in Spirit's sparkle with Clout's rose", () => {
    const tgt = testid.zone("you", "units", 3);
    expectDawn(ENTRANCES.ikwzkiDawn({ D: 400, tgt, intensity: NORMAL, view: fullBoardView(), landing: landing("p1") }), 400, tgt, 0);
    // After her takeover's hold, every moment of it moves into the motion after the hold.
    const wait = 1000;
    expectDawn(ENTRANCES.ikwzkiDawn({ D: 1400, tgt, intensity: NORMAL, landMs: landMsAfter(wait, 1400) }), 1400, tgt, wait);
  });

  it("R3407000 at her next turn the knot blooms on the card it made Radiant: rays, gold, rose motes and a ring there, in place of the radiant row", () => {
    const view = fullBoardView();
    const D = 400;
    const unit = view.you.units[0];
    if (unit === null || unit === undefined) throw new Error("no unit to bloom");
    const radiant: Extract<GameEvent, { type: "radiantSet" }> = { type: "radiantSet", instanceId: unit.instanceId, defId: unit.defId, zone: { z: "field", player: "p1", row: "units", lane: 1 } };
    const [bloom] = beatsOf([radiant], view, D, [turn("p1")]);
    expect(bloom?.row).toBe("replace");
    expect(kinds(bloom?.cues)).toEqual(["rays", "burst", "burst", "ring"]);
    for (const cue of bloom?.cues ?? []) expect(cue, cue.kind).toMatchObject({ at: tid(testid.card(unit.instanceId)) });
    // A card the board shows face down blooms on its zone; one off the field draws nothing (R202).
    const [hidden] = beatsOf([{ ...radiant, instanceId: "not-shown", defId: "hidden" }], view, D, [turn("p1")]);
    expect(hidden?.cues[0]).toMatchObject({ at: tid(testid.zone("you", "units", 1)) });
    expect(beatsOf([{ ...radiant, zone: { z: "hand", player: "p1" } }], view, D, [turn("p1")])).toEqual([null]);
    // Outside a hook of hers, a radiantSet is not her bloom.
    expect(beatsOf([radiant], view, D, [{ type: "cardPlayed", player: "p1", instanceId: "ik", defId: IKWZKI, costPaid: 7 }])).toEqual([null]);
  });

  it("R3407000 R200 every cue starts inside its entry and ends within FX_MAX_TAIL_MS, at any length; nothing draws with the effects off", () => {
    const view = fullBoardView();
    const tgt = testid.zone("you", "units", 3);
    const unit = view.you.units[0];
    const radiant: Extract<GameEvent, { type: "radiantSet" }> = { type: "radiantSet", instanceId: unit?.instanceId ?? "", defId: unit?.defId ?? "", zone: { z: "field", player: "p1", row: "units", lane: 1 } };
    for (const D of DS) {
      expectCuesR200(ENTRANCES.ikwzkiDawn({ D, tgt, intensity: 1, view, landing: landing("p1") }), D, "ikwzkiDawn", ENTRANCE_TRAUMA.ikwzkiDawn);
      const bloom = beatsOf([radiant], view, D, [turn("p1")]).flatMap((beat) => beat?.cues ?? []);
      expect(bloom.length).toBeGreaterThan(0);
      expectCuesR200(bloom, D, "duoBond bloom");
      expectNoCard(bloom, IKWZKI);
    }
    expect(cuesOfRun(planWithOffsets([{ type: "cardPlayed", player: "p1", instanceId: "ik", defId: IKWZKI, costPaid: 7 }, landing("p1")], view, envOf({ intensity: FX_INTENSITY_SCALE.off })))).toEqual([]);
    expect(cuesOfRun(planWithOffsets([turn("p1"), radiant], view, envOf({ intensity: FX_INTENSITY_SCALE.off })))).toEqual([]);
  });

  it("R3407000 her gallery play ends within a Mythic's ceiling", () => {
    expectGalleryWithinCeiling(IKWZKI);
  });
});

describe("R3407000 iKwzki's signature as a page load builds it", () => {
  it("R3407000 her dawn, cue by cue, as her module loads: her palettes, the dawn's ring and the board's corners", async () => {
    // Her palettes, her dawn's ring and the corners are named as the module loads: read from a module loaded inside the test, as scornboi.test.ts does.
    vi.resetModules();
    const fresh = await import("./ikwzki.ts");
    const tgt = testid.zone("you", "units", 3);
    expectDawn(fresh.ikwzkiDawn({ D: 400, tgt, intensity: NORMAL, view: fullBoardView(), landing: landing("p1") }), 400, tgt, 0);
  });
});
