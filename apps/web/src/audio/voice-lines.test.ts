// Polish task 2 (https://github.com/Jlore-Studios/JackiOh/blob/85d009a5d0428b477008b26f3477a0ed647e2488/docs/polish/2-sound.md), behaviors B33 and B34, and R655's file: `card-audio.json5`,
// with its words from `voice-text.json` (written from crates/cards/card-text.yaml, #2498), against
// the catalog it voices. B34's lines that use a BANNED_RULES_WORDS entry (issue #115) are named in
// the failure and in the passing test's title count, so none is lost by being under the allowance.
//
// The files are read off disk, joined by `voiceData.ts`'s `withVoiceText` as the client joins them, so
// this checks the committed files, not what the parser makes of them. Each test collects every offender
// before asserting, so a red run names them all.

import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import JSON5 from "json5";
import { describe, expect, it } from "vitest";

import {
  BANNED_RULES_WORDS,
  BANNED_WORDS_MAX_SHARE,
  CARD_HOOK_NAMES,
  KOKORO_BLEND_TOTAL,
  KOKORO_EXCLUDED_PACKS,
  KOKORO_MIN_PACKS,
  VOICE_MAX_WORDS,
  VOICE_NEW_LINE_MAX_WORDS,
} from "./constants.ts";
import { SFX_IDS } from "./sfx.ts";
import { VERB_BANK_EFFECTS } from "./test/verbBank.ts";
import { withVoiceText } from "./soundTables.ts";
import type { CardHook } from "./types.ts";
import baselineJson from "./census-baseline.json";

const here = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(here, "../../../..");
const CATALOG_PATH = resolve(REPO, "crates/cards/catalog.json");
const AUDIO_PATH = resolve(here, "card-audio.json5");
const VOICE_TEXT_PATH = resolve(here, "voice-text.json");

type EntryKind = "unit" | "spell" | "trap";
type Hook = CardHook;

/** As https://github.com/Jlore-Studios/JackiOh/blob/85d009a5d0428b477008b26f3477a0ed647e2488/docs/polish/2-sound.md maps them. */
const KIND_OF_TYPE: Readonly<Record<string, EntryKind>> = {
  Unit: "unit",
  Spell: "spell",
  "Field Spell": "spell",
  Trap: "trap",
  "Field Trap": "trap",
};

/** The hooks each kind may carry (constants.ts CARD_HOOKS), and the lines SPEC §10.11 requires of it. */
const HOOKS_OF_KIND: Readonly<Record<EntryKind, readonly Hook[]>> = {
  unit: [
    "play",
    "attack",
    "death",
    "trigger",
    "startOfTurn",
    "endOfTurn",
    "whenever",
    "activate",
    "hurt",
    "hit",
    "onPlayHook",
    "whenAttacks",
    "afterAttack",
    "afterAttacked",
    "allyAttacked",
    "allyAttack",
    "startOfGame",
    "entersHand",
    "delayed",
  ],
  spell: ["cast", "trigger", "startOfTurn", "endOfTurn", "whenever", "activate", "hit", "onPlayHook", "allyAttacked", "allyAttack", "startOfGame", "entersHand", "delayed"],
  trap: ["cast", "trigger", "startOfTurn", "endOfTurn", "whenever", "activate", "hit", "onPlayHook", "allyAttacked", "allyAttack", "startOfGame", "entersHand", "delayed"],
};
const LINES_OF_KIND: Readonly<Record<EntryKind, readonly Hook[]>> = {
  unit: ["play", "attack", "death"],
  spell: ["cast"],
  trap: ["cast"],
};
/** The hooks SPEC §10.11 gives a line, of any kind: what B33's counts count. */
const REQUIRED_HOOKS: ReadonlySet<string> = new Set(["play", "attack", "death", "cast"]);
/** The fields a hook's assignment allows (types.ts HookAssignment). */
const ASSIGNMENT_FIELDS: readonly string[] = ["voice", "text", "lines", "effect"];

/** R501: the SAPI voices a Windows install ships, which the SAPI voices choose from. */
const SAPI_VOICES: readonly string[] = ["Microsoft David Desktop", "Microsoft Zira Desktop"];
/** gen-voice.mjs's FILTER_CHARSET: filter names, numbers, `=`, `:`, `,`, `.`, `|` and `-`. */
const FILTER_CHARSET = /^[a-z0-9_=:,.|-]*$/;
/** R501, R5526000: the fields each backend's voices may carry. */
const BACKEND_FIELDS: Readonly<Record<string, readonly string[]>> = {
  say: ["backend", "say", "rate", "pbas", "pmod", "web", "gain"],
  sapi: ["backend", "voice", "rate", "semitones", "filter", "web", "gain"],
  kokoro: ["backend", "blend", "accent", "speed", "semitones", "filter", "web", "gain"],
};
/** R5526000: one of Kokoro-82M's English voice packs, as gen-voice.mjs's KOKORO_PACK. */
const KOKORO_PACK = /^[ab][fm]_[a-z]+$/;
/**
 * R5526000: the words with no vowel a Kokoro line may say as letters or as misaki reads them; any other
 * needs a spoken form in scripts/kokoro-spoken.json5, or misaki spells it out ("Bzzt" as "B, Z, Z, T").
 */
const READ_AS_WRITTEN: ReadonlySet<string> = new Set(["c", "cn", "ctrl", "gg", "jc", "mmm", "mr", "s", "t", "v", "x", "z"]);
const SPOKEN_PATH = resolve(here, "../../scripts/kokoro-spoken.json5");

/** B34's charset, verbatim. */
const LINE_CHARSET = /^[A-Za-z ,.'!?-]+$/;

/** R655: a card entry's first line, `    "<id>": { // <the card's name>`. */
const ENTRY_LINE = /^ {4}"([^"]+)": \{ \/\/ (.+)$/;

type Json = Record<string, unknown>;

/**
 * Whether `source` carries a comma before a closing brace, as `/,\s*\n\s*\}/` reads it: a line
 * ending in a comma, then blank lines, then a line opening with `}` (#4009).
 */
function hasTrailingCommaBeforeBrace(source: string): boolean {
  const lines = source.split("\n");
  return lines.some((line, at) => {
    if (!line.trimEnd().endsWith(",")) return false;
    for (let next = at + 1; next < lines.length; next++) {
      const following = lines[next] ?? "";
      if (following.trim() === "") continue;
      return /^\s*\}/.test(following);
    }
    return false;
  });
}

