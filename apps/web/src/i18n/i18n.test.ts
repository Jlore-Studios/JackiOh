// R711000: client-wide internationalisation (#711).

import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { createElement } from "react";
import { cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import ts from "typescript";

import { CATALOG } from "@jackioh/cards";
import { SERIES_WINS_NEEDED } from "@jackioh/server-config";
import { faceModel } from "../cards/model.ts";
import { drawnInChinese } from "../cards/chinese.ts";
import { CardDetail } from "../cards/inspect/CardDetail.tsx";
import { LINE_LABELS } from "../cards/inspect/VoicePreview.tsx";
import { conquestText } from "../routes/conquestCopy.ts";
import { Flavour, showsEasterEgg } from "../cards/inspect/Flavour.tsx";
import { ANOMALIES } from "../cards/anomalies.ts";
import { DEFAULT_ORDER } from "../cards/inspect/CardList.tsx";
import { MARK_WORDS, UNKNOWN_MARK_WORDS } from "../cards/marks.ts";
import { CARD_SETTINGS_FIELDS } from "../cards/settings.ts";
import { ACTION_UNCONFIRMED_ERROR } from "../game/net.ts";
import { DRAW_TEXT } from "../game/DrawOffer.tsx";
import { MODE_TEXT, RADIANT_MODE_TEXT, modeText } from "../game/modeText.ts";
import { BOARD_NAMES_OPTIONS } from "../settings/controls.tsx";
import { SETTINGS_SLOTS } from "../settings/slots.ts";
import { assaultContent } from "../wasm/index.ts";
import { COSMETICS } from "../wire/generated/cosmetics.ts";
import chineseJson from "../../../../crates/cards/chinese.json";
import chaosNames from "../../../../crates/shared/data/chaos-names.json";
import {
  formatDateTime,
  formatDay,
  formatNumber,
  formatSeconds,
  getLocale,
  isLocaleUnsaved,
  resetLocaleForTests,
  retryLocalePersist,
  setLocale,
  t,
  words,
} from "./i18n.ts";
import LanguageButton from "./LanguageButton.tsx";
import zhCN from "./zh-CN.json";

/** The client's sources: `apps/web/src`, this folder's parent. */
const SRC = join(dirname(fileURLToPath(import.meta.url)), "..");

/** Every non-test source under `dir`: no `*.test.ts(x)`, no `test/` folder, no `wire/generated/`. */
function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "test" || relative(SRC, path) === join("wire", "generated") ? [] : sources(path);
    return /\.(ts|tsx)$/u.test(name) && !/\.test\.tsx?$/u.test(name) ? [path] : [];
  });
}

/** The literal sentences an argument is: a string, a template with no substitutions, or each branch of a conditional of them. */
function literals(node: ts.Expression): (ts.StringLiteral | ts.NoSubstitutionTemplateLiteral)[] {
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return [node];
  if (ts.isParenthesizedExpression(node)) return literals(node.expression);
  if (ts.isConditionalExpression(node)) return [...literals(node.whenTrue), ...literals(node.whenFalse)];
  if (ts.isBinaryExpression(node) && (node.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken || node.operatorToken.kind === ts.SyntaxKind.BarBarToken)) {
    return [...literals(node.left), ...literals(node.right)];
  }
  return [];
}

