// R711000: client-wide internationalisation (#711).

import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { createElement } from "react";
import { cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import ts from "typescript";

import { CATALOG } from "@jackioh/cards";
import { SERIES_WINS_NEEDED } from "@jackioh/server-config";
import { SHIPPED_SETS } from "@jackioh/shared";
import { faceModel } from "../cards/model.ts";
import { drawnName } from "../cards/chinese.ts";
import { CardDetail } from "../cards/inspect/CardDetail.tsx";
import { LINE_LABELS } from "../cards/inspect/VoicePreview.tsx";
import { conquestText } from "../routes/conquestCopy.ts";
import { AUTH_MESSAGES, AUTH_NOTICES } from "../net/auth.ts";
import { MODE_LABEL } from "../net/liveGame.ts";
import { Flavour, showsEasterEgg } from "../cards/inspect/Flavour.tsx";
import { ANOMALIES } from "../cards/anomalies.ts";
import { DEFAULT_ORDER } from "../cards/inspect/CardList.tsx";
import { MARK_WORDS, UNKNOWN_MARK_WORDS } from "../cards/marks.ts";
import { CARD_SETTINGS_FIELDS } from "../cards/settings.ts";
import { ACTION_UNCONFIRMED_ERROR, SOCKET_REFUSED_ERROR, NOT_CONNECTED_ERROR } from "../game/net.ts";
import { DRAW_TEXT } from "../game/DrawOffer.tsx";
import { HAND_EMPTY_TEXT } from "../game/placeWords.ts";
import { MODE_TEXT, RADIANT_MODE_TEXT, modeText } from "../game/modeText.ts";
import { BOARD_NAMES_OPTIONS } from "../settings/controls.tsx";
import { SETTINGS_SLOTS } from "../settings/slots.ts";
import { STALE_CATALOG_KEPT_MESSAGE, STALE_CATALOG_MESSAGE } from "../game/deckbuilder/sync.ts";
import { assaultContent } from "../wasm/index.ts";
import { JLARDS_TIER_TAGLINE } from "../jlards/JlardsSetup.tsx";
import { SHOP_GROUPS } from "../jlards/Shop.tsx";
import { bgContent } from "../battlegrounds/content.ts";
import { withoutAdded } from "../battlegrounds/face.ts";
import { COSMETIC_NAMES } from "../wire/generated/cosmeticNames.ts";
import { COSMETICS } from "../wire/generated/cosmetics.ts";
import chineseJson from "../../../../crates/cards/chinese.json";
import chineseTerms from "../../../../crates/cards/chinese-terms.json";
import hallOfFame from "../../../../crates/run/src/puzzle/hall_of_fame.json";
import chaosNames from "../../../../crates/shared/data/chaos-names.json";
import {
  SEEN_TRANSLATIONS_MAX,
  formatDateTime,
  formatDay,
  formatList,
  formatMonthName,
  formatNumber,
  formatSeconds,
  LOCALES,
  LOCALE_LOAD_TIMEOUT_MS,
  LOCALE_STORAGE_KEY,
  LOCALE_VISITS_STORAGE_KEY,
  SHOWN_LOCALES,
  bestLocale,
  getLocale,
  getLocaleSwitch,
  initLocale,
  isLocaleUnsaved,
  nameCollator,
  parseLocale,
  resetLocale,
  resetLocaleForTests,
  retryLocalePersist,
  seenTranslationCountForTests,
  sentenceGap,
  setLocale,
  setLocaleForTests,
  subscribeLocale,
  t,
  words,
} from "./i18n.ts";
import LanguageButton from "./LanguageButton.tsx";
import type { Dictionary, Locale } from "./i18n.ts";
import zhCN from "./zh-CN.json";
import { files } from "../test/sourceFiles.ts";

const SRC = join(dirname(fileURLToPath(import.meta.url)), "..");

/**
 * What a seat of Battlegrounds can be refused with, read from the crate's sources: each string literal there that is a
 * sentence, a value in it named as `format!` names it (`{}` takes the name its entry gives).
 */
function battlegroundsRefusals(): string[] {
  const crate = join(SRC, "../../../crates/run/src/battlegrounds");
  // The setup's own (a bad lobby, seat or strength) and a fold's step number reach a host, never a player.
  const HOSTS = /^(?:A lobby has|There is no such seat|There is no bot strength|step )/u;
  const values: Record<string, string> = { "Your next tier is {}.": "tier", "You can use your hero power again on round {}.": "round" };
  return ["shop.rs", "offers.rs", "lobby.rs"].flatMap((file) => {
    const lines = readFileSync(join(crate, file), "utf8").split("\n");
    const code = lines.filter((line) => !line.trimStart().startsWith("//")).join("\n");
    return [...code.matchAll(/"((?:[^"\\\n]|\\.)*)"/gu)]
      .map((found) => found[1] ?? "")
      .filter((text) => text.includes(" ") && text.endsWith(".") && !HOSTS.test(text))
      .map((text) => text.replace("{}", `{${values[text] ?? "name"}}`).replaceAll(":?}", "}"));
  });
}

/** Every non-test source under `dir`: no `*.test.ts(x)`, no `test/` folder, no `wire/generated/`. */
function sources(dir: string): string[] {
  const options = { excludeTests: true, excludeWireGenerated: true };
  return files(dir, ".ts", options).concat(files(dir, ".tsx", options));
}

function literals(node: ts.Expression): (ts.StringLiteral | ts.NoSubstitutionTemplateLiteral)[] {
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return [node];
  if (ts.isParenthesizedExpression(node)) return literals(node.expression);
  if (ts.isConditionalExpression(node)) return [...literals(node.whenTrue), ...literals(node.whenFalse)];
  if (ts.isBinaryExpression(node) && (node.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken || node.operatorToken.kind === ts.SyntaxKind.BarBarToken)) {
    return [...literals(node.left), ...literals(node.right)];
  }
  return [];
}

