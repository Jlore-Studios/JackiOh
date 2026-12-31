// Cloudflare's widget in a test (R10420001): its script counts as loaded, and the test answers for it.

import { act } from "@testing-library/react";
import { vi } from "vitest";

import type { TurnstileOptions } from "../auth/turnstile.ts";

export const SITE_KEY = "test-site-key";
export const GOOD_TOKEN = "test-token";

export type TurnstileStub = {
  /** Every widget drawn, in order. */
  drawn: TurnstileOptions[];
  removed: string[];
  /** The last widget passes with `token`. */
  pass: (token?: string) => void;
  /** The last widget ends without a token. */
  fail: () => void;
};

/** `vi.unstubAllGlobals()` takes it away again. */
export function stubTurnstile(): TurnstileStub {
  const drawn: TurnstileOptions[] = [];
  const removed: string[] = [];
  const last = (): TurnstileOptions => {
    const widget = drawn.at(-1);
    if (widget === undefined) throw new Error("no widget was drawn");
    return widget;
  };
  vi.stubGlobal("turnstile", {
    render: (_parent: HTMLElement, options: TurnstileOptions): string => {
      drawn.push(options);
      return `widget-${String(drawn.length)}`;
    },
    remove: (id: string): void => {
      removed.push(id);
    },
  });
  return {
    drawn,
    removed,
    pass: (token = GOOD_TOKEN) => {
      act(() => {
        last().callback(token);
      });
    },
    fail: () => {
      act(() => {
        last()["error-callback"]();
      });
    },
  };
}
