// The Dungeon run's store (DR14 part D, #2705): the player's progress, the run in progress and the
// finished runs, kept on this device (DR1: the Sandbox is offline and its stats stay on the device),
// as `tutorial/progress.ts` keeps its own: one snapshot, `useSyncExternalStore`, unavailable or
// malformed storage meaning nothing stored.
//
// The run's rules are `crates/run`'s, which this module reaches only through `wasm/index.ts`
// (CLAUDE.md rule 7): `runCreate` deals a run, `runReduce` applies an action or refuses it, `runFold`
// replays a kept run, `runScore` and `runEmbers` price a finished one. This store holds their results.
//
// A run's time is the time it was played, not the calendar's (R3502000): the session on screen is banked into
// the kept total on each save and whenever the page hides or leaves, so a run picked up the next day is not timed
// by the hours away.
//
// A run is kept as its `RunFile`: its setup, the unlocks it started from and every action taken (B19).
// A reload folds it back. A run that reaches `won` or
// `dead` settles once (B20): a `RunRecord` joins the history, what it extracted joins the unlocks and its
// Embers join the balance, and the kept run is cleared. The finished state stays in memory, for the
// run-over screen (part F), until `abandon()` leaves it; a reload finds the start screen.

import { useMemo, useSyncExternalStore } from "react";

import type { RunAction, RunContent, RunFile, RunSetup, RunState, RunStats, RunUnlocks } from "@jackioh/run";

import type { StatusLine } from "../statusLine.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import { messageOf } from "../net/errors.ts";
import { reportFinishedRun } from "../net/runCounts.ts";
import { getStored, removeStored, setStored } from "../net/storage.ts";
import { clearStoredRunFight } from "../practice/saveStore.ts";
import {
  catalogVersion,
  runCheckSetup,
  runContent,
  runContentAt,
  runCreate,
  runDailySeed,
  runEmbers,
  runFold,
  runLevelCost,
  runReduce,
  runScore,
} from "../wasm/index.ts";
import { isCount, isRecord, isStringArray } from "../wire/json.ts";
import {
  DUNGEON_ELAPSED_MIN_MS,
  DUNGEON_ELAPSED_START_MS,
  DUNGEON_FIRST_LEVEL,
  DUNGEON_FIRST_RUN,
  DUNGEON_HELD_KEY,
  DUNGEON_HISTORY_KEY,
  DUNGEON_LEVEL_STEP,
  DUNGEON_PROGRESS_KEY,
  DUNGEON_ROW_OFFSET,
  DUNGEON_RUN_KEY,
  DUNGEON_RUN_STEP,
  DUNGEON_STORAGE_VERSION,
} from "./config.ts";
import { EMPTY_RUN_STATS } from "./emptyStats.ts";
import { todayDate } from "./seed.ts";

export type DungeonMode = "sandbox" | "campaign";

export type DungeonProgress = { unlocks: RunUnlocks; embers: number };

/** DR9: what the stats and the leaderboards read of a finished run. */
export type RunRecord = {
  seed: string;
  daily: boolean;
  mode: DungeonMode;
  curses: string[];
  cursePoints: number;
  rowReached: number;
  won: boolean;
  score: number;
  embers: number;
  timeMs: number;
  endedAt: string;
  stats: RunStats;
};

export type Dungeon = {
  content: RunContent;
  progress: DungeonProgress;
  run: RunState | null;
  /**
   * #3587: the columns stepped onto, one per `go` kept in the run's log, in order. The map reads it
   * to mark the path walked; it is the player's own steps, so the client still judges no rule
   * (CLAUDE.md rule 7). A folded log's `go` count may trail the rows; the map then simply marks
   * what lines up and never guesses.
   */
  trail: readonly number[];
  /** R3502000: the run's time played in ms as of `resumedAt`, for the timer; null with no run. */
  elapsedMs: number | null;
  /** R3502000: `Date.now()` when the session now running began, or null while the run is paused; null with no run. */
  resumedAt: number | null;
  /** The finished run's time in ms, as its record holds it (B20); null while the run is on its way. */
  timeMs: number | null;
  /** R3496000: why the kept run ended without being played, shown once on the start screen. */
  notice: DungeonNotice | null;
  /** The refusal, worded when it is drawn (R711000), or null. */
  start(setup: RunSetup): StatusLine | null;
  /** The refusal, worded when it is drawn (R711000), or null. */
  act(action: RunAction): StatusLine | null;
  /**
   * R4733000: hold a finished fight's report beside the kept run, for the fight screen's arrival
   * effect. Silent unless a run stands on a fight: only the fight's own `fightOver` is ever held.
   */
  holdReport(action: RunAction): void;
  abandon(): void;
  /** The refusal, worded when it is drawn (R711000), or null. */
  buyLevel(): StatusLine | null;
};