function sentencesIn(path: string, text: string): { at: string; key: string }[] {
  // Neither doc comments (the walk never enters one) nor parent pointers (it goes down only, and `getStart` is
  // handed the file): the same calls, parsed in less time.
  const options = { languageVersion: ts.ScriptTarget.Latest, jsDocParsingMode: ts.JSDocParsingMode.ParseNone };
  const file = ts.createSourceFile(path, text, options, false, path.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  const out: { at: string; key: string }[] = [];
  const visit = (node: ts.Node): void => {
    // `t()` takes one sentence, `together()` nothing but sentences.
    const caller = ts.isCallExpression(node) && ts.isIdentifier(node.expression) ? node.expression.text : "";
    if (ts.isCallExpression(node) && (caller === "t" || caller === "together")) {
      for (const literal of (caller === "t" ? node.arguments.slice(0, 1) : [...node.arguments]).flatMap(literals)) {
        // The empty string reads the same in every language, so a `??`/`||` fallback of nothing needs no entry.
        if (literal.text.length === 0) continue;
        const line = file.getLineAndCharacterOfPosition(literal.getStart(file)).line + 1;
        out.push({ at: `${relative(SRC, path)}:${String(line)}`, key: literal.text });
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return out;
}

function untranslated(sentences: readonly { at: string; key: string }[]): string[] {
  return sentences.filter(({ key }) => !Object.hasOwn(zhCN, key)).map(({ at, key }) => `${at}: ${JSON.stringify(key)}`);
}

type SocketSentence = { at: string; name: string; key: string };

function parsed(path: string, text: string): ts.SourceFile {
  // Neither doc comments (the walk never enters one) nor parent pointers (it goes down only, and `getStart` is
  // handed the file): the same calls, parsed in less time.
  const options = { languageVersion: ts.ScriptTarget.Latest, jsDocParsingMode: ts.JSDocParsingMode.ParseNone };
  return ts.createSourceFile(path, text, options, false, path.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
}

/** What the file's own top-level `const NAME = …` holds; an import has no line here, so it is not followed. */
function constantIn(file: ts.SourceFile, name: string): ts.Expression | undefined {
  return file.statements
    .flatMap((statement) =>
      ts.isVariableStatement(statement) && (statement.declarationList.flags & ts.NodeFlags.Const) !== 0 ? [...statement.declarationList.declarations] : [],
    )
    .find((declaration) => ts.isIdentifier(declaration.name) && declaration.name.text === name)?.initializer;
}

/** The literals an expression writes, or those of the constant it names, each at the line a reword would edit. */
function socketSentences(file: ts.SourceFile, name: string, value: ts.Expression): SocketSentence[] {
  const written = ts.isIdentifier(value) ? constantIn(file, value.text) : value;
  return (written === undefined ? [] : literals(written)).map((literal) => {
    const line = file.getLineAndCharacterOfPosition(literal.getStart(file)).line + 1;
    return { at: `${relative(SRC, file.fileName)}:${String(line)}`, name, key: literal.text };
  });
}

/** Each sentence of the object literal a socket client is given as `words`, read from its source with its `file:line`. */
function socketWordsIn(path: string, text: string): SocketSentence[] {
  const file = parsed(path, text);
  const out: SocketSentence[] = [];
  const visit = (node: ts.Node): void => {
    // `words: { signedOut: "…", refused: SOME_CONSTANT }`: the socket's own sentences, which reach `t()` through a variable.
    if (ts.isPropertyAssignment(node) && ts.isIdentifier(node.name) && node.name.text === "words" && ts.isObjectLiteralExpression(node.initializer)) {
      for (const prop of node.initializer.properties) {
        if (!ts.isPropertyAssignment(prop) || (!ts.isIdentifier(prop.name) && !ts.isStringLiteral(prop.name))) continue;
        out.push(...socketSentences(file, prop.name.text, prop.initializer));
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return out;
}

/** Every `label: "…"` of the engine's Call to Chaos clauses, bar those built with `format!` (out of reach). */
function chaosLabels(): string[] {
  const dir = join(SRC, "../../../crates/engine/src/subsystems");
  return readdirSync(dir)
    .filter((name) => /^call_to_chaos.*\.rs$/u.test(name))
    .flatMap((name) => [...readFileSync(join(dir, name), "utf8").matchAll(/label: "((?:[^"\\]|\\.)*)"/gu)].map((m) => m[1] ?? ""))
    .filter((label) => !label.includes("{"));
}

/** The literal labels of the engine's modifier badges (`modifier_label` in `view_for.rs`), bar `format!` ones. */
function modifierLabels(): string[] {
  const source = readFileSync(join(SRC, "../../../crates/engine/src/view_for.rs"), "utf8");
  const from = source.indexOf("fn modifier_label(");
  const body = source.slice(from, source.indexOf("fn modifier_views(", from));
  return [...body.matchAll(/"((?:[^"\\]|\\.)*)"\.to_string\(\)/gu)].map((m) => (m[1] ?? "").replaceAll('\\"', '"')).filter((label) => !label.includes("{"));
}

function rustFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return rustFiles(path);
    return name.endsWith(".rs") ? [path] : [];
  });
}

const PROMPT_LITERAL =
  /(?:"prompt"\s*:|\bprompt\s*:|\blet\s+prompt\s*=|\b\w*PROMPT\w*\s*:\s*&str\s*=)\s*(?:Some\()?(?:if\b[^{"]*\{\s*"((?:[^"\\]|\\.)*)"\s*\}\s*else\s*\{\s*"((?:[^"\\]|\\.)*)"\s*\}|"((?:[^"\\]|\\.)*)")/gu;

/** The literal prompt titles a card script or an engine effect opens, as file and `prompt`; `format!`, helper-passed or tabled ones are out of reach. */
function promptLiterals(): { at: string; prompt: string }[] {
  const root = join(SRC, "../../..");
  const found = new Map<string, { at: string; prompt: string }>();
  for (const path of [...rustFiles(join(root, "crates/cards/src/scripts")), ...rustFiles(join(root, "crates/engine/src/effects"))]) {
    const text = readFileSync(path, "utf8");
    const cut = text.indexOf("#[cfg(test)]");
    for (const m of (cut < 0 ? text : text.slice(0, cut)).matchAll(PROMPT_LITERAL)) {
      for (const raw of [m[1], m[2], m[3]]) {
        if (raw === undefined) continue;
        const prompt = raw.replaceAll('\\"', '"');
        if (prompt.includes("{")) continue;
        const at = relative(root, path);
        found.set(`${at}\0${prompt}`, { at, prompt });
      }
    }
  }
  return [...found.values()];
}

/** The longest `{name}` dictionary key the sentence matches: a diagnostic for the failure message only, not `t()`'s matcher. */
function catchingKey(sentence: string): string {
  let best = "(no key)";
  for (const key of Object.keys(zhCN)) {
    const pieces = key.split(/\{\w+\}/u);
    if (pieces.length < 2) continue;
    let at = 0;
    const holds = pieces.every((piece, i) => {
      const found = sentence.indexOf(piece, at);
      if (found < 0 || (i === 0 && found !== 0)) return false;
      at = found + piece.length;
      return true;
    });
    if (holds && sentence.endsWith(pieces.at(-1) ?? "") && key.length > (best === "(no key)" ? 0 : best.length)) best = key;
  }
  return best;
}

const HAN = /\p{Script=Han}/u;
const ENGLISH_RUN = /\b[A-Za-z]+\s[A-Za-z]+\b/u;

describe("R711000 internationalisation and reader language", () => {
  beforeEach(() => {
    resetLocaleForTests();
  });

  afterEach(() => {
    cleanup();
    resetLocaleForTests();
  });

  it("R711000 t() translates with fallback, parameter interpolation, and plural selection", async () => {
    expect(getLocale()).toBe("en");
    expect(t("Your turn")).toBe("Your turn");
    expect(t("Looking for a {mode} opponent…", { mode: "Best of 1" })).toBe("Looking for a Best of 1 opponent…");
    expect(t("An untranslated engine sentence")).toBe("An untranslated engine sentence");
    expect(t("Hello {name}!", { name: "Player" })).toBe("Hello Player!");
    expect(conquestText("winsNeeded")).toBe(
      `Win a game with each of your ${String(SERIES_WINS_NEEDED)} decks to take the series (first to ${String(SERIES_WINS_NEEDED)} wins).`,
    );

    expect(t("The English text governs.")).toBe("The English text governs.");
    // An English day is the browser's own medium date, of the calendar day itself (UTC).
    const englishDay = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeZone: "UTC" }).format(Date.UTC(2026, 9, 10));
    expect(englishDay).not.toBe("2026-10-10");
    expect(formatDay("2026-10-10")).toBe(englishDay);
    // English writes numbers and moments as the bare toLocaleString() did: the browser's way.
    expect(formatNumber(1234)).toBe((1234).toLocaleString());
    // The clock is never grouped (the match ceiling is 7200s).
    expect(formatSeconds(5)).toBe("5s");
    expect(formatSeconds(7200)).toBe("7200s");
    expect(formatDateTime(1900000000000)).toBe(new Date(1900000000000).toLocaleString());

    await setLocale("zh-CN");
    expect(getLocale()).toBe("zh-CN");
    expect(t("Your turn")).toBe("你的回合");
    expect(t("Looking for a {mode} opponent…", { mode: "单局" })).toBe("正在寻找单局对手…");
    expect(t("An untranslated engine sentence")).toBe("An untranslated engine sentence");
    expect(t("Hello {name}!", { name: "Player" })).toBe("Hello Player!");
    expect(conquestText("winsNeeded")).toBe(
      `用你的 ${String(SERIES_WINS_NEEDED)} 套卡组各赢一局即可拿下系列赛（先拿到 ${String(SERIES_WINS_NEEDED)} 场胜利者获胜）。`,
    );
    // A finished sentence from the engine or the server matches the key its values were filled into
    expect(t("Your decks didn't load: offline")).toBe("无法加载卡组：offline");
    // ...and a token in parentheses matches only what stands inside them ("({cost}) Cost")
    expect(t("(3) Cost")).toBe("(3)费");
    // ...and the values it holds are looked up in turn, as the engine nests its sentences
    expect(t("Your cards cost 2 less (next turn)")).toBe("你的牌的法力值消耗减少2点（下回合）");
    // ...but a key with fewer than two words of its own ("{n} cards") never half-translates a sentence
    expect(t("Juggle 2 cards")).toBe("Juggle 2 cards");
    const plural = { one: "{count} card", other: "{count} cards" };
    expect(words(plural, "en", { count: 1 })).toBe("{count} card");
    expect(words(plural, "en", { count: 2 })).toBe("{count} cards");
    expect(words(plural, "zh-CN", { count: 1 })).toBe("{count} cards");
    expect(t("The English text governs.")).toBe("以英文版本为准。");
    expect(formatDay("2026-10-10")).toBe("2026年10月10日");
    expect(formatNumber(1234)).toBe("1,234");
    expect(formatSeconds(7200)).toBe("7200秒");
    expect(formatDateTime(1900000000000)).toBe(new Date(1900000000000).toLocaleString("zh-CN"));
  });

  it("#7641 the translation memo caps at SEEN_TRANSLATIONS_MAX and evicts the oldest first", async () => {
    await setLocale("zh-CN");
    const total = SEEN_TRANSLATIONS_MAX + 10;
    for (let n = 0; n < total; n += 1) {
      const sentence = `Untranslated overflow sentence ${String(n)}`;
      expect(t(sentence)).toBe(sentence);
    }
    expect(seenTranslationCountForTests()).toBe(SEEN_TRANSLATIONS_MAX);
    const hot = `Untranslated overflow sentence ${String(total - 1)}`;
    expect(t(hot)).toBe(hot);
    expect(seenTranslationCountForTests()).toBe(SEEN_TRANSLATIONS_MAX);
    // ...and an evicted entry recomputes the identical string, still capped.
    const evicted = "Untranslated overflow sentence 0";
    expect(t(evicted)).toBe(evicted);
    expect(seenTranslationCountForTests()).toBe(SEEN_TRANSLATIONS_MAX);
    expect(t("Your turn")).toBe("你的回合");
    expect(t("Your decks didn't load: offline")).toBe("无法加载卡组：offline");
    expect(seenTranslationCountForTests()).toBe(SEEN_TRANSLATIONS_MAX);
  });

  it("R711000 numbers, clocks and moments share one locale rule", async () => {
    // Formatted-string assertions cannot pin this rule: under the English-default locale of the
    // test environment `new Intl.NumberFormat(undefined, …)` and `new Intl.NumberFormat("en", …)`
    // print alike, so this watches the locale argument each helper hands over instead.
    const RealNumberFormat = Intl.NumberFormat;
    const numberTags: Intl.LocalesArgument[] = [];
    class RecordingNumberFormat extends RealNumberFormat {
      constructor(locales?: Intl.LocalesArgument, options?: Intl.NumberFormatOptions) {
        super(locales, options);
        numberTags.push(locales);
      }
    }
    Object.defineProperty(Intl, "NumberFormat", { value: RecordingNumberFormat, configurable: true, writable: true });
    const RealDateTimeFormat = Intl.DateTimeFormat;
    const dateTags: Intl.LocalesArgument[] = [];
    const dateZones: (string | undefined)[] = [];
    class RecordingDateTimeFormat extends RealDateTimeFormat {
      constructor(locales?: Intl.LocalesArgument, options?: Intl.DateTimeFormatOptions) {
        super(locales, options);
        dateTags.push(locales);
        dateZones.push(options?.timeZone);
      }
    }
    Object.defineProperty(Intl, "DateTimeFormat", { value: RecordingDateTimeFormat, configurable: true, writable: true });
    try {
      formatNumber(1234);
      formatSeconds(5);
      formatDateTime(1900000000000);
      expect(numberTags).toEqual([undefined, undefined]);
      expect(dateTags).toEqual([undefined]);
      // A day goes by the same rule, and in UTC so it never shifts with the reader's time zone.
      dateTags.length = 0;
      dateZones.length = 0;
      formatDay("2026-10-10");
      expect(dateTags).toEqual([undefined]);
      expect(dateZones).toEqual(["UTC"]);

      numberTags.length = 0;
      dateTags.length = 0;

      await setLocale("zh-CN");
      formatNumber(1234);
      formatSeconds(5);
      formatDateTime(1900000000000);
      expect(numberTags).toEqual(["zh-CN", "zh-CN"]);
      expect(dateTags).toEqual(["zh-CN"]);
      dateTags.length = 0;
      dateZones.length = 0;
      formatDay("2026-10-10");
      expect(dateTags).toEqual(["zh-CN"]);
      expect(dateZones).toEqual(["UTC"]);
    } finally {
      Object.defineProperty(Intl, "NumberFormat", { value: RealNumberFormat, configurable: true, writable: true });
      Object.defineProperty(Intl, "DateTimeFormat", { value: RealDateTimeFormat, configurable: true, writable: true });
    }
  });

  it("R711000 nameCollator keeps one collator per locale and follows its argument, not the language in force", async () => {
    const english = nameCollator("en");
    const chinese = nameCollator("zh-CN");
    expect(chinese).not.toBe(english);
    expect(nameCollator("en")).toBe(english);
    expect(nameCollator("zh-CN")).toBe(chinese);
    expect(nameCollator()).toBe(english);
    expect(english.resolvedOptions()).toEqual(new Intl.Collator(undefined, { sensitivity: "base" }).resolvedOptions());
    expect(chinese.resolvedOptions().locale).toBe("zh-CN");
    expect(chinese.resolvedOptions().sensitivity).toBe("base");

    await setLocale("zh-CN");
    expect(nameCollator()).toBe(chinese);
    expect(nameCollator("en")).toBe(english);
  });

  it("R711000 reuses one PluralRules, NumberFormat and DateTimeFormat per locale and options shape", async () => {
    // Each swap hands the helpers a fresh cache, so the counts below start from zero.
    type Name = "PluralRules" | "NumberFormat" | "DateTimeFormat";
    const real = { PluralRules: Intl.PluralRules, NumberFormat: Intl.NumberFormat, DateTimeFormat: Intl.DateTimeFormat };
    const built: Record<Name, number> = { PluralRules: 0, NumberFormat: 0, DateTimeFormat: 0 };
    const counting = <T extends new (...args: never[]) => object>(name: Name, Real: T): T =>
      class extends (Real as unknown as new (...args: unknown[]) => object) {
        constructor(...args: unknown[]) {
          super(...args);
          built[name]++;
        }
      } as unknown as T;
    for (const name of Object.keys(real) as Name[]) {
      Object.defineProperty(Intl, name, { value: counting(name, real[name] as never), configurable: true, writable: true });
    }
    try {
      const plural = { one: "{count} card", other: "{count} cards" };
      for (let i = 0; i < 1000; i++) {
        expect(words(plural, "en", { count: i })).toBe(i === 1 ? "{count} card" : "{count} cards");
        words(plural, "zh-CN", { count: i });
      }
      expect(words(plural, "en", undefined)).toBe("{count} cards");
      expect(built.PluralRules).toBe(2);

      for (let i = 0; i < 1000; i++) {
        expect(formatNumber(1234567 + i)).toBe(new real.NumberFormat(undefined).format(1234567 + i));
        formatNumber(i, { minimumIntegerDigits: 2, useGrouping: false });
        formatNumber(i, { useGrouping: false, minimumIntegerDigits: 2 });
        expect(formatSeconds(5)).toBe(new real.NumberFormat(undefined, { style: "unit", unit: "second", unitDisplay: "narrow", useGrouping: false }).format(5));
      }
      // Plain, the two-digit shape in either key order, and seconds: three objects, however many calls.
      expect(built.NumberFormat).toBe(3);
      // Another shape is another object, with the exact options it was given.
      for (let i = 0; i < 10; i++) expect(formatNumber(1.25, { signDisplay: "always" })).toBe("+1.25");
      expect(built.NumberFormat).toBe(4);

      await setLocale("zh-CN");
      for (let i = 0; i < 1000; i++) {
        expect(formatNumber(1234567)).toBe(new real.NumberFormat("zh-CN").format(1234567));
        formatSeconds(5);
      }
      expect(built.NumberFormat).toBe(6);

      for (let i = 0; i < 1000; i++) expect(formatDay("2026-10-10")).toBe("2026年10月10日");
      expect(formatDay("not a date")).toBe("not a date");
      expect(built.DateTimeFormat).toBe(1);
      resetLocaleForTests();
      const english = new real.DateTimeFormat(undefined, { dateStyle: "medium", timeZone: "UTC" }).format(Date.UTC(2026, 9, 10));
      for (let i = 0; i < 10; i++) expect(formatDay("2026-10-10")).toBe(english);
      expect(formatDay("not a date")).toBe("not a date");
      expect(built.DateTimeFormat).toBe(2);
    } finally {
      for (const name of Object.keys(real) as Name[]) {
        Object.defineProperty(Intl, name, { value: real[name], configurable: true, writable: true });
      }
    }
  });

  it("R711000 formatDateTime, formatList and formatMonthName reuse one Intl object per locale and options shape", async () => {
    type Name = "DateTimeFormat" | "ListFormat";
    const real = { DateTimeFormat: Intl.DateTimeFormat, ListFormat: Intl.ListFormat };
    const built: Record<Name, number> = { DateTimeFormat: 0, ListFormat: 0 };
    for (const name of Object.keys(real) as Name[]) {
      const Real = real[name] as unknown as new (...args: unknown[]) => object;
      const Counting = class extends Real {
        constructor(...args: unknown[]) {
          super(...args);
          built[name]++;
        }
      };
      Object.defineProperty(Intl, name, { value: Counting, configurable: true, writable: true });
    }
    const at = 1900000000000;
    const medium: Intl.DateTimeFormatOptions = { dateStyle: "medium", timeStyle: "short" };
    try {
      for (let i = 0; i < 1000; i++) expect(formatDateTime(at + i, medium)).toBe(new Date(at + i).toLocaleString(undefined, medium));
      expect(built.DateTimeFormat).toBe(1);
      // Another shape is another object; key order does not matter.
      formatDateTime(at, { month: "short", year: "numeric" });
      formatDateTime(at, { year: "numeric", month: "short" });
      expect(built.DateTimeFormat).toBe(2);
      // No options is the whole date and time, as toLocaleString gives, and other shapes pass through as given.
      expect(formatDateTime(at)).toBe(new Date(at).toLocaleString());
      expect(formatDateTime(new Date(at), { timeStyle: "short" })).toBe(new Date(at).toLocaleString(undefined, { timeStyle: "short" }));
      expect(formatDateTime(at, { hour12: false })).toBe(new Date(at).toLocaleString(undefined, { hour12: false }));
      expect(formatDateTime(at, { timeZone: "UTC" })).toBe(new Date(at).toLocaleString(undefined, { timeZone: "UTC" }));
      // A moment that is no moment reads as toLocaleString read it, and builds nothing.
      const before = built.DateTimeFormat;
      expect(formatDateTime(Number.NaN)).toBe("Invalid Date");
      expect(formatDateTime(new Date("nonsense"), medium)).toBe("Invalid Date");
      expect(built.DateTimeFormat).toBe(before);

      const items = ["a", "b", "c"];
      for (let i = 0; i < 100; i++) expect(formatList(items)).toBe(new real.ListFormat(undefined, { type: "conjunction" }).format(items));
      expect(built.ListFormat).toBe(1);
      for (let i = 0; i < 100; i++) {
        expect(formatMonthName(3, "en")).toBe(new real.DateTimeFormat("en", { month: "long", timeZone: "UTC" }).format(Date.UTC(2000, 2, 1, 12)));
      }
      const withMonth = built.DateTimeFormat;
      for (let month = 1; month <= 12; month++) formatMonthName(month, "en");
      expect(built.DateTimeFormat).toBe(withMonth);
      expect(formatMonthName(10, "zh-CN")).toBe("十月");
      expect(built.DateTimeFormat).toBe(withMonth + 1);

      await setLocale("zh-CN");
      for (let i = 0; i < 100; i++) expect(formatDateTime(at, medium)).toBe(new Date(at).toLocaleString("zh-CN", medium));
      expect(built.DateTimeFormat).toBe(withMonth + 2);
      expect(formatList(items)).toBe(new real.ListFormat("zh-CN", { type: "conjunction" }).format(items));
      expect(built.ListFormat).toBe(2);
    } finally {
      for (const name of Object.keys(real) as Name[]) {
        Object.defineProperty(Intl, name, { value: real[name], configurable: true, writable: true });
      }
    }
  });

  it("R711000 cards print in reader language, Meditative-flagged cards print in Chinese, and the easter egg triggers only for Chinese readers", async () => {
    const sampleDefId = Object.keys(CATALOG)[0] ?? "c-01";
    const sampleDef = CATALOG[sampleDefId]!;

    expect(getLocale()).toBe("en");
    const chineseOwn = (chineseJson as unknown as Record<string, { name: string }>)[sampleDefId]!.name;
    expect(drawnName(false, sampleDefId, sampleDef.name)).toBe(sampleDef.name);
    expect(drawnName(true, sampleDefId, sampleDef.name)).toBe(chineseOwn);

    const enFaceNormal = faceModel({ defId: sampleDefId, def: sampleDef, radiant: false });
    expect(enFaceNormal.chinese).toBeUndefined();
    expect(enFaceNormal.flagged).toBeUndefined();
    expect(showsEasterEgg(enFaceNormal)).toBe(false);

    const enFaceFlagged = faceModel({ defId: sampleDefId, def: sampleDef, radiant: false, chinese: true });
    expect(enFaceFlagged.chinese).toBe(true);
    expect(enFaceFlagged.flagged).toBe(true);
    expect(showsEasterEgg(enFaceFlagged)).toBe(false);

    await setLocale("zh-CN");
    expect(getLocale()).toBe("zh-CN");
    expect(drawnName(false, sampleDefId, sampleDef.name)).toBe(chineseOwn);
    expect(drawnName(true, sampleDefId, sampleDef.name)).toBe(chineseOwn);

    const zhFaceNormal = faceModel({ defId: sampleDefId, def: sampleDef, radiant: false });
    expect(zhFaceNormal.chinese).toBe(true);
    expect(zhFaceNormal.flagged).toBeUndefined();
    expect(showsEasterEgg(zhFaceNormal)).toBe(false);

    const zhFaceFlagged = faceModel({ defId: sampleDefId, def: sampleDef, radiant: false, chinese: true });
    expect(zhFaceFlagged.chinese).toBe(true);
    expect(zhFaceFlagged.flagged).toBe(true);
    expect(showsEasterEgg(zhFaceFlagged)).toBe(true);

    const { container } = render(createElement(Flavour, { defId: sampleDefId, easter: true }));
    expect(container).toHaveTextContent("本来要把它翻译成中文的——可它已经是中文了！");

    render(createElement(CardDetail, { def: sampleDef, onClose: () => {}, easter: true }));
    expect(document.body).toHaveTextContent("本来要把它翻译成中文的——可它已经是中文了！");
  });

  it("R711000 a Traditional Chinese reader gets the easter egg line in Traditional (#9607)", async () => {
    const sampleDefId = Object.keys(CATALOG)[0] ?? "c-01";
    const sampleDef = CATALOG[sampleDefId]!;

    // Hidden, so the switcher never offers it: the test puts it in force with its dictionary.
    setLocaleForTests("zh-TW", JSON.parse(readFileSync(join(SRC, "i18n", "zh-TW.json"), "utf8")) as Dictionary);
    expect(getLocale()).toBe("zh-TW");

    const normal = faceModel({ defId: sampleDefId, def: sampleDef, radiant: false });
    expect(showsEasterEgg(normal)).toBe(false);

    const flagged = faceModel({ defId: sampleDefId, def: sampleDef, radiant: false, chinese: true });
    expect(flagged.flagged).toBe(true);
    expect(showsEasterEgg(flagged)).toBe(true);

    const { container } = render(createElement(Flavour, { defId: sampleDefId, easter: true }));
    expect(container).toHaveTextContent("本來要把它翻譯成中文的——但它已經是中文了！");

    render(createElement(CardDetail, { def: sampleDef, onClose: () => {}, easter: true }));
    expect(document.body).toHaveTextContent("本來要把它翻譯成中文的——但它已經是中文了！");
  });

  it("R711000 language button switches live without reload, sets <html lang> and persists in localStorage", async () => {
    expect(document.documentElement.lang).toBe("en");
    expect(window.localStorage.getItem("jackioh.locale")).toBeNull();

    // SETTINGS_SLOTS mounts language under gameplay; its reset forgets the choice, back to the browser's pick (en-US here):
    const langSlot = SETTINGS_SLOTS.find((slot) => slot.id === "language");
    expect(langSlot).toBeDefined();
    expect(langSlot?.section).toBe("gameplay");
    const panel = render(createElement(() => langSlot?.render(true)));
    fireEvent.change(panel.getByTestId("setting-language"), { target: { value: "zh-CN" } });
    await vi.waitFor(() => {
      expect(getLocale()).toBe("zh-CN");
    });
    expect(window.localStorage.getItem("jackioh.locale")).toBe("zh-CN");
    langSlot?.reset?.();
    await vi.waitFor(() => {
      expect(getLocale()).toBe("en");
    });
    expect(window.localStorage.getItem("jackioh.locale")).toBeNull();
    panel.unmount();

    const { getByTestId } = render(createElement(LanguageButton, { placement: "nav" }));
    const button = getByTestId("language-nav");

    expect(button).toHaveTextContent("EN");
    expect(button).toHaveAttribute("data-locale", "en");

    fireEvent.click(button);
    fireEvent.click(document.querySelector('[data-testid="language-option-zh-CN"]') ?? button);
    await vi.waitFor(() => {
      expect(button).toHaveTextContent("中文");
    });

    expect(getLocale()).toBe("zh-CN");
    expect(document.documentElement.lang).toBe("zh-CN");
    expect(window.localStorage.getItem("jackioh.locale")).toBe("zh-CN");

    fireEvent.click(button);
    fireEvent.click(document.querySelector('[data-testid="language-option-es"]') ?? button);
    await vi.waitFor(() => {
      expect(button).toHaveTextContent("ES");
    });

    expect(getLocale()).toBe("es");
    expect(document.documentElement.lang).toBe("es");
    expect(window.localStorage.getItem("jackioh.locale")).toBe("es");

    fireEvent.click(button);
    fireEvent.click(document.querySelector('[data-testid="language-option-en"]') ?? button);
    await vi.waitFor(() => {
      expect(button).toHaveTextContent("EN");
    });

    expect(getLocale()).toBe("en");
    expect(document.documentElement.lang).toBe("en");
    expect(window.localStorage.getItem("jackioh.locale")).toBe("en");
  });

  it("R6984000 a refused language write holds the choice in memory and says so, and Try again keeps it", async () => {
    const spy = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    try {
      await setLocale("zh-CN");
      expect(getLocale()).toBe("zh-CN");
      expect(isLocaleUnsaved()).toBe(true);
      expect(window.localStorage.getItem("jackioh.locale")).toBeNull();
      expect(retryLocalePersist()).toBe(false);
      expect(isLocaleUnsaved()).toBe(true);
    } finally {
      spy.mockRestore();
    }
    expect(retryLocalePersist()).toBe(true);
    expect(isLocaleUnsaved()).toBe(false);
    expect(window.localStorage.getItem("jackioh.locale")).toBe("zh-CN");
  });

  it("R6984000 with storage working a language switch never says it was refused", async () => {
    await setLocale("zh-CN");
    expect(getLocale()).toBe("zh-CN");
    expect(isLocaleUnsaved()).toBe(false);
    expect(window.localStorage.getItem("jackioh.locale")).toBe("zh-CN");
  });

  it("R711000 every zh-CN.json dictionary entry has matching parameter tokens with its English key", () => {
    // A card's number is `{key}` or, with the words that agree with it, `{key|one|many}` (PARAM_PLACEHOLDER); a
    // translation may write either form of the same key (#8460).
    const TOKEN = /\{(\w+)(?:\|[^|{}]*\|[^|{}]*)?\}/g;
    for (const [key, value] of Object.entries(zhCN)) {
      const keyTokens = Array.from(key.matchAll(TOKEN), (m) => m[1]).sort();
      const stringValues: string[] = typeof value === "string" ? [value] : Object.values(value as Record<string, string>);
      for (const str of stringValues) {
        const valTokens = Array.from(str.matchAll(TOKEN), (m) => m[1]).sort();
        expect(valTokens, `Token mismatch for key "${key}" and translation "${str}"`).toEqual(keyTokens);
      }
    }
  });

  it("R711000 #8941 #9310 every server and Dungeon run refusal a player can meet reads in Chinese, and unchanged in English", async () => {
    // The exact words, by the file that writes them: under crates/server/src, or the run's own, by its full
    // path. A filled-in sentence stands here as it is sent, with its value in it; a card or relic name is put
    // in place of the run's id where it is drawn (#9310). A reworded one falls back to English.
    const REFUSALS: Record<string, readonly string[]> = {
      "api/http.rs": ["a new server is taking over; try again"],
      // R9577001: why a live board's socket was turned away.
      "config.rs": ["too many tabs or devices are connected to your account", "too many players are connected from your network"],
      "social/friends.rs": [
        "too many friend requests; try again later",
        "no player has that username",
        "That's you.",
        "You're already friends.",
        "You've already sent them a request.",
        "Your friend list is full.",
        "Their friend list is full.",
        "no such friend request",
        "no such player",
      ],
      "social/challenges.rs": [
        "too many challenges; try again later",
        "that player isn't your friend",
        "You've already challenged them.",
        "They're playing a game right now.",
        "They're not online.",
        "no such challenge",
      ],
      "jlards.rs": ["Jlore Jlards is closed right now."],
      "social/chat.rs": ["Write a message first.", "A message holds at most 500 characters.", "too many messages; slow down", "no such message"],
      "social/shares.rs": ["no such replay or friend", "too many replay shares; try again later"],
      "lobby/mod.rs": [
        "that lobby isn't open",
        "This lobby's game has started.",
        "Only the host can do that.",
        "This lobby plays Best of 1: pick one of your decks.",
        "This lobby plays Conquest: pick one of your trios.",
        "This lobby plays All random: take a random deck.",
        "This lobby plays Jlore Jlards: nobody brings a deck.",
        "The lobby changed; try again.",
        "you have too many lobbies open; close one or let one expire",
        "we couldn't make a lobby code; try again",
        "This is your lobby.",
        "This lobby is full.",
        "update required",
        "that player isn't in this lobby",
        "Pick a deck first.",
        "The host stays on their own team.",
        "The other team is full.",
        "too many invites; try again later",
        "They're already in this lobby.",
        "Every seat must be filled and ready.",
        "Your opponent is playing another game right now.",
        "Your teammate is playing another game right now.",
        "A player is playing another game right now.",
      ],
      "battlegrounds/lobby.rs": [
        "Every seat must be filled and everyone ready.",
        "Finish your current game first.",
        "Leave the lobby you are in first.",
        "Someone sits there.",
        "There are 5 people in this lobby.",
        "Ana#1 is playing another game right now.",
      ],
      "battlegrounds/mod.rs": ["Too many Battlegrounds games are running; try again in a few minutes."],
      "battlegrounds/actor.rs": ["too many actions; slow down", "something went wrong"],
      "actor/rooms.rs": [
        "This lobby plays Best of 1: pick one of your decks.",
        "This lobby plays Conquest: pick one of your trios.",
        "This lobby plays All random: join it without a deck.",
        "This lobby plays Jlore Jlards: join it without a deck.",
        "that lobby code isn't open",
        "someone already joined that lobby",
        "you have too many lobbies open; wait for someone to join or let one expire",
        "we couldn't make a lobby code; try again",
        "you made that lobby; wait for someone to join",
        "we couldn't start the game; try again",
      ],
      "daily/games.rs": [
        "no such daily game",
        "Time ran out on this game.",
        "This game is over.",
        "The game moved on. Here it is now.",
        "Your opponent has the move.",
      ],
      "daily/invites.rs": [
        "You have as many daily games going as you can. Finish one first.",
        "You've already challenged them to a daily game.",
        "no such daily challenge",
        "That challenge is for another mode. Pick a deck for its mode.",
        "You're already looking for a daily game like that one.",
      ],
      "api/quests.rs": [
        "Quests can't be replaced yet.",
        "You don't hold that quest.",
        "You've already replaced a quest today. You can replace another tomorrow.",
        "There's no other quest to swap in.",
      ],
      "api/rematch.rs": [
        "no such match",
        "series games continue from the series screen",
        "A game with a player's bot has no rematch.",
        "The cards changed since this game. Start a new one.",
        "double-or-nothing needs a ranked match",
        "offer a rematch once the match is over",
        "A daily game's rematch is a new daily challenge.",
      ],
      "duos/again.rs": ["no such co-op match", "this co-op match hasn't finished", "that co-op game can't be played again"],
      "duos/rooms.rs": ["that co-op lobby isn't open", "you made that lobby; wait for your teammate to join"],
      "api/decks.rs": ["The host of that lobby is playing another game right now."],
      "api/practice.rs": [
        "Practice games earn nothing yet.",
        "This game's cards are from a version the server can't check; reload the page.",
        "Claim one of your open practice games before starting another.",
      ],
      "economy/tokens.rs": [
        "a card token unlocks only a new card of a set that ships",
        "that card is already owned",
        "no card token is held",
        "that cosmetic is retired",
        "that cosmetic isn't offered on that card",
        "that cosmetic is earned only, never bought",
        "that level needs every level below it owned first",
        "no cosmetic token of that tier is held",
        "that cosmetic sits above the token's tier",
        "that cosmetic fits no card held for it",
        "that cosmetic is already owned",
      ],
      "economy/cosmetic_packs.rs": [
        "not enough Jlore for a cosmetic pack",
        "no unopened cosmetic pack",
        "the Chase Shard bar isn't full",
        "the Chase Shard bar buys only a chase: a Legendary or Mythic cosmetic, but the Jlorious one",
      ],
      "economy/shop.rs": [
        "not enough Jlore for this",
        "that cosmetic is no longer featured",
        "that cosmetic is already owned",
        "everything in that bundle is already owned",
      ],
      "economy/packs.rs": ["no unopened pack of that kind", "not enough Jlore for a card pack", "Packs can't be opened all at once yet."],
      "economy/news.rs": ["That reward is already claimed.", "That news isn't posted.", "That news has expired."],
      "api/news.rs": ["News rewards can't be claimed yet."],
      "puzzles/battles.rs": [
        "You're playing a game right now.",
        "no puzzle is ready for a Rush battle; try again soon",
        "no such Rush battle",
      ],
      "puzzles/rush.rs": ["too many Puzzle Rushes; try again later", "no such Puzzle Rush"],
      "puzzles/mod.rs": [
        "attempt that puzzle first",
        "no solution is shown while you play a Rush battle; finish it first",
        "your Puzzle Rush is waiting on that puzzle; answer it first",
      ],
      "api/replays.rs": [
        "no such replay",
        "this match has not finished",
        "too many replay requests; slow down",
        "other replays are opening right now; try again in a moment",
      ],
      "api/consent.rs": ["that month and year of birth cannot be right"],
      "crates/run/src/lib.rs": [
        "a starting deck holds 10 cards, not 9",
        "10 cards need a slot of Rare or better, and level 1 has 5",
        "the relics are worth 9 points, over 8",
        "temp-final-relic is a boss's own and cannot be extracted",
        "no card to remove",
        "no such card to extract",
        "no such cards to remove",
        "50 Coins needed, 30 held",
        "the deck is full at 60 cards",
        "not enough max Health",
        "not enough to pay",
      ],
    };
    const rows = Object.entries(REFUSALS).flatMap(([file, sentences]) => sentences.map((sentence) => ({ file, sentence })));
    expect(rows.filter(({ sentence }) => t(sentence) !== sentence)).toEqual([]);
    await setLocale("zh-CN");
    const unread = rows.flatMap(({ file, sentence }) => {
      const shown = t(sentence);
      return !HAN.test(shown) || ENGLISH_RUN.test(shown) ? [`${file}: ${JSON.stringify(sentence)} -> ${JSON.stringify(shown)}`] : [];
    });
    expect(unread).toEqual([]);
  });

  it("#7012 the match client's own error sentences the board shows read in Chinese", async () => {
    // Each reaches `t()` through a variable (`t(error)` in Game.tsx), which the literal scan below cannot see.
    // `routes/match.tsx` shows a refused socket in its own words, but the refusal fallback is the client's
    // sentence all the same, so it reads in Chinese wherever `t(error)` reaches it.
    const OWN = [ACTION_UNCONFIRMED_ERROR, NOT_CONNECTED_ERROR, SOCKET_REFUSED_ERROR] as const;
    const net = readFileSync(join(SRC, "game", "net.ts"), "utf8");
    for (const sentence of OWN) expect(net, `net.ts no longer writes "${sentence}"`).toContain(sentence);
    for (const sentence of OWN) expect(t(sentence)).toBe(sentence);
    await setLocale("zh-CN");
    for (const sentence of OWN) {
      expect(t(sentence)).not.toBe(sentence);
      expect(HAN.test(t(sentence))).toBe(true);
    }
  });

  it("#10546 #10641 every sentence a match socket owns reads in Chinese and Spanish", async () => {
    // Each socket's own sentences reach `t()` through a variable (the duos error into `<Game error={match.error}>`,
    // the Battlegrounds refusal mirroring the socket's error), which the literal scan below cannot see: read them from
    // the `words` each client is given, and the two constants `game/gameSocket.ts` shows for all three, so a reworded
    // one fails here rather than falling back to English.
    const net = join(SRC, "game", "net.ts");
    const clients = [net, join(SRC, "duos", "socket.ts"), join(SRC, "battlegrounds", "online.ts")];
    const given = clients.flatMap((path) => {
      const found = socketWordsIn(path, readFileSync(path, "utf8"));
      expect(
        found.map(({ name }) => name).sort(),
        `${relative(SRC, path)} no longer gives its socket exactly signedOut and refused`,
      ).toEqual(["refused", "signedOut"]);
      return found;
    });
    const netFile = parsed(net, readFileSync(net, "utf8"));
    const SHARED = ["ACTION_UNCONFIRMED_ERROR", "NOT_CONNECTED_ERROR"];
    const shared = SHARED.flatMap((name) => socketSentences(netFile, name, ts.factory.createIdentifier(name)));
    expect(
      shared.map(({ name }) => name),
      "game/net.ts no longer declares each shared socket sentence as a string constant",
    ).toEqual(SHARED);
    const held = [...given, ...shared];
    expect(held).toHaveLength(8);
    for (const { key } of held) expect(t(key)).toBe(key);
    await setLocale("zh-CN");
    const unread = held.flatMap(({ at, key }) => {
      const shown = t(key);
      return !HAN.test(shown) || ENGLISH_RUN.test(shown) ? [`${at}: ${JSON.stringify(key)}`] : [];
    });
    expect(unread).toEqual([]);
    // A load that fails keeps Chinese in force, which differs from the English too, so the switch is asserted.
    await expect(setLocale("es")).resolves.toBe("es");
    const unspanish = held.filter(({ key }) => t(key) === key).map(({ at, key }) => `${at}: ${JSON.stringify(key)}`);
    expect(unspanish).toEqual([]);
  });

  it("#10546 the socket words guard names the file and line of a sentence with no entry", () => {
    const probe = join(SRC, "probe-words.ts");
    const text = [
      'createGameSocket({ words: { signedOut: "Your turn", refused: "Some new sentence" } });',
      'createGameSocket({ words: { signedOut: "Victory", refused: "Another new sentence" } });',
      "createGameSocket({ words: { signedOut: DECLARED, refused: IMPORTED } });",
      "export const DECLARED =",
      '  "A third new sentence";',
    ].join("\n");
    expect(socketWordsIn(probe, text)).toEqual([
      { at: "probe-words.ts:1", name: "signedOut", key: "Your turn" },
      { at: "probe-words.ts:1", name: "refused", key: "Some new sentence" },
      { at: "probe-words.ts:2", name: "signedOut", key: "Victory" },
      { at: "probe-words.ts:2", name: "refused", key: "Another new sentence" },
      { at: "probe-words.ts:5", name: "signedOut", key: "A third new sentence" },
    ]);
    expect(untranslated(socketWordsIn(probe, text))).toEqual([
      'probe-words.ts:1: "Some new sentence"',
      'probe-words.ts:2: "Another new sentence"',
      'probe-words.ts:5: "A third new sentence"',
    ]);
  });

  it("#10129 every series refusal a player can meet is still the server's words, and reads in Chinese and Spanish", async () => {
    // `routes/series.tsx` and `routes/play.tsx` hand the server's words to `t()` through a variable. Each is
    // looked for in the file that writes it, so a reworded one fails here rather than falling back to English.
    const SERIES: Record<string, readonly string[]> = {
      "crates/server/src/api/series.rs": [
        "This series couldn't be found.",
        "This series changed while your request was on its way. Try again.",
        "Pick one of the three decks in your trio.",
        '"gameNo" must be the number of the game the pick is for',
      ],
      "crates/shared/src/series.rs": [
        "This series is over.",
        "A game can't start before both players have picked.",
        "That deck has already won a game in this series, so it is locked.",
        "That deck has already won a game in this series, so it is locked; pick another.",
        "A game of this series is being played; pick your next deck when it ends.",
        "Your pick for this game is already in, and it is final.",
        "The pick clock has run out for this game.",
        "Pick one of the three decks in your trio.",
        "No game of this series is waiting to start.",
        "A game is being played: concede the game instead. You can forfeit the series between games.",
      ],
    };
    // Sent with its numbers in it: the source and the dictionaries hold the template, `t()` reads it filled.
    const template = "That pick was for game {game_no}; this is game {picking_for}'s pick.";
    const filled = { file: "crates/shared/src/series.rs", sentence: "That pick was for game 2; this is game 3's pick." };
    const held = [
      ...Object.entries(SERIES).flatMap(([file, sentences]) => sentences.map((sentence) => ({ file, sentence }))),
      { file: filled.file, sentence: template },
    ];
    const named = ({ file, sentence }: { file: string; sentence: string }): string => `${file}: ${JSON.stringify(sentence)}`;

    // The closing quote tells apart two messages with one beginning; a test module's copy does not count.
    const reworded = held.filter(({ file, sentence }) => {
      const text = readFileSync(join(SRC, "../../..", file), "utf8");
      const cut = text.indexOf("#[cfg(test)]");
      return !(cut < 0 ? text : text.slice(0, cut)).includes(`"${sentence}"`);
    });
    expect(reworded.map(named)).toEqual([]);

    const sent = [...held.filter(({ sentence }) => sentence !== template), filled];
    expect(sent.filter(({ sentence }) => t(sentence) !== sentence).map(named)).toEqual([]);
    await setLocale("zh-CN");
    const unread = sent.filter(({ sentence }) => !HAN.test(t(sentence)) || ENGLISH_RUN.test(t(sentence)));
    expect(unread.map(named)).toEqual([]);
    // A load that fails keeps Chinese in force, which differs from the English too, so the switch is asserted.
    await expect(setLocale("es")).resolves.toBe("es");
    expect(sent.filter(({ sentence }) => t(sentence) === sentence).map(named)).toEqual([]);
  });

  it("R711000 every sentence the client wraps in t() has a zh-CN entry", () => {
    const files = sources(SRC);
    expect(files.length).toBeGreaterThan(100);
    // A file with none of the words `t` and `together` nor a `\` escape has no call and is not parsed: most card art data, whose parse outgrew the test's time (#3403).
    const sentences = files.flatMap((path) => {
      const text = readFileSync(path, "utf8");
      return text.includes("\\") || /\b(?:t|together)\b/u.test(text) ? sentencesIn(path, text) : [];
    });
    expect(sentences.length).toBeGreaterThan(1000);
    expect(untranslated(sentences)).toEqual([]);
  });

  it("R711000 every table-fed sentence has a zh-CN entry", () => {
    // Words reaching `t()` through a variable, table or `??` escape the literal scan (`sentencesIn`): this walks each such table; a new one joins the walk.
    const fed: { table: string; value: string }[] = [];
    const ids = new Set([...Object.keys(MODE_TEXT), ...Object.keys(RADIANT_MODE_TEXT)]);
    for (const id of ids) {
      const options = new Set([...Object.keys(MODE_TEXT[id] ?? {}), ...Object.keys(RADIANT_MODE_TEXT[id] ?? {})]);
      for (const option of options) {
        for (const radiant of [false, true]) {
          const text = modeText(id, option, radiant);
          fed.push({ table: "modeText", value: text.label });
          if (text.detail !== undefined) fed.push({ table: "modeText", value: text.detail });
        }
      }
    }
    // `MODE_SHAPES`' cells answer no card's declared list, so no table above names them: one probe cell stands for them.
    const cell = modeText("classicplus-062", "2,1");
    fed.push({ table: "modeText", value: cell.label });
    if (cell.detail !== undefined) fed.push({ table: "modeText", value: cell.detail });
    for (const anomaly of Object.values(ANOMALIES)) fed.push({ table: "ANOMALIES", value: anomaly.name });
    for (const { id } of COSMETICS) fed.push({ table: "COSMETICS", value: COSMETIC_NAMES[id] ?? "" });
    for (const words of [...Object.values(MARK_WORDS), UNKNOWN_MARK_WORDS]) {
      fed.push({ table: "MARK_WORDS", value: words.name });
      fed.push({ table: "MARK_WORDS", value: words.text });
    }
    for (const text of Object.values(DRAW_TEXT)) fed.push({ table: "DRAW_TEXT", value: text });
    // The empty hand's words reach `t()` through this constant (placeWords.ts), at the duel's outline, the result's notice and the shop's outline.
    fed.push({ table: "placeWords.ts", value: HAND_EMPTY_TEXT });
    for (const field of CARD_SETTINGS_FIELDS) {
      fed.push({ table: "CARD_SETTINGS_FIELDS", value: field.label });
      fed.push({ table: "CARD_SETTINGS_FIELDS", value: field.description });
    }
    for (const option of BOARD_NAMES_OPTIONS) fed.push({ table: "boardNames", value: option.label });
    for (const label of Object.values(LINE_LABELS)) fed.push({ table: "LINE_LABELS", value: label });
    fed.push({ table: "CardList", value: DEFAULT_ORDER });
    // The workshop's stale-catalog banner (R7340000) reaches `t()` through these two constants.
    for (const value of [STALE_CATALOG_MESSAGE, STALE_CATALOG_KEPT_MESSAGE]) fed.push({ table: "sync.ts", value });
    // The Infinite Assault's content (`crates/run/src/assault.json`) reaches `t()` only as variables: the ladder's,
    // briefing's and fight's enemy (a Commander level's is the Commander's name), each doctrine's name and line.
    const assault = assaultContent();
    for (const doctrine of assault.doctrines) {
      for (const value of [doctrine.name, doctrine.line, ...doctrine.enemies]) fed.push({ table: "assaultContent", value });
    }
    for (const commander of assault.commanders) fed.push({ table: "assaultContent", value: commander.name });
    // R8366000: the Hall of Fame's titles, which the server sends (`HallScreen.tsx`).
    for (const { title } of hallOfFame as { title: string }[]) fed.push({ table: "hall_of_fame.json", value: title });
    // #9260: Battlegrounds' content and the sentences its crate refuses with. A name or a text that is the catalog card's
    // own is drawn from the card's Chinese; a backrow card's name has an entry too, since a refusal quotes it.
    const { units, spells, backrow, heroes, augments } = bgContent();
    for (const entry of [...Object.values(units), ...Object.values(spells), ...Object.values(backrow)]) {
      const def = CATALOG[entry.def];
      if (def === undefined) throw new Error(`${entry.id} draws ${entry.def}, which is no card`);
      if (entry.name !== def.name || Object.hasOwn(backrow, entry.id)) fed.push({ table: "bgContent", value: entry.name });
      const own = [false, true].map((radiant) => faceModel({ defId: def.id, def, radiant }, "en").text.full);
      // R9948000: a keyword the entry adds is drawn by its own word, and the rest as if it were not there.
      const extra = "extraKeywords" in entry ? entry.extraKeywords : undefined;
      for (const written of "radiantText" in entry ? [entry.text, entry.radiantText] : [entry.text]) {
        const { text, added } = withoutAdded(written, extra);
        for (const keyword of added) expect((chineseTerms.glossary as Partial<Record<string, { label: string }>>)[keyword]?.label, `${entry.id}: ${keyword}`).toBeTruthy();
        if (text !== "" && !own.includes(text)) fed.push({ table: "bgContent", value: text });
      }
    }
    for (const hero of Object.values(heroes)) {
      if (hero.name !== CATALOG[hero.def]?.name) fed.push({ table: "bgContent", value: hero.name });
      for (const value of [hero.power.name, hero.power.text]) fed.push({ table: "bgContent", value });
    }
    for (const augment of Object.values(augments)) {
      for (const value of [augment.name, augment.text]) fed.push({ table: "bgContent", value });
    }
    for (const value of battlegroundsRefusals()) fed.push({ table: "battlegrounds refusals", value });
    // R192: the two sentences for a mailer over its limit, which `/login` and the email change hold in state. Only
    // these two of the auth tables: others are filled with a number and are translated through a `{count}` key.
    for (const value of [AUTH_MESSAGES.emailRateLimited, AUTH_NOTICES.signUpEmailLimitedGoogle]) {
      fed.push({ table: "net/auth.ts", value });
    }
    // Jlore Jlards: the shop's captions, its setup's tier lines.
    for (const { caption } of SHOP_GROUPS) fed.push({ table: "SHOP_GROUPS", value: caption });
    for (const value of Object.values(JLARDS_TIER_TAGLINE)) fed.push({ table: "JLARDS_TIER_TAGLINE", value });
    // The queue modes' words, read through `MODE_LABEL` (`net/liveGame.ts`).
    for (const value of Object.values(MODE_LABEL)) fed.push({ table: "MODE_LABEL", value });
    const missing = [...new Set(fed.filter(({ value }) => !Object.hasOwn(zhCN, value)).map(({ table, value }) => `${table}: ${JSON.stringify(value)}`))];
    expect(missing).toEqual([]);
    expect(fed.length).toBeGreaterThan(100);
  });

  it("#9260 a Battlegrounds refusal with a price, a round or a card in it reads in Chinese throughout", async () => {
    await setLocale("zh-CN");
    expect(t("Not enough gold: this costs 3.")).toBe("金币不足：需要3金币。");
    expect(t("Mana Well is already set: one of each Trap at a time.")).toBe("法力之井已经布置：每种陷阱同时只能有一张。");
    expect(t("You can use your hero power again on round 8.")).toBe("你要到第8轮才能再次使用英雄技能。");
    expect(t("Pick one of your Human Units.")).toBe("请选择你的一个人类单位。");
    expect(t("You have no Plagiarized Unit.")).toBe("你没有抄袭单位。");
  });

  it("#10376 a purchase refused for its price reads in Chinese throughout", async () => {
    await setLocale("zh-CN");
    expect(t("it costs (4) and you have 3 mana")).toBe("它的费用为(4)，而你有3点法力值");
    expect(t("it costs 4 Prophet and you have 1")).toBe("它需要4点先知点，而你有1点");
  });

  it("R711000 every full-art cosmetic's zh-CN name holds its card's Chinese name", () => {
    const cards = chineseJson as Record<string, unknown>;
    let held = 0;
    for (const cosmetic of COSMETICS) {
      if (!("card" in cosmetic)) continue;
      const name = COSMETIC_NAMES[cosmetic.id] ?? "";
      const cardName = (cards[cosmetic.card] as { name: unknown } | undefined)?.name;
      expect(typeof cardName, `COSMETICS: ${JSON.stringify(name)} has no chinese.json name`).toBe("string");
      const entry = (zhCN as Record<string, unknown>)[name];
      expect(typeof entry, `COSMETICS: ${JSON.stringify(name)}`).toBe("string");
      expect(entry as string, `COSMETICS: ${JSON.stringify(name)}`).toContain(cardName as string);
      held += 1;
    }
    expect(held).toBeGreaterThan(0);
  });

  // An engine sentence with no exact entry can match a `{name}` key written for another screen and come out half Chinese, half English (`Add {card} to {deck}`,
  // `You're {rank}`, the fatigue-immunity badge). A wholly English result is the documented fallback; the fix is one exact entry, which `t()` checks first.
  it("R711000 no engine sentence the board shows is half translated by a key written for another screen", async () => {
    await setLocale("zh-CN");
    // The banner shows a clause's short name when `chaos-names.json` has one, and a short name has its own entry.
    const named = new Set(Object.values(chaosNames).flatMap((table) => Object.keys(table)));
    const sentences = [...new Set([...chaosLabels().filter((label) => !named.has(label)), ...modifierLabels()])];
    expect(sentences.length).toBeGreaterThan(40);
    const half = sentences.flatMap((sentence) => {
      const shown = t(sentence);
      return HAN.test(shown) && ENGLISH_RUN.test(shown)
        ? [`${JSON.stringify(sentence)} -> ${JSON.stringify(shown)} (caught by "${catchingKey(sentence)}"; fix: one exact zh-CN.json entry)`]
        : [];
    });
    expect(half).toEqual([]);
    // The keys that caught them read as before when the client calls them with params.
    expect(t("You're {rank}", { rank: "Gold" })).toBe("你的段位是Gold");
    expect(t("Add {card} to {deck}", { card: "X", deck: "Y" })).toBe("将X加入Y");
  });

  // A card script's or an engine effect's prompt is the title of the choice box (`t(pending.prompt)`); with no entry the Chinese reader gets English.
  it("R711000 every prompt a card script or the engine opens reads in Chinese", async () => {
    await setLocale("zh-CN");
    const prompts = promptLiterals();
    expect(prompts.length).toBeGreaterThan(70);
    const sentences = new Set(prompts.map((p) => p.prompt));
    expect(sentences.has("Discover a Radiant Felinors vs Humans card")).toBe(true);
    expect(sentences.has("Discover a Felinors vs Humans card")).toBe(true);
    // Latin phrases that stay in a Chinese sentence: a card's Chinese name that keeps its letters, and an entry that reads as its key.
    const kept = [
      ...Object.values(chineseJson as unknown as Record<string, { name?: unknown }>).flatMap((card) => (typeof card.name === "string" ? [card.name] : [])),
      ...Object.entries(zhCN).flatMap(([key, value]) => (key === value ? [key] : [])),
    ]
      .filter((name) => name.length > 0)
      .sort((a, b) => b.length - a.length);
    const failures = prompts.flatMap(({ at, prompt }) => {
      const shown = t(prompt);
      const rest = kept.reduce((text, name) => text.replaceAll(name, " "), shown);
      return !HAN.test(shown) || ENGLISH_RUN.test(rest) ? [`${at}: ${JSON.stringify(prompt)} -> ${JSON.stringify(shown)}`] : [];
    });
    expect(failures).toEqual([]);
  });

  it("R10100000 t() reads a finished engine sentence whole in every language that is on, and leaves a username alone", async () => {
    const sentences = [
      // A Heroic Power's label, a crafted Field Spell's two effects, a badge that is a card's printed text, a number's name.
      "Deal 2 damage to all enemies. Your hero gains 2 Armor",
      "Death: Add 2 random Books to your hand.",
      "Buff every card in your hand and deck twice",
      "Next Spell gains Echo +1",
      "times (2)",
    ];
    const want: Record<string, string[]> = {
      "zh-CN": [
        "对所有敌人造成2点伤害。你的英雄获得2点护甲",
        "亡语：将2张随机之书加入你的手牌。",
        "强化你手牌和牌库中的每张牌两次",
        "下一个法术获得回响+1",
        "次数 (2)",
      ],
      es: [
        "Inflige 2 de daño a todos los enemigos. Tu héroe gana 2 de Armadura",
        "Estertor: Añade 2 Libros al azar a tu mano.",
        "Potencia dos veces cada carta de tu mano y tu mazo",
        "El próximo Hechizo gana Eco +1",
        "Veces (2)",
      ],
      id: [
        "Berikan 2 kerusakan ke semua musuh. Pahlawanmu mendapatkan 2 Zirah",
        "Napas Terakhir: Tambahkan 2 Buku acak ke tanganmu.",
        "Buff tiap kartu di tangan dan Deckmu dua kali",
        "Sihir berikutnya mendapatkan Gema +1",
        "Jumlah kali (2)",
      ],
      ja: [
        "すべての敵に2ダメージを与える。自分のヒーローは装甲を2得る",
        "断末魔：ランダムな本2冊を手札に加える。",
        "手札とデッキのすべてのカードを2回強化する",
        "次の呪文は残響+1を得る",
        "回数 (2)",
      ],
      ko: [
        "모든 적에게 피해 2 주기. 내 영웅이 방어도 2 얻기",
        "죽음의 메아리: 무작위 책 2장을 내 손패에 넣습니다.",
        "내 손패와 덱의 모든 카드를 두 번 버프하기",
        "다음 주문이 잔상 +1 얻음",
        "횟수 (2)",
      ],
      fr: [
        "Inflige 2 dégâts à tous les ennemis. Ton héros gagne 2 Armure",
        "Râle d'agonie\u00a0: ajoute 2 Livres au hasard à ta main.",
        "Renforce deux fois chaque carte de ta main et de ton deck",
        "Le prochain Sort gagne Écho +1",
        "Fois (2)",
      ],
      tr: [
        "Tüm düşmanlara 2 hasar ver. Kahramanın 2 Zırh kazanır",
        "Son Nefes: Eline rastgele 2 Kitap ekle.",
        "Elindeki ve destendeki her kartı iki kez güçlendir",
        "Sonraki Büyü Yankı +1 kazanır",
        "Kez (2)",
      ],
      vi: [
        "Gây 2 sát thương lên mọi kẻ địch. Anh Hùng của bạn nhận 2 Giáp",
        "Trăng Trối: Thêm 2 Sách ngẫu nhiên vào tay bạn.",
        "Buff mọi lá trên tay và trong bộ bài của bạn hai lần",
        "Phép tiếp theo nhận Vọng Âm +1",
        "Số lần (2)",
      ],
      "pt-BR": [
        "Cause 2 de dano a todos os inimigos. Seu herói ganha 2 de Armadura",
        "Último Suspiro: Adicione 2 Livros aleatórios à sua mão.",
        "Fortaleça duas vezes todas as cartas na sua mão e no seu deck",
        "O próximo Feitiço ganha Eco +1",
        "Vezes (2)",
      ],
      th: [
        "สร้างความเสียหาย 2 หน่วยแก่ศัตรูทั้งหมด ฮีโร่ของคุณได้รับเกราะ 2 แต้ม",
        "ลมหายใจสุดท้าย: เพิ่มหนังสือแบบสุ่ม 2 เล่มเข้ามือ",
        "บัฟการ์ดทุกใบในมือและเด็คของคุณสองครั้ง",
        "เวทมนตร์ใบต่อไปได้รับเสียงสะท้อน +1",
        "จำนวนครั้ง (2)",
      ],
      "zh-TW": [
        "對所有敵人造成2點傷害。你的英雄獲得2點護甲",
        "死亡之聲：將2張隨機的書牌置入你的手牌。",
        "強化你手牌和牌堆中的每張牌兩次",
        "下一個法術獲得回音+1",
        "次數 (2)",
      ],
      ru: [
        "Нанести 2 ед. урона всем врагам. Ваш герой получает +2 к Броне",
        "Предсмертный хрип: добавьте в руку случайные Книги: 2.",
        "Усилить каждую карту в вашей руке и колоде дважды",
        "Следующее заклинание получает Эхо +1",
        "Разы (2)",
      ],
    };
    // A language turned on later owes its five here too.
    expect(Object.keys(want).sort()).toEqual(SHOWN_LOCALES.filter((locale) => locale !== "en").sort());
    for (const locale of Object.keys(want) as Locale[]) {
      await setLocale(locale);
      expect(sentences.map((sentence) => t(sentence)), locale).toEqual(want[locale]);
      // A player's own words are no sentence of the engine's.
      for (const name of ["Quilby", "Quilby the Bold"]) expect(t(name), locale).toBe(name);
    }
    await setLocale("en");
    expect(sentences.map((sentence) => t(sentence))).toEqual(sentences);
  });

  // Core #65's prompts are built from its catalog name (`def_of`), out of the literal scan's reach; a rename needs their entries.
  it("R711000 Core #65's prompts, named as the catalog names it, read with its Chinese name", async () => {
    await setLocale("zh-CN");
    const name = CATALOG["core-065"]?.name ?? "";
    const zhName = (chineseJson as unknown as Record<string, { name?: string }>)["core-065"]?.name ?? "";
    expect(name).toBe("Anguish Amulet");
    expect(t(`${name}: choose one`)).toBe(`${zhName}：选择一项`);
    expect(t(`${name}: choose twice (1 of 2)`)).toBe(`${zhName}：选择两次（第1次，共2次）`);
    expect(t(`${name}: choose twice (2 of 2)`)).toBe(`${zhName}：选择两次（第2次，共2次）`);
  });

  it("R711000 the t() guard names the file and line of a literal with no entry, in either branch of a conditional", () => {
    const probe = join(SRC, "probe.tsx");
    const text = [
      'const a = t("Your turn");',
      'const b = t("Some new sentence");',
      'const c = t(won ? "Victory" : `Another new sentence`, { n: 1 });',
      "const d = t(label);",
      'const e = other("Not wrapped in t");',
      'const f = t(field?.label ?? "Some board label");',
      'const g = t(cached || "Some art label");',
      'const h = together(one ? "Your turn" : "Some {link} sentence", "Some link");',
    ].join("\n");
    expect(sentencesIn(probe, text).map(({ key }) => key)).toEqual([
      "Your turn",
      "Some new sentence",
      "Victory",
      "Another new sentence",
      "Some board label",
      "Some art label",
      "Your turn",
      "Some {link} sentence",
      "Some link",
    ]);
    expect(untranslated(sentencesIn(probe, text))).toEqual([
      'probe.tsx:2: "Some new sentence"',
      'probe.tsx:3: "Another new sentence"',
      'probe.tsx:6: "Some board label"',
      'probe.tsx:7: "Some art label"',
      'probe.tsx:8: "Some {link} sentence"',
      'probe.tsx:8: "Some link"',
    ]);
    const walked = sources(SRC).map((path) => relative(SRC, path));
    expect(walked).toContain(join("i18n", "i18n.ts"));
    expect(walked.filter((path) => /\.test\.tsx?$/u.test(path) || path.startsWith(join("wire", "generated")))).toEqual([]);
  });

const AMOUNT_PARAMS = new Set(["jlore", "price", "shortfall", "embers", "score", "xp", "games", "found", "total", "page"]);

/**
 * A param name the amount-grouping scan deliberately does not watch, with its one-line reason (R711000).
 * A future edit that starts watching one of these fails `R711000 the KEEP names are not watched` below,
 * so the rename is triaged instead of silently flagging clocks, names, costs and identifiers.
 */
const KEEP_RAW: Readonly<Record<string, string>> = {
  count: "`Intl.PluralRules` reads the plain number, so a grouped string would pick the wrong plural (R711000)",
  cost: "a card's cost is a game term (X stays a letter), not a counted amount (R711000)",
  number: '"Deck {number}", "Trio {number}" and "(copy {number})" number the deck, they count nothing (R711000)',
  seed: "a run's seed is an identifier the player copies back, not an amount (R711000)",
  season: '"Season {season}" names the season the server sent, as a string (R711000)',
  time: '"Next quest in {time}", "Time: {time}" and "Disconnected … in {time}" own their digits through countdownWords, formatElapsedTime or formatClock (R711000, R439)',
  when: '"Last seen {when}" reads through agoWords, which owns its words (R711000)',
  date: '"{date} · Best level …" reads through formatDay, which owns its digits (R711000)',
};

function groupedAmount(value: ts.Expression | undefined): boolean {
  return (
    value !== undefined &&
    ts.isCallExpression(value) &&
    ts.isIdentifier(value.expression) &&
    value.expression.text === "formatNumber"
  );
}

/** Whether `params` is a `grouped({...})` whole-object call: `stats/showcase.ts` groups every count inside that
 * helper, so the scan trusts the name (matched by name, as the helper is local to that module). */
function isGroupedCall(params: ts.Expression): boolean {
  return ts.isCallExpression(params) && ts.isIdentifier(params.expression) && params.expression.text === "grouped";
}

/**
 * Each `t()` amount printed bare, as `file:line`: a params object with a `jlore`, `price`, `shortfall`, `embers`,
 * `score`, `xp`, `games`, `found`, `total` or `page` key not valued by `formatNumber(…)` (shorthand `{ price }`
 * included), or a whole-object call to anything but `grouped(…)`. Other params, like a card's `{cost}` or a
 * deck's `{number}`, are left alone (see `KEEP_RAW`); so are `{n}`, `{won}` and the other showcase names, which
 * are too generic or reach the sentence pre-grouped in a local (`game/Prompt.tsx`'s plague `n`).
 */
function ungroupedAmounts(path: string, text: string): string[] {
  // Neither doc comments (the walk never enters one) nor parent pointers (it goes down only, and `getStart` is
  // handed the file): the same calls, parsed in less time.
  const options = { languageVersion: ts.ScriptTarget.Latest, jsDocParsingMode: ts.JSDocParsingMode.ParseNone };
  const file = ts.createSourceFile(path, text, options, false, path.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  const out: string[] = [];
  const visit = (node: ts.Node): void => {
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && node.expression.text === "t") {
      const params = node.arguments[1];
      if (params !== undefined && !isGroupedCall(params) && ts.isObjectLiteralExpression(params)) {
        for (const prop of params.properties) {
          if (!ts.isPropertyAssignment(prop) && !ts.isShorthandPropertyAssignment(prop)) continue;
          const name = ts.isIdentifier(prop.name) ? prop.name.text : ts.isStringLiteral(prop.name) ? prop.name.text : null;
          if (name === null || !AMOUNT_PARAMS.has(name)) continue;
          const value = ts.isPropertyAssignment(prop) ? prop.initializer : undefined;
          if (!groupedAmount(value)) {
            const line = file.getLineAndCharacterOfPosition(prop.getStart(file)).line + 1;
            out.push(`${relative(SRC, path)}:${String(line)} passes {${name}} without formatNumber`);
          }
        }
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return out;
}

const COUNT_FIELDS = new Set(["games", "wins", "losses", "draws", "totalDestroyed", "totalDefeated"]);

function bareCount(value: ts.Expression): string | null {
  let node = value;
  while (ts.isParenthesizedExpression(node)) node = node.expression;
  if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken) node = node.left;
  return ts.isPropertyAccessExpression(node) && COUNT_FIELDS.has(node.name.text) ? node.name.text : null;
}

function ungroupedCounts(path: string, text: string): string[] {
  const options = { languageVersion: ts.ScriptTarget.Latest, jsDocParsingMode: ts.JSDocParsingMode.ParseNone };
  const file = ts.createSourceFile(path, text, options, true, ts.ScriptKind.TSX);
  const out: string[] = [];
  const visit = (node: ts.Node): void => {
    if (ts.isJsxExpression(node) && !ts.isJsxAttribute(node.parent) && node.expression !== undefined) {
      const name = bareCount(node.expression);
      if (name !== null) {
        const line = file.getLineAndCharacterOfPosition(node.getStart(file)).line + 1;
        out.push(`${relative(SRC, path)}:${String(line)} renders {${name}} without formatNumber`);
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return out;
}

describe("R711000 grouped amounts", () => {
  it("R711000 the amount-grouping scan fails naming file and line", () => {
    const probe = join(SRC, "probe.tsx");
    expect(
      ungroupedAmounts(
        probe,
        [
          'const a = t("{jlore} Jlore", { jlore: n });',
          "const b = t(`{price} Jlore`, { price: formatNumber(price) });",
          'const c = t("Short by {shortfall} Jlore", { shortfall: String(short) });',
          'const d = t("{count} packs", { count: 5 });',
          'const e = t("Field guide {found}/{total}", { found: met.length, total: FIELD_GUIDE.length });',
          'const f = t("Page {page}", { page: playerPage });',
          'const g = t("Pay ({cost})", { cost: face.cost.text });',
          "const h = t('{found} of {total} found', grouped({ found, total }));",
          'const i = t("{found} of {total} found", { found: 3, total: 48 });',
        ].join("\n"),
      ),
    ).toEqual([
      "probe.tsx:1 passes {jlore} without formatNumber",
      "probe.tsx:3 passes {shortfall} without formatNumber",
      "probe.tsx:5 passes {found} without formatNumber",
      "probe.tsx:5 passes {total} without formatNumber",
      "probe.tsx:6 passes {page} without formatNumber",
      "probe.tsx:9 passes {found} without formatNumber",
      "probe.tsx:9 passes {total} without formatNumber",
    ]);
  });

  it("R711000 every amount the client prints under a grouped name passes through formatNumber", () => {
    // Amounts read grouped everywhere else (the Jlore pill, the run-over `Score: {score}`), so a `t()` call filling one under these names passes it
    // through `formatNumber`: a bare number would print ungrouped here and grouped elsewhere. A whole-object `grouped({…})` call passes too
    // (`stats/showcase.ts` groups every count inside it). An amount under any other name gets past this scan and is grouped by hand at its call
    // site; `KEEP_RAW` lists the names left raw on purpose, and `{n}`, `{won}` and the other showcase names stay out because they are generic
    // or reach the sentence pre-grouped in a local (`game/Prompt.tsx`'s plague `n`).
    const files = sources(SRC);
    const flagged = files.flatMap((path) => {
      const text = readFileSync(path, "utf8");
      return text.includes("t(") ? ungroupedAmounts(path, text) : [];
    });
    expect(flagged).toEqual([]);
  });

  it("R711000 the count-grouping scan fails naming file and line", () => {
    const probe = join(SRC, "probe.tsx");
    expect(
      ungroupedCounts(
        probe,
        [
          "const a = <td>{card.games}</td>;",
          "const b = <dd>{formatNumber(card.games)}</dd>;",
          "const c = <td>{p.funStats?.totalDestroyed ?? 0}</td>;",
          "const d = <div data-you={you.wins} aria-pressed={cols.games} />;",
          "const e = <span>{row.cost}</span>;",
        ].join("\n"),
      ),
    ).toEqual(["probe.tsx:1 renders {games} without formatNumber", "probe.tsx:3 renders {totalDestroyed} without formatNumber"]);
  });

  it("R711000 every games, wins, losses, draws, destroyed and defeated count a page renders passes through formatNumber", () => {
    // The stats page, its card Statistics block and the landing's "Your table" printed bare numbers beside grouped ones (#6413). A count under
    // another field name, or read into a local first, gets past this scan.
    const flagged = sources(SRC)
      .filter((path) => path.endsWith(".tsx"))
      .flatMap((path) => ungroupedCounts(path, readFileSync(path, "utf8")));
    expect(flagged).toEqual([]);
  });

  it("R711000 the KEEP names are not watched, each with its reason", () => {
    // A name the scan watches and the table keeps raw would flag the clocks, names, costs and identifiers it
    // deliberately leaves alone, so watching one fails here with the name instead of somewhere in the scan.
    for (const [name, why] of Object.entries(KEEP_RAW)) {
      expect(why.length, name).toBeGreaterThan(0);
      expect(why, name).toMatch(/\bR\d+/);
      expect(AMOUNT_PARAMS.has(name), `${name}: watched, but KEEP_RAW keeps it raw`).toBe(false);
    }
  });
});

  it("R711000 a useMemo that translates lists the locale in its deps", () => {
    // A memo that reads the reader's language must rebuild on a switch (#6312): without the locale in its deps it keeps the old language's words
    // until the screen is left. Only direct calls are seen: a memo calling a helper that translates inside it (as `dayDeckChoice` did) passes,
    // and `useCallback` bodies run when called, out of scope.
    const TRANSLATING = new Set(["t", "readerName", "readerNameOf", "readerTerms", "readerDef", "readerComma", "listSeparator", "chineseName", "drawnName"]);
    const translatingName = (node: ts.Node): string | null => {
      if (!ts.isCallExpression(node) || !ts.isIdentifier(node.expression)) return null;
      const name = node.expression.text;
      return TRANSLATING.has(name) || name.startsWith("format") ? name : null;
    };
    const namesLocale = (deps: ts.Expression | undefined): boolean => {
      if (deps === undefined || !ts.isArrayLiteralExpression(deps)) return false;
      return deps.elements.some((element) => {
        let found = false;
        const visit = (node: ts.Node): void => {
          if (ts.isIdentifier(node) && node.text === "locale") found = true;
          ts.forEachChild(node, visit);
        };
        visit(element);
        return found;
      });
    };
    const flagged: string[] = [];
    for (const path of sources(SRC)) {
      const text = readFileSync(path, "utf8");
      if (!text.includes("useMemo")) continue;
      // The same calls as the literal scan, parsed faster.
      const options = { languageVersion: ts.ScriptTarget.Latest, jsDocParsingMode: ts.JSDocParsingMode.ParseNone };
      const file = ts.createSourceFile(path, text, options, false, path.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
      const visit = (node: ts.Node): void => {
        if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && node.expression.text === "useMemo") {
          const [callback, deps] = node.arguments;
          const calls = new Set<string>();
          if (callback !== undefined && (ts.isArrowFunction(callback) || ts.isFunctionExpression(callback))) {
            const inner = (nested: ts.Node): void => {
              const name = translatingName(nested);
              if (name !== null) calls.add(name);
              ts.forEachChild(nested, inner);
            };
            inner(callback);
          }
          if (calls.size > 0 && !namesLocale(deps)) {
            const line = file.getLineAndCharacterOfPosition(node.getStart(file)).line + 1;
            flagged.push(`${relative(SRC, path)}:${String(line)} calls ${[...calls].sort().join(", ")}`);
          }
        }
        ts.forEachChild(node, visit);
      };
      visit(file);
    }
    expect(flagged).toEqual([]);
  });
});

function returnsTranslation(node: ts.Expression): boolean {
  if (ts.isParenthesizedExpression(node)) return returnsTranslation(node.expression);
  if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && node.expression.text === "t") return true;
  if (ts.isConditionalExpression(node)) return returnsTranslation(node.whenTrue) || returnsTranslation(node.whenFalse);
  if (
    ts.isBinaryExpression(node) &&
    (node.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken ||
      node.operatorToken.kind === ts.SyntaxKind.BarBarToken ||
      node.operatorToken.kind === ts.SyntaxKind.AmpersandAmpersandToken)
  ) {
    return returnsTranslation(node.left) || returnsTranslation(node.right);
  }
  return false;
}

/** Whether `body` hands back a translated sentence: an arrow's expression body, or a block's own `return`. A nested function's returns are its own. */
function bodyReturnsTranslation(body: ts.ConciseBody): boolean {
  if (!ts.isBlock(body)) return returnsTranslation(body);
  let found = false;
  const visit = (node: ts.Node): void => {
    if (found) return;
    if (ts.isReturnStatement(node)) {
      if (node.expression !== undefined && returnsTranslation(node.expression)) found = true;
      return;
    }
    if (ts.isFunctionDeclaration(node) || ts.isFunctionExpression(node) || ts.isArrowFunction(node)) return;
    ts.forEachChild(node, visit);
  };
  visit(body);
  return found;
}

function helpersDeclared(file: ts.SourceFile): string[] {
  const out: string[] = [];
  const visit = (node: ts.Node): void => {
    if (
      ts.isFunctionDeclaration(node) &&
      node.name !== undefined &&
      node.body !== undefined &&
      bodyReturnsTranslation(node.body)
    ) {
      out.push(node.name.text);
    } else if (
      ts.isVariableDeclaration(node) &&
      ts.isIdentifier(node.name) &&
      node.initializer !== undefined &&
      ts.isArrowFunction(node.initializer) &&
      bodyReturnsTranslation(node.initializer.body)
    ) {
      out.push(node.name.text);
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return out;
}

function translatingHelpers(path: string, text: string): string[] {
  // Neither doc comments (the walk never enters one) nor parent pointers (it goes down only, and `getStart` is
  // handed the file): the same calls, parsed in less time.
  const options = { languageVersion: ts.ScriptTarget.Latest, jsDocParsingMode: ts.JSDocParsingMode.ParseNone };
  const file = ts.createSourceFile(path, text, options, false, path.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  return helpersDeclared(file);
}

const STATE_CALL = /^(?:set[A-Z][A-Za-z]*|useState)$/u;

const STATE_CALL_LIKE = /\b(?:set[A-Z][A-Za-z]*|useState)\s*\(/u;

/**
 * Whether the value a setter or `useState` stores translates while stored: a `t(…)` or translating-helper call (direct argument), a branch of
 * `?:`, `&&`, `||` or `??`, an arrow's expression body, or a block body's own `return`. A closure that translates later (`DeckEditor.tsx:191`)
 * and a stored object drawn through a helper (`replayFailureText(failed)`) stay allowed.
 */
function storesTranslation(arg: ts.Expression, isHelper: (name: string) => boolean): boolean {
  if (ts.isParenthesizedExpression(arg)) return storesTranslation(arg.expression, isHelper);
  if (ts.isCallExpression(arg) && ts.isIdentifier(arg.expression)) {
    return arg.expression.text === "t" || isHelper(arg.expression.text);
  }
  if (ts.isConditionalExpression(arg)) return storesTranslation(arg.whenTrue, isHelper) || storesTranslation(arg.whenFalse, isHelper);
  if (
    ts.isBinaryExpression(arg) &&
    (arg.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken ||
      arg.operatorToken.kind === ts.SyntaxKind.BarBarToken ||
      arg.operatorToken.kind === ts.SyntaxKind.AmpersandAmpersandToken)
  ) {
    return storesTranslation(arg.left, isHelper) || storesTranslation(arg.right, isHelper);
  }
  if (ts.isArrowFunction(arg) || ts.isFunctionExpression(arg)) {
    if (!ts.isBlock(arg.body)) return storesTranslation(arg.body, isHelper);
    let found = false;
    const visit = (node: ts.Node): void => {
      if (found) return;
      if (ts.isReturnStatement(node)) {
        if (node.expression !== undefined && storesTranslation(node.expression, isHelper)) found = true;
        return;
      }
      if (ts.isFunctionDeclaration(node) || ts.isFunctionExpression(node) || ts.isArrowFunction(node)) return;
      ts.forEachChild(node, visit);
    };
    visit(arg.body);
    return found;
  }
  return false;
}

function resolveRelativeModule(from: string, spec: string): string | null {
  const base = join(dirname(from), spec);
  for (const candidate of [base, `${base}.ts`, `${base}.tsx`, join(base, "index.ts"), join(base, "index.tsx")]) {
    try {
      if (statSync(candidate).isFile()) return candidate;
    } catch {
      // Missing: the next candidate, or null.
    }
  }
  return null;
}

/**
 * Each name `file` imports from a relative module: the local name, and the file and exported name it answers. A helper reached only through
 * a re-export barrel (`cards/index.ts`) is out of reach: the barrel is the import's target.
 */
function relativeImports(file: ts.SourceFile, from: string): Map<string, { file: string; exported: string }> {
  const out = new Map<string, { file: string; exported: string }>();
  const visit = (node: ts.Node): void => {
    if (
      ts.isImportDeclaration(node) &&
      ts.isStringLiteral(node.moduleSpecifier) &&
      node.moduleSpecifier.text.startsWith(".") &&
      node.importClause !== undefined &&
      !node.importClause.isTypeOnly &&
      node.importClause.namedBindings !== undefined &&
      ts.isNamedImports(node.importClause.namedBindings)
    ) {
      const target = resolveRelativeModule(from, node.moduleSpecifier.text);
      if (target !== null) {
        for (const element of node.importClause.namedBindings.elements) {
          if (!element.isTypeOnly && !out.has(element.name.text)) {
            out.set(element.name.text, { file: target, exported: (element.propertyName ?? element.name).text });
          }
        }
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return out;
}

/** Each `set[A-Z]…(…)` or `useState(…)` argument that stores a sentence translated through a helper the file declares or imports by name, as `file:line`. */
function storedTranslations(path: string, text: string, helpersIn: (file: string) => Set<string>): string[] {
  // Neither doc comments (the walk never enters one) nor parent pointers (it goes down only, and `getStart` is
  // handed the file): the same calls, parsed in less time.
  const options = { languageVersion: ts.ScriptTarget.Latest, jsDocParsingMode: ts.JSDocParsingMode.ParseNone };
  const file = ts.createSourceFile(path, text, options, false, path.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  const local = new Set(helpersDeclared(file));
  const imported = relativeImports(file, path);
  const isHelper = (name: string): boolean => {
    if (local.has(name)) return true;
    const target = imported.get(name);
    return target !== undefined && helpersIn(target.file).has(target.exported);
  };
  const out: string[] = [];
  const visit = (node: ts.Node): void => {
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && STATE_CALL.test(node.expression.text)) {
      if (node.arguments.some((arg) => storesTranslation(arg, isHelper))) {
        const line = file.getLineAndCharacterOfPosition(node.getStart(file)).line + 1;
        out.push(`${relative(SRC, path)}:${String(line)}`);
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return out;
}

describe("R711000 sentences are worded when drawn, not when stored", () => {
  it("R711000 the helper-through-state scan flags a same-file helper, an imported helper, and a block-bodied initializer", () => {
    const probe = join(SRC, "probe.tsx");
    const helpersIn = (file: string): Set<string> =>
      file.endsWith(join("replay", "source.ts")) ? new Set(["replayFailureText"]) : new Set<string>();
    const text = [
      'import { t } from "./i18n.ts";',
      'import { replayFailureText } from "./replay/source.ts";',
      "function refusalOf(cause: unknown): string {",
      "  return t(String(cause));",
      "}",
      "function failureOf(cause: unknown): string {",
      "  return String(cause);",
      "}",
      "function go(cause: unknown, ok: boolean): void {",
      "  setError(refusalOf(cause));",
      "  setNote(ok ? null : refusalOf(cause));",
      "  setLazy(() => refusalOf(cause));",
      "  const [failed] = useState(replayFailureText(cause));",
      "  const [held] = useState<string | null>(() => {",
      "    if (ok) return null;",
      "    return t(String(cause));",
      "  });",
      "  setStatus({ say: () => t(String(cause)) });",
      "  setFailure(failureOf(cause));",
      "}",
    ].join("\n");
    expect(storedTranslations(probe, text, helpersIn)).toEqual([
      "probe.tsx:10",
      "probe.tsx:11",
      "probe.tsx:12",
      "probe.tsx:13",
      "probe.tsx:14",
    ]);
  });

  it("R711000 no setter or useState stores a sentence translated through a helper", () => {
    // The #6399 lint sees `t()` written straight into a setter or `useState`, but not a helper calling `t()` inside it (`refusalOf`,
    // `replayFailureText` in #6465) nor a lazy initializer with a block body. A stored English sentence worded when drawn (`{t(error)}`), a closure
    // that translates later and a stored object drawn through a helper stay allowed. Each pass filters on a plain substring first: only files
    // holding `t(` are parsed for helpers, and only those holding a setter-shaped call for stored translations.
    const helperCache = new Map<string, Set<string>>();
    const helpersIn = (file: string): Set<string> => {
      let held = helperCache.get(file);
      if (held === undefined) {
        held = new Set<string>();
        let text: string | null = null;
        try {
          text = readFileSync(file, "utf8");
        } catch {
          // Missing or unreadable: the file declares no helpers.
        }
        if (text !== null && text.includes("t(")) held = new Set(translatingHelpers(file, text));
        helperCache.set(file, held);
      }
      return held;
    };
    const flagged = sources(SRC).flatMap((path) => {
      const text = readFileSync(path, "utf8");
      return STATE_CALL_LIKE.test(text) ? storedTranslations(path, text, helpersIn) : [];
    });
    expect(flagged).toEqual([]);
  });
});

type Deferred = { resolve: (dictionary: Dictionary) => void; reject: (reason: unknown) => void };

/** R7681000: `LOCALES["zh-CN"].load` as each test controls it: every call waits on its own deferred. */
function stalledLoad(): Deferred[] {
  const calls: Deferred[] = [];
  vi.spyOn(LOCALES["zh-CN"] as { load: () => Promise<Dictionary> }, "load").mockImplementation(
    () =>
      new Promise<Dictionary>((resolve, reject) => {
        calls.push({ resolve, reject });
      }),
  );
  return calls;
}

describe("R7681000 the language switch answers while its dictionary loads", () => {
  beforeEach(() => {
    resetLocaleForTests();
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
    resetLocaleForTests();
  });

  it("R7681000 the switch is busy from the tap until the dictionary is in", async () => {
    const calls = stalledLoad();
    const done = setLocale("zh-CN");
    expect(getLocaleSwitch()).toEqual({ switching: "zh-CN", failed: null });
    expect(getLocale()).toBe("en");
    calls[0]?.resolve({ Back: "返回" });
    await expect(done).resolves.toBe("zh-CN");
    expect(getLocaleSwitch()).toEqual({ switching: null, failed: null });
    expect(getLocale()).toBe("zh-CN");
    expect(window.localStorage.getItem("jackioh.locale")).toBe("zh-CN");
  });

  it("R7681000 a load that stalls past LOCALE_LOAD_TIMEOUT_MS keeps the old language and says the switch did not happen", async () => {
    stalledLoad();
    const done = setLocale("zh-CN");
    await vi.advanceTimersByTimeAsync(LOCALE_LOAD_TIMEOUT_MS - 1);
    expect(getLocaleSwitch()).toEqual({ switching: "zh-CN", failed: null });
    await vi.advanceTimersByTimeAsync(1);
    await expect(done).resolves.toBe("en");
    expect(getLocaleSwitch()).toEqual({ switching: null, failed: "zh-CN" });
    expect(getLocale()).toBe("en");
    expect(window.localStorage.getItem("jackioh.locale")).toBeNull();
    expect(isLocaleUnsaved()).toBe(false);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("R7681000 a rejected load answers at once with the same notice", async () => {
    const calls = stalledLoad();
    const done = setLocale("zh-CN");
    calls[0]?.reject(new Error("offline"));
    await expect(done).resolves.toBe("en");
    expect(getLocaleSwitch()).toEqual({ switching: null, failed: "zh-CN" });
    expect(getLocale()).toBe("en");
    expect(vi.getTimerCount()).toBe(0);
  });

  it("R7681000 a chunk that lands after the timeout does not switch the language", async () => {
    const calls = stalledLoad();
    const done = setLocale("zh-CN");
    await vi.advanceTimersByTimeAsync(LOCALE_LOAD_TIMEOUT_MS);
    await done;
    calls[0]?.resolve({ Back: "返回" });
    await vi.advanceTimersByTimeAsync(0);
    expect(getLocale()).toBe("en");
    expect(t("Back")).toBe("Back");
    expect(getLocaleSwitch().failed).toBe("zh-CN");
    expect(window.localStorage.getItem("jackioh.locale")).toBeNull();
  });

  it("R7681000 tapping again after the notice retries and switches when the load now succeeds, clearing the notice", async () => {
    const calls = stalledLoad();
    const first = setLocale("zh-CN");
    await vi.advanceTimersByTimeAsync(LOCALE_LOAD_TIMEOUT_MS);
    await first;
    const second = setLocale("zh-CN");
    expect(getLocaleSwitch()).toEqual({ switching: "zh-CN", failed: null });
    calls[1]?.resolve({ Back: "返回" });
    await expect(second).resolves.toBe("zh-CN");
    expect(getLocaleSwitch()).toEqual({ switching: null, failed: null });
    expect(t("Back")).toBe("返回");
  });

  it("R7681000 a later switch that wins leaves the earlier one without a notice", async () => {
    const calls = stalledLoad();
    const first = setLocale("zh-CN");
    const second = setLocale("zh-CN");
    calls[0]?.reject(new Error("offline"));
    await first;
    expect(getLocaleSwitch()).toEqual({ switching: "zh-CN", failed: null });
    calls[1]?.resolve({});
    await expect(second).resolves.toBe("zh-CN");
    expect(getLocaleSwitch()).toEqual({ switching: null, failed: null });
  });

  it("R7681000 a refused persist still says so after a successful switch, and a failed switch says nothing about storage", async () => {
    const calls = stalledLoad();
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    const ok = setLocale("zh-CN");
    calls[0]?.resolve({});
    await ok;
    expect(isLocaleUnsaved()).toBe(true);
    setItem.mockRestore();
    resetLocaleForTests();
    stalledLoad();
    const stalled = setLocale("zh-CN");
    await vi.advanceTimersByTimeAsync(LOCALE_LOAD_TIMEOUT_MS);
    await stalled;
    expect(isLocaleUnsaved()).toBe(false);
  });

  it("R7681000 a reset during a switch drops the switch and clears its busy state", async () => {
    const calls = stalledLoad();
    const switched = setLocale("zh-CN");
    await expect(resetLocale()).resolves.toBe("en");
    expect(getLocaleSwitch()).toEqual({ switching: null, failed: null });
    calls[0]?.resolve({ Back: "返回" });
    await expect(switched).resolves.toBe("en");
    expect(getLocale()).toBe("en");
    expect(getLocaleSwitch()).toEqual({ switching: null, failed: null });
    expect(window.localStorage.getItem("jackioh.locale")).toBeNull();
  });

  it("R6984000 R7681000 a failed switch leaves an earlier refused persist owed, and Try again keeps the language in force", async () => {
    const calls = stalledLoad();
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    const kept = setLocale("zh-CN");
    calls[0]?.resolve({});
    await kept;
    await setLocale("en");
    expect(isLocaleUnsaved()).toBe(true);
    const stalled = setLocale("zh-CN");
    await vi.advanceTimersByTimeAsync(LOCALE_LOAD_TIMEOUT_MS);
    await expect(stalled).resolves.toBe("en");
    expect(getLocaleSwitch()).toEqual({ switching: null, failed: "zh-CN" });
    expect(isLocaleUnsaved()).toBe(true);
    setItem.mockRestore();
    expect(retryLocalePersist()).toBe(true);
    expect(window.localStorage.getItem("jackioh.locale")).toBe("en");
    expect(getLocaleSwitch().failed).toBe("zh-CN");
  });
});

describe("R7681000 another tab's storage events", () => {
  beforeEach(() => {
    resetLocaleForTests();
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
    resetLocaleForTests();
  });

  /** Another tab's write, as the browser tells this one: storage already holds the new value. */
  function storageEvent(key: string | null): void {
    window.dispatchEvent(new StorageEvent("storage", { key }));
  }

  it("R7681000 another tab's language change loads the dictionary and switches", async () => {
    const calls = stalledLoad();
    const listener = vi.fn<() => void>();
    const stop = subscribeLocale(listener);
    try {
      // Tab A switches; this tab's browser updates storage, then fires the event.
      window.localStorage.setItem(LOCALE_STORAGE_KEY, "zh-CN");
      const setItem = vi.spyOn(Storage.prototype, "setItem");
      storageEvent(LOCALE_STORAGE_KEY);
      expect(getLocaleSwitch()).toEqual({ switching: "zh-CN", failed: null });
      expect(getLocale()).toBe("en");
      calls[0]?.resolve({ "Your turn": "你的回合" });
      await vi.advanceTimersByTimeAsync(0);
      expect(getLocale()).toBe("zh-CN");
      expect(t("Your turn")).toBe("你的回合");
      expect(document.documentElement.lang).toBe("zh-CN");
      expect(listener).toHaveBeenCalled();
      // This tab adopts: it writes neither the choice nor the visits count back.
      expect(setItem).not.toHaveBeenCalled();
      expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBe("zh-CN");
      expect(window.localStorage.getItem(LOCALE_VISITS_STORAGE_KEY)).toBeNull();
    } finally {
      stop();
    }
  });

  it("R7681000 another tab's language change whose load fails shows the failed switch and keeps the language", async () => {
    const calls = stalledLoad();
    const listener = vi.fn<() => void>();
    const stop = subscribeLocale(listener);
    try {
      window.localStorage.setItem(LOCALE_STORAGE_KEY, "zh-CN");
      storageEvent(LOCALE_STORAGE_KEY);
      expect(getLocaleSwitch()).toEqual({ switching: "zh-CN", failed: null });
      calls[0]?.reject(new Error("offline"));
      await vi.advanceTimersByTimeAsync(0);
      expect(getLocaleSwitch()).toEqual({ switching: null, failed: "zh-CN" });
      expect(getLocale()).toBe("en");
      expect(t("Your turn")).toBe("Your turn");
      expect(listener).toHaveBeenCalled();
      expect(isLocaleUnsaved()).toBe(false);
      expect(window.localStorage.getItem(LOCALE_VISITS_STORAGE_KEY)).toBeNull();
    } finally {
      stop();
    }
  });

  it("R7681000 a storage event for an unrelated key, or for the language already in force, loads nothing", async () => {
    window.localStorage.setItem(LOCALE_STORAGE_KEY, "zh-CN");
    await initLocale();
    expect(getLocale()).toBe("zh-CN");
    const calls = stalledLoad();
    const listener = vi.fn<() => void>();
    const stop = subscribeLocale(listener);
    try {
      storageEvent("jackioh.unrelated");
      storageEvent(LOCALE_VISITS_STORAGE_KEY);
      storageEvent(LOCALE_STORAGE_KEY);
      await vi.advanceTimersByTimeAsync(0);
      expect(calls).toHaveLength(0);
      expect(listener).not.toHaveBeenCalled();
      expect(getLocale()).toBe("zh-CN");
    } finally {
      stop();
    }
  });

  it("R7681000 a storage event for the language already loading starts no second load", async () => {
    const calls = stalledLoad();
    // The other tab already wrote its switch; this tab's own tap is still loading it.
    window.localStorage.setItem(LOCALE_STORAGE_KEY, "zh-CN");
    const first = setLocale("zh-CN");
    expect(getLocaleSwitch()).toEqual({ switching: "zh-CN", failed: null });
    storageEvent(LOCALE_STORAGE_KEY);
    await vi.advanceTimersByTimeAsync(0);
    expect(calls).toHaveLength(1);
    calls[0]?.resolve({ "Your turn": "你的回合" });
    await expect(first).resolves.toBe("zh-CN");
    expect(getLocale()).toBe("zh-CN");
    expect(getLocaleSwitch()).toEqual({ switching: null, failed: null });
  });

  it("R6984000 adopting another tab's language clears the unsaved flag", async () => {
    const refused = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    const firstLoad = stalledLoad();
    const first = setLocale("zh-CN");
    firstLoad[0]?.resolve({});
    await first;
    refused.mockRestore();
    expect(getLocale()).toBe("zh-CN");
    expect(isLocaleUnsaved()).toBe(true);
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBeNull();

    // Another tab switches back to English; this tab adopts without persisting.
    const listener = vi.fn<() => void>();
    const stop = subscribeLocale(listener);
    try {
      window.localStorage.setItem(LOCALE_STORAGE_KEY, "en");
      const setItem = vi.spyOn(Storage.prototype, "setItem");
      storageEvent(LOCALE_STORAGE_KEY);
      await vi.advanceTimersByTimeAsync(0);
      expect(getLocale()).toBe("en");
      expect(isLocaleUnsaved()).toBe(false);
      expect(listener).toHaveBeenCalled();
      expect(setItem).not.toHaveBeenCalled();
    } finally {
      stop();
    }
  });

  // #8441 (docs/implicit-states.md, LS14): another tab keeps the very language this tab could not, so
  // storage and memory agree again and nothing refused is owed (R6984000: "a state-replacing storage
  // event clears the flag, so ... other tabs' writes never show it").
  it("R6984000 another tab keeping the language in force clears the unsaved flag", async () => {
    const refused = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    const firstLoad = stalledLoad();
    const first = setLocale("zh-CN");
    firstLoad[0]?.resolve({});
    await first;
    refused.mockRestore();
    expect(isLocaleUnsaved()).toBe(true);

    const listener = vi.fn<() => void>();
    const stop = subscribeLocale(listener);
    try {
      // Another tab picks the same language, and its storage keeps it.
      window.localStorage.setItem(LOCALE_STORAGE_KEY, "zh-CN");
      const setItem = vi.spyOn(Storage.prototype, "setItem");
      storageEvent(LOCALE_STORAGE_KEY);
      await vi.advanceTimersByTimeAsync(0);
      expect(getLocale()).toBe("zh-CN");
      expect(getLocaleSwitch()).toEqual({ switching: null, failed: null });
      expect(isLocaleUnsaved()).toBe(false);
      expect(listener).toHaveBeenCalled();
      expect(setItem).not.toHaveBeenCalled();
    } finally {
      stop();
    }
  });

  it("R1916000 adopting another tab's language leaves the settled visits count alone", async () => {
    const calls = stalledLoad();
    window.localStorage.setItem(LOCALE_VISITS_STORAGE_KEY, "2");
    window.localStorage.setItem(LOCALE_STORAGE_KEY, "zh-CN");
    const setItem = vi.spyOn(Storage.prototype, "setItem");
    const listener = vi.fn<() => void>();
    const stop = subscribeLocale(listener);
    try {
      storageEvent(LOCALE_STORAGE_KEY);
      calls[0]?.resolve({ "Your turn": "你的回合" });
      await vi.advanceTimersByTimeAsync(0);
      expect(getLocale()).toBe("zh-CN");
      expect(listener).toHaveBeenCalled();
      expect(setItem).not.toHaveBeenCalled();
      expect(window.localStorage.getItem(LOCALE_VISITS_STORAGE_KEY)).toBe("2");
    } finally {
      stop();
    }
  });
});

describe("R9596000 a language that is not finished", () => {
  const HIDDEN = (Object.keys(LOCALES) as Locale[]).filter((tag) => !SHOWN_LOCALES.includes(tag));

  beforeEach(() => {
    resetLocaleForTests();
  });

  afterEach(() => {
    vi.restoreAllMocks();
    resetLocaleForTests();
  });

  it("R9596000 a hidden language is not offered, matched, switched to or stored", async () => {
    expect(SHOWN_LOCALES).toEqual(["en", "zh-CN", "es", "pt-BR", "id", "zh-TW", "ja", "ko", "th", "vi", "tr", "fr", "ru"]);
    expect(HIDDEN).toEqual([]);
    // Every language is on, so two stand in for the next unfinished one: each is taken off the list, then put back.
    const shown = SHOWN_LOCALES as Locale[];
    const all = [...shown];
    onTestFinished(() => void shown.splice(0, shown.length, ...all));
    for (const tag of ["ja", "ru"] as const) {
      shown.splice(0, shown.length, ...all.filter((other) => other !== tag));
      const load = vi.spyOn(LOCALES[tag] as { load: () => Promise<Dictionary> }, "load");
      expect(parseLocale(tag), tag).toBeNull();
      expect(bestLocale([tag]), tag).toBe("en");

      await expect(setLocale(tag), tag).resolves.toBe("en");
      expect(getLocaleSwitch(), tag).toEqual({ switching: null, failed: null });
      expect(window.localStorage.getItem(LOCALE_STORAGE_KEY), tag).toBeNull();

      // One an older build or a hand left in storage: the boot and another tab's event both pass it over.
      window.localStorage.setItem(LOCALE_STORAGE_KEY, tag);
      await initLocale();
      expect(getLocale(), tag).toBe("en");
      const stop = subscribeLocale(() => undefined);
      window.dispatchEvent(new StorageEvent("storage", { key: LOCALE_STORAGE_KEY }));
      expect(getLocaleSwitch().switching, tag).toBeNull();
      stop();
      window.localStorage.removeItem(LOCALE_STORAGE_KEY);
      expect(document.documentElement.lang, tag).toBe("en");
      expect(load, tag).not.toHaveBeenCalled();
    }
  });

  it("R9602000 a Spanish browser opens in Spanish, and a reader of another picks it", async () => {
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["es-419", "en"]);
    await initLocale();
    expect(getLocale()).toBe("es");
    expect(document.documentElement.lang).toBe("es");
    expect([t("Settings"), t("{count} cards", { count: 3 })]).toEqual(["Ajustes", "3 cartas"]);
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY), "the browser's pick is not written down").toBeNull();

    resetLocaleForTests();
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["en-US"]);
    await initLocale();
    expect(getLocale()).toBe("en");
    await expect(setLocale("es")).resolves.toBe("es");
    expect([t("Settings"), window.localStorage.getItem(LOCALE_STORAGE_KEY)]).toEqual(["Ajustes", "es"]);
  });

  it("R9596000 a Portuguese browser opens in Portuguese, and a reader of another picks it", async () => {
    for (const tag of ["pt-BR", "pt-PT"]) {
      resetLocaleForTests();
      vi.spyOn(window.navigator, "languages", "get").mockReturnValue([tag, "en"]);
      await initLocale();
      expect(getLocale(), tag).toBe("pt-BR");
      expect(document.documentElement.lang, tag).toBe("pt-BR");
      expect([t("Settings"), t("{count} cards", { count: 3 })], tag).toEqual(["Configurações", "3 cartas"]);
      expect(window.localStorage.getItem(LOCALE_STORAGE_KEY), "the browser's pick is not written down").toBeNull();
    }

    resetLocaleForTests();
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["en-US"]);
    await initLocale();
    expect(getLocale()).toBe("en");
    await expect(setLocale("pt-BR")).resolves.toBe("pt-BR");
    expect([t("Settings"), window.localStorage.getItem(LOCALE_STORAGE_KEY)]).toEqual(["Configurações", "pt-BR"]);
  });

  it("R9596000 an Indonesian browser opens in Indonesian, and a reader of another picks it", async () => {
    // Older Android browsers name Indonesian by its former code, `in`.
    for (const tag of ["id-ID", "in-ID"]) {
      resetLocaleForTests();
      vi.spyOn(window.navigator, "languages", "get").mockReturnValue([tag, "en"]);
      await initLocale();
      expect(getLocale(), tag).toBe("id");
      expect(document.documentElement.lang, tag).toBe("id");
      expect([t("Settings"), t("{count} cards", { count: 3 })], tag).toEqual(["Pengaturan", "3 kartu"]);
      expect(window.localStorage.getItem(LOCALE_STORAGE_KEY), "the browser's pick is not written down").toBeNull();
    }

    resetLocaleForTests();
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["en-US"]);
    await initLocale();
    expect(getLocale()).toBe("en");
    await expect(setLocale("id")).resolves.toBe("id");
    expect([t("Settings"), window.localStorage.getItem(LOCALE_STORAGE_KEY)]).toEqual(["Pengaturan", "id"]);
  });

  it("R9596000 a Japanese browser opens in Japanese, and a reader of another picks it", async () => {
    for (const tag of ["ja", "ja-JP"]) {
      resetLocaleForTests();
      vi.spyOn(window.navigator, "languages", "get").mockReturnValue([tag, "en"]);
      await initLocale();
      expect(getLocale(), tag).toBe("ja");
      expect(document.documentElement.lang, tag).toBe("ja");
      expect([t("Settings"), t("{count} cards", { count: 1 }), t("{count} cards", { count: 3 })], tag).toEqual(["設定", "1枚", "3枚"]);
      expect(window.localStorage.getItem(LOCALE_STORAGE_KEY), "the browser's pick is not written down").toBeNull();
    }

    resetLocaleForTests();
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["en-US"]);
    await initLocale();
    expect(getLocale()).toBe("en");
    await expect(setLocale("ja")).resolves.toBe("ja");
    expect([t("Settings"), window.localStorage.getItem(LOCALE_STORAGE_KEY)]).toEqual(["設定", "ja"]);
  });

  it("R9596000 a Russian browser opens in Russian, and a reader of another picks it", async () => {
    for (const tag of ["ru", "ru-RU"]) {
      resetLocaleForTests();
      vi.spyOn(window.navigator, "languages", "get").mockReturnValue([tag, "en"]);
      await initLocale();
      expect(getLocale(), tag).toBe("ru");
      expect(document.documentElement.lang, tag).toBe("ru");
      expect([t("Settings"), t("{count} cards", { count: 1 }), t("{count} cards", { count: 2 }), t("{count} cards", { count: 5 })], tag).toEqual(["Настройки", "1 карта", "2 карты", "5 карт"]);
      expect(window.localStorage.getItem(LOCALE_STORAGE_KEY), "the browser's pick is not written down").toBeNull();
    }

    resetLocaleForTests();
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["en-US"]);
    await initLocale();
    expect(getLocale()).toBe("en");
    await expect(setLocale("ru")).resolves.toBe("ru");
    expect([t("Settings"), window.localStorage.getItem(LOCALE_STORAGE_KEY)]).toEqual(["Настройки", "ru"]);
  });

  it("R9596000 a Traditional Chinese browser opens in Traditional, and a reader of another picks it", async () => {
    const opens = async (tag: string): Promise<Locale> => {
      resetLocaleForTests();
      vi.spyOn(window.navigator, "languages", "get").mockReturnValue([tag, "en"]);
      await initLocale();
      expect(window.localStorage.getItem(LOCALE_STORAGE_KEY), "the browser's pick is not written down").toBeNull();
      return getLocale();
    };
    for (const tag of ["zh-TW", "zh-HK", "zh-Hant"]) {
      expect(await opens(tag), tag).toBe("zh-TW");
      expect(document.documentElement.lang, tag).toBe("zh-TW");
      expect([t("Settings"), t("{count} cards", { count: 3 })], tag).toEqual(["設定", "3張牌"]);
    }
    for (const tag of ["zh-CN", "zh"]) expect(await opens(tag), tag).toBe("zh-CN");

    expect(await opens("en-US")).toBe("en");
    await expect(setLocale("zh-TW")).resolves.toBe("zh-TW");
    expect([t("Settings"), window.localStorage.getItem(LOCALE_STORAGE_KEY)]).toEqual(["設定", "zh-TW"]);
  });

  it("R9596000 a Vietnamese browser opens in Vietnamese, and a reader of another picks it", async () => {
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["vi-VN", "en"]);
    await initLocale();
    expect(getLocale()).toBe("vi");
    expect(document.documentElement.lang).toBe("vi");
    expect([t("Settings"), t("{count} cards", { count: 3 })]).toEqual(["Cài đặt", "3 lá"]);
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY), "the browser's pick is not written down").toBeNull();

    resetLocaleForTests();
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["en-US"]);
    await initLocale();
    expect(getLocale()).toBe("en");
    await expect(setLocale("vi")).resolves.toBe("vi");
    expect([t("Settings"), window.localStorage.getItem(LOCALE_STORAGE_KEY)]).toEqual(["Cài đặt", "vi"]);
  });

  it("#9610 a Korean browser opens in Korean, and a reader of another picks it", async () => {
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["ko-KR", "en"]);
    await initLocale();
    expect(getLocale()).toBe("ko");
    expect(document.documentElement.lang).toBe("ko");
    expect([t("Settings"), t("{count} cards", { count: 3 })]).toEqual(["설정", "카드 3장"]);
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY), "the browser's pick is not written down").toBeNull();

    resetLocaleForTests();
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["en-US"]);
    await initLocale();
    expect(getLocale()).toBe("en");
    await expect(setLocale("ko")).resolves.toBe("ko");
    expect([t("Settings"), window.localStorage.getItem(LOCALE_STORAGE_KEY)]).toEqual(["설정", "ko"]);
  });

  it("R9596000 a Thai browser opens in Thai, and a reader of another picks it", async () => {
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["th-TH", "en"]);
    await initLocale();
    expect(getLocale()).toBe("th");
    expect(document.documentElement.lang).toBe("th");
    expect([t("Settings"), t("{count} cards", { count: 3 })]).toEqual(["ตั้งค่า", "การ์ด 3 ใบ"]);
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY), "the browser's pick is not written down").toBeNull();

    resetLocaleForTests();
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["en-US"]);
    await initLocale();
    expect(getLocale()).toBe("en");
    await expect(setLocale("th")).resolves.toBe("th");
    expect([t("Settings"), window.localStorage.getItem(LOCALE_STORAGE_KEY)]).toEqual(["ตั้งค่า", "th"]);
  });

  it("R9596000 a Turkish browser opens in Turkish, and a reader of another picks it", async () => {
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["tr-TR", "en"]);
    await initLocale();
    expect(getLocale()).toBe("tr");
    expect(document.documentElement.lang).toBe("tr");
    expect([t("Settings"), t("{count} cards", { count: 3 })]).toEqual(["Ayarlar", "3 kart"]);
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY), "the browser's pick is not written down").toBeNull();

    resetLocaleForTests();
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["en-US"]);
    await initLocale();
    expect(getLocale()).toBe("en");
    await expect(setLocale("tr")).resolves.toBe("tr");
    expect([t("Settings"), window.localStorage.getItem(LOCALE_STORAGE_KEY)]).toEqual(["Ayarlar", "tr"]);
  });

  it("R9596000 a French browser opens in French, and a reader of another picks it", async () => {
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["fr-CA", "en"]);
    await initLocale();
    expect(getLocale()).toBe("fr");
    expect(document.documentElement.lang).toBe("fr");
    expect([t("Settings"), t("{count} cards", { count: 1 }), t("{count} cards", { count: 3 })]).toEqual(["Réglages", "1 carte", "3 cartes"]);
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY), "the browser's pick is not written down").toBeNull();

    resetLocaleForTests();
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["en-US"]);
    await initLocale();
    expect(getLocale()).toBe("en");
    await expect(setLocale("fr")).resolves.toBe("fr");
    expect([t("Settings"), window.localStorage.getItem(LOCALE_STORAGE_KEY)]).toEqual(["Réglages", "fr"]);
  });

  it("R9596000 the browser's tags match their language once it is on", () => {
    const all = Object.keys(LOCALES) as Locale[];
    const best = (tag: string): Locale => bestLocale([tag], all);
    for (const tag of ["zh-TW", "zh-HK", "zh-MO", "zh-Hant", "zh-Hant-HK", "ZH-hant-tw"]) expect(best(tag), tag).toBe("zh-TW");
    for (const tag of ["zh", "zh-CN", "zh-SG", "zh-Hans", "zh-Hans-HK"]) expect(best(tag), tag).toBe("zh-CN");
    expect(["es", "es-419", "es-MX", "pt", "pt-PT", "pt-BR", "in", "in-ID", "id"].map(best)).toEqual(["es", "es", "es", "pt-BR", "pt-BR", "pt-BR", "id", "id", "id"]);
    expect(["ko-KR", "th-TH", "vi-VN", "tr-TR", "en-GB"].map(best)).toEqual(["ko", "th", "vi", "tr", "en"]);
    expect(["ja", "ja-JP"].map(best)).toEqual(["ja", "ja"]);
    expect(["fr", "fr-FR", "fr-CA"].map(best)).toEqual(["fr", "fr", "fr"]);
    expect(["ru", "ru-RU", "ru-KZ"].map(best)).toEqual(["ru", "ru", "ru"]);
    expect(best("est"), "a tag is matched by its parts").toBe("en");
    expect(bestLocale(["de", "vi", "en"], all), "the browser's order holds").toBe("vi");
  });

  it("#9670 no space stands between two Chinese or Japanese sentences", () => {
    for (const tag of ["zh-CN", "zh-TW", "ja"] as const) {
      setLocaleForTests(tag, {});
      expect(sentenceGap(), tag).toBe("");
    }
    setLocaleForTests("es", {});
    expect(sentenceGap()).toBe(" ");
    resetLocaleForTests();
    expect(sentenceGap()).toBe(" ");
  });

  // docs/i18n.md: one card has one name, everywhere it appears. The cards run ships the name in the language's card file, so a
  // screen that says another one names a card there is none of.
  it("#9670 a card has one name on the screens and in its language's card file", () => {
    // The interface's "Burn" is the counter, its "Exile" the zone and its "Duo" a mark, so a language may name the
    // card of the same English word apart (language-data.test.ts says why Traditional Chinese does). Its "Copper" is a border
    // and its "Silver" and "Gold" are ranks, where the cards of those names are coins.
    // The Russian "Undo" is the button's infinitive, where the card of that name is the act, a noun.
    // Turkish writes the Undo button, the "Clockwork" card back and the "Second Wind" statistic in a sentence's small letters.
    const homonyms = new Set(["es Burn", "th Burn", "fr Burn", "ru Undo", "zh-TW Exile", "id Exile", "ko Exile", "th Exile", "zh-TW Duo", "zh-TW Copper", "zh-TW Silver", "zh-TW Gold", "ja Copper", "ja Silver", "ja Gold", "ko Copper", "ko Silver", "ko Gold", "tr Burn", "tr Undo", "tr Clockwork", "tr Second Wind"]);
    const folder = join(SRC, "../../../crates/cards/languages");
    const wrong: string[] = [];
    let compared = 0;
    for (const file of readdirSync(folder).filter((name) => name.endsWith(".json"))) {
      const tag = file.replace(/\.json$/, "");
      const { cards = {} } = JSON.parse(readFileSync(join(folder, file), "utf8")) as { cards?: Record<string, { name?: string }> };
      const sentences = JSON.parse(readFileSync(join(SRC, "i18n", file), "utf8")) as Dictionary;
      for (const [id, { name }] of Object.entries(cards)) {
        const english = CATALOG[id]?.name;
        const said = english === undefined ? undefined : sentences[english];
        if (english === undefined || said === undefined || name === undefined || homonyms.has(`${tag} ${english}`)) continue;
        compared += 1;
        if (said !== name) wrong.push(`${tag} ${id} ${english}: ${name} on the card, ${JSON.stringify(said)} on the screens`);
      }
    }
    expect(compared).toBeGreaterThan(0);
    expect(wrong).toEqual([]);
  });

  it("#9612 a Thai sentence about a hit says damage, not an attack", () => {
    // A review found Unan's "A hit that would kill" read as an attack's alone: a Trap's or a Spell's damage counts too.
    const sentences = Object.entries(JSON.parse(readFileSync(join(SRC, "i18n/th.json"), "utf8")) as Dictionary);
    const hits = sentences.filter(([key]) => /\b(a|each|every|first) hit\b/i.test(key) && !/attack/i.test(key));
    expect(hits.length).toBeGreaterThan(0);
    expect(hits.filter(([, said]) => JSON.stringify(said).includes("การโจมตี"))).toEqual([]);
  });

  it("#9670 a Japanese sentence that names a card says the card's whole name", () => {
    // A review found "Summon a Ready… I'm on your opponent's side" read as a card called "I'm on your opponent's side".
    // One-word names are left out: most are also plain words ("Burn").
    const { cards } = JSON.parse(readFileSync(join(SRC, "../../../crates/cards/languages/ja.json"), "utf8")) as { cards: Record<string, { name?: string }> };
    const sentences = Object.entries(JSON.parse(readFileSync(join(SRC, "i18n/ja.json"), "utf8")) as Dictionary);
    const named = Object.entries(cards).flatMap(([id, { name }]) => {
      const english = CATALOG[id]?.name;
      if (name === undefined || english === undefined || !english.includes(" ")) return [];
      const whole = new RegExp(`(?<!\\w)${english.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(?!\\w)`);
      return sentences.filter(([key]) => key !== english && whole.test(key)).map(([key, value]) => ({ key, name, said: JSON.stringify(value) }));
    });
    expect(named.map(({ key }) => key)).toContain("Start of combat: Summon a Ready… I'm on your opponent's side.");
    expect(named.filter(({ name, said }) => !said.includes(name))).toEqual([]);
  });

  it("#9670 Japanese says each of these terms one way on the screens and on the cards", () => {
    // A review found each of these beside the settled word: the second wording is the key, the one to use its value.
    const settled: Record<string, string> = {
      位置変更: "表示形式の変更",
      カード裏面: "カードバック",
      全ランダム: "オールランダム",
      レア度: "レアリティ",
      機器: "端末",
      チームメイト: "仲間",
      コントラプション: "カラクリ装置",
      スカウト罠: "スカウトトラップ",
      デイリー対戦: "デイリー試合",
      各自分の: "自分の各",
      右の家: "正しい家",
      虚栄カード: "Vaingloriousカード",
      立っている間: "カウンターが残っている間",
      スモーク: "煙",
      偉大なるクリップ理論: "大クリップ理論",
      BUSTEDカード: "壊れカード",
      市場は空: "マーケットプレイスは空",
    };
    const files = [join(SRC, "i18n/ja.json"), join(SRC, "../../../crates/cards/languages/ja.json")];
    const wrong = files.flatMap((file) => {
      const text = readFileSync(file, "utf8");
      return Object.entries(settled).flatMap(([other, word]) => (text.includes(other) ? [`${file}: ${other}, say ${word}`] : []));
    });
    // The tier is 階級; ティア stands only inside the card name パランティア (Palantir).
    for (const file of files) if (/(?<!パラン)ティア/.test(readFileSync(file, "utf8"))) wrong.push(`${file}: ティア, say 階級`);
    expect(wrong).toEqual([]);
    const sentences = JSON.parse(readFileSync(join(SRC, "i18n/ja.json"), "utf8")) as Record<string, string>;
    const copies = Object.entries(sentences).filter(([key]) => /\bplain cop(y|ies)\b/.test(key));
    expect(copies.length).toBeGreaterThan(0);
    expect(copies.filter(([, value]) => !value.includes(`${sentences["Plain"]}コピー`))).toEqual([]);
  });

  it("#9670 Japanese keeps apart two English sentences that mean different things", () => {
    const sentences = JSON.parse(readFileSync(join(SRC, "i18n/ja.json"), "utf8")) as Dictionary;
    const apart = [
      ["Start of turn", "Start of shop"],
      ["End of turn", "End of shop"],
      ["Statistics", "Stats"],
      ["You're playing a game right now.", "They're playing a game right now."],
    ] as const;
    for (const [one, other] of apart) {
      expect(sentences[one], one).toBeTruthy();
      expect(sentences[other], other).toBeTruthy();
      expect(sentences[other], `${one} / ${other}`).not.toBe(sentences[one]);
    }
    // A shop is not a turn: a Battlegrounds trigger that says "of shop" never borrows the duel's words.
    const borrowed = Object.entries(sentences).filter(([key, value]) => /(Start|End) of shop/.test(key) && /ターン(開始|終了)時/.test(JSON.stringify(value)));
    expect(borrowed).toEqual([]);
  });

  it("#9614 Vietnamese says whose cost changes, and never words a change as a limit", () => {
    // A review found "They cost (1) less" read as this card's own cost, "costs (1) less" as "costs less than (1)",
    // and "can attack this" with no "this".
    const slips = [/Chi phí (giảm|tăng) \(/, /chi phí (thấp|cao) hơn \(/, /tốn (ít|nhiều) hơn \(/, /(ít|nhiều) hơn \{\w+\}%/, /mới tấn công được(?! \p{L})/u];
    for (const [index, bad] of [
      "Phóng Đại (+2): Chi phí giảm ({discount}).",
      "thành các Đơn Vị có chi phí thấp hơn ({step}).",
      "Nó tốn ít hơn (1).",
      "chịu ít hơn {damageCut}% sát thương",
      "Chỉ Đơn Vị ở làn này mới tấn công được.",
    ].entries()) expect(bad).toMatch(slips[index]!);
    const files = [join(SRC, "i18n/vi.json"), join(SRC, "../../../crates/cards/languages/vi.json")];
    const wrong = files.flatMap((file) => readFileSync(file, "utf8").split("\n").filter((line) => slips.some((slip) => slip.test(line))));
    expect(wrong).toEqual([]);
  });
  it("#9614 Vietnamese calls a permanent off the board no card on it, and says when a card was played, not created", () => {
    // A review found "Summon a random permanent" as "summon a card on the board", and "if you played a Created card
    // this turn" as "a card created this turn".
    const slips = [/thuộc loại bài trên sân/, /triệu hồi (\S+ )?bài trên sân/i, /đánh ra (\S+ )?bài trên sân/, /bài trên sân được đánh ra/, /được tạo ra trong lượt này/];
    for (const [index, bad] of [
      "Triệu hồi một Vật Phẩm Tiện Ích ngẫu nhiên thuộc loại bài trên sân.",
      "Triệu hồi 3 bài trên sân ngẫu nhiên thuộc Sân Tập.",
      "Lật khi đối thủ của bạn đánh ra một bài trên sân.",
      "Sau khi một bài trên sân được đánh ra, Khóa ô của nó.",
      "Nếu bạn đã đánh ra một lá được tạo ra trong lượt này, triệu hồi một Drone.",
    ].entries()) expect(bad).toMatch(slips[index]!);
    const files = [join(SRC, "i18n/vi.json"), join(SRC, "../../../crates/cards/languages/vi.json")];
    const wrong = files.flatMap((file) => readFileSync(file, "utf8").split("\n").filter((line) => slips.some((slip) => slip.test(line))));
    expect(wrong).toEqual([]);
  });
  it("#9614 Vietnamese puts random and Radiant on the card, not on its effect, and keeps max and all", () => {
    // A review found "a random damaging Spell" as "a Spell of random damage", "a random luck-based card" as "a card
    // based on random luck", "max mana -1" as "at most -1", "exile all your cards" as "exile your card", and "where
    // each fits best" as "merged".
    const slips = [
      /(Phép|Môi Trường)( Rạng Rỡ)? gây sát thương (Rạng Rỡ )?ngẫu nhiên/,
      /(vận may|may rủi) (Rạng Rỡ|ngẫu nhiên)/,
      /\p{L} (có )?Phóng Đại ngẫu nhiên/u,
      /(?<!mana )tối đa -\d/,
      /Trục Xuất lá của bạn/,
      /(?<!phù )hợp nhất/,
      /do AI tạo (Rạng Rỡ )?ngẫu nhiên/,
    ];
    for (const [index, bad] of [
      "Thêm một Phép Rạng Rỡ gây sát thương ngẫu nhiên.",
      "Thêm một lá dựa vào vận may ngẫu nhiên vào tay bạn.",
      "Thêm một lá có Phóng Đại ngẫu nhiên vào tay bạn.",
      "hoặc {mana} mana, tối đa -1 mỗi lượt.",
      "Khai Trận: Trục Xuất lá của bạn.",
      "mỗi lá vào chỗ hợp nhất.",
      "Thêm một lá do AI tạo Rạng Rỡ ngẫu nhiên vào tay bạn.",
    ].entries()) expect(bad).toMatch(slips[index]!);
    const files = [join(SRC, "i18n/vi.json"), join(SRC, "../../../crates/cards/languages/vi.json")];
    const wrong = files.flatMap((file) => readFileSync(file, "utf8").split("\n").filter((line) => slips.some((slip) => slip.test(line))));
    expect(wrong).toEqual([]);
  });
  it("#9614 Vietnamese says a stat change is one, how long a card stays Bound, and which cards a random pick is from", () => {
    // A review found "got -2/-3" as "became -2/-3", "until its turns run out" as "until the turn ends", and "a random
    // luck-based card" as "a card at random, by luck".
    const slips = [/thành \{attack\}\/\{health\}/, /cho đến khi hết lượt/, /ngẫu nhiên dựa vào/];
    for (const [index, bad] of [
      "{target} thành {attack}/{health}",
      "không thể đánh ra cho đến khi hết lượt",
      "Thêm một lá ngẫu nhiên dựa vào vận may vào tay bạn.",
    ].entries()) expect(bad).toMatch(slips[index]!);
    const files = [join(SRC, "i18n/vi.json"), join(SRC, "../../../crates/cards/languages/vi.json")];
    const wrong = files.flatMap((file) => readFileSync(file, "utf8").split("\n").filter((line) => slips.some((slip) => slip.test(line))));
    expect(wrong).toEqual([]);
  });
  it("#9614 Vietnamese names a set with no keyword in it, and one name everywhere", () => {
    // A review found Infinite Assault named "Đột Kích Vô Tận": the cards that say Rush ("Đột Kích") bolded it in the set's name.
    const words = JSON.parse(readFileSync(join(SRC, "i18n/vi.json"), "utf8")) as Record<string, string>;
    const file = JSON.parse(readFileSync(join(SRC, "../../../crates/cards/languages/vi.json"), "utf8")) as {
      terms: { glossary: Record<string, string>; spellings: Record<string, string[]> };
      cards: Record<string, { base?: string; radiant?: string }>;
    };
    const marked = [...Object.values(file.terms.glossary), ...Object.values(file.terms.spellings).flat()];
    const inside = (name: string) => marked.filter((word) => ` ${name} `.includes(` ${word} `));
    expect(inside("Đột Kích Vô Tận")).toEqual(["Đột Kích"]);
    expect(SHIPPED_SETS.map((set) => words[set] ?? set).filter((name) => inside(name).length > 0)).toEqual([]);
    const set = "Infinite Assault";
    const naming = Object.values(CATALOG).flatMap((card) =>
      (["base", "radiant"] as const).filter((face) => card[face].text.includes(set)).map((face) => ({ id: card.id, text: file.cards[card.id]?.[face] })),
    );
    expect(naming.length).toBeGreaterThan(0);
    expect(naming.filter(({ text }) => text !== undefined && !text.includes(words[set]!))).toEqual([]);
    // The mode's short name too: ten of its lines still said "Đột Kích" (#10726).
    const mode = Object.entries(words).filter(([key]) => key.includes("Assault"));
    expect(mode.length).toBeGreaterThan(0);
    expect(mode.filter(([, said]) => !said.includes("Công Kích") || said.includes("Đột Kích"))).toEqual([]);
  });
  it("#10726 Vietnamese says the letters a card looks for are in its English words", () => {
    // R4154100 reads the English name and text, so a reader who checks the Vietnamese ones picks a wrong target.
    const words = JSON.parse(readFileSync(join(SRC, "i18n/vi.json"), "utf8")) as Record<string, string>;
    const file = JSON.parse(readFileSync(join(SRC, "../../../crates/cards/languages/vi.json"), "utf8")) as {
      sentences: Record<string, string>;
      cards: Record<string, { base?: string; radiant?: string }>;
    };
    const faces = Object.values(CATALOG).flatMap((card) =>
      (["base", "radiant"] as const).map((face): [string, string | undefined] => [card[face].text, file.cards[card.id]?.[face]]),
    );
    for (const [from, lines] of Object.entries({ faces, sentences: Object.entries(file.sentences), screens: Object.entries(words) })) {
      const letters = lines.filter(([english]) => /M, O, U, S and E|letter of MOUSE/.test(english));
      expect(letters.length, from).toBeGreaterThan(0);
      expect(letters.filter(([, said]) => said !== undefined && !said.includes("tiếng Anh")), from).toEqual([]);
    }
  });
  it("#10726 a Vietnamese name has the sense its card has", () => {
    // A review found a train conductor named as an orchestra's, a boiling pot as a skin boil, kittens as bugs, a growing
    // Felinor as a big one, and help from the crowd as help for it.
    const files = [join(SRC, "i18n/vi.json"), join(SRC, "../../../crates/cards/languages/vi.json")];
    const slip = /Nhạc Trưởng|Nhọt Chết Chóc|Ổ Bọ|Miêu Tộc Lớn|Giúp Đỡ Cộng Đồng/;
    expect(files.flatMap((file) => readFileSync(file, "utf8").split("\n").filter((line) => slip.test(line)))).toEqual([]);
    const { cards } = JSON.parse(readFileSync(files[1]!, "utf8")) as { cards: Record<string, { name?: string }> };
    const names = {
      "meditative-031": "Trưởng Tàu",
      "classicplus-012-2": "Sôi Sục Chết Chóc",
      "felinorsvshumans-055": "Ổ Mèo Đáng Yêu",
      "meditative-093": "Miêu Tộc Đang Lớn",
      "meditative-093-1": "Miêu Tộc Đang Lớn Cha",
      "meditative-093-2": "Miêu Tộc Đang Lớn Ông",
      "meditative-093-3": "Miêu Tộc Đang Lớn Cụ Tổ",
    };
    expect(Object.fromEntries(Object.keys(names).map((id) => [id, cards[id]?.name]))).toEqual(names);
  });
  it("#9614 Vietnamese says a cost set once is set, not that it holds from now on", () => {
    // A review found "Every card in your hand and deck now costs (2)" as "From now on, …", which takes in cards drawn later.
    const slip = /Từ giờ( trở đi)?, chi phí/;
    expect("Từ giờ, chi phí của mọi lá trên tay và trong bộ bài của bạn là ({setCost}).").toMatch(slip);
    const files = [join(SRC, "i18n/vi.json"), join(SRC, "../../../crates/cards/languages/vi.json")];
    expect(files.flatMap((file) => readFileSync(file, "utf8").split("\n").filter((line) => slip.test(line)))).toEqual([]);
  });
});
