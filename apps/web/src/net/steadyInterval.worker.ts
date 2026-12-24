// R8986000: the ticks of `steadyInterval.ts`, one interval for each wait's id. A dedicated worker's timers keep
// their pace while the page's are throttled. `self` is typed with a local interface: the `WebWorker` lib would
// clash with the `DOM` lib (as `replay/gif/raster.worker.ts` does). Nothing is imported at run time.

/** Start an interval under a wait's id, or stop it. Every tick posts that id back. */
export type SteadyOrder = { start: number; everyMs: number } | { stop: number };

type SteadyWorkerScope = {
  onmessage: ((event: MessageEvent<SteadyOrder>) => void) | null;
  postMessage(id: number): void;
};

const scope = self as unknown as SteadyWorkerScope;
const running = new Map<number, ReturnType<typeof setInterval>>();

scope.onmessage = (event) => {
  const order = event.data;
  if ("stop" in order) {
    clearInterval(running.get(order.stop));
    running.delete(order.stop);
    return;
  }
  running.set(
    order.start,
    setInterval(() => {
      scope.postMessage(order.start);
    }, order.everyMs),
  );
};
