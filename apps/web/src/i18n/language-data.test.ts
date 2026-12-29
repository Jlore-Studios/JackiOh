// R9596000: a language is data alone. The made-up one's card words are crates/tools/tests/fixtures/language.json, which
// crates/tools/tests/export_card_text.rs writes and checks as it does every real one's; its sentences are here.

import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { CATALOG } from "@jackioh/cards";
import type { CardDef } from "@jackioh/shared";
import { beforeAll, describe, expect, it } from "vitest";

import zhTWCards from "../../../../crates/cards/languages/zh-TW.json";
import made from "../../../../crates/tools/tests/fixtures/language.json";
import { CARD_TABLES, drawnName, listSeparator, loadCardTables, readerDef, readerName, readerTerms } from "../cards/chinese.ts";
import { faceModel } from "../cards/model.ts";
import { DEFAULT_FILTER, matchesFilter } from "../game/deckbuilder/filters.ts";
import { rankCaption } from "../rank/rank.ts";
import {
  LOCALES,
  formatList,
  formatNumber,
  inLanguage,
  joined,
  openingCapital,
  openingSmall,
  t,
  together,
  type Dictionary,
  type Entry,
  type Locale,
} from "./i18n.ts";
import { loadLanguage } from "./languages.ts";
import zhTW from "./zh-TW.json";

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
  "Try again later": "Provu poste",
  "On your board: {why}": "Sur via tabulo: {why}",
  "Lists: {lists}": "Listoj: {lists}",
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
      // R9534000: a past version keeps its version, whether its id or its option says it.
      expect(drawnName(false, "core-001@v0.6.7b", "Big D-fender [v0.6.7b]", { ...card("core-001"), id: "core-001@v0.6.7b" })).toBe("Granda D [v0.6.7b]");
      expect(drawnName(false, "core-001", "Big D-fender [v0.6.7b]", card("core-001"), "v0.6.7b")).toBe("Granda D [v0.6.7b]");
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

  it("R9596000 a sentence given another as a value is English whole when either has no words", () => {
    const away = "The server is away";
    inMadeUp(() => {
      expect(t("Your decks didn't load: {why}", { why: t("Try again later") })).toBe("Viaj kartaroj ne venis: Provu poste");
      expect(t("Your decks didn't load: {why}", { why: t(away) })).toBe(`Your decks didn't load: ${away}`);
      expect(t("On your board: {why}", { why: openingSmall(t(away)) })).toBe("On your board: the server is away");
      expect(t("On your board: {why}", { why: openingSmall(t("Try again later")) })).toBe("Sur via tabulo: provu poste");
      expect(t("The deck {name} failed: {why}", { name: "Via vico deck", why: t("Try again later") }), "the outer one lacks words").toBe(
        "The deck Via vico deck failed: Try again later",
      );
      expect(t("On your board: {why}", { why: t("Your decks didn't load: {why}", { why: t(away) }) }), "two deep").toBe(
        `On your board: Your decks didn't load: ${away}`,
      );
      expect(t("On your board: {why}", { why: t(t("Try again later")) }), "words looked up twice").toBe("Sur via tabulo: Provu poste");
      expect(t("Lists: {lists}", { lists: joined([t("Try again later"), t(away)], t(", ")) })).toBe(`Lists: Try again later, ${away}`);
      expect(t("Lists: {lists}", { lists: joined([t("Try again later"), t("offline")], t(", ")) })).toBe("Listoj: Provu poste, senkonekte");
      expect(t("Lists: {lists}", { lists: formatList([t("Try again later"), t(away)]) })).toBe(`Lists: Try again later and ${away}`);
      expect(together("Your turn", away)).toEqual(["Your turn", away]);
      expect(together("Your turn", "Try again later")).toEqual(["Via vico", "Provu poste"]);
    });
  });

  it("R9596000 a rank inside a sentence is English with it", () => {
    const caption = (): string => rankCaption({ seasonId: "v0.2", tier: "golden", division: 1 });
    const parts = { "Golden Grape": "Uva Dorada" };
    const sentence = { "Rank: {rank}": "Rango: {rank}" };
    const said = (): string => t("Rank: {rank}", { rank: caption() });
    expect(inLanguage("es", { ...parts, ...sentence }, said)).toBe("Rango: Uva Dorada I");
    expect(inLanguage("es", parts, said), "no words for the sentence").toBe("Rank: Golden Grape I");
    expect(inLanguage("es", sentence, said), "no words for the tier").toBe("Rank: Golden Grape I");
  });

  it("R9596000 a name the client was given is no missing sentence", () => {
    const attack = "{who} attacks {target}";
    inMadeUp(() => {
      const names = { who: "Big Bad Bob", target: "My Second Deck" };
      expect(t(attack, names)).toBe("Big Bad Bob atakas My Second Deck");
      expect(t("Big Bad Bob attacks offline")).toBe("Big Bad Bob attacks offline");
      expect(t(attack, names), "nor once a finished sentence held it").toBe("Big Bad Bob atakas My Second Deck");
      expect(t(attack, { who: readerName(card("core-010")), target: "offline" })).toBe(`${card("core-010").name} atakas offline`);
      expect(t("{count} × {pack}", { count: 2, pack: t("Try again later") }), "a key of signs alone").toBe("2 × Provu poste");
    });
  });

  it("R9596000 Chinese keeps the reading it always had", () => {
    inLanguage("zh-CN", { "Your decks didn't load: {why}": "无法加载卡组：{why}" }, () => {
      expect(t("Your decks didn't load: {why}", { why: t("The server is away") })).toBe("无法加载卡组：The server is away");
      expect(together("Your turn", "The server is away")).toEqual(["Your turn", "The server is away"]);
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

describe("#9607 one English term is one Traditional Chinese term", () => {
  const { glossary, tags } = zhTWCards.terms;
  const tokenNames = Object.values(CATALOG)
    .map((def) => def.name)
    .filter((name) => name.endsWith(" Token"));

  // A placeholder is not English, so a key is searched without its `{name}`s.
  // Each pattern holds the forms a search for the term itself misses: another tense, a space for the hyphen, a plural.
  it.each([
    { term: "Steal", english: /\b(?:steal(?:s|ing)?|stole|stolen)\b/i, word: glossary.Steal, never: "偷" },
    { term: "Roll-Lock", english: /\broll[- ]locks?\b/i, word: tags["Roll-Lock"], never: `${tags["Roll-Lock"]}定` },
    { term: "Token", english: new RegExp(`\\b(?:${tokenNames.join("|")})s?\\b`), word: tags.Token, never: "代幣" },
    { term: "Contraptions beside the card", english: /\bon each side\b/i, word: "兩側", never: "雙方" },
    { term: "Privacy policy", english: /\bprivacy policy\b/i, word: "隱私權政策", never: "隱私政策" },
    { term: "Trio", english: /\btrios?\b/i, word: "三套牌組", never: "三套組" },
    { term: "Playmat", english: /\bplaymats?\b/i, word: "桌墊", never: "牌墊" },
    { term: "Dungeon run", english: /\b(?:your|this|daily|dungeon) runs?\b/i, word: "探險", never: "闖關" },
    { term: "Stats", english: /(?<!player )\bstats\b/, word: "屬性", never: "身材" },
    { term: "Concede", english: /\bconced(?:e|ed|ing)\b/i, word: "認輸", never: "投降" },
    { term: "Rematch", english: /\brematch\b/i, word: "再戰", never: "再來一局" },
    { term: "Face-down", english: /\bface[- ]down\b/i, word: "背面", never: "蓋放" },
    { term: "Ladder", english: /\bladder\b/i, word: "天梯", never: "階梯" },
    { term: "Patch", english: /\bpatch(?:es)?\b(?! notes)/i, word: "版本", never: "本次更新" },
    { term: "Mute", english: /\bmuted?\b/i, word: "靜音", never: "封鎖" },
    { term: "Coin flip", english: /\bflip(?:s|ped)?\b/i, word: "拋", never: "擲" },
  ])("#9607 $term keeps its glossary word in every sentence", ({ english, word, never }) => {
    const named = [...Object.entries(zhTW), ...Object.entries(zhTWCards.sentences)].filter(([key]) =>
      english.test(key.replace(/\{\w+\}/g, "")),
    );
    expect(named.length).toBeGreaterThan(0);
    expect(named.filter(([, line]) => !line.includes(word) || line.includes(never))).toEqual([]);
  });
});