/**
 * The start screen's notice. R3496000 `patchEndedRun`: the kept run ended as lost because a patch moved
 * on. R7047000 `runUnkept`: the live run plays on in memory, but the device refused to keep it, so a
 * reload will lose it.
 */
export type DungeonNotice = "patchEndedRun" | "runUnkept";

// What the device keeps

/** The day the daily run was last started on, and how many of that day's daily runs were started. */
type DailyCount = { date: string; started: number };

/**
 * The run on its way, as the device keeps it. R3496000: `catalog` is the catalog version the run
 * started on, null when written before versions were kept; the extractions are what its last fold
 * showed, banked when it cannot be folded at all. R3502000: `elapsedMs` is the time played as of
 * the last save; `startedAt` stays as when the run began and no longer times it.
 */
type KeptRun = {
  file: RunFile;
  startedAt: number;
  daily: boolean;
  catalog: string | null;
  extractedCards: string[];
  extractedArtifacts: string[];
  elapsedMs: number;
};

/** The run the page plays: the kept one folded, with the content it folded on. */
type Live = KeptRun & {
  run: RunState;
  content: RunContent;
  /** The settled run's time, as its record holds it; null while the run is on its way. */
  timeMs: number | null;
  /** R3502000: `Date.now()` when the session now running began; null while paused. Never kept. */
  resumedAt: number | null;
};

type Core = {
  progress: DungeonProgress;
  daily: DailyCount | null;
  history: RunRecord[];
  live: Live | null;
  notice: DungeonNotice | null;
  /** R7047000: the last write of the live run was refused. In memory only: it needs no storage to be said. */
  unkept: boolean;
};

/** Nothing yet: the first level, no extracted card or relic, no Embers, and no account's collection to hold to. */
function emptyProgress(): DungeonProgress {
  return { unlocks: { level: DUNGEON_FIRST_LEVEL, cards: [], artifacts: [], owned: null }, embers: 0 };
}

/** A run is finished when it is won or dead, the two phases nothing leaves. */
export function runFinished(run: RunState): boolean {
  return run.phase.phase === "won" || run.phase.phase === "dead";
}

/**
 * R3502000: a run's time played at `now`: the time banked as of `resumedAt` plus the session since, a paused run
 * (`resumedAt` null) holding what it banked. A clock set back inside a session adds nothing, never less.
 */
export function playedMs(elapsedMs: number, resumedAt: number | null, now: number): number {
  return elapsedMs + (resumedAt === null ? 0 : Math.max(DUNGEON_ELAPSED_MIN_MS, now - resumedAt));
}

// Reading what the device holds: untrusted data must parse to the current shape or become nothing.

function parseUnlocks(raw: unknown): RunUnlocks | null {
  if (!isRecord(raw)) return null;
  const { level, cards, artifacts, owned } = raw;
  if (!isCount(level) || level < DUNGEON_FIRST_LEVEL || !isStringArray(cards) || !isStringArray(artifacts)) return null;
  if (owned !== null && !isStringArray(owned)) return null;
  return { level, cards, artifacts, owned };
}

function parseSetup(raw: unknown): RunSetup | null {
  if (!isRecord(raw)) return null;
  const { seed, starter, artifacts, curses } = raw;
  if (typeof seed !== "string" || !isStringArray(starter) || !isStringArray(artifacts) || !isStringArray(curses)) return null;
  return { seed, starter, artifacts, curses };
}

/** The shape of a file, not its rules: a log `runFold` refuses is dealt with when it is folded. */
function parseFile(raw: unknown): RunFile | null {
  if (!isRecord(raw) || !Array.isArray(raw.log)) return null;
  const setup = parseSetup(raw.setup);
  const unlocks = parseUnlocks(raw.unlocks);
  if (setup === null || unlocks === null) return null;
  if (!raw.log.every((action) => isRecord(action) && typeof action.type === "string")) return null;
  return { setup, unlocks, log: raw.log as RunAction[] };
}

