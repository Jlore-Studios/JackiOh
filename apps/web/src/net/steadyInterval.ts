// R8986000: an interval for a wait the server expires. A browser slows the timers of a long-hidden page, to
// about one tick a minute, but not a dedicated worker's, so the ticks come from one small worker that every
// wait shares. It starts with the first wait and ends with the last. With no `Worker`, or one that fails, a
// wait runs on the page's `setInterval`. Only a poll that must keep its pace in a hidden tab uses this
// (R3205000); any other uses `pollWhileVisible` (`game/net.ts`).

import type { SteadyOrder } from "./steadyInterval.worker.ts";

type Wait = {
  run: () => void;
  everyMs: number;
  /** The page's own interval, once there is no worker to tick this wait. */
  timer: ReturnType<typeof setInterval> | null;
};

const waits = new Map<number, Wait>();
let lastId = 0;
let worker: Worker | null = null;
/** A worker did not start or broke: no other is tried until the last wait ends. */
let failed = false;

function onPageTimer(wait: Wait): void {
  wait.timer = setInterval(wait.run, wait.everyMs);
}

/** The broken worker goes, and every wait it was ticking moves to the page's timer. */
function giveUp(broken: Worker, event: Event): void {
  event.preventDefault();
  if (broken !== worker) return;
  broken.terminate();
  worker = null;
  failed = true;
  for (const wait of waits.values()) onPageTimer(wait);
}

/** The shared worker, started if this is the first wait to want it; null where there is none to use. */
function sharedWorker(): Worker | null {
  if (worker !== null || failed || typeof Worker !== "function") return worker;
  try {
    // Vite recognizes this exact shape and bundles the worker as its own file.
    const made = new Worker(new URL("./steadyInterval.worker.ts", import.meta.url), { type: "module" });
    made.onmessage = (event: MessageEvent<number>) => {
      // A tick already on its way when its wait stopped finds nothing.
      waits.get(event.data)?.run();
    };
    // A chunk that is gone (a tab older than the last deploy) fails here, after its waits were handed over.
    made.onerror = (event) => {
      giveUp(made, event);
    };
    made.onmessageerror = (event) => {
      giveUp(made, event);
    };
    worker = made;
  } catch {
    failed = true;
  }
  return worker;
}

/** Runs `run` every `everyMs`, in a long-hidden tab too. Returns what stops it; a second call does nothing. */
export function steadyInterval(run: () => void, everyMs: number): () => void {
  lastId += 1;
  const id = lastId;
  const wait: Wait = { run, everyMs, timer: null };
  const ticker = sharedWorker();
  waits.set(id, wait);
  if (ticker === null) onPageTimer(wait);
  else ticker.postMessage({ start: id, everyMs } satisfies SteadyOrder);
  return () => {
    if (!waits.delete(id)) return;
    if (wait.timer !== null) clearInterval(wait.timer);
    else worker?.postMessage({ stop: id } satisfies SteadyOrder);
    if (waits.size > 0) return;
    worker?.terminate();
    worker = null;
    failed = false;
  };
}
