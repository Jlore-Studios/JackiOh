// The Infinite Assault's device store: one open, versioned attempt plus recent weeks' records. A fight in
// progress is kept by the practice worker (R4582001). The module's rules decide every transition (rule 7).

import { useMemo, useSyncExternalStore } from "react";

import type {
  AssaultAction,
  AssaultConstants,
  AssaultContent,
  AssaultDay,
  AssaultDeckSource,
  AssaultFile,
  AssaultRecord,
  AssaultSetup,
  AssaultState,
} from "@jackioh/run";

import type { DeckCosmetics } from "../cards/cosmetics.ts";
import { t } from "../i18n/i18n.ts";
import type { StatusLine } from "../statusLine.ts";
import { messageOf } from "../net/errors.ts";
import { reportFinishedRun } from "../net/runCounts.ts";
import { readJson, removeStored, setStored } from "../net/storage.ts";
import {
  assaultConstants,
  assaultContent,
  assaultContentAt,
  assaultCreate,
  assaultDay,
  assaultDayDeck,
  assaultFold,
  assaultRecord,
  assaultReduce,
  assaultWeekStart,
  catalogVersion,
} from "../wasm/index.ts";
import { isCount, isRecord, isStringArray } from "../wire/json.ts";
import {
  ASSAULT_ATTEMPT_KEY,
  ASSAULT_ATTEMPT_STEP,
  ASSAULT_DATE_FORMAT,
  ASSAULT_FIRST_ATTEMPT,
  ASSAULT_FIRST_LEVEL,
  ASSAULT_HELD_KEY,
  ASSAULT_RECORDS_KEY,
  ASSAULT_STORAGE_VERSION,
} from "./config.ts";

/**
 * R9486000: what a saved deck wears, kept beside its attempt so every fight of it wears the same: the portrait
 * (null where the deck picked none) and the deck's own playmat, backdrop and card back.
 */
export type AssaultLooks = {
  portrait: string | null;
  cosmetics: DeckCosmetics | null;
};

export type AssaultStart = {
  date: string;
  deck: readonly string[];
  source: AssaultDeckSource;
  startLevel: number;
  /** R9486000: a saved deck's only; absent for the day's deck and a ready-made one. */
  looks?: AssaultLooks;
};

export type Assault = {
  constants: AssaultConstants;
  content: AssaultContent;
  day: AssaultDay;
  state: AssaultState | null;
  record: AssaultRecord;
  records: Readonly<Record<string, AssaultRecord>>;
  /** R9486000: the looks of the saved deck the attempt carries, or null. */
  looks: AssaultLooks | null;
  /** R7047000: the open attempt's last write was refused; it plays on in memory and a reload loses it. */
  unkept: boolean;
  /** The refusal, worded when drawn (R711000), or null. */
  start(start: AssaultStart): StatusLine | null;
  act(action: AssaultAction): StatusLine | null;
  /** R4733000: hold a finished fight's report; silent unless an attempt stands on a fight. */
  hold(action: AssaultAction): void;
  /** R4581000: the refusal, worded when drawn, or null. */
  tryAgain(): StatusLine | null;
  dismiss(): void;
};

type Core = {
  constants: AssaultConstants;
  content: AssaultContent;
  day: AssaultDay;
  state: AssaultState | null;
  file: AssaultFile | null;
  /** R9486000: kept with the attempt, apart from its file, which the module folds. */
  looks: AssaultLooks | null;
  records: Record<string, AssaultRecord>;
  record: AssaultRecord;
  /** R7047000: the open attempt's last write was refused. In memory only, since it needs no storage to be said. */
  unkept: boolean;
};

/** R9498000: the date the mode deals now, the Monday of the week of this UTC day. A kept attempt keeps its
 *  own date, whatever it is (R4581000). */
function assaultThisWeek(now: Date = new Date()): string {
  return assaultWeekStart(now.toISOString().slice(0, ASSAULT_DATE_FORMAT.length));
}

function isPositiveCount(value: unknown): value is number {
  return isCount(value) && value >= ASSAULT_FIRST_LEVEL;
}

function parseSetup(raw: unknown): AssaultSetup | null {
  if (!isRecord(raw)) return null;
  const { date, deck, source, startLevel, attempt } = raw;
  if (typeof date !== "string" || !isStringArray(deck) || !isPositiveCount(startLevel) || !isPositiveCount(attempt)) return null;
  if (source !== "saved" && source !== "preset" && source !== "dayDeck") return null;
  return { date, deck, source, startLevel, attempt };
}

