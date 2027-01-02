// R9596000: a language is data alone. The made-up one's card words are crates/tools/tests/fixtures/language.json, which
// crates/tools/tests/export_card_text.rs writes and checks as it does every real one's; its sentences are here.

import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { CATALOG } from "@jackioh/cards";
import type { CardDef } from "@jackioh/shared";
import { beforeAll, describe, expect, it } from "vitest";

import made from "../../../../crates/tools/tests/fixtures/language.json";
import trCards from "../../../../crates/cards/languages/tr.json";
import trInterface from "./tr.json";
import { CARD_TABLES, drawnName, listSeparator, loadCardTables, readerDef, readerName, readerTerms } from "../cards/chinese.ts";
import { faceModel } from "../cards/model.ts";
import * as countWords from "../game/countWords.ts";
import { DEFAULT_FILTER, matchesFilter } from "../game/deckbuilder/filters.ts";
import { MODE_TEXT, RADIANT_MODE_TEXT } from "../game/modeText.ts";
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

const HERE = dirname(fileURLToPath(import.meta.url));

/** The made-up language's own tag: a real one's, whose place its words take here. */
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

/** Whether a key's space at an edge is gone: the screens join such a sentence to the words beside it. A full-width sign spaces itself. */
function unspaced(key: string, text: string): boolean {
  return (/^\s/u.test(key) && !/^[\s，、：（]/u.test(text)) || (/\s$/u.test(key) && !/[\s，、：）]$/u.test(text));
}