function parseKept(raw: unknown): KeptRun | null {
  if (!isRecord(raw) || raw.v !== DUNGEON_STORAGE_VERSION) return null;
  const file = parseFile(raw.file);
  const { startedAt, daily, elapsedMs } = raw;
  if (file === null || !isCount(startedAt) || typeof daily !== "boolean") return null;
  // R3496000: a run kept before versions were kept has no version: it folds as today's.
  const catalog = raw.catalog === undefined || raw.catalog === null ? null : raw.catalog;
  if (catalog !== null && typeof catalog !== "string") return null;
  const extractedCards = raw.extractedCards === undefined ? [] : raw.extractedCards;
  const extractedArtifacts = raw.extractedArtifacts === undefined ? [] : raw.extractedArtifacts;
  if (!isStringArray(extractedCards) || !isStringArray(extractedArtifacts)) return null;
  // R3502000: a run kept before its time played was kept has no `elapsedMs` and starts counting when it loads;
  // one that holds a value nothing wrote is dropped like any other.
  if (elapsedMs !== undefined && !isCount(elapsedMs)) return null;
  return { file, startedAt, daily, catalog, extractedCards, extractedArtifacts, elapsedMs: elapsedMs ?? DUNGEON_ELAPSED_START_MS };
}

function parseDaily(raw: unknown): DailyCount | null {
  if (!isRecord(raw) || typeof raw.date !== "string" || !isCount(raw.started)) return null;
  return { date: raw.date, started: raw.started };
}

function parseProgress(raw: unknown): { progress: DungeonProgress; daily: DailyCount | null } {
  if (!isRecord(raw) || raw.v !== DUNGEON_STORAGE_VERSION) return { progress: emptyProgress(), daily: null };
  const unlocks = parseUnlocks(raw.unlocks);
  if (unlocks === null || !isCount(raw.embers)) return { progress: emptyProgress(), daily: null };
  return { progress: { unlocks, embers: raw.embers }, daily: parseDaily(raw.daily) };
}

function parseStats(raw: unknown): RunStats | null {
  if (!isRecord(raw)) return null;
  return Object.values(raw).every((value) => typeof value === "number" && Number.isFinite(value)) ? (raw as RunStats) : null;
}

function parseRecord(raw: unknown): RunRecord | null {
  if (!isRecord(raw)) return null;
  const { seed, daily, mode, curses, cursePoints, rowReached, won, score, embers, timeMs, endedAt, stats } = raw;
  const parsedStats = parseStats(stats);
  if (typeof seed !== "string" || typeof daily !== "boolean" || (mode !== "sandbox" && mode !== "campaign")) return null;
  if (!isStringArray(curses) || !isCount(rowReached) || typeof won !== "boolean" || !isCount(embers) || !isCount(timeMs)) return null;
  if (typeof cursePoints !== "number" || !Number.isFinite(cursePoints) || typeof score !== "number" || !Number.isFinite(score)) return null;
  if (typeof endedAt !== "string" || parsedStats === null) return null;
  return { seed, daily, mode, curses, cursePoints, rowReached, won, score, embers, timeMs, endedAt, stats: parsedStats };
}

function parseHistory(raw: unknown): RunRecord[] {
  if (!isRecord(raw) || raw.v !== DUNGEON_STORAGE_VERSION || !Array.isArray(raw.runs)) return [];
  return raw.runs.flatMap((run) => {
    const record = parseRecord(run);
    return record === null ? [] : [record];
  });
}

/**
 * R4733000: a finished fight's report, held beside the kept run keyed to its fight: the fight's
 * own `fightOver` with the run's row and column. The row is null only where the run's is.
 */
type HeldReport = { row: number | null; col: number; action: RunAction };

function parseHeldReport(raw: unknown): HeldReport | null {
  if (!isRecord(raw)) return null;
  const { row, col, action } = raw;
  if (row !== null && !isCount(row)) return null;
  if (!isCount(col)) return null;
  if (!isRecord(action) || action.type !== "fightOver") return null;
  return { row, col, action: action as RunAction };
}

