// R10420001, R10420002, R10423000, R10423001: Cloudflare's script is asked for when the widget is drawn and never before, one widget is
// drawn, and whatever ends the check without a token says so once.

import { cleanup, render, waitFor } from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { flushMicrotasks } from "../test/flush.ts";
import { SITE_KEY, stubTurnstile } from "../test/turnstile.ts";
import Turnstile from "./Turnstile.tsx";
import { TURNSTILE_SCRIPT_URL } from "./turnstile.ts";

function scripts(): HTMLScriptElement[] {
  return [...document.querySelectorAll<HTMLScriptElement>(`script[src="${TURNSTILE_SCRIPT_URL}"]`)];
}

function show() {
  const onToken = vi.fn();
  const onFailed = vi.fn();
  const { unmount } = render(
    <StrictMode>
      <Turnstile siteKey={SITE_KEY} onToken={onToken} onFailed={onFailed} />
    </StrictMode>,
  );
  return { onToken, onFailed, unmount };
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  for (const script of scripts()) script.remove();
});

describe("Cloudflare's widget", () => {
  it("R10420001 R10423000 loads no script until the widget is drawn, and then one", async () => {
    expect(scripts()).toHaveLength(0);
    const { onFailed } = show();
    expect(scripts()).toHaveLength(1);

    // Settles the load, so the next test starts its own.
    const stub = stubTurnstile();
    scripts()[0]?.dispatchEvent(new Event("load"));
    await waitFor(() => {
      expect(stub.drawn).toHaveLength(1);
    });
    expect(onFailed).not.toHaveBeenCalled();
  });

  it("R10420001 R10423000 draws one widget under StrictMode, with the site's key and no retry of its own, and removes it", async () => {
    const stub = stubTurnstile();
    const { unmount } = show();
    await flushMicrotasks();
    expect(stub.drawn).toHaveLength(1);
    expect(stub.drawn[0]).toMatchObject({ sitekey: SITE_KEY, retry: "never", "refresh-expired": "manual" });
    unmount();
    expect(stub.removed).toEqual(["widget-1"]);
  });

  it("R10420001 R10423000 hands a token up once, whatever the widget says after it", async () => {
    const stub = stubTurnstile();
    const { onToken, onFailed } = show();
    await flushMicrotasks();
    await stub.pass("first");
    await stub.pass("second");
    stub.drawn[0]?.["expired-callback"]();
    expect(onToken.mock.calls).toEqual([["first"]]);
    expect(onFailed).not.toHaveBeenCalled();
  });

  it.each(["error-callback", "expired-callback", "timeout-callback", "unsupported-callback"] as const)(
    "R10420002 R10423001 %s ends the check as failed",
    async (callback) => {
      const stub = stubTurnstile();
      const { onToken, onFailed } = show();
      await flushMicrotasks();
      stub.drawn[0]?.[callback]();
      expect(onFailed).toHaveBeenCalledTimes(1);
      expect(onToken).not.toHaveBeenCalled();
    },
  );

  it("R10420002 R10423001 a token that is no text is a failed check", async () => {
    const stub = stubTurnstile();
    const { onToken, onFailed } = show();
    await flushMicrotasks();
    stub.drawn[0]?.callback(undefined);
    expect(onFailed).toHaveBeenCalledTimes(1);
    expect(onToken).not.toHaveBeenCalled();
  });

  it.each([["a script that does not load", "error"], ["a script without its API", "load"]])(
    "R10420002 R10423001 %s is a failed check, and the next widget asks again",
    async (_what, event) => {
      const { onFailed, unmount } = show();
      scripts()[0]?.dispatchEvent(new Event(event));
      await waitFor(() => {
        expect(onFailed).toHaveBeenCalledTimes(1);
      });
      expect(scripts()).toHaveLength(0);
      unmount();
      show();
      expect(scripts()).toHaveLength(1);
      scripts()[0]?.dispatchEvent(new Event("error"));
      await flushMicrotasks();
    },
  );
});
