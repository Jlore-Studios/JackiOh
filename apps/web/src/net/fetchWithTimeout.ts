// One fetch that cannot hang forever (CLAUDE.md rule 9: the timeout travels with the call, so the
// engine module and the audio bytes tune theirs apart). A stall rejects with `FetchTimeoutError`
// while the fetch's signal is aborted; the abort is raced as well as awaited, so a `fetch` that
// ignores its signal still settles. The timer is always cleared, and an outer caller signal is
// forwarded (net/api.ts's pattern). A `readBody` argument covers the body under the same deadline:
// `fetch` settles on headers, so timing only it still hangs on a mid-body stall. A reader that calls
// `heard` makes the wait one on silence rather than on the whole download (R9520000).

/** A download that answered nothing in time; distinct from an HTTP refusal so logs name the stall. */
export class FetchTimeoutError extends Error {
  readonly url: string;
  readonly timeoutMs: number;
  readonly method: string;

  constructor(url: string, timeoutMs: number, method = "GET") {
    super(`fetch timed out after ${String(timeoutMs)} ms: ${method} ${url}`);
    this.name = "FetchTimeoutError";
    this.url = url;
    this.timeoutMs = timeoutMs;
    this.method = method;
  }
}

function urlOf(input: string | URL): string {
  return typeof input === "string" ? input : input.href;
}

/**
 * The whole body, restarting the wait when it starts (the headers are in) and on each chunk (R9520000).
 * A `readBody` for `fetchWithTimeout`.
 */
export async function readArriving(response: Response, heard: () => void): Promise<ArrayBuffer> {
  heard();
  const chunks: Uint8Array[] = [];
  let length = 0;
  const reader = response.body?.getReader();
  while (reader !== undefined) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value);
    length += value.byteLength;
    heard();
  }
  const bytes = new Uint8Array(length);
  let at = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, at);
    at += chunk.byteLength;
  }
  return bytes.buffer;
}

/**
 * `fetch` that rejects at `timeoutMs` with `FetchTimeoutError`. An already-aborted caller signal
 * rejects with its own reason and sends nothing. The caller's signal still aborts the body of the
 * returned `Response`, as it does with `fetch`.
 */
export function fetchWithTimeout(input: string | URL, init: RequestInit, timeoutMs: number): Promise<Response>;
/**
 * `fetch` plus a body read under one deadline from the call: headers and body share the same wait,
 * so a mid-body stall rejects with `FetchTimeoutError` at the overall timeout instead of hanging
 * past it (#7891). The body leg races the same wait (and the caller's abort) as the headers leg,
 * keeping reject-before-abort ordering on both (#7925). Each `heard()` gives a fresh `timeoutMs`.
 */
export function fetchWithTimeout<T>(
  input: string | URL,
  init: RequestInit,
  timeoutMs: number,
  readBody: (response: Response, heard: () => void) => Promise<T>,
): Promise<{ response: Response; body: T }>;
export async function fetchWithTimeout<T>(
  input: string | URL,
  init: RequestInit = {},
  timeoutMs: number,
  readBody?: (response: Response, heard: () => void) => Promise<T>,
): Promise<Response | { response: Response; body: T }> {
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
  let rejectTimedOut: (cause: unknown) => void = () => undefined;
  const timedOut = new Promise<never>((_resolve, reject) => {
    rejectTimedOut = reject;
  });
  let settled = false;
  const heard = (): void => {
    // A reader outliving the call must not leave a timer behind.
    if (settled) return;
    clearTimeout(timer);
    timer = setTimeout(() => {
      // Reject first: aborting rejects `fetch()` at once with an AbortError, which would win the race.
      rejectTimedOut(new FetchTimeoutError(urlOf(input), timeoutMs, init.method ?? "GET"));
      controller.abort();
    }, timeoutMs);
  };
  heard();
  let handedOn = false;
  try {
    const response = await Promise.race([fetch(input, { ...init, signal: controller.signal }), timedOut, aborted]);
    if (readBody === undefined) {
      handedOn = true;
      return response;
    }
    const body = await Promise.race([readBody(response, heard), timedOut, aborted]);
    return { response, body };
  } finally {
    settled = true;
    // An unread body is still the caller's to abort.
    if (!handedOn && outer !== undefined && outer !== null) {
      outer.removeEventListener("abort", onAbort);
    }
    clearTimeout(timer);
  }
}
