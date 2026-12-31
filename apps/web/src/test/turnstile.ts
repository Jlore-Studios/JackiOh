// Cloudflare's widget in a test (R10420001, R10423000): its script counts as loaded, and the test answers for it.

import { act, waitFor } from "@testing-library/react";
import { vi } from "vitest";

import type { TurnstileOptions } from "../auth/turnstile.ts";

export const SITE_KEY = "test-site-key";
export const GOOD_TOKEN = "test-token";

export type TurnstileStub = {
  /** Every widget drawn, in order. */
  drawn: TurnstileOptions[];
  removed: string[];
  /** The widget on the screen, once it is drawn, passes with `token`. */
  pass: (token?: string) => Promise<void>;
  /** The widget on the screen, once it is drawn, ends without a token. */
  fail: () => Promise<void>;
};

/** `vi.unstubAllGlobals()` takes it away again. */
export function stubTurnstile(): TurnstileStub {
  const drawn: TurnstileOptions[] = [];
  const removed: string[] = [];
  // The page draws it a moment after the screen, when the script's promise settles.
  const live = (): Promise<TurnstileOptions> =>
    waitFor(() => {
      const widget = drawn.at(-1);
      if (widget === undefined || removed.includes(`widget-${String(drawn.length)}`)) throw new Error("no widget is drawn");
      return widget;
    });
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
    pass: async (token = GOOD_TOKEN) => {
      const widget = await live();
      act(() => {
        widget.callback(token);
      });
    },
    fail: async () => {
      const widget = await live();
      act(() => {
        widget["error-callback"]();
      });
    },
  };
}
