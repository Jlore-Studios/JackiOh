// #6812: a player-visible clock or count in a parenthesised title goes through `formatNumber` or
// `formatSeconds` (i18n/i18n.ts), so a reader whose language writes other digits sees their own. The scan
// reads `t(…)` calls: the `seconds` parameter, any parameter the English puts before " s", " min", " second"
// or " minute", and a `{count}` in brackets, must be filled by one of the two. A tab title built as `(${count}) ${base}`
// must be too. Generic `{count}` and `{n}` copy is #6698's and is not scanned.

import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const SRC = join(dirname(fileURLToPath(import.meta.url)), "..");

/** The client's own sources: no tests, fixtures, generated wire types or the WebAssembly package. */
function sources(dir: string = SRC): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return ["test", "pkg", "wasm", "generated"].includes(name) ? [] : sources(path);
    return /\.tsx?$/u.test(name) && !/\.test\.tsx?$/u.test(name) ? [path] : [];
  });
}

/** The text with block comments and whole-line `//` comments blanked, so a comment's example is not code. */
function code(text: string): string {
  return text.replace(/\/\*[\s\S]*?\*\//gu, "").replace(/^[ \t]*\/\/.*$/gmu, "");
}

const FORMATTED = /^(?:formatNumber|formatSeconds)\(/u;

/** A `t(` call whose parameters are an object literal: its English (when quoted) and its parameters. */
const T_CALL = /\bt\(\s*("(?:[^"\\]|\\.)*"|[\w.[\]]+)\s*,\s*\{([^{}]*)\}/gu;

/** A tab title with a count put before it unformatted: `(${String(count)}) ${base}`. */
const RAW_TITLE = /`\(\$\{(?!formatNumber\()[^}]*\}\) \$\{/gu;

/** The parameter entries of an object literal, split on top-level commas: [key, value]. */
function entries(params: string): Array<[string, string]> {
  const parts: string[] = [];
  let depth = 0;
  let current = "";
  for (const char of params) {
    if (char === "(") depth += 1;
    if (char === ")") depth -= 1;
    if (char === "," && depth === 0) {
      parts.push(current);
      current = "";
    } else current += char;
  }
  parts.push(current);
  return parts
    .map((part) => part.trim())
    .filter((part) => part.length > 0)
    .map((part) => {
      const colon = part.indexOf(":");
      return colon < 0 ? [part, part] : [part.slice(0, colon).trim(), part.slice(colon + 1).trim()];
    });
}

/** Whether the English puts `{key}` where a reader reads a clock or a bracketed count. */
function guarded(key: string, english: string | null): boolean {
  if (key === "seconds") return true;
  if (english === null) return false;
  const token = `{${key}}`;
  if ((key === "count" && english.includes(`(${token})`)) || english.includes(`${token} second`) || english.includes(`${token} minute`)) return true;
  return [`${token} s`, `${token} min`].some((shape) => {
    const at = english.indexOf(shape);
    return at >= 0 && !/[a-z]/iu.test(english.charAt(at + shape.length));
  });
}

/** Every raw clock or bracketed count in `text`, as the matched snippet. */
function rawNumbers(text: string): string[] {
  const body = code(text);
  const found: string[] = [];
  for (const [call, first, params] of body.matchAll(T_CALL)) {
    const english = first?.startsWith('"') === true ? first : null;
    for (const [key, value] of entries(params ?? "")) {
      if (guarded(key, english) && !FORMATTED.test(value)) found.push(call.replace(/\s+/gu, " "));
    }
  }
  for (const [title] of body.matchAll(RAW_TITLE)) found.push(title);
  return found;
}

/** Raw numbers the scan excuses, each with its reason. Empty: a new one is fixed, not listed. */
const EXCEPTIONS: ReadonlyArray<{ file: string; reason: string }> = [];

describe("#6812 player-visible clocks and bracketed counts read in the reader's digits", () => {
  it("#6812 no player-visible clock or tab-title count bypasses the formatters", () => {
    const offenders = sources()
      .filter((path) => !EXCEPTIONS.some(({ file }) => path.endsWith(file)))
      .flatMap((path) => rawNumbers(readFileSync(path, "utf8")).map((hit) => `${relative(SRC, path)}: ${hit}`));
    expect(offenders, "fill each through formatNumber or formatSeconds (i18n/i18n.ts)").toEqual([]);
  });

  it("#6812 the scan catches the patterns it guards and passes the formatted ones", () => {
    expect(rawNumbers('t("{seconds} s", { seconds: String(left) })')).toHaveLength(1);
    expect(rawNumbers('t("Try again in {seconds} s", { seconds: wait })')).toHaveLength(1);
    expect(rawNumbers("t(words.body, { seconds: String(GRACE) })")).toHaveLength(1);
    expect(rawNumbers('t("Usually under {n} min", { n: String(minutes) })')).toHaveLength(1);
    expect(rawNumbers('t("Your move ({count})", { count })')).toHaveLength(1);
    expect(rawNumbers("return count > 0 ? `(${String(count)}) ${base}` : base;")).toHaveLength(1);
    expect(rawNumbers('t("{seconds} s", { seconds: formatNumber(left) })')).toEqual([]);
    expect(rawNumbers('t("Your move ({count})", { count: formatNumber(count) })')).toEqual([]);
    expect(rawNumbers("return count > 0 ? `(${formatNumber(count)}) ${base}` : base;")).toEqual([]);
    expect(rawNumbers('t("{n} cards", { n: count })')).toEqual([]);
    expect(rawNumbers("return `(${String(cost)}) Cost`;")).toEqual([]);
    expect(rawNumbers('// t("{seconds} s", { seconds: String(left) })')).toEqual([]);
  });

  it("#6812 the exceptions list stays empty", () => {
    expect(EXCEPTIONS).toEqual([]);
  });
});
