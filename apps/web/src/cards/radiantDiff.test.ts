// R277: a Radiant face prints its whole catalog text and marks what its base face's text does not
// have. The diff itself (jackioh-shared `face/diff.rs`, through the module), then every real card rendered through it.

import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { cleanup, render } from "@testing-library/react";
import { createElement } from "react";
import { afterEach, describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { fillParams, type CardDef } from "@jackioh/shared";

import { CardFace, faceText } from "./CardFace.tsx";
import { Extended } from "./inspect/Extended.tsx";
import { faceModel } from "./model.ts";
import { CardDefsProvider } from "./refContext.tsx";
import { defaultLookOf, isFullBleed } from "./versions.ts";
import { markedText, radiantMarks } from "../test/faceData.ts";

afterEach(cleanup);

const DEFS: readonly CardDef[] = Object.values(CATALOG);

/** The runs of marked text in `root`, in reading order: consecutive text inside a `.cf-mark` is one run. */
function markedStretches(root: Element): string[] {
  const out: string[] = [];
  let current: string | null = null;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
    const marked = node.parentElement?.closest(".cf-mark") !== null;
    if (marked) current = (current ?? "") + (node.textContent ?? "");
    else if (current !== null && (node.textContent ?? "") !== "") {
      out.push(current);
      current = null;
    }
  }
  if (current !== null) out.push(current);
  return out;
}

function marks(base: string, radiant: string): string[] {
  return markedText(radiant, radiantMarks(base, radiant));
}

