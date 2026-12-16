// @vitest-environment node
// #7798: the Worker's one upstream fetch: the ten-second signal and no other init key, rejections passed through or mapped.

import { afterEach, describe, expect, it, vi } from "vitest";

import { UPSTREAM_TIMEOUT_MS, fetchUpstream } from "./headers.ts";

afterEach(() => {
  vi.restoreAllMocks();
});

describe("fetchUpstream", () => {
  it("sends the 10 s signal, adds no other init key, passes rejections through, and maps them with `unreachable`", async () => {
    const signal = new AbortController().signal;
    const timeout = vi.spyOn(AbortSignal, "timeout").mockReturnValue(signal);
    const answer = new Response("{}");
    const fetched = vi.spyOn(globalThis, "fetch").mockResolvedValue(answer);

    expect(await fetchUpstream("https://example.test/a")).toBe(answer);
    expect(fetched).toHaveBeenLastCalledWith("https://example.test/a", { signal });
    expect(timeout).toHaveBeenCalledTimes(1);
    expect(timeout).toHaveBeenCalledWith(UPSTREAM_TIMEOUT_MS);

    await fetchUpstream("https://example.test/b", { method: "POST", headers: { a: "b" } });
    expect(fetched).toHaveBeenLastCalledWith("https://example.test/b", { method: "POST", headers: { a: "b" }, signal });

    const refusal = new TypeError("refused");
    fetched.mockRejectedValue(refusal);
    await expect(fetchUpstream("https://example.test/c")).rejects.toBe(refusal);
    await expect(fetchUpstream("https://example.test/c", undefined, () => new Error("mapped"))).rejects.toThrow("mapped");
  });
});
