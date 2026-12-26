// #1568: the challenge dialog's deck read offers Try again when it fails, and reads again.
// #1831: it opens on the last mode and pick, and remembers what it sent. R3221000: Cancel holds the focus.
// R2031000: All random offers "More cards from" on the device's online pick, sent as `leanSet`.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { DECK_SIZE } from "@jackioh/engine/config";
import { LEAN_NEWEST } from "@jackioh/shared";

import { dailyModeTestid, dailyPerMoveTestid, dailyTestid } from "../daily/testids.ts";
import { PLAY_LEAN_SET_KEY, leanLabel, readPlayLean } from "../game/LeanNewest.tsx";
import { dailyConstants } from "../wasm/index.ts";
import { E2E_SESSION_STORAGE_KEY } from "../net/session.ts";
import { skeletonTestid } from "../skeleton/Skeleton.tsx";
import { expectSkeleton } from "../test/skeleton.ts";
import { expectLoadFailed } from "../test/failed.ts";
import { refusal, stubServer, type Reply } from "../test/stubServer.ts";
import { CHALLENGE_CHOICE_KEY, readChallengeChoice } from "./challengeChoice.ts";
import { ChallengeDialog } from "./ChallengeDialog.tsx";
import { challengeKindTestid, challengeModeTestid, togetherTestid } from "./testids.ts";

const DECKS = {
  catalogVersion: "v1",
  decks: [{ id: "d-aggro", name: "Aggro", cards: [], catalogVersion: "v1", portrait: null, createdAt: 0, updatedAt: 0 }],
  trios: [],
  limits: { decks: 20, trios: 10, nameLength: 40 },
};

const MANY = {
  catalogVersion: "v1",
  decks: [
    { id: "d-aggro", name: "Aggro", cards: [], catalogVersion: "v1", portrait: null, createdAt: 0, updatedAt: 0 },
    { id: "d-control", name: "Control", cards: [], catalogVersion: "v1", portrait: null, createdAt: 0, updatedAt: 0 },
  ],
  trios: [
    { id: "t-one", name: "Trio One", deckIds: ["d-aggro", "d-control", null], createdAt: 0, updatedAt: 0 },
    { id: "t-two", name: "Trio Two", deckIds: ["d-aggro", "d-control", "d-aggro"], createdAt: 0, updatedAt: 0 },
  ],
  limits: { decks: 20, trios: 10, nameLength: 40 },
};

const ANN = { profileId: "f-ann", username: "Ann#2" };

function serveDecks(body: object = MANY): ReturnType<typeof stubServer> {
  return stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/decks") return { status: 200, body };
    if (call.method === "POST" && call.path === "/api/challenges") {
      return { status: 200, body: { challengeId: "ch-1", roomCode: "HJK234" } };
    }
    return undefined;
  });
}

beforeEach(() => {
  window.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify({ accessToken: "tok-challenge" }));
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  window.localStorage.clear();
});

describe("#1568 the challenge dialog's deck read", () => {
  it("#1568 decks that could not be read offer Try again, which reads them again and offers the deck", async () => {
    let reads = 0;
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/decks") {
        reads += 1;
        return reads === 1 ? refusal(500, "internal", "The decks are out of reach.") : { status: 200, body: DECKS };
      }
      return undefined;
    });
    render(<ChallengeDialog friend={{ profileId: "f-ann", username: "Ann#2" }} onClose={vi.fn()} onSent={vi.fn()} />);

    expect(await screen.findByRole("alert")).toHaveTextContent("Your decks didn't load.");
    expect(screen.getByRole("alert")).toHaveTextContent("The decks are out of reach.");

    fireEvent.click(screen.getByTestId(togetherTestid.challengeDecksRetry));
    const picker = await screen.findByTestId(togetherTestid.challengeDeck);
    expect([...(picker as HTMLSelectElement).options].map((option) => option.textContent)).toEqual(["Aggro"]);
    expect(reads).toBe(2);
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("R7364000 the challenge dialog's failed deck read", () => {
  it("R7364000 a challenge's decks that didn't load draw the compact failed state", async () => {
    stubServer((call) => (call.method === "GET" && call.path === "/api/decks" ? refusal(500, "internal", "The decks are out of reach.") : undefined));
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={vi.fn()} />);
    const root = expectLoadFailed(await screen.findByText("Your decks didn't load."), "Your decks didn't load.");
    expect(root).toHaveAttribute("role", "alert");
    expect(root).toHaveClass("failed-state--compact");
    expect(within(root).getByTestId(togetherTestid.challengeDecksRetry)).toBeEnabled();
  });
});

