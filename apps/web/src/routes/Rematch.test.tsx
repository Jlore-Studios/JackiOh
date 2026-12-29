// Rematch offers after an online match (SPEC §9.5, R672).
// Browser component specs read stylesheets as text because jsdom has no layout.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { useLayoutEffect, useState, type ReactElement } from "react";

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { SERIES_POLL_SECONDS } from "@jackioh/server-config";

import type { ConnectionState } from "../game/net.ts";

import { GameResult, resultSaysOpponentLeft } from "../game/Result.tsx";
import { navigate, paths } from "../net/navigate.ts";
import { rematchOffer, rematchStatus, type RematchOfferResponse, type RematchStatusResponse } from "../net/api.ts";
import { PLAY_LEAN_NEWEST_KEY, PLAY_LEAN_SET_KEY, leanLabel } from "../game/LeanNewest.tsx";
import RematchButtons, { RematchWatcher, rematchTestid } from "./Rematch.tsx";
import { settle } from "../test/settle.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";

vi.mock("../net/api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/api.ts")>();
  return { ...actual, rematchOffer: vi.fn(), rematchStatus: vi.fn() };
});
vi.mock("../net/navigate.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/navigate.ts")>();
  return { ...actual, navigate: vi.fn() };
});

const TOKEN = "token-1";
const MATCH_ID = "match-1";

function statusOf(overrides: Partial<RematchStatusResponse> = {}): RematchStatusResponse {
  return { youOffered: null, opponentOffer: null, opponentHere: true, matchId: null, ...overrides };
}

function renderButtons(connection: ConnectionState = "open", ranked = true) {
  return render(<RematchButtons token={TOKEN} matchId={MATCH_ID} connection={connection} ranked={ranked} />);
}

