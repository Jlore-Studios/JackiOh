// The page's virtual clock (#8518), so one scenario sampled twice gives the same timeline. Installed before
// the client loads, it passes timers, frames, `Date` and `performance.now` through; `freeze` stops them,
// and the sampler then moves time itself. `MessageChannel` stays real, so React keeps rendering.

/** A frame every this many virtual ms: one a sample, since the canvas effects name nothing. */
const FRAME_MS = 50;
/** The least a repeating timer waits, so a zero-interval one cannot stop time moving. */
const INTERVAL_FLOOR_MS = 4;

/**
 * What `performance.now` and `Date.now` read at `freeze`, in every run: a shake samples its noise at the
 * time, so a run's own start would move the board. Both are later than any real reading before them.
 */
const PERF_ORIGIN_MS = 100_000_000;
const DATE_ORIGIN_MS = Date.UTC(2100, 0, 1);

type Callback = (...args: unknown[]) => void;
type Timer = { run: Callback; args: unknown[]; due: number; every: number | null; native: number | null };

export type VirtualClock = {
  freeze(): void;
  /** Virtual ms since `freeze`. */
  now(): number;
  /** Runs every timer and frame due up to `target`, in order; `after` runs once each has had React's turn. */
  runTo(target: number, after: () => Promise<void>): Promise<void>;
  /** Lets React's scheduled work happen, and with `frame` one real frame. */
  settle(frame: boolean): Promise<void>;
  /**
   * Puts every document animation at its place in virtual time and finishes those past their end,
   * answering how many it finished. An endless loop is held at its start: it is ambient art.
   */
  syncAnimations(): number;
};

export function installVirtualClock(win: Window): VirtualClock {
  const page = win as Window & typeof globalThis;
  const native = {
    setTimeout: page.setTimeout.bind(page),
    clearTimeout: page.clearTimeout.bind(page),
    raf: page.requestAnimationFrame.bind(page),
    cancelRaf: page.cancelAnimationFrame.bind(page),
    now: page.performance.now.bind(page.performance),
    Date: page.Date,
    channel: page.MessageChannel,
  };

  let frozen = false;
  let virtual = 0;
  let nextFrame = 0;
  let sequence = 0;
  const timers = new Map<number, Timer>();
  const frames = new Map<number, { run: FrameRequestCallback; native: number | null }>();
  const starts = new WeakMap<Animation, number>();

  const perfNow = (): number => (frozen ? PERF_ORIGIN_MS + virtual : native.now());
  const dateNow = (): number => (frozen ? Math.round(DATE_ORIGIN_MS + virtual) : native.Date.now());

  const arm = (id: number, timer: Timer): void => {
    timer.native = native.setTimeout(() => fire(id), Math.max(0, timer.due - native.now()));
  };
  function fire(id: number): void {
    const timer = timers.get(id);
    if (timer === undefined) return;
    if (timer.every === null) timers.delete(id);
    else {
      timer.due += timer.every;
      if (!frozen) arm(id, timer);
    }
    timer.run(...timer.args);
  }
  const schedule = (handler: TimerHandler, delay: number, every: boolean, args: unknown[]): number => {
    if (typeof handler !== "function") throw new Error("the virtual clock runs function timers only");
    const wait = Math.max(every ? INTERVAL_FLOOR_MS : 0, Number(delay) || 0);
    const id = (sequence += 1);
    const timer: Timer = { run: handler as Callback, args, due: perfNow() + wait, every: every ? wait : null, native: null };
    timers.set(id, timer);
    if (!frozen) arm(id, timer);
    return id;
  };
  const cancel = (id: number | undefined): void => {
    const timer = id === undefined ? undefined : timers.get(id);
    if (id === undefined || timer === undefined) return;
    if (timer.native !== null) native.clearTimeout(timer.native);
    timers.delete(id);
  };

  Object.assign(page, {
    setTimeout: (handler: TimerHandler, delay = 0, ...args: unknown[]) => schedule(handler, delay, false, args),
    setInterval: (handler: TimerHandler, delay = 0, ...args: unknown[]) => schedule(handler, delay, true, args),
    clearTimeout: cancel,
    clearInterval: cancel,
    requestAnimationFrame: (run: FrameRequestCallback): number => {
      const id = (sequence += 1);
      const frame = { run, native: null as number | null };
      frames.set(id, frame);
      if (!frozen) {
        frame.native = native.raf(() => {
          if (frames.delete(id)) run(perfNow());
        });
      }
      return id;
    },
    cancelAnimationFrame: (id: number): void => {
      const frame = frames.get(id);
      if (frame === undefined) return;
      if (frame.native !== null) native.cancelRaf(frame.native);
      frames.delete(id);
    },
  });
  page.performance.now = perfNow;
  page.Date = class extends native.Date {
    constructor(...args: unknown[]) {
      super(...((args.length === 0 ? [dateNow()] : args) as [number]));
    }

    static override now(): number {
      return dateNow();
    }
  } as DateConstructor;

  const turn = (): Promise<void> =>
    new Promise((resolve) => {
      const channel = new native.channel();
      channel.port1.onmessage = () => resolve();
      channel.port2.postMessage(0);
    });

  /** The earliest timer due at or before `limit` (perf time), by due then by the order it was set. */
  const earliest = (limit: number): number | undefined => {
    let found: number | undefined;
    let due = limit;
    for (const [id, timer] of timers) {
      if (timer.due < due || (timer.due === due && found === undefined)) {
        found = id;
        due = timer.due;
      }
    }
    return found;
  };

  return {
    freeze() {
      const real = native.now();
      virtual = 0;
      nextFrame = FRAME_MS;
      frozen = true;
      for (const timer of timers.values()) {
        if (timer.native !== null) native.clearTimeout(timer.native);
        timer.native = null;
        timer.due = PERF_ORIGIN_MS + (timer.due - real);
      }
      for (const frame of frames.values()) {
        if (frame.native !== null) native.cancelRaf(frame.native);
        frame.native = null;
      }
    },
    now: () => virtual,
    async runTo(target, after) {
      for (;;) {
        const limit = PERF_ORIGIN_MS + Math.min(target, nextFrame);
        const id = earliest(limit);
        if (id !== undefined) {
          virtual = Math.max(virtual, (timers.get(id)?.due ?? limit) - PERF_ORIGIN_MS);
          fire(id);
        } else if (nextFrame <= target) {
          virtual = nextFrame;
          nextFrame += FRAME_MS;
          const due = [...frames.entries()];
          frames.clear();
          if (due.length === 0) continue;
          for (const [, frame] of due) frame.run(perfNow());
        } else {
          break;
        }
        await turn();
        await turn();
        await after();
      }
      virtual = Math.max(virtual, target);
    },
    async settle(frame) {
      await turn();
      if (frame) await new Promise<void>((resolve) => native.raf(() => native.setTimeout(resolve, 0)));
      await turn();
    },
    syncAnimations() {
      let finished = 0;
      for (const animation of page.document.getAnimations()) {
        let start = starts.get(animation);
        const first = start === undefined;
        start ??= virtual;
        starts.set(animation, start);
        const end = animation.effect?.getComputedTiming().endTime;
        const endless = typeof end !== "number" || !Number.isFinite(end);
        const at = virtual - start;
        if (!endless && at >= end) {
          if (animation.playState !== "finished") {
            animation.finish();
            finished += 1;
          }
        } else if (!endless || first) {
          animation.pause();
          animation.currentTime = at;
        }
      }
      return finished;
    },
  };
}