function readHeldReport(): HeldReport | null {
  const raw = readJson(DUNGEON_HELD_KEY);
  if (raw === null) return null;
  const held = parseHeldReport(raw);
  if (held === null) removeStored(DUNGEON_HELD_KEY);
  return held;
}

function writeHeldReport(held: HeldReport): void {
  writeJson(DUNGEON_HELD_KEY, held);
}

function clearHeldReport(): void {
  removeStored(DUNGEON_HELD_KEY);
}

function readJson(key: string): unknown {
  const raw = getStored(key);
  if (raw === null) return null;
  try {
    return JSON.parse(raw) as unknown;
  } catch {
    return null;
  }
}

function writeJson(key: string, value: unknown): boolean {
  try {
    return setStored(key, JSON.stringify(value));
  } catch {
    // Keeping the run is a convenience: a value that cannot be written as JSON must not stop the run being played
    // (`setStored` already shrugs off a full or blocked storage).
    return false;
  }
}

// The content a run is dealt from: the compiled-in catalog's, built once

let compiled: RunContent | null = null;

/** The compiled-in content, built once; the stats page names a past run's curses from it. */
export function contentOf(): RunContent {
  compiled ??= runContent();
  return compiled;
}

/**
 * R3496000: the content a kept run folds on: today's when it started on no kept version, else its
 * version's, or null when this build no longer carries it. A binding that throws lets the throw
 * out: `foldKept` drops it silently, since a transient failure must never mint a history record.
 */
function contentForVersion(version: string | null): RunContent | null {
  if (version === null || version === catalogVersion()) return contentOf();
  return runContentAt(version);
}

/**
 * R3496000: B19 the kept run folded back on the content of the catalog version it started on.
 * `"gone"` when no content folds it: its version is no longer carried, or its log is refused. Null
 * when it cannot be read at all: a transient failure must never mint a history record.
 */
function foldKept(kept: KeptRun): Live | "gone" | null {
  try {
    const content = contentForVersion(kept.catalog);
    if (content === null) return "gone";
    const folded = runFold(kept.file, content);
    return "error" in folded ? "gone" : { ...kept, run: folded.state, content, timeMs: null, resumedAt: sessionStart() };
  } catch {
    return null;
  }
}

/**
 * R3496000: what a run that cannot be folded at all settles: lost with no row, no score and no
 * Embers, banking what it had extracted of what the current content still knows.
 */
function settleUnfoldable(base: Core, kept: KeptRun, now: number): Core {
  const content = contentOf();
  const pool = new Set(content.pool.map((card) => card.id));
  const known = new Set(content.passives.map((passive) => passive.id));
  const { unlocks } = base.progress;
  const record: RunRecord = {
    seed: kept.file.setup.seed,
    daily: kept.daily,
    mode: "sandbox",
    curses: kept.file.setup.curses,
    cursePoints: cursePointsOf(kept.file.setup.curses, content),
    rowReached: 0,
    won: false,
    score: 0,
    embers: 0,
    // R3502000: the time played the run was kept with, not the calendar's gap since `startedAt`.
    timeMs: playedMs(kept.elapsedMs, null, now),
    endedAt: new Date(now).toISOString(),
    stats: EMPTY_RUN_STATS,
  };
  return {
    ...base,
    progress: {
      unlocks: {
        ...unlocks,
        cards: union(
          unlocks.cards,
          kept.extractedCards.filter((id) => pool.has(id)),
        ),
        artifacts: union(
          unlocks.artifacts,
          kept.extractedArtifacts.filter((id) => known.has(id)),
        ),
      },
      embers: base.progress.embers,
    },
    history: [...base.history, record],
    live: null,
  };
}