beforeEach(() => {
  vi.mocked(rematchStatus).mockResolvedValue(statusOf());
  vi.mocked(rematchOffer).mockResolvedValue({ matchId: null });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("RematchButtons", () => {
  it("renders nothing while our own socket is not open", async () => {
    renderButtons("closed");
    await waitFor(() => {
      expect(vi.mocked(rematchStatus)).toHaveBeenCalled();
    });
    expect(screen.queryByTestId(rematchTestid.offer)).toBeNull();
    expect(screen.queryByTestId(rematchTestid.double)).toBeNull();
  });

  it("reconnecting keeps the incoming offer on screen with both offers disabled", async () => {
    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ opponentOffer: 1 }));
    const { rerender } = renderButtons("open");
    expect(await screen.findByTestId(rematchTestid.incoming)).toHaveTextContent(/wants a rematch/i);
    expect(screen.getByTestId(rematchTestid.offer)).not.toBeDisabled();
    expect(screen.getByTestId(rematchTestid.double)).not.toBeDisabled();

    rerender(<RematchButtons token={TOKEN} matchId={MATCH_ID} connection="reconnecting" ranked />);
    expect(screen.getByTestId(rematchTestid.incoming)).toHaveTextContent(/wants a rematch/i);
    expect(screen.getByTestId(rematchTestid.offer)).toBeDisabled();
    expect(screen.getByTestId(rematchTestid.double)).toBeDisabled();
  });

  it("connecting keeps the incoming offer on screen with both offers disabled", async () => {
    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ opponentOffer: 2 }));
    const { rerender } = renderButtons("open");
    expect(await screen.findByTestId(rematchTestid.incoming)).toHaveTextContent(/double-or-nothing/i);

    rerender(<RematchButtons token={TOKEN} matchId={MATCH_ID} connection="connecting" ranked />);
    expect(screen.getByTestId(rematchTestid.incoming)).toHaveTextContent(/double-or-nothing/i);
    expect(screen.getByTestId(rematchTestid.offer)).toBeDisabled();
    expect(screen.getByTestId(rematchTestid.double)).toBeDisabled();
  });

  it("reconnecting keeps the waiting line with both offers disabled", async () => {
    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ youOffered: 1 }));
    const { rerender } = renderButtons("open");
    expect(await screen.findByTestId(rematchTestid.status)).toHaveTextContent(/waiting for your opponent/i);

    rerender(<RematchButtons token={TOKEN} matchId={MATCH_ID} connection="reconnecting" ranked />);
    expect(screen.getByTestId(rematchTestid.status)).toHaveTextContent(/waiting for your opponent/i);
    expect(screen.getByTestId(rematchTestid.offer)).toBeDisabled();
    expect(screen.getByTestId(rematchTestid.double)).toBeDisabled();
  });

  it("reconnecting keeps the refusal alert with both offers disabled", async () => {
    vi.mocked(rematchOffer).mockRejectedValue(new Error("finish your current match first"));
    const { rerender } = renderButtons("open");
    fireEvent.click(await screen.findByTestId(rematchTestid.offer));
    expect(await screen.findByRole("alert")).toHaveTextContent("finish your current match first");

    rerender(<RematchButtons token={TOKEN} matchId={MATCH_ID} connection="reconnecting" ranked />);
    expect(screen.getByRole("alert")).toHaveTextContent("finish your current match first");
    expect(screen.getByTestId(rematchTestid.offer)).toBeDisabled();
    expect(screen.getByTestId(rematchTestid.double)).toBeDisabled();
  });

  it("back to open re-enables the offers without losing state and without an extra status read", async () => {
    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ youOffered: 2 }));
    const { rerender } = renderButtons("open");
    expect(await screen.findByTestId(rematchTestid.status)).toHaveTextContent(
      "You offered double-or-nothing. Waiting for your opponent…",
    );
    await settle();
    const reads = vi.mocked(rematchStatus).mock.calls.length;

    rerender(<RematchButtons token={TOKEN} matchId={MATCH_ID} connection="reconnecting" ranked />);
    expect(screen.getByTestId(rematchTestid.offer)).toBeDisabled();
    expect(screen.getByTestId(rematchTestid.double)).toBeDisabled();
    await settle();
    expect(vi.mocked(rematchStatus).mock.calls.length).toBe(reads);

    rerender(<RematchButtons token={TOKEN} matchId={MATCH_ID} connection="open" ranked />);
    expect(screen.getByTestId(rematchTestid.offer)).not.toBeDisabled();
    expect(screen.getByTestId(rematchTestid.double)).not.toBeDisabled();
    expect(screen.getByTestId(rematchTestid.status)).toHaveTextContent(
      "You offered double-or-nothing. Waiting for your opponent…",
    );
    await settle();
    expect(vi.mocked(rematchStatus).mock.calls.length).toBe(reads);
  });

  it("R3791000 says the opponent has left, in place of the offers, the lean picker and the ranked note", async () => {
    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ opponentHere: false, mode: "random" }));
    renderButtons("open", false);
    const left = await screen.findByTestId(rematchTestid.left);
    expect(left).toHaveTextContent(/^Your opponent has left\.$/);
    expect(left).toHaveAttribute("role", "status");
    expect(screen.queryByTestId(rematchTestid.offer)).toBeNull();
    expect(screen.queryByTestId(rematchTestid.double)).toBeNull();
    expect(screen.queryByTestId(rematchTestid.leanNewest)).toBeNull();
    expect(screen.queryByText(/needs a ranked match/i)).toBeNull();
  });

  it("both buttons offer with their stakes, and an offer waits for the opponent", async () => {
    renderButtons();
    await waitFor(() => {
      expect(screen.getByTestId(rematchTestid.offer)).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId(rematchTestid.offer));
    await waitFor(() => {
      expect(vi.mocked(rematchOffer)).toHaveBeenCalledWith(TOKEN, MATCH_ID, 1);
    });

    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ youOffered: 1 }));
    fireEvent.click(screen.getByTestId(rematchTestid.double));
    await waitFor(() => {
      expect(vi.mocked(rematchOffer)).toHaveBeenCalledWith(TOKEN, MATCH_ID, 2);
    });
    expect(await screen.findByTestId(rematchTestid.status)).toHaveTextContent(/waiting for your opponent/i);
  });

  it("an incoming double offer renders, and meeting it navigates to the new game", async () => {
    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ opponentOffer: 2 }));
    renderButtons();
    expect(await screen.findByTestId(rematchTestid.incoming)).toHaveTextContent(/double-or-nothing/i);

    vi.mocked(rematchOffer).mockResolvedValue({ matchId: "match-2" });
    fireEvent.click(screen.getByTestId(rematchTestid.double));
    await waitFor(() => {
      expect(vi.mocked(navigate)).toHaveBeenCalledWith(paths.match("match-2"));
    });
  });

  it("navigates when a poll finds the game equal offers made", async () => {
    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ youOffered: 1, opponentOffer: 1, matchId: "match-9" }));
    renderButtons();
    await waitFor(() => {
      expect(vi.mocked(navigate)).toHaveBeenCalledWith(paths.match("match-9"));
    });
  });

  it("R1372 R924000 an All random rematch offers the picker, starts it from the lobby's pick and sends leanSet with the offer", async () => {
    window.localStorage.setItem(PLAY_LEAN_SET_KEY, "Classic");
    try {
      vi.mocked(rematchStatus).mockResolvedValue(statusOf({ mode: "random" }));
      renderButtons();
      const picker = (await screen.findByTestId(rematchTestid.leanNewest)) as HTMLSelectElement;
      expect(picker.value).toBe("Classic");
      expect(picker.closest("label")).toHaveTextContent(leanLabel());

      fireEvent.click(screen.getByTestId(rematchTestid.offer));
      await waitFor(() => {
        expect(vi.mocked(rematchOffer)).toHaveBeenLastCalledWith(TOKEN, MATCH_ID, 1, "Classic");
      });

      fireEvent.change(screen.getByTestId(rematchTestid.leanNewest), { target: { value: "" } });
      expect(window.localStorage.getItem(PLAY_LEAN_SET_KEY)).toBe("");
      fireEvent.click(screen.getByTestId(rematchTestid.double));
      await waitFor(() => {
        expect(vi.mocked(rematchOffer)).toHaveBeenLastCalledWith(TOKEN, MATCH_ID, 2);
      });
    } finally {
      window.localStorage.removeItem(PLAY_LEAN_SET_KEY);
    }
  });

  it("R1372 a rematch reads the lobby's switch from before the picker as newest", async () => {
    window.localStorage.setItem(PLAY_LEAN_NEWEST_KEY, "true");
    try {
      vi.mocked(rematchStatus).mockResolvedValue(statusOf({ mode: "random" }));
      renderButtons();
      const picker = (await screen.findByTestId(rematchTestid.leanNewest)) as HTMLSelectElement;
      expect(picker.value).toBe("newest");
      fireEvent.click(screen.getByTestId(rematchTestid.offer));
      await waitFor(() => {
        expect(vi.mocked(rematchOffer)).toHaveBeenLastCalledWith(TOKEN, MATCH_ID, 1, "newest");
      });
    } finally {
      window.localStorage.removeItem(PLAY_LEAN_NEWEST_KEY);
    }
  });

  it("R1372 a Best-of-1 rematch replays its decks, so it shows no picker and sends no lean", async () => {
    window.localStorage.setItem(PLAY_LEAN_SET_KEY, "newest");
    try {
      vi.mocked(rematchStatus).mockResolvedValue(statusOf({ mode: "bo1" }));
      renderButtons();
      await screen.findByTestId(rematchTestid.offer);
      expect(screen.queryByTestId(rematchTestid.leanNewest)).toBeNull();
      fireEvent.click(screen.getByTestId(rematchTestid.offer));
      await waitFor(() => {
        expect(vi.mocked(rematchOffer)).toHaveBeenLastCalledWith(TOKEN, MATCH_ID, 1);
      });
    } finally {
      window.localStorage.removeItem(PLAY_LEAN_SET_KEY);
    }
  });

  it("double-or-nothing is disabled outside ranked matches", async () => {
    renderButtons("open", false);
    const double = await screen.findByTestId(rematchTestid.double);
    expect(double).toBeDisabled();
    expect(screen.getByText(/needs a ranked match/i)).toBeInTheDocument();
    expect(screen.getByTestId(rematchTestid.offer)).not.toBeDisabled();
  });
});

