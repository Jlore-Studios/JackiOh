// R3405001: Mayor Medinamogger's signature (mayorMedinamogger.ts), cue by cue, past what
// signatures.units-a.test.ts holds: his entrance's bunting, coin, glint, ring, confetti and shake in Hustle's cash
// look, every one after his entry's lead (R3405000), the bunting and the coin mirrored for the landing's seat only
// when the entrance knows both the board and the landing; and the look, the counts and the points his module builds
// as it loads.

import type { GameEvent, PlayerId } from "@jackioh/shared";
import { describe, expect, it, vi } from "vitest";

import { testid } from "../../../game/contract.ts";
import { fullBoardView } from "../../../test/fixtures.ts";
import { lookOf } from "../../../test/fxPlan.ts";
import { tid } from "../../../test/signatures.ts";
import { frac } from "../../build.ts";
import { FX_INTENSITY_SCALE, FX_SLAM_AT } from "../../constants.ts";
import { figureTint } from "../../figures.ts";
import { FLAVOR_LOOKS } from "../../flavors.ts";
import type { FxCue } from "../../types.ts";
import { ENTRANCE_TRAUMA } from "../recipe.ts";
import { coinFlip } from "./mayorMedinamogger.ts";

const MAYOR = "meditative-086";
const D = 1000;
const LEAD = 200;
const LANE = 3;
const TGT = testid.zone("you", "units", LANE);
const NORMAL = FX_INTENSITY_SCALE.normal;

/** Hustle's cash sub-look: not Hustle's own. */
const CASH = lookOf("Hustle/cash");

const landing = (player: PlayerId): Extract<GameEvent, { type: "summoned" }> => ({ type: "summoned", player, instanceId: "ex", defId: MAYOR, row: "units", lane: LANE });

/** His entrance as it plays after `lead`, its figures wearing `side`. */
function flipAfter(lead: number, side: object): FxCue[] {
  const span = D - lead;
  const slam = lead + frac(FX_SLAM_AT, span);
  const flip = lead + frac(0.15, span);
  const tint = figureTint(CASH);
  return [
    { kind: "figure", figure: "bunting", at: tid(TGT), tint, delayMs: lead, durationMs: span + 300, ...side },
    { kind: "figure", figure: "silverCoin", at: tid(TGT), tint, delayMs: flip, durationMs: D - flip + 300, ...side },
    { kind: "burst", preset: "sparkle", at: tid(TGT, { x: 0.5, y: 0.3 }), delayMs: slam, count: 8, spread: "point", power: 0.5, colors: CASH.colors },
    { kind: "ring", preset: CASH.particle, at: tid(TGT), delayMs: slam, durationMs: expect.any(Number) as number },
    { kind: "burst", preset: CASH.particle, at: tid(TGT, { x: 0.5, y: 0.05 }), delayMs: slam, count: 24, spread: "area", power: 1.1, colors: CASH.colors },
    { kind: "shake", trauma: ENTRANCE_TRAUMA.coinFlip, delayMs: slam },
  ];
}

describe("R3405001 Mayor Medinamogger's signature, cue by cue", () => {
  it("R3405000 bunting snaps over him at his entry's lead and his coin leaves his hand 15% into the motion, both 300 ms past the entry; at the slam it glints, rings and the crowd's confetti bursts, all in cash", () => {
    expect(coinFlip({ D, tgt: TGT, intensity: NORMAL, view: fullBoardView(), landing: landing("p1"), leadMs: LEAD })).toEqual(flipAfter(LEAD, { side: "you" }));
    expect(CASH.colors).not.toEqual(FLAVOR_LOOKS.Hustle.colors);
  });

  it("R3405001 with no lead his bunting snaps at once", () => {
    expect(coinFlip({ D, tgt: TGT, intensity: NORMAL })).toEqual(flipAfter(0, {}));
  });

  it("R3405001 his bunting and his coin face the landing's seat only when the entrance has both the board and the landing", () => {
    const view = fullBoardView();
    const theirs = coinFlip({ D, tgt: TGT, intensity: NORMAL, view, landing: landing("p2") });
    expect(theirs.slice(0, 2)).toMatchObject([{ side: "opponent" }, { side: "opponent" }]);
    for (const plan of [{}, { view }, { landing: landing("p2") }]) {
      const cues = coinFlip({ D, tgt: TGT, intensity: NORMAL, ...plan });
      expect(cues[0]).not.toHaveProperty("side");
      expect(cues[1]).not.toHaveProperty("side");
    }
  });
});

describe("R3405001 Mayor Medinamogger's signature as a page load builds it", () => {
  it("R3405001 his look is the cash sub-look, his coin is caught high in his zone and the confetti bursts over its top", async () => {
    // His look, counts and points are built as the module loads: read from a module loaded inside the test, as scornboi.test.ts does.
    vi.resetModules();
    const fresh = await import("./mayorMedinamogger.ts");
    expect(fresh.coinFlip({ D, tgt: TGT, intensity: NORMAL })).toEqual(flipAfter(0, {}));
  });
});