/** Each literal sentence a source wraps in `t()`, with the `file:line` it stands at. */
function sentencesIn(path: string, text: string): { at: string; key: string }[] {
  // Neither doc comments (the walk never enters one) nor parent pointers (it goes down only, and `getStart` is
  // handed the file): the same calls, parsed in less time.
  const options = { languageVersion: ts.ScriptTarget.Latest, jsDocParsingMode: ts.JSDocParsingMode.ParseNone };
  const file = ts.createSourceFile(path, text, options, false, path.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  const out: { at: string; key: string }[] = [];
  const visit = (node: ts.Node): void => {
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && node.expression.text === "t") {
      const first = node.arguments[0];
      for (const literal of first === undefined ? [] : literals(first)) {
        // The empty string reads the same in every language (`t(found ?? "")` means "nothing to
        // show"), so a `??`/`||` fallback of nothing needs no dictionary entry.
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

/** The sentences `zh-CN.json` has no entry for, as `file:line: "sentence"`. */
function untranslated(sentences: readonly { at: string; key: string }[]): string[] {
  return sentences.filter(({ key }) => !Object.hasOwn(zhCN, key)).map(({ at, key }) => `${at}: ${JSON.stringify(key)}`);
}

/** Every `label: "…"` of the engine's Call to Chaos clauses, bar the ones built with `format!` (a `{` in the literal): those are outside this scan's reach. */
function chaosLabels(): string[] {
  const dir = join(SRC, "../../../crates/engine/src/subsystems");
  return readdirSync(dir)
    .filter((name) => /^call_to_chaos.*\.rs$/u.test(name))
    .flatMap((name) => [...readFileSync(join(dir, name), "utf8").matchAll(/label: "((?:[^"\\]|\\.)*)"/gu)].map((m) => m[1] ?? ""))
    .filter((label) => !label.includes("{"));
}

/** The literal labels of the engine's modifier badges (`modifier_label` in `view_for.rs`); a label built with `format!` is outside this scan's reach. */
function modifierLabels(): string[] {
  const source = readFileSync(join(SRC, "../../../crates/engine/src/view_for.rs"), "utf8");
  const from = source.indexOf("fn modifier_label(");
  const body = source.slice(from, source.indexOf("fn modifier_views(", from));
  return [...body.matchAll(/"((?:[^"\\]|\\.)*)"\.to_string\(\)/gu)].map((m) => (m[1] ?? "").replaceAll('\\"', '"')).filter((label) => !label.includes("{"));
}

/** Every `.rs` file under a directory, recursively. */
function rustFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return rustFiles(path);
    return name.endsWith(".rs") ? [path] : [];
  });
}

/** `"prompt": "…"`, `prompt: "…"`, `prompt: Some("…")`, `let prompt = …` and `const …PROMPT: &str = "…"`, each with a plain literal or an `if … { "a" } else { "b" }` of two (a Radiant arm). */
const PROMPT_LITERAL =
  /(?:"prompt"\s*:|\bprompt\s*:|\blet\s+prompt\s*=|\b\w*PROMPT\w*\s*:\s*&str\s*=)\s*(?:Some\()?(?:if\b[^{"]*\{\s*"((?:[^"\\]|\\.)*)"\s*\}\s*else\s*\{\s*"((?:[^"\\]|\\.)*)"\s*\}|"((?:[^"\\]|\\.)*)")/gu;

/**
 * The literal prompt titles a card script or an engine effect opens (`crates/cards/src/scripts/**`, `crates/engine/src/effects/*.rs`, up to each
 * file's `#[cfg(test)]`), as `repo-relative file` and `prompt`. A prompt built with `format!` (a `{` in the literal), passed in through a helper's
 * argument or held in a table is outside this scan's reach.
 */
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

/** The longest dictionary key with `{name}` tokens whose literal pieces the sentence starts with, holds in order and ends with: a diagnostic for the failure message only, not `t()`'s own matcher. */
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
    // Missing entries fall back to the English key
    expect(t("An untranslated engine sentence")).toBe("An untranslated engine sentence");
    expect(t("Hello {name}!", { name: "Player" })).toBe("Hello Player!");
    // A screen's copy held in a table of English with `{name}`s reads with its numbers filled
    expect(conquestText("winsNeeded")).toBe(
      `Win a game with each of your ${String(SERIES_WINS_NEEDED)} decks to take the series (first to ${String(SERIES_WINS_NEEDED)} wins).`,
    );

    expect(t("The English text governs.")).toBe("The English text governs.");
    expect(formatDay("2026-10-10")).toBe("2026-10-10");
    // English writes numbers and moments as the bare toLocaleString() they replace did: the browser's way.
    expect(formatNumber(1234)).toBe((1234).toLocaleString());
    // The clock reads as `${n}s` always did: never grouped (the match ceiling is 7200s).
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
    expect(t("Your decks could not be loaded: offline")).toBe("无法加载卡组：offline");
    // ...and a token in parentheses matches only what stands inside them ("({cost}) Cost")
    expect(t("(3) Cost")).toBe("(3)费");
    // ...and the values it holds are looked up in turn, as the engine nests its sentences
    expect(t("Your cards cost 2 less (next turn)")).toBe("你的牌的法力值消耗减少2点（下回合）");
    // ...but a key with fewer than two words of its own ("{n} cards") never half-translates a sentence
    expect(t("Juggle 2 cards")).toBe("Juggle 2 cards");
    // Plurals: a `{ one, other }` entry picks its category by Intl.PluralRules over `count`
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
    const dateSpy = vi.spyOn(Date.prototype, "toLocaleString");
    try {
      formatNumber(1234);
      formatSeconds(5);
      formatDateTime(1900000000000);
      expect(numberTags).toEqual([undefined, undefined]);
      expect(dateSpy.mock.calls.map((call) => call[0])).toEqual([undefined]);

      numberTags.length = 0;
      dateSpy.mockClear();

      await setLocale("zh-CN");
      formatNumber(1234);
      formatSeconds(5);
      formatDateTime(1900000000000);
      expect(numberTags).toEqual(["zh-CN", "zh-CN"]);
      expect(dateSpy.mock.calls.map((call) => call[0])).toEqual(["zh-CN"]);
    } finally {
      Object.defineProperty(Intl, "NumberFormat", { value: RealNumberFormat, configurable: true, writable: true });
      dateSpy.mockRestore();
    }
  });

  it("R711000 cards print in reader language, Meditative-flagged cards print in Chinese, and the easter egg triggers only for Chinese readers", async () => {
    const sampleDefId = Object.keys(CATALOG)[0] ?? "c-01";
    const sampleDef = CATALOG[sampleDefId]!;

    expect(getLocale()).toBe("en");
    expect(drawnInChinese(false)).toBe(false);
    expect(drawnInChinese(true)).toBe(true);

    const enFaceNormal = faceModel({ defId: sampleDefId, def: sampleDef, radiant: false });
    expect(enFaceNormal.chinese).toBeUndefined();
    expect(enFaceNormal.flagged).toBeUndefined();
    expect(showsEasterEgg(enFaceNormal)).toBe(false);

    // Meditative-flagged card for English reader: Chinese face, flagged, but NO easter egg (reader is English)
    const enFaceFlagged = faceModel({ defId: sampleDefId, def: sampleDef, radiant: false, chinese: true });
    expect(enFaceFlagged.chinese).toBe(true);
    expect(enFaceFlagged.flagged).toBe(true);
    expect(showsEasterEgg(enFaceFlagged)).toBe(false);

    await setLocale("zh-CN");
    expect(getLocale()).toBe("zh-CN");
    expect(drawnInChinese(false)).toBe(true);
    expect(drawnInChinese(true)).toBe(true);

    const zhFaceNormal = faceModel({ defId: sampleDefId, def: sampleDef, radiant: false });
    expect(zhFaceNormal.chinese).toBe(true);
    expect(zhFaceNormal.flagged).toBeUndefined();
    expect(showsEasterEgg(zhFaceNormal)).toBe(false);

    // Meditative-flagged card for Chinese reader: Chinese face, flagged, and DOES show easter egg!
    const zhFaceFlagged = faceModel({ defId: sampleDefId, def: sampleDef, radiant: false, chinese: true });
    expect(zhFaceFlagged.chinese).toBe(true);
    expect(zhFaceFlagged.flagged).toBe(true);
    expect(showsEasterEgg(zhFaceFlagged)).toBe(true);

    const { container } = render(createElement(Flavour, { defId: sampleDefId, easter: true }));
    expect(container).toHaveTextContent("本来要把它翻译成中文的——可它已经是中文了！");

    render(createElement(CardDetail, { def: sampleDef, onClose: () => {}, easter: true }));
    expect(document.body).toHaveTextContent("本来要把它翻译成中文的——可它已经是中文了！");
  });

  it("R711000 language button switches live without reload, sets <html lang> and persists in localStorage", async () => {
    expect(document.documentElement.lang).toBe("en");
    expect(window.localStorage.getItem("jackioh.locale")).toBeNull();

    // SETTINGS_SLOTS mounts language under gameplay; its reset forgets the choice, back to the browser's pick (en-US here):
    const langSlot = SETTINGS_SLOTS.find((slot) => slot.id === "language");
    expect(langSlot).toBeDefined();
    expect(langSlot?.section).toBe("gameplay");
    const panel = render(createElement(() => langSlot?.render()));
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
    await vi.waitFor(() => {
      expect(button).toHaveTextContent("中文");
    });

    expect(getLocale()).toBe("zh-CN");
    expect(document.documentElement.lang).toBe("zh-CN");
    expect(window.localStorage.getItem("jackioh.locale")).toBe("zh-CN");

    fireEvent.click(button);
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
    const TOKEN = /\{(\w+)\}/g;
    for (const [key, value] of Object.entries(zhCN)) {
      const keyTokens = Array.from(key.matchAll(TOKEN), (m) => m[1]).sort();
      const stringValues: string[] = typeof value === "string" ? [value] : Object.values(value as Record<string, string>);
      for (const str of stringValues) {
        const valTokens = Array.from(str.matchAll(TOKEN), (m) => m[1]).sort();
        expect(valTokens, `Token mismatch for key "${key}" and translation "${str}"`).toEqual(keyTokens);
      }
    }
  });

  it("#6254 the full-lobby, unknown-username and server-takeover refusals read in Chinese, and unchanged in English", async () => {
    // The server's exact words: crates/server/src/lobby/mod.rs (667, 937), social/friends.rs (219), api/http.rs (230).
    const REFUSALS = ["This lobby is full.", "no player has that username", "a new server is taking over; try again"] as const;
    for (const refusal of REFUSALS) expect(t(refusal)).toBe(refusal);
    await setLocale("zh-CN");
    for (const refusal of REFUSALS) {
      expect(t(refusal)).not.toBe(refusal);
      expect(HAN.test(t(refusal))).toBe(true);
    }
  });

  it("#7098 the cards-changed rematch refusal reads in Chinese, and unchanged in English", async () => {
    // The server's exact words: crates/server/src/api/rematch.rs (R1638000), shown by Rematch.tsx and DuosBoard.tsx.
    const refusal = "The cards changed since this game. Start a new one.";
    expect(t(refusal)).toBe(refusal);
    await setLocale("zh-CN");
    expect(t(refusal)).not.toBe(refusal);
    expect(HAN.test(t(refusal))).toBe(true);
  });

  it("#7012 the match client's own error sentences the board shows read in Chinese", async () => {
    // Each reaches `t()` through a variable (`t(error)` in Game.tsx), which the literal scan below cannot see.
    // The refusal fallback in `game/net.ts` is not in the set: `routes/match.tsx` shows a refused socket in its
    // own words and sends the server's reason (or that fallback) to the console only.
    const OWN = [ACTION_UNCONFIRMED_ERROR, "not connected to the match"] as const;
    const net = readFileSync(join(SRC, "game", "net.ts"), "utf8");
    for (const sentence of OWN) expect(net, `net.ts no longer writes "${sentence}"`).toContain(sentence);
    for (const sentence of OWN) expect(t(sentence)).toBe(sentence);
    await setLocale("zh-CN");
    for (const sentence of OWN) {
      expect(t(sentence)).not.toBe(sentence);
      expect(HAN.test(t(sentence))).toBe(true);
    }
  });

  it("R711000 every sentence the client wraps in t() has a zh-CN entry", () => {
    const files = sources(SRC);
    expect(files.length).toBeGreaterThan(100);
    // A call of `t` writes its name as the word `t`, or escapes it with `\`, so a file holding neither has none
    // and is not parsed: most of the card art's data, whose parse outgrew the test's time (#3403).
    const sentences = files.flatMap((path) => {
      const text = readFileSync(path, "utf8");
      return text.includes("\\") || /\bt\b/u.test(text) ? sentencesIn(path, text) : [];
    });
    expect(sentences.length).toBeGreaterThan(1000);
    expect(untranslated(sentences)).toEqual([]);
  });

  it("R711000 every table-fed sentence has a zh-CN entry", () => {
    // Words that reach `t()` through a variable, a table or `??` are invisible to the literal
    // scan above (`sentencesIn`), so this walks every such table and fails naming the table and
    // the value. A new table or module answer feeding `t()` joins this walk.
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
    for (const cosmetic of COSMETICS) fed.push({ table: "COSMETICS", value: cosmetic.name });
    for (const words of [...Object.values(MARK_WORDS), UNKNOWN_MARK_WORDS]) {
      fed.push({ table: "MARK_WORDS", value: words.name });
      fed.push({ table: "MARK_WORDS", value: words.text });
    }
    for (const text of Object.values(DRAW_TEXT)) fed.push({ table: "DRAW_TEXT", value: text });
    for (const field of CARD_SETTINGS_FIELDS) {
      fed.push({ table: "CARD_SETTINGS_FIELDS", value: field.label });
      fed.push({ table: "CARD_SETTINGS_FIELDS", value: field.description });
    }
    for (const option of BOARD_NAMES_OPTIONS) fed.push({ table: "boardNames", value: option.label });
    for (const label of Object.values(LINE_LABELS)) fed.push({ table: "LINE_LABELS", value: label });
    fed.push({ table: "CardList", value: DEFAULT_ORDER });
    // The Infinite Assault's content (`crates/run/src/assault.json`) reaches `t()` only as variables: the ladder's,
    // briefing's and fight's enemy (a Commander level's is the Commander's name), each doctrine's name and line.
    const assault = assaultContent();
    for (const doctrine of assault.doctrines) {
      for (const value of [doctrine.name, doctrine.line, ...doctrine.enemies]) fed.push({ table: "assaultContent", value });
    }
    for (const commander of assault.commanders) fed.push({ table: "assaultContent", value: commander.name });
    const missing = [...new Set(fed.filter(({ value }) => !Object.hasOwn(zhCN, value)).map(({ table, value }) => `${table}: ${JSON.stringify(value)}`))];
    expect(missing).toEqual([]);
    expect(fed.length).toBeGreaterThan(100);
  });

  it("R711000 every full-art cosmetic's zh-CN name holds its card's Chinese name", () => {
    const cards = chineseJson as Record<string, unknown>;
    let held = 0;
    for (const cosmetic of COSMETICS) {
      if (!("card" in cosmetic)) continue;
      const cardName = (cards[cosmetic.card] as { name: unknown } | undefined)?.name;
      expect(typeof cardName, `COSMETICS: ${JSON.stringify(cosmetic.name)} has no chinese.json name`).toBe("string");
      const entry = (zhCN as Record<string, unknown>)[cosmetic.name];
      expect(typeof entry, `COSMETICS: ${JSON.stringify(cosmetic.name)}`).toBe("string");
      expect(entry as string, `COSMETICS: ${JSON.stringify(cosmetic.name)}`).toContain(cardName as string);
      held += 1;
    }
    expect(held).toBeGreaterThan(0);
  });

  // An engine sentence with no exact entry is matched by a dictionary key with `{name}` tokens written for another screen, and comes out half
  // Chinese, half English (`Add {card} to {deck}`, the deck builder's label, caught Call to Chaos clauses; `You are {rank}`, the leaderboard's,
  // the fatigue-immunity badge). A wholly English result is the documented fallback and passes. The fix is one exact entry: `t()` checks it first.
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
    expect(t("You are {rank}", { rank: "Gold" })).toBe("你的段位是Gold");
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
    ].join("\n");
    expect(sentencesIn(probe, text).map(({ key }) => key)).toEqual([
      "Your turn",
      "Some new sentence",
      "Victory",
      "Another new sentence",
      "Some board label",
      "Some art label",
    ]);
    expect(untranslated(sentencesIn(probe, text))).toEqual([
      'probe.tsx:2: "Some new sentence"',
      'probe.tsx:3: "Another new sentence"',
      'probe.tsx:6: "Some board label"',
      'probe.tsx:7: "Some art label"',
    ]);
    // Test files and ts-rs's generated wire types are not walked.
    const walked = sources(SRC).map((path) => relative(SRC, path));
    expect(walked).toContain(join("i18n", "i18n.ts"));
    expect(walked.filter((path) => /\.test\.tsx?$/u.test(path) || path.startsWith(join("wire", "generated")))).toEqual([]);
  });

/** A `t()` params object holding an amount under one of the grouped names. */
const AMOUNT_PARAMS = new Set(["jlore", "price", "shortfall", "embers", "score", "xp", "games"]);

/** Whether a `t()` param's value groups its digits: a `formatNumber(…)` call, not a bare number or a `String(…)` of one. */
function groupedAmount(value: ts.Expression | undefined): boolean {
  return (
    value !== undefined &&
    ts.isCallExpression(value) &&
    ts.isIdentifier(value.expression) &&
    value.expression.text === "formatNumber"
  );
}

/**
 * Each `t()` amount the file prints bare, as `file:line`, whose params object holds a `jlore`,
 * `price`, `shortfall`, `embers`, `score`, `xp` or `games` key whose value is not a `formatNumber(…)` call
 * (a shorthand `{ price }` included: it has no call to check). Every other parameter is left
 * alone, so a card's mana `{cost}` or a `{count}` is not touched.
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
      if (params !== undefined && ts.isObjectLiteralExpression(params)) {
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

/** A record's count fields, which a page prints as a JSX child: `{card.games}`, `{p.funStats?.totalDestroyed ?? 0}`. */
const COUNT_FIELDS = new Set(["games", "wins", "losses", "draws", "totalDestroyed", "totalDefeated"]);

/** A count field read off a record, `?? 0` included, so not a `formatNumber(…)` call. */
function bareCount(value: ts.Expression): string | null {
  let node = value;
  while (ts.isParenthesizedExpression(node)) node = node.expression;
  if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken) node = node.left;
  return ts.isPropertyAccessExpression(node) && COUNT_FIELDS.has(node.name.text) ? node.name.text : null;
}

/** Each count field the file renders bare as a JSX child (attributes are not printed text), as `file:line`. */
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
        ].join("\n"),
      ),
    ).toEqual(["probe.tsx:1 passes {jlore} without formatNumber", "probe.tsx:3 passes {shortfall} without formatNumber"]);
  });

  it("R711000 every amount the client prints under a grouped name passes through formatNumber", () => {
    // Amounts read grouped everywhere else (the Jlore pill's `{jlore} Jlore`, the run-over
    // screen's `Score: {score}`), so a `t()` call that fills one under these names passes it
    // through `formatNumber` first; a bare number would print ungrouped while the same amount
    // groups on another screen. The name list above is fixed: an amount under a new name
    // (`total`, `cost`, the MarketPrompt's `gain`) gets past this scan and is grouped by hand
    // at its call site instead.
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
    // The stats page, its card Statistics block and the landing's "Your table" printed these as
    // bare numbers beside grouped ones (#6413). A count under another field name, or one read into
    // a local first, gets past this scan.
    const flagged = sources(SRC)
      .filter((path) => path.endsWith(".tsx"))
      .flatMap((path) => ungroupedCounts(path, readFileSync(path, "utf8")));
    expect(flagged).toEqual([]);
  });
});

  it("R711000 a useMemo that translates lists the locale in its deps", () => {
    // A memo that reads the reader's language must rebuild on a language switch (#6312): without
    // the locale in its deps it hands back the old language's words until the screen is left. This
    // sees direct calls only: a memo that calls a helper which translates inside it (as
    // `dayDeckChoice` did) passes, so a stored translated name must still go, and `useCallback`
    // bodies run when they are called and are out of scope.
    const TRANSLATING = new Set(["t", "readerName", "readerTerms", "chineseName", "drawnInChinese"]);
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
      // The same calls as the literal scan above, parsed in less time.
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

/** Whether `node` is a `t(…)` call itself, or one branch of a `?:`, `&&`, `||` or `??` that is. */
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

/**
 * Whether `body` hands back a translated sentence: an arrow's expression body that does, or a block
 * whose own `return` does. A nested function's returns are that function's, not this body's, so the
 * walk does not cross one.
 */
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

/** Every function or arrow const `file` declares that translates inside it, by name. */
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

/** Every translating helper `text` holds, by name. */
function translatingHelpers(path: string, text: string): string[] {
  // Neither doc comments (the walk never enters one) nor parent pointers (it goes down only, and `getStart` is
  // handed the file): the same calls, parsed in less time.
  const options = { languageVersion: ts.ScriptTarget.Latest, jsDocParsingMode: ts.JSDocParsingMode.ParseNone };
  const file = ts.createSourceFile(path, text, options, false, path.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  return helpersDeclared(file);
}

/** A setter or `useState` call: `set[A-Z]…(…)` or `useState(…)` (the names the #6399 lint matches). */
const STATE_CALL = /^(?:set[A-Z][A-Za-z]*|useState)$/u;

/** A setter-shaped call somewhere in the text: pass two parses only files holding one. */
const STATE_CALL_LIKE = /\b(?:set[A-Z][A-Za-z]*|useState)\s*\(/u;

/**
 * Whether the value a setter or `useState` stores translates while it is stored: a `t(…)` or
 * translating-helper call itself (a direct argument), one branch of a `?:`, `&&`, `||` or `??`,
 * an arrow's expression body, or a block-bodied lazy initializer or updater whose own `return`
 * does. A closure that translates later (`{ say: () => t(…) }`, `DeckEditor.tsx:191`) and a stored
 * object drawn through a helper (`setFailure(replayFailureOf(cause))`, worded when drawn as
 * `replayFailureText(failed)`) stay allowed: neither is one of these shapes.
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

/** Where `import … from "spec"` in `from` points, for a relative `spec`; null when no file is there. */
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
 * Each name `file` imports from a relative module: the local name, and the file and exported name it
 * answers (`import { b as a }` calls the file's `b`). A helper reached only through a re-export
 * barrel (as through `cards/index.ts`) is invisible here: the barrel, not the helper's file, is the
 * import's target, so that shape stays out of this scan's reach.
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

/**
 * Each `set[A-Z]…(…)` or `useState(…)` argument in `text` that stores a sentence translated through
 * a helper, as `file:line`. A helper is one this file declares, or one imported by name from a
 * relative module (`helpersIn` answers the translating helpers such a file declares).
 */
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
    // The #6399 lint sees `t()` written straight into a setter or `useState`, but not a helper
    // that calls `t()` inside it (as `refusalOf` and `replayFailureText` did in #6465), nor a lazy
    // initializer with a block body. A stored English sentence worded when drawn (`{t(error)}`,
    // `replayFailureText(failed)`) stays out of every shape above, as does a closure that
    // translates later and a stored object drawn through a helper. Each pass filters with a plain
    // substring check first, as the memo scan filters on `useMemo`: only files holding `t(` are
    // parsed for helpers, and only files holding a setter-shaped call for stored translations.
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
