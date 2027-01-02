// R7364000: the failed state.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { ApiRequestError, ApiUnreachableError } from "../net/api.ts";
import { readFailureOf } from "../net/gate.ts";
import { bodyless, expectLoadFailed } from "../test/failed.ts";
import { LoadFailed, loadFailedTestid } from "./LoadFailed.tsx";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  resetLocaleForTests();
});

describe("R7364000 a failed read", () => {
  it("R7364000 says what didn't load first, why under it, and keeps a refusal's status off the headline", () => {
    render(<LoadFailed what="Your cards didn't load." failure={readFailureOf(bodyless(404))} onRetry={() => undefined} testId="test-failed" />);
    const root = expectLoadFailed(screen.getByTestId("test-failed"));
    expect(root.querySelector(".failed-state__title")).toHaveTextContent(/^Your cards didn't load\.$/);
    expect(screen.getByTestId(loadFailedTestid.reason)).toHaveTextContent("Something went wrong on our side. Try again in a moment.");
    expect(screen.getByTestId(loadFailedTestid.detail)).toHaveTextContent(/^Error 404$/);
    expect(root).not.toHaveTextContent("the server answered");
  });

  it("R7364000 keeps the server's own words beside the status on the quiet line", () => {
    const failure = readFailureOf(new ApiRequestError(500, { code: "internal", message: "something went wrong" }));
    render(<LoadFailed what="Your decks didn't load." failure={failure} onRetry={() => undefined} />);
    expect(screen.getByTestId(loadFailedTestid.detail)).toHaveTextContent("Error 500 · something went wrong");
  });

  it("R7364000 R711000 the server's own words on the quiet line read in the reader's language", async () => {
    await setLocale("zh-CN");
    const failure = readFailureOf(new ApiRequestError(404, { code: "not_found", message: "that lobby isn't open" }));
    render(<LoadFailed what="x" failure={failure} onRetry={() => undefined} />);
    expect(screen.getByTestId(loadFailedTestid.detail)).toHaveTextContent(/^错误 404 · 该大厅未开放$/);
  });

  it("R7364000 a lost connection says to check it, and has no technical line", () => {
    render(<LoadFailed what="Your quests didn't load." failure={readFailureOf(new ApiUnreachableError(new TypeError("Failed to fetch")))} onRetry={() => undefined} />);
    expect(screen.getByTestId(loadFailedTestid.root)).toHaveAttribute("data-reason", "offline");
    expect(screen.getByTestId(loadFailedTestid.reason)).toHaveTextContent("Couldn't reach JackiOh. Check your connection, then try again.");
    expect(screen.queryByTestId(loadFailedTestid.detail)).toBeNull();
  });

  it("R7364000 a lazy chunk that did not arrive is a lost connection too", () => {
    expect(readFailureOf(new TypeError("Failed to fetch dynamically imported module")).reason).toBe("offline");
    expect(readFailureOf(new Error("bad shape")).reason).toBe("server");
  });

  it("R7364000 with no cause kept, says no why it does not know, unless the browser is offline", () => {
    render(<LoadFailed what="Couldn't check your daily games." onRetry={() => undefined} />);
    expect(screen.getByTestId(loadFailedTestid.root)).toHaveAttribute("data-reason", "unknown");
    expect(screen.getByTestId(loadFailedTestid.reason)).toHaveTextContent(/^Try again in a moment\.$/);
    expect(screen.queryByTestId(loadFailedTestid.detail)).toBeNull();
    cleanup();
    const online = vi.spyOn(navigator, "onLine", "get").mockReturnValue(false);
    render(<LoadFailed what="Couldn't check your daily games." onRetry={() => undefined} />);
    expect(screen.getByTestId(loadFailedTestid.root)).toHaveAttribute("data-reason", "offline");
    online.mockRestore();
  });

  it("R7364000 a rate limit counts its wait down on Try again, which waits for it", () => {
    vi.useFakeTimers();
    const onRetry = vi.fn();
    const failure = readFailureOf(new ApiRequestError(429, { code: "rate_limited", message: "too many requests; slow down", details: { retryAfterMs: 3000 } }));
    render(<LoadFailed what="The ladder didn't load." failure={failure} onRetry={onRetry} />);
    expect(screen.getByTestId(loadFailedTestid.reason)).toHaveTextContent("Too many requests at once. You can try again in 3 s.");
    const retry = screen.getByTestId(loadFailedTestid.retry);
    expect(retry).toBeDisabled();
    expect(retry).toHaveTextContent("Try again in 3 s");
    act(() => {
      vi.advanceTimersByTime(3000);
    });
    expect(retry).toBeEnabled();
    expect(retry).toHaveTextContent(/^Try again$/);
    fireEvent.click(retry);
    expect(onRetry).toHaveBeenCalledTimes(1);
  });

  it("R7364000 a refused session asks the gate to read the account again before trying again", () => {
    const heard = vi.fn();
    window.addEventListener("jackioh:account-changed", heard);
    const onRetry = vi.fn();
    const failure = readFailureOf(new ApiRequestError(401, { code: "unauthorized", message: "sign in first" }));
    render(<LoadFailed what="Your account didn't load." failure={failure} onRetry={onRetry} />);
    expect(screen.getByTestId(loadFailedTestid.reason)).toHaveTextContent("Your sign-in may have run out. Try again, and sign in if asked.");
    fireEvent.click(screen.getByTestId(loadFailedTestid.retry));
    expect(heard).toHaveBeenCalledTimes(1);
    expect(onRetry).toHaveBeenCalledTimes(1);
    window.removeEventListener("jackioh:account-changed", heard);
  });

  it("R7364000 a read on arrival is a polite status; one after the player's own act is an alert", () => {
    render(<LoadFailed what="Your cards didn't load." onRetry={() => undefined} />);
    expect(screen.getByTestId(loadFailedTestid.root)).toHaveAttribute("role", "status");
    cleanup();
    render(<LoadFailed what="Your cards didn't load." onRetry={() => undefined} alert />);
    expect(screen.getByTestId(loadFailedTestid.root)).toHaveAttribute("role", "alert");
  });

  it("R7364000 Try again is described by what didn't load and why", () => {
    const failure = readFailureOf(new ApiRequestError(500, { code: "internal", message: "something went wrong" }));
    render(<LoadFailed what="Your decks didn't load." failure={failure} onRetry={() => undefined} />);
    expect(screen.getByTestId(loadFailedTestid.retry)).toHaveAccessibleDescription(
      "Your decks didn't load. Something went wrong on our side. Try again in a moment. Error 500 · something went wrong",
    );
  });

  it("R7364000 an unclassified panel follows the browser offline and back", () => {
    const online = vi.spyOn(navigator, "onLine", "get").mockReturnValue(true);
    try {
      render(<LoadFailed what="Your cards didn't load." onRetry={() => undefined} />);
      expect(screen.getByTestId(loadFailedTestid.root)).toHaveAttribute("data-reason", "unknown");
      expect(screen.getByTestId(loadFailedTestid.reason)).toHaveTextContent(/^Try again in a moment\.$/);
      act(() => {
        window.dispatchEvent(new Event("offline"));
      });
      expect(screen.getByTestId(loadFailedTestid.root)).toHaveAttribute("data-reason", "offline");
      expect(screen.getByTestId(loadFailedTestid.reason)).toHaveTextContent(
        "Couldn't reach JackiOh. Check your connection, then try again.",
      );
      act(() => {
        window.dispatchEvent(new Event("online"));
      });
      expect(screen.getByTestId(loadFailedTestid.root)).toHaveAttribute("data-reason", "unknown");
      expect(screen.getByTestId(loadFailedTestid.reason)).toHaveTextContent(/^Try again in a moment\.$/);
    } finally {
      online.mockRestore();
    }
  });

  it("R7364000 a classified failure keeps its reason across connectivity events", () => {
    const failure = readFailureOf(new ApiRequestError(500, { code: "internal", message: "something went wrong" }));
    render(<LoadFailed what="Your decks didn't load." failure={failure} onRetry={() => undefined} />);
    expect(screen.getByTestId(loadFailedTestid.root)).toHaveAttribute("data-reason", "server");
    expect(screen.getByTestId(loadFailedTestid.reason)).toHaveTextContent(
      "Something went wrong on our side. Try again in a moment.",
    );
    act(() => {
      window.dispatchEvent(new Event("offline"));
    });
    expect(screen.getByTestId(loadFailedTestid.root)).toHaveAttribute("data-reason", "server");
    expect(screen.getByTestId(loadFailedTestid.reason)).toHaveTextContent(
      "Something went wrong on our side. Try again in a moment.",
    );
    act(() => {
      window.dispatchEvent(new Event("online"));
    });
    expect(screen.getByTestId(loadFailedTestid.root)).toHaveAttribute("data-reason", "server");
    expect(screen.getByTestId(loadFailedTestid.reason)).toHaveTextContent(
      "Something went wrong on our side. Try again in a moment.",
    );
  });

  it("R7364000 holds still, in the palette's lacquer, apart from the empty state's dashed brass", () => {
    const here = dirname(fileURLToPath(import.meta.url));
    const css = readFileSync(join(here, "failed.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    expect(css).not.toMatch(/\banimation\b|\btransition\b/);
    expect(css).toContain("var(--pal-lacquer-400)");
    expect(css).not.toMatch(/dashed/);
  });
});