describe("R277 the word diff", () => {
  it("R277 marks a changed number and nothing else (the user's example: True Strike's 8)", () => {
    expect(marks("Deal 4 damage to the enemy hero", "Deal 9 damage to the enemy hero")).toEqual(["9"]);
    const trueStrike = CATALOG["core-044"];
    if (trueStrike === undefined) throw new Error("the catalog has no core-044");
    expect(marks(fillParams(trueStrike, "base"), fillParams(trueStrike, "radiant"))).toEqual(["8"]);
  });

  it("R277 marks an added phrase as one stretch, over its spaces and inner separators", () => {
    expect(marks("Destroy target unit", "Destroy target unit and the units adjacent to it on its side")).toEqual([
      "and the units adjacent to it on its side",
    ]);
    expect(marks("Taunt", "Taunt; Death: summon a copy")).toEqual(["Death: summon a copy"]);
  });

  it("R277 never starts or ends a mark on a separator", () => {
    for (const card of DEFS) {
      for (const range of radiantMarks(card.base.text, card.radiant.text)) {
        const text = card.radiant.text.slice(range.start, range.end);
        expect(text, card.id).toMatch(/^[^\s,;:.()].*[^\s,;:.()]$|^[^\s,;:.()]$/s);
      }
    }
  });

  it("R277 compares words without regard to case, so a capital moved by a new clause marks nothing", () => {
    expect(marks("Bounce all units on both sides", "Choose one: bounce all units on both sides, or draw 1")).toEqual([
      "Choose one",
      "or draw 1",
    ]);
  });

  it("R277 splits a formula at its brackets, so only the changed argument is marked", () => {
    expect(marks("Deal Fib(cost+1) damage", "Deal Fib(cost+3) damage")).toEqual(["cost+3"]);
  });

  it("R277 marks the whole Radiant text when the base text is empty, and nothing when the two are equal", () => {
    expect(marks("", "Rush")).toEqual(["Rush"]);
    expect(marks("Cry: summon a copy of this unit", "Cry: summon a copy of this unit")).toEqual([]);
  });

  it("R277 R102 diffs a fused text line by line against the same ingredient's base line", () => {
    const base = "Rush, First Strike\nCry: destroy target enemy non-Human unit";
    const radiant = "Charge, First Strike\nCry: destroy all enemy non-Human units";
    expect(marks(base, radiant)).toEqual(["Charge", "all", "units"]);
  });

  it("R1302 a face printed in Chinese is marked character by character", () => {
    // MD-B13: Chinese puts no space between words, so each character is a word of its own.
    expect(radiantMarks("抽两张牌。", "抽三张牌。")).toEqual([{ start: 1, end: 2 }]);
    expect(marks("抽两张牌。", "抽三张牌。")).toEqual(["三"]);
    // Chinese punctuation separates as English does: a mark never starts or ends on it, and a run
    // of changed characters across one is one stretch.
    expect(marks("战吼：消灭一个敌方单位。", "战吼：消灭所有敌方单位，抽一张牌。")).toEqual(["所有", "抽一张牌"]);
    // A number in Chinese text is one token, as in English.
    expect(marks("造成2点伤害。", "造成12点伤害。")).toEqual(["12"]);
  });

  it("R277 a pure deletion marks nothing, so only the Radiant texts written as one mark nothing", () => {
    expect(marks("Cry: choose a Human unit", "Cry: choose a unit")).toEqual([]);
    const silent = DEFS.filter((card) => {
      const base = fillParams(card, "base");
      const radiant = fillParams(card, "radiant");
      return radiant !== base && radiantMarks(base, radiant).length === 0;
    }).map((card) => card.id);
    // Faces with no marks: Core #55 Lava Golem's is its base text less the drawback, a pure deletion by design (its
    // doubled stats carry its marks, R277), as is Classic+ #5 Guy Att's, the brief's own
    // Radiant text (docs/classic-sets.md, B7), Classic #60 Pile On's was one (B6) until issue #7203's "(2) less" marked it, and Classic+ #34 Memory Leak's (less "Choose one."); Classic #28
    // Second Wind's was one (less "exile", issue #3951) until issue #4440's "+2 mana per turn" marked it. The designer's own:
    // Meditative #89 Jlarna's (less the end-of-turn Tribute, R1225), #22.1 Fortify Mind's (R862), #47 饕餮's (less
    // "then Freeze this.", issue #3996), Classic #29 Book of Vital Kill's, Meditative+ #11, #12 and #13's Living potions (less the Tribute they
    // activate with) and Stinkyscape #9 Ticketed's (less Brittle 3, R1857000), #23 and #24 Warp Disruptors' (less
    // Brittle and Dormant, issue #6510), and Training Grounds #31 Level Up!'s (less "if it destroyed an enemy Unit",
    // issue #3951); Training Grounds #50 Legacy: Glowy Jelly Bean's was one (less "It costs (1) more.", issue #4665) until
    // issue #6510's "Make 2 cards" marked it. #48 Tranquility's
    // was one (R1021) until issue #4665's "Replenish 2 mana" marked it. #149 Wildar's is marked (#2657): its
    // Radiant face keeps the opponent's Call to Chaos and makes its own cost (0) too. Core #79 Twinspell's is its base
    // text less "Then this goes to the graveyard.", so it stays on the field to serve each turn (R3044000). Stinkyscape+
    // (§8.12) adds three of the designer's: #31 Soul Read's (less the Tribute when another seen card comes first), #72
    // Foreshadow's (less Can't attack) and #85 Body Snatch's (less "in Defense Position"); #73 Ripple's was one (less
    // Can't attack) until issue #5382 took Can't attack from both faces, which now print the same text. Classic+
    // #73.1 Classic Golem's was one (less "Radiant", issue #4292) until issue #5700's Lucky 1 marked it. The
    // Infinite Assault (§8.13, #4601) adds five of the designer's: #36 Deepfake's, #86 Replica Hatchery's, #94 Batch
    // Monarch's and #189 Clone Vat's (less the copy's Brittle) and #166 Aegis Prime's (less "While you control
    // another Taunt Unit,"). The held Felinors vs Humans (§8.14) adds seven of the designer's: #37 Old Grum's (less
    // Untributable), #85 and #86's Living potions (less the Tribute), #112.1 Recursion Module's (less its no-Cry line)
    // and the reprints #143, #161 and #186 (less the copy's Brittle, as their originals); #115 Chaos Vending
    // Machine's was one (less "Pay (2) to") until issue #5700's "Radiant" marked it. The held Vainglorious (§8.16, #5865)
    // adds two of the designer's: #4.1 Top Mobile Loser's (less "Legendary and") and #63 Kestrel's (less "Cry: Gain" and
    // "for a turn.", so its Evasive lasts), and the complete list's (R7758000) #129 and #130 ARAMs' (less Unlucky 2), #138 Big
    // Haul's (less Temporary 1) and #142 to #144 Treants' (less "Can be played on either side" and "for your opponent").
    expect(silent).toEqual([
      "core-055",
      "core-079",
      "classic-029",
      "classicplus-005",
      "classicplus-034",
      "meditative-022-1",
      "meditative-047",
      "meditative-089",
      "meditativeplus-011",
      "meditativeplus-012",
      "meditativeplus-013",
      "stinkyscape-009",
      "stinkyscape-023",
      "stinkyscape-024",
      "traininggrounds-031",
      "stinkyscapeplus-031",
      "stinkyscapeplus-072",
      "stinkyscapeplus-085",
      "felinorsvshumans-037",
      "felinorsvshumans-085",
      "felinorsvshumans-086",
      "felinorsvshumans-112-1",
      "felinorsvshumans-143",
      "felinorsvshumans-161",
      "felinorsvshumans-186",
      "vainglorious-004-1",
      "vainglorious-063",
      "vainglorious-129",
      "vainglorious-130",
      "vainglorious-138",
      "vainglorious-142",
      "vainglorious-143",
      "vainglorious-144",
      "infiniteassault-036",
      "infiniteassault-086",
      "infiniteassault-094",
      "infiniteassault-166",
      "infiniteassault-189",
    ]);
  });
});

