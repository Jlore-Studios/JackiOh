// R9663171: Go Big or Go Home's signature (goBig.ts): a coin on its cast, a gold burst that grows with the streak
// of heads, smoke on a tails, and the jackpot on the JACKPOT_HEADS-th heads alone.

import type { GameEvent } from "@jackioh/shared";
import { ROLL_HEADS, ROLL_TAILS } from "@jackioh/engine/config";
import { describe, expect, it } from "vitest";

import { fullBoardView } from "../../../test/fixtures.ts";
import { envOf } from "../../../test/signatures.ts";
import type { FxBurstCue, FxCue, FxPlay } from "../../types.ts";
import { FX_CARD_TABLE } from "../tables.ts";
import { JACKPOT_HEADS, jackpotFlips, jackpotFlipsFixture } from "./goBig.ts";

const GO_BIG = "vaingloriousplus-021";
const D = 400;
const flip = (faces: number[], kept = 0): GameEvent => ({ type: "rolled", player: "p1", instanceId: "big", defId: GO_BIG, kind: "coin", sides: 2, rolls: [{ faces, kept }] });
const playOf = (rolled: number, hook?: FxPlay["hook"]): FxPlay => ({
  player: "p1",
  instanceId: "big",
  defId: GO_BIG,
  castOnDraw: false,
  step: rolled,
  seen: rolled === 0 ? {} : { rolled },
  ...(hook === undefined ? {} : { hook }),
});
const plan = (event: GameEvent, play: FxPlay) => {
  const view = fullBoardView();
  return jackpotFlips(event, { entry: { events: [event], durationMs: D } as never, view, env: envOf(), D }, play);
};
const kinds = (cues: readonly FxCue[] | undefined): string[] => (cues ?? []).map((cue) => cue.kind);
const burst = (cues: readonly FxCue[] | undefined): FxBurstCue => {
  const found = (cues ?? []).find((cue): cue is FxBurstCue => cue.kind === "burst");
  if (found === undefined) throw new Error("no burst");
  return found;
};

describe("R9663171 Go Big or Go Home's jackpot", () => {
  it("R9663171 its table entry is its bespoke, a signature", () => {
    expect(FX_CARD_TABLE.get(GO_BIG)).toEqual({ kind: "bespoke", key: "jackpotFlips", signature: true });
  });

  it("R9663171 its cast spins a coin over its caster's hero, and another card's play draws nothing", () => {
    const cast = (instanceId: string): GameEvent => ({ type: "cardPlayed", player: "p1", instanceId, defId: GO_BIG, costPaid: 1 });
    expect(kinds(plan(cast("big"), playOf(0))?.cues)).toEqual(["shot", "shot", "burst", "ring"]);
    expect(plan(cast("other"), playOf(0))).toBeNull();
    expect(plan(flip([ROLL_HEADS]), playOf(1, "trigger"))).toBeNull();
  });

  it("R9663171 each heads bursts bigger than the last, and only the last of the eight is the jackpot", () => {
    const steps = Array.from({ length: JACKPOT_HEADS }, (_, k) => plan(flip([ROLL_HEADS]), playOf(k + 1))?.cues);
    const counts = steps.map((cues) => burst(cues).count);
    expect(counts).toEqual([...counts].sort((a, b) => a - b));
    expect(new Set(counts).size).toBe(JACKPOT_HEADS);
    expect(steps.map((cues) => kinds(cues).includes("rays"))).toEqual([...Array<boolean>(JACKPOT_HEADS - 1).fill(false), true]);
    expect(kinds(steps.at(-1))).toEqual(expect.arrayContaining(["shake", "shot", "rays"]));
    for (const cues of steps.slice(0, -1)) expect(kinds(cues)).not.toContain("shake");
  });

  it("R9663171 a tails is smoke, whatever the streak, and a Lucky flip counts by the face it kept", () => {
    const bust = plan(flip([ROLL_TAILS]), playOf(JACKPOT_HEADS));
    expect(kinds(bust?.cues)).toEqual(["burst"]);
    expect(burst(bust?.cues).preset).toBe("smoke");
    expect(burst(plan(flip([ROLL_TAILS, ROLL_HEADS], 1), playOf(1))?.cues).preset).toBe("gold");
  });

  it("R9663171 its gallery fixture is the whole streak", () => {
    expect(jackpotFlipsFixture(fullBoardView(), "big", "p1")).toEqual(Array.from({ length: JACKPOT_HEADS }, () => flip([ROLL_HEADS])));
  });
});
