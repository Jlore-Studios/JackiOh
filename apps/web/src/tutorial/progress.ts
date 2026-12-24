// Device-local tutorial progress (§9.9, §9.10; R294, R320, R321, R322); `accountSync.ts` merges the account's
// copy in through `adoptTutorialProgress`. R2205002: found Field guide entries ride in this record, never the
// account's; a lesson won anywhere counts its entries found. R2434000: an id of the lessons before #2434
// reads as the lesson in its place. R2434002: a conceded lesson is kept as lost, on the device only, until won.

import { useSyncExternalStore } from "react";

import { TUTORIAL_PROGRESS_KEY, TUTORIAL_PROGRESS_VERSION } from "./config.ts";
import { FIELD_GUIDE } from "./discoveries.ts";
import { TUTORIAL_LESSONS, currentLessonId, type TutorialLesson } from "./lessons.ts";
import { isRecord } from "../wire/json.ts";
import { parseStoredJson, readStoredJson, setStored } from "../net/storage.ts";

export type TutorialHiddenChoice = {
  readonly hidden: boolean;
  readonly at: number;
};

export type TutorialProgress = {
  readonly completed: readonly string[];
  readonly hiddenChoice: TutorialHiddenChoice | null;
  readonly found: readonly string[];
  readonly lost: readonly string[];
};

export type LessonStatus = "locked" | "unlocked" | "completed";

export function lessonLost(progress: TutorialProgress, lesson: TutorialLesson): boolean {
  return progress.lost.includes(lesson.id);
}

const EMPTY: TutorialProgress = Object.freeze({
  completed: Object.freeze([]) as readonly string[],
  hiddenChoice: null,
  found: Object.freeze([]) as readonly string[],
  lost: Object.freeze([]) as readonly string[],
});

let snapshot: TutorialProgress | null = null;

/** Whether the last save reached storage: while it did not, memory holds what storage does not. */
let lastPersistOk = true;

const listeners = new Set<() => void>();
let storageListening = false;

function parseChoice(raw: unknown): TutorialHiddenChoice | null {
  if (!isRecord(raw)) return null;
  const { hidden, at } = raw;
  if (typeof hidden !== "boolean" || typeof at !== "number" || !Number.isSafeInteger(at) || at < 0) return null;
  return Object.freeze({ hidden, at });
}

function strings(ids: Iterable<unknown>): Set<string> {
  const wanted = new Set<string>();
  for (const id of ids) if (typeof id === "string") wanted.add(id);
  return wanted;
}

function lessonIds(ids: Iterable<unknown>): Set<string> {
  const wanted = new Set<string>();
  for (const id of strings(ids)) wanted.add(currentLessonId(id));
  return wanted;
}

function normalize(
  ids: Iterable<unknown>,
  hiddenChoice: TutorialHiddenChoice | null = null,
  foundIds: Iterable<unknown> = [],
  lostIds: Iterable<unknown> = [],
): TutorialProgress {
  const wanted = lessonIds(ids);
  const completed = TUTORIAL_LESSONS.filter((lesson) => wanted.has(lesson.id)).map((lesson) => lesson.id);
  const met = strings(foundIds);
  const found = FIELD_GUIDE.filter((entry) => met.has(entry.id)).map((entry) => entry.id);
  const conceded = lessonIds(lostIds);
  const lost = TUTORIAL_LESSONS.filter((lesson) => conceded.has(lesson.id) && !wanted.has(lesson.id)).map((lesson) => lesson.id);
  if (completed.length === 0 && hiddenChoice === null && found.length === 0 && lost.length === 0) return EMPTY;
  return Object.freeze({ completed: Object.freeze(completed), hiddenChoice, found: Object.freeze(found), lost: Object.freeze(lost) });
}

/** Untrusted stored data must parse to the current shape or become no progress. */
export function parseTutorialProgress(raw: unknown): TutorialProgress {
  return typeof raw === "string" ? parseStoredJson(raw, progressFrom, () => EMPTY) : progressFrom(raw);
}