describe("R3791000 the rematch screen says when the opponent has left", () => {
  it("R3791000 an offer made, then a pushed status with the opponent gone, gives the waiting line way to the left line", async () => {
    const buttons = (pushed: RematchStatusResponse) => (
      <RematchButtons token={TOKEN} matchId={MATCH_ID} connection="open" ranked pushed={pushed} />
    );
    const { rerender } = render(buttons(statusOf({ youOffered: 1 })));
    expect(await screen.findByTestId(rematchTestid.status)).toHaveTextContent(/waiting for your opponent/i);
    expect(screen.queryByTestId(rematchTestid.left)).toBeNull();

    rerender(buttons(statusOf({ youOffered: 1, opponentHere: false })));
    expect(await screen.findByTestId(rematchTestid.left)).toHaveTextContent("Your opponent has left.");
    expect(screen.queryByTestId(rematchTestid.status)).toBeNull();
    expect(screen.queryByTestId(rematchTestid.offer)).toBeNull();

    rerender(buttons(statusOf({ youOffered: 1 })));
    expect(await screen.findByTestId(rematchTestid.offer)).toBeInTheDocument();
    expect(screen.queryByTestId(rematchTestid.left)).toBeNull();
  });

  it("R3791000 a closed socket and no status yet still render nothing", async () => {
    const { container } = render(
      <RematchButtons
        token={TOKEN}
        matchId={MATCH_ID}
        connection="closed"
        ranked
        pushed={statusOf({ opponentHere: false })}
      />,
    );
    await settle();
    expect(container).toBeEmptyDOMElement();
    expect(screen.queryByTestId(rematchTestid.left)).toBeNull();
  });

  it("R3791000 a result that already says the opponent left gets no second line", async () => {
    const result = { winner: "p1", reason: "disconnect" } as const;
    const { container } = render(
      <GameResult
        result={result}
        viewer="p1"
        form="panel"
        actions={
          <RematchButtons
            token={TOKEN}
            matchId={MATCH_ID}
            connection="open"
            ranked
            pushed={statusOf({ opponentHere: false })}
            opponentLeftInResult={resultSaysOpponentLeft(result, "p1")}
          />
        }
      />,
    );
    await settle();
    expect(container.querySelector(".result-overlay__reason")).toHaveTextContent("Your opponent left the match.");
    expect(screen.queryByTestId(rematchTestid.left)).toBeNull();
    expect(screen.queryByText("Your opponent has left.")).toBeNull();
  });

  it("R3791000 only the opponent's disconnect counts as the result saying so", () => {
    expect(resultSaysOpponentLeft({ winner: "p1", reason: "disconnect" }, "p1")).toBe(true);
    // The viewer left: the result says "You left the match."
    expect(resultSaysOpponentLeft({ winner: "p1", reason: "disconnect" }, "p2")).toBe(false);
    expect(resultSaysOpponentLeft({ winner: "p1", reason: "concede" }, "p1")).toBe(false);
  });
});

