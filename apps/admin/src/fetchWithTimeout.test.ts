// The dashboard's one fetch-with-timeout race: a hung fetch aborts with the caller's error, a hung
// body read gives up the same way, and no timer is left behind either way.

import { describe, expect, it, vi } from "vitest";

import { fetchWithTimeout } from "./fetchWithTimeout.ts";

const hang = (): Promise<Response> => new Promise<Response>(() => undefined);

describe("fetchWithTimeout", () => {
  it("aborts the fetch and throws the caller's timeout error", async () => {
    vi.useFakeTimers();
    let signal: AbortSignal | undefined;
    vi.stubGlobal(
      "fetch",
      vi.fn((_input: string, init: RequestInit) => {
        signal = init.signal ?? undefined;
        return hang();
      }),
    );
    const failure = fetchWithTimeout("/api/admin/me", {}, 1000, () => new Error("slow")).catch(
      (cause: unknown) => cause,
    );
    await vi.advanceTimersByTimeAsync(999);
    expect(signal?.aborted).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    expect(await failure).toMatchObject({ message: "slow" });
    expect(signal?.aborted).toBe(true);
  });

  it("times out a hung body read", async () => {
    vi.useFakeTimers();
    const timeout = new Error("slow body");
    vi.stubGlobal(
      "fetch",
      vi.fn(() => Promise.resolve({ status: 200, text: hang } as unknown as Response)),
    );
    const failure = fetchWithTimeout("/api/admin/me", {}, 1000, timeout).catch((cause: unknown) => cause);
    await vi.advanceTimersByTimeAsync(1000);
    expect(await failure).toBe(timeout);
  });

  it("clears the timer after success and after timeout", async () => {
    vi.useFakeTimers();
    vi.stubGlobal(
      "fetch",
      vi.fn(() => Promise.resolve(new Response(JSON.stringify({ ok: true }), { status: 200 }))),
    );
    const answer = await fetchWithTimeout("/api/admin/me", {}, 1000, new Error("slow"));
    expect(answer).toEqual({ status: 200, text: JSON.stringify({ ok: true }) });
    expect(vi.getTimerCount()).toBe(0);

    vi.stubGlobal("fetch", vi.fn(hang));
    const failure = fetchWithTimeout("/api/admin/me", {}, 1000, new Error("slow")).catch((cause: unknown) => cause);
    await vi.advanceTimersByTimeAsync(1000);
    expect(await failure).toMatchObject({ message: "slow" });
    expect(vi.getTimerCount()).toBe(0);
  });
});