/** R4581001: a record no attempt could make, its best past the module's last level or a checkpoint
 *  that is none of the module's, is malformed: the module refuses a level past its own range, and a
 *  start from a checkpoint that is none. */
function parseRecord(raw: unknown, constants: AssaultConstants): AssaultRecord | null {
  if (!isRecord(raw)) return null;
  const { date, best, checkpoints, attempts, repelledOn } = raw;
  const isCheckpoint = (value: unknown): value is number => isPositiveCount(value) && constants.checkpoints.includes(value);
  if (typeof date !== "string" || !isCount(best) || best > constants.levels || !Array.isArray(checkpoints) || !checkpoints.every(isCheckpoint)) return null;
  if (!isCount(attempts) || (repelledOn !== null && !isPositiveCount(repelledOn))) return null;
  return { date, best, checkpoints, attempts, repelledOn };
}

function parseAction(raw: unknown): AssaultAction | null {
  if (!isRecord(raw)) return null;
  switch (raw.kind) {
    case "fight":
      return { kind: "fight" };
    case "fightOver":
      return typeof raw.won === "boolean" && isCount(raw.turns)
        ? { kind: "fightOver", won: raw.won, turns: raw.turns }
        : null;
    case "abandon":
      return { kind: "abandon" };
    default:
      return null;
  }
}

function parseFile(raw: unknown, constants: AssaultConstants): AssaultFile | null {
  if (!isRecord(raw) || typeof raw.version !== "string" || !Array.isArray(raw.actions)) return null;
  const setup = parseSetup(raw.setup);
  const record = parseRecord(raw.record, constants);
  const actions = raw.actions.map(parseAction);
  if (setup === null || record === null || actions.some((action) => action === null)) return null;
  return { version: raw.version, setup, record, actions: actions as AssaultAction[] };
}

function isPick(value: unknown): value is string | null {
  return value === null || typeof value === "string";
}

/** R9486000: anything but the shape kept reads as no looks, never as no attempt. Ids are not checked: an
 *  unknown one draws the default (R1297000). */
function parseLooks(raw: unknown): AssaultLooks | null {
  if (!isRecord(raw)) return null;
  const { portrait, cosmetics } = raw;
  if (!isPick(portrait)) return null;
  if (cosmetics === null) return { portrait, cosmetics };
  if (!isRecord(cosmetics)) return null;
  const { table, field, cardBack } = cosmetics;
  if (!isPick(table) || !isPick(field) || !isPick(cardBack)) return null;
  return { portrait, cosmetics: { table, field, cardBack } };
}

type KeptAttempt = { file: AssaultFile; looks: AssaultLooks | null };

function parseAttempt(raw: unknown, constants: AssaultConstants): KeptAttempt | null {
  if (!isRecord(raw) || raw.v !== ASSAULT_STORAGE_VERSION) return null;
  const file = parseFile(raw.file, constants);
  return file === null ? null : { file, looks: parseLooks(raw.looks) };
}

function readAttempt(constants: AssaultConstants): KeptAttempt | null {
  const attempt = parseAttempt(readJson(ASSAULT_ATTEMPT_KEY), constants);
  if (attempt === null) removeStored(ASSAULT_ATTEMPT_KEY);
  return attempt;
}

/** R4733000: a finished fight's report, keyed to the attempt and level of its fight. */
type HeldAssault = { attempt: number; level: number; action: AssaultAction };

function parseHeld(raw: unknown): HeldAssault | null {
  if (!isRecord(raw)) return null;
  const { attempt, level, action } = raw;
  if (!isCount(attempt) || !isCount(level)) return null;
  const parsed = parseAction(action);
  if (parsed === null || parsed.kind !== "fightOver") return null;
  return { attempt, level, action: parsed };
}

function readHeld(): HeldAssault | null {
  const held = parseHeld(readJson(ASSAULT_HELD_KEY));
  if (held === null) removeStored(ASSAULT_HELD_KEY);
  return held;
}

function writeHeld(held: HeldAssault): void {
  writeJson(ASSAULT_HELD_KEY, held);
}