describe("R3791000 the panel's primary when the left line stands where the buttons were", () => {
  it("R3791000 the way on after the left line is the one the primary selector covers, and nothing else is", async () => {
    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ opponentHere: false }));
    render(
      <GameResult
        result={{ winner: "p1", reason: "hero-death" }}
        viewer="p1"
        form="panel"
        actions={
          <>
            <RematchButtons token={TOKEN} matchId={MATCH_ID} connection="open" ranked />
            <button type="button" data-testid="next-way">
              Watch the replay
            </button>
          </>
        }
      />,
    );
    await screen.findByTestId(rematchTestid.left);
    const primary = ".result-overlay__actions > .rematch--left:first-child + :not(.result-overlay__view)";
    expect(screen.getByTestId("next-way").matches(primary)).toBe(true);
    expect(screen.getByTestId(rematchTestid.left).matches(primary)).toBe(false);
  });

  it("R3791000 the selector leaves a panel with the offers to Rematch", async () => {
    vi.mocked(rematchStatus).mockResolvedValue(statusOf());
    render(
      <GameResult
        result={{ winner: "p1", reason: "hero-death" }}
        viewer="p1"
        form="panel"
        actions={
          <>
            <RematchButtons token={TOKEN} matchId={MATCH_ID} connection="open" ranked />
            <button type="button" data-testid="next-way">
              Watch the replay
            </button>
          </>
        }
      />,
    );
    await screen.findByTestId(rematchTestid.offer);
    const primary = ".result-overlay__actions > .rematch--left:first-child + :not(.result-overlay__view)";
    expect(screen.getByTestId("next-way").matches(primary)).toBe(false);
  });
});

function gameCss(file: string): string {
  return readFileSync(join(dirname(fileURLToPath(import.meta.url)), "..", "game", file), "utf8").replace(/\s+/g, " ");
}

function renderPanel(ranked = true) {
  return render(
    <GameResult
      result={{ winner: "p1", reason: "hero-death" }}
      viewer="p1"
      form="panel"
      actions={
        <>
          <RematchButtons token={TOKEN} matchId={MATCH_ID} connection="open" ranked={ranked} />
          <button type="button" data-testid="result-back">
            Main menu
          </button>
        </>
      }
    />,
  );
}

