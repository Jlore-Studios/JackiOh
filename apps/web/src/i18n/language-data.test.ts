// R9596000: a language is data alone. The made-up one's card words are crates/tools/tests/fixtures/language.json, which
// crates/tools/tests/export_card_text.rs writes and checks as it does every real one's; its sentences are here.

import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { CATALOG } from "@jackioh/cards";
import type { CardDef } from "@jackioh/shared";
import { beforeAll, describe, expect, it } from "vitest";

import made from "../../../../crates/tools/tests/fixtures/language.json";
import { CARD_TABLES, listSeparator, loadCardTables, readerDef, readerName, readerTerms } from "../cards/chinese.ts";
import { faceModel } from "../cards/model.ts";
import { DEFAULT_FILTER, matchesFilter } from "../game/deckbuilder/filters.ts";
import { LOCALES, formatNumber, inLanguage, openingCapital, t, type Dictionary, type Entry, type Locale } from "./i18n.ts";
import { loadLanguage } from "./languages.ts";

const HERE = dirname(fileURLToPath(import.meta.url));

/** The made-up language's own tag, a hidden one. */
const TAG: Locale = "pt-BR";

const SENTENCES: Dictionary = {
  "Your turn": "Via vico",
  "{who} attacks {target}": "{who} atakas {target}",
  "Your decks didn't load: {why}": "Viaj kartaroj ne venis: {why}",
  "{count} cards left": { one: "{count} karto restas", other: "{count} kartoj restas" },
  "{shown} of your friends": { one: "{shown} amiko via", other: "{shown} amikoj viaj" },
  offline: "senkonekte",
};

const card = (id: string) => {
  const def = CATALOG[id];
  if (def === undefined) throw new Error(id);
  return def;
};

function inMadeUp<T>(run: () => T): T {
  return inLanguage(TAG, SENTENCES, run);
}

beforeAll(async () => {
  await loadCardTables();
  const loaded = await loadLanguage(TAG, {
    sentences: { [TAG]: () => Promise.resolve(SENTENCES) },
    cards: { [TAG]: () => Promise.resolve(made) },
  });
  expect(loaded).toBe(SENTENCES);
});

describe("R9596000 a language from data alone", () => {
  it("R9596000 a language from data alone reads a card, a sentence, a plural and a missing entry", () => {
    inMadeUp(() => {
      const face = faceModel({ defId: "core-001", def: card("core-001"), radiant: false });
      expect(face.name).toBe("Granda D");
      expect(face.typeLine).toBe("Ulo");
      expect(face.text.full).toBe("Aŭro: Viaj Uloj en Defendo havas +2 Atakon kaj +2 Armaĵon.");
      expect(readerName(card("core-001"))).toBe("Granda D");
      expect(readerTerms()?.tags.Human).toBe("Homo");
      expect(listSeparator()).toBe("; ");

      expect(t("Your turn")).toBe("Via vico");
      expect(t("Your decks didn't load: offline")).toBe("Viaj kartaroj ne venis: senkonekte");
      expect(t("{count} cards left", { count: 1 })).toBe("1 karto restas");
      expect(t("{count} cards left", { count: 3 })).toBe("3 kartoj restas");

      expect(t("Your deck is full")).toBe("Your deck is full");
      expect(readerName(card("core-010"))).toBe(card("core-010").name);
      expect(faceModel({ defId: "core-010", def: card("core-010"), radiant: false }).text.full).toBe(
        faceModel({ defId: "core-010", def: card("core-010"), radiant: false }, "en").text.full,
      );
      expect(readerDef(card("core-019")).radiant.text, "a face it lacks").toBe(card("core-019").radiant.text);
    });
    expect(t("Your turn"), "and English is as it was").toBe("Your turn");
    expect(readerName(card("core-001"))).toBe(card("core-001").name);
  });

  it("R9596000 a fused card with a part that prints no text reads in the language", () => {
    const join = (face: "base" | "radiant"): string => `${card("core-001")[face].text}\n${card("core-008")[face].text}`;
    const fused: CardDef = {
      ...card("core-001"),
      id: "t-1:core-001+core-008",
      ingredients: [{ defId: "core-001" }, { defId: "core-008" }],
      base: { ...card("core-001").base, text: join("base") },
      radiant: { ...card("core-001").radiant, text: join("radiant") },
    };
    inMadeUp(() => {
      for (const face of ["base", "radiant"] as const) {
        expect(card("core-008")[face].text, "PREMISE: Mr. Vanilla prints no text").toBe("");
        expect(readerDef(fused)[face].text).toBe(`${readerDef(card("core-001"))[face].text}\n`);
        expect(readerDef(fused)[face].text).not.toBe(fused[face].text);
      }
    });
  });

  it("R9596000 a sentence whose value has no words of its own stays in English whole", () => {
    inMadeUp(() => {
      expect(t("Your decks didn't load: the server is away")).toBe("Your decks didn't load: the server is away");
      expect(t("Your decks didn't load: X12")).toBe("Viaj kartaroj ne venis: X12");
    });
  });

  it("R9596000 a card the view flags is Simplified Chinese to its reader too", () => {
    inMadeUp(() => {
      const flagged = faceModel({ defId: "core-001", def: card("core-001"), radiant: false, chinese: true });
      expect(flagged.name).toBe(CARD_TABLES["zh-CN"]?.cards["core-001"]?.name);
    });
  });

  it("R9596000 a plural reads a count formatted as 1.000, and the one number under any other name", () => {
    const entry: Entry = { one: "one", many: "many", other: "other" };
    inLanguage("es", { "{count} wins": entry, "{shown} in {place}": entry, "{a} to {b}": entry }, () => {
      expect(formatNumber(1_000_000)).toBe("1.000.000");
      expect(t("{count} wins", { count: formatNumber(1) })).toBe("one");
      expect(t("{count} wins", { count: formatNumber(1.5) })).toBe("other");
      expect(t("{count} wins", { count: formatNumber(1_000_000) }), "a million is its own form in Spanish").toBe("many");
      expect(t("{shown} in {place}", { shown: 1, place: "Core" })).toBe("one");
      expect(t("{a} to {b}", { a: 1, b: 1 }), "two numbers name no count").toBe("other");
    });
    inMadeUp(() => {
      expect(t("{shown} of your friends", { shown: formatNumber(1) })).toBe("1 amiko via");
    });
  });

  it("R9596000 a deck search finds a card by its name in the reader's language or in English", () => {
    const finds = (search: string): boolean => matchesFilter(card("core-001"), { ...DEFAULT_FILTER, search });
    expect(finds("granda")).toBe(false);
    inMadeUp(() => {
      expect(finds("granda")).toBe(true);
      expect(finds(card("core-001").name)).toBe(true);
    });
  });

  it("R9596000 a capital follows the reader's own letters", () => {
    expect(openingCapital("iki")).toBe("Iki");
    inLanguage("tr", {}, () => {
      expect(openingCapital("iki")).toBe("İki");
    });
    expect(openingCapital("")).toBe("");
  });

  it("R9596000 a language with no file yet reads in English", async () => {
    await expect(loadLanguage("ko", { sentences: {}, cards: {} })).resolves.toEqual({});
    inLanguage("ko", {}, () => {
      expect(readerTerms()).toBeUndefined();
      expect(readerName(card("core-001"))).toBe(card("core-001").name);
      expect(faceModel({ defId: "core-001", def: card("core-001"), radiant: false }).name).toBe(card("core-001").name);
    });
  });
});

