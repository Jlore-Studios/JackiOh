// R8566014: In Pursuit of Arcane Dust's signature (arcaneDust.ts): a conjure on its cast, and, as Jogg's Box's
// roulette, a sigil spun at the centre and launched at the foe on each random Spell its hooks cast.

import type { GameEvent } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import { fullBoardView } from "../../../test/fixtures.ts";
import { envOf } from "../../../test/signatures.ts";
import type { FxCue, FxPlay } from "../../types.ts";
import { FX_CARD_TABLE } from "../tables.ts";
import { dustRoulette, dustRouletteFixture } from "./arcaneDust.ts";

const DUST = "vainglorious-200";
const D = 400;
const kinds = (cues: readonly FxCue[] | undefined): string[] => (cues ?? []).map((cue) => cue.kind);
const playOf = (hook?: FxPlay["hook"]): FxPlay => ({ player: "p1", instanceId: "dust", defId: DUST, castOnDraw: false, step: 0, seen: {}, ...(hook === undefined ? {} : { hook }) });
const plan = (event: GameEvent, play: FxPlay) => {
  const view = fullBoardView();
  return dustRoulette(event, { entry: { events: [event], durationMs: D } as never, view, env: envOf(), D }, play);
};

describe("R8566014 In Pursuit of Arcane Dust's roulette", () => {
  it("R8566014 its table entry is its bespoke, beside its aura", () => {
    expect(FX_CARD_TABLE.get(DUST)).toMatchObject({ kind: "bespoke", key: "dustRoulette" });
  });

  it("R8566014 a random Spell its hook casts spins a sigil at the centre and launches it at the foe", () => {
    const [announced] = dustRouletteFixture(fullBoardView(), "dust", "p1");
    if (announced === undefined) throw new Error("the fixture announces a cast");
    const result = plan(announced, playOf("trigger"));
    expect(kinds(result?.cues)).toEqual(expect.arrayContaining(["ring", "burst", "shot"]));
    expect(result?.row).toBe("keep");
  });

  it("R8566014 its own cast conjures at its caster's hero and nothing else of a play draws", () => {
    const played: GameEvent = { type: "cardPlayed", player: "p1", instanceId: "dust", defId: DUST, costPaid: 1 };
    expect(kinds(plan(played, playOf())?.cues)).toEqual(["ring", "burst"]);
    const [announced] = dustRouletteFixture(fullBoardView(), "dust", "p1");
    if (announced === undefined) throw new Error("the fixture announces a cast");
    expect(plan(announced, playOf())).toBeNull();
  });
});