describe("RematchButtons in the result panel (#477)", () => {
  it("is the panel's first way on, its two offers plain buttons for the panel to size and color", async () => {
    renderPanel();
    const offer = await screen.findByTestId(rematchTestid.offer);
    const double = screen.getByTestId(rematchTestid.double);

    const actions = document.querySelector(".result-overlay__actions");
    const block = actions?.firstElementChild;
    expect(block).toHaveClass("rematch");
    expect(block?.querySelector(":scope > .rematch-buttons > :first-child")).toBe(offer);
    expect(double.parentElement).toBe(offer.parentElement);
    // Result-panel rules style unclassed rematch buttons.
    expect(offer.className).toBe("");
    expect(double.className).toBe("");
    expect(screen.getByTestId("result-back").previousElementSibling).toBe(block);
    expect(actions?.lastElementChild).toBe(screen.getByTestId("result-view-board"));
  });

  it("puts the incoming offer before the buttons and the wait after them, inside the block", async () => {
    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ youOffered: 1, opponentOffer: 2 }));
    renderPanel();
    const incoming = await screen.findByTestId(rematchTestid.incoming);
    const status = screen.getByTestId(rematchTestid.status);
    const block = document.querySelector(".result-overlay__actions > .rematch");

    expect(incoming.parentElement).toBe(block);
    expect(status.parentElement).toBe(block);
    expect(block?.firstElementChild).toBe(incoming);
    expect(block?.lastElementChild).toBe(status);
  });

  it("the stylesheets lay the block into the panel's row and make Rematch the panel's primary", () => {
    const animations = gameCss("animations.css");
    const reveal = gameCss("reveal.css");
    // #3219: the place's skin is the primary role's, in buttons.css; animations.css lays the row out.
    const buttons = gameCss(join("..", "buttons.css"));

    expect(buttons).toContain(
      ".result-overlay__actions > :first-child:not(.result-overlay__view, .rematch), .result-overlay__actions > .rematch:first-child .rematch-buttons > :first-child, .result-overlay__actions > .rematch--left:first-child + :not(.result-overlay__view) { border-color: var(--primary-edge",
    );
    // R3791000: with no buttons in the block (the left line), the way on after it takes the primary.
    expect(buttons).toContain(
      ".result-overlay__actions > .rematch--left:first-child + :not(.result-overlay__view) {",
    );
    expect(buttons).toContain(
      ".result-overlay__actions > .rematch--left:first-child + :not(.result-overlay__view):hover:not(:disabled) {",
    );
    expect(animations).not.toContain("--primary-face");
    expect(animations).toMatch(
      /\.result-overlay__actions > \.rematch button, \.result-overlay__reopen \{ min-height: 44px; padding: var\(--space-4\) var\(--space-7\); border-radius: var\(--radius-md\); font-weight: var\(--weight-bold\); \}/,
    );
    expect(reveal).toContain(
      ".result-overlay__actions > .rematch, .result-overlay__actions > .rematch > .rematch-buttons { display: contents; }",
    );
    expect(reveal).toMatch(
      /\.rematch > \.rematch-incoming, \.rematch > \.rematch-note, \.rematch > \.rematch-status \{ flex: 1 0 100%; contain: inline-size; max-width: none;/,
    );
    expect(reveal).toMatch(/\.rematch > \.rematch-incoming \{ order: -1; color: var\(--text/);
  });

  it("an offer on its way says so on its button, and holds both buttons until it lands", async () => {
    let land: (answer: RematchOfferResponse) => void = () => undefined;
    vi.mocked(rematchOffer).mockReturnValue(
      new Promise<RematchOfferResponse>((resolve) => {
        land = resolve;
      }),
    );
    renderPanel();
    const offer = await screen.findByTestId(rematchTestid.offer);
    const double = screen.getByTestId(rematchTestid.double);
    expect(offer).toHaveAttribute("aria-busy", "false");

    fireEvent.click(double);
    expect(double).toHaveTextContent("Offering…");
    expect(double).toHaveAttribute("aria-busy", "true");
    expect(double).toBeDisabled();
    expect(offer).toHaveTextContent("Rematch");
    expect(offer).toHaveAttribute("aria-busy", "false");
    expect(offer).toBeDisabled();

    await act(async () => {
      land({ matchId: null });
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(double).toHaveTextContent("Double or nothing");
    });
    expect(double).toHaveAttribute("aria-busy", "false");
    expect(double).not.toBeDisabled();
    expect(offer).not.toBeDisabled();
  });

  it("the wait names the offer that is out", async () => {
    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ youOffered: 2 }));
    renderPanel();
    expect(await screen.findByTestId(rematchTestid.status)).toHaveTextContent(
      "You offered double-or-nothing. Waiting for your opponent…",
    );
    cleanup();

    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ youOffered: 1 }));
    renderPanel();
    expect(await screen.findByTestId(rematchTestid.status)).toHaveTextContent(
      "You offered a rematch. Waiting for your opponent…",
    );
  });

  it("a refused offer is an alert below the buttons, in the server's words", async () => {
    vi.mocked(rematchOffer).mockRejectedValue(new Error("finish your current match first"));
    renderPanel();
    fireEvent.click(await screen.findByTestId(rematchTestid.offer));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("finish your current match first");
    expect(alert).toHaveClass("rematch-status");
    expect(screen.getByTestId(rematchTestid.offer)).toHaveTextContent("Rematch");
  });

  it("a refused offer's alert clears once the lean changes, without sending another offer", async () => {
    window.localStorage.setItem(PLAY_LEAN_SET_KEY, "Classic");
    try {
      vi.mocked(rematchStatus).mockResolvedValue(statusOf({ mode: "random" }));
      vi.mocked(rematchOffer).mockRejectedValue(new Error("finish your current match first"));
      renderButtons();
      fireEvent.click(await screen.findByTestId(rematchTestid.offer));
      expect(await screen.findByRole("alert")).toHaveTextContent("finish your current match first");

      fireEvent.change(screen.getByTestId(rematchTestid.leanNewest), { target: { value: "" } });
      expect(screen.queryByRole("alert")).toBeNull();
      expect(vi.mocked(rematchOffer)).toHaveBeenCalledTimes(1);
    } finally {
      window.localStorage.removeItem(PLAY_LEAN_SET_KEY);
    }
  });

  it("pressing Rematch again after a refusal clears the alert while the retry is out", async () => {
    vi.mocked(rematchOffer)
      .mockRejectedValueOnce(new Error("finish your current match first"))
      .mockReturnValueOnce(new Promise(() => undefined));
    renderButtons();
    fireEvent.click(await screen.findByTestId(rematchTestid.offer));
    await screen.findByRole("alert");

    fireEvent.click(screen.getByTestId(rematchTestid.offer));
    expect(screen.queryByRole("alert")).toBeNull();
    expect(vi.mocked(rematchOffer)).toHaveBeenCalledTimes(2);
  });
});

