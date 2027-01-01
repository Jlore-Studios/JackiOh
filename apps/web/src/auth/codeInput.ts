// The two-step code's words while it is typed (R4669000). R191: a code is read through the shared `readCodeInput`
// (`@jackioh/shared`); this file only turns a reading into sentences. The format is config (CLAUDE.md rule 9).

import type { CodeFormat, CodeInputProblem, CodeInputReading } from "@jackioh/shared";

import { TOTP_CODE_FORMAT } from "@jackioh/server-config";
import { formatNumber, joined, t } from "../i18n/i18n.ts";

export { TOTP_CODE_FORMAT } from "@jackioh/server-config";

export function isTotpCodeFormat(format: CodeFormat): boolean {
  return format.alphabet === TOTP_CODE_FORMAT.alphabet && format.length === TOTP_CODE_FORMAT.length;
}

export function groupCount(format: CodeFormat): number {
  return Math.ceil(format.length / format.groupSize);
}

export function placeholderFor(format: CodeFormat): string {
  const groups: string[] = [];
  for (let at = 0; at < format.length; at += format.groupSize) {
    groups.push("X".repeat(Math.min(format.groupSize, format.length - at)));
  }
  return groups.join(format.separator);
}

function listInWords(items: readonly string[]): string {
  if (items.length === 0) return "";
  if (items.length === 1) return items[0] ?? "";
  return joined([joined(items.slice(0, -1), t(", ")), t("and"), items[items.length - 1] ?? ""], " ");
}

function visibleCharacter(character: string): string {
  if (/^[\p{C}\p{Z}\p{M}]+$/u.test(character)) {
    const point = character.codePointAt(0) ?? 0;
    return `U+${point.toString(16).toUpperCase().padStart(4, "0")}`;
  }
  return character;
}

function rangeOf(format: CodeFormat, pattern: RegExp): { lo: string; hi: string; missing: string[] } | null {
  const inAlphabet = [...format.alphabet].filter((character) => pattern.test(character)).sort();
  const lo = inAlphabet[0];
  const hi = inAlphabet[inAlphabet.length - 1];
  if (lo === undefined || hi === undefined) return null;
  const missing: string[] = [];
  for (let point = lo.charCodeAt(0); point <= hi.charCodeAt(0); point += 1) {
    const character = String.fromCharCode(point);
    if (!format.alphabet.includes(character)) missing.push(character);
  }
  return { lo, hi, missing };
}

function alphabetInWords(format: CodeFormat): string {
  const parts: string[] = [];
  const letters = rangeOf(format, /^[A-Z]$/);
  if (letters !== null) {
    const { lo, hi } = letters;
    parts.push(
      letters.missing.length === 0
        ? t("the letters {lo}–{hi}", { lo, hi })
        : t("the letters {lo}–{hi} except {missing}", { lo, hi, missing: listInWords(letters.missing) }),
    );
  }
  const digits = rangeOf(format, /^[0-9]$/);
  if (digits !== null) {
    const { lo, hi } = digits;
    parts.push(
      digits.missing.length === 0
        ? t("the digits {lo}–{hi}", { lo, hi })
        : t("the digits {lo}–{hi} except {missing}", { lo, hi, missing: listInWords(digits.missing) }),
    );
  }
  return joined(parts, t(", and "));
}

function isNonLatinLetter(character: string): boolean {
  return /^\p{L}$/u.test(character) && !/^[A-Za-z]$/.test(character);
}

export function codeProblemMessage(problem: CodeInputProblem, format: CodeFormat): string {
  switch (problem.kind) {
    case "excluded":
      return t("Two-step codes use only {alphabet}, so “{character}” can't be part of one. Check that character again.", {
        alphabet: alphabetInWords(format),
        character: visibleCharacter(problem.character),
      });
    case "foreign": {
      // Not "capital letters": a capital Ф is one, and a player on a Russian layout typed it.
      const keyboard = isNonLatinLetter(problem.character)
        ? ` ${t("Check that your keyboard is set to Latin letters.")}`
        : "";
      const refused = t("“{character}” isn't used in two-step codes. They use {alphabet}.", {
        character: visibleCharacter(problem.character),
        alphabet: alphabetInWords(format),
      });
      return `${refused}${keyboard}`;
    }
    case "tooLong":
      return t("That's longer than a two-step code, which has {count} characters.", { count: formatNumber(format.length) });
  }
}

/** The refused paste, quoted after the hint; cut at `maxInputLength`, the most the reading would look at. */
export function pastedText(text: string, format: CodeFormat): string {
  const trimmed = text.trim();
  const shown = Array.from(trimmed);
  const quoted = shown.length > format.maxInputLength ? `${shown.slice(0, format.maxInputLength).join("")}…` : trimmed;
  return t("You pasted “{text}”.", { text: quoted });
}

export function codeProgressText(reading: CodeInputReading, format: CodeFormat): string {
  return t("{count} of {total} characters", { count: formatNumber(reading.characters.length), total: formatNumber(format.length) });
}

const MS_PER_MINUTE = 60_000;
const MINUTES_PER_HOUR = 60;

/** A stated wait in words: minutes rounded up under an hour, hours from an hour on, never "about 60 minutes". */
export function waitInWords(retryAfterMs: number): string {
  const minutes = Math.ceil(Math.max(0, retryAfterMs) / MS_PER_MINUTE);
  if (minutes <= 1) return t("about a minute");
  if (minutes < MINUTES_PER_HOUR) return t("about {count} minutes", { count: formatNumber(minutes) });
  const hours = Math.round(minutes / MINUTES_PER_HOUR);
  return hours <= 1 ? t("about an hour") : t("about {count} hours", { count: formatNumber(hours) });
}