function progressFrom(value: unknown): TutorialProgress {
  try {
    if (!isRecord(value) || value.v !== TUTORIAL_PROGRESS_VERSION || !Array.isArray(value.completed)) return EMPTY;
    const found = Array.isArray(value.found) ? (value.found as unknown[]) : [];
    const lost = Array.isArray(value.lost) ? (value.lost as unknown[]) : [];
    return normalize(value.completed as unknown[], parseChoice(value.hiddenChoice), found, lost);
  } catch {
    return EMPTY;
  }
}

function loadStored(): TutorialProgress {
  return readStoredJson(TUTORIAL_PROGRESS_KEY, progressFrom, () => EMPTY);
}

function persist(progress: TutorialProgress): boolean {
  // A storage failure must not interrupt the current lesson.
  return setStored(
    TUTORIAL_PROGRESS_KEY,
    JSON.stringify({
      v: TUTORIAL_PROGRESS_VERSION,
      completed: progress.completed,
      // R294's stored shape omits an unmade choice.
      ...(progress.hiddenChoice === null ? {} : { hiddenChoice: progress.hiddenChoice }),
      ...(progress.found.length === 0 ? {} : { found: progress.found }),
      ...(progress.lost.length === 0 ? {} : { lost: progress.lost }),
    }),
  );
}

function sameChoice(a: TutorialHiddenChoice | null, b: TutorialHiddenChoice | null): boolean {
  return a === null || b === null ? a === b : a.hidden === b.hidden && a.at === b.at;
}

function sameList(a: readonly string[], b: readonly string[]): boolean {
  return a.length === b.length && a.every((id, at) => b[at] === id);
}

function sameProgress(a: TutorialProgress, b: TutorialProgress): boolean {
  return (
    sameList(a.completed, b.completed) &&
    sameChoice(a.hiddenChoice, b.hiddenChoice) &&
    sameList(a.found, b.found) &&
    sameList(a.lost, b.lost)
  );
}

function notify(): void {
  for (const listener of [...listeners]) listener();
}

/**
 * What storage holds now, joined with memory while the last save was refused. The kept object when
 * that says nothing new, which `useSyncExternalStore` needs.
 */
function freshProgress(): TutorialProgress {
  const stored = loadStored();
  const fresh = lastPersistOk || snapshot === null ? stored : mergeTutorialProgress(snapshot, stored);
  return snapshot !== null && sameProgress(snapshot, fresh) ? snapshot : fresh;
}

export function readTutorialProgress(): TutorialProgress {
  // With nothing listening, no `storage` event tells of another tab's write.
  if (snapshot === null || listeners.size === 0) snapshot = freshProgress();
  return snapshot;
}

/** `next` is built on `freshProgress()`: another tab's `storage` event may still be on its way. */
function commit(next: TutorialProgress): TutorialProgress {
  // Compared with what listeners last saw, so a write another tab already made still re-renders them.
  const seen = snapshot;
  const settled = seen !== null && sameProgress(seen, next) ? seen : next;
  snapshot = settled;
  lastPersistOk = persist(settled);
  if (settled !== seen) notify();
  return settled;
}

export function markLessonComplete(id: string): TutorialProgress {
  const current = freshProgress();
  return commit(normalize([...current.completed, id], current.hiddenChoice, current.found, current.lost));
}

export function markLessonLost(id: string): TutorialProgress {
  const current = freshProgress();
  return commit(normalize(current.completed, current.hiddenChoice, current.found, [...current.lost, id]));
}

export function markFound(ids: readonly string[]): TutorialProgress {
  const current = freshProgress();
  return commit(normalize(current.completed, current.hiddenChoice, [...current.found, ...ids], current.lost));
}

/** R2205002: met entries are those found on this device plus every entry of a lesson won anywhere (R314). */
export function fieldGuideOf(progress: TutorialProgressLike, lessons: readonly TutorialLesson[] = TUTORIAL_LESSONS): readonly string[] {
  const met = new Set(progress.found ?? []);
  for (const lesson of lessons) {
    if (progress.completed.includes(lesson.id)) for (const id of lesson.discoveries ?? []) met.add(id);
  }
  return FIELD_GUIDE.filter((entry) => met.has(entry.id)).map((entry) => entry.id);
}