describe("R192 the challenge dialog's deck read waits out a rate limit", () => {
  const LIMITED: Reply = { status: 429, body: { error: { code: "rate_limited", message: "Too many requests.", details: { retryAfterMs: 60_000 } } } };

  it("R192 a rate-limited read holds Try again through the wait, and reads nothing while it counts", async () => {
    let reads = 0;
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/decks") {
        reads += 1;
        return LIMITED;
      }
      return undefined;
    });
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={vi.fn()} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("Your decks didn't load.");
    expect(screen.getByRole("alert")).toHaveTextContent("Too many requests at once.");
    const retry = screen.getByTestId(togetherTestid.challengeDecksRetry);
    expect(retry).toBeDisabled();
    expect(retry).toHaveTextContent(/Try again in \d+ s/);
    fireEvent.click(retry);
    expect(reads).toBe(1);
  });

  it("R192 any other failed read keeps Try again at once", async () => {
    let reads = 0;
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/decks") {
        reads += 1;
        return refusal(500, "internal", "The decks are out of reach.");
      }
      return undefined;
    });
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={vi.fn()} />);
    await screen.findByRole("alert");
    const retry = screen.getByTestId(togetherTestid.challengeDecksRetry);
    expect(retry).toBeEnabled();
    expect(retry).toHaveTextContent("Try again");
    fireEvent.click(retry);
    await waitFor(() => {
      expect(reads).toBe(2);
    });
  });
});