function loadCore(): Core {
  const { progress, daily } = parseProgress(readJson(DUNGEON_PROGRESS_KEY));
  const history = parseHistory(readJson(DUNGEON_HISTORY_KEY));
  const stored = readJson(DUNGEON_RUN_KEY);
  let live: Live | null = null;
  if (stored !== null) {
    const kept = parseKept(stored);
    if (kept === null) {
      // A run that cannot be read is dropped alone: the progress and the history stay.
      removeStored(DUNGEON_RUN_KEY);
      // R4733000: no run stands on the held report's fight, so the hold goes with it.
      clearHeldReport();
    } else {
      const folded = foldKept(kept);
      if (folded === null) {
        // A run no binding can read is dropped alone, as before: never settled.
        removeStored(DUNGEON_RUN_KEY);
      } else if (folded === "gone") {
        // R3496000: a run no content folds ends lost but keeps what it had extracted.
        const settled = settleUnfoldable({ progress, daily, history, live: null, notice: null, unkept: false }, kept, Date.now());
        persistProgress(settled);
        persistHistory(settled);
        removeStored(DUNGEON_RUN_KEY);
        // R4733000: the run is gone, so nothing stands on the held report's fight.
        clearHeldReport();
        // The key is gone, so the notice shows once. The sentence is worded when the
        // start screen draws it (R711000), so a stored sentence cannot go stale on a switch.
        return { ...settled, notice: "patchEndedRun" };
      } else {
        live = folded;
        // R4733000: a held report for this fight is the fight's result, left before Continue sent
        // it: apply it once, as Continue would, in the same tick that clears the hold. A refused
        // or mismatched hold is dropped, and the fight is dealt fresh from its seed as today.
        const held = readHeldReport();
        if (held !== null) {
          if (live.run.phase.phase === "fight" && live.run.row === held.row && live.run.col === held.col) {
            const applied = step({ progress, daily, history, live: null, notice: null, unkept: false }, live, held.action);
            clearHeldReport();
            if (!("say" in applied)) return { ...applied, notice: null };
          } else {
            clearHeldReport();
          }
        }
      }
    }
  }
  return { progress, daily, history, live, notice: null, unkept: false };
}

function keptOf(live: Live): KeptRun {
  return {
    file: live.file,
    startedAt: live.startedAt,
    daily: live.daily,
    catalog: live.catalog,
    extractedCards: [...live.run.extractedCards],
    extractedArtifacts: [...live.run.extractedArtifacts],
  elapsedMs: live.elapsedMs,
  };
}

function persistProgress(core: Core): void {
  writeJson(DUNGEON_PROGRESS_KEY, {
    v: DUNGEON_STORAGE_VERSION,
    unlocks: core.progress.unlocks,
    embers: core.progress.embers,
    daily: core.daily,
  });
}

/** Whether the last history write reached storage: while it did not, the cached copy is the newer one. */
let lastHistoryPersistOk = true;

function persistHistory(core: Core): void {
  lastHistoryPersistOk = writeJson(DUNGEON_HISTORY_KEY, { v: DUNGEON_STORAGE_VERSION, runs: core.history });
}

/** R7047000: whether the run reached storage; the callers say so when it did not. */
function persistRun(live: Live): boolean {
  return writeJson(DUNGEON_RUN_KEY, { v: DUNGEON_STORAGE_VERSION, ...keptOf(live) });
}

// The store

let core: Core | null = null;
const listeners = new Set<() => void>();
let pageListening = false;
/** A Dungeon page was open and left: the cache may be older than what the device holds. */
let pageWasOpen = false;

function current(): Core {
  core ??= loadCore();
  return core;
}

function commit(next: Core): void {
  core = next;
  for (const listener of [...listeners]) listener();
}

// The run's time played (R3502000): the clock runs while a Dungeon page is open and the browser page is shown.

/** Whether a run's clock runs now: a Dungeon page is open and the browser page is not hidden. */
function onScreen(): boolean {
  return listeners.size > 0 && (typeof document === "undefined" || document.visibilityState !== "hidden");
}

/** The `resumedAt` of a run that was just loaded or begun: now when it is on screen, null while it waits. */
function sessionStart(): number | null {
  return onScreen() ? Date.now() : null;
}

/** `live` with its running session banked into `elapsedMs`, the next session beginning at `now`; a paused run is unchanged. */
function banked(live: Live, now: number): Live {
  return {
    ...live,
    elapsedMs: playedMs(live.elapsedMs, live.resumedAt, now),
    resumedAt: live.resumedAt === null ? null : now,
  };
}

/** Pause the run's clock, keeping what it banked (the page hid, closed or left), or set it running again. */
function setSession(running: boolean): void {
  const live = core?.live ?? null;
  // A settled run was removed from the device and is never kept again (B20).
  if (core === null || live === null || runFinished(live.run)) return;
  if (running === (live.resumedAt !== null)) return;
  const now = Date.now();
  let next: Live;
  let unkept = core.unkept;
  if (running) {
    next = { ...live, resumedAt: now };
  } else {
    next = { ...banked(live, now), resumedAt: null };
    unkept = !persistRun(next);
  }
  commit({ ...core, live: next, unkept });
}