describe("RematchWatcher", () => {
  it("renders nothing, and takes the seat to the game the offers created", async () => {
    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ youOffered: 1, opponentOffer: 1, matchId: "match-9" }));
    const { container } = render(<RematchWatcher token={TOKEN} matchId={MATCH_ID} />);

    await waitFor(() => {
      expect(vi.mocked(navigate)).toHaveBeenCalledWith(paths.match("match-9"));
    });
    expect(container).toBeEmptyDOMElement();
  });

  it("a woken page reads the rematch status again at once, with no second read while one is pending", async () => {
    const visibility = Object.getOwnPropertyDescriptor(document, "visibilityState");
    /** Lets an answered read reach its handler and clear its in-flight mark. */
    const settled = async (): Promise<void> => {
      await act(async () => {
        await new Promise<void>((resolve) => setTimeout(resolve, 0));
      });
    };
    try {
      let answer: (status: RematchStatusResponse) => void = () => undefined;
      vi.mocked(rematchStatus).mockReturnValueOnce(
        new Promise<RematchStatusResponse>((resolve) => {
          answer = resolve;
        }),
      );
      render(<RematchWatcher token={TOKEN} matchId={MATCH_ID} />);
      expect(vi.mocked(rematchStatus)).toHaveBeenCalledTimes(1);

      // The mount's read is still out: neither kind of wake adds one.
      setVisibility("visible");
      window.dispatchEvent(new Event("online"));
      await settled();
      expect(vi.mocked(rematchStatus)).toHaveBeenCalledTimes(1);

      answer(statusOf());
      await settled();
      expect(vi.mocked(navigate)).not.toHaveBeenCalled();

      // A hidden tab reads nothing; the network coming back reads once.
      setVisibility("hidden");
      await settled();
      expect(vi.mocked(rematchStatus)).toHaveBeenCalledTimes(1);
      window.dispatchEvent(new Event("online"));
      await waitFor(() => {
        expect(vi.mocked(rematchStatus)).toHaveBeenCalledTimes(2);
      });
      await settled();
      expect(vi.mocked(navigate)).not.toHaveBeenCalled();

      // The offers met while the tab slept: the wake finds the game and takes the seat there.
      vi.mocked(rematchStatus).mockResolvedValue(statusOf({ youOffered: 1, opponentOffer: 1, matchId: "match-9" }));
      setVisibility("visible");
      await waitFor(() => {
        expect(vi.mocked(navigate)).toHaveBeenCalledWith(paths.match("match-9"));
      });
      expect(vi.mocked(rematchStatus)).toHaveBeenCalledTimes(3);
    } finally {
      if (visibility === undefined) Reflect.deleteProperty(document, "visibilityState");
      else Object.defineProperty(document, "visibilityState", visibility);
    }
  });

  it("stays quiet while the seats disagree", async () => {
    render(<RematchWatcher token={TOKEN} matchId={MATCH_ID} />);

    await waitFor(() => {
      expect(vi.mocked(rematchStatus)).toHaveBeenCalled();
    });
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();
  });
});

describe("R3205000 the rematch status in a hidden tab", () => {
  const PERIOD = SERIES_POLL_SECONDS * 1000;

  afterEach(() => {
    vi.useRealTimers();
    resetVisibility();
  });

  it("R3205000 reads nothing while the tab is hidden, once when it shows, and goes on at its pace", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    render(<RematchWatcher token={TOKEN} matchId={MATCH_ID} />);
    await settle({ advance: 0 });
    const reads = (): number => vi.mocked(rematchStatus).mock.calls.length;
    const first = reads();
    expect(first).toBeGreaterThan(0);

    setVisibility("hidden");
    await settle({ advance: 3 * PERIOD });
    expect(reads()).toBe(first);

    setVisibility("visible");
    await settle({ advance: 0 });
    expect(reads()).toBe(first + 1);

    await settle({ advance: PERIOD });
    expect(reads()).toBe(first + 2);
  });
});