/** R321, R322: stamp new choices after the old one even if this device clock steps back. */
export function setTutorialHidden(hidden: boolean, now: number = Date.now()): TutorialProgress {
  const current = freshProgress();
  const at = Math.max(Math.floor(now), (current.hiddenChoice?.at ?? -1) + 1);
  return commit(normalize(current.completed, Object.freeze({ hidden, at }), current.found, current.lost));
}

export function isTutorialHidden(progress: TutorialProgress): boolean {
  return progress.hiddenChoice?.hidden === true;
}

export type TutorialProgressLike = {
  readonly completed: readonly string[];
  readonly hiddenChoice: TutorialHiddenChoice | null;
  /** The device's alone: the account's copy never carries it (R2205002). */
  readonly found?: readonly string[];
  readonly lost?: readonly string[];
};

function newerChoice(a: TutorialHiddenChoice | null, b: TutorialHiddenChoice | null): TutorialHiddenChoice | null {
  if (b === null) return a;
  if (a === null || b.at > a.at) return b;
  return a;
}

export function mergeTutorialProgress(a: TutorialProgressLike, b: TutorialProgressLike): TutorialProgress {
  return normalize(
    [...a.completed, ...b.completed],
    newerChoice(parseChoice(a.hiddenChoice), parseChoice(b.hiddenChoice)),
    [...(a.found ?? []), ...(b.found ?? [])],
    [...(a.lost ?? []), ...(b.lost ?? [])],
  );
}

/** R321: upload only missing completions or a later, conflicting choice. */
export function accountLacks(account: TutorialProgressLike, device: TutorialProgress): boolean {
  const listed = new Set([...account.completed, ...lessonIds(account.completed)]);
  if (device.completed.some((id) => !listed.has(id))) return true;
  const mine = device.hiddenChoice;
  const theirs = parseChoice(account.hiddenChoice);
  if (mine === null) return false;
  return theirs === null || (mine.hidden !== theirs.hidden && mine.at > theirs.at);
}

export function adoptTutorialProgress(other: TutorialProgressLike): TutorialProgress {
  return commit(mergeTutorialProgress(freshProgress(), other));
}

function onStorage(event: StorageEvent): void {
  if (typeof event.key === "string" && event.key !== TUTORIAL_PROGRESS_KEY) return;
  const current = snapshot;
  const written = typeof event.newValue === "string" ? parseTutorialProgress(event.newValue) : null;
  // R294: a won lesson stays won, so another tab's write joins this tab's; a cleared storage is read again.
  const next = written === null ? loadStored() : current === null ? written : mergeTutorialProgress(current, written);
  lastPersistOk = written === null || sameProgress(next, written) || persist(next);
  if (current !== null && sameProgress(current, next)) return;
  snapshot = next;
  notify();
}

export function subscribeTutorialProgress(listener: () => void): () => void {
  const subscription = (): void => {
    listener();
  };
  // Read before this listener counts: a write between the first render and now sent it no event.
  readTutorialProgress();
  listeners.add(subscription);
  if (!storageListening) {
    window.addEventListener("storage", onStorage);
    storageListening = true;
  }
  return () => {
    listeners.delete(subscription);
    if (listeners.size === 0 && storageListening) {
      window.removeEventListener("storage", onStorage);
      storageListening = false;
    }
  };
}

export function useTutorialProgress(): TutorialProgress {
  return useSyncExternalStore(subscribeTutorialProgress, readTutorialProgress, readTutorialProgress);
}

export function lessonStatus(progress: TutorialProgress, lesson: TutorialLesson): LessonStatus {
  if (progress.completed.includes(lesson.id)) return "completed";
  if (lesson.number <= 1) return "unlocked";
  const previous = TUTORIAL_LESSONS.find((candidate) => candidate.number === lesson.number - 1);
  return previous !== undefined && progress.completed.includes(previous.id) ? "unlocked" : "locked";
}

export function nextLessonToPlay(progress: TutorialProgress): TutorialLesson | undefined {
  return TUTORIAL_LESSONS.find((lesson) => lessonStatus(progress, lesson) === "unlocked");
}

export function __resetTutorialProgressForTests(): void {
  snapshot = null;
  lastPersistOk = true;
}