/** What is wrong with a language's sentences. A key no screen uses any more is no fault: it is never read. */
function faults(tag: string, dictionary: Dictionary): string[] {
  const forms = new Set<string>(new Intl.PluralRules(tag).resolvedOptions().pluralCategories);
  return Object.entries(dictionary).flatMap(([key, entry]) => {
    const written: Record<string, string | undefined> = typeof entry === "string" ? { other: entry } : entry;
    const found = Object.entries(written).flatMap(([form, text]) => {
      if (!forms.has(form)) return [`${key}: ${tag} has no plural form "${form}"`];
      if (typeof text !== "string" || (text.trim() === "" && key.trim() !== "")) return [`${key}: "${form}" is blank`];
      if (unspaced(key, text)) return [`${key}: "${form}" lost a space at its edge`];
      if (forms.size === 1 && /\{\w+\|/u.test(text)) return [`${key}: ${tag} has one form, so write a plain {key}`];
      return tokens(text).join() === tokens(key).join() ? [] : [`${key}: "${form}" has other {key}s`];
    });
    return typeof written["other"] === "string" ? found : [...found, `${key}: no "other"`];
  });
}

/** The keys a language's file writes, in order: `JSON.parse` keeps the last of two lines with one key and says nothing. */
function writtenKeys(json: string): string[] {
  return [...json.matchAll(/^ {2}("(?:[^"\\]|\\.)*"):/gmu)].map((match) => JSON.parse(match[1] ?? "null") as string);
}

/** The keys written more than once. */
function repeatedKeys(json: string): string[] {
  const seen = new Set<string>();
  return writtenKeys(json).filter((key) => seen.size === seen.add(key).size);
}

describe("R9596000 every language's sentences meet the checks", () => {
  // Two branches that add the same sentences in different places merge with no conflict (#10328 beside #10338).
  it("R9596000 each file writes a key once", () => {
    for (const name of readdirSync(HERE).filter((file) => file.endsWith(".json"))) {
      const json = readFileSync(join(HERE, name), "utf8");
      expect(new Set(writtenKeys(json)).size, `${name}: every key was read`).toBe(Object.keys(JSON.parse(json) as Dictionary).length);
      expect(repeatedKeys(json), name).toEqual([]);
    }
    expect(repeatedKeys('{\n  "One": "Uno",\n  "Two \\"x\\"": "Dos",\n  "One": "Un"\n}')).toEqual(["One"]);
  });

  it("R9596000 each file names a language of LOCALES and holds no fault", () => {
    const files = readdirSync(HERE).filter((name) => name.endsWith(".json") && name !== "zh-CN.json");
    for (const name of files) {
      const tag = name.slice(0, -".json".length);
      expect(Object.keys(LOCALES), name).toContain(tag);
      expect(faults(tag, JSON.parse(readFileSync(join(HERE, name), "utf8")) as Dictionary), name).toEqual([]);
    }
    expect(faults(TAG, SENTENCES)).toEqual([]);
  });

  it("#9672 French puts a no-break space before : ; ! and ?", () => {
    const bad = (text: string): boolean => {
      if (/ [:;!?]/.test(text)) return true;
      if (/[^\s\u00a0]:($| )/.test(text)) return true;
      if (/[^\s\u00a0][;!?]($| )/.test(text)) return true;
      if (/«(?!\u00a0)|(?<!\u00a0)»/.test(text)) return true;
      return false;
    };
    expect(bad("Bonjour : monde"), "plain space").toBe(true);
    expect(bad("Bonjour: monde"), "missing space").toBe(true);
    expect(bad("Bonjour\u00a0: monde"), "no-break space").toBe(false);
    const flat = (value: unknown, prefix: string, out: Array<[string, string]>): void => {
      if (typeof value === "string") {
        out.push([prefix, value]);
      } else if (value !== null && typeof value === "object") {
        for (const [key, child] of Object.entries(value as Record<string, unknown>)) {
          if (prefix === "" && (key === "//" || key === "locale")) continue;
          flat(child, prefix === "" ? key : `${prefix}.${key}`, out);
        }
      }
    };
    const dictionaries: Array<[string, unknown]> = [
      ["fr.json", JSON.parse(readFileSync(join(HERE, "fr.json"), "utf8")) as Dictionary],
      ["fr.yaml", JSON.parse(readFileSync(join(HERE, "..", "..", "..", "..", "crates", "cards", "languages", "fr.json"), "utf8"))],
    ];
    for (const [name, dictionary] of dictionaries) {
      const entries: Array<[string, string]> = [];
      flat(dictionary, "", entries);
      const wrong = entries.flatMap(([key, text]) => (bad(text) ? [key] : []));
      expect(wrong, name).toEqual([]);
    }
  });

  it("#9672 French counts 0 with the singular, as it counts 1", () => {
    const french = JSON.parse(readFileSync(join(HERE, "fr.json"), "utf8")) as Dictionary;
    // Every helper that counts one thing by its number alone, and the ones that name something beside it.
    const { minuteSecondText: _clock, friendsOnlineWord: _none, ...others } = countWords;
    const counted: Array<[string, (count: number) => string]> = [
      ...Object.entries(others).flatMap(([name, word]): Array<[string, (count: number) => string]> =>
        word.length === 1 ? [[name, word as (count: number) => string]] : [],
      ),
      ["cardsWord", (n) => countWords.cardsWord(n)],
      ["cardsWord, dotted", (n) => countWords.cardsWord(n, { dot: true })],
      ["pileCountWord", (n) => countWords.pileCountWord("Deck", n)],
      ["pileLabelWord", (n) => countWords.pileLabelWord("Deck", n, undefined)],
      ["pileLabelWord, ordered", (n) => countWords.pileLabelWord("Deck", n, "Alpha")],
      ["turnEndsWord, yours", (n) => countWords.turnEndsWord("you", n)],
      ["turnEndsWord, theirs", (n) => countWords.turnEndsWord("opponent", n)],
      ["reconnectGraceWord, yours", (n) => countWords.reconnectGraceWord("you", n)],
      ["reconnectGraceWord, theirs", (n) => countWords.reconnectGraceWord("opponent", n)],
      ["plagueCounterWord", (n) => countWords.plagueCounterWord(n, null)],
      ["plagueCounterWord, placed", (n) => countWords.plagueCounterWord(n, "Alpha")],
      ["changedCardsWord", (n) => countWords.changedCardsWord(n, "Alpha")],
      ["daysAndTimeWord", (n) => countWords.daysAndTimeWord(n, "23:59:59")],
    ];
    expect(counted.length).toBeGreaterThan(40);
    const wrong = (dictionary: Dictionary): string[] =>
      inLanguage("fr", dictionary, () => counted.flatMap(([name, word]) => (word(0) === word(1).replace("1", "0") ? [] : [name])));
    expect(wrong({ ...french, "{count} cards": "{count} cartes" }), "one form alone is caught").toEqual(["cardsWord"]);
    expect(wrong(french)).toEqual([]);
    inLanguage("fr", french, () => {
      expect([0, 1, 2].map((n) => countWords.cardsWord(n))).toEqual(["0 carte", "1 carte", "2 cartes"]);
      expect([0, 1, 2].map((n) => countWords.recordGamesWord(n))).toEqual(["0 partie", "1 partie", "2 parties"]);
      expect([0, 1, 2].map((n) => countWords.handCardsWord(n))).toEqual(["0 carte en main", "1 carte en main", "2 cartes en main"]);
      // English writes these one way at every number.
      expect([0, 1, 2].map((n) => t("{n} Credits", { n: formatNumber(n) }))).toEqual(["0 Crédit", "1 Crédit", "2 Crédits"]);
      expect([1, 2].map((damage) => t("You take {damage} damage.", { damage }))).toEqual(["Tu subis 1 dégât.", "Tu subis 2 dégâts."]);
    });
  });

  it("#9672 French reads one sentence the same in both files, and its log lines agree at 0 and 1", () => {
    const french = JSON.parse(readFileSync(join(HERE, "fr.json"), "utf8")) as Dictionary;
    const { sentences } = JSON.parse(
      readFileSync(join(HERE, "..", "..", "..", "..", "crates", "cards", "languages", "fr.json"), "utf8"),
    ) as { sentences: Record<string, string> };
    // The shared file holds one form, so a counted sentence's plural is the one both hold.
    const differ = (interfaceWords: Dictionary): string[] =>
      Object.entries(sentences).flatMap(([key, text]) => {
        const entry = interfaceWords[key];
        return entry === undefined || (typeof entry === "string" ? entry : entry.other) === text ? [] : [key];
      });
    const coins = "{who} flipped {count} coins: {heads} heads, {tails} tails";
    expect(differ({ ...french, [coins]: "{who} : {heads} faces, {tails} piles" }), "one that differs is caught").toEqual([coins]);
    expect(differ(french)).toEqual([]);

    // The numbers whose sentence has no singular key of its own in English, and that can be 0 or 1.
    const lone =
      /\{(?:amount|absorbed|heads|tails|credits|ping|shot|insect|tapDamage)\} (?:PV|dégâts|faces|piles|absorbés|Crédits|Pièces)(?![\p{L}])/u;
    const lines = (all: Record<string, string>): string[] =>
      Object.entries(all).flatMap(([key, text]) =>
        lone.test(text) || (/^(?:Dormant )?Starship: .*\{n\}|^Warhero /u.test(key) && /\{(?:n|value)\} \p{L}/u.test(text)) ? [key] : [],
      );
    const took = "{target} took {amount} damage";
    const launched = "Starship: launched with {n} Starship Pieces fused into it";
    expect(Object.keys(sentences)).toEqual(expect.arrayContaining([took, launched]));
    expect(lines({ [took]: "{target} a subi {amount} dégâts" }), "a plural after the number is caught").toEqual([took]);
    expect(lines({ [launched]: "Astronef lancé avec {n} Pièces d'astronef" })).toEqual([launched]);
    expect(lines(sentences)).toEqual([]);
  });

  it("#9672 French agrees with nothing it cannot know: a filled-in type, a card's name, one opponent", () => {
    const cards = JSON.parse(
      readFileSync(join(HERE, "..", "..", "..", "..", "crates", "cards", "languages", "fr.json"), "utf8"),
    ) as { cards: Record<string, FrenchCard>; sentences: Record<string, string> };
    const names = Object.values(cards.cards).map(({ name }) => name);
    const bad = (key: string, text: string): boolean =>
      // An article or a possessive against a type or a tag, whose gender and number vary.
      /(?:^|[\s(])(?:le|la|les|un|une|des|du|de|ce|cette|ton|ta|tes|prochaine?) \{(?:type|tag|tribe)\}/iu.test(text) ||
      /(?:^|\s)(?:ton|ta|prochaine?) \{what\}/iu.test(text) ||
      // `radiantName` is one fixed form, and the Radiant face is linked by it.
      names.some((name) => text.includes(`${name} Radieuse`)) ||
      // English "they" for one player.
      (/^(?:they|their|they're)\b/iu.test(key) && /^(?:ils|leurs?|eux)\b/iu.test(text) && !/^They make/u.test(key));
    expect(bad("Next {type} costs {amount} less", "Le prochain {type} coûte {amount} de moins")).toBe(true);
    expect(bad("Your {what} cost ({n})", "Ton {what} coûte ({n})")).toBe(true);
    expect(bad("Add a Radiant Dagger to your hand.", "Ajoute une Dague Radieuse à ta main.")).toBe(true);
    expect(bad("Their hand", "Leur main")).toBe(true);
    expect(bad("Their hand", "Main adverse")).toBe(false);
    const interfaceWords = JSON.parse(readFileSync(join(HERE, "fr.json"), "utf8")) as Dictionary;
    const wrong = [...Object.entries(interfaceWords), ...Object.entries(cards.sentences)].flatMap(([key, entry]) =>
      (typeof entry === "string" ? [entry] : Object.values(entry)).some((text) => bad(key, text)) ? [key] : [],
    );
    expect(wrong).toEqual([]);
    expect(faceTexts(cards.cards).flatMap(([at, text]) => (bad(at, text) ? [`${at}: ${text}`] : []))).toEqual([]);
  });

  it("#10604 German says each glossary term one way in both its files", () => {
    const interfaceWords = JSON.parse(readFileSync(join(HERE, "de.json"), "utf8")) as Dictionary;
    const { terms } = JSON.parse(readFileSync(join(HERE, "../../../../crates/cards/languages/de.json"), "utf8")) as {
      terms: Record<string, Record<string, string>>;
    };
    // A screen's key can carry another sense: "Animated" is moving card art, "Vanilla" the state, "Exile" the zone,
    // "Unlock" what you earn and "Buy" the button.
    const homonyms = new Set(["Animated", "Vanilla", "Exile", "Unlock", "Buy"]);
    const differ = (words: Dictionary): string[] =>
      ["types", "tags", "rarities", "keywords", "glossary"].flatMap((group) =>
        Object.entries(terms[group] ?? {}).flatMap(([english, german]) => {
          const said = words[english];
          return said === undefined || homonyms.has(english) || said === german ? [] : [`${group} ${english}`];
        }),
      );
    expect(differ({ ...interfaceWords, Taunt: "Provokation" }), "a second word is caught").toContain("keywords Taunt");
    expect(differ(interfaceWords)).toEqual([]);
  });

  it("#10604 German says a term the same way inside a sentence", () => {
    const { terms } = JSON.parse(readFileSync(join(HERE, "../../../../crates/cards/languages/de.json"), "utf8")) as {
      terms: Record<string, Record<string, string>>;
    };
    // The rest of a term's forms, where its first word's stem is not in the line: a verb that changes its vowel or
    // splits, or the word's other sense ("Rush battle", "Plague Counter", what you "Unlock").
    const forms: Record<string, string> = {
      Bounce: "schick",
      Counter: "marke",
      Dormant: "ruht",
      Freeze: "frier",
      Lock: "festleg",
      Nerf: "schwäch",
      Rush: "sprint",
      Steal: "stiehl",
      Transform: "verwandle",
      Tribute: "opfer",
      Unlock: "freischalt|schalte",
      Vanilla: "verstummt",
      "Cast on draw": "beim ziehen gewirkt",
    };
    // Words of the rules and the shop that are no glossary entry.
    const others: Array<[english: string, german: string]> = [
      ["summoning sick(?:ness)?", "beschwörungsschwäche"],
      ["controller(?:'s)?", "kontrollierenden person"],
      ["created(?= cards?)|created(?= by)|created(?=:)|created(?= \\{n\\})|not created", "erzeugt"],
      ["(?:a|pick a|only a) chase|^chase$", "jagdstück"],
      ["refresh(?:es)?(?! (?:[+−]|gives? 0))", "erneuer"],
      ["reload", "neu"],
      ["(?:a|fewer|same) strikes?|(?<=(?:\\}|and|,) )strikes?|^strikes:.*", "fehlversuch"],
      ["voided", "annulliert"],
      ["claim(?:ed)?(?! to)", "abhol|abgeholt|abzuholen|hole .* ab"],
      ["game figures", "partiezahlen"],
      ["(?:its|default|the) looks?|^looks for.*", "look"],
      ["exile(?= pile)|(?:your|enemy|either|from) exile", "verbannung(?!szone)"],
      ["escaped? the universe", "aus dem universum"],
      ["takes? (?:no |\\{damage\\} )?damage", "erleid"],
      ["queued moves", "vorgemerkte"],
      ["moves? (?:wasn't|may not|can't|couldn't)|a move|per move|next move", "spielz"],
      ["Wagtoggle(?:'s)?", "wackelschalter"],
      ["how to play(?! jackioh\\.)", "so (?:wird|spielt)"],
      ["^defend$|(?:beats|loses to|guess) defend", "verteidigung"],
      ["new deal|today's deal", "blatt"],
      ["featured", "vorgestellt"],
      ["CN Golem", "china-golem"],
      ["leftmost", "ganz links|ganz linke"],
      ["rightmost", "ganz rechts"],
      ["trades? left", "-mal handeln|kein handel"],
      ["trio name|free trio (?:slot|slots)", "trio-(?:name|pl[aä]tz)"],
      ["^show .*", "anzeigen"],
      ["(?:keeps|is) your score", "punktzahl"],
      ["removal", "vernichtung"],
      ["preset decks?", "vorgefertigt"],
      // The label reads like a card's own "Zu Kampfbeginn:".
      ["start of combat", "zu kampfbeginn"],
      // "Vollbild" is the art, so the button that fills the screen is "Vollbildmodus".
      ["full[- ]art", "vollbild(?!-artwork)"],
      ["full screen", "vollbildmodus"],
      ["majors?", "hauptpatch"],
    ];
    // Names and art, where the English word is not the term.
    const names =
      /^(?:Animated(?: foil)?|Armor Up|The Long Fuse|Under Lock)$|Buff Billy|Mr\. Vanilla|GIGA Felinor, or/u;
    const rules = [
      ...Object.entries({ ...terms.keywords, ...terms.glossary }).map(([english, german]): [RegExp, RegExp] => {
        const first = (german.split(/[ ,]/u)[0] ?? "").toLowerCase();
        const stem = first.slice(0, Math.max(4, first.length - 2));
        const form = forms[english];
        return [
          new RegExp(String.raw`(?<!\p{L})${english}(?!\p{L})`, "u"),
          new RegExp(form === undefined ? stem : `${stem}|${form}`, "u"),
        ];
      }),
      ...others.map(([english, german]): [RegExp, RegExp] => [
        new RegExp(String.raw`(?<!\p{L})(?:${english})(?!\p{L})`, "iu"),
        new RegExp(german, "u"),
      ]),
    ];
    const differ = (lines: Array<[string, string]>): string[] =>
      lines.flatMap(([key, text]) =>
        !names.test(key) && rules.some(([english, german]) => english.test(key) && !german.test(text.toLowerCase()))
          ? [`${key}: ${text}`]
          : [],
      );
    const bad: Array<[string, string]> = [
      ["It waits on summoning sickness", "Es wartet die Einsatzverzögerung ab"],
      ["Return to controller's hand", "Kehrt auf die Hand des Kontrolleurs zurück"],
      ["Created by {name}", "Erschaffen durch {name}"],
      ["the bar buys only a chase", "die Leiste kauft nur eine Jagdbeute"],
      ["A refresh costs {refresh}", "Neu laden kostet {refresh}"],
      ["Give it Taunt.", "Gib ihr Provokation."],
      ["{strikes} strikes and it ends", "Bei {strikes} Fehlern ist Schluss"],
      ["a Glitch voided it", "ein Glitch hat sie ungültig gemacht"],
      ["it was claimed already", "sie wurde schon eingefordert"],
      ["The game figures didn't load.", "Die Spielzahlen konnten nicht geladen werden."],
      ["Default looks on the board", "Standardaussehen auf dem Spielfeld"],
      ["Enemy exile", "Feindliche Verbannungszone"],
      ["You take {damage} damage.", "Du nimmst {damage} Schaden."],
      ["{min} to {max} days a move", "{min} bis {max} Tage pro Zug"],
      ["Wagtoggle's roar", "Wagtoggles Gebrüll"],
      ["How to play", "Spielweise"],
      ["Guess Defend", "Auf Verteidigen tippen"],
      ["New deal in {time}.", "Neue Runde in {time}."],
      ["that cosmetic is no longer featured", "diese Kosmetik ist nicht mehr im Angebot"],
      ["Summon a CN Golem", "Rufe einen CN-Golem herbei"],
      ["the Unit in your leftmost lane", "die Einheit auf deiner linken Bahn"],
      ["the rightmost card", "die rechte Karte"],
      ["{left} Trades left", "Noch {left} Handel"],
      ["Trio name", "Trioname"],
      ["Show older games", "Ältere Partien zeigen"],
      ["Puzzle Rush keeps your score", "Der Rätsel-Sprint speichert deinen Punktestand"],
      ["Removal", "Removal"],
      ["Preset decks", "Fertige Decks"],
      ["Start of combat", "Kampfbeginn"],
      ["Full art, animated", "Vollbild-Artwork, animiert"],
      ["Full screen", "Vollbild"],
      ["over this major's patches", "über die Patches dieser Hauptversion"],
    ];
    expect(differ(bad), "a second word is caught").toHaveLength(bad.length);
    expect(differ(germanLines())).toEqual([]);
  });

  it("#10604 German gives a count no plural verb where the line has one form", () => {
    // "1 warten auf dich": a line whose English has no singular of its own shows for 1 too.
    const plural =
      /\{(?:count|won|met)\}(?: von \{\w+\})? (?:\p{Lu}\p{L}+ )?(?:warten|haben|sind|werden|wurden|brauchen|bleiben|fehlen|kommen)(?!\p{L})/u;
    const wrong = (words: Dictionary): string[] =>
      Object.entries(words).flatMap(([key, text]) => (typeof text === "string" && plural.test(text) ? [key] : []));
    const bad = ["Freunde, {count} warten auf dich", "{won} von {total} haben eine Partie gewonnen"];
    expect(wrong(Object.fromEntries(bad.map((text) => [text, text]))), "each is caught").toEqual(bad);
    expect(wrong(JSON.parse(readFileSync(join(HERE, "de.json"), "utf8")) as Dictionary)).toEqual([]);
  });

  it("#10604 German prints a count in a sentence, never in the brackets of a Cost", () => {
    // "herbei (2)" reads as a mana Cost: a count whose English has two forms keeps them.
    const wrong = (lines: Array<[string, string]>): string[] =>
      lines.flatMap(([key, text]) =>
        [...key.matchAll(/\{(\w+)\|/gu)].some(([, name]) => text.includes(`({${name ?? ""}})`)) ? [key] : [],
      );
    const pieces = "Summon {pieces|random Starship Piece|random Starship Pieces}.";
    expect(wrong([[pieces, "Rufe zufällige Sternenschiffteile herbei ({pieces})."]]), "it is caught").toEqual([pieces]);
    expect(wrong(germanLines())).toEqual([]);
  });

  it("#10604 German says which cards a price rule reaches once, and reads right for each of them", () => {
    // crates/engine/src/cost_rules.rs `cost_rule_text`: `{what}` is "cards" or the kinds it covers.
    const words = JSON.parse(readFileSync(join(HERE, "de.json"), "utf8")) as Dictionary;
    const label = (english: string): string => inLanguage("de", words, () => t(english));
    expect(label("Your cards cost (1) more (next turn)")).toBe("Bei dir kosten Karten jeweils (1) mehr (nächster Zug)");
    expect(label("Your Traps or Field Spells cost (2) less")).toBe("Bei dir kosten Fallen oder Feldzauber jeweils (2) weniger");
    expect(label("Your Created cards cost (0)")).toBe("Bei dir kosten Erzeugte Karten jeweils (0)");
    expect(label("Your cards that started in your opponent's deck cost (1) less")).toBe(
      "Bei dir kosten Karten aus dem ursprünglichen Deck deines Gegners jeweils (1) weniger",
    );
  });

  it("#10604 German reads one sentence the same in both files", () => {
    const interfaceWords = JSON.parse(readFileSync(join(HERE, "de.json"), "utf8")) as Dictionary;
    const { sentences } = JSON.parse(readFileSync(join(HERE, "../../../../crates/cards/languages/de.json"), "utf8")) as {
      sentences: Record<string, string>;
    };
    const differ = (words: Dictionary): string[] =>
      Object.entries(sentences).flatMap(([key, text]) => {
        const entry = words[key];
        return entry === undefined || (typeof entry === "string" ? entry : entry.other) === text ? [] : [key];
      });
    expect(differ({ ...interfaceWords, Loss: "Verlust" }), "one that differs is caught").toEqual(["Loss"]);
    expect(differ(interfaceWords)).toEqual([]);
  });

  it("#10604 German writes Radiant, and an adjective keyword or tag, with a capital", () => {
    // Each is the game's name for a thing, so it keeps its capital where German grammar would drop it. A rarity does
    // not: "eine legendäre Karte" is the plain adjective.
    const { terms } = JSON.parse(readFileSync(join(HERE, "../../../../crates/cards/languages/de.json"), "utf8")) as {
      terms: Record<string, Record<string, string>>;
    };
    const names = ["Radiant", "Immutable", "Flying", "GIGA", "Brittle", "Animated", "Temporary", "Cloaked", "Evasive"];
    names.push("Wide", "Flexible", "Heroic", "Acclaimed", "Prime");
    const words = { ...terms.keywords, ...terms.tags, ...terms.glossary };
    const small = (lines: Array<[string, string]>): string[] =>
      lines.flatMap(([key, text]) =>
        names.flatMap((english) => {
          const german = words[english] ?? "";
          const named = new RegExp(String.raw`(?<!\p{L})${english}(?!\p{L})`, english === "Radiant" ? "iu" : "u");
          const lower = new RegExp(String.raw`(?<!\p{L})${german.charAt(0).toLowerCase()}${german.slice(1)}`, "u");
          return german !== "" && named.test(key) && lower.test(text) ? [`${english}: ${text}`] : [];
        }),
      );
    expect(small([["Discover a Radiant Unit.", "Entdecke eine strahlende Einheit."]])).toHaveLength(1);
    expect(names.filter((english) => words[english] === undefined)).toEqual([]);
    expect(small(germanLines())).toEqual([]);
    const rarity = /(?<=\p{L},? |\/)(?:Gewöhnlich|Selten|Episch|Legendär|Mythisch)(?:e|en|em|er|es)(?!\p{L})/u;
    expect(rarity.test("nur eine Legendäre Kosmetik"), "a rarity with a capital is caught").toBe(true);
    expect(germanLines().filter(([, text]) => rarity.test(text))).toEqual([]);
  });

  /** Every German sentence of both files, with its English key. */
  function germanLines(): Array<[key: string, text: string]> {
    const interfaceWords = JSON.parse(readFileSync(join(HERE, "de.json"), "utf8")) as Dictionary;
    const { sentences } = JSON.parse(readFileSync(join(HERE, "../../../../crates/cards/languages/de.json"), "utf8")) as {
      sentences: Record<string, string>;
    };
    return [...Object.entries(interfaceWords), ...Object.entries(sentences)].flatMap(([key, entry]) =>
      (typeof entry === "string" ? [entry] : Object.values(entry)).map((text): [string, string] => [key, text]),
    );
  }

  it("#10604 German puts no article, possessive or ending against a filled-in word", () => {
    // The word's gender is unknown: nothing may agree with it.
    const determiner =
      "(?:der|die|das|den|dem|des|(?:ein|kein|mein|dein|sein|ihr)(?:e|en|em|er|es)?|(?:dies|jed|nächst|neu|strahlend|zufällig)(?:e|en|em|er|es)|zur|zum|vom|beim|im|am|ins)";
    const filled = String.raw`\{(?:name|card|type|tag|tribe|what)\}`;
    const agrees = new RegExp(
      String.raw`(?<!\p{L})${determiner} ${filled}|${filled}(?:s|n|e|en|er|es)(?!\p{L})|${filled}-\p{L}`,
      "iu",
    );
    for (const bad of ["Wähle den {name}", "Dein {card} ist weg", "{name}s Zug", "{type}-Karte", "Strahlende {name}"]) {
      expect(agrees.test(bad), bad).toBe(true);
    }
    expect(agrees.test("Wähle die Karte {name}"), "a noun between").toBe(false);
    expect(germanLines().filter(([, text]) => agrees.test(text))).toEqual([]);
  });

  it("#10604 German names a card, a zone and a ghost so that the sentence around them holds", () => {
    const wrong = (lines: Array<[string, string]>): string[] =>
      lines.flatMap(([key, text]) => {
        // foeName() fills these in after "gegen": a masculine article or possessive would change its ending.
        const ghost = ["your ghost", "The enemy"].includes(key) && /^(?:der|ein|kein|mein|dein|sein|ihr)(?!\p{L})/iu.test(text);
        // A zone reads "Bahn 2" or "Hinterreihe, Bahn 2": no preposition reads before both.
        const zone = /(?<!\p{L})(?:auf|in|an|nach|zu|von|aus) \{zone\}/iu.test(text);
        // A lone "diese" names the last noun, not the card the text is on.
        const lone = /(?<!\p{L})diese (?:erneut )?herbei/iu.test(text);
        // "du" is the reader, and it is the card that stands beside the Unit.
        const stand = /(?<!\p{L})stelle dich(?!\p{L})/iu.test(text);
        // An abandon is counted apart from a concession (R9413000).
        const abandon = key === "Games abandoned" && /aufg(?:a|e|ege)b/iu.test(text);
        return ghost || zone || lone || stand || abandon ? [text] : [];
      });
    const bad: Array<[string, string]> = [
      ["your ghost", "dein Geist"],
      ["The enemy", "Der Gegner"],
      ["{card} came back in {whose} {zone}", "{card}: zurück auf {zone} {whose}"],
      ["resummon this.", "rufe diese erneut herbei."],
      ["Stand to the Unit's left", "Stelle dich links neben die Einheit"],
      ["Games abandoned", "Aufgegebene Partien"],
    ];
    expect(wrong(bad), "each is caught").toEqual(bad.map(([, text]) => text));
    expect(wrong(germanLines())).toEqual([]);
  });

  it("#10604 German keeps a card game's words apart from their other senses", () => {
    const wrong = (lines: Array<[string, string]>): string[] =>
      lines.flatMap(([key, text]) => {
        // "Auffrischen" is the keyword Replenish; the next turn's mana refill is not that keyword.
        const refill = /auffrisch/iu.test(text) && !/replenish/i.test(key);
        // A bare "Karte" is a playing card: a map is a "Dungeonkarte", a "Sternenkarte" and so on.
        const map = /\bmaps?\b/i.test(key) && /(?<!\p{L})Karte(?!\p{L})/u.test(text.replace(/„[^„“]*“/gu, ""));
        // A card name that reads as part of its sentence ("a card to the fleet", "summon the state of the match") is
        // quoted inside one. A label that is only names is not a sentence.
        const named =
          !["Map to the Ancient Fleet", "Chosen by the Sun", "State of the Game", "State of the Game and The Rock"].includes(key) &&
          /(?<!„)(?:Karte zur uralten Flotte|Von der Sonne erwählt|Lage der Partie|Bereit… ich bin)/u.test(text);
        // A card's stats are its Attack and Health, not statistics.
        const stats = key === "Stats" && /statisti/iu.test(text);
        return refill || map || named || stats ? [text] : [];
      });
    const bad: Array<[string, string]> = [
      ["Your next refresh gives 0 mana", "Dein nächstes Auffrischen gibt 0 Mana"],
      ["A run is a map of fights against the AI.", "Ein Lauf ist eine Karte voller Kämpfe gegen die KI."],
      ["add a Map to the Ancient Fleet to your hand", "Füge deiner Hand eine Karte zur uralten Flotte hinzu"],
      ["Stats", "Statistiken"],
      ["Summon State of the Game.", "Rufe Lage der Partie herbei."],
      ["Summon a Ready… I'm.", "Rufe die Karte Bereit… ich bin herbei."],
    ];
    expect(wrong(bad), "each is caught").toEqual(bad.map(([, text]) => text));
    expect(wrong(germanLines())).toEqual([]);
  });

  it("#10604 German says du, never Ihr or Sie, to the reader", () => {
    // "sie" and "ihr" as she, it and they are fine: the formal "Sie" inside a sentence and the plural "ihr" are not.
    const formal =
      /(?<![.!?:…„"(] )(?<!^)(?<!\n)(?<!\p{L})(?:Sie|Ihnen)(?!\p{L})|(?<!\p{L})(?:[Ii]hr (?:habt|seid|spielt|beginnt|bekommt|teilt|kauft|könnt|müsst|wollt|werdet)|[Ee]uch|[Ee]uer|[Ee]ure[nmrs]?|[Tt]retet|[Nn]ehmt|[Ss]eht|[Ll]est)(?!\p{L})|(?<=^|[.!?:] |\n)Klärt(?!\p{L})/u;
    for (const bad of ["Bitte melden Sie sich an", "Ihr seid befreundet", "Wähle euer Deck", "Lade sie ein und tretet gemeinsam an.", "Klärt das."]) expect(formal.test(bad), bad).toBe(true);
    expect(formal.test("Sie bleibt. Ihr Text ist weg."), "she or it").toBe(false);
    expect(germanLines().filter(([, text]) => formal.test(text))).toEqual([]);
  });

  it("#10604 German nouns keep their capital inside a sentence", () => {
    expect(inLanguage("de", {}, () => openingSmall("Reihenfolge verdeckt"))).toBe("Reihenfolge verdeckt");
    expect(inLanguage("es", {}, () => openingSmall("Orden oculto"))).toBe("orden oculto");
  });

  it("#9673 French card faces elide before a vowel, address one reader and keep their lines", () => {
    const { cards } = JSON.parse(
      readFileSync(join(HERE, "..", "..", "..", "..", "crates", "cards", "languages", "fr.json"), "utf8"),
    ) as { cards: Record<string, FrenchCard> };
    // "Révèle-le à": a pronoun after its verb does not elide, and nor does anything before "onze", "oui" or a y that
    // sounds as a consonant ("de Yates").
    const unelided = (text: string): boolean =>
      /(?<![-\p{L}'])(?:le|la|de|que|ne|se|te|me|je|jusque|lorsque|puisque) (?!onz|oui\b)(?:[aeiouâàéèêëîïôöûùüœ]|y(?![aeiou]))/iu.test(text);
    expect(unelided("Pioche une carte de Avatar.")).toBe(true);
    expect(unelided("Quand la Unité meurt")).toBe(true);
    expect(unelided("Disciple de Ysolde")).toBe(true);
    expect(unelided("Disciple de Yates.")).toBe(false);
    expect(unelided("Détruis-la et révèle-le à ton adversaire. Pioche une carte d'Avatar.")).toBe(false);
    const formal = (text: string): boolean => /(?<!\p{L})(?:vous|votre|vos)(?!\p{L})/iu.test(text);
    expect(formal("Piochez dans votre deck")).toBe(true);
    const faces = faceTexts(cards);
    expect(faces.length).toBeGreaterThan(3000);
    expect(faces.flatMap(([at, text]) => (unelided(text) || formal(text) ? [`${at}: ${text}`] : []))).toEqual([]);
    const lines = (text: string): number => text.split("\n").length;
    const english = Object.fromEntries(
      Object.values(CATALOG).flatMap((def) => [
        [`${def.id} base`, def.base.text],
        [`${def.id} radiant`, def.radiant.text],
      ]),
    );
    expect(faces.flatMap(([at, text]) => (lines(text) === lines(english[at] ?? "") ? [] : [at]))).toEqual([]);
  });

  it("#10606 Italian counts 0 with the plural, as it counts 2", () => {
    const italian = JSON.parse(readFileSync(join(HERE, "it.json"), "utf8")) as Dictionary;
    inLanguage("it", italian, () => {
      expect([0, 1, 2].map((n) => t("· {count} cards", { count: n }))).toEqual(["· 0 carte", "· 1 carta", "· 2 carte"]);
      expect([0, 1, 2].map((n) => t("{count} marked", { count: n }))).toEqual(["0 segnate", "1 segnata", "2 segnate"]);
      expect([0, 1, 2].map((n) => t("{count} use left this turn", { count: n }))).toEqual([
        "0 utilizzi rimasti in questo turno",
        "1 utilizzo rimasto in questo turno",
        "2 utilizzi rimasti in questo turno",
      ]);
    });
  });

  it("#10606 Italian agrees with nothing it cannot know: a filled-in type, a card's name, one opponent", () => {
    // A name keeps any article of its own uncontracted, and a filled-in word's gender is unknown:
    // no article, elision or joined preposition stands against a placeholder it fills.
    const bad = (key: string, text: string): boolean =>
      // An article, a possessive or a demonstrative against a type or a tag, whose gender and number vary.
      /(?:^|[\s(])(?:il|lo|la|i|gli|le|un|uno|una|del|dello|della|dei|degli|delle|al|allo|alla|ai|agli|alle|dal|dallo|dalla|dai|dagli|dalle|nel|nello|nella|nei|negli|nelle|sul|sullo|sulla|sui|sugli|sulle|tuo|tua|tuoi|tue|prossimo|prossima|prossimi|prossime) \{(?:type|tag|tribe)\}/iu.test(
        text,
      ) ||
      /(?:l'|un'|dell'|all'|dall'|nell'|sull')\{(?:type|tag|tribe)\}/iu.test(text) ||
      /(?:^|\s)(?:tuo|tua|tuoi|tue|prossimo|prossima|prossimi|prossime) \{what\}/iu.test(text) ||
      // A filled-in name's gender is unknown too: no article, elision or joined
      // preposition stands against `{name}` or `{card}` (#10735: three lines wrote
      // the masculine "un" against a name of unknown gender).
      /(?:^|[\s(])(?:il|lo|la|i|gli|le|un|uno|una|del|dello|della|dei|degli|delle|al|allo|alla|ai|agli|alle|dal|dallo|dalla|dai|dagli|dalle|nel|nello|nella|nei|negli|nelle|sul|sullo|sulla|sui|sugli|sulle|tuo|tua|tuoi|tue|prossimo|prossima|prossimi|prossime) \{(?:name|card)\}/iu.test(
        text,
      ) ||
      /(?:l'|un'|dell'|all'|dall'|nell'|sull')\{(?:name|card)\}/iu.test(text) ||
      // `radiantName` is one fixed form, and the Radiant face is linked by it.
      /Radiante \{(?:name|card)\}/u.test(text) ||
      // English "they" for one player: the opponent is one person, so no "loro", whether
      // the key starts with they/their/they're/them, names their deck, hand, warband or
      // permanents mid-key, or is a disconnect line (#10735).
      ((/^(?:they|their|they're|them)\b/iu.test(key) ||
        /\btheir (?:deck|hand|warband|permanents)\b/iu.test(key) ||
        /\bone of their\b/iu.test(key) ||
        /^disconnected: /iu.test(key)) &&
        /(?:^|[\s('"])loro(?:$|[\s.,;:!?')])/iu.test(text) &&
        !/^They make/u.test(key));
    expect(bad("Next {type} costs {amount} less", "Il prossimo {type} costa {amount} in meno")).toBe(true);
    expect(bad("Next {type} costs {amount} less", "Il prossimo ({type}) costa {amount} in meno")).toBe(false);
    expect(bad("Your {what} cost ({n})", "Il tuo {what} costa ({n})")).toBe(true);
    expect(bad("Your {what} cost ({n})", "I tuoi {what} costano ({n})")).toBe(true);
    expect(bad("Your {what} cost ({n})", "Le tue carte ({what}) costano ({n})")).toBe(false);
    expect(bad("Their hand", "La loro mano")).toBe(true);
    expect(bad("Their hand", "Mano avversaria")).toBe(false);
    expect(bad("Death: Get a {name}.", "Rantolo: ottieni un {name}.")).toBe(true);
    expect(bad("Death: Get a {name}.", "Rantolo: ottieni {name}.")).toBe(false);
    expect(bad("Them", "Loro")).toBe(true);
    expect(bad("Them", "Avversario")).toBe(false);
    expect(bad("Disconnected: the AI is playing for them", "Disconnesso: l'IA sta giocando per loro")).toBe(true);
    expect(bad("You fight a copy of their warband next", "Affronti dopo una copia della loro banda")).toBe(true);
    expect(bad("Steal one of their permanents", "Ruba uno dei loro permanenti")).toBe(true);
    const interfaceWords = JSON.parse(readFileSync(join(HERE, "it.json"), "utf8")) as Dictionary;
    const { sentences } = JSON.parse(
      readFileSync(join(HERE, "..", "..", "..", "..", "crates", "cards", "languages", "it.json"), "utf8"),
    ) as { sentences: Record<string, string> };
    const wrong = [...Object.entries(interfaceWords), ...Object.entries(sentences)].flatMap(([key, entry]) =>
      (typeof entry === "string" ? [entry] : Object.values(entry)).some((text) => bad(key, text)) ? [key] : [],
    );
    expect(wrong).toEqual([]);
  });

  it("#10735 Italian names a faction, a coin and a keyword the same everywhere", () => {
    const interfaceWords = JSON.parse(readFileSync(join(HERE, "it.json"), "utf8")) as Dictionary;
    const texts = Object.values(interfaceWords).flatMap((entry) => (typeof entry === "string" ? [entry] : Object.values(entry)));
    // The standalone entries say "Fazione: …", so no line keeps the English label.
    const faction = (text: string): boolean => text.includes("Faction:");
    expect(faction("Aggiungi Faction: Golden Accord alla tua mano")).toBe(true);
    expect(faction("Aggiungi Fazione: Accordo Dorato alla tua mano")).toBe(false);
    expect(texts.filter(faction)).toEqual([]);
    // "La Moneta" carries its article, so no article stands before it.
    const coined = (text: string): boolean => /\b(?:un|una|uno|il|lo|la|i|gli|le)\s+La Moneta/.test(text);
    expect(coined("Mischia una La Moneta nel tuo mazzo")).toBe(true);
    expect(coined("Mischia La Moneta nel tuo mazzo")).toBe(false);
    expect(texts.filter(coined)).toEqual([]);
    // Cry and Death read with the glossary's full word, in a label and in prose (#10735's
    // review found "Grido:"/"Rantolo:" prefixes beside "Grido di Battaglia" elsewhere).
    const cried = (text: string): boolean => /Grido(?! di Battaglia)/.test(text);
    const died = (text: string): boolean => /Rantolo(?! di Morte)/.test(text);
    expect(cried("Grido: per il resto della partita")).toBe(true);
    expect(cried("Grido di Battaglia: per il resto della partita")).toBe(false);
    expect(died("Rantolo: ruba l'Unità")).toBe(true);
    expect(died("Rantolo di Morte: ruba l'Unità")).toBe(false);
    expect(texts.filter((text) => cried(text) || died(text))).toEqual([]);
    // A tavern spell is "magia della taverna"; "Magia Taverna" capped is the card.
    const tavern = (text: string): boolean => /magia taverna|magie taverna/.test(text);
    expect(tavern("una magia taverna")).toBe(true);
    expect(tavern("una magia della taverna")).toBe(false);
    expect(tavern("una Magia Taverna")).toBe(false);
    expect(texts.filter(tavern)).toEqual([]);
  });

  it("#10735 Italian keeps round as its loanword and never strands a possessive", () => {
    const interfaceWords = JSON.parse(readFileSync(join(HERE, "it.json"), "utf8")) as Dictionary;
    // "round" is the file's word for the game round ("in questo round", "Prossimo round"),
    // while Turn is "Turno", so every key about one keeps it, titles capitalized.
    const rounded = Object.entries(interfaceWords).filter(([key]) => /\brounds?\b/i.test(key));
    expect(rounded.length).toBeGreaterThan(10);
    const translated = (entry: Entry): boolean =>
      !(typeof entry === "string" ? [entry] : Object.values(entry)).some((text) => /\brounds?\b/i.test(text));
    expect(translated("Manche {n}"), "a round under another name is caught").toBe(true);
    expect(translated("Round {n}")).toBe(false);
    expect(rounded.filter(([, entry]) => translated(entry))).toEqual([]);
    // A preposition and a possessive with no noun dangle: the Steal lines grew "zone corrispondenti".
    const stranded = (text: string): boolean => /(?:nelle|nella|nei|negli)\s+(?:tue|tuoi|tua|tuo)\s*[.?!…]["”)]?$/.test(text);
    expect(stranded("cimitero dell'avversario nelle tue.")).toBe(true);
    expect(stranded("cimitero dell'avversario nelle tue zone corrispondenti.")).toBe(false);
    const texts = Object.values(interfaceWords).flatMap((entry) => (typeof entry === "string" ? [entry] : Object.values(entry)));
    expect(texts.filter(stranded)).toEqual([]);
  });

  it("#10735 Italian reads one sentence the same in both files", () => {
    const { interfaceWords, sentences } = italianFiles();
    // The shared file holds one form, so a counted sentence's plural is the one both hold.
    const differ = (shared: Record<string, string>): string[] =>
      Object.entries(shared).flatMap(([key, text]) => {
        const entry = interfaceWords[key];
        return entry === undefined || (typeof entry === "string" ? entry : entry.other) === text ? [] : [key];
      });
    expect(Object.keys(sentences).filter((key) => key in interfaceWords).length).toBeGreaterThan(900);
    expect(differ({ ...sentences, Tradable: "Commerciabile" }), "one that differs is caught").toEqual(["Tradable"]);
    expect(differ(sentences)).toEqual([]);
  });

  it("#10735 Italian gives one English term one word, on the screens, in the log and in the glossary", () => {
    const { interfaceWords, sentences, terms } = italianFiles();
    const strays = (lines: readonly (readonly [key: string, text: string])[]): string[] =>
      lines.flatMap(([key, text]) =>
        // A placeholder or a quoted field is no word of the sentence.
        [key.replace(/\{\w+\}|"\w+"/g, "#")].some((said) => ITALIAN_TERMS.some(({ english, says, never, but }) =>
          english.test(said) && but?.test(said) !== true && ((says !== undefined && !says.test(text)) || never?.test(text) === true),
        ))
          ? [`${key} => ${text}`]
          : [],
      );
    for (const [key, wrong, right] of [
      ["Summon a Rush Token", "Evoca un Segnalino Assalto", "Evoca una Pedina Assalto"],
      ["Discover a card", "Scopri una carta", "Rinvieni una carta"],
      ["Filter by set", "Filtrare per edizione", "Filtrare per set"],
      ["All modes", "Tutti i modi", "Tutte le modalità"],
      ["You can keep {n} trios at most", "Puoi tenere al massimo {n} trii", "Puoi tenere al massimo {n} trio"],
      ["Open in lobby", "Aprire nel salone", "Aprire nella lobby"],
      ["2 random Books", "2 Libri a caso", "2 Libri casuali"],
      ["{health} Health", "{health} salute", "{health} Salute"],
      ["Your Units are GIGA", "Le tue Unità sono GIGA", "Le tue Unità sono Colossali"],
      ["Mighty", "Poderoso", "Possente"],
      ["Summon a copy of a friendly Unit.", "Evoca una copia di un'Unità alleata.", "Evoca una copia di un'Unità amica."],
      ["gaining mana", "guadagnare mana", "ottenere mana"],
      ["Launch your Starship", "Lancia la tua Astronave", "Fai decollare la tua Astronave"],
      ["number: launches", "lanci", "decolli"],
      ["a hidden card", "una carta coperta", "una carta nascosta"],
      ["Infuse none. Its Activate casts both.", "Infondi 0. La sua Attivazione lancia entrambe.", "Infondi 0. La sua Attiva lancia entrambe."],
      ["Marked: an effect is waiting on this card", "Marchiata: un effetto è in attesa", "Segnata: un effetto è in attesa"],
      ["Immune to Spells, Indestructible and Evasive", "Immune a Magie, Indistruttibile ed Elusivo", "Immune alle Magie, Indistruttibile ed Elusivo"],
      ["Pay to deal Pierce damage", "Paga per infliggere danni Perforanti", "Paga per infliggere danni con Perforazione"],
      ["Deck cosmetics", "Aspetti del mazzo", "Cosmetici del mazzo"],
      ["AI team", "Team IA", "Squadra IA"],
      ["Embiggened", "Potenziato", "Ingigantito"],
      ["No Durability left", "Durabilità esaurita", "Integrità esaurita"],
      ["Rush over: {rush}", "Assalto finito: {rush}", "Corsa finita: {rush}"],
      ["Each of your Units gains Rush.", "Ognuna delle tue Unità ottiene Corsa.", "Ognuna delle tue Unità ottiene Assalto."],
      ["Your Rush Tokens have +3/+3.", "Le tue Pedine Corsa hanno +3/+3.", "Le tue Pedine Assalto hanno +3/+3."],
      ["Practice game", "Partita di pratica", "Partita di allenamento"],
      ["Lost: you conceded", "Persa: hai concesso", "Persa: ti sei arreso"],
      ["Shuffle it into both decks.", "Mischiala in entrambi i mazzi.", "Mescolala in entrambi i mazzi."],
      ["Patch notes legend", "Legenda delle note sulla patch", "Legenda delle note della patch"],
      ["Augments", "Aumenti", "Potenziamenti"],
      ["Battlegrounds lobby", "Lobby Battlegrounds", "Lobby di Campi di Battaglia"],
      ["lost on its Death", "persa alla sua Morte", "persa al suo Rantolo di Morte"],
      ["Loading card statistics…", "Caricamento delle statistiche della carta…", "Caricamento delle statistiche delle carte…"],
      ["Doom a Unit", "Condenna un'Unità", "Condanna un'Unità"],
      ["Your Cry and Death effects trigger twice.", "I tuoi effetti si attivano due volte.", "I tuoi effetti si innescano due volte."],
      [
        "Activate: Fuse this into a Unit. This does not trigger its Cry again.",
        "Attiva: fondi questa in un'Unità. Non attiva di nuovo il suo Grido di Battaglia.",
        "Attiva: fondi questa in un'Unità. Non innesca di nuovo il suo Grido di Battaglia.",
      ],
      ["every Cry fused into it fires", "ogni Grido di Battaglia fuso si attiva", "ogni Grido di Battaglia fuso si innesca"],
      ["Have 2 of your Traps fire", "Fai attivare 2 delle tue Trappole", "Fai scattare 2 delle tue Trappole"],
      ["{strikes} strikes and it ends", "{strikes} errori e finisce", "{strikes} strike e finisce"],
      ["Play 1 more rated battle", "Gioca ancora 1 battaglia valutata", "Gioca ancora 1 battaglia classificata"],
      ["best streak: {n} wins", "serie migliore: {n} vittorie", "striscia migliore: {n} vittorie"],
      ["double-or-nothing needs a ranked match", "il raddoppio richiede una partita", "il raddoppio o niente richiede una partita"],
      ["your side", "la tua parte", "il tuo lato"],
      ["{card} left the fight", "{card} ha lasciato il combattimento", "{card} ha lasciato lo scontro"],
      ["in the deck builder", "nel creatore di mazzi", "nel costruttore di mazzi"],
      ["Highest win rate", "Percentuale vittorie più alta", "Percentuale di vittorie più alta"],
      ["Play rate", "Uso", "Frequenza di gioco"],
      ["Game drawn by agreement.", "Partita patta di comune accordo.", "Partita pareggiata di comune accordo."],
      ["Unit zones", "Zone unità", "Zone Unità"],
      ["Stayed hidden", "Rimasta coperta", "Rimasta nascosta"],
      ["Tripwire: a card played here", "Filo teso: una carta giocata qui", "Filo a scatto: una carta giocata qui"],
      ["Duos hotseat", "Duo in locale", "Duo passa e gioca"],
    ] as const) {
      expect(strays([[key, wrong]]), wrong).toHaveLength(1);
      expect(strays([[key, right]]), right).toEqual([]);
    }
    const lines = [...Object.entries(interfaceWords), ...Object.entries(sentences)].flatMap(([key, entry]) =>
      (typeof entry === "string" ? [entry] : Object.values(entry)).map((text) => [key, text] as const),
    );
    expect(strays(lines)).toEqual([]);
    // docs/i18n.md: no two terms share a word.
    const glossary = Object.entries({ ...terms.rarities, ...terms.keywords, ...terms.glossary }).map(([said, word]) => ({ said, word }));
    expect(doubles([...glossary, { said: "Cast", word: glossary[0]?.word ?? "" }], "word"), "a shared word is caught").toHaveLength(1);
    expect(doubles(glossary, "word")).toEqual([]);
  });

  it("#10735 an Italian sentence that names a control says the label on the screen", () => {
    const { interfaceWords } = italianFiles();
    const misnamed = (key: string, text: string): string[] =>
      ITALIAN_LABELS.flatMap(({ label, english }) => {
        const shown = interfaceWords[label];
        return !english.test(key) || (typeof shown === "string" && text.toLowerCase().includes(shown.toLowerCase())) ? [] : [`${label}: ${key} => ${text}`];
      });
    expect(misnamed("Off under Reduce motion.", "Disattivata con Riduci movimento.")).toHaveLength(1);
    expect(misnamed("Off under Reduce motion.", "Disattivata con Ridurre il movimento.")).toEqual([]);
    const lines = Object.entries(interfaceWords);
    for (const { label, english } of ITALIAN_LABELS) {
      expect(lines.some(([key]) => key !== label && english.test(key)), `a sentence names ${label}`).toBe(true);
    }
    expect(lines.flatMap(([key, entry]) => (typeof entry === "string" ? [entry] : Object.values(entry)).flatMap((text) => misnamed(key, text)))).toEqual([]);
  });

  it("#10735 an Italian button is in the infinitive, and a label agrees with the noun its English leaves out", () => {
    const { interfaceWords, sentences } = italianFiles();
    const infinitive = (text: unknown): boolean => typeof text === "string" && /^(?:Non )?\p{L}+[aei]rr?(?:e|si|l[oaie])(?!\p{L})/u.test(text);
    expect(infinitive("Abbandona tentativo")).toBe(false);
    expect(infinitive("Abbandonare il tentativo")).toBe(true);
    expect(infinitive("Giocarlo tu")).toBe(true);
    expect(ITALIAN_BUTTONS.filter((key) => !infinitive(interfaceWords[key]))).toEqual([]);
    for (const [key, italian] of Object.entries(ITALIAN_SENSES)) {
      expect(interfaceWords[key], key).toBe(italian);
      if (key in sentences) expect(sentences[key], key).toBe(italian);
    }
  });

  it("#10735 Italian puts the noun before a number that can be 1 in an entry with one form", () => {
    const { interfaceWords } = italianFiles();
    // A plural beside the number would read "1 bloccati" ("1 locked").
    const strands = (entry: Entry | undefined): boolean =>
      typeof entry === "string" &&
      /\{(?:count|left|held|amount)\} \p{L}+(?:[aiu]t|st|us)[ie](?!\p{L})|\{(?:count|left|held|amount)\} chius[ie](?!\p{L})/u.test(entry);
    expect(strands("{count} bloccati")).toBe(true);
    expect(strands("{pack}: {count} chiuse")).toBe(true);
    expect(strands("Prossima busta ({left} rimaste)")).toBe(true);
    expect(strands("Bloccati: {count}")).toBe(false);
    expect(Object.entries(interfaceWords).flatMap(([key, entry]) => (strands(entry) ? [key] : []))).toEqual([]);
    inLanguage("it", interfaceWords, () => {
      expect([0, 1, 2].map((n) => t("{n} Credits", { n }))).toEqual(["0 Crediti", "1 Credito", "2 Crediti"]);
    });
  });

  it("#10735 an Italian sentence that names a card says the card's Italian name", () => {
    const { interfaceWords, sentences, cards } = italianFiles();
    const names = new Map(
      Object.entries(cards).flatMap(([id, { name }]) => {
        const english = CATALOG[id]?.name;
        // One-word names are left out: most are also plain words ("Burn").
        return english === undefined || name === undefined || !english.includes(" ") ? [] : [[english, name] as const];
      }),
    );
    // The longest first: "Rush Token Farm" is that card and does not name a Rush Token.
    const escaped = [...names.keys()].sort((a, b) => b.length - a.length).map((english) => english.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
    const search = new RegExp(`(?<!\\w)(?:${escaped.join("|")})(?!\\w)`, "g");
    const unnamed = (key: string, text: string): string[] =>
      [...key.matchAll(search)].flatMap(([english]) => {
        const name = names.get(english);
        return name === undefined || text.includes(name) ? [] : [`${name}: ${key} => ${text}`];
      });
    // A card a sentence names, one or many, has its Italian name already, so its face never says another.
    const english = [...new Set(Object.values(CATALOG).map(({ name }) => name))].filter((name) => name.includes(" ") && !NOT_THE_CARD.includes(name));
    const plural = new RegExp(`(?<!\\w)(${english.sort((a, b) => b.length - a.length).map((name) => name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|")})s?(?!\\w)`, "g");
    const nameless = (key: string, known: ReadonlyMap<string, string>): string[] => [...key.matchAll(plural)].flatMap(([, name = ""]) => (known.has(name) ? [] : [`${name}: ${key}`]));
    expect(nameless("except Felinor Reanimators.", new Map())).toEqual(["Felinor Reanimator: except Felinor Reanimators."]);
    expect([...Object.keys(interfaceWords), ...Object.keys(sentences)].flatMap((key) => nameless(key, names))).toEqual([]);
    expect(unnamed("Dice of Doom full art", "Arte completa: Dice of Doom")).toHaveLength(1);
    expect(unnamed("Dice of Doom full art", "Arte completa: Dadi del Destino")).toEqual([]);
    const lines = [...Object.entries(interfaceWords), ...Object.entries(sentences)];
    expect(lines.flatMap(([key, entry]) => (typeof entry === "string" ? [entry] : Object.values(entry)).flatMap((text) => unnamed(key, text)))).toEqual([]);
  });

  it("R9596000 an ability's refusal with a count in it is never half translated", () => {
    // The refusals the engine builds with `plural()` in crates/engine/src/subsystems/activate.rs,
    // filled as Rust's `plural` does: "a card" for 1, "2 cards" for 2.
    const activate = readFileSync(
      join(HERE, "..", "..", "..", "..", "crates", "engine", "src", "subsystems", "activate.rs"),
      "utf8",
    );
    const templates = [...activate.matchAll(/"([^"]*\{\}[^"]*)",[ \t]*\n[ \t]*plural\(\w+, "(\w+)"\)/g)].map((match) => ({
      template: match[1] ?? "",
      one: match[2] ?? "",
    }));
    expect(templates.map(({ template }) => template).sort()).toEqual(
      ["that ability needs {} in your hand to discard", "that ability needs {} to Tribute", "that ability tributes {}"].sort(),
    );
    const refusals = [1, 2].flatMap((n) =>
      templates.map(({ template, one }) => template.replace("{}", n === 1 ? `a ${one}` : `${n} ${one}s`)),
    );
    expect(refusals.length).toBe(6);
    // An unfinished language may lack a sentence, so only a mixed line fails: English beside its own words.
    // Digits with the English plural only: a singular ("a card", "a Unit") never leaks mixed, since `keepsWhole`
    // leaves a two-word capture with no entry in English whole; and the broader `cards?|Units?` also flags French
    // "Unités" (`é` is no word char without `/u`) and Indonesian "2 Unit" (the bare loanword noun).
    const mixed = /\b\d+ (?:cards|Units)\b/;
    const files = readdirSync(HERE).filter((name) => name.endsWith(".json"));
    expect(files.length).toBeGreaterThan(9);
    for (const name of files) {
      const tag = name.slice(0, -".json".length) as Locale;
      const dictionary = JSON.parse(readFileSync(join(HERE, name), "utf8")) as Dictionary;
      inLanguage(tag, dictionary, () => {
        for (const refusal of refusals) {
          const shown = t(refusal);
          expect(shown === refusal || !mixed.test(shown), `${tag}: ${refusal} -> ${shown}`).toBe(true);
        }
      });
    }
    const pinned = (name: string): Dictionary => JSON.parse(readFileSync(join(HERE, name), "utf8")) as Dictionary;
    inLanguage("ko", pinned("ko.json"), () => {
      expect(t("that ability needs a card in your hand to discard")).toBe("그 능력을 쓰려면 손패에 버릴 카드 한 장이 있어야 해요");
      expect(t("that ability needs 2 cards in your hand to discard")).toBe("그 능력을 쓰려면 손패에 버릴 카드 2장이 있어야 해요");
      expect(t("that ability needs a Unit to Tribute")).toBe("그 능력을 쓰려면 릴리스할 유닛 한 기가 필요해요");
      expect(t("that ability needs 2 Units to Tribute")).toBe("그 능력을 쓰려면 릴리스할 유닛 2기가 필요해요");
      expect(t("that ability tributes a Unit")).toBe("그 능력은 유닛 한 기를 릴리스해요");
      expect(t("that ability tributes 2 Units")).toBe("그 능력은 유닛 2기를 릴리스해요");
    });
    inLanguage("zh-CN", pinned("zh-CN.json"), () => {
      expect(t("that ability needs a card in your hand to discard")).toBe("该能力需要你手牌中有一张牌可以弃掉");
      expect(t("that ability needs 2 cards in your hand to discard")).toBe("该能力需要你手牌中有2张牌可以弃掉");
      expect(t("that ability needs a Unit to Tribute")).toBe("该能力需要一个单位来献祭");
      expect(t("that ability needs 2 Units to Tribute")).toBe("该能力需要2个单位来献祭");
      expect(t("that ability tributes a Unit")).toBe("该能力献祭一个单位");
      expect(t("that ability tributes 2 Units")).toBe("该能力献祭2个单位");
    });
    // The old Korean template, which left the English noun inside `{n}`, is caught.
    const oldKo = {
      "that ability needs {n} in your hand to discard": "그 능력을 쓰려면 손패에 버릴 카드가 {n}장 있어야 해요",
    };
    inLanguage("ko", oldKo, () => {
      expect(t("that ability needs 2 cards in your hand to discard")).toMatch(mixed);
    });
  });

  it("R9596000 each check catches a bad entry", () => {
    const only = (entry: unknown, tag = "es"): string[] => faults(tag, { "{count} cards": entry } as Dictionary);
    expect(only("cartas")).toEqual(['{count} cards: "other" has other {key}s']);
    expect(only({ one: "{count} carta" })).toEqual(['{count} cards: no "other"']);
    expect(only(" ")).toEqual(['{count} cards: "other" is blank']);
    expect(only({ one: "{count}", other: "{count}" }, "ko")).toEqual(['{count} cards: ko has no plural form "one"']);
    expect(only("{count|lá|các lá}", "vi")).toEqual(["{count} cards: vi has one form, so write a plain {key}"]);
    expect(only("{count|carta|cartas}")).toEqual([]);
    const spaced = (key: string, text: string): string[] => faults("vi", { [key]: text });
    expect(spaced(" of ", "trên ")).toEqual([' of : "other" lost a space at its edge']);
    expect(spaced("Quest: ", "Nhiệm Vụ:")).toEqual(['Quest: : "other" lost a space at its edge']);
    expect(spaced("Quest: ", "任務：")).toEqual([]);
  });
});

type FrenchCard = { readonly name: string; readonly base?: string; readonly radiant?: string };

/** Each face's text, with the card and the face it is on. */
function faceTexts(cards: Readonly<Record<string, FrenchCard>>): Array<[string, string]> {
  return Object.entries(cards).flatMap(([id, { base, radiant }]) =>
    [
      [`${id} base`, base],
      [`${id} radiant`, radiant],
    ].filter((entry): entry is [string, string] => entry[1] !== undefined),
  );
}

type TrCards = {
  readonly sentences: Readonly<Record<string, string>>;
  readonly terms: Readonly<Record<string, unknown>>;
  readonly cards: Readonly<Record<string, TrCard>>;
};

type TrCard = { readonly name?: string; readonly base?: string; readonly radiant?: string; readonly previews?: Readonly<Record<string, string>> };

/** Every Turkish string the two files hold: the interface, the card sentences, the terms and the cards. */
function turkishStrings(): string[] {
  const found: string[] = [];
  const take = (value: unknown): void => {
    if (typeof value === "string") found.push(value);
    else if (Array.isArray(value)) value.forEach(take);
    else if (typeof value === "object" && value !== null) Object.values(value).forEach(take);
  };
  take(trInterface as Dictionary);
  const cards = trCards as unknown as TrCards;
  take(cards.sentences);
  take(cards.terms);
  take(cards.cards);
  return found;
}

/** Every card face the Turkish file translates, its English first: [id and face, English, Turkish]. */
function turkishFaces(): [where: string, english: string, turkish: string][] {
  return Object.entries((trCards as unknown as TrCards).cards).flatMap(([id, entry]) =>
    (["base", "radiant"] as const).flatMap((face): [string, string, string][] => {
      const own = entry[face];
      return own === undefined ? [] : [[`${id} ${face}`, card(id)[face].text, own]];
    }),
  );
}

/** Names the interface's file words another way: there the same English is a word of its own, not the card. */
const TURKISH_OTHER_SENSES: ReadonlySet<string> = new Set([
  "Second Wind", // the hero's breath, in a sentence's small letters
  "Burn", // the counter, Yanık; the card is a verb
  "Clockwork", // a card back, in a sentence's small letters
  "Undo", // a button, in a sentence's small letters
]);

/** The faces that write one of the English's numbers as a word, and why. */
const TURKISH_NUMBER_WORDS: ReadonlySet<string> = new Set([]);

/**
 * A placeholder with an ending or a question particle hung on it. Turkish endings change with the filled-in
 * word, so nothing that changes may follow `}`, not even past a closing quote: `{name}'yi`, `"{name}"yi`,
 * `{name} mı`, `{name} da`, nor past the bracket of a cost, `({mana})'e`. A capital stays allowed (`{damage}X`).
 */
function hangsEnding(text: string): boolean {
  return /}\)?(?:"|“|”)?('|’|[a-zçğıöşü])/.test(text) || /}\)?(?:"|“|”)? (mı|mi|mu|mü|de|da)(?![a-zçğıöşü])/.test(text);
}

/** The interface lines whose `{name}` is a player, the only ones that may call it "oyuncu". */
const TURKISH_PLAYER_LINES: ReadonlySet<string> = new Set([
  "{name}'s lobby · {mode}",
  "{name}'s co-op lobby · {difficulty}",
  "A new daily challenge to {name}, at the same mode and time per move.",
  "{name}'s ghost",
  "The board, seen from {name}'s side",
  "{name}'s hand",
  "{name}'s seat",
  "Remove {name}",
]);

/** The words Turkish settles where English has one word for two things, or where the plain word is a wrong one. */
const TURKISH_WORDS: readonly { readonly english: RegExp; readonly says: RegExp; readonly never?: RegExp }[] = [
  { english: /\bCr(?:y|ies)\b/, says: /Savaş Nara/, never: /(?<!Savaş )Nara/ },
  { english: /\b(?:Rare|Epic|Legendary|[Cc]ard|[Cc]osmetic) tokens?\b/, says: /kupon/i, never: /[Jj]eton/ },
  { english: /\b[Bb]ot tokens?\b/, says: /anahtar/i, never: /[Jj]eton/ },
  { english: /\bpity\b/i, says: /garanti/i },
  { english: /\b[Cc]hallenge/, says: /meydan oku/i },
  { english: /\bpermanents?\b/, says: /kalıcı kart/i },
  { english: /\bheads\b/, says: /tura/i },
  { english: /\btails\b/, says: /yazı/i },
  { english: /\bbusted\b/i, says: /[Çç]ığrından çıkmış|ÇIĞRINDAN ÇIKMIŞ/ },
  { english: /\bGauntlet\b/, says: /Arena/ }, // lanes shut in to fight, never the glove (eldiven)
  { english: /\bCreated\b(?! by)/, says: /Yaratılan/, never: /Yaratılmış/ }, // the tag, not "Created by {name}"
  { english: /\bPareto Optimal\b/, says: /Pareto Optimal/ },
  { english: /\bAyy tokens?\b/, says: /Ayy Jetonu/, never: /\} Jeton/ }, // the Tiny Asteroids beside it are no Tokens
  { english: /\bthen its hero\b/, says: /tarafındaki kahraman/ }, // a bare "kahramanına" is the reader's own
  // A bare "its" goes to the nearest noun, so what is this card's own says so (#10311's review).
  { english: /\b(?:Death|End of turn|Start of turn): (?:Deal damage equal to|Double) (?:\{[^}]*\} )?its Attack\b/, says: /[Bb]u(?:nun| kartın) saldırısı/ },
  { english: /\bSet its Attack to\b/, says: /[Bb]u kartın saldırısını/ },
  { english: /(?:^|\n|\. )Costs \(\{discount\}\) less (?:for each|if)\b/, says: /[Bb]u kartın bedeli/ },
  { english: /\bWhen you gain a non-mana resource, it costs\b/, says: /bu kartın bedeli/ },
  { english: /\bcosts? \(\{\w+\}\) and (?:is|becomes) Radiant\b/, says: /Işıltılı hâle gelir/ }, // the card, not its cost
  { english: /\bFreeze this\b/, says: /\bbu kartı dondur/i },
  { english: /\bFuse\b[^.]* into this\b/, says: /(?:bu kartla|bununla) birleş/, never: /[Bb]u karta/ },
  // A label inside a sentence is in quotes, or it says when to act: "at the end of the turn, trigger your effects".
  { english: /\bEnd of turn (?:effects?|card)\b/, says: /“Tur sonunda”/, never: /(?<!“)Tur (?:başında|sonunda) (?:etki|ve|veya)/ },
  { english: /\bAI plays .*\beach of your turns\b/, says: /Senin her turunu/ }, // else "its turn", the AI's own
  { english: /\ball your Felinors\b/, says: /senin tüm Felinor kartların/ },
  { english: /\byour (?:Drones \+|future Scanning Probes)/, says: /kendi Drone Birimlerin|senin sonraki Tarama Sondası/ },
  { english: /\bInfuse this with none\b/, says: /ne kadar can aşılanacağını seç: hiç/, never: /[Hh]içbiri/ }, // it needs a negative verb
  { english: /\bPlace \{smokes\b[^.]* on either side\b/, says: /her birini istediğin tarafa/ }, // each picks its own side, R9663034
];

/** Names whose last vowel is said another way than it is written, so their endings follow the sound. */
const TURKISH_SAID_OTHERWISE: ReadonlySet<string> = new Set([
  "Allen", "API", "Claude", "Drone", "fender", "Gary", "iPad", "Jlore", "Joracle", "Max", "Rager", "Wagtoggle",
]);

/** The endings after an apostrophe whose vowel is not of its word's kind (a, ı, o, u or e, i, ö, ü): `Gemisi'nı`. */
function clashingEndings(text: string): string[] {
  return [...text.matchAll(/(?<![A-Za-zÇĞİÖŞÜçğıöşü])([A-Za-zÇĞİÖŞÜçğıöşü]+)['’]([a-zçğıöşü]+)/g)].flatMap(([whole, word = "", ending = ""]) => {
    const last = word.toLocaleLowerCase("tr").match(/[aıoueiöü](?=[^aıoueiöü]*$)/)?.[0];
    const first = ending.match(/[aıoueiöü]/)?.[0];
    if (last === undefined || first === undefined || TURKISH_SAID_OTHERWISE.has(word)) return [];
    return "aıou".includes(last) === "aıou".includes(first) ? [] : [whole];
  });
}

/** The numbers written out in a sentence, its placeholders left out. */
function writtenNumbers(text: string): string[] {
  return text.replace(/\{[^{}]*\}/g, "").match(/\d+/g) ?? [];
}

describe("R9596000 Turkish", () => {
  it("R9596000 Turkish puts no ending or particle on a filled-in word", () => {
    expect(hangsEnding("{name}'yi")).toBe(true);
    expect(hangsEnding("\u201c{name}\u201d'yi")).toBe(true);
    expect(hangsEnding("{name} m\u0131")).toBe(true);
    expect(hangsEnding("{name} da")).toBe(true);
    expect(hangsEnding("({mana})'e")).toBe(true);
    expect(hangsEnding("({mana}) da")).toBe(true);
    expect(hangsEnding("{damage}X")).toBe(false);
    expect(hangsEnding("({mana}) bedelli")).toBe(false);
    expect(hangsEnding("{name} kart\u0131n\u0131")).toBe(false);
    const bad = turkishStrings().filter(hangsEnding);
    expect(bad).toEqual([]);
  });

  it("R9596000 Turkish says a sentence and a term one way in both its files", () => {
    const cards = trCards as unknown as TrCards;
    const shared = Object.keys(cards.sentences).filter((key) => key in (trInterface as Dictionary));
    expect(shared.length).toBeGreaterThan(0);
    for (const key of shared) {
      expect((trInterface as Dictionary)[key], key).toBe(cards.sentences[key]);
    }
    for (const group of ["types", "tags", "rarities", "keywords"] as const) {
      const terms = cards.terms[group] as Readonly<Record<string, string>>;
      for (const [english, turkish] of Object.entries(terms)) {
        const faced = (trInterface as Dictionary)[english];
        if (typeof faced === "string") expect(faced, english).toBe(turkish);
      }
    }
  });

  /** Every sentence of both files, English beside Turkish. */
  const pairs = (): [string, string][] => [
    ...Object.entries(trInterface as Dictionary).filter((pair): pair is [string, string] => typeof pair[1] === "string"),
    ...Object.entries((trCards as unknown as TrCards).sentences),
  ];

  it("R9596000 Turkish writes the log's seats as labels that suit you and the opponent", () => {
    // "sen" and "rakip" fill these in, so a possessive ending fits neither: `{whose} destesinden`, `{whose}: destesi`.
    const label = /\{(?:whose|seat)\}(?=[:.,)]| \(|$)/;
    const person = /\{(?:whose|seat)\}: (?:\{\w+\} )?(?:deste|el|tahta|tur|oyun|sır|mezarlığ|sahas)(?:i|ı|u|ü|si|sı|sine|sından|sinden|ine|ına|ini|ını|una)(?![a-zçğıöşü])/;
    expect(person.test("{whose}: destesi boş")).toBe(true);
    expect(person.test("{whose}: deste boş")).toBe(false);
    const lines = pairs().filter(([, turkish]) => /\{(?:whose|seat)\}/.test(turkish));
    expect(lines.length).toBeGreaterThan(50);
    expect(lines.filter(([, turkish]) => !label.test(turkish) || person.test(turkish))).toEqual([]);
  });

  it("R9596000 Turkish calls only a player oyuncu", () => {
    const wrong = pairs().filter(([english, turkish]) => /\} oyuncusu/.test(turkish) && !TURKISH_PLAYER_LINES.has(english));
    expect(wrong).toEqual([]);
  });

  it("R9596000 Turkish keeps one word for each thing", () => {
    for (const { english, says, never } of TURKISH_WORDS) {
      const faces = turkishFaces().map(([, text, own]): [string, string] => [text, own]);
      const lines = [...pairs(), ...faces].filter(([key]) => english.test(key));
      expect(lines.length, String(english)).toBeGreaterThan(0);
      const wrong = lines.filter(([, turkish]) => !says.test(turkish) || never?.test(turkish) === true);
      expect(wrong.filter(([key]) => key !== "A battle cry"), String(english)).toEqual([]);
    }
  });

  it("R9596000 Turkish keeps every number the English writes", () => {
    // "Best of 1" and "1st place" are words in Turkish: Tek maç, Birincilik.
    const wrong = pairs().filter(([english, turkish]) => {
      const kept = writtenNumbers(turkish);
      return !/Best of 1|1st place/.test(english) && writtenNumbers(english).some((number) => !kept.includes(number));
    });
    expect(wrong).toEqual([]);
  });

  it("R9596000 Turkish endings after an apostrophe agree with their word", () => {
    expect(clashingEndings("Drone Savaş Gemisi'nı çağır")).toEqual(["Gemisi'nı"]);
    expect(clashingEndings("Drone Savaş Gemisi'ni çağır, Drone'u ve Baku'nun")).toEqual([]);
    expect(turkishStrings().flatMap(clashingEndings)).toEqual([]);
  });

  it("R9596000 Turkish cards keep every number the English writes", () => {
    const faces = turkishFaces();
    expect(faces.length).toBeGreaterThan(3000);
    const lost = faces.filter(([where, english, turkish]) => {
      const kept = writtenNumbers(turkish);
      return !TURKISH_NUMBER_WORDS.has(where) && writtenNumbers(english).some((number) => !kept.includes(number));
    });
    expect(lost).toEqual([]);
  });

  it("R9596000 Turkish gives a card one name in both its files", () => {
    const named = Object.entries((trCards as unknown as TrCards).cards).filter(([id]) => card(id).name in (trInterface as Dictionary));
    expect(named.length).toBeGreaterThan(100);
    const wrong = named
      .filter(([id]) => !TURKISH_OTHER_SENSES.has(card(id).name))
      .filter(([id, entry]) => (trInterface as Dictionary)[card(id).name] !== entry.name)
      .map(([id, entry]) => [id, entry.name, (trInterface as Dictionary)[card(id).name]]);
    expect(wrong).toEqual([]);
  });
});

/** A language's two files, read from the disk: its sentences, and its cards' words. */
interface LanguageFiles {
  readonly sentences: Dictionary;
  readonly cards: {
    readonly cards: Readonly<Record<string, { readonly base?: string; readonly radiant?: string }>>;
    readonly sentences?: Readonly<Record<string, string>>;
  };
}
const languageFiles = (tag: string): LanguageFiles => ({
  sentences: JSON.parse(readFileSync(join(HERE, `${tag}.json`), "utf8")) as Dictionary,
  cards: JSON.parse(readFileSync(join(HERE, `../../../../crates/cards/languages/${tag}.json`), "utf8")) as LanguageFiles["cards"],
});
const CARD_LANGUAGES = readdirSync(join(HERE, "../../../../crates/cards/languages"))
  .filter((file) => file.endsWith(".json"))
  .map((file) => file.slice(0, -".json".length));

/** The labels `text` prints as names: each opens a line, or is one of a list that opens with ": " and holds labels alone. */
function namedOptions(text: string, labels: readonly string[]): string[] {
  const listed = text.split("\n").flatMap((line) => {
    const items = (/: ([^.:]+)\./.exec(line)?.[1] ?? "").split(/, or |, | or /);
    return items.length > 1 && items.every((item) => labels.includes(item)) ? items : [];
  });
  return labels.filter((label) => listed.includes(label) || text.split("\n").some((line) => line.startsWith(`${label}: `)));
}

/** Each option a card prints by one name and the menu (`Prompt.tsx`'s `t(option.label)`) by another. */
function optionsNamedTwice({ sentences, cards }: LanguageFiles): string[] {
  const out: string[] = [];
  for (const [id, options] of Object.entries(MODE_TEXT)) {
    const labels = [...Object.values(options), ...Object.values(RADIANT_MODE_TEXT[id] ?? {})].map(({ label }) => label);
    for (const face of ["base", "radiant"] as const) {
      const own = cards.cards[id]?.[face];
      if (own === undefined) continue;
      for (const label of namedOptions(card(id)[face].text, [...new Set(labels)])) {
        const said = sentences[label];
        // As many times as the English prints it, so that a name kept on one line only is found too.
        const count = (text: string, name: string): number => text.split(name).length - 1;
        if (typeof said === "string" && count(own, said) < count(card(id)[face].text, label)) out.push(`${id} ${face}: ${label} is ${said} in the menu`);
      }
    }
  }
  return out;
}

describe("R9596000 a card and the menu name an option alike", () => {
  it("R9596000 every option a card names reads the same in the menu, in every language", () => {
    expect(CARD_LANGUAGES).toContain("pt-BR");
    for (const tag of CARD_LANGUAGES) expect(optionsNamedTwice(languageFiles(tag)), tag).toEqual([]);
  });

  it("R9596000 the check finds a second name, on an option's line and in a list", () => {
    const files = languageFiles("pt-BR");
    const other = (label: string): string[] => optionsNamedTwice({ ...files, sentences: { ...files.sentences, [label]: "Outro nome" } });
    expect(other("Payday Loan")).toEqual(["vainglorious-190 base: Payday Loan is Outro nome in the menu", "vainglorious-190 radiant: Payday Loan is Outro nome in the menu"]);
    expect(other("Military")).toEqual(["classicplus-040 base: Military is Outro nome in the menu", "classicplus-040 radiant: Military is Outro nome in the menu"]);
  });
});

/** Portuguese's words for English that has one meaning, each a slip its review found (#10340). */
const PORTUGUESE_WORDS: readonly { readonly english: RegExp; readonly says: RegExp }[] = [
  // A cost waived when either condition holds, never "sem … ou sem …", which charges it when either fails.
  { english: /\bunless\b/i, says: /a não ser|a menos que|salvo/i },
  // A lasting loss of maximum mana, not of this turn's mana.
  { english: /\bmax -\d/, says: /máxim/ },
  // A pool of damage over many hits, not a cap on the first one.
  { english: /\bfirst (?:\d+|\{\w+\}) damage\b/, says: /os primeiros/i },
  // "Ampliada" is Embiggened.
  { english: /\bBOOST/, says: /IMPULSION/ },
  // The log's change to a Unit's stats, not the stats it ends with.
  { english: /^\{target\} got /, says: /recebeu/ },
  // How long an effect lasts: "neste combate" says only when it happens.
  { english: /\bfor this combat\b/, says: /até o fim deste combate/ },
  // A first time for each Unit, not one for all of them at once.
  { english: /\bfirst time each of your Units\b/, says: /^Para cada uma das suas Unidades, na primeira vez/m },
];

/** The lines, English beside Portuguese, that say one of `PORTUGUESE_WORDS` in other words. */
function portugueseSlips(lines: readonly (readonly [english: string, own: string])[]): string[] {
  return PORTUGUESE_WORDS.flatMap(({ english, says }) => lines.filter(([key, own]) => english.test(key) && !says.test(own)).map(([, own]) => own));
}

describe("R9596000 Portuguese", () => {
  it("R9596000 Portuguese keeps a condition, a pool, a maximum, a change and a duration as the English has them", () => {
    const { sentences, cards } = languageFiles("pt-BR");
    const lines: (readonly [string, string])[] = [
      ...Object.entries(sentences).flatMap(([english, own]) => (typeof own === "string" ? [own] : Object.values(own)).map((form) => [english, form] as const)),
      ...Object.entries(cards.sentences ?? {}),
      ...Object.entries(cards.cards).flatMap(([id, own]) =>
        (["base", "radiant"] as const).flatMap((face) => {
          const text = own[face];
          return text === undefined ? [] : [[card(id)[face].text, text] as const];
        }),
      ),
    ];
    for (const { english } of PORTUGUESE_WORDS) expect(lines.some(([key]) => english.test(key)), String(english)).toBe(true);
    expect(portugueseSlips(lines)).toEqual([]);
  });

  it("R9596000 the check finds each slip", () => {
    const slips: (readonly [string, string])[] = [
      ["Costs ({steepCost}) unless made or {launches} launched.", "Custa ({steepCost}) sem ser criada ou sem {launches} decolagens."],
      ["{mana} mana, max -1 a turn", "{mana} de mana, -1 por turno"],
      ["The first 5 damage is prevented.", "O primeiro dano é evitado, até 5."],
      ["They BOOST your Units", "AMPLIAM suas Unidades"],
      ["{target} got {attack}/{health}", "{target} ficou com {attack}/{health}"],
      ["Steal the enemy Unit with the highest Attack for this combat.", "Roube a Unidade inimiga com o maior Ataque neste combate."],
      ["The first time each of your Units would fall below half its Health", "Na primeira vez que um dano for deixar cada uma das suas Unidades abaixo da metade da Vida"],
    ];
    expect(portugueseSlips(slips)).toEqual(slips.map(([, own]) => own));
  });
});

// #9607: Traditional Chinese's two files, read from the disk: its 6,000 sentences and 1,900 cards are not worth typing.
// What they lack is checked nowhere here, so a card, a sentence or a term that comes, goes or changes fails nothing.
const zhTW = JSON.parse(readFileSync(join(HERE, "zh-TW.json"), "utf8")) as Readonly<Record<string, string>>;
const zhTWCards = JSON.parse(readFileSync(join(HERE, "../../../../crates/cards/languages/zh-TW.json"), "utf8")) as {
  readonly terms: Readonly<Record<string, Readonly<Record<string, string>>>>;
  readonly sentences: Readonly<Record<string, string>>;
  readonly cards: Readonly<Record<string, TraditionalCard>>;
};

type TraditionalCard = { readonly name?: string; readonly base?: string; readonly radiant?: string };

type Said = { readonly said: string; readonly word: string };

/** Italian's two files: the interface's sentences, and the cards' with their terms and names. */
function italianFiles(): {
  interfaceWords: Dictionary;
  sentences: Record<string, string>;
  terms: Record<"rarities" | "keywords" | "glossary", Record<string, string>>;
  cards: Record<string, { name?: string }>;
} {
  const folder = join(HERE, "..", "..", "..", "..", "crates", "cards", "languages");
  return {
    interfaceWords: JSON.parse(readFileSync(join(HERE, "it.json"), "utf8")) as Dictionary,
    ...(JSON.parse(readFileSync(join(folder, "it.json"), "utf8")) as Omit<ReturnType<typeof italianFiles>, "interfaceWords">),
  };
}

/** The puzzle mode, where "Rush" is no keyword. */
const PUZZLE_RUSH = /\b(?:Puzzle|Mixed|[Tt]hat|[Aa]nother|[Tt]his|[Tt]he|[Yy]our) Rush(?:es)?\b(?! Tokens?\b)|\bRush (?:battles?|over)\b/;

/** What an Italian line `says` where its key has the term, and what it may `never` say; `but` is the English word's other sense. */
const ITALIAN_TERMS: readonly { readonly english: RegExp; readonly says?: RegExp; readonly never?: RegExp; readonly but?: RegExp }[] = [
  { english: /\bTokens?\b/, says: /\bPedin[ae]\b/, never: /\bSegnalin[oi]\b/, but: /^Token bars$/ },
  { english: /\bCounters?\b/, says: /\bSegnalin[oi]\b/ },
  { english: /\bDiscover\b/, says: /\b[Rr]inv(?:ieni|enir)/, never: /\b[Ss]copr/ },
  { english: /\bsets?\b/i, never: /\b[Ee]dizion[ei]\b/ },
  { english: /\bmodes?\b/i, says: /\bmodalità(?!\p{L})/iu },
  { english: /\btrios?\b/i, never: /\btrii\b/i },
  { english: /\blobby\b/i, never: /\bsalon[ei]\b/i },
  { english: /\brandom\b/i, never: /\ba caso\b/, but: /\bat random\b/i },
  { english: /\bHealth\b/, never: /\bsalute\b/ },
  { english: /\bDurability\b/, says: /\bIntegrità(?!\p{L})/u },
  { english: /\bTradable\b/, says: /\bScambiabil[ei]\b/ },
  { english: /\bGIGA\b/, says: /\bColossal[ei]\b/ },
  { english: /\bMighty\b/, says: /\bPossent[ei]\b/ },
  { english: /\bEmbiggen/i, says: /\bIngigantit?/i },
  { english: /\bfriendly\b/i, never: /\balleat[aeio]\b/i },
  { english: /\bgain(?:s|ing)?\b/i, never: /\b[Gg]uadagn/, but: /\b(?:Jlore|XP)\b/ },
  { english: /\blaunch(?:es|ed)?\b/i, says: /\b[Dd]ecoll/ },
  // A face-down card is "coperta", and one the reader may not identify is "nascosta".
  { english: /\bhidden card\b/i, says: /\bcarta nascosta\b/i, never: /\bcopert/i },
  { english: /\bits Activate\b/i, says: /\bsua Attiva\b/ },
  { english: /^(?:Mark|Marked:.*)$/, says: /^Segn(?:o$|ata:)/, never: /\bmarchi/i },
  { english: /^Mark \{/, says: /^Segna / },
  { english: /\bImmune to Spells\b/, says: /\bImmune alle Magie\b/ },
  { english: /\bPierce\b.* damage\b/, says: /\bPerforazione\b/ },
  { english: /\bCredits\b/, says: /\bCredit[oi]\b/ },
  { english: /\bbanned\b/i, says: /\bbannat[oaie]\b/i },
  { english: /\bcosmetics?\b/i, says: /\bcosmetic(?:[oai]|he)\b/i },
  { english: /\bAI team\b/, says: /\bsquadra IA\b/i },
  // The puzzle race is a Corsa, and the keyword an Assalto.
  { english: PUZZLE_RUSH, says: /\bCors[ae]\b/, never: /\bAssalt/ },
  { english: /\bRush\b/, says: /\bAssalto\b/, but: PUZZLE_RUSH },
  { english: /\bconced/i, never: /\bconce[ds]/i },
  { english: /\bshuffle/i, never: /\bmischi/i },
  { english: /\bpractice\b/i, says: /\ballena/i, never: /\bpratica\b/i },
  { english: /\bpatch notes\b/i, says: /\bnote della patch\b/i },
  { english: /\baugments?\b/i, says: /\bpotenziament[oi]\b/i },
  { english: /\bBattlegrounds\b/, says: /\bCampi di Battaglia\b/ },
  { english: /\bDeath\b/, never: /(?<!Rantolo di )\bMorte\b/ },
  { english: /\bcard statistics\b/i, never: /\bdella carta\b/ },
  { english: /\bDoom(?:s|ed)? (?:a|enemy)\b/, says: /\bCondann/ },
  // "Attiva" is the keyword Activate alone: an effect or a Cry "si innesca", and a Trap "scatta".
  { english: /\btrigger(?:s|ed)?\b|\bCry\b.*\bfires\b/i, says: /\binnes(?:c|ch)/i, never: /\battiv(?!a:)/i, but: /^Hair trigger$/ },
  { english: /\bTraps?\b.*\b(?:fire[sd]?|springs?|sprung|sets it off)\b|\bnothing sets it off\b/i, says: /\bscatt/i },
  { english: /\bstrikes?\b/i, never: /\berror[ei]\b/i },
  { english: /\brated\b/i, says: /\bclassificat[aeio]\b/i, never: /\bvalutat/i },
  // A "serie" is the Conquest series.
  { english: /\bstreak\b/i, says: /\bstrisci[ae]\b/i, never: /\bserie\b/i },
  { english: /\bdouble[- ]or[- ]nothing\b/i, says: /\braddoppio o niente\b/i },
  // A side of the board, but the player who is left in "leaving the other side a draw".
  { english: /\bsides?\b/i, never: /\bpart[ei]\b/i, but: /\bleaving the other side\b/ },
  // Battlegrounds has both: its "combat" is a "combattimento".
  { english: /\bfights?\b/i, never: /\bcombattiment/i, but: /\bcombat\b/i },
  { english: /\bdeck builder\b/i, says: /\bcostruttore di mazzi\b/i },
  { english: /\bwin rates?\b/i, says: /\bpercentual[ei] di vittorie\b/i },
  { english: /\bplay rate\b/i, says: /\bfrequenza di gioco\b/i },
  { english: /\bdrawn\b/i, never: /\bpatt[ae]\b/i },
  { english: /\bunits? zones?\b/i, says: /\b[Zz]on[ae] Unità/ },
  { english: /^Stayed hidden$/, says: /\bnascosta\b/ },
  { english: /\btripwire\b/i, says: /\bfilo a scatto\b/i },
  { english: /\bhotseat\b/i, says: /\bpassa e gioca\b/i },
];

/** Card names that are plain words in the sentences that hold them: a title ("The Long Context") and "Last Words", no `Last Word`. */
const NOT_THE_CARD: readonly string[] = ["Long Context", "Last Word"];

/** A label a sentence names, by the key of the label: the sentence says the Italian the screen shows. */
const ITALIAN_LABELS: readonly { readonly label: string; readonly english: RegExp }[] = [
  { label: "Reduce motion", english: /\bReduce motion\b/ },
  { label: "Low graphics", english: /\bLow graphics\b/ },
  { label: "When cast", english: /\bWhen cast\b/ },
  { label: "Import trio", english: /\bwith Import trio\b/ },
  { label: "Import", english: /\bwith Import,/ },
  { label: "Check again", english: /\bpress Check again\b/ },
  { label: "Forfeit the series", english: /\bforfeit the series\b/i },
  { label: "Full art", english: /\bfull[- ]art\b/i },
  { label: "Hotseat", english: /^Hotseat\b/ },
];

/** Buttons, links and fields whose English reads as an order too: docs/i18n.md gives Italian the infinitive. */
const ITALIAN_BUTTONS: readonly string[] = [
  "Abandon attempt", "Add an email address", "Back to Battlegrounds", "Back to sign in", "Back to the day's puzzles",
  "Back to the hall of fame", "Back to the start", "Back to the top", "Back to this week", "Back to your lobby {code}",
  "Change your username", "Choose a friend", "Choose a trio", "Choose and unlock emotes", "Delete account", "Extract nothing",
  "Filter by tier", "Filter by tribe", "Find a card", "Find a patch", "Find another opponent", "Go to that account",
  "Make an account", "Pay ({cost})", "Pay the Embiggened cost", "Pay with", "Pick another Rush", "Play it yourself",
  "Play {name}", "Practice against the AI", "Report bot", "Reset", "Resume the fight", "Search by name",
  "Search card by name or id…", "Search cosmetics", "Search friends", "Search friends…", "Search pages, actions and cards",
  "See patch {patch}", "Send it again", "Start at level {level}", "Stay and choose a password",
  "Unlock with a Legendary token ({count} held)", "Unlock with a Rare token ({count} held)",
  "Unlock with a card token ({count} held)", "Unlock with an Epic token ({count} held)", "Unlock with your full Chase Shard bar",
];

/** Labels whose English leaves out the noun they agree with, or has another sense, with the Italian the call site asks for. */
const ITALIAN_SENSES: Readonly<Record<string, string>> = {
  "Only yours": "Solo le tue", // c077_anti_softlock.rs: your cards
  banned: "bannata", // CardStatsBlock.tsx: a card
  Mixed: "Mista", // puzzles/words.ts: a Corsa
  "Fix it in {decks} to play it here.": "Sistemalo in {decks} per giocarlo qui.", // PracticeSetup.tsx: a deck
  "Fix them in {decks} to play them here.": "Sistemali in {decks} per giocarli qui.",
  "{name} is a boss's own and cannot be extracted": "{name}: è una reliquia del boss e non si può estrarre", // crates/run
  Change: "Variazione", // stats.tsx: a column's heading
  Wait: "Attesa", // PlayDetail.tsx: how long a queue takes
  "The missed fight": "Lo scontro non riuscito", // PuzzlePlay.tsx: one that did not solve the puzzle
  "Watch a fight that missed": "Guardare uno scontro non riuscito",
  "The AI was voted out of the game.": "L'IA è stata esclusa dalla partita.",
};

/** The groups of `terms` that give a word of the game its Traditional Chinese one. */
const GROUPS = ["types", "tags", "rarities", "keywords", "glossary"] as const;

/** Every word of the game with the one it has in each group: "Taunt" is in two. */
const TERMS: readonly Said[] = GROUPS.flatMap((group) =>
  Object.entries(zhTWCards.terms[group] ?? {}).map(([said, word]) => ({ said, word })),
);

/** Every card with a recorded name. A card and its Battlegrounds rewrite share one, in English and in Chinese. */
const NAMES: readonly Said[] = Object.entries(zhTWCards.cards).flatMap(([id, { name }]) => {
  const said = CATALOG[id]?.name;
  return said === undefined || name === undefined ? [] : [{ said, word: name }];
});

const LINES: readonly (readonly [key: string, line: string])[] = [...Object.entries(zhTWCards.sentences), ...Object.entries(zhTW)];

/** English that is spelled like a card's name or a term and is not one, taken out of a key before the search. */
const OTHER_SENSES: readonly { readonly english: RegExp; readonly why: string }[] = [
  { english: /\bFuse[sd]?\b(?! full art)/gu, why: "the glossary's verb, 融合; the card is 融合砲" },
  { english: /\bFloods\b/gu, why: "a verb, for the card Flood" },
  { english: /^Duos?\b|\bDuos\b/gu, why: "a pair of players, 雙人組 and 雙人合作; the card is a gun, 雙管砲" },
  { english: /^Swipe\b/gu, why: "a finger on the screen, 滑動; the card is 橫掃" },
  { english: /\bWeb Crawler\b/gu, why: "a program that reads websites, 網路爬蟲; the card is an insect, 爬行者" },
  { english: /^(?:Copper|Silver|Gold)$/gu, why: "a border and two ranks, the metals 古銅, 白銀 and 黃金; the cards are coins, 銅幣, 銀幣 and 金幣" },
];

/** The same for a term alone: a second sense docs/i18n.md gives, or plain English. */
const PLAIN_TERMS: readonly { readonly english: RegExp; readonly why: string }[] = [
  { english: /\b(?:Puzzle|Mixed|that|the|another|your|this) Rush(?:es)?\b|\bRush (?:battles?|over)\b/giu, why: "the puzzle race, 衝刺" },
  { english: /^Locked(?=$|:)/gu, why: "not unlocked yet, 未解鎖" },
  { english: /\bRanked\b/gu, why: "a game that counts for the ladder, 排位" },
  { english: /(?<=\b(?:Brittle|Burn|Toxic|Grade|Woozy) )Counters?\b|^Counter on a permanent/gu, why: "the marker, 指示物" },
  { english: /\bChoose one (?:of|you|to)\b/gu, why: "plain English, not the Choose One keyword" },
  { english: /\byou've Frozen\b/gu, why: "the verb, 凍結, not the state 被凍結" },
  { english: /^Armor Up$/gu, why: "a title" },
  { english: /^The Long Fuse$/gu, why: "a title: a fuse that burns, 引線" },
  { english: /^Animated(?: foil)?$/gu, why: "card art or a foil that moves, 動態, not a Field Spell that becomes a Unit" },
  { english: /^Token bars$/gu, why: "a shop's tokens, 代幣" },
];

/**
 * What a card's declared number names, where its key (R10100000) has in small letters a word that the checks below tell
 * from another by its capital. Each reads as its card prints it, and is held to `word` and never `never`.
 */
const NUMBER_NAMES: readonly { readonly key: string; readonly reads: string; readonly word: string; readonly never: string; readonly why: string }[] = [
  { key: "number: rare", reads: "number: Rare", word: "精良", never: "罕見", why: "Radi's and Raven's Rare Weapons, and Disenchant Button's Credits for a Rare" },
  { key: "number: credits", reads: "number: Credits", word: "信用點", never: "信用額度", why: "the Credits a card gives" },
  { key: "number: credit bonus", reads: "number: Credits bonus", word: "信用點", never: "信用額度", why: "Rivershop's percent more Credits" },
  { key: "number: kill credits", reads: "number: kill Credits", word: "信用點", never: "信用額度", why: "Rivershop's Credits for a kill" },
];

/** `key` as the checks that tell two senses apart by a capital read it. */
const reads = (key: string): string => NUMBER_NAMES.find((one) => one.key === key)?.reads ?? key;

/** The numbers of `NUMBER_NAMES` that lack their word or say the other one. */
function misnamedNumbers(lines: readonly (readonly [key: string, line: string])[]): string[] {
  return lines.flatMap(([key, line]) => {
    const one = NUMBER_NAMES.find((named) => named.key === key);
    return one === undefined || (line.includes(one.word) && !line.includes(one.never)) ? [] : [`${key} => ${line}`];
  });
}

/** The lines on the mode Duos that do not call it a pair of players, or name the gun Duo. */
function misnamedDuos(lines: readonly (readonly [key: string, line: string])[]): string[] {
  return lines.flatMap(([key, line]) =>
    /\bDuos\b/u.test(key) && (!line.includes("雙人") || line.includes("雙管砲")) ? [`${key} => ${line}`] : [],
  );
}

/** `text` with each `{key}` and each phrase of another sense blanked. */
function plain(text: string, senses: readonly { readonly english: RegExp }[]): string {
  return senses.reduce((left, { english }) => left.replace(english, "#"), text.replace(/\{\w+\}/gu, "#"));
}

/**
 * The names and terms a key says, the longest first where two start at one letter: "Rush Token Farm" is that card
 * and says neither "Rush Token" nor "Rush".
 */
const SAYS = ((): ((text: string) => Set<string>) => {
  const words = new Set([...Object.values(CATALOG).flatMap(({ name, set }) => [name, set]), ...TERMS.map(({ said }) => said)]);
  const escaped = [...words]
    .sort((a, b) => b.length - a.length)
    .map((word) => word.replace(/[.*+?^${}()|[\]\\]/gu, "\\$&").replace("-", "[- ]"));
  const search = new RegExp(`(?<![\\p{L}\\d-])(${escaped.join("|")})(?:s|es|d|ed|ing)?(?![\\p{L}\\d-])`, "gu");
  const spelled = new Map([...words].map((word) => [word.replace("-", " "), word]));
  return (text) => new Set([...text.matchAll(search)].map((match) => spelled.get((match[1] ?? "").replace("-", " ")) ?? ""));
})();

/** The sentences that say one of `said` and leave its word out. */
function strays(said: readonly Said[], senses: readonly { readonly english: RegExp }[], lines = LINES): string[] {
  const words = new Map(said.map((one) => [one.said, one.word]));
  return lines.flatMap(([key, line]) => {
    let left = line;
    return [...SAYS(plain(key, senses))]
      .sort((a, b) => b.length - a.length)
      .flatMap((one) => {
        const word = words.get(one);
        if (word === undefined) return [];
        // Each name takes its own letters away, so that the longer one's do not stand in for the shorter one's.
        const next = left.replace(word, "#");
        const found = next !== left;
        left = next;
        return found ? [] : [`${one} is ${word}: ${key} => ${line}`];
      });
  });
}

/** The pairs that give one of `by` two of the other. */
function doubles(pairs: readonly Said[], by: "said" | "word"): string[] {
  const other = by === "said" ? "word" : "said";
  const first = new Map<string, string>();
  return pairs.flatMap((pair) => {
    const seen = first.get(pair[by]) ?? pair[other];
    first.set(pair[by], seen);
    return seen === pair[other] ? [] : [`${pair[by]}: ${seen}, ${pair[other]}`];
  });
}

describe("#9607 one English term is one Traditional Chinese term", () => {
  it("#9607 a card has one Traditional name in every sentence", () => {
    expect(doubles(NAMES, "said")).toEqual([]);
    expect(doubles(NAMES, "word")).toEqual([]);
    expect(strays(NAMES, OTHER_SENSES)).toEqual([]);
  });

  it("#9607 a glossary term has one Traditional word in every sentence", () => {
    expect(doubles(TERMS, "said")).toEqual([]);
    expect(strays(TERMS, PLAIN_TERMS)).toEqual([]);
  });

  it("#9607 no two glossary terms share a Traditional word", () => {
    expect(doubles(TERMS, "word")).toEqual([]);
  });

  it("#9607 the checks catch a second word for a card and for a term", () => {
    const names = [{ said: "Eclipse", word: "日蝕" }, { said: "Rush Token", word: "突襲衍生物" }, { said: "Rush Token Farm", word: "突襲衍生物農場" }];
    const caught = (said: readonly Said[], senses: typeof OTHER_SENSES, key: string, line: string): number =>
      strays(said, senses, [[key, line]]).length;
    expect(caught(names, OTHER_SENSES, "Eclipse portrait", "日食頭像")).toBe(1);
    expect(caught(names, OTHER_SENSES, "Eclipse portrait", "日蝕頭像")).toBe(0);
    expect(caught(names, OTHER_SENSES, "Rush Token Farm: 2 Rush Tokens", "突襲衍生物農場：2個代幣")).toBe(1);
    expect(caught(names, OTHER_SENSES, "Rush Token Farm: 2 Rush Tokens", "突襲衍生物農場：2個突襲衍生物")).toBe(0);
    const terms = [{ said: "Rush", word: "突襲" }, { said: "Toxic", word: "毒素" }];
    expect(caught(terms, PLAIN_TERMS, "{unit} gains Rush", "{unit}獲得衝刺")).toBe(1);
    expect(caught(terms, PLAIN_TERMS, "Puzzle Rush: {score}", "殘局衝刺：{score}")).toBe(0);
    expect(doubles([...terms, { said: "Poisonous", word: "毒素" }], "word")).toEqual(["毒素: Toxic, Poisonous"]);
  });

  // The other way round: a line can use a term's word for something else and never say the term ("Back to this week",
  // of the Infinite Assault, once said the Rush keyword's), which a search by the English cannot see.
  it.each([
    { word: "突襲", english: /rush/i },
    { word: "死亡之聲", english: /death/i },
    { word: "光輝", english: /radiant|\bshine on\b/i },
    { word: "獻祭", english: /tribut/i },
    { word: "嘲諷", english: /taunt/i },
    { word: "毒素", english: /toxic/i },
    { word: "超限", english: /busted/i },
    { word: "觸發積木", english: /\bhats?\b/i },
    { word: "精良", english: /\bRare\b/ },
    { word: "活化", english: /\bAnimated\b(?! foil)|\bcame to life\b/ },
    { word: "融合", english: /\bfus(?:e|es|ed|ing|ion)\b|\bFusatron\b|^Ingredients$/i },
    { word: "連擊", english: /combo/i },
    { word: "信用點", english: /\bCredits\b/ },
  ])("#9607 $word stands only where its English does", ({ word, english }) => {
    expect(LINES.filter(([key, line]) => line.includes(word) && !english.test(reads(key)))).toEqual([]);
  });

  // The words a screen uses that no table lists, each once written two ways. A placeholder is not English, so a key is
  // searched without its `{name}`s; each pattern holds the forms a search for the term itself misses.
  it.each([
    { term: "Steal", english: /\b(?:steal(?:s|ing)?|stole|stolen)\b/i, word: "奪取", never: "偷" },
    { term: "Roll-Lock", english: /\broll[- ]locks?\b/i, word: "定位鎖", never: "定位鎖定" },
    { term: "Token", english: /\b[A-Z]\w+ Tokens?\b/, word: "衍生物", never: "代幣" },
    { term: "Contraptions beside the card", english: /\bon each side\b/i, word: "兩側", never: "雙方" },
    { term: "Privacy policy", english: /\bprivacy policy\b/i, word: "隱私權政策", never: "隱私政策" },
    { term: "Trio", english: /\btrios?\b/i, word: "三套牌組", never: "三套組" },
    { term: "Playmat", english: /\bplaymats?\b/i, word: "桌墊", never: "牌墊" },
    { term: "Dungeon run", english: /\b(?:your|this|daily|dungeon) runs?\b/i, word: "探險", never: "闖關" },
    { term: "Stats", english: /(?<!player )\bstats\b/i, word: "屬性", never: "統計" },
    { term: "Concede", english: /\bconced(?:e|ed|ing)\b/i, word: "認輸", never: "投降" },
    { term: "Rematch", english: /\brematch\b/i, word: "再戰", never: "再來一局" },
    { term: "Face-down", english: /\bface[- ]down\b/i, word: "背面", never: "蓋放" },
    { term: "Ladder", english: /\bladder\b/i, word: "天梯", never: "階梯" },
    { term: "Patch", english: /\bpatch(?:es)?\b(?! notes)/i, word: "版本", never: "本次更新" },
    { term: "Mute", english: /\bmuted?\b/i, word: "靜音", never: "封鎖" },
    { term: "Coin flip", english: /\bflip(?:s|ped)?\b/i, word: "拋", never: "擲" },
    { term: "Credits, the Marketplace's", english: /\bCredits\b/, word: "信用點", never: "信用額度" },
    { term: "credit, mana to borrow", english: /\bcredit\b/, word: "信用額度", never: "信用點" },
    { term: "rare, not the rarity", english: /\brare\b/, word: "罕見", never: "精良" },
    { term: "Card art that moves", english: /, animated\b|\banimated (?:full )?art$/, word: "動態", never: "活化" },
    { term: "The last turn of a game", english: /\bthe last turn\b/i, word: "最後一回合", never: "上一回合" },
    { term: "Copies that make a Radiant", english: /\bcopies (?:became|of a Unit (?:make|become))\b|^Makes a Radiant copy$/i, word: "合成", never: "融合" },
    { term: "Reborn, counted", english: /\brose again\b/i, word: "重生", never: "復生" },
    { term: "Deck slot", english: /\b(?:deck|trio) slots?\b|^Empty slot$|: empty slot$/i, word: "欄位", never: "位置" },
    { term: "Granted", english: /\bgrant(?:ed|ing) (?:a )?(?:keyword|ability)\b/i, word: "賦予", never: "授予" },
    { term: "Add friend", english: /\badd friend\b/i, word: "新增好友", never: "加為好友" },
    { term: "Friends list", english: /\bfriends list\b/i, word: "好友清單", never: "名單" },
    { term: "Leftmost", english: /\bleftmost\b/i, word: "最左側", never: "最左邊" },
    { term: "Reset", english: /\bresets?\b/i, word: "重設", never: "重置" },
    { term: "Reload", english: /\breload(?:s|ed|ing)?\b/i, word: "重新整理", never: "重新載入" },
    { term: "Opening hand", english: /\bopening hand\b/i, word: "起始手牌", never: "起手牌" },
    { term: "The rest of the game", english: /\brest of the game\b/i, word: "剩餘時間", never: "餘下" },
    { term: "Favorite", english: /\bfavorites?\b/i, word: "最愛", never: "喜愛" },
    { term: "Unopened", english: /\bunopened\b/i, word: "未打開", never: "未開的" },
    { term: "What did not load", english: /\bdidn't load\b/i, word: "未能載入", never: "無法載入" },
    { term: "Deck builder", english: /\bdeck builder\b/i, word: "牌組編輯器", never: "構築器" },
    { term: "Unrated", english: /\bunrated\b/i, word: "不計評分", never: "不計分" },
    { term: "Tribute this", english: /\btribute this\b(?! run)/i, word: "獻祭此牌", never: "這張牌" },
    { term: "Puzzle Rush", english: /\b(?:Puzzle|Mixed) Rush(?:es)?\b|\bRush battles?\b/i, word: "衝刺", never: "突襲" },
    { term: "Ranked game", english: /\branked (?:games?|match|series)\b/i, word: "排位", never: "段位" },
    { term: "Infinite Assault", english: /\bassaults?\b/i, word: "突擊", never: "突襲" },
    { term: "Marketplace", english: /\bmarketplace\b/i, word: "星際市集", never: "集市" },
    { term: "Luck", english: /\bluck\b(?!-based)/i, word: "幸運", never: "運氣" },
    { term: "Busted", english: /\bbusted\b/i, word: "超限", never: "破格" },
    { term: "A craft hat", english: /(?<!Top )\bhats?\b/i, word: "觸發積木", never: "條件" },
    { term: "A Trap going off", english: /\bspr(?:ings?|ung)\b(?! thaw)|\bsets? it off\b/i, word: "發動", never: "觸發" },
    { term: "Format", english: /(?<!unsupported )\bformat\b/i, word: "賽制", never: "模式" },
    { term: "Removal", english: /\bremoval\b/i, word: "解場", never: "清除" },
    { term: "Card details", english: /\bdetails\b(?! the card)/i, word: "詳細資料", never: "詳情" },
    { term: "Find a match", english: /\bfind a match\b/i, word: "尋找對局", never: "對手" },
    { term: "Rated game", english: /\brated (?:games?|puzzles?|battles?)\b/i, word: "計分", never: "排位對局" },
    { term: "Daily challenge", english: /\bdaily challenge\b/i, word: "每日挑戰", never: "每日對局挑戰" },
    { term: "Build a deck", english: /\bbuild a (?:deck|trio)\b|^make a deck$/i, word: "組建", never: "構築" },
    { term: "Radiant copy", english: /\bRadiant copy\b/, word: "光輝複製品", never: "光輝版本" },
    { term: "Cheap", english: /\bcheap\b/i, word: "低消耗", never: "廉價" },
    { term: "Yile", english: /\bYile(?!GPT)/, word: "伊樂", never: "義樂" },
  ])("#9607 $term is one word in every sentence", ({ english, word, never }) => {
    const named = LINES.filter(([key]) => english.test(reads(key).replace(/\{\w+\}/gu, "")));
    expect(named.filter(([, line]) => !line.includes(word) || line.includes(never))).toEqual([]);
  });

  it("#9607 a number named for Credits or a Rare says so, and Duos is a pair of players", () => {
    expect(LINES.filter(([key]) => NUMBER_NAMES.some((one) => one.key === key))).toHaveLength(NUMBER_NAMES.length);
    expect(misnamedNumbers(LINES)).toEqual([]);
    expect(LINES.some(([key]) => /\bDuos\b/u.test(key))).toBe(true);
    expect(misnamedDuos(LINES)).toEqual([]);
    // The wrong word is caught, alone or beside the right one.
    for (const { key, word, never } of NUMBER_NAMES) {
      for (const line of [never, `${word}${never}`]) expect(misnamedNumbers([[key, line]]), key).toEqual([`${key} => ${line}`]);
    }
    const offers = "draw offers are not part of Duos";
    for (const line of ["雙管砲沒有平手提議", "雙人合作沒有雙管砲", "合作沒有平手提議"]) expect(misnamedDuos([[offers, line]])).toEqual([`${offers} => ${line}`]);
    // The card keeps its name wherever a line says it.
    expect(strays([{ said: "Duo", word: "雙管砲" }], OTHER_SENSES, [["Summon a Duo", "召喚一個雙人組"]])).toHaveLength(1);
  });

  it("#9607 Animated is a keyword on a card and a moving picture on a screen", () => {
    // One key in both files: the card's is the keyword, the screen's a level of card art.
    expect(["活化", undefined]).toContain(zhTWCards.sentences["Animated"]);
    expect(["動態", undefined]).toContain(zhTW["Animated"]);
  });
});

/** One line of a card's face with its English: a file holds a line for each (crates/tools/tests/language_data/mod.rs). */
type FaceLine = { readonly at: string; readonly english: string; readonly line: string };

const FACE_LINES: readonly FaceLine[] = Object.entries(zhTWCards.cards).flatMap(([id, words]) => {
  const def = CATALOG[id];
  if (def === undefined) return [];
  return (["base", "radiant"] as const).flatMap((face) => {
    const own = words[face]?.split("\n") ?? [];
    return def[face].text.split("\n").flatMap((english, at) => {
      const line = own[at];
      return line === undefined ? [] : [{ at: `${id} ${face} ${String(at + 1)}`, english, line }];
    });
  });
});

/** Names whose number is a word in Chinese: 五年計畫 and 失衡五排. */
const WORDED_NAMES = /\b5 Year Plan\b|\bUnbalanced 5-Stack\b/gu;

/** The digits a line writes itself, in order of size. `{key|one|many}` prints either noun after its number, and both hold the same ones. */
function digits(text: string): string {
  const written = text.replace(/\{\w+\|([^|{}]*)\|[^{}]*\}/gu, "$1").replace(/\{\w+\}/gu, "");
  return (written.match(/\d+/gu) ?? []).sort().join(" ");
}

/** What a line says when its English does, and only then; `also` is other English that the word may stand for. */
const CARD_WORDS: readonly { readonly english: RegExp; readonly word: RegExp; readonly also?: RegExp }[] = [
  { english: /\brandom(?:ly)?\b/iu, word: /隨機/u },
  { english: /\bRadiants?\b/u, word: /光輝/u },
  { english: /\benem(?:y|ies)\b/iu, word: /敵/u },
  { english: /\bopponents?\b/iu, word: /對手/u, also: /\b(?:they|them|their)\b/iu },
];

/** The faults of `lines` against CARD_WORDS, both ways: a word the English has and the line lacks, or the other way round. */
function wordFaults(lines: readonly FaceLine[]): string[] {
  return lines.flatMap(({ at, english, line }) =>
    CARD_WORDS.filter(({ english: said, word, also }) =>
      word.test(line) ? !said.test(english) && also?.test(english) !== true : said.test(english),
    ).map(({ word }) => `${at}: ${word.source}: ${english} => ${line}`),
  );
}

/** The letters Big5, Taiwan's own encoding, holds: one it lacks is Simplified or a slip. */
const BIG5 = ((): ReadonlySet<string> => {
  const bytes: number[] = [];
  for (let lead = 0xa4; lead <= 0xf9; lead += 1) {
    for (let trail = 0x40; trail <= 0xfe; trail += 1) if (trail <= 0x7e || trail >= 0xa1) bytes.push(lead, trail);
  }
  return new Set(new TextDecoder("big5").decode(new Uint8Array(bytes)));
})();

/** Letters Big5 lacks and Taiwan writes. */
const ALSO_TRADITIONAL: ReadonlySet<string> = new Set(["肽"]);

/** Mainland words, and Simplified ones spelled in letters both scripts have, that Taiwan says another way. */
const MAINLAND = new RegExp(
  "牌庫|亡語|激活|法力值|信息|導彈|激光|模塊|程序|數據|網絡|默認|卡組|視頻|軟件|硬件|菜單|屏幕|用戶(?!端)|鼠標|服務器|內存|質量(?!投射器)|打印|奧術|這里|手里|后場|之后|然后",
  "u",
);

describe("#9608 the cards in Traditional Chinese", () => {
  it("#9608 a Traditional card writes every number its English writes", () => {
    expect(FACE_LINES.filter(({ english, line }) => digits(english.replace(WORDED_NAMES, "")) !== digits(line))).toEqual([]);
  });

  it("#9608 a Traditional card keeps its English's random, Radiant, enemy and opponent", () => {
    expect(wordFaults(FACE_LINES)).toEqual([]);
  });

  it("#9608 no Simplified letter or mainland word stands in a Traditional line", () => {
    const texts = [
      ...LINES,
      ...FACE_LINES.map(({ at, line }) => [at, line] as const),
      ...Object.entries(zhTWCards.cards).flatMap(([id, { name }]) => (name === undefined ? [] : [[id, name] as const])),
    ];
    const foreign = (line: string): boolean =>
      MAINLAND.test(line) || (line.match(/\p{Script=Han}/gu) ?? []).some((letter) => !BIG5.has(letter) && !ALSO_TRADITIONAL.has(letter));
    expect(texts.filter(([, line]) => foreign(line))).toEqual([]);
    expect(["将其洗入你的牌堆", "激活：抽1張牌", "將其洗入你的牌堆"].map(foreign), "the check itself").toEqual([true, true, false]);
  });

  it("#9608 half is not below half, and a lucky roll gives no card Lucky", () => {
    const faults = (lines: readonly FaceLine[]): FaceLine[] =>
      lines.filter(({ english, line }) =>
        // 一半以下 holds the half itself. "random … with Lucky 1" is the roll's luck, where 擁有 and 獲得 say the card's.
        (/\bbelow half\b/iu.test(english) && !(line.includes("低於") && line.includes("一半") && !line.includes("以下"))) ||
        (/(?:擁有|獲得)幸運(?!幣)/u.test(line) && !/\b(?:has|have|gains?|gives?)\b/iu.test(english)),
      );
    expect(faults([...FACE_LINES, ...LINES.map(([key, line]) => ({ at: key, english: key, line }))])).toEqual([]);
    const caught = (english: string, line: string): number => faults([{ at: "", english, line }]).length;
    expect(caught("Heal it below half its Health.", "其生命值一半以下時，為其恢復。")).toBe(1);
    expect(caught("Heal it below half its Health.", "低於其生命值的一半時，為其恢復。")).toBe(0);
    expect(caught("Summon a random one with Lucky 1.", "隨機召喚一個，其擁有幸運1。")).toBe(1);
    expect(caught("Summon a random one with Lucky 1.", "以幸運1隨機召喚一個。")).toBe(0);
  });

  it("#9608 barter is no haggling, a rare card no rarity, the others not every other card, and with is not if", () => {
    const faults = (lines: readonly FaceLine[]): FaceLine[] =>
      lines.filter(({ english, line }) =>
        // The night market's own rows say "Barter {name} for {gain}", 以…換取….
        (/\bbarter\b(?! \{name\})/iu.test(english) && !line.includes("以物易物")) ||
        (/\brare (?:card|one|number|roll)\b/u.test(english) && !line.includes("罕見")) ||
        (/\bthe others cost\b/iu.test(english) && !line.includes("其餘")) ||
        (/若(?:具有|擁有)/u.test(line) && !/\bif\b/iu.test(english)),
      );
    expect(faults([...FACE_LINES, ...LINES.map(([key, line]) => ({ at: key, english: key, line }))])).toEqual([]);
    const caught = (english: string, line: string): number => faults([{ at: "", english, line }]).length;
    expect(caught("You may barter.", "你可以討價還價。")).toBe(1);
    expect(caught("Add a card, a rare one first.", "將一張牌置入你的手牌，稀有的優先。")).toBe(1);
    expect(caught("The others cost (1) less.", "其他牌的消耗減少(1)點。")).toBe(1);
    expect(caught("With Ranged, it can attack once from hand.", "若具有遠程，它可以從手牌攻擊一次。")).toBe(1);
    expect(caught("With Ranged, it can attack once from hand.", "它獲得遠程，且可以從手牌攻擊一次。")).toBe(0);
  });

  it("#9608 a Heroic option is called on its button what its card calls it", () => {
    const wrong = FACE_LINES.flatMap(({ at, english, line }) =>
      (/^Heroic: ([^.]+)\./u.exec(english)?.[1]?.split(/, | or /u) ?? []).flatMap((option) => {
        const button = zhTW[option];
        return button === undefined || line.includes(button) ? [] : [`${at}: ${option} is ${button}: ${line}`];
      }),
    );
    expect(wrong).toEqual([]);
  });

  it("#9608 the checks catch a wrong number and a dropped or added word", () => {
    expect(digits("Add {n|(1) Cost card|(1) Cost cards}. +2/+2")).toBe(digits("將{n}張消耗(1)的牌置入。+2/+2"));
    expect(digits("It costs (0).")).not.toBe(digits("其消耗為(1)。"));
    const faults = (english: string, line: string): number => wordFaults([{ at: "", english, line }]).length;
    expect(faults("Destroy a random enemy Unit.", "摧毀一個隨機敵方單位。")).toBe(0);
    expect(faults("Destroy a random enemy Unit.", "摧毀一個敵方單位。")).toBe(1);
    expect(faults("Destroy an enemy Unit.", "摧毀一個隨機敵方單位。")).toBe(1);
  });
});

describe("#10602 Russian", () => {
  const russian = JSON.parse(readFileSync(join(HERE, "ru.json"), "utf8")) as Dictionary;
  const shared = JSON.parse(
    readFileSync(join(HERE, "..", "..", "..", "..", "crates", "cards", "languages", "ru.json"), "utf8"),
  ) as { sentences: Record<string, string>; cards: Record<string, { name: string; base?: string; radiant?: string }> };
  const written = (entry: Entry): string[] => (typeof entry === "string" ? [entry] : Object.values(entry));
  const lines = (dictionary: Dictionary): Array<[string, string]> =>
    Object.entries(dictionary).flatMap(([key, entry]) => written(entry).map((text): [string, string] => [key, text]));
  /** Each line of each card's faces, its English beside it. One dropped because its English changed is left out (R9599000). */
  const CARD_LINES: Array<[string, string]> = Object.entries(shared.cards).flatMap(([id, said]) =>
    (["base", "radiant"] as const).flatMap((face) => {
      const own = said[face]?.split("\n");
      return own === undefined ? [] : (CATALOG[id]?.[face].text ?? "").split("\n").map((english, at): [string, string] => [english, own[at] ?? ""]);
    }),
  );
  const ALL: Array<[string, string]> = [...lines(russian), ...lines(shared.sentences), ...CARD_LINES];

  it("#10602 Russian counts 1, 2, 5, 21 and 1.5 in their own forms", () => {
    const { minuteSecondText: _clock, friendsOnlineWord: _none, ...others } = countWords;
    const counted: Array<[string, (count: number) => string]> = [
      ...Object.entries(others).flatMap(([name, word]): Array<[string, (count: number) => string]> =>
        word.length === 1 ? [[name, word as (count: number) => string]] : [],
      ),
      ["cardsWord", (n) => countWords.cardsWord(n)],
      ["cardsWord, dotted", (n) => countWords.cardsWord(n, { dot: true })],
      ["pileCountWord", (n) => countWords.pileCountWord("Deck", n)],
      ["pileLabelWord", (n) => countWords.pileLabelWord("Deck", n, undefined)],
      ["turnEndsWord", (n) => countWords.turnEndsWord("you", n)],
      ["reconnectGraceWord", (n) => countWords.reconnectGraceWord("opponent", n)],
      ["plagueCounterWord", (n) => countWords.plagueCounterWord(n, null)],
      ["changedCardsWord", (n) => countWords.changedCardsWord(n, "Alpha")],
      ["daysAndTimeWord", (n) => countWords.daysAndTimeWord(n, "23:59:59")],
    ];
    expect(counted.length).toBeGreaterThan(40);
    // 21 reads as 1 does, 22 as 2 and 25 as 5: a form missing from a plural key shows at 21.
    const wrong = (dictionary: Dictionary): string[] =>
      inLanguage("ru", dictionary, () =>
        counted.flatMap(([name, word]) =>
          [1, 2, 5].every((n) => word(20 + n) === word(n).replace(String(n), String(20 + n))) ? [] : [name],
        ),
      );
    expect(wrong({ ...russian, "{count} cards": "{count} карт" }), "one form alone is caught").toContain("cardsWord");
    expect(wrong(russian)).toEqual([]);
    inLanguage("ru", russian, () => {
      expect([1, 2, 5, 21, 1.5].map((n) => countWords.cardsWord(n))).toEqual(["1 карта", "2 карты", "5 карт", "21 карта", "карт: 1,5"]);
      expect([1, 2, 5, 21].map((n) => countWords.decksWord(n))).toEqual(["1 колода", "2 колоды", "5 колод", "21 колода"]);
    });

    // A counted key whose noun follows its number in one plain string reads wrong at 21 or at 5.
    const french = JSON.parse(readFileSync(join(HERE, "fr.json"), "utf8")) as Dictionary;
    const plain = (dictionary: Dictionary): string[] =>
      Object.entries(dictionary).flatMap(([key, entry]) =>
        typeof french[key] === "object" && typeof entry === "string" && /\{\w+\} (?!из |ед\.|на |в |за )\p{Script=Cyrillic}/u.test(entry)
          ? [key]
          : [],
      );
    expect(plain({ "{count} decks": "{count} колод" })).toEqual(["{count} decks"]);
    expect(plain(russian)).toEqual([]);
    // `{key|one|many}` has two forms, which Russian's three don't fit.
    expect(ALL.filter(([, text]) => /\{\w+\|/u.test(text))).toEqual([]);
  });

  it("#10602 Russian reads one sentence the same in both files", () => {
    // The shared file holds one form, so a counted sentence's `other` is the one both hold.
    const differ = (interfaceWords: Dictionary): string[] =>
      Object.entries(shared.sentences).flatMap(([key, text]) => {
        const entry = interfaceWords[key];
        return entry === undefined || (typeof entry === "string" ? entry : entry.other) === text ? [] : [key];
      });
    expect(Object.keys(shared.sentences).filter((key) => key in russian).length).toBeGreaterThan(900);
    expect(differ({ ...russian, Loss: "Проигрыш?" }), "one that differs is caught").toEqual(["Loss"]);
    expect(differ(russian)).toEqual([]);
  });

  it("#10602 Russian agrees with nothing it cannot know", () => {
    const names = Object.values(shared.cards).map(({ name }) => name);
    const bad = (text: string): boolean =>
      // "у вас" and "у противника" fill `{whose}`, so no possessive stands beside it.
      /(?<!\p{L})(?:ваш\p{L}*|свой|свою|своей|своего) \{whose\}|\{whose\} (?:ваш\p{L}*|свой|свою|своей|своего)(?!\p{L})/iu.test(text) ||
      // A filled type, tag or name arrives in the nominative with a gender nobody knows: no adjective agrees with it.
      /\p{L}(?:ый|ий|ой|ая|яя|ое|ее|ые|ие|ую|юю|ого|его|ому|ему|ым|им|ых|их) \{(?:type|tag|tribe|what|name|card)\}/iu.test(text) ||
      // `radiantName` is one fixed genitive, and the Radiant face is linked by it.
      names.some((name) => text.includes(`Сияющ`) && text.includes(name));
    expect(bad("{whose} ваша колода пуста")).toBe(true);
    expect(bad("Ваш {whose} герой")).toBe(true);
    expect(bad("Следующий {type} стоит меньше")).toBe(true);
    expect(bad("Сияющая {name}")).toBe(true);
    expect(bad("Следующая карта ({type}) стоит меньше")).toBe(false);
    expect(ALL.filter(([, text]) => bad(text))).toEqual([]);
  });

  /** A capital "Вы" stands only where a sentence or a label opens. */
  const capitalYou = (text: string): boolean =>
    [...text.matchAll(/(?<!\p{L})(?:Вы|Вас|Вам|Вами|Ваш\p{L}*)(?!\p{L})/gu)].some(
      (match) => !/(?:^|[.!?…:;]["»”)]?\s+|\n|[«(“"·—/|]\s*)$/u.test(text.slice(0, match.index)),
    );

  /** What a formula of the math cards is written with in every language: functions, differentials and runs of variables. */
  const FORMULA = /(?<![A-Za-z])(?:sin|cos|ln|log|lim|mod|det|dim|trace|Var|Fib|BB|GL|abab|xy|ix|kt|ct|d[Arsxyz])(?![A-Za-z])/gu;

  /** Lines that hold no Russian word on purpose, each with its reason. */
  const ENGLISH: ReadonlySet<string> = new Set([
    // Each language's own name for itself.
    "English",
    // Brands: the game, the studio and its currency, and the ladder's top rank.
    "JackiOh",
    "Jlore",
    "{jlore} Jlore",
    "{price} Jlore",
    "Jlorious",
    "Jlorious #{position}",
    // Set names, which no language translates.
    "Meditative+",
    "Stinkyscape",
    "Stinkyscape+",
    "Stinkyscape++",
    "Vainglorious",
    "Vainglorious+",
    "Jlore Jlards",
    // A matchup's title, and a card tag, a pun and a person's name that the guide keeps in Latin letters.
    "Felinors vs Humans",
    "KY",
    "J-lease",
    "Bobby Barleymow",
  ]);

  it("#10602 Russian says вы in lower case and leaves no line in English", () => {
    expect(capitalYou("Это Ваш ход")).toBe(true);
    expect(capitalYou("Ваш ход. Вы готовы: Вы")).toBe(false);
    expect(ALL.filter(([, text]) => capitalYou(text))).toEqual([]);
    // "ты" is not how the player is spoken to.
    expect(ALL.filter(([, text]) => /(?<!\p{L})(?:ты|тебя|тебе|твой|твоя|твои|твое)(?!\p{L})/iu.test(text))).toEqual([]);
    const english = (dictionary: Dictionary): string[] =>
      Object.entries(dictionary).flatMap(([key, entry]) =>
        written(entry).some((text) => (text === key || !/\p{Script=Cyrillic}/u.test(text)) && /[A-Za-z]{2,}/u.test(text.replace(/\{[^{}]*\}/gu, "").replace(FORMULA, "")))
          ? [key]
          : [],
      );
    expect(english({ "Sign out": "Sign out" })).toEqual(["Sign out"]);
    expect(english({ "∫₀¹ xy dx = ?": "∫₀¹ xy dx = ?", "log in": "log in" })).toEqual(["log in"]);
    const found = [...new Set([...english(russian), ...english(shared.sentences)])];
    expect(found.filter((key) => !ENGLISH.has(key))).toEqual([]);
    expect([...ENGLISH].filter((key) => !found.includes(key)), "a listed line that reads in Russian now").toEqual([]);
  });

  it("#10602 Russian spells neuter всё with ё, apart from the plural все", () => {
    // Where "все" can only be "everything" or agree with a neuter singular.
    const bare = (text: string): boolean =>
      /(?<!\p{L})все(?=,? (?:что|чему)(?!\p{L})| (?:это|поле|здоровье|время|сразу|сложнее|работает|уже куплено|после|на красное|из этого|случайн\p{L}*|\p{L}+(?:ое|ее))(?!\p{L}))/iu.test(
        text,
      );
    expect(bare("Это все, чему вы научились")).toBe(true);
    expect(bare("Вернуть все поле")).toBe(true);
    expect(bare("Все вражеские бойцы и все ее копии")).toBe(false);
    expect(ALL.filter(([, text]) => bare(text))).toEqual([]);
  });

  it("#10602 Russian uses one word for one English term", () => {
    const terms: Array<[RegExp, RegExp]> = [
      [/\bMighty\b/u, /мощн/iu],
      [/\bfeatured pack\b/iu, /избранн/iu],
      [/\bfriend requests?\b/iu, /заяв/iu],
      [/\bWarhero\b/u, /геро\p{L}+ войны/iu],
      [/^First Charge$/u, /рывок/iu],
      [/^Requests?( sent| \(\{count\}\))?$/u, /заяв/iu],
      [/\bset tracks?\b/iu, /дорож/iu],
      [/(?<!\{)\bladder\b/iu, /лестниц/iu],
      [/\bfavorites?\b/iu, /любим/iu],
      [/\bwin rates?\b/iu, /процент\p{L}* побед/iu],
      [/\bProphet Shop\b/u, /магазин\p{L}* пророка/iu],
      [/\bRush battles?\b/u, /гоночн/iu],
      [/\bpatch notes\b/iu, /(?:описани\p{L}*|описании) патч/iu],
      [/\bopening (?:hand|cards)\b/iu, /начальн/iu],
      [/(?<!\{)\bnerf/iu, /нерф/iu],
      [/\bdeck builder\b/iu, /редактор\p{L}* колод/iu],
      [/\bequip/iu, /экипир/iu],
      // A leaderboard is a table: "The boards" is that sense.
      [/(?<!\{)\bboards?\b/iu, /пол[еяюи]|таблиц/iu],
      [/\b(?:un)?locked\b/iu, /блокир/iu],
      [/\bhost of\b|\bask the host\b/iu, /хост/iu],
      [/\benemy's\b/iu, /враг|вражеск/iu],
      [/\bcells?\b/iu, /клет/iu],
      [/\bCN cards\b/u, /«Китай»/u],
      [/\bmodifiers\b/iu, /модификатор/iu],
      // A tavern's or a Unit's tier; the stats tier list ("Tier", "Тир") is another sense.
      [/\bTier \{tier\}|\btier \{tier\}|\bTier \d|\btavern's tier\b|\bto tier\b/iu, /уров/iu],
      [/\baugments?\b/iu, /аугментаци/iu],
      // A game's seed, not a card of that name.
      [/(?<!\{|Munion )\bseed\b/iu, /сид/iu],
      [/\bcontroller'?s?\b/iu, /управляющ/iu],
      [/^Utility$/u, /вспомогательн/iu],
    ];
    const other = (pairs: Array<[string, string]>): string[] =>
      pairs.flatMap(([key, text]) => (terms.some(([english, word]) => english.test(key) && !word.test(text)) ? [key] : []));
    expect(other([["Mighty", "Могучая"]])).toEqual(["Mighty"]);
    expect(other([["Return to controller's hand", "Возвращается в руку хозяина"]])).toHaveLength(1);
    expect(other(ALL)).toEqual([]);
  });

  it("#10602 Russian names no count where an option's English leaves it to the card", () => {
    // `modeText.ts` names no number in these: the card's own may be more than one.
    const open = [
      "You exile the bottom of your deck.",
      "Exile bottom",
      "You discard at random from your hand.",
      "They draw",
      "Your opponent draws.",
      "Your opponent discards at random from their hand.",
      "Draw from your deck.",
      "Gain mana this turn, draw and gain Credits.",
    ];
    const single = (dictionary: Dictionary): string[] =>
      open.filter((key) => /(?<!\p{L})(?:карту|нижнюю)(?!\p{L})/u.test(String(dictionary[key])));
    expect(single({ ...russian, "They draw": "Противник берет карту" })).toEqual(["They draw"]);
    expect(open.filter((key) => russian[key] === undefined)).toEqual([]);
    expect(single(russian)).toEqual([]);
  });

  it("#10602 Russian gives a card its own gains, and declines what a verb takes", () => {
    // An option's "Gain +X" or "Gain “…”" is what the card itself gets, not the player.
    const toPlayer = (pairs: Array<[string, string]>): string[] =>
      pairs.flatMap(([key, text]) => (/^Gain [+“]/u.test(key) && /(?<!\p{L})получите(?!\p{L})/iu.test(text) ? [key] : []));
    expect(toPlayer([["Gain +{armor} Armor", "Получите +{armor} ед. брони"]])).toHaveLength(1);
    expect(toPlayer(ALL)).toEqual([]);
    // So is what a Unit's own text gains: stats or combat keywords, never gold.
    const toUnit = (pairs: Array<[string, string]>): string[] =>
      pairs.flatMap(([key, text]) =>
        /\bgain (?:\+|(?:\d+ )?random combat keywords?)/iu.test(key) && /(?<!\p{L})получите(?!\p{L})/iu.test(text) ? [key] : [],
      );
    expect(toUnit([["Cry: Gain 2 random combat keywords.", "Боевой клич: получите свойства: 2."]])).toHaveLength(1);
    expect(toUnit(ALL)).toEqual([]);
    // A verb's object is accusative, not the genitive plural of a count; a negated "может быть" takes the genitive.
    // The two are one form for a living thing ("добавьте бойцов"), and "копии" takes the genitive.
    const ungrammatical = (text: string): boolean =>
      /(?:Превратите|Пометьте|Добавьте|Раскопайте)(?:(?! копи[юи] )[^.:;])* (?:случайных|разных) (?!(?:\p{L}+[иы]х )*(?:бойцов|дрейков|людей|фелиноров|существ)(?!\p{L}))[^.:;]*: \{/iu.test(
        text,
      ) ||
      // Each noun of a list takes the list's case ("случайные Минералы или ресурсы"), and "копии" the genitive of its own.
      /случайные [^.:;]* или \p{L}+(?:ых|их|ов|ев)(?!\p{L})/iu.test(text) ||
      /копи[юи] (?:Сияния )?случайн(?:ые|ую)(?!\p{L})/iu.test(text) ||
      /не может быть (?:две|три) /u.test(text);
    expect(ungrammatical("Пометьте случайных карт в руке: {steal}")).toBe(true);
    expect(ungrammatical("Раскопайте разных карт из этих: {cards}")).toBe(true);
    expect(ungrammatical("Добавьте в руку случайных бойцов: {units}")).toBe(false);
    expect(ungrammatical("Добавьте в руку случайные Минералы Сияния или ресурсов Сияния: {finds}")).toBe(true);
    expect(ungrammatical("Добавьте в руку копии Сияния случайные карты с кладбища: {n}")).toBe(true);
    expect(ungrammatical("В тройке не может быть две одинаковые колоды.")).toBe(true);
    expect(ALL.filter(([, text]) => ungrammatical(text))).toEqual([]);
  });

  /** The Latin words a Russian line may hold: names, brands, codes and a request's field names. */
  const LATIN: ReadonlySet<string> = new Set([
    "API", "Alpha", "Ardan", "Authenticator", "Authy", "BALTHASAR", "Baptiste", "Baron", "Big", "Billy", "Blackclaw",
    "Blackfeather", "Bot", "Brim", "Buff", "CASPER", "Catherine", "Celeste", "Churnwalker", "Claude", "Cloudflare",
    "Clove", "DC", "DH", "ETHICS", "EX", "Enter", "Felinors", "Fiender", "GIF", "Gary", "Ghostwing", "Glaive",
    "Goetzmann", "Gokugains", "Google", "Grumpjaw", "Humans", "ID", "IN", "Ishtar", "JSON", "JackiOh", "Jafka",
    "JavaScript", "Jazakus", "Jlards", "Jlarna", "Jlockeed", "Jlore", "Jlorious", "Joule", "KY", "Kenny", "Kestrel",
    "Koshka", "Krul", "Kwzka", "Kwzki", "Lance", "Lorelai", "Lyra", "MELCHIOR", "MOUSE", "Malene", "Max",
    "Meditative", "Miho", "Mindustrial", "Mr", "Mrow", "Oomen", "Ozo", "Password", "Petal", "Phinn", "Ping", "Profe",
    "QR", "RR", "Radi", "Ringo", "Roblox", "Robux", "Rona", "SAW", "Scornboi", "Shift", "Shockwave", "Shredder",
    "Silas", "Silly", "Skaarf", "Skye", "Space", "Stinkyscape", "Studios", "Tab", "Taka", "Tatches", "Tempo", "Timmy",
    "Tix", "Tommy", "VG", "Vainglorious", "Vamos", "Vanilla", "Viola", "Vox", "XXX", "Yarma", "Yates", "Yile",
    "YileGPT", "Zoomerbin", "bo", "com", "deckId", "deckIds", "example", "exe", "false", "fender", "gameNo", "iKwzki",
    "iPad", "iPhone", "id", "leanNewest", "lease", "mk", "mode", "name", "null", "portrait", "push", "random",
    "scopes", "stakes", "trioId", "true", "username", "vs", "xxFreshJack",
  ]);

  it("#10603 a Russian card keeps every number its English writes", () => {
    // `{n|(1) Cost Unit|(1) Cost Units}` writes a number in its noun, which the Russian writes outside the braces.
    const spoken = (english: string): string => english.replace(/\{\w+\|[^|{}]*\|([^|{}]*)\}/gu, "$1");
    const lost = (pairs: Array<[string, string]>): string[] =>
      pairs.flatMap(([english, own]) => (writtenNumbers(spoken(english)).sort().join() === writtenNumbers(own).sort().join() ? [] : [english]));
    expect(lost([["Deal 3 damage. Draw 2.", "Нанесите 2 ед. урона. Возьмите 2 карты."]])).toHaveLength(1);
    expect(lost([["Draw {n|(1) Cost Unit|(1) Cost Units}.", "Возьмите бойцов стоимостью (2): {n}."]])).toHaveLength(1);
    expect(CARD_LINES.length).toBeGreaterThan(5000);
    expect(lost(CARD_LINES)).toEqual([]);
  });

  it("#10603 a Russian card says random where its English does, and nowhere else", () => {
    const stray = (pairs: Array<[string, string]>): string[] =>
      pairs.flatMap(([english, own]) => (/\brandom(?:ly)?\b/iu.test(english) === /случайн/iu.test(own) ? [] : [english]));
    expect(stray([["Destroy a random Unit.", "Уничтожьте бойца."]])).toHaveLength(1);
    expect(stray([["Destroy a Unit.", "Уничтожьте случайного бойца."]])).toHaveLength(1);
    expect(stray(CARD_LINES)).toEqual([]);
  });

  it("#10603 a Russian card writes no noun after a filled-in number", () => {
    // "{draw} карт" is wrong at 1 and at 2: the noun goes first, or the number takes "ед.". "Навсегда", "больше" and
    // "всем" agree with no number.
    const noun = (pairs: Array<[string, string]>): string[] =>
      pairs.flatMap(([, own]) => (/\{\w+\} (?!(?:из|ед\.|на|в|во|за|и|или|к|до|с|от|для|по|у|навсегда|больше|всем)(?![а-яё]))[а-яё]/u.test(own) ? [own] : []));
    expect(noun([["Draw {draw}.", "Возьмите {draw} карт."]])).toHaveLength(1);
    expect(noun([["Draw {draw}.", "Возьмите карт: {draw}."]])).toEqual([]);
    expect(noun(CARD_LINES)).toEqual([]);
  });

  it("#10603 a Russian card gives orders in the вы imperative", () => {
    // The infinitive is a button's, and the third person is for what the card itself does.
    const order = /(?:^|[.:;] )(?:Призва|Нанести|Добавить|Взять|Сбросить|Уничтожить|Изгнать|Украсть|Дать|Замешать|Раскопать|Превратить|Призывает|Добавляет|Замешивает)/iu;
    const wrong = (pairs: Array<[string, string]>): string[] => pairs.flatMap(([, own]) => (order.test(own) ? [own] : []));
    expect(wrong([["", "Боевой клич: призвать бойца."], ["", "Добавляет в руку карту."]])).toHaveLength(2);
    expect(wrong([["", "Боевой клич: призовите бойца."]])).toEqual([]);
    expect(wrong(CARD_LINES)).toEqual([]);
  });

  it("#10603 a Russian card speaks of a counted plural in the plural", () => {
    // "случайные Книги: {books}. Она стоит (0)": the pronoun has no noun to stand for, whatever the count.
    const singular = (pairs: Array<[string, string]>): string[] =>
      pairs.flatMap(([, own]) =>
        /(?:карт|карты|Книги|Фрукты|бойцов|Минералы|ресурсы)(?: [^.:;]*)?: \{\w+\}\. (?:Она|Он|Дайте (?:ей|ему)|Наделите (?:ее|его)) /u.test(own) ? [own] : [],
      );
    expect(singular([["", "Добавьте в руку случайные Книги: {books}. Она стоит ({setCost})."], ["", "Призовите случайных бойцов из руки: {units}. Наделите его Сиянием."]])).toHaveLength(2);
    expect(singular([["", "Возьмите карт: {draw}. Они стоят ({setCost})."]])).toEqual([]);
    expect(singular(CARD_LINES)).toEqual([]);
  });

  it("#10603 a Russian card repeats no Cry or Death that has not run yet", () => {
    // A summon runs no Cry, so "повторите" on a Unit the same line just put down promises it twice.
    const twice = (pairs: Array<[string, string]>): string[] =>
      pairs.flatMap(([english, own]) =>
        /\b(?:summon|lay|place|put)\b.*\btrigger\b.*\b(?:Cry|Cries|Death)\b/iu.test(english) && /повторите (?:\p{L}+ )?(?:боев|предсмертн)/iu.test(own) ? [own] : [],
      );
    expect(twice([["Summon a Radi and trigger its Cry.", "Призовите карту «Radi» и повторите ее боевой клич."]])).toHaveLength(1);
    expect(twice([["Trigger a Cry of one of your Units.", "Повторите боевой клич одного из ваших бойцов."]])).toEqual([]);
    expect(twice([...CARD_LINES, ...lines(russian), ...lines(shared.sentences)])).toEqual([]);
  });

  it("#10603 Spell Damage a card other than a Unit gives is the player's", () => {
    // A Unit may hold the keyword itself ("получает"); what a Field Spell or a Spell gains stays with the player.
    const own = (text: string): boolean => /получает Урон от заклинаний/iu.test(text);
    expect(own("Каждый раз, когда гибнет боец, получает Урон от заклинаний +1.")).toBe(true);
    const wrong = Object.entries(shared.cards).flatMap(([id, said]) =>
      CATALOG[id] !== undefined && CATALOG[id].type !== "Unit" && [said.base, said.radiant].some((text) => own(text ?? "")) ? [id] : [],
    );
    expect(wrong).toEqual([]);
  });

  it("#10603 Russian names a card in a sentence as the card names itself", () => {
    // A name of several words only: a name of one word ("Charge", "Drone") is as often a plain word.
    const names = new Map<string, string[]>();
    // "Drone Battleship (Shield Layer)" is the Drone Battleship too. "Call to Chaos" is a tag.
    const whole = (name: string): string => name.replace(/ \([^()]*\)$/u, "");
    for (const [id, { name }] of Object.entries(shared.cards)) {
      const english = CATALOG[id]?.name ?? "";
      for (const [key, own] of new Map([[english, name], [whole(english), whole(name)]])) {
        if (key.includes(" ") && key !== "Call to Chaos") names.set(key, [...(names.get(key) ?? []), own]);
      }
    }
    // A case may change each word's end ("Дрона-перехватчика"), never the words or their order.
    const written = (name: string): RegExp =>
      new RegExp(
        (name.match(/[0-9A-Za-zА-Яа-яЁё]+/gu) ?? [])
          .map((word) => `${/[А-Яа-яЁё]/u.test(word) && word.length > 3 ? word.slice(0, Math.max(2, word.length - 3)) : word}[0-9A-Za-zА-Яа-яЁё]*`)
          .join("[^0-9A-Za-zА-Яа-яЁё]+"),
        "iu",
      );
    const escaped = [...names.keys()].sort((a, b) => b.length - a.length).map((name) => name.replace(/[.*+?^${}()|[\]\\]/gu, "\\$&"));
    const named = new RegExp(`(?<![A-Za-z0-9])(?:${escaped.join("|")})(?=s?(?![A-Za-z0-9]))`, "gu");
    const wrong = (pairs: Array<[string, string]>): string[] =>
      pairs.flatMap(([english, own]) =>
        (english.match(named) ?? []).some((name) => !(names.get(name) ?? []).some((russianName) => written(russianName).test(own))) ? [own] : [],
      );
    expect(
      wrong([
        ["Summon 2 Paragon mk1s.", "Призовите 2 бойцов «Эталон mk1»."],
        ["Resummon all except Felinor Reanimators.", "Призовите всех, кроме бойцов «Реаниматор фелиноров»."],
        ["Summon the Drone Battleship, every part.", "Призовите карту «Линкор дронов» со всеми деталями."],
      ]),
    ).toHaveLength(3);
    expect(wrong([["Friendly Drone: summon a Drone Interceptor", "Дружественный дрон: призвать «Дрона-перехватчика»"]])).toEqual([]);
    expect(wrong([...lines(russian), ...lines(shared.sentences)])).toEqual([]);
  });

  it("#10603 Russian adds an amount of Jade to the counter, and gives no Jade card for it", () => {
    const cards = (pairs: Array<[string, string]>): string[] =>
      pairs.flatMap(([english, own]) => (/(?:\}|\d) Jade(?! \p{Lu})/u.test(english) && /карт\p{L}* «Нефрит|нефрита/iu.test(own) ? [own] : []));
    expect(cards([["Add {count} Jade", "Добавить карты «Нефрит»: {count}"], ["Gain 2 Jade and 50 Credits.", "Получите 2 нефрита и 50 кредитов."]])).toHaveLength(2);
    expect(cards(ALL)).toEqual([]);
  });

  it("#10603 Russian rotates a pile in place and sets a number to its value", () => {
    // "Сдвинуть" moves a pile to another lane, and "измените на 3" reads as a change by 3.
    const wrong = (pairs: Array<[string, string]>): string[] =>
      pairs.flatMap(([english, own]) =>
        (/\brotate this pile\b/iu.test(english) && !/прокрут/iu.test(own)) || (/\bchange\b.*\bto \d/iu.test(english) && /измени\p{L}* [^.]*на \d/iu.test(own)) ? [own] : [],
      );
    expect(wrong([["Rotate this pile and gain Charge", "Сдвинуть эту стопку и получить Рывок"], ["Change a random number on it to 3.", "Измените случайное число на ней на 3."]])).toHaveLength(2);
    expect(wrong(ALL)).toEqual([]);
  });

  it("#10602 Russian leaves no English word inside a Russian line by accident", () => {
    const stray = (pairs: Array<[string, string]>): string[] =>
      pairs.flatMap(([, text]) =>
        /\p{Script=Cyrillic}/u.test(text)
          ? (text.replace(/\{[^{}]*\}/gu, "").replace(FORMULA, "").match(/[A-Za-z]{2,}/gu) ?? []).filter((word) => !LATIN.has(word))
          : [],
      );
    expect(stray([["", "жетонов Warhero"]])).toEqual(["Warhero"]);
    expect([...new Set(stray(ALL))]).toEqual([]);
  });
});

// #9671: Japanese's card file, read line beside English line. A card with no Japanese face, or one dropped because its
// English changed, is left out: no pull request owes one (R9599000).
const jaCards = JSON.parse(readFileSync(join(HERE, "../../../../crates/cards/languages/ja.json"), "utf8")) as {
  readonly sentences: Readonly<Record<string, string>>;
  readonly cards: Readonly<Record<string, { readonly name?: string; readonly base?: string; readonly radiant?: string }>>;
};

type JaLine = { readonly at: string; readonly english: string; readonly japanese: string };

const JA_LINES: readonly JaLine[] = Object.entries(jaCards.cards).flatMap(([id, said]) => {
  const def = CATALOG[id];
  return (["base", "radiant"] as const).flatMap((face) => {
    const text = said[face];
    if (def === undefined || text === undefined) return [];
    const lines = text.split("\n");
    return def[face].text.split("\n").map((english, at) => ({ at: `${id} ${face}`, english, japanese: lines[at] ?? "" }));
  });
});

/** The numbers its English writes, a placeholder's own words among them, that a line has dropped or changed. */
const lostNumbers = ({ english, japanese }: JaLine): string[] => {
  const kept = writtenNumbers(japanese);
  return writtenNumbers(english).filter((number) => !kept.includes(number));
};

/** Whether only one of the two says the pick is random. */
const strayRandom = ({ english, japanese }: JaLine): boolean => /\brandom(?:ly)?\b/i.test(english) !== japanese.includes("ランダム");

/** The endings of です・ます. */
const polite = (japanese: string): boolean => /です|ます|ません|ました|でした|ましょう|ください/.test(japanese);

/** Every Han character Windows' Japanese code page has: a copied Simplified one (发, 弃) is not among them. */
const JAPANESE_HAN: ReadonlySet<string> = (() => {
  const page = new TextDecoder("shift_jis");
  const found = new Set<string>();
  for (let lead = 0x81; lead <= 0xfc; lead += 1) {
    for (let trail = 0x40; trail <= 0xfc; trail += 1) {
      for (const character of page.decode(new Uint8Array([lead, trail]))) if (/\p{Script=Han}/u.test(character)) found.add(character);
    }
  }
  return found;
})();

const notJapanese = (text: string): string[] => [...text].filter((character) => /\p{Script=Han}/u.test(character) && !JAPANESE_HAN.has(character));

describe("#9671 Japanese cards", () => {
  const line = (english: string, japanese: string): JaLine => ({ at: "made-up", english, japanese });

  it("#9671 a Japanese card keeps every number its English writes", () => {
    expect(lostNumbers(line("Deal 3 damage. Draw 2.", "2ダメージを与える。2枚引く。"))).toEqual(["3"]);
    expect(lostNumbers(line("Draw {draw}. It costs (1).", "{draw}枚引く。コストは(1)になる。"))).toEqual([]);
    expect(JA_LINES.length).toBeGreaterThan(1000);
    expect(JA_LINES.filter((said) => lostNumbers(said).length > 0)).toEqual([]);
  });

  it("#9671 a Japanese card says random where its English does, and nowhere else", () => {
    expect(strayRandom(line("Destroy {units|random Unit|random Units}.", "ユニット{units}体を破壊する。"))).toBe(true);
    expect(strayRandom(line("Destroy a Unit.", "ランダムなユニット1体を破壊する。"))).toBe(true);
    expect(strayRandom(line("Destroy a random Unit.", "ランダムなユニット1体を破壊する。"))).toBe(false);
    expect(JA_LINES.filter(strayRandom)).toEqual([]);
  });

  it("#9671 a Japanese card's text is in the plain form", () => {
    expect([polite("1枚引きます。"), polite("このカードは破壊されません。"), polite("1枚引く。")]).toEqual([true, true, false]);
    expect(JA_LINES.filter(({ japanese }) => polite(japanese))).toEqual([]);
  });

  it("#9671 no Japanese card is written with a Simplified character", () => {
    expect(notJapanese("发现一张")).toEqual(["发", "现", "张"]);
    expect(notJapanese("墓地から1枚を発見する。")).toEqual([]);
    const written = [
      ...Object.entries(jaCards.sentences),
      ...Object.entries(jaCards.cards).flatMap(([id, { name, base, radiant }]) => [name, base, radiant].map((text) => [id, text ?? ""] as const)),
    ];
    expect(written.filter(([, text]) => notJapanese(text).length > 0)).toEqual([]);
  });

  it("#9671 a Japanese card says who plays, discards or disenchants where its English says you do", () => {
    const names = (english: string, japanese: string): boolean =>
      !/\b(?:when|whenever|after|once|cards?|units?|spells?) you (?:play|cast|discard|draw|disenchant|launch|trade|summon|set|sell)\b(?! this)/i.test(english) ||
      /自分[がは]/.test(japanese);
    expect(names("When you Disenchant a card, gain 1 Credit.", "カードを分解したとき、クレジットを1獲得する。")).toBe(false);
    expect(names("The first card you play each turn becomes Radiant.", "毎ターン最初にプレイするカードはレディアントになる。")).toBe(false);
    expect(names("When you Disenchant a card, gain 1 Credit.", "自分がカードを分解したとき、クレジットを1獲得する。")).toBe(true);
    expect(JA_LINES.filter(({ english, japanese }) => !names(english, japanese))).toEqual([]);
    expect(Object.entries(jaCards.sentences).filter(([english, japanese]) => !names(english, japanese))).toEqual([]);
  });

  // Each of these four readings was once on a card or in the log, and said something the English does not.
  it("#9671 a Japanese card's unless covers both of its conditions", () => {
    // In "AであるかBでない限り" the negative reaches B alone, so A reads as what the rule asks for.
    const halfNegated = (japanese: string): boolean => /か、[^。\n]*ない限り/.test(japanese);
    expect(halfNegated("生成されたものであるか、発進させた宇宙船が3体に達していない限り、コストは(10)になる。")).toBe(true);
    expect(halfNegated("このカードが生成されたものでない限り、コストが(1)上がる。")).toBe(false);
    expect([...JA_LINES.map(({ japanese }) => japanese), ...Object.values(jaCards.sentences)].filter(halfNegated)).toEqual([]);
  });

  it("#9671 a Japanese short form says the hand is the opponent's where its card does", () => {
    const losesOwner = (whole: string, short: string): boolean => whole.includes("相手の手札") && !/相手|両手札|両デッキ/.test(short);
    expect(losesOwner("相手の手札のユニット1体を魅了する。", "手札のユニットを魅了する。")).toBe(true);
    expect(losesOwner("相手の手札のユニット1体を魅了する。", "相手の手札のユニットを魅了する。")).toBe(false);
    const forms = JSON.parse(readFileSync(join(HERE, "../../../../crates/shared/data/short-forms.json"), "utf8")) as {
      readonly forms: Readonly<Record<string, Readonly<Partial<Record<"base" | "radiant", number | string | { readonly en?: string }>>>>>;
    };
    const pairs = Object.entries(forms.forms).flatMap(([id, faces]) =>
      (["base", "radiant"] as const).flatMap((face) => {
        const form = faces[face];
        const short = typeof form === "object" && form.en !== undefined ? jaCards.sentences[form.en] : undefined;
        const whole = jaCards.cards[id]?.[face];
        return short === undefined || whole === undefined ? [] : [{ at: `${id} ${face}`, whole, short }];
      }),
    );
    expect(pairs.length).toBeGreaterThan(100);
    expect(pairs.filter(({ whole, short }) => losesOwner(whole, short))).toEqual([]);
  });

  it("#9671 Japanese says the letters are those of a card's English name, and that static is electric", () => {
    const wrong = (english: string, japanese: string): boolean =>
      (/M, O, U, S and E|letter of MOUSE/.test(english) && !japanese.includes("英語")) || (/\bStatic\b/.test(english) && !japanese.includes("静電気"));
    expect(wrong("Exile a permanent with M, O, U, S and E in its name.", "名前にM、O、U、S、Eを含む場のカード1枚を除外する。")).toBe(true);
    expect(wrong("Static Lullaby", "静寂の子守唄")).toBe(true);
    expect(wrong("Static Lullaby", "静電気の子守唄")).toBe(false);
    const screens = JSON.parse(readFileSync(join(HERE, "ja.json"), "utf8")) as Readonly<Record<string, unknown>>;
    const said = [
      ...JA_LINES.map(({ english, japanese }) => [english, japanese] as const),
      ...Object.entries(jaCards.sentences),
      ...Object.entries(jaCards.cards).map(([id, { name }]) => [CATALOG[id]?.name ?? "", name ?? ""] as const),
      ...Object.entries(screens).map(([english, japanese]) => [english, JSON.stringify(japanese)] as const),
    ];
    expect(said.filter(([english]) => /M, O, U, S and E|letter of MOUSE/.test(english)).length).toBeGreaterThan(4);
    expect(said.filter(([english, japanese]) => wrong(english, japanese))).toEqual([]);
  });

  it("#9671 Japanese says Ranged is given and Burn is damage dealt", () => {
    const said = Object.entries(jaCards.sentences);
    const ranged = said.filter(([english]) => english.includes("With Ranged, it can attack once from hand"));
    expect(ranged.filter(([, japanese]) => !japanese.includes("遠距離を得て"))).toEqual([]);
    const burn = said.filter(([english]) => english.includes("more damage after its side's next attack"));
    // 自分側 is the reader's side, and the burning Unit may be the opponent's.
    expect(burn.filter(([, japanese]) => !japanese.includes("{value}ダメージを受ける") || japanese.includes("自分側"))).toEqual([]);
  });

  it("#9671 Japanese gives a summoned or changed card its keyword, and does not pick among cards that have it", () => {
    const gives = /\brandom\b[^.;\n]*(?:that can't attack|with Fragile|with Cast on draw|that keeps this text)/;
    // A modifier standing before ランダムな narrows the pool.
    const filters = (english: string, japanese: string): boolean =>
      gives.test(english) && /(?:攻撃できない|攻撃不可を持つ|脆弱を持つ|「ドロー時に使用」を持つ|テキストを保つ)[^。；\n]*ランダム/.test(japanese);
    const golem = "After this attacks, summon a random Mindustrial card that can't attack.";
    expect(filters(golem, "このカードが攻撃した後、攻撃できないランダムなマインダストリアルカード1枚を召喚する。")).toBe(true);
    expect(filters(golem, "このカードが攻撃した後、ランダムなマインダストリアルカード1枚を召喚し、攻撃不可を与える。")).toBe(false);
    expect(JA_LINES.filter(({ english }) => gives.test(english)).length).toBeGreaterThan(4);
    expect(JA_LINES.filter(({ english, japanese }) => filters(english, japanese))).toEqual([]);
  });

  it("#9671 a Japanese card summons a permanent that is not on a board yet, and gives Lucky to the player", () => {
    const wrong = (english: string, japanese: string): boolean =>
      (/\brandom [^.;\n]*permanents?\b/i.test(english) && /の場のカード[^、。；\n]{0,8}を召喚/.test(japanese)) ||
      (/your side gains Lucky/.test(english) && /自分(?:の場|側)は/.test(japanese));
    expect(wrong("Summon 3 random Training Grounds permanents.", "ランダムな修練場の場のカード3枚を召喚する。")).toBe(true);
    expect(wrong("Summon 3 random Training Grounds permanents.", "場に残るランダムな修練場カード3枚を召喚する。")).toBe(false);
    expect(wrong("Your side: your side gains Lucky +1.", "自分の場は幸運+1を得る。")).toBe(true);
    const said = [...JA_LINES.map(({ english, japanese }) => [english, japanese] as const), ...Object.entries(jaCards.sentences)];
    expect(said.filter(([english, japanese]) => wrong(english, japanese))).toEqual([]);
  });

  it("#9671 a Japanese card says whose next turn brings or takes mana", () => {
    const unnamed = (japanese: string): boolean => /(?<!相手は)次のターン(?:に|、)マナを/.test(japanese);
    expect(unnamed("2枚引く。次のターン、マナを2獲得する。")).toBe(true);
    expect([unnamed("次の自分のターン、マナを2獲得する。"), unnamed("相手は次のターン、マナを2失う。")]).toEqual([false, false]);
    expect(JA_LINES.filter(({ japanese }) => unnamed(japanese))).toEqual([]);
  });

  it("#9671 Japanese credits the Bot Loser only with a kill across from it", () => {
    const credited = Object.entries(jaCards.sentences).filter(([english]) => english.includes("A kill across from your Bot Loser is its kill."));
    expect(credited.filter(([, japanese]) => !japanese.includes("自分のボットの負け犬の正面の敵を破壊した場合"))).toEqual([]);
  });

  // Each reading here was once on a card, a prompt or a label, and changed who, when or how often.
  const misreadings: readonly { readonly what: string; readonly english: RegExp; readonly wrong: RegExp; readonly bad: string; readonly good: string }[] = [
    {
      what: "a summoned Unit's Cry triggers, not triggers again",
      english: /\b(?:summon|lay)\b[^;]*\btrigger(?:ing)?\b[^.;]*\bCr(?:y|ies)\b/i,
      wrong: /再発動/,
      bad: "ラディ1体を召喚し、その雄叫びを再発動する。",
      good: "ラディ1体を召喚し、その雄叫びを発動する。",
    },
    {
      what: "a card cast for the opponent is cast by them, not for their good",
      english: /\bcast\b[^.;]*\bfor your opponent\b(?!'s)/i,
      wrong: /相手のために/,
      bad: "相手のために寒波を使う",
      good: "相手に寒波を使わせる",
    },
    {
      what: "a choice that waits waits for either option",
      english: /^Choose one(?:, in|: in) \{turns/,
      wrong: /：\{turns\}ターン後/,
      bad: "選択：{turns}ターン後、ダメージを与える；または1枚引く。",
      good: "選択（効果は{turns}ターン後に発生する）：ダメージを与える；または1枚引く。",
    },
    {
      what: "each of several attacks picks its own random enemy",
      english: /\battacks a random enemy \{attacks/,
      wrong: /1体を\{attacks\}回攻撃/,
      bad: "それがランダムな敵1体を{attacks}回攻撃する。",
      good: "それが{attacks}回攻撃する（対象は毎回ランダムな敵1体）。",
    },
    {
      what: "one keyword is discovered for all your Units",
      english: /\bDiscover a combat keyword for each of your Units/,
      wrong: /ユニットごとに/,
      bad: "自分のユニットごとに戦闘キーワードを発見する",
      good: "自分の各ユニットに与える戦闘キーワードを1つ発見する",
    },
    {
      what: "a number of deaths counts Units, not Death effects",
      english: /^number: deaths$/,
      wrong: /断末魔/,
      bad: "断末魔の数",
      good: "破壊されたユニットの数",
    },
    {
      what: "the cards you played last turn are those of your own last turn",
      english: /\byou played last turn\b/,
      wrong: /前のターンに自分/,
      bad: "前のターンに自分がプレイしたカード1枚につき",
      good: "前の自分のターンに自分がプレイしたカード1枚につき",
    },
    {
      what: "a signed change of stats is a change, not the new total",
      english: /^(?:\{target\} got \{attack\}\/\{health\}|Your Units have \{amount\} Attack)$/,
      wrong: /になった|攻撃力は/,
      bad: "{target}は{attack}/{health}になった",
      good: "{target}は{attack}/{health}を受けた",
    },
    {
      what: "a roll for how many Units are reached counts Units",
      english: /^Reach \{count\}$/,
      wrong: /^(?!.*ユニット\{count\}体)/,
      bad: "{count}になる",
      good: "ユニット{count}体に及ぶ",
    },
    {
      what: "Mind Games' number is the cost of its Fortify Mind, not of a Buff",
      english: /^number: fortify cost$/,
      wrong: /^強化/,
      bad: "強化コスト",
      good: "精神の強化のコスト",
    },
    {
      what: "a number of cards is not called by a keyword's bare name",
      english: /^number: (?:stacks|nerf|flashback)$/,
      wrong: /^(?:重ね置き|弱体化|フラッシュバック)$/,
      bad: "重ね置き",
      good: "加える枚数",
    },
    {
      what: "Joule's Armor is against near lanes, not in melee",
      english: /^number: near armor$/,
      wrong: /近接/,
      bad: "近接時の装甲",
      good: "近くのレーンに対する装甲",
    },
    {
      what: "a low hero's damage is not called buffed",
      english: /^number: empowered$/,
      wrong: /強化/,
      bad: "強化後",
      good: "低体力時のダメージ",
    },
  ];
  it.each(misreadings)("#9671 in Japanese, $what", ({ english, wrong, bad, good }) => {
    expect([wrong.test(bad), wrong.test(good)]).toEqual([true, false]);
    const screens = JSON.parse(readFileSync(join(HERE, "ja.json"), "utf8")) as Readonly<Record<string, unknown>>;
    const said = [
      ...JA_LINES.map((line) => [line.english, line.japanese] as const),
      ...Object.entries(jaCards.sentences),
      ...Object.entries(screens).map(([key, japanese]) => [key, JSON.stringify(japanese)] as const),
    ].filter(([key]) => english.test(key));
    expect(said.length).toBeGreaterThan(0);
    expect(said.filter(([, japanese]) => wrong.test(japanese))).toEqual([]);
  });

  it("#9671 a Japanese name keeps the sense its card's art and voice give it", () => {
    const misread: Readonly<Record<string, string>> = {
      "The Conductor": "指揮者", // of a train, not of an orchestra
      "New Wraps": "包み紙", // a mummy's bandages, not wrapping paper
      "Field of Dreams": "球場", // a meadow, not a ballpark
      "KY's Last Exam": "期末", // the last ever, not the end of term's
      "Hive Ganger": "ごろつき", // a work gang's foreman, not a thug
      Padding: "水増し", // a cushion, not inflated figures
    };
    const names = Object.entries(jaCards.cards).map(([id, { name }]) => [CATALOG[id]?.name ?? "", name ?? ""] as const);
    expect(names.filter(([english]) => english in misread).length).toBeGreaterThan(0);
    expect(names.filter(([english, japanese]) => misread[english] !== undefined && japanese.includes(misread[english]))).toEqual([]);
  });
});

describe("#10851 a step back is not the word for leaving", () => {
  it("#10851 a step back is not the word for leaving, in every language", () => {
    const files = readdirSync(HERE).filter((name) => name.endsWith(".json"));
    expect(files.length).toBeGreaterThan(9);
    for (const name of files) {
      const words = JSON.parse(readFileSync(join(HERE, name), "utf8")) as Readonly<Record<string, string>>;
      expect(words["Previous"], name).toBeTruthy();
      expect(words["Next"], name).toBeTruthy();
      expect(words["Previous"], name).not.toBe(words["Back"]);
    }
  });
});