/** The `{key}`s of a sentence, `{key|one|many}` counted as its key. */
function tokens(text: string): string[] {
  return [...text.matchAll(/\{(\w+)(?:\|[^|{}]*\|[^|{}]*)?\}/gu)].map((match) => match[1] ?? "").sort();
}

/** What is wrong with a language's sentences. A key no screen uses any more is no fault: it is never read. */
function faults(tag: string, dictionary: Dictionary): string[] {
  const forms = new Set<string>(new Intl.PluralRules(tag).resolvedOptions().pluralCategories);
  return Object.entries(dictionary).flatMap(([key, entry]) => {
    const written: Record<string, string | undefined> = typeof entry === "string" ? { other: entry } : entry;
    const found = Object.entries(written).flatMap(([form, text]) => {
      if (!forms.has(form)) return [`${key}: ${tag} has no plural form "${form}"`];
      if (typeof text !== "string" || (text.trim() === "" && key.trim() !== "")) return [`${key}: "${form}" is blank`];
      return tokens(text).join() === tokens(key).join() ? [] : [`${key}: "${form}" has other {key}s`];
    });
    return typeof written["other"] === "string" ? found : [...found, `${key}: no "other"`];
  });
}

describe("R9596000 every language's sentences meet the checks", () => {
  it("R9596000 each file names a language of LOCALES and holds no fault", () => {
    const files = readdirSync(HERE).filter((name) => name.endsWith(".json") && name !== "zh-CN.json");
    for (const name of files) {
      const tag = name.slice(0, -".json".length);
      expect(Object.keys(LOCALES), name).toContain(tag);
      expect(faults(tag, JSON.parse(readFileSync(join(HERE, name), "utf8")) as Dictionary), name).toEqual([]);
    }
    expect(faults(TAG, SENTENCES)).toEqual([]);
  });

  it("R9596000 each check catches a bad entry", () => {
    const only = (entry: unknown, tag = "es"): string[] => faults(tag, { "{count} cards": entry } as Dictionary);
    expect(only("cartas")).toEqual(['{count} cards: "other" has other {key}s']);
    expect(only({ one: "{count} carta" })).toEqual(['{count} cards: no "other"']);
    expect(only(" ")).toEqual(['{count} cards: "other" is blank']);
    expect(only({ one: "{count}", other: "{count}" }, "ko")).toEqual(['{count} cards: ko has no plural form "one"']);
  });
});