function reloadCore(): void {
  // Another tab changed what is kept: read it all again, but for a finished run this tab still shows.
  const kept = core?.live ?? null;
  const next = loadCore();
  // R7047000: a read cannot see a refused write (refused storage reads as nothing kept), so this tab's own
  // last outcome stands.
  const unkept = next.unkept || (core?.unkept ?? false);
  commit(next.live === null && kept !== null && runFinished(kept.run) ? { ...next, live: kept, unkept } : { ...next, unkept });
}

function onStorage(event: StorageEvent): void {
  // R4733000: another tab holding or clearing a report reloads this tab too, so a report is
  // applied once no matter which tab left the fight.
  const keys = [DUNGEON_PROGRESS_KEY, DUNGEON_RUN_KEY, DUNGEON_HISTORY_KEY, DUNGEON_HELD_KEY];
  if (typeof event.key === "string" && !keys.includes(event.key)) return;
  reloadCore();
}

/** R3502000: the browser page hid or showed again: the run's clock stops or runs on. */
function onVisibility(): void {
  setSession(onScreen());
}

/** R3502000: the page is closing or going to the back-forward cache: bank the session now, as nothing may follow. */
function onPageHide(): void {
  setSession(false);
}

function listenToPage(): void {
  window.addEventListener("storage", onStorage);
  document.addEventListener("visibilitychange", onVisibility);
  window.addEventListener("pagehide", onPageHide);
  // A page restored from the back-forward cache shows again with no `visibilitychange`.
  window.addEventListener("pageshow", onVisibility);
}

function stopListeningToPage(): void {
  window.removeEventListener("storage", onStorage);
  document.removeEventListener("visibilitychange", onVisibility);
  window.removeEventListener("pagehide", onPageHide);
  window.removeEventListener("pageshow", onVisibility);
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  if (!pageListening && typeof window !== "undefined") {
    listenToPage();
    pageListening = true;
    // The page opens again after leaving: start from what the device holds now, as another
    // tab may have written while nothing listened. A first load already read it, and a
    // second read would settle an unfoldable run twice and drop its notice. A finished run
    // this tab still shows is kept.
    if (pageWasOpen) reloadCore();
  }
  // The first render loads a run with no one listening, so its clock starts here.
  setSession(onScreen());
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) pageWasOpen = true;
    if (listeners.size === 0 && pageListening) {
      stopListeningToPage();
      pageListening = false;
    }
    // Leaving the Dungeon page stops the clock: the run waits until a page shows it again.
    setSession(onScreen());
  };
}

/** Tests: forget everything read, so the next read finds the storage as the test left it. */
export function __resetDungeonForTests(): void {
  core = null;
  compiled = null;
  listeners.clear();
  if (pageListening) stopListeningToPage();
  pageListening = false;
  pageWasOpen = false;
  lastHistoryPersistOk = true;
}

/** B20: every finished run on this device, oldest first. */
export function readRunHistory(): RunRecord[] {
  // With no Dungeon page listening, another tab may have written while nothing heard it:
  // read what the device holds. Unreadable storage reads as no value, and a device that
  // reads but never writes holds an older history, so both keep the cached copy.
  if (core !== null && listeners.size === 0 && lastHistoryPersistOk) {
    try {
      const raw = getStored(DUNGEON_HISTORY_KEY);
      if (raw !== null) return parseHistory(JSON.parse(raw) as unknown);
    } catch {
      // Malformed storage is nothing stored: fall through to the cached copy.
    }
  }
  return [...(core?.history ?? parseHistory(readJson(DUNGEON_HISTORY_KEY)))];
}

/** B15: the number the day's next daily run takes: the day's first is 1, each started one moves it on. */
export function dailyRunNumber(date: string): number {
  const { daily } = current();
  return daily !== null && daily.date === date ? DUNGEON_FIRST_RUN + daily.started : DUNGEON_FIRST_RUN;
}

function union(held: readonly string[], more: readonly string[]): string[] {
  return [...new Set([...held, ...more])];
}

