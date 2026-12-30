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
    expect(only("{count|lá|các lá}", "vi")).toEqual(["{count} cards: vi has one form, so write a plain {key}"]);
    expect(only("{count|carta|cartas}")).toEqual([]);
    const spaced = (key: string, text: string): string[] => faults("vi", { [key]: text });
    expect(spaced(" of ", "trên ")).toEqual([' of : "other" lost a space at its edge']);
    expect(spaced("Quest: ", "Nhiệm Vụ:")).toEqual(['Quest: : "other" lost a space at its edge']);
    expect(spaced("Quest: ", "任務：")).toEqual([]);
  });
});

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
];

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
