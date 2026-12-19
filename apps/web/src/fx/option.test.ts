// R8389003: the client's reveal of an `optionTaken` (option.ts): Call to Chaos's panel, titled by whether
// the option was chosen or rolled, naming the option the engine sent, inside the entry and its tail.

import type { GameEvent } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import { ANIMATIONS } from "../game/animations.ts";

import { FX_BANNER_TAIL_MS, FX_TEXT } from "./constants.ts";
import { optionCues, optionTitle } from "./option.ts";
import type { FxChaosCue } from "./types.ts";

const D = 900;

function taken(option: string, random?: true): GameEvent {
  return { type: "optionTaken", player: "p2", instanceId: "c7", defId: "vainglorious-190", option, ...(random ? { random } : {}) };
}

function panelOf(event: GameEvent): FxChaosCue {
  const panel = optionCues(event, D, 1).find((cue): cue is FxChaosCue => cue.kind === "chaos");
  if (panel === undefined) throw new Error("no option panel planned");
  return panel;
}

describe("R8389003 the option a card took, shown to both seats", () => {
  it("R8389003 a chosen deal is titled Chosen and named as the engine sent it", () => {
    const panel = panelOf(taken("Midas's Touch"));
    expect(panel.title).toBe(FX_TEXT.optionChosen);
    expect(panel.lines.map((line) => line.text)).toEqual(["Midas's Touch"]);
    expect(panel.lines[0]?.reel).toEqual(["Midas's Touch"]);
  });

  it("R8389003 a rolled deal is titled Rolled", () => {
    expect(panelOf(taken("Payday Loan", true)).title).toBe(FX_TEXT.optionRolled);
    expect(optionTitle(true)).toBe(FX_TEXT.optionRolled);
    expect(optionTitle(false)).toBe(FX_TEXT.optionChosen);
  });

  it("R8389003 the option lands inside the entry and the panel is gone by its tail", () => {
    const panel = panelOf(taken("Metal Flesh"));
    for (const line of panel.lines) {
      expect(line.landMs).toBeGreaterThanOrEqual(0);
      expect(line.landMs).toBeLessThanOrEqual(D);
    }
    expect(panel.durationMs).toBe(D + FX_BANNER_TAIL_MS);
  });

  it("R8389003 plans nothing for another event or an empty option", () => {
    expect(optionCues(taken(""), D, 1)).toEqual([]);
    expect(optionCues({ type: "turnStarted", player: "p1", turn: 1 }, D, 1)).toEqual([]);
  });

  it("R8389003 the event's row plays the option recipe on the banner", () => {
    expect(ANIMATIONS.optionTaken.fx).toEqual({ recipe: "option" });
    expect(ANIMATIONS.optionTaken.testid).toBe("turn-banner");
  });
});