describe("R3207002 one rematch poll per match id", () => {
  const PERIOD = SERIES_POLL_SECONDS * 1000;
  const reads = (): number => vi.mocked(rematchStatus).mock.calls.length;

  afterEach(() => {
    vi.useRealTimers();
    resetVisibility();
  });

  it("R3207002 the buttons and the watcher together send one rematch read per tick", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    render(
      <>
        <RematchButtons token={TOKEN} matchId={MATCH_ID} connection="open" ranked />
        <RematchWatcher token={TOKEN} matchId={MATCH_ID} />
      </>,
    );
    await settle({ advance: 0 });
    expect(reads()).toBe(1);
    await settle({ advance: PERIOD });
    expect(reads()).toBe(2);
    await settle({ advance: PERIOD });
    expect(reads()).toBe(3);
    // The one answer reached both: the buttons drew it.
    expect(screen.getByTestId(rematchTestid.offer)).toBeInTheDocument();
  });

  it("R3207002 a component mounted later takes the answer already read, and the poll ends with the last one", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ youOffered: 1 }));
    const watcher = render(<RematchWatcher token={TOKEN} matchId={MATCH_ID} />);
    await settle({ advance: 0 });
    expect(reads()).toBe(1);

    const buttons = renderButtons();
    // It draws the answer the watcher's poll already holds, and sends no request of its own.
    expect(screen.getByTestId(rematchTestid.status)).toHaveTextContent(/waiting for your opponent/i);
    await settle({ advance: 0 });
    expect(reads()).toBe(1);

    watcher.unmount();
    await settle({ advance: PERIOD });
    expect(reads()).toBe(2);

    buttons.unmount();
    await settle({ advance: 3 * PERIOD });
    expect(reads()).toBe(2);

    // A component that mounts after the poll ended starts a fresh one.
    render(<RematchWatcher token={TOKEN} matchId={MATCH_ID} />);
    await settle({ advance: 0 });
    expect(reads()).toBe(3);
  });

  it("R3207002 an answer navigates through every listener, and a listener that left hears nothing more", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const watcher = render(<RematchWatcher token={TOKEN} matchId={MATCH_ID} />);
    renderButtons();
    await settle({ advance: 0 });
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();

    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ youOffered: 1, opponentOffer: 1, matchId: "match-9" }));
    await settle({ advance: PERIOD });
    expect(reads()).toBe(2);
    expect(vi.mocked(navigate)).toHaveBeenCalledTimes(2);
    expect(vi.mocked(navigate)).toHaveBeenCalledWith(paths.match("match-9"));

    watcher.unmount();
    vi.mocked(navigate).mockClear();
    await settle({ advance: PERIOD });
    expect(reads()).toBe(3);
    expect(vi.mocked(navigate)).toHaveBeenCalledTimes(1);
  });

  it("R672 an answer that lands after the commit that removed the buttons and the watcher navigates nowhere", async () => {
    // A series game's answer unmounts both in an update React commits outside `act`, which leaves the poll in
    // a passive effect a task later; the agreed answer is released in that gap, from the commit itself.
    const release: Array<(answer: RematchStatusResponse) => void> = [];
    vi.mocked(rematchStatus).mockImplementation(
      () =>
        new Promise<RematchStatusResponse>((resolve) => {
          release.push(resolve);
        }),
    );
    const agreed = statusOf({ youOffered: 1, opponentOffer: 1, matchId: "match-9" });
    function ReleaseOnCommit({ shown }: { shown: boolean }): null {
      useLayoutEffect(() => {
        if (!shown) for (const answer of release) answer(agreed);
      }, [shown]);
      return null;
    }
    let hide = (): void => undefined;
    function Host(): ReactElement {
      const [shown, setShown] = useState(true);
      hide = () => {
        setShown(false);
      };
      return (
        <>
          {shown ? <RematchButtons token={TOKEN} matchId={MATCH_ID} connection="open" ranked /> : null}
          {shown ? <RematchWatcher token={TOKEN} matchId={MATCH_ID} /> : null}
          <ReleaseOnCommit shown={shown} />
        </>
      );
    }
    render(<Host />);
    await settle();
    expect(release).toHaveLength(1);

    const actEnvironment = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
    const before = actEnvironment.IS_REACT_ACT_ENVIRONMENT;
    actEnvironment.IS_REACT_ACT_ENVIRONMENT = false;
    try {
      hide();
      await waitFor(() => {
        expect(screen.queryByTestId(rematchTestid.offer)).toBeNull();
      });
      await new Promise((resolve) => setTimeout(resolve, 0));
    } finally {
      actEnvironment.IS_REACT_ACT_ENVIRONMENT = before;
    }
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();
  });

  it("R3207002 each match id has its own poll", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    render(
      <>
        <RematchWatcher token={TOKEN} matchId="match-1" />
        <RematchWatcher token={TOKEN} matchId="match-2" />
        <RematchWatcher token={TOKEN} matchId="match-2" />
      </>,
    );
    await settle({ advance: 0 });
    expect(reads()).toBe(2);
    expect(vi.mocked(rematchStatus)).toHaveBeenCalledWith(TOKEN, "match-1");
    expect(vi.mocked(rematchStatus)).toHaveBeenCalledWith(TOKEN, "match-2");
    await settle({ advance: PERIOD });
    expect(reads()).toBe(4);
  });
});

