// R9945000: every word on a card of the mode is explained as the mode plays it, and nowhere else.

import { afterEach, describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { Keyword } from "@jackioh/shared";

import { faceModel, type FaceModel } from "../cards/model.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import type { GlossaryEntry } from "../wire/generated/GlossaryEntry.ts";
import { bgConstants, bgContent, bgEntry } from "./content.ts";
import { bgFace } from "./face.ts";
import { TERMS, TRIBES, modeWords } from "./terms.ts";
import { card } from "./test/fixtures.ts";

afterEach(() => {
  resetLocaleForTests();
});

const PLAIN = "bg-spikey-steven";

const every = (): FaceModel[] => {
  const { units, spells, backrow } = bgContent();
  return [units, spells, backrow].flatMap((kind) =>
    Object.keys(kind).flatMap((id) => [false, true].flatMap((radiant) => bgFace({ id, radiant }) ?? [])),
  );
};

const ruleOf = (id: string, term: string): string | undefined => bgFace({ id, radiant: false })?.glossary.find((entry) => entry.id === term)?.rule;

/** Each term of a face, those its text's tooltips read too. */
function termsIn(value: unknown): GlossaryEntry[] {
  if (Array.isArray(value)) return value.flatMap(termsIn);
  if (typeof value !== "object" || value === null) return [];
  if ("rule" in value && "tip" in value) return [value as GlossaryEntry];
  return Object.values(value).flatMap(termsIn);
}

describe("R9945000 the mode's own words", () => {
  it("R9945000 every term on every card of the mode is in the table", () => {
    const own = new Set([...Object.keys(TERMS), ...Object.keys(TRIBES), ...modeWords().map(({ id }) => id)]);
    // A card the text names is explained by its own words (R9964001), under its id.
    const isCard = (id: string): boolean => bgEntry(id.replace(/-radiant$/u, "")) !== null;
    const without = new Set(every().flatMap((face) => termsIn(face).map(({ id }) => id)).filter((id) => !own.has(id) && !isCard(id)));
    expect([...without]).toEqual([]);
  });

  it("R9964000 How to Play lists no word that no card prints, but for what a Unit's state is called", () => {
    const states = ["Burn", "Crit", "Dormant", "Vanilla"];
    const printed = new Set([...every().flatMap((face) => termsIn(face).map(({ id }) => id)), ...states]);
    expect(modeWords().map(({ id }) => id).filter((id) => !printed.has(id))).toEqual([]);
  });

  it("R9945000 and so is every keyword a Unit can gain, and what a Unit's state is called", () => {
    const keywords = bgConstants().combatKeywords.map((kind) => ({ kind }) as Keyword);
    for (const changes of [{ keywords }, { dormant: 2 }, { vanilla: true }]) {
      const terms = termsIn(bgFace(card(PLAIN, changes)));
      expect(terms.length).toBeGreaterThan(0);
      expect(terms.filter(({ id }) => !(id in TERMS) && !(id in TRIBES))).toEqual([]);
    }
  });

  it("R9945000 a term reads the same in a card's text as beside it", () => {
    for (const face of every()) {
      const beside = new Map(face.glossary.map(({ id, rule }) => [id, rule]));
      for (const { id, rule } of termsIn(face.text)) if (beside.has(id)) expect(rule, `${face.defId} ${id}`).toBe(beside.get(id));
    }
  });

  it("R9945000 no card of the card game is explained in the mode's words", () => {
    const words = new Set(modeWords().map(({ rule }) => rule));
    const shown = Object.values(CATALOG).flatMap((def) => termsIn(faceModel({ defId: def.id, def, radiant: false })));
    expect(shown.filter(({ rule }) => words.has(rule))).toEqual([]);
  });

  it("R9945000 every meaning is in Chinese too", async () => {
    await setLocale("zh-CN");
    const words = [...modeWords(), ...Object.values(TRIBES).map((rule) => ({ id: "tribe", label: "种族", rule: rule() }))];
    for (const { id, label, rule } of words) {
      expect(label, id).toMatch(/\p{Script=Han}/u);
      expect(rule, id).toMatch(/\p{Script=Han}/u);
    }
  });

  it("R9945000 a Starship Piece and the Fleet say how many a Starship takes, once on one card", () => {
    const { starshipPieces } = bgConstants();
    expect(ruleOf("bg-more-padding", "Starship Piece")).toMatch(new RegExp(`^You need ${String(starshipPieces)}\\.`, "u"));
    expect(ruleOf("bg-more-padding", "Fleet")).not.toContain(String(starshipPieces));
    const alone = every().filter(({ glossary }) => glossary.some(({ id }) => id === "Fleet") && !glossary.some(({ id }) => id === "Starship Piece"));
    expect(alone.length).toBeGreaterThan(0);
    for (const { glossary } of alone) expect(glossary.find(({ id }) => id === "Fleet")?.rule).toContain(`${String(starshipPieces)} Starship Pieces make a Starship`);
  });

  it("R9945000 a random combat keyword is said to be one the mode can give", () => {
    const rule = ruleOf("bg-keymaster-keenus", "Combat keyword");
    for (const kind of bgConstants().combatKeywords) expect(rule).toContain(kind);
    expect(bgConstants().combatKeywords).toHaveLength(6);
    expect(rule).not.toMatch(/Rush|Lifesteal|Deft|Trample|Pierce|Frenzy/u);
  });

  it("R9945000 the Rush of a Rush Token is a name: no term of its text or beside it", () => {
    const boss = bgFace({ id: "bg-rush-token-boss", radiant: false });
    expect(boss?.text.full).toContain("Rush Token");
    expect(termsIn(boss).filter(({ id }) => id === "Rush")).toEqual([]);
  });

  it("R9945000 a backrow card or a tavern spell explains no keyword of its card that it does not print", () => {
    // Core #6, Mana Well, is Tradable, and Tireless Cultivation's card is Temporary.
    for (const id of ["bg-mana-well", "bg-tireless-cultivation"]) {
      const face = bgFace({ id, radiant: false });
      for (const { kind } of face?.keywords ?? []) expect(face?.text.full).toContain(kind);
      expect(face?.glossary.map((entry) => entry.id)).not.toContain(id === "bg-mana-well" ? "Tradable" : "Temporary");
    }
  });

  it("R9945000 what the card game has no term for is explained too: a kind of card, a Token, the start of combat", () => {
    const { backrow, units } = bgContent();
    for (const entry of Object.values(backrow)) {
      const term = { trap: "Trap", fieldTrap: "Field Trap", fieldSpell: "Field Spell" }[entry.kind];
      expect(ruleOf(entry.id, term), entry.id).toBeDefined();
    }
    const starts = Object.values(units).find(({ text }) => text.includes("Start of combat:"));
    expect(ruleOf(starts?.id ?? "", "Start of combat")).toBeDefined();
    const makes = Object.values(units).find(({ text }) => text.includes("Felinor Token"));
    expect(ruleOf(makes?.id ?? "", "Token")).toBeDefined();
  });
});
