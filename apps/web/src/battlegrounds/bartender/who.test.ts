// Which bartender a lobby has.

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { BgState, BgView } from "@jackioh/run";

import { battlegrounds } from "../../wasm/index.ts";
import { bgContent } from "../content.ts";
import { playedLobby, seenBy } from "../test/fixtures.ts";
import { BARTENDERS, BARTENDER_NAMES, bartenderOf } from "./who.ts";

function shopOf(seed: string): BgView {
  const seats = Array.from({ length: 8 }, (_, seat) => ({ name: `Player ${String(seat + 1)}`, bot: 1 }));
  let state: BgState | null = null;
  for (const call of ["create", "bots", "endPhase"] as const) {
    const answer = battlegrounds(
      call === "create" || state === null
        ? { create: { setup: { seed, seats } } }
        : call === "bots"
          ? { bots: { state, salt: seed } }
          : { step: { state, entry: { salt: seed, step: { type: "endPhase" } } } },
    );
    if (answer.answer !== "state") throw new Error(answer.answer);
    state = answer.state;
  }
  if (state === null) throw new Error("no lobby");
  return seenBy(state, 0);
}

describe("R9954000 a lobby's bartender", () => {
  it("R9954000 is one and the same for every seat, in every round, to the end, and after the state is stored and read", () => {
    const { combats, over } = playedLobby();
    const seen = new Set([...combats, over, JSON.parse(JSON.stringify(over)) as BgState].flatMap((state) => state.seats.map((_, seat) => bartenderOf(seenBy(state, seat)))));
    expect(seen.size).toBe(1);
    expect(BARTENDERS).toContain([...seen][0]);
  });

  it("R9954000 nobody stands there while the heroes are picked", () => {
    const view = shopOf("one");
    expect(bartenderOf({ ...view, phase: "hero" })).toBeNull();
    expect(bartenderOf(view)).not.toBeNull();
  });

  it("R9954000 is any of the four, the same names around the table or not", () => {
    const drawn = Array.from({ length: 60 }, (_, at) => bartenderOf(shopOf(`lobby ${String(at)}`)));
    for (const who of BARTENDERS) expect(drawn.filter((one) => one === who).length, who).toBeGreaterThan(4);
  });

  it("R9954000 has a name of their own: no hero's, and no card's", () => {
    const taken = [...Object.values(bgContent().heroes), ...Object.values(CATALOG)].map((one) => one?.name.toLowerCase());
    for (const name of Object.values(BARTENDER_NAMES)) for (const word of [name, ...name.split(" ")]) expect(taken).not.toContain(word.toLowerCase());
  });
});