describe("R3213000 the rematch status the match socket pushes", () => {
  const PERIOD = SERIES_POLL_SECONDS * 1000;
  const reads = (): number => vi.mocked(rematchStatus).mock.calls.length;

  /** The buttons and the watcher as match.tsx mounts them, both given the socket's last frame. */
  function Both({ pushed }: { pushed: RematchStatusResponse | null }) {
    return (
      <>
        <RematchButtons token={TOKEN} matchId={MATCH_ID} connection="open" ranked pushed={pushed} />
        <RematchWatcher token={TOKEN} matchId={MATCH_ID} pushed={pushed} />
      </>
    );
  }

  afterEach(() => {
    vi.useRealTimers();
    resetVisibility();
  });

  it("R3213000 R3791000 with a pushed status nothing is read over three periods, each frame is drawn, and a pushed match id navigates", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const { rerender } = render(<Both pushed={statusOf()} />);
    await settle({ advance: 3 * PERIOD });
    expect(reads()).toBe(0);
    expect(screen.getByTestId(rematchTestid.offer)).toBeInTheDocument();

    rerender(<Both pushed={statusOf({ opponentOffer: 2 })} />);
    await settle({ advance: PERIOD });
    expect(screen.getByTestId(rematchTestid.incoming)).toHaveTextContent(/double-or-nothing/i);

    rerender(<Both pushed={statusOf({ opponentHere: false })} />);
    await settle({ advance: PERIOD });
    expect(screen.queryByTestId(rematchTestid.offer)).toBeNull();
    expect(screen.getByTestId(rematchTestid.left)).toHaveTextContent("Your opponent has left.");
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();

    rerender(<Both pushed={statusOf({ youOffered: 1, opponentOffer: 1, matchId: "match-9" })} />);
    await settle({ advance: PERIOD });
    // Both listeners take the seat there, as one poll's answer does (R3207002).
    expect(vi.mocked(navigate)).toHaveBeenCalledTimes(2);
    expect(vi.mocked(navigate)).toHaveBeenCalledWith(paths.match("match-9"));
    expect(reads()).toBe(0);
  });

  it("R3213000 an offer sends no status read after it while the socket pushes", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    render(<Both pushed={statusOf()} />);
    await settle({ advance: 0 });

    fireEvent.click(screen.getByTestId(rematchTestid.offer));
    await settle({ advance: PERIOD });
    expect(vi.mocked(rematchOffer)).toHaveBeenCalledWith(TOKEN, MATCH_ID, 1);
    expect(reads()).toBe(0);
  });

  it("R3213000 once the pushed status goes back to null, one read goes out at once, then one per period", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const { rerender } = render(<Both pushed={statusOf()} />);
    await settle({ advance: PERIOD });
    expect(reads()).toBe(0);

    // The socket dropped.
    rerender(<Both pushed={null} />);
    await settle({ advance: 0 });
    expect(reads()).toBe(1);
    await settle({ advance: PERIOD });
    expect(reads()).toBe(2);
    await settle({ advance: PERIOD });
    expect(reads()).toBe(3);
    expect(screen.getByTestId(rematchTestid.offer)).toBeInTheDocument();

    // The next socket's greeting pushes it again, and the poll stops.
    rerender(<Both pushed={statusOf({ youOffered: 1 })} />);
    await settle({ advance: 3 * PERIOD });
    expect(reads()).toBe(3);
    expect(screen.getByTestId(rematchTestid.status)).toHaveTextContent(/waiting for your opponent/i);
  });
});

describe("R6371000 a rematch keeps the game's format", () => {
  afterEach(() => {
    window.localStorage.clear();
  });

  it("R6371000 names the format it keeps, lists only its sets and offers no lean outside it", async () => {
    window.localStorage.setItem(PLAY_LEAN_SET_KEY, "Stinkyscape");
    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ mode: "random" }));
    render(<RematchButtons token={TOKEN} matchId={MATCH_ID} connection="open" ranked format="core" />);
    expect(await screen.findByTestId(rematchTestid.format)).toHaveTextContent("Core");
    const picker = (await screen.findByTestId(rematchTestid.leanNewest)) as HTMLSelectElement;
    expect([...picker.options].map((option) => option.value)).toEqual(["", "newest", "Core"]);
    expect(picker.value).toBe("");
    fireEvent.click(screen.getByTestId(rematchTestid.offer));
    await waitFor(() => {
      expect(vi.mocked(rematchOffer)).toHaveBeenCalledWith(TOKEN, MATCH_ID, 1);
    });
  });

  it("R6371000 a game of All sets, or another mode, shows no format", async () => {
    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ mode: "random" }));
    const { unmount } = render(<RematchButtons token={TOKEN} matchId={MATCH_ID} connection="open" ranked />);
    await screen.findByTestId(rematchTestid.leanNewest);
    expect(screen.queryByTestId(rematchTestid.format)).toBeNull();
    unmount();

    vi.mocked(rematchStatus).mockResolvedValue(statusOf({ mode: "bo1" }));
    render(<RematchButtons token={TOKEN} matchId={MATCH_ID} connection="open" ranked format="core" />);
    await screen.findByTestId(rematchTestid.offer);
    expect(screen.queryByTestId(rematchTestid.format)).toBeNull();
  });
});
