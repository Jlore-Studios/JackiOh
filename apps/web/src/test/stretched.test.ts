// R9598000: the made-up language the screens are held to is as long as a real one, and whole.

import { afterEach, describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { readerName, readerTerms } from "../cards/chinese.ts";
import { faceModel } from "../cards/model.ts";
import { getLocale, resetLocaleForTests, t } from "../i18n/i18n.ts";
import { speakStretched, STRETCH, STRETCHED, stretch, stretchedCards, stretchedSentences } from "./stretched.ts";
import { def } from "./catalog.ts";

const TOLERANCE = 0.05;

const keysOf = (text: string): string[] => text.match(/\{[^{}]*\}/g) ?? [];

function longer(pairs: readonly (readonly [string, string])[]): number {
  const size = (texts: string[]): number => texts.reduce((sum, text) => sum + text.length, 0);
  return size(pairs.map(([, long]) => long)) / size(pairs.map(([english]) => english)) - 1;
}

afterEach(() => {
  resetLocaleForTests();
});

describe("R9598000 the stretched language", () => {
  it("R9598000 the stretched language is about 35% longer and keeps every {key}", () => {
    const sentences = Object.entries(stretchedSentences()).map(([key, value]) => [key, String(value)] as const);
    const cards = stretchedCards().cards ?? {};
    const texts = Object.values(CATALOG).flatMap((card) => [
      [card.name, cards[card.id]?.name ?? ""] as const,
      [card.base.text, cards[card.id]?.base ?? ""] as const,
      [card.radiant.text, cards[card.id]?.radiant ?? ""] as const,
    ]);
    for (const pairs of [sentences, texts]) {
      expect(pairs.length).toBeGreaterThan(500);
      expect(Math.abs(longer(pairs) - STRETCH)).toBeLessThan(TOLERANCE);
      for (const [english, long] of pairs) {
        expect(keysOf(long), english).toEqual(keysOf(english));
        expect(long.split("\n").length, english).toBe(english.split("\n").length);
      }
    }
    expect(stretch("Embiggen")).toBe("Embiggenembi");
  });

  it("R9598000 the screens and the cards speak it", async () => {
    await speakStretched();
    expect(getLocale()).toBe(STRETCHED);
    expect(t("Settings")).toBe(stretch("Settings"));
    const silas = def("core-002");
    expect(readerName(silas)).toBe(stretch(silas.name));
    expect(readerTerms()?.types.Unit).toBe(stretch("Unit"));
    const token = def("core-t-bread");
    expect(faceModel({ defId: token.id, def: token, radiant: false }).typeLine).toBe(`${stretch("Token")} ${stretch(token.type)}`);
    const face = faceModel({ defId: silas.id, def: silas, radiant: false });
    expect(face.name).toBe(stretch(silas.name));
    expect(face.text.full).not.toBe(faceModel({ defId: silas.id, def: silas, radiant: false }, "en").text.full);
  });
});