function clearHeld(): void {
  removeStored(ASSAULT_HELD_KEY);
}

function parseRecords(raw: unknown, constants: AssaultConstants): Record<string, AssaultRecord> | null {
  if (!isRecord(raw) || raw.v !== ASSAULT_STORAGE_VERSION || !isRecord(raw.days)) return null;
  const days: Record<string, AssaultRecord> = {};
  for (const [date, value] of Object.entries(raw.days)) {
    const record = parseRecord(value, constants);
    if (record === null || record.date !== date) return null;
    days[date] = record;
  }
  return days;
}

function readRecords(constants: AssaultConstants): Record<string, AssaultRecord> {
  const records = parseRecords(readJson(ASSAULT_RECORDS_KEY), constants);
  if (records === null) {
    removeStored(ASSAULT_RECORDS_KEY);
    return {};
  }
  return records;
}

function writeJson(key: string, value: unknown): boolean {
  return setStored(key, JSON.stringify(value));
}

function emptyRecord(date: string): AssaultRecord {
  return { date, best: 0, checkpoints: [], attempts: 0, repelledOn: null };
}

function trimRecords(
  records: Readonly<Record<string, AssaultRecord>>,
  constants: AssaultConstants,
): Record<string, AssaultRecord> {
  const kept = Object.keys(records).sort().slice(-constants.historyWeeks);
  return Object.fromEntries(kept.map((date) => [date, records[date]]).filter((entry) => entry[1] !== undefined));
}

function persistRecords(records: Readonly<Record<string, AssaultRecord>>): void {
  writeJson(ASSAULT_RECORDS_KEY, { v: ASSAULT_STORAGE_VERSION, days: records });
}

/** R7047000: whether the attempt reached storage; the callers say so when it did not. */
function persistAttempt(file: AssaultFile, looks: AssaultLooks | null): boolean {
  return writeJson(ASSAULT_ATTEMPT_KEY, { v: ASSAULT_STORAGE_VERSION, file, ...(looks === null ? {} : { looks }) });
}

function terminal(state: AssaultState): boolean {
  return state.phase === "lost" || state.phase === "repelled" || state.phase === "abandoned";
}

/** R4581000: folded on the content version and date the attempt started on. */
function foldAttempt(file: AssaultFile, currentContent: AssaultContent): {
  content: AssaultContent;
  day: AssaultDay;
  state: AssaultState;
} | null {
  try {
    const content = file.version === catalogVersion() ? currentContent : assaultContentAt(file.version);
    if (content === null) return null;
    const day = assaultDay(file.setup.date, content);
    const folded = assaultFold(file, day);
    return "error" in folded ? null : { content, day, state: folded.state };
  } catch {
    return null;
  }
}

function loadCore(): Core {
  const constants = assaultConstants();
  const currentContent = assaultContent();
  const storedRecords = readRecords(constants);
  let records = trimRecords(storedRecords, constants);
  if (Object.keys(records).length !== Object.keys(storedRecords).length) persistRecords(records);
  const attempt = readAttempt(constants);
  if (attempt !== null) {
    const { file, looks } = attempt;
    const folded = foldAttempt(file, currentContent);
    if (folded !== null) {
      const before = records[file.setup.date] ?? file.record;
      const record = assaultRecord(before, folded.state);
      records = trimRecords({ ...records, [record.date]: record }, constants);
      persistRecords(records);
      let state = folded.state;
      let kept = file;
      let foldedRecord = record;
      let unkept = false;
      // R4733000: a held report is the fight's result left before Continue: apply it once, in the
      // tick that clears the hold. A refused or mismatched hold is dropped and the fight dealt fresh.
      const held = readHeld();
      if (held !== null) {
        if (state.phase === "fight" && state.setup.attempt === held.attempt && state.level === held.level) {
          const base: Core = {
            constants,
            content: folded.content,
            day: folded.day,
            state,
            file: kept,
            looks,
            records,
            record: foldedRecord,
            unkept: false,
          };
          const applied = commitAction(base, held.action);
          if (!("say" in applied)) {
            state = applied.state as AssaultState;
            kept = applied.file as AssaultFile;
            records = applied.records;
            foldedRecord = applied.record;
            unkept = applied.unkept;
          }
        }
        clearHeld();
      }
      if (terminal(state)) removeStored(ASSAULT_ATTEMPT_KEY);
      return {
        constants,
        content: folded.content,
        day: folded.day,
        state,
        file: kept,
        looks,
        records,
        record: foldedRecord,
        // R7047000: a held report applied here was written like any action, so a refusal of it counts.
        unkept: unkept && !terminal(state),
      };
    }
    removeStored(ASSAULT_ATTEMPT_KEY);
    // R4733000: no attempt stands on the held fight.
    clearHeld();
  }
  const date = assaultThisWeek();
  const day = assaultDay(date, currentContent);
  return {
    constants,
    content: currentContent,
    day,
    state: null,
    file: null,
    looks: null,
    records,
    record: records[date] ?? emptyRecord(date),
    unkept: false,
  };
}

