// One fetch with the server's timeout, raced so a `fetch` that ignores its signal still gives up.
//
// Both dashboard doors use it: `api.ts`'s same-origin reads and `auth.ts`'s provider calls. Each
// caller keeps its own error mapping: pass the timeout error (built fresh per call, or one instance)
// and every other failure propagates for the caller to map.

// The caller's timeout error, built fresh per call or shared.
export type TimeoutError = Error | (() => Error);

function timeoutOf(timeoutError: TimeoutError): Error {
  return typeof timeoutError === "function" ? timeoutError() : timeoutError;
}

/** The response's status with its body as text; the caller parses and maps errors. */
export async function fetchWithTimeout(
  input: string,
  init: Omit<RequestInit, "signal">,
  timeoutMs: number,
  timeoutError: TimeoutError,
): Promise<{ status: number; text: string }> {
  // Raced too, so a `fetch` that ignores its signal still gives up.
  const controller = new AbortController();
  let timer: ReturnType<typeof setTimeout> | undefined;
  const timedOut = new Promise<never>((_resolve, reject) => {
    timer = setTimeout(() => {
      controller.abort();
      reject(timeoutOf(timeoutError));
    }, timeoutMs);
  });

  try {
    const response = await Promise.race([fetch(input, { ...init, signal: controller.signal }), timedOut]);
    const text = await Promise.race([response.text(), timedOut]);
    return { status: response.status, text };
  } finally {
    clearTimeout(timer);
  }
}
