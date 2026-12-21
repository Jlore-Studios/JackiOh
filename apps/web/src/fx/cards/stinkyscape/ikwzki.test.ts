// R3407000: iKwzki's signature (ikwzki.ts, duoBond.ts), planned as FxLayer plans it: after his own
// takeover's hold the screens light up and lock onto his zone as beams from the board's four corners and the
// clutch lands there; his Duo's link ties its knot on the permanent it marks (duoBond, flourishes.test.ts), and at his next turn
// the knot blooms on the card it made Radiant. His gallery play within a Mythic's ceiling, R200 at any length,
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
import type { FxCue, FxPoint } from "../../types.ts";
import { ENTRANCE_TRAUMA } from "../recipe.ts";
import { FX_CARD_TABLE } from "../tables.ts";
import { landMsAfter } from "./signature.ts";
import { tid } from "../../../test/fxPlan.ts";

const IKWZKI = "stinkyscape-110";
const DS = [120, 200, 400, 732, 1400] as const;

const kinds = (cues: readonly FxCue[] | undefined): string[] => (cues ?? []).map((cue) => cue.kind);
const landing = (player: PlayerId): Extract<GameEvent, { type: "summoned" }> => ({ type: "summoned", player, instanceId: "ik", defId: IKWZKI, row: "units", lane: 3 });
const turn = (player: PlayerId): GameEvent => ({ type: "hookResolving", sourceId: "ik", defId: IKWZKI, controller: player, hook: "startOfTurn" });

function lookOf(palette: string): FlavorLook {
  const look = paletteLook(palette);
  if (look === undefined) throw new Error(`no look ${palette}`);
  return look;
}

/** His two palettes: Tech's cyan and circuit, and Chaos's RGB. */
const TECH = lookOf("Tech");
const CHAOS = lookOf("Chaos");
const NORMAL = FX_INTENSITY_SCALE.normal;

/** The quarter of the board `point` lies in, strictly: a point on a midline, or none, is in no quarter. */
function quarterOf(point: FxPoint | undefined): string {
  if (point === undefined || !(point.x > 0 && point.x < 1 && point.y > 0 && point.y < 1)) return "off the board";
  const across = point.x < 0.5 ? "left" : point.x > 0.5 ? "right" : "middle";
  const down = point.y < 0.5 ? "top" : point.y > 0.5 ? "bottom" : "middle";
  return `${down} ${across}`;
}

/**
 * His clutch over the zone `tgt`, an entry lasting D whose motion starts after a hold of `wait`, cue by cue: his
 * queue-up, then one burst at each of the board's four corners, all of RGB motes thrown as Tech's circuit;
 * from each corner Tech's beam leaving after his queue-up to land on his zone at the slam; there at the slam
 * mythic rays, a prismatic ring and a settling burst of RGB motes; Tech's ring after the slam; and the shake.
 */
function expectClutch(cues: readonly FxCue[], D: number, tgt: string, wait: number): void {
  const zone = tid(tgt);
  const slam = wait === 0 ? frac(FX_SLAM_AT, D) : landMsAfter(wait, D);
  const rgb = { kind: "burst", preset: TECH.particle, colors: CHAOS.colors } as const;
  const corners = cues.slice(1, 5).map((cue) => (cue.kind === "burst" ? cue.at : undefined));
  const fold = cues[5]?.delayMs ?? Number.NaN;
  expect(cues).toMatchObject([
    { ...rgb, at: zone, spread: "point", delayMs: wait },
    ...corners.map(() => ({ ...rgb, spread: "point", delayMs: wait })),
    ...corners.map((corner) => ({
      kind: "shot",
      shot: { motion: "beam" },
      colors: TECH.colors,
      preset: TECH.particle,
      from: corner,
      to: zone,
      delayMs: fold,
      flightMs: slam - fold,
      density: NORMAL,
    })),
    { kind: "rays", tone: "mythic", at: zone, delayMs: slam, durationMs: D - slam + FX_RAYS_TAIL_MS },
    { kind: "ring", preset: "prismatic", at: zone, delayMs: slam, durationMs: Math.min(FX_RING_MS, D - slam + FX_MAX_TAIL_MS) },
    { kind: "ring", preset: TECH.particle, at: zone },
    { ...rgb, at: zone, spread: "area", delayMs: slam },
    { kind: "shake", trauma: ENTRANCE_TRAUMA.ikwzkiClutch, delayMs: slam },
  ]);
  // The corners are the board's own, one in each of its quarters.
  expect(corners.map((corner) => (corner?.kind === "testid" && corner.testid === testid.board ? quarterOf(corner.at) : "not the board"))).toEqual(["top left", "top right", "bottom left", "bottom right"]);
  // The beams leave after his queue-up, and Tech's ring spreads after the slam, inside the entry.
  expect(fold).toBeGreaterThan(wait);
  expect(fold).toBeLessThan(slam);
  const cyan = cues[11];
  expect(cyan?.delayMs).toBeGreaterThan(slam);
  expect(cyan?.delayMs).toBeLessThan(D);
  expect(TECH.colors).not.toEqual(FLAVOR_LOOKS[FLAVOR_FALLBACK].colors);
  expect(CHAOS.colors).not.toEqual(FLAVOR_LOOKS[FLAVOR_FALLBACK].colors);
}

