// Issue #9800: Yile's Virus's start-of-turn zap stamps the resolving Virus's cause-to-target
// edge on its number, so the legibility reader recovers what zapped what.

import type { GameEvent, PlayerId, PlayerView } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import { testid } from "../../../game/contract.ts";
import { fullBoardView } from "../../../test/fixtures.ts";
import { run, tid } from "../../../test/signatures.ts";

const VIRUS = "meditative-049-2";
const D = 400;
/** The unit lane the Virus stands in. */
const LANE = 3;

/** The board with the Virus standing as "ex" in lane LANE: the card itself on the board. */
function standing(): PlayerView {
  const view = fullBoardView();
  return { ...view, you: { ...view.you, units: view.you.units.map((unit, k) => (k === LANE - 1 && unit !== null ? { ...unit, instanceId: "ex" } : unit)) } };
}

describe("Issue #9800 Yile's Virus's zap splat", () => {
  it("links the virus zap splat to its source and target", () => {
    const view = standing();
    const foe = view.opponent.units[0];
    if (foe === null || foe === undefined) throw new Error("no foe on the board");
    const zap: GameEvent = { type: "damage", sourceId: "ex", targetId: foe.instanceId, amount: 2, combat: false };
    const [hit] = run(VIRUS, [zap], D, "p1" as PlayerId, view, "startOfTurn");
    if (hit === undefined) throw new Error("no plan for the zap");
    expect(hit.row).toBe("replace");
    expect(hit.cues.find((cue) => cue.kind === "splat")).toMatchObject({
      kind: "splat",
      tone: "damage",
      amount: 2,
      at: tid(testid.card(foe.instanceId)),
      link: { from: testid.card("ex"), to: testid.card(foe.instanceId) },
    });
  });
});
