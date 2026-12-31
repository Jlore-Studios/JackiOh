// The module's one Battlegrounds call (`crates/run/src/battlegrounds/call.rs`), over the JSON boundary.

import { describe, expect, it } from "vitest";

import type { BgAction, BgPuzzle, BgPuzzleVerdict, BgState } from "@jackioh/run";

import verdicts from "../wire/generated/bgPuzzleVerdict.json";
import { battlegrounds } from "./index.ts";

function stateOf(answer: ReturnType<typeof battlegrounds>): BgState {
  if (answer.answer !== "state") throw new Error(JSON.stringify(answer).slice(0, 200));
  return answer.state;
}

describe("the Battlegrounds call", () => {
  it("replays a fight from its input alone, to the result's hash", () => {
    let state = stateOf(battlegrounds({ create: { setup: { seed: "replay", seats: Array.from({ length: 4 }, (_, seat) => ({ name: String(seat), bot: 4 })) } } }));
    for (const salt of ["heroes", "shop"]) {
      state = stateOf(battlegrounds({ bots: { state, salt } }));
      state = stateOf(battlegrounds({ step: { state, entry: { salt, step: { type: "endPhase" } } } }));
    }
    expect(state.phase).toBe("combat");
    const found = battlegrounds({ fight: { state, seat: 0 } });
    if (found.answer !== "fight" || found.fight === null) throw new Error("no fight");
    const { input, result } = found.fight;
    const replayed = battlegrounds({ replayCombat: { input, seat: "p1" } });
    if (replayed.answer !== "replay") throw new Error("no replay");
    expect(replayed.replay.result).toEqual(result);
    expect(result.hash).not.toBe("");
  });

  it("answers a refused step in words, and changes nothing", () => {
    const state = stateOf(battlegrounds({ create: { setup: { seed: "refused", seats: [{ name: "a" }, { name: "b" }] } } }));
    const answer = battlegrounds({ step: { state, entry: { salt: "s", step: { type: "act", seat: 0, action: { type: "buy", uid: 1 } } } } });
    expect(answer).toEqual({ answer: "refused", refusal: expect.stringMatching(/\.$/u) as string });
  });

  // The file leaves the version out, or every release would change it.
  it("R9971003 the browser reaches the server's verdict", () => {
    const stamped = battlegrounds("puzzleVersion");
    if (stamped.answer !== "puzzleVersion") throw new Error("no version");
    const cases = verdicts as unknown as { puzzle: Omit<BgPuzzle, "version">; log: BgAction[]; verdict: BgPuzzleVerdict }[];
    expect(cases.map(({ verdict }) => verdict.solved)).toEqual([true, false]);
    for (const { puzzle, log, verdict } of cases) {
      const answer = battlegrounds({ puzzleVerdict: { puzzle: { ...puzzle, version: stamped.version }, log } });
      expect(answer).toEqual({ answer: "puzzleVerdict", verdict });
    }
  });
});
