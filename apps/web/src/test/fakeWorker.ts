// A `Worker` a test drives by hand, for `net/steadyInterval.ts` (R8986000) and the practice host
// (R9589000): jsdom has none. `fakeWorkers`
// stubs the global and keeps every worker made, newest last: what each was told, whether it was ended, and
// ticks or a failure on demand. The test restores the global with `vi.unstubAllGlobals()`.

import { vi } from "vitest";

import type { SteadyOrder } from "../net/steadyInterval.worker.ts";

export class FakeWorker {
  onmessage: ((event: { data: number }) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  onmessageerror: ((event: Event) => void) | null = null;

  readonly posted: SteadyOrder[] = [];
  terminated = false;

  constructor(
    readonly url: URL,
    readonly options?: WorkerOptions,
  ) {}

  postMessage(order: SteadyOrder): void {
    this.posted.push(order);
  }

  terminate(): void {
    this.terminated = true;
  }

  // Test drivers

  /** The waits started and not stopped: each id's period. */
  waits(): Map<number, number> {
    const live = new Map<number, number>();
    for (const order of this.posted) {
      if ("stop" in order) live.delete(order.stop);
      else live.set(order.start, order.everyMs);
    }
    return live;
  }

  /** One message from the worker, as one that was already on its way would arrive. */
  deliver(id: number): void {
    this.onmessage?.({ data: id });
  }

  /** One tick of every live wait; an ended worker sends none. */
  tick(): void {
    if (this.terminated) return;
    for (const id of this.waits().keys()) this.deliver(id);
  }

  /** What it was told, for a worker that speaks another protocol (practice's). */
  told(): readonly unknown[] {
    return this.posted;
  }

  /** One message of that protocol, from the worker. */
  answer(data: unknown): void {
    (this.onmessage as ((event: { data: unknown }) => void) | null)?.({ data });
  }

  /** The `error` event of a worker that could not load or threw; returns it, for its `defaultPrevented`. */
  fail(): Event {
    const event = new Event("error", { cancelable: true });
    this.onerror?.(event);
    return event;
  }
}

export function fakeWorkers(): FakeWorker[] {
  const made: FakeWorker[] = [];
  vi.stubGlobal(
    "Worker",
    class extends FakeWorker {
      constructor(url: URL, options?: WorkerOptions) {
        super(url, options);
        made.push(this);
      }
    },
  );
  return made;
}
