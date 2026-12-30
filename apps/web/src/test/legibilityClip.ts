// A recorded scenario of e2e/fixtures/legibility/ (#8518) as the client meets it: the board's view, the newest
// view, the events between them and what caused each.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import type { GameEvent, PlayerView } from "@jackioh/shared";

import { createAnimationQueue, newEventsSince, type AnimationEntry, type AnimationQueue, type RunnerSignal } from "../game/animations.ts";
import { freshCauses, type EventCause } from "../game/causes.ts";

/** From this file, not the working directory: CI runs Vitest at the repository root, the web's script in apps/web. */
const CLIPS = join(dirname(fileURLToPath(import.meta.url)), "../../../../e2e/fixtures/legibility");

export type LegibilityBatch = { before: PlayerView; after: PlayerView; fresh: GameEvent[]; causes: readonly EventCause[] | undefined };

export function legibilityBatch(name: string): LegibilityBatch {
  const path = join(CLIPS, `${name}.json`);
  const { steps } = JSON.parse(readFileSync(path, "utf8")) as { steps: { view: PlayerView }[] };
  const [before, after] = steps.map((step) => step.view);
  if (before === undefined || after === undefined) throw new Error(`${name} holds no two views`);
  const fresh = newEventsSince(before.events, after.events);
  return { before, after, fresh, causes: freshCauses(after, fresh) };
}

export type Played = { entries: AnimationEntry[]; signals: RunnerSignal[]; queue: AnimationQueue };

/** Plays a batch through a runner to its end, every timed entry in order. */
export function playBatch(
  batch: LegibilityBatch,
  opts: { speed?: number; reduced?: boolean; intensity?: "off" | "normal"; causes?: boolean } = {},
): Played {
  const timers: (() => void)[] = [];
  const entries: AnimationEntry[] = [];
  const signals: RunnerSignal[] = [];
  const queue = createAnimationQueue({
    reducedMotion: opts.reduced ?? false,
    schedule: (run) => timers.push(run),
    settings: () => ({ speed: opts.speed ?? 1, motion: "system", intensity: opts.intensity ?? "normal" }),
  });
  queue.subscribeSignals((signal) => {
    signals.push(signal);
    if (signal.kind === "start") entries.push(signal.entry);
  });
  queue.enqueue(batch.fresh, batch.before, opts.causes === false ? undefined : { causes: batch.causes, latest: batch.after });
  for (let run = timers.shift(); run !== undefined; run = timers.shift()) run();
  return { entries, signals, queue };
}
