// #9059: the inbox's panel is a lazy chunk, whose import fails on a flaky network and after a deploy for a tab left
// open. The bell is drawn inside a route, so the route's boundary shows the failure (B40).

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { shellTestid } from "../auth/testids.ts";
import { signIn, stubServer } from "../test/stubServer.ts";
import { ChallengeToast } from "../together/ChallengeToast.tsx";
import { InboxBell } from "./InboxBell.tsx";
import { resetInboxForTests } from "./store.ts";
import { inboxTestid } from "./testids.ts";

vi.mock("./InboxPanel.tsx", () => {
  throw new TypeError("Failed to fetch dynamically imported module: /assets/InboxPanel-3f9a.js");
});

const { RouteErrorBoundary } = await import("../main.tsx");

const SOON = { timeout: 8_000 } as const;

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  window.localStorage.clear();
  resetInboxForTests();
});

describe("#9059 the inbox panel that fails to load", () => {
  it(
    "#9059 a panel whose code fails to load shows the load-failed panel with Reload",
    async () => {
      vi.spyOn(console, "error").mockImplementation(() => undefined);
      signIn("tok-inbox");
      stubServer((call) => {
        if (call.method === "GET" && call.path === "/api/social") {
          return { status: 200, body: { incoming: [], outgoing: [], unread: {}, dailyWaiting: 0 } };
        }
        return undefined;
      });
      render(
        <RouteErrorBoundary>
          <ChallengeToast />
          <InboxBell />
        </RouteErrorBoundary>,
      );
      fireEvent.click(await screen.findByTestId(inboxTestid.bell, undefined, SOON));
      expect(await screen.findByTestId(shellTestid.loadFailed, undefined, SOON)).toBeInTheDocument();
      expect(screen.getByTestId(shellTestid.reload)).toBeInTheDocument();
    },
    15_000,
  );
});