/** B20: the curses' points, summed from the content's own: a finished run's record's and the start screen's. */
export function cursePointsOf(curses: readonly string[], content: RunContent): number {
  return curses.reduce((sum, id) => sum + (content.curses.find((curse) => curse.id === id)?.points ?? 0), 0);
}

/** B20: what a finished run adds: its record, its extractions and its Embers, once. */
function settle(from: Core, live: Live, now: number): Core {
  const { run, content } = live;
  const score = runScore(run, content);
  const embers = runEmbers(score);
  const record: RunRecord = {
    seed: run.seed,
    daily: live.daily,
    mode: "sandbox",
    curses: run.curses,
    cursePoints: cursePointsOf(run.curses, content),
    rowReached: run.row === null ? 0 : run.row + DUNGEON_ROW_OFFSET,
    won: run.phase.phase === "won",
    score,
    embers,
    timeMs: playedMs(live.elapsedMs, live.resumedAt, now),
    endedAt: new Date(now).toISOString(),
    stats: run.stats,
  };
  const { unlocks } = from.progress;
  return {
    ...from,
    progress: {
      unlocks: {
        ...unlocks,
        cards: union(unlocks.cards, run.extractedCards),
        artifacts: union(unlocks.artifacts, run.extractedArtifacts),
      },
      embers: from.progress.embers + embers,
    },
    history: [...from.history, record],
    live: { ...live, timeMs: record.timeMs },
  };
}

function startRun(setup: RunSetup): StatusLine | null {
  const from = current();
  // R711000: every refusal is worded when its screen draws it (`say`), never here: the stored
  // sentence would go stale on a language switch. Engine and binding English is wrapped as
  // `() => t(refusal)` (`RunScreen`'s old `t(refusal)` at draw only worked one way).
  if (from.live !== null && !runFinished(from.live.run)) return { say: () => t("Finish or abandon the run in progress first.") };
  try {
    const content = contentOf();
    const { unlocks } = from.progress;
    const refusal = runCheckSetup(setup, unlocks, content);
    if (refusal !== null) return { say: () => t(refusal) };
    const created = runCreate(setup, unlocks, content);
    if ("error" in created) return { say: () => t(created.error) };
    const date = todayDate();
    // B15: only the day's own seed moves the day's number on, so a random or typed run never skips one.
    const daily = setup.seed === runDailySeed(date, dailyRunNumber(date));
    const live: Live = {
      file: { setup, unlocks, log: [] },
      startedAt: Date.now(),
      daily,
      catalog: catalogVersion(),
      extractedCards: [],
      extractedArtifacts: [],
      elapsedMs: DUNGEON_ELAPSED_START_MS,
      run: created.state,
      content,
      timeMs: null,
      resumedAt: sessionStart(),
    };
    // R7047000: a run the device would not keep plays on in memory, and the start screen says so.
    const runKept = persistRun(live);
    const next: Core = {
      ...from,
      // The patch notice told of an earlier run; a new run ends it.
      notice: null,
      unkept: !runKept,
      daily: daily
        ? { date, started: (from.daily?.date === date ? from.daily.started : 0) + DUNGEON_RUN_STEP }
        : from.daily,
      live,
    };
    if (daily) persistProgress(next);
    // R3476000: a new run's first fight finds no kept fight.
    clearStoredRunFight();
    // R4733000: a new run stands on no fight the hold names.
    clearHeldReport();
    commit(next);
    return null;
  } catch (cause) {
    const refusal = messageOf(cause);
    return { say: () => t(refusal) };
  }
}

/**
 * The run after `action`, kept on the device and settled when it finished (B20), or the run's own
 * refusal, worded when its screen draws it. The state in memory is the caller's to commit.
 */
