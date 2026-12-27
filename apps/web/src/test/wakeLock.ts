// R9562000's stand-in for the Screen Wake Lock, which jsdom has none of: it counts the requests and the
// locks still held, drops them when the page hides (as a browser does), and can refuse or hold back a grant.

export type WakeLockStub = {
  /** The requests made so far. */
  requests: () => number;
  /** The locks granted and not yet released. */
  live: () => number;
  /** What a request does from now: grant at once, reject, or wait for `grant()` or `reject()`. */
  answer: (with_: "grant" | "refuse" | "wait") => void;
  /** Grants or rejects the oldest request still waiting. */
  grant: () => void;
  reject: () => void;
};

type Waiting = { resolve: (lock: WakeLockSentinel) => void; reject: (cause: unknown) => void };

let dropOnHide: (() => void) | null = null;

/** Puts the stub on `navigator`. `failRelease` makes every `release()` reject. */
export function stubWakeLock({ failRelease = false }: { failRelease?: boolean } = {}): WakeLockStub {
  restoreWakeLock();
  const locks: { released: boolean }[] = [];
  const waiting: Waiting[] = [];
  let requests = 0;
  let mode: "grant" | "refuse" | "wait" = "grant";

  const sentinel = (): WakeLockSentinel => {
    const lock = {
      released: false,
      release: (): Promise<void> => {
        lock.released = true;
        return failRelease ? Promise.reject(new Error("release failed")) : Promise.resolve();
      },
    };
    locks.push(lock);
    return lock as unknown as WakeLockSentinel;
  };
  const refusal = (): DOMException => new DOMException("refused", "NotAllowedError");
  const oldest = (): Waiting => {
    const next = waiting.shift();
    if (next === undefined) throw new Error("no wake lock request is waiting");
    return next;
  };

  Object.defineProperty(navigator, "wakeLock", {
    configurable: true,
    value: {
      request: (): Promise<WakeLockSentinel> => {
        requests += 1;
        if (mode === "grant") return Promise.resolve(sentinel());
        if (mode === "refuse") return Promise.reject(refusal());
        return new Promise((resolve, reject) => {
          waiting.push({ resolve, reject });
        });
      },
    },
  });
  const onVisibility = (): void => {
    if (document.visibilityState !== "hidden") return;
    for (const lock of locks) lock.released = true;
  };
  document.addEventListener("visibilitychange", onVisibility);
  dropOnHide = onVisibility;

  return {
    requests: () => requests,
    live: () => locks.filter((lock) => !lock.released).length,
    answer: (next) => {
      mode = next;
    },
    grant: () => {
      oldest().resolve(sentinel());
    },
    reject: () => {
      oldest().reject(refusal());
    },
  };
}

/** Takes the stub off `navigator`, which has none of its own in jsdom. */
export function restoreWakeLock(): void {
  Reflect.deleteProperty(navigator, "wakeLock");
  if (dropOnHide !== null) document.removeEventListener("visibilitychange", dropOnHide);
  dropOnHide = null;
}
