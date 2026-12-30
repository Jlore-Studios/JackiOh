// `/dev/jlards` (#10376): one address is one board, played to by the engine itself.

import { describe, expect, it } from "vitest";

import { loadEnginePort } from "../../game/engine.ts";
import { JLARDS_DEV_SEED, JLARDS_DEV_TURN, readParams, scriptedMove, sessionAt } from "./jlards.tsx";

describe("#10376 /dev/jlards", () => {
  it("#10376 reads its seed and turn, and has a board without either", () => {
    expect(readParams("")).toEqual({ seed: JLARDS_DEV_SEED, turn: JLARDS_DEV_TURN });
    expect(readParams("?seed=7&turn=3")).toEqual({ seed: "7", turn: 3 });
    expect(readParams("?turn=0")).toEqual({ seed: JLARDS_DEV_SEED, turn: JLARDS_DEV_TURN });
  });

  it("#10376 stands on the turn it names with a shop, purchases on both sides and a move to make", async () => {
    const session = sessionAt(await loadEnginePort(), readParams(""));
    const view = session.view();
    expect(view.turn).toBe(JLARDS_DEV_TURN);
    expect(view.active).toBe(session.seat);
    expect(view.jlards?.piles.length).toBeGreaterThan(0);
    expect(view.jlards?.you.bought.length).toBeGreaterThan(0);
    expect(view.jlards?.opponent.bought.length).toBeGreaterThan(0);
    expect(scriptedMove(view, session.legal())).toBeDefined();
  });

  it("#10376 the same address is the same board", async () => {
    const port = await loadEnginePort();
    const at = (): string => JSON.stringify(sessionAt(port, readParams("?seed=9&turn=4")).view());
    expect(at()).toBe(at());
  });
});