let core: Core | null = null;
const listeners = new Set<() => void>();
let pageListening = false;
/** The cache may be older than the device once a page was open and left. */
let pageWasOpen = false;

function current(): Core {
  core ??= loadCore();
  return core;
}

function commit(next: Core): void {
  core = next;
  for (const listener of [...listeners]) listener();
}

function reloadCore(): void {
  // Another tab changed what is kept; a finished attempt this tab shows stays.
  const kept = core;
  // R7047000: a read cannot see a refused write (refused storage reads as nothing kept), so this tab's own
  // last outcome stands.
  const next = loadCore();
  const unkept = next.unkept || (kept?.unkept ?? false);
  commit(
    next.state === null && kept !== null && kept.state !== null && terminal(kept.state)
      ? { ...next, content: kept.content, day: kept.day, state: kept.state, file: kept.file, looks: kept.looks, record: next.records[kept.record.date] ?? kept.record, unkept }
      : { ...next, unkept },
  );
}

function onStorage(event: StorageEvent): void {
  // R4733000: another tab's hold or clear reloads this tab, so a report applies once.
  if (event.key !== null && event.key !== ASSAULT_ATTEMPT_KEY && event.key !== ASSAULT_RECORDS_KEY && event.key !== ASSAULT_HELD_KEY) return;
  reloadCore();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  if (!pageListening && typeof window !== "undefined") {
    window.addEventListener("storage", onStorage);
    pageListening = true;
    // Reopened: another tab may have written while nothing listened. A shown finished attempt is kept.
    if (pageWasOpen) reloadCore();
  }
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) pageWasOpen = true;
    if (listeners.size === 0 && pageListening) {
      window.removeEventListener("storage", onStorage);
      pageListening = false;
    }
  };
}

function startAttempt(start: AssaultStart): StatusLine | null {
  const from = current();
  // R711000: refusals are worded when drawn (`say`), so a language switch never leaves one stale.
  if (from.state !== null && !terminal(from.state)) return { say: () => t("Finish or abandon the attempt in progress first.") };
  // R4581000: attempts are dealt on this week's Monday, so a Start left open past the week's turn is
  // refused (#5005).
  if (start.date !== assaultThisWeek()) {
    reloadCore();
    return { say: () => t("A new week's Assault has begun. Look it over and start again.") };
  }
  try {
    // R4581000: the next attempt is dealt on the current content, whatever the finished one used.
    const content = from.state === null ? from.content : assaultContent();
    const day = content === from.content && from.day.date === start.date ? from.day : assaultDay(start.date, content);
    const record = from.records[start.date] ?? emptyRecord(start.date);
    const setup: AssaultSetup = {
      date: start.date,
      deck: [...start.deck],
      source: start.source,
      startLevel: start.startLevel,
      attempt: Math.max(ASSAULT_FIRST_ATTEMPT, record.attempts + ASSAULT_ATTEMPT_STEP),
    };
    const created = assaultCreate(setup, record, day);
    if ("error" in created) return { say: () => t(created.error) };
    const file: AssaultFile = { version: catalogVersion(), setup, record, actions: [] };
    const nextRecord = assaultRecord(record, created.state);
    const records = trimRecords({ ...from.records, [start.date]: nextRecord }, from.constants);
    // R9486000: fixed here, as the cards are; a later edit of the deck changes neither.
    const looks = start.looks ?? null;
    const attemptKept = persistAttempt(file, looks);
    // R4733000: a new attempt stands on no fight the hold names.
    clearHeld();
    persistRecords(records);
    commit({ ...from, content, day, state: created.state, file, looks, records, record: nextRecord, unkept: !attemptKept });
    return null;
  } catch (cause) {
    const refusal = messageOf(cause);
    return { say: () => t(refusal) };
  }
}