describe("#1831 the challenge dialog opens on the last pick", () => {
  it("#1831 R3221000 nothing remembered: Best of 1, the first deck, Cancel focused", async () => {
    serveDecks();
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={vi.fn()} />);

    // Until the decks are read there is nothing to send; Cancel, the safe choice, holds the focus throughout.
    expect(screen.getByTestId(challengeModeTestid("bo1"))).toBeChecked();
    expect(screen.getByTestId(togetherTestid.challengeSend)).toBeDisabled();
    expect(screen.getByTestId(togetherTestid.challengeClose)).toHaveFocus();

    const picker = (await screen.findByTestId(togetherTestid.challengeDeck)) as HTMLSelectElement;
    expect(picker.value).toBe("d-aggro");
    await waitFor(() => {
      expect(screen.getByTestId(togetherTestid.challengeSend)).toBeEnabled();
    });
    expect(screen.getByTestId(togetherTestid.challengeClose)).toHaveFocus();
  });

  it("#2115 the decks are a panel skeleton while they are read, then the deck picker", async () => {
    serveDecks();
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={vi.fn()} />);

    expectSkeleton(screen.getByText("Loading your decks…"), "panel");

    expect(await screen.findByTestId(togetherTestid.challengeDeck)).toBeInTheDocument();
    expect(screen.queryByText("Loading your decks…")).toBeNull();
    expect(screen.queryByTestId(skeletonTestid.root)).toBeNull();
  });

  it("#1831 R3221000 the last mode and trio, Cancel focused", async () => {
    window.localStorage.setItem(CHALLENGE_CHOICE_KEY, JSON.stringify({ mode: "bo3", deckId: "d-control", trioId: "t-two" }));
    serveDecks();
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={vi.fn()} />);

    expect(screen.getByTestId(challengeModeTestid("bo3"))).toBeChecked();
    const picker = (await screen.findByTestId(togetherTestid.challengeTrio)) as HTMLSelectElement;
    expect(picker.value).toBe("t-two");
    await waitFor(() => {
      expect(screen.getByTestId(togetherTestid.challengeSend)).toBeEnabled();
    });
    expect(screen.getByTestId(togetherTestid.challengeClose)).toHaveFocus();
    fireEvent.click(screen.getByTestId(challengeModeTestid("bo1")));
    expect(((await screen.findByTestId(togetherTestid.challengeDeck)) as HTMLSelectElement).value).toBe("d-control");
  });

  it("#1831 R3221000 All random, remembered, needs no deck: Send is ready at once, Cancel focused", () => {
    window.localStorage.setItem(CHALLENGE_CHOICE_KEY, JSON.stringify({ mode: "random", deckId: null, trioId: null }));
    serveDecks();
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={vi.fn()} />);

    expect(screen.getByTestId(challengeModeTestid("random"))).toBeChecked();
    expect(screen.getByTestId(togetherTestid.challengeSend)).toBeEnabled();
    expect(screen.getByTestId(togetherTestid.challengeClose)).toHaveFocus();
  });

  it("#1831 a deck no longer saved falls back to the first", async () => {
    window.localStorage.setItem(CHALLENGE_CHOICE_KEY, JSON.stringify({ mode: "bo1", deckId: "d-deleted", trioId: "t-gone" }));
    serveDecks();
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={vi.fn()} />);

    const picker = (await screen.findByTestId(togetherTestid.challengeDeck)) as HTMLSelectElement;
    expect(picker.value).toBe("d-aggro");
    fireEvent.click(screen.getByTestId(challengeModeTestid("bo3")));
    // The first trio with three decks, as the lobby picks one with nothing remembered ("Trio One" has two).
    expect(((await screen.findByTestId(togetherTestid.challengeTrio)) as HTMLSelectElement).value).toBe("t-two");
  });

  it("#1831 a sent challenge is remembered", async () => {
    const server = serveDecks();
    const onSent = vi.fn();
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={onSent} />);

    const picker = await screen.findByTestId(togetherTestid.challengeDeck);
    fireEvent.change(picker, { target: { value: "d-control" } });
    fireEvent.click(screen.getByTestId(togetherTestid.challengeSend));

    await waitFor(() => {
      expect(onSent).toHaveBeenCalledTimes(1);
    });
    expect(server.to("POST", "/api/challenges")[0]?.body).toEqual({ mode: "bo1", deckId: "d-control", friendId: "f-ann" });
    expect(readChallengeChoice()).toEqual({ mode: "bo1", deckId: "d-control", trioId: null });
  });
});

describe("R6542000 a challenge that is out holds its dialog open", () => {
  it("R6542000 Escape while the challenge is out keeps the dialog and onSent runs once", async () => {
    let answer: (reply: Reply) => void = () => undefined;
    const held = new Promise<Reply>((resolve) => {
      answer = resolve;
    });
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/decks") return { status: 200, body: MANY };
      if (call.method === "POST" && call.path === "/api/challenges") return held;
      return undefined;
    });
    const onClose = vi.fn();
    const onSent = vi.fn();
    render(<ChallengeDialog friend={ANN} onClose={onClose} onSent={onSent} />);

    await screen.findByTestId(togetherTestid.challengeDeck);
    fireEvent.click(screen.getByTestId(togetherTestid.challengeSend));
    await waitFor(() => {
      expect(screen.getByTestId(togetherTestid.challengeClose)).toBeDisabled();
    });
    fireEvent.keyDown(window, { key: "Escape" });
    expect(onClose).not.toHaveBeenCalled();
    expect(onSent).not.toHaveBeenCalled();
    expect(screen.getByTestId(togetherTestid.challengeForm)).toBeInTheDocument();

    await act(async () => {
      answer({ status: 200, body: { challengeId: "ch-1", roomCode: "HJK234" } });
      await held;
    });
    await waitFor(() => {
      expect(onSent).toHaveBeenCalledTimes(1);
    });
    expect(onClose).not.toHaveBeenCalled();
  });
});

