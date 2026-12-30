// A recorded scenario of e2e/fixtures/legibility/ (#8518) as the client meets it: the board's view, the newest
// view, the events between them and what caused each.

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import type { GameEvent, PlayerView } from "@jackioh/shared";

import { createAnimationQueue, newEventsSince, type AnimationEntry, type AnimationQueue, type RunnerSignal } from "../game/animations.ts";
import { freshCauses, type EventCause } from "../game/causes.ts";

/** From this file, not the working directory: CI runs Vitest at the repository root, the web's script in apps/web. */
const CLIPS = join(dirname(fileURLToPath(import.meta.url)), "../../../../e2e/fixtures/legibility");

export type LegibilityBatch = { before: PlayerView; after: PlayerView; fresh: GameEvent[]; causes: readonly EventCause[] | undefined };

/** The streams of the per-PR check (#8520), which follow today's engine: `cargo jackioh legibility streams`. */
const STREAMS = join(CLIPS, "streams");

/** Every committed stream's name. */
export function streamNames(): string[] {
  return readdirSync(STREAMS)
    .filter((file) => file.endsWith(".json"))
    .map((file) => file.slice(0, -".json".length))
    .sort();
}

export function legibilityStream(name: string): LegibilityBatch {
  return batchOf(join(STREAMS, `${name}.json`), name);
}

export function legibilityBatch(name: string): LegibilityBatch {
  return batchOf(join(CLIPS, `${name}.json`), name);
}

function batchOf(path: string, name: string): LegibilityBatch {
  const { steps } = JSON.parse(readFileSync(path, "utf8")) as { steps: { view: PlayerView }[] };
  const [before, after] = steps.map((step) => step.view);
  if (before === undefined || after === undefined) throw new Error(`${name} holds no two views`);
  const fresh = newEventsSince(before.events, after.events);
  return { before, after, fresh, causes: freshCauses(after, fresh) };
}

export type Played = {
  entries: AnimationEntry[];
  /** Every entry the runner reached, in order, those of no length too (reduced motion). */
  all: AnimationEntry[];
  signals: RunnerSignal[];
  queue: AnimationQueue;
};

/** Plays a batch through a runner to its end, every timed entry in order. */
export function playBatch(
  batch: LegibilityBatch,
  opts: { speed?: number; reduced?: boolean; intensity?: "off" | "normal"; causes?: boolean } = {},
): Played {
  const timers: (() => void)[] = [];
  const entries: AnimationEntry[] = [];
  const signals: RunnerSignal[] = [];
  const all: AnimationEntry[] = [];
  const queue = createAnimationQueue({
    reducedMotion: opts.reduced ?? false,
    schedule: (run) => timers.push(run),
    settings: () => ({ speed: opts.speed ?? 1, motion: "system", intensity: opts.intensity ?? "normal" }),
  });
  queue.subscribeSignals((signal) => {
    signals.push(signal);
    if (signal.kind === "start") entries.push(signal.entry);
    if (signal.kind === "start" || signal.kind === "still" || signal.kind === "pass") all.push(signal.entry);
  });
  queue.enqueue(batch.fresh, batch.before, opts.causes === false ? undefined : { causes: batch.causes, latest: batch.after });
  for (let run = timers.shift(); run !== undefined; run = timers.shift()) run();
  return { entries, all, signals, queue };
}