describe("R3407000 iKwzki's signature", () => {
  it("R3407000 his table entry is his signature, with his own takeover look", () => {
    expect(FX_CARD_TABLE.get(IKWZKI)).toEqual({ kind: "bespoke", key: "duoBond", entrance: "ikwzkiClutch", aura: { look: "duohalo", palette: "Tech", scope: "tile" }, takeover: "ikwzki", signature: true });
  });

  it("R3407000 he queues up and the screens lock onto his zone from the board's four corners, the clutch landing there at the slam", () => {
    const D = 400;
    const tgt = testid.zone("you", "units", 3);
    const slam = frac(FX_SLAM_AT, D);
    const cues = ENTRANCES.ikwzkiClutch({ D, tgt, intensity: 1, view: fullBoardView(), landing: landing("p1") });
    expect(kinds(cues)).toEqual(["burst", "burst", "burst", "burst", "burst", "shot", "shot", "shot", "shot", "rays", "ring", "ring", "burst", "shake"]);
    expect(cues[0]).toMatchObject({ at: tid(tgt) });
    for (const shot of cues.filter((cue) => cue.kind === "shot")) expect(shot).toMatchObject({ to: tid(tgt) });
    expect(cues[9]).toMatchObject({ kind: "rays", at: tid(tgt), delayMs: slam });
    expect(cues.at(-1)).toEqual({ kind: "shake", trauma: ENTRANCE_TRAUMA.ikwzkiClutch, delayMs: slam });
    const wait = 1000;
    const held = ENTRANCES.ikwzkiClutch({ D: 1400, tgt, intensity: 1, landMs: landMsAfter(wait, 1400) });
    for (const cue of held) expect(cue.delayMs, cue.kind).toBeGreaterThanOrEqual(wait);
    expect(held.at(-1)?.delayMs).toBe(wait + frac(FX_SLAM_AT, 1400 - wait));
  });

  it("R3407000 his clutch, cue by cue, in Tech's circuit with Chaos's RGB", () => {
    const tgt = testid.zone("you", "units", 3);
    expectClutch(ENTRANCES.ikwzkiClutch({ D: 400, tgt, intensity: NORMAL, view: fullBoardView(), landing: landing("p1") }), 400, tgt, 0);
    // After his takeover's hold, every moment of it moves into the motion after the hold.
    const wait = 1000;
    expectClutch(ENTRANCES.ikwzkiClutch({ D: 1400, tgt, intensity: NORMAL, landMs: landMsAfter(wait, 1400) }), 1400, tgt, wait);
  });

  it("R3407000 at his next turn the knot blooms on the card it made Radiant: rays, gold, RGB motes and a ring there, in place of the radiant row", () => {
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
    // Outside a hook of his, a radiantSet is not his bloom.
    expect(beatsOf([radiant], view, D, [{ type: "cardPlayed", player: "p1", instanceId: "ik", defId: IKWZKI, costPaid: 7 }])).toEqual([null]);
  });

  it("R3407000 R200 every cue starts inside its entry and ends within FX_MAX_TAIL_MS, at any length; nothing draws with the effects off", () => {
    const view = fullBoardView();
    const tgt = testid.zone("you", "units", 3);
    const unit = view.you.units[0];
    const radiant: Extract<GameEvent, { type: "radiantSet" }> = { type: "radiantSet", instanceId: unit?.instanceId ?? "", defId: unit?.defId ?? "", zone: { z: "field", player: "p1", row: "units", lane: 1 } };
    for (const D of DS) {
      expectCuesR200(ENTRANCES.ikwzkiClutch({ D, tgt, intensity: 1, view, landing: landing("p1") }), D, "ikwzkiClutch", ENTRANCE_TRAUMA.ikwzkiClutch);
      const bloom = beatsOf([radiant], view, D, [turn("p1")]).flatMap((beat) => beat?.cues ?? []);
      expect(bloom.length).toBeGreaterThan(0);
      expectCuesR200(bloom, D, "duoBond bloom");
      expectNoCard(bloom, IKWZKI);
    }
    expect(cuesOfRun(planWithOffsets([{ type: "cardPlayed", player: "p1", instanceId: "ik", defId: IKWZKI, costPaid: 7 }, landing("p1")], view, envOf({ intensity: FX_INTENSITY_SCALE.off })))).toEqual([]);
    expect(cuesOfRun(planWithOffsets([turn("p1"), radiant], view, envOf({ intensity: FX_INTENSITY_SCALE.off })))).toEqual([]);
  });

  it("R3407000 his gallery play ends within a Mythic's ceiling", () => {
    expectGalleryWithinCeiling(IKWZKI);
  });
});

describe("R3407000 iKwzki's signature as a page load builds it", () => {
  it("R3407000 his clutch, cue by cue, as his module loads: his palettes, the clutch's ring and the board's corners", async () => {
    // His palettes, his clutch's ring and the corners are named as the module loads: read from a module loaded inside the test, as scornboi.test.ts does.
    vi.resetModules();
    const fresh = await import("./ikwzki.ts");
    const tgt = testid.zone("you", "units", 3);
    expectClutch(fresh.ikwzkiClutch({ D: 400, tgt, intensity: NORMAL, view: fullBoardView(), landing: landing("p1") }), 400, tgt, 0);
  });
});