function isRecord(value: unknown): value is Json {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

const catalogRaw = JSON.parse(readFileSync(CATALOG_PATH, "utf8")) as unknown;
if (!isRecord(catalogRaw)) throw new Error(`${CATALOG_PATH}: expected an object keyed by card id`);
const CATALOG = catalogRaw as Record<string, { type?: unknown; name?: unknown }>;
const CATALOG_IDS: readonly string[] = Object.keys(CATALOG);

const SOURCE = readFileSync(AUDIO_PATH, "utf8");
/** The file as written, its words not joined in. */
const WRITTEN = JSON5.parse<unknown>(SOURCE);
const voiceTextRaw = JSON.parse(readFileSync(VOICE_TEXT_PATH, "utf8")) as unknown;
const VOICE_TEXT: Json = isRecord(voiceTextRaw) ? voiceTextRaw : {};
const tableRaw = withVoiceText(WRITTEN, voiceTextRaw);
if (!isRecord(tableRaw)) throw new Error(`${AUDIO_PATH}: expected an object`);
const TABLE: Json = tableRaw;
const VOICES: Json = isRecord(TABLE.voices) ? TABLE.voices : {};
const EFFECTS: Json = isRecord(TABLE.effects) ? TABLE.effects : {};
const CARDS: Record<string, Json> = Object.fromEntries(
  Object.entries(isRecord(TABLE.cards) ? TABLE.cards : {}).map(([id, entry]) => [id, isRecord(entry) ? entry : {}]),
);

function catalogKind(id: string): EntryKind | undefined {
  const type = CATALOG[id]?.type;
  return typeof type === "string" ? KIND_OF_TYPE[type] : undefined;
}

/**
 * R2783000: a hook's marker comes as the hook starts to resolve, even when its effects then do nothing,
 * and each of these cards checks its condition inside the hook, after the marker. A sound on such a hook
 * would play on runs where the card does nothing, so these hooks get none (#5600's review).
 * - Ravager's `whenever` runs on every Unit's death while it is on the field. It gains only when it was
 *   the killer (`c009_ravager.rs`).
 * - Level Up!'s `allyAttack` runs on every attack by one of its controller's Units (`combat.rs` marks each
 *   one). It makes a Unit Radiant only when that Unit survived, and on the base face only when it destroyed
 *   an enemy Unit (`c031_level_up.rs`).
 * - Corpse Eater's in-hand `whenever` runs on every `destroyed`, a token's or a Field Spell's included. It
 *   feeds only on a non-token Unit, and not at all once at its cap (`c056_corpse_eater.rs`).
 */
const SILENT_HOOKS: Readonly<Record<string, readonly Hook[]>> = {
  "traininggrounds-009": ["whenever"],
  "traininggrounds-031": ["allyAttack"],
  "traininggrounds-056": ["whenever"],
};

/** Every hook assignment in the file, whatever its shape, so a malformed one is still checked. */
type Assignment = { defId: string; key: string; hook: string; value: unknown };

function allAssignments(): Assignment[] {
  return Object.entries(CARDS).flatMap(([defId, entry]) =>
    Object.entries(entry).map(([hook, value]) => ({ defId, key: `${defId}-${hook}`, hook, value })),
  );
}

/** The effects some card's hook names, each name of a list (R5188000) among them. */
function usedEffects(): Set<string> {
  return new Set(allAssignments().flatMap(({ value }) => (isRecord(value) ? (effectNames(value.effect) ?? []) : [])));
}

/**
 * #5190, #5217: the spell verbs' bank effects that no card names yet (the card parts, #5187, will). Written
 * out here, never read off the verb table, so a card that names one fails "R655 takes an effect off
 * UNUSED_VERB_EFFECTS once a card names it" until the name is taken off, and the list only shrinks.
 * Classic #5 Tesla (#5192) names the lightning ones, and Stinkyscape (#5196) the poison and holy ones.
 */
const UNUSED_VERB_EFFECTS: readonly string[] = [];

/** A voice and its words: one text, or (R5188000) a pool of lines. */
function isLine(value: unknown): boolean {
  return isRecord(value) && typeof value.voice === "string" && (typeof value.text === "string" || Array.isArray(value.lines));
}

/** R5188000: a hook's effect, one name or a non-empty list of them, as its names; null when it is neither. */
function effectNames(effect: unknown): string[] | null {
  if (typeof effect === "string") return [effect];
  if (Array.isArray(effect) && effect.length > 0 && effect.every((name) => typeof name === "string")) return effect as string[];
  return null;
}

/**
 * Every line the file carries, by its key and its line's name: a trigger's lines count one by one
 * (`trigger<n>`, R1088), and so does a pool's (`<hook>`, then `<hook><n>` from 2, R5188000).
 */
type Line = { key: string; defId: string; line: string; hook: Hook; text: unknown };

function allLines(): Line[] {
  return allAssignments()
    .filter(({ hook, value }) => (CARD_HOOK_NAMES as readonly string[]).includes(hook) && isRecord(value) && ("voice" in value || "text" in value || "lines" in value))
    .flatMap(({ defId, hook, value }) => {
      const lines = (value as Json).lines;
      const named = (line: string, text: unknown): Line => ({ key: `${defId}-${line}`, defId, line, hook: hook as Hook, text });
      if (Array.isArray(lines)) {
        return lines.map((text, i) => named(hook === "trigger" ? `trigger${i + 1}` : i === 0 ? hook : `${hook}${i + 1}`, text));
      }
      return [named(hook, (value as Json).text)];
    });
}

/** R5194001: a line's words without case or punctuation: each run of anything but a letter or an apostrophe is one space. */
function lineWords(text: string): string {
  return text.toLowerCase().replace(/[^a-z']+/g, " ").trim();
}

/** R5194001: one entry per line `isNew` picks whose words another line of `lines` has, naming the others' keys. */
function repeatedLines(lines: readonly Line[], isNew: (line: Line) => boolean): string[] {
  const keysByWords = new Map<string, string[]>();
  for (const { key, text } of lines) {
    if (typeof text !== "string") continue;
    const words = lineWords(text);
    keysByWords.set(words, [...(keysByWords.get(words) ?? []), key]);
  }
  return lines.filter(isNew).flatMap(({ key, text }) => {
    if (typeof text !== "string") return [];
    const others = (keysByWords.get(lineWords(text)) ?? []).filter((other) => other !== key);
    return others.length === 0 ? [] : [`${key}: ${JSON.stringify(text)} repeats ${others.join(", ")}`];
  });
}

/** R501, R5526000: the backend a voice renders with, `say` when it names none. */
function backendOf(name: string): string {
  const voice = VOICES[name];
  return isRecord(voice) && typeof voice.backend === "string" ? voice.backend : "say";
}

/** R501: a voice rendered by Windows SAPI rather than macOS `say`. */
function isSapi(name: string): boolean {
  return backendOf(name) === "sapi";
}

function isSay(name: string): boolean {
  return backendOf(name) === "say";
}

function referencedVoices(): string[] {
  const names = new Set<string>();
  for (const { value } of allAssignments()) {
    if (isRecord(value) && typeof value.voice === "string") names.add(value.voice);
  }
  return [...names].sort();
}

function inRange(value: unknown, min: number, max: number): boolean {
  return typeof value === "number" && Number.isFinite(value) && value >= min && value <= max;
}

/** B34: a word is a whitespace-separated token that contains a letter ("..." alone is not one). */
function wordCount(text: string): number {
  return text.split(/\s+/).filter((token) => /[A-Za-z]/.test(token)).length;
}

/** B34 (issue #115): whether `offending` lines out of `total` are strictly fewer than the allowed share. */
function withinBannedShare(offending: number, total: number): boolean {
  return total > 0 && offending / total < BANNED_WORDS_MAX_SHARE;
}

/** B34: whole word, case-insensitive; a multi-word entry matches across any run of whitespace. */
function bannedMatcher(word: string): RegExp {
  const body = word
    .trim()
    .split(/\s+/)
    .map((part) => part.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"))
    .join("\\s+");
  return new RegExp(`(?<![A-Za-z])${body}(?![A-Za-z])`, "i");
}

function collapse(text: string): string {
  return text.replace(/\s+/g, " ").trim();
}

/** R655: each card entry's id and the name its comment gives, in file order, read off the raw text. */
function entryComments(): { id: string; name: string }[] {
  const lines = SOURCE.split(/\r?\n/);
  const start = lines.findIndex((line) => /^ {2}cards: \{\s*$/.test(line));
  if (start < 0) return [];
  const end = lines.findIndex((line, at) => at > start && /^ {2}\}/.test(line));
  return lines
    .slice(start + 1, end < 0 ? lines.length : end)
    .flatMap((line) => {
      const match = ENTRY_LINE.exec(line);
      return match?.[1] === undefined || match[2] === undefined ? [] : [{ id: match[1], name: collapse(match[2]) }];
    });
}

describe("card-audio.json5 covers the catalog (B33)", () => {
  it("B33 holds one cards entry per catalog card, Core's 111 among them", () => {
    expect(
      CATALOG_IDS.filter((id) => id.startsWith("core-")),
      "crates/cards/catalog.json holds the 100 Core cards and 11 tokens",
    ).toHaveLength(111);
    expect(Object.keys(CARDS), "one cards entry per catalog id").toHaveLength(CATALOG_IDS.length);
  });

  it("B33 leaves no catalog id, tokens included, without an entry", () => {
    const missing = CATALOG_IDS.filter((id) => !(id in CARDS));
    expect(missing, "catalog ids with no card-audio entry").toEqual([]);
  });

  it("B33 has no entry for an id the catalog does not hold", () => {
    const known = new Set(CATALOG_IDS);
    const extra = Object.keys(CARDS).filter((id) => !known.has(id));
    expect(extra, "card-audio entries for ids outside crates/cards/catalog.json").toEqual([]);
  });

  it("B33 takes every entry's kind from its catalog type, which the file never states", () => {
    const unknownTypes = CATALOG_IDS.filter((id) => catalogKind(id) === undefined).map(
      (id) => `${id}: catalog type ${JSON.stringify(CATALOG[id]?.type)}`,
    );
    expect(unknownTypes, "every catalog type is Unit, Spell, Field Spell, Trap or Field Trap").toEqual([]);

    const stated = Object.entries(CARDS)
      .filter(([, entry]) => "kind" in entry || "persona" in entry)
      .map(([id]) => id);
    expect(stated, "entries that state a kind or a persona of their own").toEqual([]);
  });

  it("B33 R1448 gives every unit a play, an attack and a death line and no cast hook", () => {
    const wrong: string[] = [];
    for (const id of CATALOG_IDS.filter((catalogId) => catalogKind(catalogId) === "unit")) {
      const entry = CARDS[id] ?? {};
      if (!isLine(entry.play)) wrong.push(`${id}: no play line`);
      if (!isLine(entry.attack)) wrong.push(`${id}: no attack line`);
      if (!isLine(entry.death)) wrong.push(`${id}: no death line`);
      if ("cast" in entry) wrong.push(`${id}: a unit carries a cast hook`);
    }
    expect(wrong).toEqual([]);
  });

  it("B33 gives every spell and trap a cast line and no play, attack or death hook", () => {
    const wrong: string[] = [];
    for (const id of CATALOG_IDS.filter((catalogId) => catalogKind(catalogId) !== "unit")) {
      const entry = CARDS[id] ?? {};
      if (!isLine(entry.cast)) wrong.push(`${id}: no cast line`);
      for (const hook of ["play", "attack", "death"] as const) {
        if (hook in entry) wrong.push(`${id}: a ${String(catalogKind(id))} carries a ${hook} hook`);
      }
    }
    expect(wrong).toEqual([]);
  });

  it("B33 puts no hook on an entry outside CARD_HOOK_NAMES and its kind's, and no field on a hook but voice, text and effect", () => {
    expect([...CARD_HOOK_NAMES], "the hooks constants.ts CARD_HOOKS names").toEqual([
      "play",
      "attack",
      "death",
      "cast",
      "trigger",
      "startOfTurn",
      "endOfTurn",
      "whenever",
      "activate",
      "hurt",
      "hit",
      "onPlayHook",
      "whenAttacks",
      "afterAttack",
      "afterAttacked",
      "allyAttacked",
      "allyAttack",
      "startOfGame",
      "entersHand",
      "delayed",
    ]);
    const wrong: string[] = [];
    for (const { defId, key, hook, value } of allAssignments()) {
      const kind = catalogKind(defId);
      if (!(CARD_HOOK_NAMES as readonly string[]).includes(hook)) {
        wrong.push(`${key}: "${hook}" is not a hook`);
        continue;
      }
      if (kind !== undefined && !HOOKS_OF_KIND[kind].includes(hook as Hook)) wrong.push(`${key}: a ${kind} has no ${hook} hook`);
      if (!isRecord(value)) {
        wrong.push(`${key}: ${JSON.stringify(value)} is not an object`);
        continue;
      }
      for (const field of Object.keys(value)) {
        if (!ASSIGNMENT_FIELDS.includes(field)) wrong.push(`${key}: unexpected field "${field}"`);
      }
      if ("voice" in value !== ("text" in value || "lines" in value)) wrong.push(`${key}: a voice without a text or lines, or a text or lines without a voice`);
      if (!("voice" in value) && !("effect" in value)) wrong.push(`${key}: neither a line nor an effect`);
      if ("text" in value && "lines" in value) wrong.push(`${key}: both a text and lines`);
      for (const field of ASSIGNMENT_FIELDS) {
        if (field === "lines") {
          if ("lines" in value && (!Array.isArray(value.lines) || value.lines.length === 0 || value.lines.some((line) => typeof line !== "string" || line.trim() === ""))) {
            wrong.push(`${key}: lines is ${JSON.stringify(value.lines)}`);
          }
          continue;
        }
        // R5188000: an effect may be a list of the bank's effects.
        if (field === "effect" && field in value && effectNames(value.effect) !== null) continue;
        if (field in value && typeof value[field] !== "string") wrong.push(`${key}: ${field} is ${JSON.stringify(value[field])}`);
      }
    }
    expect(wrong).toEqual([]);
  });

  it("R2783000 R5188000 puts no sound on a hook whose marker comes on runs where the card does nothing (SILENT_HOOKS)", () => {
    const sounded = Object.entries(SILENT_HOOKS).flatMap(([defId, hooks]) =>
      hooks.filter((hook) => CARDS[defId]?.[hook] !== undefined).map((hook) => `${defId}-${hook}`),
    );
    expect(sounded, "a line or an effect there would play when the card did nothing").toEqual([]);
    const unknown = Object.keys(SILENT_HOOKS).filter((defId) => catalogKind(defId) === undefined);
    expect(unknown, "SILENT_HOOKS names only catalog cards").toEqual([]);
  });

  it("B33 names only voices that exist", () => {
    const dangling = allAssignments()
      .filter(({ value }) => isRecord(value) && "voice" in value)
      .filter(({ value }) => {
        const voice = (value as Json).voice;
        return typeof voice !== "string" || !isRecord(VOICES[voice]);
      })
      .map(({ key, value }) => `${key}: voice ${JSON.stringify((value as Json).voice)}`);
    expect(dangling, "lines whose voice is missing from voices").toEqual([]);
  });

  it("B33 gives every referenced `say` voice a non-empty say voice", () => {
    const voices = referencedVoices();
    expect(voices.length, "the cards table names at least one voice").toBeGreaterThan(0);
    const wrong = voices
      .filter((name) => isRecord(VOICES[name]) && isSay(name))
      .filter((name) => {
        const say = (VOICES[name] as Json).say;
        return typeof say !== "string" || say.trim() === "";
      });
    expect(wrong, "voices with no usable `say -v` voice").toEqual([]);
  });

  it("R501 gives every referenced SAPI voice a SAPI voice, a rate in -50-100, semitones in -12-12 and a filter chain", () => {
    // Since R5526000 the shipped bank names none; a SAPI voice added back is held to these.
    const sapi = referencedVoices().filter(isSapi);
    const wrong: string[] = [];
    for (const name of sapi) {
      const voice = VOICES[name] as Json;
      if (typeof voice.voice !== "string" || !SAPI_VOICES.includes(voice.voice)) {
        wrong.push(`${name}: voice ${JSON.stringify(voice.voice)}`);
      }
      if (!inRange(voice.rate, -50, 100)) wrong.push(`${name}: rate ${JSON.stringify(voice.rate)}`);
      if (!inRange(voice.semitones, -12, 12)) wrong.push(`${name}: semitones ${JSON.stringify(voice.semitones)}`);
      if (typeof voice.filter !== "string" || !FILTER_CHARSET.test(voice.filter)) {
        wrong.push(`${name}: filter ${JSON.stringify(voice.filter)}`);
      }
    }
    expect(wrong).toEqual([]);
  });

  it("R501 R5526000 keeps each backend's fields to its own voices: say, pbas and pmod only on a `say` voice, blend, accent and speed only on a Kokoro one", () => {
    const wrong: string[] = [];
    for (const [name, voice] of Object.entries(VOICES)) {
      if (!isRecord(voice)) continue;
      const allowed = BACKEND_FIELDS[backendOf(name)];
      if (allowed === undefined) {
        wrong.push(`${name}: backend ${JSON.stringify(voice.backend)}`);
        continue;
      }
      for (const field of Object.keys(voice)) {
        if (!allowed.includes(field)) wrong.push(`${name}: a ${backendOf(name)} voice carries ${field}`);
      }
    }
    expect(wrong).toEqual([]);
  });

  it("R5526000 voices every line with Kokoro: each voice a blend of at least KOKORO_MIN_PACKS packs, none excluded, whole weights summing to KOKORO_BLEND_TOTAL", () => {
    const wrong: string[] = [];
    for (const name of Object.keys(VOICES)) {
      const voice = VOICES[name];
      if (!isRecord(voice)) continue;
      if (backendOf(name) !== "kokoro") {
        wrong.push(`${name}: a ${backendOf(name)} voice`);
        continue;
      }
      const blend = isRecord(voice.blend) ? Object.entries(voice.blend) : [];
      if (blend.length < KOKORO_MIN_PACKS) wrong.push(`${name}: a blend of ${blend.length} pack(s)`);
      for (const [pack, weight] of blend) {
        if (!KOKORO_PACK.test(pack)) wrong.push(`${name}: pack ${pack}`);
        if (KOKORO_EXCLUDED_PACKS.includes(pack)) wrong.push(`${name}: ${pack} is excluded`);
        if (!Number.isInteger(weight) || (weight as number) < 1) wrong.push(`${name}: ${pack} weighs ${JSON.stringify(weight)}`);
      }
      const total = blend.reduce((sum, [, weight]) => sum + (typeof weight === "number" ? weight : 0), 0);
      if (total !== KOKORO_BLEND_TOTAL) wrong.push(`${name}: weights sum to ${total}`);
      if (voice.accent !== "us" && voice.accent !== "uk") wrong.push(`${name}: accent ${JSON.stringify(voice.accent)}`);
      if (!inRange(voice.speed, 0.5, 2)) wrong.push(`${name}: speed ${JSON.stringify(voice.speed)}`);
      if (!inRange(voice.semitones, -12, 12)) wrong.push(`${name}: semitones ${JSON.stringify(voice.semitones)}`);
      if (typeof voice.filter !== "string" || !FILTER_CHARSET.test(voice.filter)) wrong.push(`${name}: filter ${JSON.stringify(voice.filter)}`);
    }
    expect(Object.keys(VOICES).length, "the bank has voices").toBeGreaterThan(0);
    expect(wrong).toEqual([]);
  });

  it("R5526000 gives every voiced word with no vowel a spoken form, unless it is one Kokoro may read as written", () => {
    const spoken = JSON5.parse<Record<string, string>>(readFileSync(SPOKEN_PATH, "utf8"));
    const texts = [
      ...allLines().map(({ key, text }) => ({ key, text })),
      ...Object.entries(isRecord(VOICE_TEXT.emotes) ? VOICE_TEXT.emotes : {}).flatMap(([portrait, lines]) =>
        Object.entries(isRecord(lines) ? lines : {}).map(([line, text]) => ({ key: `emote-${portrait}-${line}`, text })),
      ),
    ];
    const wrong: string[] = [];
    for (const { key, text } of texts) {
      if (typeof text !== "string") continue;
      // A word keeps its apostrophe ("I'm", "Shh's"); its spoken form is looked up by the part before it, as gen-voice.mjs matches it.
      for (const word of text.match(/[A-Za-z]+(?:'[A-Za-z]+)*/g) ?? []) {
        const lower = word.toLowerCase();
        const stem = lower.split("'")[0] ?? lower;
        if (!/[aeiouy]/.test(lower) && !Object.hasOwn(spoken, stem) && !READ_AS_WRITTEN.has(stem)) wrong.push(`${key}: ${word}`);
      }
    }
    expect(texts.length, "lines to check").toBeGreaterThan(0);
    expect(wrong, "words misaki would spell out letter by letter").toEqual([]);
  });

  it("B33 keeps every referenced `say` voice's rate within 90-360 and its pbas and pmod within 0-127", () => {
    const wrong: string[] = [];
    for (const name of referencedVoices().filter(isSay)) {
      const voice = VOICES[name];
      if (!isRecord(voice)) continue;
      if (!inRange(voice.rate, 90, 360)) wrong.push(`${name}: rate ${JSON.stringify(voice.rate)}`);
      if (!inRange(voice.pbas, 0, 127)) wrong.push(`${name}: pbas ${JSON.stringify(voice.pbas)}`);
      if (!inRange(voice.pmod, 0, 127)) wrong.push(`${name}: pmod ${JSON.stringify(voice.pmod)}`);
      if ("gain" in voice && !inRange(voice.gain, 0, 2)) wrong.push(`${name}: gain ${JSON.stringify(voice.gain)}`);
    }
    expect(wrong).toEqual([]);
  });

  it("B33 keeps every referenced voice's web pitch within 0-2 and web rate within 0.1-10", () => {
    const wrong: string[] = [];
    for (const name of referencedVoices()) {
      const voice = VOICES[name];
      if (!isRecord(voice)) continue;
      const web = voice.web;
      if (!isRecord(web)) {
        wrong.push(`${name}: no web block`);
        continue;
      }
      if (!inRange(web.pitch, 0, 2)) wrong.push(`${name}: web pitch ${JSON.stringify(web.pitch)}`);
      if (!inRange(web.rate, 0.1, 10)) wrong.push(`${name}: web rate ${JSON.stringify(web.rate)}`);
    }
    expect(wrong).toEqual([]);
  });

  it("B33 gives Core 44 units (the Ghoul Token included, R353) and 67 spells and traps (The Coin included, R245), which is 155 lines", () => {
    const kinds = Object.keys(CARDS)
      .filter((id) => id.startsWith("core-"))
      .map(catalogKind);
    expect(kinds.filter((kind) => kind === "unit"), "unit entries").toHaveLength(44);
    expect(kinds.filter((kind) => kind === "spell" || kind === "trap"), "spell and trap entries").toHaveLength(67);
    // The lines SPEC §10.11 requires: an attack line (R655) is optional and not counted.
    const coreLines = allAssignments().filter(
      ({ defId, hook, value }) => defId.startsWith("core-") && REQUIRED_HOOKS.has(hook) && hook !== "attack" && isLine(value),
    );
    expect(coreLines, "Core's lines in the table").toHaveLength(155);
  });

  it("B33 R1448 gives every card a line per its kind: three times the units plus the spells and traps", () => {
    const units = Object.keys(CARDS).filter((id) => catalogKind(id) === "unit").length;
    // R1448: a Unit's attack line (R655) is required beside its play and death lines.
    const lines = allAssignments().filter(({ hook, value }) => REQUIRED_HOOKS.has(hook) && isLine(value));
    expect(lines, "lines in the table").toHaveLength(units * 3 + (Object.keys(CARDS).length - units));
    const required = Object.keys(CARDS).flatMap((id) => {
      const kind = catalogKind(id);
      return kind === undefined ? [] : LINES_OF_KIND[kind].map((hook) => `${id}-${hook}`);
    });
    expect(lines.map(({ key }) => key).sort(), "the lines are exactly the ones SPEC §10.11 requires").toEqual(required.sort());
  });
});

describe("every voice line is short, plain flavour (B34)", () => {
  it("B34 has no empty or blank line", () => {
    const lines = allLines();
    expect(lines.length, "lines to check").toBeGreaterThan(0);
    const empty = lines.filter(({ text }) => typeof text !== "string" || text.trim() === "").map(({ key }) => key);
    expect(empty, "lines that are missing, not strings, or blank").toEqual([]);
  });

  it("B34 uses only letters, spaces and , . ' ! ? - in every line", () => {
    const wrong = allLines()
      .filter(({ text }) => typeof text !== "string" || !LINE_CHARSET.test(text))
      .map(({ key, text }) => `${key}: ${JSON.stringify(text)}`);
    expect(wrong, "lines outside /^[A-Za-z ,.'!?-]+$/").toEqual([]);
  });

  it("B34 R5188000 keeps every line within VOICE_MAX_WORDS for its hook (play 8, attack 4, death 6, cast 8, trigger 8, a recurring hook's 4)", () => {
    expect(VOICE_MAX_WORDS, "the limits the Surface fixes").toEqual({
      play: 8,
      attack: 4,
      death: 6,
      cast: 8,
      trigger: 8,
      startOfTurn: 4,
      endOfTurn: 4,
      whenever: 4,
      activate: 4,
      hurt: 4,
      hit: 4,
      onPlayHook: 4,
      whenAttacks: 4,
      afterAttack: 4,
      afterAttacked: 4,
      allyAttacked: 4,
      allyAttack: 4,
      startOfGame: 4,
      entersHand: 4,
      delayed: 4,
    });
    expect(wordCount("Too... slow...")).toBe(2);
    expect(wordCount("Oops - Surf's up!")).toBe(3);

    const long = allLines()
      .filter(({ hook, text }) => typeof text === "string" && wordCount(text) > VOICE_MAX_WORDS[hook])
      .map(({ key, hook, text }) => `${key}: ${wordCount(String(text))} words > ${VOICE_MAX_WORDS[hook]}`);
    expect(long, "lines over their word limit").toEqual([]);
  });

  it("R5188001 R5222002 keeps every line missing from census-baseline.json within VOICE_NEW_LINE_MAX_WORDS, a set new since it by its hooks' limits", () => {
    expect(VOICE_NEW_LINE_MAX_WORDS).toBe(4);
    const baseline = baselineJson as Readonly<Record<string, readonly string[]>>;
    // R5222002: a set with no card in the baseline (one that shipped after it, Felinors vs Humans the first)
    // writes its lines to VOICE_MAX_WORDS per hook, as every set has (R1448), with a budget raise of its own.
    const setOf = (defId: string): string => defId.split("-")[0] ?? defId;
    const baselineSets = new Set(Object.keys(baseline).map(setOf));
    expect(baselineSets.has("core") && !baselineSets.has("felinorsvshumans"), "the sets the baseline holds").toBe(true);
    const lines = allLines().filter(({ defId }) => baselineSets.has(setOf(defId)));
    const added = lines.filter(({ defId, line }) => !(baseline[defId] ?? []).includes(line));
    // Every line on `main` before R5188000 is in the baseline, so none of today's is new.
    expect(lines.length - added.length, "lines the baseline holds").toBeGreaterThan(2000);
    const long = added
      .filter(({ text }) => typeof text === "string" && wordCount(text) > VOICE_NEW_LINE_MAX_WORDS)
      .map(({ key, text }) => `${key}: ${wordCount(String(text))} words > ${VOICE_NEW_LINE_MAX_WORDS}`);
    expect(long, "lines added since the baseline over four words").toEqual([]);
  });

  it("R5194001 gives every line added since census-baseline.json, of a set the baseline holds, words no other line has", () => {
    expect(lineWords("Ow, my  GEARS!")).toBe("ow my gears");
    expect(lineWords("Don't-stop...")).toBe("don't stop");
    const sample = (key: string, line: string, text: string): Line => ({ key, defId: key.slice(0, -line.length - 1), line, hook: "play", text });
    const old = sample("core-004-play", "play", "Ow my gears.");
    const copy = sample("core-005-play2", "play2", "ow, MY gears!");
    const fresh = sample("core-006-play2", "play2", "Fresh words.");
    const own = sample("core-006-play3", "play3", "fresh WORDS");
    // A new line that repeats a shipped one, and two new lines of one card that repeat each other.
    expect(repeatedLines([old, copy, fresh, own], (line) => line !== old)).toEqual([
      `core-005-play2: "ow, MY gears!" repeats core-004-play`,
      `core-006-play2: "Fresh words." repeats core-006-play3`,
      `core-006-play3: "fresh WORDS" repeats core-006-play2`,
    ]);
    const baseline = baselineJson as Readonly<Record<string, readonly string[]>>;
    const setOf = (defId: string): string => defId.split("-")[0] ?? defId;
    const baselineSets = new Set(Object.keys(baseline).map(setOf));
    const isNew = ({ defId, line }: Line): boolean => baselineSets.has(setOf(defId)) && !(baseline[defId] ?? []).includes(line);
    expect(repeatedLines(allLines(), isNew), "lines added since the baseline that repeat another word for word").toEqual([]);
  });

  it("#5192 lets no line added since census-baseline.json repeat another line word for word", () => {
    // Two lines are the same words when they match with case, punctuation and spacing set aside.
    const plain = (text: string): string => text.toLowerCase().replace(/[^a-z\s]/g, "").replace(/\s+/g, " ").trim();
    expect(plain("Ow, OW!  ow")).toBe("ow ow ow");
    const baseline = baselineJson as Readonly<Record<string, readonly string[]>>;
    const setOf = (defId: string): string => defId.split("-")[0] ?? defId;
    const baselineSets = new Set(Object.keys(baseline).map(setOf));
    const lines = allLines().filter((line): line is Line & { text: string } => typeof line.text === "string");
    const added = lines.filter(({ defId, line }) => baselineSets.has(setOf(defId)) && !(baseline[defId] ?? []).includes(line));
    expect(added.length, "lines added since the baseline").toBeGreaterThan(0);
    // Each line's words once, not once for every added line it is compared with (#5728: thousands of lines each
    // way kept this test past vitest's five seconds on a busy runner, which failed Stryker's first test run).
    const keysByWords = new Map<string, string[]>();
    for (const { key, text } of lines) keysByWords.set(plain(text), [...(keysByWords.get(plain(text)) ?? []), key]);
    const repeats = added.flatMap((a) =>
      (keysByWords.get(plain(a.text)) ?? []).filter((key) => key !== a.key).map((key) => `${a.key} repeats ${key}: ${JSON.stringify(a.text)}`),
    );
    expect(repeats, "added lines that repeat another line word for word").toEqual([]);
  });

  it("#5187 adds no line since census-baseline.json that repeats another line word for word, the card's own included", () => {
    const baseline = baselineJson as Readonly<Record<string, readonly string[]>>;
    const setOf = (defId: string): string => defId.split("-")[0] ?? defId;
    const baselineSets = new Set(Object.keys(baseline).map(setOf));
    const words = (text: string): string => text.toLowerCase().replace(/[^a-z' ]+/g, " ").trim().split(/\s+/).join(" ");
    expect(words("Oops - Surf's up!")).toBe(words("oops, surf's UP"));
    const lines = allLines().filter((line): line is Line & { text: string } => typeof line.text === "string");
    // Each line's words once, as #5192's test reads them (#5728: comparing every added line with every line took
    // this test to 4.7 s, a busy runner past vitest's five seconds, which fails Stryker's first test run).
    const keysByWords = new Map<string, string[]>();
    for (const { key, text } of lines) keysByWords.set(words(text), [...(keysByWords.get(words(text)) ?? []), key]);
    const added = lines.filter(({ defId, line }) => baselineSets.has(setOf(defId)) && !(baseline[defId] ?? []).includes(line));
    const repeats = added.flatMap(({ key, text }) =>
      (keysByWords.get(words(text)) ?? []).filter((other) => other !== key).map((other) => `${key} repeats ${other}: ${JSON.stringify(text)}`),
    );
    expect(repeats, "lines added since census-baseline.json that repeat another line").toEqual([]);
  });

  it("B34 passes a corpus with fewer than 2% of its lines restating rules vocabulary, and no more", () => {
    expect(BANNED_WORDS_MAX_SHARE).toBe(0.02);
    expect(withinBannedShare(0, 100)).toBe(true);
    expect(withinBannedShare(1, 100)).toBe(true);
    expect(withinBannedShare(2, 100)).toBe(false);
    expect(withinBannedShare(1, 51)).toBe(true);
    expect(withinBannedShare(1, 50)).toBe(false);
    // An empty corpus proves nothing.
    expect(withinBannedShare(0, 0)).toBe(false);
  });

  it("B34 uses a BANNED_RULES_WORDS entry as a whole word, in any case, in fewer than 2% of the lines", () => {
    expect([...BANNED_RULES_WORDS], "the rules vocabulary the Surface bans").toEqual([
      "Taunt", "Divine Shield", "Reborn", "Lifesteal", "Poisonous", "First Strike", "Trample", "Cleave", "Pierce",
      "Immutable", "Indestructible", "Stack", "Echo", "Combo", "Discover", "Recruit", "Tribute",
      "Embiggen", "Radiant", "Armor", "Rush", "Charge", "Cry", "Deathrattle", "Battlecry", "mana",
      "damage", "summon", "exile", "fatigue", "backrow", "graveyard",
      "Embiggened",
      "Animated", "Activate", "Brittle", "Nerf", "Buff", "Spell Damage", "Immune to Spells", "Counter",
      "Flicker", "Plague Counter",
    ]);
    expect(bannedMatcher("Taunt").test("I TAUNT you!")).toBe(true);
    expect(bannedMatcher("Divine Shield").test("a divine  shield, dear")).toBe(true);
    expect(bannedMatcher("Echo").test("Echoes of the past")).toBe(false);
    expect(bannedMatcher("mana").test("Banana!")).toBe(false);

    const matchers = BANNED_RULES_WORDS.map((word) => ({ word, pattern: bannedMatcher(word) }));
    const offences: string[] = [];
    const offendingLines = new Set<string>();
    const lines = allLines().filter(({ text }) => typeof text === "string");
    for (const { key, text } of lines) {
      for (const { word, pattern } of matchers) {
        if (pattern.test(String(text))) {
          offences.push(`${key}: "${word}" in ${JSON.stringify(text)}`);
          offendingLines.add(key);
        }
      }
    }
    // Each offender is named, so a pass under the allowance still shows what stands.
    expect(
      withinBannedShare(offendingLines.size, lines.length),
      `${String(offendingLines.size)} of ${String(lines.length)} lines restate rules vocabulary, which must be under ${String(BANNED_WORDS_MAX_SHARE * 100)}%: ${offences.join("; ")}`,
    ).toBe(true);
  });
});

describe("card-audio.json5's layout and effects (R655)", () => {
  it("R655 holds four sections, voices, effects, cards and emotes, in that order", () => {
    expect(Object.keys(TABLE)).toEqual(["voices", "effects", "cards", "emotes"]);
  });

  it("R655 names each card in a comment on the line of its id, as the catalog does, in catalog order", () => {
    const comments = entryComments();
    const wrong = comments
      .filter(({ id, name }) => {
        const catalogName = CATALOG[id]?.name;
        return typeof catalogName !== "string" || collapse(catalogName) !== name;
      })
      .map(({ id, name }) => `${id}: comment "${name}", catalog name ${JSON.stringify(CATALOG[id]?.name)}`);
    expect(wrong, "entries whose comment is not the card's catalog name (`cargo jackioh names` rewrites them)").toEqual([]);

    // An entry written without its comment on the line of its id is not found above.
    const commented = new Set(comments.map(({ id }) => id));
    const uncommented = Object.keys(CARDS).filter((id) => !commented.has(id));
    expect(uncommented, "entries with no name comment on the line of their id").toEqual([]);
    expect([...commented].sort(), "the commented ids are the cards' ids").toEqual(Object.keys(CARDS).sort());

    const known = new Set(Object.keys(CARDS));
    expect(
      Object.keys(CARDS).filter((id) => id in CATALOG),
      "entries in the order crates/cards/catalog.json lists their cards",
    ).toEqual(CATALOG_IDS.filter((id) => known.has(id)));
  });

  it("R655 is JSON5: its comments and trailing commas parse, where JSON would refuse them", () => {
    // A `//` line and a comma before a closing brace, each on lines of their own (#4009: the
    // `/^\s*\/\/ /m` and `/,\s*\n\s*\}/` scans rescan newline runs from every position).
    expect(SOURCE.split("\n").some((line) => /^\s*\/\/ /.test(line)), "the file carries // comments").toBe(true);
    expect(hasTrailingCommaBeforeBrace(SOURCE), "the file carries a trailing comma before a closing brace").toBe(true);
    expect(() => JSON.parse(SOURCE) as unknown, "JSON.parse refuses the file").toThrow();
    expect(() => JSON5.parse<unknown>(SOURCE), "JSON5.parse reads it").not.toThrow();
    expect(JSON5.parse<unknown>('{ a: 1, // a comment\n b: { c: "d", },\n}\n')).toEqual({ a: 1, b: { c: "d" } });
  });

  it("R655 names only effects the effects bank holds", () => {
    const dangling = allAssignments()
      .filter(({ value }) => isRecord(value) && "effect" in value)
      .filter(({ value }) => {
        // R5188000: a list of effects names each one from the bank.
        const names = effectNames((value as Json).effect);
        return names === null || names.some((name) => !Object.hasOwn(EFFECTS, name));
      })
      .map(({ key, value }) => `${key}: effect ${JSON.stringify((value as Json).effect)}`);
    expect(dangling, "hooks whose effect is missing from effects").toEqual([]);
  });

  it("R655 builds every bank effect on a recipe sfx.ts has (SFX_IDS)", () => {
    expect(Object.keys(EFFECTS).length, "the bank holds at least one effect").toBeGreaterThan(0);
    const wrong = Object.entries(EFFECTS)
      .filter(([, effect]) => !isRecord(effect) || typeof effect.sfx !== "string" || !(SFX_IDS as readonly string[]).includes(effect.sfx))
      .map(([name, effect]) => `${name}: sfx ${JSON.stringify(isRecord(effect) ? effect.sfx : effect)}`);
    expect(wrong, "effects whose sfx is not a recipe").toEqual([]);
  });

  it("R655 R644 card-audio.json5 writes no words: no hook has a text or lines, no portrait a line", () => {
    const written = isRecord(WRITTEN) ? WRITTEN : {};
    const wrong: string[] = [];
    for (const [id, entry] of Object.entries(isRecord(written.cards) ? written.cards : {})) {
      for (const [hook, value] of Object.entries(isRecord(entry) ? entry : {})) {
        for (const field of ["text", "lines"]) {
          if (isRecord(value) && field in value) wrong.push(`cards.${id}.${hook}.${field}`);
        }
      }
    }
    for (const [portrait, entry] of Object.entries(isRecord(written.emotes) ? written.emotes : {})) {
      for (const line of ["greetings", "wellPlayed", "oops", "thanks", "threaten"]) {
        if (isRecord(entry) && line in entry) wrong.push(`emotes.${portrait}.${line}`);
      }
    }
    expect(wrong, "words written in card-audio.json5, which card-text.yaml holds").toEqual([]);
  });

  it("R655 uses every bank effect on at least one card", () => {
    const used = usedEffects();
    const dead = Object.keys(EFFECTS).filter((name) => !used.has(name) && !UNUSED_VERB_EFFECTS.includes(name));
    expect(dead, "effects no card's hook names").toEqual([]);
  });

  it("R655 takes an effect off UNUSED_VERB_EFFECTS once a card names it", () => {
    const used = usedEffects();
    expect(
      UNUSED_VERB_EFFECTS.filter((name) => used.has(name)),
      "effects a card names now: take them off UNUSED_VERB_EFFECTS in voice-lines.test.ts",
    ).toEqual([]);
  });

  it("R655 lists each UNUSED_VERB_EFFECTS name once, as a bank effect a verb row uses", () => {
    expect(new Set(UNUSED_VERB_EFFECTS).size, "UNUSED_VERB_EFFECTS names one effect twice").toBe(UNUSED_VERB_EFFECTS.length);
    expect(
      UNUSED_VERB_EFFECTS.filter((name) => !Object.hasOwn(EFFECTS, name)),
      "UNUSED_VERB_EFFECTS names that are no bank effect",
    ).toEqual([]);
    expect(
      UNUSED_VERB_EFFECTS.filter((name) => !VERB_BANK_EFFECTS.has(name)),
      "UNUSED_VERB_EFFECTS names that no verb row uses",
    ).toEqual([]);
  });
});

/** R644: the emotes section — the six portraits' five issue-§3 voice-line emotes each. */
describe("card-audio.json5 emotes (R644)", () => {
  const EMOTE_PORTRAITS = ["vanilla", "gary", "timmy", "dfender", "felinors", "shredder"] as const;
  const EMOTE_LINES = ["greetings", "wellPlayed", "oops", "thanks", "threaten"] as const;
  /** B34's charset plus digits, which "SHREDDER-10" needs and cards may not have. */
  const EMOTE_CHARSET = /^[A-Za-z0-9 ,.'!?-]+$/;
  const EMOTES: Record<string, Json> = isRecord(TABLE.emotes)
    ? (Object.fromEntries(
        Object.entries(TABLE.emotes).filter(([, entry]) => isRecord(entry)),
      ) as Record<string, Json>)
    : {};

  it("R644 names exactly the six portraits", () => {
    expect(Object.keys(EMOTES).sort()).toEqual([...EMOTE_PORTRAITS].sort());
  });

  it("R644 gives every portrait all five lines, non-empty and inside the emote charset", () => {
    const wrong: string[] = [];
    for (const portrait of EMOTE_PORTRAITS) {
      const entry = EMOTES[portrait] ?? {};
      for (const line of EMOTE_LINES) {
        const text = entry[line];
        if (typeof text !== "string" || text.trim() === "") wrong.push(`${portrait}-${line}: missing`);
        else if (!EMOTE_CHARSET.test(text)) wrong.push(`${portrait}-${line}: ${JSON.stringify(text)}`);
      }
      for (const field of Object.keys(entry)) {
        if (field !== "persona" && !(EMOTE_LINES as readonly string[]).includes(field)) {
          wrong.push(`${portrait}: unexpected field "${field}"`);
        }
      }
    }
    expect(wrong).toEqual([]);
  });

  it("R644 names only voices that exist, one per portrait", () => {
    const emoteVoices = EMOTE_PORTRAITS.map((portrait) => EMOTES[portrait]?.persona);
    expect(emoteVoices.every((name) => typeof name === "string" && isRecord(VOICES[name]))).toBe(true);
    expect(new Set(emoteVoices).size, "each portrait's own voice").toBe(EMOTE_PORTRAITS.length);
  });
});
