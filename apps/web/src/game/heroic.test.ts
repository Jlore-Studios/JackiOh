// R5865551: how the client names a Heroic card's two plays (R5865020). The Mighty play is the embiggen play whose
// declaration offers `MIGHTY` alone, so the client reads it off the engine's legal candidates (CLAUDE.md rule 7):
// the embiggen picker names the dearer version "Mighty (+N)", N the premium the card's two printed prices make,
// and the `mighty` option reads "Mighty" with its words, on every Heroic card alike.

import type { ActionBody } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import zhCN from "../i18n/zh-CN.json";
import { outstandingNeed, type Interaction } from "./actions.ts";
import { MIGHTY_OPTION } from "./contract.ts";
import { MIGHTY_TEXT, mightyLabel, modeText } from "./modeText.ts";

function playing(candidates: ActionBody[]): Interaction {
  return { stage: "playing", instanceId: "h1", candidates, picked: {} };
}

describe("R5865551 a Heroic card's Mighty play", () => {
  it("R5865551 the embiggen choice is Mighty when every dearer candidate declares MIGHTY alone, and plain Embiggen otherwise", () => {
    const heroic: ActionBody[] = [
      { type: "play", instanceId: "h1", embiggen: false, modes: ["one"] },
      { type: "play", instanceId: "h1", embiggen: false, modes: ["two"] },
      { type: "play", instanceId: "h1", embiggen: false, modes: ["three"] },
      { type: "play", instanceId: "h1", embiggen: true, modes: [MIGHTY_OPTION] },
    ];
    expect(outstandingNeed(playing(heroic))).toEqual({ kind: "embiggen", min: 1, max: 1, values: [false, true], mighty: true });
    // An embiggen card without the declaration asks as it always has.
    const embiggen: ActionBody[] = [
      { type: "play", instanceId: "h1", embiggen: false },
      { type: "play", instanceId: "h1", embiggen: true },
    ];
    expect(outstandingNeed(playing(embiggen))).toEqual({ kind: "embiggen", min: 1, max: 1, values: [false, true] });
    // A dearer play that declares an ordinary mode is no Mighty one.
    const moded: ActionBody[] = [
      { type: "play", instanceId: "h1", embiggen: false, modes: ["one"] },
      { type: "play", instanceId: "h1", embiggen: true, modes: ["one"] },
    ];
    expect(outstandingNeed(playing(moded))).not.toHaveProperty("mighty");
    expect(MIGHTY_OPTION).toBe("mighty");
  });

  it("R5865551 the Mighty version is labelled by its printed premium, as the card's text labels it", () => {
    expect(mightyLabel({ base: 4, embiggen: 6 })).toBe("Mighty (+2)");
    expect(mightyLabel({ base: 3, embiggen: 4 })).toBe("Mighty (+1)");
    // A premium other than mana prints no two prices to subtract (R5865020): the plain word.
    expect(mightyLabel({ base: 4, embiggen: 4 })).toBe("Mighty");
    expect(mightyLabel(4)).toBe("Mighty");
    expect(mightyLabel("X")).toBe("Mighty");
    expect(mightyLabel(undefined)).toBe("Mighty");
  });

  it("R5865551 the mighty option reads Mighty on any Heroic card, its words in Chinese too", () => {
    for (const id of ["vainglorious-038", "vainglorious-044", undefined]) {
      expect(modeText(id, MIGHTY_OPTION)).toEqual({ label: "Mighty", detail: "Every Heroic option, in the order printed." });
    }
    for (const words of [MIGHTY_TEXT.label, MIGHTY_TEXT.detail, "Mighty (+{premium})", "Play the normal or the Mighty version?"]) {
      expect(Object.hasOwn(zhCN, words), words).toBe(true);
    }
  });
});