describe("R2031000 an All random challenge's more cards from", () => {
  it("R2031000 the picker is All random's alone and starts on the device's online pick", async () => {
    window.localStorage.setItem(PLAY_LEAN_SET_KEY, "Classic");
    serveDecks();
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={vi.fn()} />);

    await screen.findByTestId(togetherTestid.challengeDeck);
    expect(screen.queryByTestId(togetherTestid.challengeLean)).toBeNull();
    fireEvent.click(screen.getByTestId(challengeModeTestid("random")));
    const picker = await screen.findByTestId<HTMLSelectElement>(togetherTestid.challengeLean);
    expect(picker.value).toBe("Classic");
    expect(picker.closest("label")).toHaveTextContent(leanLabel());
    fireEvent.click(screen.getByTestId(challengeModeTestid("bo3")));
    expect(screen.queryByTestId(togetherTestid.challengeLean)).toBeNull();
  });

  it("R2031000 with a pick the challenge carries leanSet and the device keeps it; with none it carries no lean", async () => {
    window.localStorage.setItem(CHALLENGE_CHOICE_KEY, JSON.stringify({ mode: "random", deckId: null, trioId: null }));
    const server = serveDecks();
    const sent = vi.fn();
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={sent} />);

    const picker = await screen.findByTestId<HTMLSelectElement>(togetherTestid.challengeLean);
    expect(picker.value).toBe("");
    fireEvent.change(picker, { target: { value: LEAN_NEWEST } });
    expect(readPlayLean()).toBe(LEAN_NEWEST);
    fireEvent.click(screen.getByTestId(togetherTestid.challengeSend));
    await waitFor(() => {
      expect(sent).toHaveBeenCalledTimes(1);
    });
    expect(server.to("POST", "/api/challenges")[0]?.body).toEqual({ mode: "random", leanSet: LEAN_NEWEST, friendId: "f-ann" });
    cleanup();

    // The next challenge opens on the pick; none sends no lean at all.
    const sentAgain = vi.fn();
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={sentAgain} />);
    const again = await screen.findByTestId<HTMLSelectElement>(togetherTestid.challengeLean);
    expect(again.value).toBe(LEAN_NEWEST);
    fireEvent.change(again, { target: { value: "" } });
    fireEvent.click(screen.getByTestId(togetherTestid.challengeSend));
    await waitFor(() => {
      expect(sentAgain).toHaveBeenCalledTimes(1);
    });
    expect(server.to("POST", "/api/challenges")[1]?.body).toEqual({ mode: "random", friendId: "f-ann" });
    expect(readPlayLean()).toBeNull();
  });
});

