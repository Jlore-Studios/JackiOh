export type TimeoutError = Error | (() => Error);

function timeoutOf(timeoutError: TimeoutError): Error {
  return typeof timeoutError === "function" ? timeoutError() : timeoutError;
}

export async function fetchWithTimeout(
  input: string,
  init: Omit<RequestInit, "signal">,
  timeoutMs: number,
  timeoutError: TimeoutError,
): Promise<{ status: number; text: string }> {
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

/** Empty or malformed is `null`. */
export function parsedOrNull(text: string): unknown {
  if (text.length === 0) return null;
  try {
    return JSON.parse(text) as unknown;
  } catch {
    return null;
  }
}
