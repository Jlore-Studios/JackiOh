// One fetch that cannot hang forever (CLAUDE.md rule 9: the timeout travels with the call, so the
// engine module and the audio bytes tune theirs apart). A stall rejects with `FetchTimeoutError`
// while the fetch's signal is aborted; the abort is raced as well as awaited, so a `fetch` that
// ignores its signal still settles. The timer is always cleared, and an outer caller signal is
// forwarded (net/api.ts's pattern). Body reads race the same wait at the call site: `fetch`
// settles on headers, so timing only it still hangs on a mid-body stall.

/** A download that answered nothing in time; distinct from an HTTP refusal so logs name the stall. */
export class FetchTimeoutError extends Error {
  readonly url: string;
  readonly timeoutMs: number;

  constructor(url: string, timeoutMs: number) {
    super(`fetch timed out after ${String(timeoutMs)} ms: GET ${url}`);
    this.name = "FetchTimeoutError";
    this.url = url;
    this.timeoutMs = timeoutMs;
  }
}

function urlOf(input: string | URL): string {
  return typeof input === "string" ? input : input.href;
}

/**
 * `fetch` that rejects at `timeoutMs` with `FetchTimeoutError`. An already-aborted caller signal
 * rejects with its own reason and sends nothing.
 */
export async function fetchWithTimeout(
  input: string | URL,
  init: RequestInit = {},
  timeoutMs: number,
): Promise<Response> {
  const outer = init.signal;
  if (outer?.aborted === true) throw outer.reason;
  const controller = new AbortController();
  let rejectAborted: (cause: unknown) => void = () => undefined;
  const aborted = new Promise<never>((_resolve, reject) => {
    rejectAborted = reject;
  });
  const onAbort = (): void => {
    rejectAborted(outer?.reason);
    controller.abort();
  };
  if (outer !== undefined && outer !== null) {
    outer.addEventListener("abort", onAbort, { once: true });
  }
  let timer: ReturnType<typeof setTimeout> | undefined;
  const timedOut = new Promise<never>((_resolve, reject) => {
    timer = setTimeout(() => {
      // Reject first: aborting rejects `fetch()` at once with an AbortError, which would win the race.
      reject(new FetchTimeoutError(urlOf(input), timeoutMs));
      controller.abort();
    }, timeoutMs);
  });
  try {
    return await Promise.race([fetch(input, { ...init, signal: controller.signal }), timedOut, aborted]);
  } finally {
    if (outer !== undefined && outer !== null) {
      outer.removeEventListener("abort", onAbort);
    }
    clearTimeout(timer);
  }
}