describe("R6371000 an All random challenge's Format pick", () => {
  it("R6371000 the picker is All random's alone, starts at All sets and the challenge carries no format for it", async () => {
    window.localStorage.setItem(CHALLENGE_CHOICE_KEY, JSON.stringify({ mode: "random", deckId: null, trioId: null }));
    const server = serveDecks();
    const sent = vi.fn();
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={sent} />);
    const format = await screen.findByTestId<HTMLSelectElement>(togetherTestid.challengeFormat);
    expect(format.value).toBe("all");
    fireEvent.click(screen.getByTestId(challengeModeTestid("bo3")));
    expect(screen.queryByTestId(togetherTestid.challengeFormat)).toBeNull();
    fireEvent.click(screen.getByTestId(challengeModeTestid("random")));
    await screen.findByTestId(togetherTestid.challengeFormat);
    fireEvent.click(screen.getByTestId(togetherTestid.challengeSend));
    await waitFor(() => {
      expect(sent).toHaveBeenCalledTimes(1);
    });
    expect(server.to("POST", "/api/challenges")[0]?.body).toEqual({ mode: "random", friendId: "f-ann" });
  });

  it("R6371000 the pick rides the challenge, filters More cards from, drops a lean outside it and is kept", async () => {
    window.localStorage.setItem(CHALLENGE_CHOICE_KEY, JSON.stringify({ mode: "random", deckId: null, trioId: null }));
    window.localStorage.setItem(PLAY_LEAN_SET_KEY, "Stinkyscape");
    const server = serveDecks();
    const sent = vi.fn();
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={sent} />);
    const format = await screen.findByTestId<HTMLSelectElement>(togetherTestid.challengeFormat);
    const lean = await screen.findByTestId<HTMLSelectElement>(togetherTestid.challengeLean);
    expect(lean.value).toBe("Stinkyscape");
    fireEvent.change(format, { target: { value: "core" } });
    expect([...lean.options].map((option) => option.value)).toEqual(["", LEAN_NEWEST, "Core"]);
    expect(lean.value).toBe("");
    expect(window.localStorage.getItem("jackioh.play.format")).toBe("core");
    fireEvent.click(screen.getByTestId(togetherTestid.challengeSend));
    await waitFor(() => {
      expect(sent).toHaveBeenCalledTimes(1);
    });
    expect(server.to("POST", "/api/challenges")[0]?.body).toEqual({ mode: "random", format: "core", friendId: "f-ann" });
    // The lean is kept for All sets.
    expect(readPlayLean()).toBe("Stinkyscape");
    cleanup();

    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={vi.fn()} />);
    expect((await screen.findByTestId<HTMLSelectElement>(togetherTestid.challengeFormat)).value).toBe("core");
  });
});

describe("#6919 a refused challenge send's alert clears on the next pick change", () => {
  function serveRefused(): ReturnType<typeof stubServer> {
    return stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/decks") return { status: 200, body: MANY };
      if (call.method === "POST" && call.path === "/api/challenges") {
        return refusal(409, "busy", "They are already in a game.");
      }
      if (call.method === "POST" && call.path === "/api/daily/challenges") {
        return refusal(409, "not-friends", "You are not friends with them.");
      }
      return undefined;
    });
  }

  it("#6919 a refused live challenge's alert clears when kind, mode, deck, trio, lean or format changes", async () => {
    const server = serveRefused();
    const onSent = vi.fn();
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={onSent} />);

    await screen.findByTestId(togetherTestid.challengeDeck);
    await waitFor(() => {
      expect(screen.getByTestId(togetherTestid.challengeSend)).toBeEnabled();
    });

    let sent = 0;
    const refused = async (): Promise<void> => {
      fireEvent.click(screen.getByTestId(togetherTestid.challengeSend));
      sent += 1;
      expect(await screen.findByTestId(togetherTestid.challengeError)).toHaveTextContent("They are already in a game.");
      expect(server.to("POST", "/api/challenges")).toHaveLength(sent);
    };
    const gone = (): void => {
      expect(screen.queryByTestId(togetherTestid.challengeError)).toBeNull();
      expect(screen.queryByRole("alert")).toBeNull();
      expect(server.to("POST", "/api/challenges")).toHaveLength(sent);
      expect(onSent).not.toHaveBeenCalled();
    };

    await refused();
    fireEvent.change(screen.getByTestId(togetherTestid.challengeDeck), { target: { value: "d-control" } });
    gone();

    await refused();
    fireEvent.click(screen.getByTestId(challengeModeTestid("bo3")));
    gone();

    await refused();
    fireEvent.change(await screen.findByTestId(togetherTestid.challengeTrio), { target: { value: "t-one" } });
    gone();

    await refused();
    fireEvent.click(screen.getByTestId(challengeModeTestid("random")));
    gone();

    await refused();
    fireEvent.change(await screen.findByTestId(togetherTestid.challengeLean), { target: { value: LEAN_NEWEST } });
    gone();

    await refused();
    fireEvent.change(await screen.findByTestId(togetherTestid.challengeFormat), { target: { value: "core" } });
    gone();

    await refused();
    fireEvent.click(screen.getByTestId(challengeKindTestid("daily")));
    gone();
  });

  it("#6919 a refused daily challenge's alert clears when a daily pick changes", async () => {
    const server = serveRefused();
    const onSent = vi.fn();
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={onSent} initialKind="daily" />);

    await screen.findByTestId(dailyTestid.deck);
    await screen.findByTestId(dailyTestid.perMove);
    await waitFor(() => {
      expect(screen.getByTestId(togetherTestid.challengeSend)).toBeEnabled();
    });

    let sent = 0;
    const refused = async (): Promise<void> => {
      fireEvent.click(screen.getByTestId(togetherTestid.challengeSend));
      sent += 1;
      expect(await screen.findByTestId(togetherTestid.challengeError)).toHaveTextContent("You are not friends with them.");
      expect(server.to("POST", "/api/daily/challenges")).toHaveLength(sent);
    };
    const gone = (): void => {
      expect(screen.queryByTestId(togetherTestid.challengeError)).toBeNull();
      expect(server.to("POST", "/api/daily/challenges")).toHaveLength(sent);
      expect(onSent).not.toHaveBeenCalled();
    };

    await refused();
    fireEvent.change(screen.getByTestId(dailyTestid.deck), { target: { value: "d-control" } });
    gone();

    await refused();
    fireEvent.click(screen.getByTestId(dailyModeTestid("random")));
    gone();

    await refused();
    fireEvent.change(await screen.findByTestId(dailyTestid.lean), { target: { value: LEAN_NEWEST } });
    gone();

    await refused();
    fireEvent.change(await screen.findByTestId(dailyTestid.format), { target: { value: "core" } });
    gone();

    await refused();
    const days = dailyConstants().DAILY_TIME_PER_MOVE_DAYS;
    fireEvent.click(screen.getByTestId(dailyPerMoveTestid(days[1] ?? days[0] ?? 0)));
    gone();
  });
});