describe("R277 every Radiant face renders its marks gold, bold and underlined", () => {
  it("R277 R279 every catalog card's Radiant face shows each marked stretch in a .cf-mark, references and all, and its base face none", () => {
    for (const card of DEFS) {
      // Each face as it prints, its `{key}` numbers filled in (B3.4 rule 5).
      const expected = marks(fillParams(card, "base"), fillParams(card, "radiant"));
      // Inside the catalog, so the names its refs link are references and nest with the marks. A face
      // that prints less than its whole text (a short form, or full art's none) prints it, marks and
      // all, in its extended description (#1017, R1017001). R3343001: a Mythic's Default prints full art while the
      // Full-art cards setting is on, so a Mythic's words are read there as a full-art card's are.
      const face = faceModel({ defId: card.id, def: card, radiant: true });
      const whole = faceText(face).shown.full === face.text.full && !isFullBleed(defaultLookOf(card.id));
      const { container, unmount } = render(
        createElement(CardDefsProvider, {
          defs: CATALOG,
          children: whole ? createElement(CardFace, { face, layout: "full" }) : createElement(Extended, { face }),
        }),
      );
      // A mark a reference's end splits ("Rush Tokens. Each": the mark runs out of the name) is one
      // stretch of marked text still, so the stretches are read off the text nodes in order.
      expect(markedStretches(container).join("|"), card.id).toBe(expected.join("|"));
      unmount();
      const base = render(createElement(CardFace, { face: faceModel({ defId: card.id, def: card, radiant: false }), layout: "full" }));
      expect(base.container.querySelector(".cf-mark"), `${card.id} base`).toBeNull();
      base.unmount();
    }
  }, 60_000);

  it("R277 the mark is a non-color cue too: bold and underlined, in the stylesheet every face loads", () => {
    const css = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "cards.css"), "utf8");
    const rule = /\.cf-mark\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(rule).toMatch(/font-weight:\s*800/);
    expect(rule).toMatch(/text-decoration:\s*underline/);
    expect(rule).toMatch(/color:\s*var\(--mark-ink\)/);
  });
});