/** R4581000: this week's next attempt, from its highest checkpoint (IA7), with the finished deck or the week's. */
function tryAgain(): StatusLine | null {
  const from = current();
  if (from.state === null) return { say: () => t("No attempt is in progress.") };
  const { deck, source } = from.state.setup;
  const date = assaultThisWeek();
  try {
    return startAttempt({
      date,
      deck: source === "dayDeck" ? assaultDayDeck(date) : deck,
      source,
      startLevel: Math.max(ASSAULT_FIRST_LEVEL, ...(from.records[date]?.checkpoints ?? [])),
      ...(from.looks === null ? {} : { looks: from.looks }),
    });
  } catch (cause) {
    const refusal = messageOf(cause);
    return { say: () => t(refusal) };
  }
}

/**
 * R4733000: the attempt after `action`, or its refusal; the caller commits it. A taken action clears
 * its fight's hold in the same tick, so Continue-then-leave and two tabs apply nothing twice.
 */
function commitAction(from: Core, action: AssaultAction): Core | StatusLine {
  if (from.state === null || from.file === null) return { say: () => t("No attempt is in progress.") };
  if (terminal(from.state)) return { say: () => t("The attempt is over.") };
  try {
    const reduced = assaultReduce(from.state, from.day, action);
    if ("error" in reduced) return { say: () => t(reduced.error) };
    const file: AssaultFile = { ...from.file, actions: [...from.file.actions, action] };
    const record = assaultRecord(from.record, reduced.state);
    const records = trimRecords({ ...from.records, [record.date]: record }, from.constants);
    persistRecords(records);
    // R7047000: only the attempt's own write says it is unkept; a refused records write loses nothing a reload resumes.
    let unkept = false;
    if (terminal(reduced.state)) {
      removeStored(ASSAULT_ATTEMPT_KEY);
      // R6027000: the server counts the finished attempt, if awake.
      reportFinishedRun({ mode: "assault", floor: reduced.state.level, won: reduced.state.phase === "repelled" });
    } else unkept = !persistAttempt(file, from.looks);
    clearHeld();
    return { ...from, state: reduced.state, file, records, record, unkept };
  } catch (cause) {
    const refusal = messageOf(cause);
    return { say: () => t(refusal) };
  }
}

function actOn(action: AssaultAction): StatusLine | null {
  const next = commitAction(current(), action);
  if ("say" in next) return next;
  commit(next);
  return null;
}

/** R4733000: only the fight's own `fightOver` is held, and only while the attempt stands on a fight. */
function holdAttemptReport(action: AssaultAction): void {
  const from = current();
  if (from.state === null || from.state.phase !== "fight") return;
  if (action.kind !== "fightOver") return;
  writeHeld({ attempt: from.state.setup.attempt, level: from.state.level, action });
}

function dismissResult(): void {
  const from = current();
  if (from.state !== null && !terminal(from.state)) return;
  // R4733000: leaving a finished attempt's result keeps no hold for its fight.
  clearHeld();
  const content = assaultContent();
  const date = assaultThisWeek();
  const day = assaultDay(date, content);
  commit({
    ...from,
    content,
    day,
    state: null,
    file: null,
    looks: null,
    record: from.records[date] ?? emptyRecord(date),
    unkept: false,
  });
}

function snapshot(): Core {
  return current();
}

export function useAssault(): Assault {
  const value = useSyncExternalStore(subscribe, snapshot, snapshot);
  return useMemo(
    () => ({
      constants: value.constants,
      content: value.content,
      day: value.day,
      state: value.state,
      record: value.record,
      records: value.records,
      looks: value.looks,
      unkept: value.unkept && value.state !== null && !terminal(value.state),
      start: startAttempt,
      act: actOn,
      hold: holdAttemptReport,
      tryAgain,
      dismiss: dismissResult,
    }),
    [value],
  );
}

/** Tests: forget every in-memory read; storage is left as the test set it. */
export function __resetAssaultForTests(): void {
  core = null;
  listeners.clear();
  if (pageListening && typeof window !== "undefined") window.removeEventListener("storage", onStorage);
  pageListening = false;
  pageWasOpen = false;
}