describe("R9176000 a daily challenge from the friends list is remembered", () => {
  const complete = (id: string) => ({
    id,
    name: `Deck ${id}`,
    cards: Array.from({ length: DECK_SIZE }, (_, index) => `card-${String(index)}`),
    catalogVersion: "v1",
    portrait: null,
    createdAt: 0,
    updatedAt: 0,
  });
  const THREE = { ...MANY, decks: [complete("d-one"), complete("d-two"), complete("d-three")] };

  it("R9176000 a daily challenge sent from the friends list is remembered, mode and deck; a refused one is not", async () => {
    const before = JSON.stringify({ mode: "bo3", deckId: "d-one", trioId: "t-two" });
    window.localStorage.setItem(CHALLENGE_CHOICE_KEY, before);
    let sends = 0;
    const onSent = vi.fn();
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/decks") return { status: 200, body: THREE };
      if (call.method !== "POST" || call.path !== "/api/daily/challenges") return undefined;
      sends += 1;
      return sends === 1 ? refusal(409, "not-friends", "You are not friends with them.") : { status: 201, body: { id: "ch-d" } };
    });
    render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={onSent} initialKind="daily" />);
    const deck = await screen.findByTestId<HTMLSelectElement>(dailyTestid.deck);
    await screen.findByTestId(dailyTestid.perMove);
    fireEvent.change(deck, { target: { value: "d-three" } });
    fireEvent.click(screen.getByTestId(togetherTestid.challengeSend));
    expect(await screen.findByTestId(togetherTestid.challengeError)).toHaveTextContent("You are not friends with them.");
    expect(window.localStorage.getItem(CHALLENGE_CHOICE_KEY)).toBe(before);

    fireEvent.click(screen.getByTestId(togetherTestid.challengeSend));
    await waitFor(() => {
      expect(onSent).toHaveBeenCalledTimes(1);
    });
    expect(readChallengeChoice()).toEqual({ mode: "bo1", deckId: "d-three", trioId: "t-two" });
  });
});