function step(from: Core, live: Live, action: RunAction): Core | StatusLine {
  let reduced: ReturnType<typeof runReduce>;
  try {
    reduced = runReduce(live.run, live.content, action);
  } catch (cause) {
    const refusal = messageOf(cause);
    return { say: () => t(refusal) };
  }
  if ("error" in reduced) return { say: () => t(reduced.error) };
  const next: Live = { ...live, run: reduced.state, file: { ...live.file, log: [...live.file.log, action] } };
  if (!runFinished(next.run)) {
    // R3502000: every save banks the session so far.
    const kept = banked(next, Date.now());
    // R7047000: a refused save is said on the start screen; the run goes on in memory.
    const runKept = persistRun(kept);
    // R4733000: the act took, so any hold for its fight goes in the same tick.
    clearHeldReport();
    return { ...from, live: kept, unkept: !runKept };
  }
  try {
    const settled = settle(from, next, Date.now());
    persistProgress(settled);
    persistHistory(settled);
    removeStored(DUNGEON_RUN_KEY);
    // R6027000: the server counts the finished run, if it is awake for this tab.
    const record = settled.history.at(-1);
    if (record !== undefined) reportFinishedRun({ mode: "dungeon", floor: record.rowReached, won: record.won });
    // R4733000: the run settled, so any hold for its fight goes with it.
    clearHeldReport();
    // R7047000: a settled run left the device, so there is nothing of it left to lose.
    return { ...settled, unkept: false };
  } catch (cause) {
    const refusal = messageOf(cause);
    return { say: () => t(refusal) };
  }
}

function actOn(action: RunAction): StatusLine | null {
  const from = current();
  if (from.live === null) return { say: () => t("No run is in progress.") };
  // A finished run has paid already: nothing it is sent may pay it again.
  if (runFinished(from.live.run)) return { say: () => t("The run is over.") };
  const next = step(from, from.live, action);
  if ("say" in next) return next;
  commit(next);
  return null;
}

/**
 * R4733000: hold a finished fight's report beside the kept run, keyed to its fight. Only the
 * fight's own `fightOver` is ever held, and only while the run still stands on a fight.
 */
function holdFightReport(action: RunAction): void {
  const live = current().live;
  if (live === null || live.run.phase.phase !== "fight") return;
  if (action.type !== "fightOver") return;
  writeHeldReport({ row: live.run.row, col: live.run.col, action });
}

function abandonRun(): void {
  const from = current();
  const { live } = from;
  if (live === null) return;
  // An unfinished run is given up first, which settles its loss; a finished one has settled already.
  const settled = runFinished(live.run) ? from : step(from, live, { type: "abandon" });
  if (!("say" in settled)) commit({ ...settled, live: null, notice: null, unkept: false });
  // R3476000: an abandoned run keeps no fight.
  clearStoredRunFight();
  // R4733000: an abandoned run stands on no fight the hold names.
  clearHeldReport();
}

function buyNextLevel(): StatusLine | null {
  const from = current();
  const { unlocks, embers } = from.progress;
  const cost = runLevelCost(unlocks.level);
  if (cost === null) return { say: () => t("Your starting deck is at its top level.") };
  if (embers < cost) return { say: () => t("You need {cost} Embers to raise your starting deck.", { cost: formatNumber(cost) }) };
  const next: Core = {
    ...from,
    notice: null,
    progress: { unlocks: { ...unlocks, level: unlocks.level + DUNGEON_LEVEL_STEP }, embers: embers - cost },
  };
  persistProgress(next);
  commit(next);
  return null;
}

function snapshot(): Core {
  return current();
}

/**
 * #3587: the columns stepped onto, one per `go` in the kept log, in order. Only `go` moves the
 * player along the map; every other action leaves no mark on the path.
 */
function trailOf(file: RunFile): number[] {
  return file.log.filter((action) => action.type === "go").map((action) => action.col);
}

/**
 * The Dungeon run's state and verbs. Each verb answers the run's own refusal, worded when its
 * screen draws it (R711000), or null.
 */
export function useDungeon(): Dungeon {
  const { progress, live, notice: stored, unkept } = useSyncExternalStore(subscribe, snapshot, snapshot);
  // R7047000: only a standing run can be unkept; the patch notice is for a run already gone.
  const notice: DungeonNotice | null = stored ?? (live !== null && unkept ? "runUnkept" : null);
  const content = live === null ? contentOf() : live.content;
  return useMemo(
    () => ({
      content,
      progress,
      run: live === null ? null : live.run,
      elapsedMs: live === null ? null : live.elapsedMs,
      resumedAt: live === null ? null : live.resumedAt,
      timeMs: live === null ? null : live.timeMs,
      trail: live === null ? [] : trailOf(live.file),
      notice,
      start: startRun,
      act: actOn,
      holdReport: holdFightReport,
      abandon: abandonRun,
      buyLevel: buyNextLevel,
    }),
    [content, progress, live, notice],
  );
}
