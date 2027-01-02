// The private lobby screen (R3730000 to R3730006, R4021000, R5801000, R5801001, R8891000, R9417000), against a stubbed server.

import { Profiler } from "react";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { DECK_SIZE } from "@jackioh/engine/config";
import { DEVICE_KEY_PREFIX, GATE_SLOW_NOTICE_SECONDS, LOBBY_START_COUNTDOWN_SECONDS, READY_DECKS } from "@jackioh/server-config";
import { shellTestid } from "../auth/testids.ts";
import { loadFailedTestid } from "../failed/LoadFailed.tsx";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { forgetInvites, noteInvite, useInvites } from "../inbox/invites.ts";
import { API_UNREACHABLE_MESSAGE } from "../net/api.ts";
import { forgetGuest, keepGuest } from "../net/guest.ts";
import { COMPLEXITY_KEY } from "../jlards/complexity.ts";
import { jlardsTestid } from "../jlards/testids.ts";
import { noteJlardsOpen } from "../net/jlardsOpen.ts";
import { readRoomLink } from "../net/roomLink.ts";
import { clearSession } from "../net/session.ts";
import { navTestid } from "../routes/nav.tsx";
import { expectLoadFailed } from "../test/failed.ts";
import { fakeSockets } from "../test/fakeSocket.ts";
import { fakeWorkers } from "../test/fakeWorker.ts";
import { settle } from "../test/settle.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import { SKELETON_DELAY_MS } from "../skeleton/Skeleton.tsx";
import { expectSkeleton } from "../test/skeleton.ts";
import { translatePage } from "../test/translatedPage.ts";
import { at, must, refusal, signIn, stubServer, type Call, type Handler, type Reply, type StubServer } from "../test/stubServer.ts";
import { CHALLENGE_CHOICE_KEY, readChallengeChoice } from "../together/challengeChoice.ts";
import { FRIENDS_POLL_MS } from "../together/config.ts";
import { setSocialSocketFactory } from "../together/socialSocket.ts";
import type { LobbyRead, LobbySeat, LobbyView } from "./api.ts";
import { LOBBY_COUNTDOWN_TICK_MS, LOBBY_POLL_MS } from "./config.ts";
import { COOP_DECK_KEY } from "./coopDeck.ts";
import { holdInviteRefusal, takeInviteRefusal } from "./inviteRefusal.ts";
import { LobbyInviteToast } from "./LobbyInviteToast.tsx";
import { Countdown, LobbyScreen, boardOf } from "./LobbyScreen.tsx";
import { lobbyTestid } from "./testids.ts";

const SLOW = { timeout: 4000 };
const CODE = "K7Q2XM";

const ANA = { profileId: "p-ana", username: "Ana#1", status: "online" as const };
const BO = { profileId: "p-bo", username: "Bo#2", status: "online" as const };

const DECKS = {
  catalogVersion: "v1",
  decks: [{ id: "d-pyre", name: "Pyre Control", cards: [], catalogVersion: "v1", portrait: null, createdAt: 0, updatedAt: 0 }],
  trios: [],
  limits: { decks: 20, trios: 10, nameLength: 40 },
};

const DECKS_WITH_DISTINCT_DEFAULT = {
  ...DECKS,
  decks: [
    { id: "d-starter", name: "Starter Deck", cards: [], catalogVersion: "v1", portrait: null, createdAt: 0, updatedAt: 0 },
    ...DECKS.decks,
  ],
};

function seat(over: Partial<LobbySeat> = {}): LobbySeat {
  return { role: "host", player: ANA, state: "choosing", deck: null, random: false, ...over };
}

function lobby(over: Partial<LobbyView> = {}): LobbyView {
  return {
    kind: "lobby",
    code: CODE,
    settings: { format: "duel", mode: "random" },
    expiresAt: Date.now() + 900_000,
    you: "host",
    yourPick: null,
    seats: [seat(), seat({ role: "guest", player: BO })],
    startedAt: null,
    matchId: null,
    seriesId: null,
    ...over,
  };
}

/** A server whose lobby reads answer `reads` in turn (the last one again), and every write 204. */
function serve(reads: readonly (LobbyRead | Reply)[], special?: Handler): StubServer {
  let read = 0;
  return stubServer((call) => {
    const answer = special?.(call);
    if (answer !== undefined) return answer;
    const { method, path } = call;
    if (method === "GET" && path === `/api/lobbies/${CODE}`) {
      const next = reads[Math.min(read, reads.length - 1)];
      read += 1;
      if (next !== undefined && "status" in next) return next;
      return { status: 200, body: next };
    }
    if (method === "POST" && path.startsWith(`/api/lobbies/${CODE}/`)) return { status: 204 };
    if (method === "GET" && path === "/api/decks") return { status: 200, body: DECKS };
    if (method === "GET" && path === "/api/social") return { status: 200, body: { incoming: [], outgoing: [], unread: {} } };
    if (method === "GET" && path === "/api/friends") {
      return { status: 200, body: { friends: [], incoming: [], outgoing: [], blocked: [] } };
    }
    return undefined;
  });
}

function show(): void {
  render(<LobbyScreen token="tok-lobby" code={CODE} />);
}

beforeEach(() => {
  signIn("tok-lobby");
  at(`/lobby/${CODE}`);
});

afterEach(() => {
  cleanup();
  resetLocaleForTests();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  window.sessionStorage.clear();
  window.localStorage.removeItem(COOP_DECK_KEY);
  window.localStorage.removeItem(CHALLENGE_CHOICE_KEY);
});

describe("the lobby screen", () => {
  it("R3730003 the host's settings are a control, and a guest reads them as text", async () => {
    const hosting = serve([lobby()]);
    show();
    const control = await screen.findByTestId(lobbyTestid.settings, undefined, SLOW);
    expect(control.tagName).toBe("SELECT");
    fireEvent.change(control, { target: { value: "bo1" } });
    await waitFor(() => {
      expect(hosting.to("POST", `/api/lobbies/${CODE}/settings`)[0]?.body).toEqual({ mode: "bo1" });
    }, SLOW);
    cleanup();

    const server = serve([lobby({ you: "guest" })]);
    show();
    const text = await screen.findByTestId(lobbyTestid.settings, undefined, SLOW);
    expect(text.tagName).toBe("OUTPUT");
    expect(text).toHaveTextContent("All random");
    expect(screen.queryByTestId(lobbyTestid.start)).toBeNull();
    expect(server.to("POST", `/api/lobbies/${CODE}/settings`)).toHaveLength(0);
  });

  it("R10222006 a seat's portrait is the first character of the name, an emoji whole", async () => {
    const family = "\u{1F468}\u200D\u{1F469}\u200D\u{1F467}";
    const guest = seat({ role: "guest", player: { ...BO, username: `${family} Bo @bo` } });
    serve([lobby({ seats: [seat(), guest] })]);
    show();
    await screen.findByTestId(lobbyTestid.settings, undefined, SLOW);
    const portraits = [...document.querySelectorAll(".lobby-seat__portrait")].map((portrait) => portrait.textContent);
    expect(portraits).toEqual(["A", family]);
  });

  it("R3730001 Ready sends the pick shown first when the server holds none, then Ready", async () => {
    const server = serve([lobby()]);
    show();
    fireEvent.click(await screen.findByTestId(lobbyTestid.ready, undefined, SLOW));
    await waitFor(() => {
      expect(server.to("POST", `/api/lobbies/${CODE}/ready`)).toHaveLength(1);
    }, SLOW);
    const picks = server.to("POST", `/api/lobbies/${CODE}/pick`);
    expect(picks).toHaveLength(1);
    expect(picks[0]?.body).toMatchObject({ mode: "random" });
    expect(server.to("POST", `/api/lobbies/${CODE}/ready`)[0]?.body).toEqual({ ready: true });
    const order = server.calls.filter((call) => call.method === "POST").map((call) => call.path);
    expect(order).toEqual([`/api/lobbies/${CODE}/pick`, `/api/lobbies/${CODE}/ready`]);
  });

  it("R3954000 Leave, Ready and Start sit in one action bar, Ready between them", async () => {
    serve([lobby({ settings: { format: "duel", mode: "random" } })]);
    show();
    const ready = await screen.findByTestId(lobbyTestid.ready, undefined, SLOW);
    const bar = ready.closest(".lobby__actions");
    expect(bar).not.toBeNull();
    const inBar = within(bar as HTMLElement);
    const leave = inBar.getByTestId(lobbyTestid.leave);
    const start = inBar.getByTestId(lobbyTestid.start);
    expect(leave.compareDocumentPosition(ready) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(ready.compareDocumentPosition(start) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("R2031000 R3730001 a random deck offers More cards from beside it, and the pick sent carries it", async () => {
    const server = serve([lobby({ settings: { format: "coop", difficulty: "easy" }, yourPick: { mode: "random" } })]);
    show();
    const lean = await screen.findByTestId(lobbyTestid.lean, undefined, SLOW);
    const pick = [...(lean as HTMLSelectElement).options].map((option) => option.value).find((value) => value === "newest");
    expect(pick).toBe("newest");
    fireEvent.change(lean, { target: { value: "newest" } });
    await waitFor(() => {
      expect(server.to("POST", `/api/lobbies/${CODE}/pick`)[0]?.body).toEqual({ random: true, leanSet: "newest" });
    }, SLOW);
  });

  it("R767 R3730006 Copy link shares the lobby's own link", async () => {
    serve([lobby()]);
    const writeText = vi.fn(() => Promise.resolve());
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    show();
    fireEvent.click(await screen.findByTestId(lobbyTestid.copyLink, undefined, SLOW));
    await waitFor(() => {
      expect(writeText).toHaveBeenCalledWith(`${window.location.origin}/lobby/${CODE}`);
    }, SLOW);
    Reflect.deleteProperty(navigator, "clipboard");
  });

  it("a refused Copy link names the failure in the copy note", async () => {
    serve([lobby()]);
    Reflect.deleteProperty(navigator, "share");
    const writeText = vi.fn(() => Promise.reject(new Error("denied")));
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    try {
      show();
      fireEvent.click(await screen.findByTestId(lobbyTestid.copyLink, undefined, SLOW));
      expect(await screen.findByTestId(lobbyTestid.copyNote, undefined, SLOW)).toHaveTextContent("denied");
      expect(screen.queryByText("Copied.")).toBeNull();
      expect(screen.queryByText("Link shared.")).toBeNull();
      expect(writeText).toHaveBeenCalledWith(`${window.location.origin}/lobby/${CODE}`);
    } finally {
      Reflect.deleteProperty(navigator, "clipboard");
    }
  });

  /** A lobby whose Copy link has just been refused, with `writeText` on the clipboard for the Copy. */
  async function refusedLink(writeText: (text: string) => Promise<void>): Promise<void> {
    serve([lobby()]);
    Reflect.deleteProperty(navigator, "share");
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    show();
    fireEvent.click(await screen.findByTestId(lobbyTestid.copyLink, undefined, SLOW));
    expect(await screen.findByTestId(lobbyTestid.copyNote, undefined, SLOW)).toHaveTextContent("denied");
  }

  it("#8814 a successful Copy after a failed Copy link says Copied. and drops the error", async () => {
    const writeText = vi.fn(async (_text: string): Promise<void> => {}).mockRejectedValueOnce(new Error("denied"));
    try {
      await refusedLink(writeText);
      fireEvent.click(screen.getByTestId(lobbyTestid.copyCode));
      expect(await screen.findByText("Copied.", undefined, SLOW)).toBeInTheDocument();
      expect(screen.queryByTestId(lobbyTestid.copyNote)).toBeNull();
      expect(writeText).toHaveBeenLastCalledWith(CODE);
    } finally {
      Reflect.deleteProperty(navigator, "clipboard");
    }
  });

  it("#8814 a refused Copy says nothing and leaves the link's error", async () => {
    const writeText = vi.fn((_text: string): Promise<void> => Promise.reject(new Error("denied")));
    try {
      await refusedLink(writeText);
      fireEvent.click(screen.getByTestId(lobbyTestid.copyCode));
      await settle();
      expect(writeText).toHaveBeenLastCalledWith(CODE);
      expect(screen.getByTestId(lobbyTestid.copyNote)).toHaveTextContent("denied");
      expect(screen.queryByText("Copied.")).toBeNull();
    } finally {
      Reflect.deleteProperty(navigator, "clipboard");
    }
  });

  it("dismissing the share sheet stays silent", async () => {
    vi.useFakeTimers();
    serve([lobby()]);
    const share = vi.fn(() => Promise.reject(new DOMException("dismissed", "AbortError")));
    const writeText = vi.fn(() => Promise.resolve());
    Object.defineProperty(navigator, "share", { configurable: true, value: share });
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    try {
      show();
      await settle({ advance: 0 });
      fireEvent.click(screen.getByTestId(lobbyTestid.copyLink));
      // The share's rejection is pure microtasks, so one settle runs the handler past its silence branch.
      await settle({ advance: 0 });
      expect(share).toHaveBeenCalledTimes(1);
      expect(writeText).not.toHaveBeenCalled();
      expect(screen.queryByTestId(lobbyTestid.copyNote)).toBeNull();
      expect(screen.queryByText("Copied.")).toBeNull();
      expect(screen.queryByText("Link shared.")).toBeNull();
    } finally {
      Reflect.deleteProperty(navigator, "share");
      Reflect.deleteProperty(navigator, "clipboard");
    }
  });

  it("a refused Copy with no link error says the worded note", async () => {
    serve([lobby()]);
    const writeText = vi.fn(() => Promise.reject(new Error("denied")));
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    try {
      show();
      fireEvent.click(await screen.findByTestId(lobbyTestid.copyCode, undefined, SLOW));
      expect(await screen.findByTestId(lobbyTestid.copyNote, undefined, SLOW)).toHaveTextContent(
        "Copying the code didn't work. Copy it by hand.",
      );
      expect(window.getSelection()?.toString()).toBe(CODE);
      expect(screen.queryByText("Copied.")).toBeNull();
      expect(screen.queryByText("Link shared.")).toBeNull();
      expect(writeText).toHaveBeenCalledWith(CODE);
    } finally {
      Reflect.deleteProperty(navigator, "clipboard");
    }
  });

  it("a Copy with no clipboard selects the visible code", async () => {
    serve([lobby()]);
    Reflect.deleteProperty(navigator, "clipboard");
    try {
      show();
      fireEvent.click(await screen.findByTestId(lobbyTestid.copyCode, undefined, SLOW));
      expect(await screen.findByTestId(lobbyTestid.copyNote, undefined, SLOW)).toHaveTextContent(
        "Copying the code didn't work. Copy it by hand.",
      );
      expect(window.getSelection()?.toString()).toBe(CODE);
      expect(screen.queryByText("Copied.")).toBeNull();
    } finally {
      Reflect.deleteProperty(navigator, "clipboard");
    }
  });

  it("a Copy link with no share sheet and no clipboard says the translated notice", async () => {
    const cases = [
      { locale: "zh-CN" as const, notice: "无法分享或复制链接，请手动复制链接。" },
      { locale: "es" as const, notice: "No se puede compartir ni copiar el enlace. Cópialo a mano." },
    ];
    for (const { locale, notice } of cases) {
      await setLocale(locale);
      serve([lobby()]);
      Reflect.deleteProperty(navigator, "share");
      Reflect.deleteProperty(navigator, "clipboard");
      try {
        show();
        fireEvent.click(await screen.findByTestId(lobbyTestid.copyLink, undefined, SLOW));
        const note = await screen.findByTestId(lobbyTestid.copyNote, undefined, SLOW);
        expect(note).toHaveTextContent(notice);
        expect(note.textContent).not.toMatch(/typeerror/i);
        expect(screen.queryByText("Copied.")).toBeNull();
        expect(screen.queryByText("Link shared.")).toBeNull();
      } finally {
        cleanup();
        resetLocaleForTests();
        Reflect.deleteProperty(navigator, "share");
        Reflect.deleteProperty(navigator, "clipboard");
      }
    }
  });

  it("#10128 a refused Copy follows a later language switch", async () => {
    serve([lobby()]);
    const writeText = vi.fn(() => Promise.reject(new Error("denied")));
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    try {
      show();
      fireEvent.click(await screen.findByTestId(lobbyTestid.copyCode, undefined, SLOW));
      expect(await screen.findByTestId(lobbyTestid.copyNote, undefined, SLOW)).toHaveTextContent(
        "Copying the code didn't work. Copy it by hand.",
      );
      await setLocale("zh-CN");
      expect(screen.getByTestId(lobbyTestid.copyNote)).toHaveTextContent("复制代码失败，请手动复制。");
    } finally {
      Reflect.deleteProperty(navigator, "clipboard");
    }
  });

  it("a shared or copied link still says Link shared. / Copied.", async () => {
    serve([lobby()]);
    const share = vi.fn(() => Promise.resolve());
    Object.defineProperty(navigator, "share", { configurable: true, value: share });
    try {
      show();
      fireEvent.click(await screen.findByTestId(lobbyTestid.copyLink, undefined, SLOW));
      expect(await screen.findByText("Link shared.", undefined, SLOW)).toBeInTheDocument();
      expect(screen.queryByTestId(lobbyTestid.copyNote)).toBeNull();
    } finally {
      Reflect.deleteProperty(navigator, "share");
    }
    cleanup();

    serve([lobby()]);
    Reflect.deleteProperty(navigator, "share");
    const writeText = vi.fn(() => Promise.resolve());
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    try {
      show();
      fireEvent.click(await screen.findByTestId(lobbyTestid.copyLink, undefined, SLOW));
      expect(await screen.findByText("Copied.", undefined, SLOW)).toBeInTheDocument();
      expect(screen.queryByTestId(lobbyTestid.copyNote)).toBeNull();
      expect(writeText).toHaveBeenCalledWith(`${window.location.origin}/lobby/${CODE}`);
    } finally {
      Reflect.deleteProperty(navigator, "clipboard");
    }
  });

  it("R3730002 the Start lights only when every seat is ready, and a started lobby counts down to its board", async () => {
    serve([lobby({ seats: [seat({ state: "ready" }), seat({ role: "guest", player: BO, state: "chosen" })] })]);
    show();
    expect(await screen.findByTestId(lobbyTestid.start, undefined, SLOW)).toBeDisabled();
    cleanup();

    serve([lobby({ seats: [seat({ state: "ready" }), seat({ role: "guest", player: BO, state: "ready" })] })]);
    show();
    await waitFor(() => {
      expect(screen.getByTestId(lobbyTestid.start)).toBeEnabled();
    }, SLOW);
    cleanup();

    vi.useFakeTimers({ shouldAdvanceTime: true });
    const started = lobby({ you: "guest", startedAt: Date.now(), matchId: "m-1", seats: [seat({ state: "ready" }), seat({ role: "guest", player: BO, state: "ready" })] });
    serve([started]);
    show();
    const countdown = await screen.findByTestId(lobbyTestid.countdown, undefined, SLOW);
    expect(countdown).toHaveTextContent("The game starts in 3 seconds…");
    expect(window.location.pathname).toBe(`/lobby/${CODE}`);
    const entries = window.history.length;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000);
    });
    expect(countdown).toHaveTextContent("The game starts in 2 seconds…");
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000);
    });
    expect(countdown).toHaveTextContent("The game starts in 1 second…");
    expect(countdown.textContent).not.toContain("in 0…");
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000 + 500);
    });
    expect(window.location.pathname).toBe("/match/m-1");
    // The board replaces the lobby's entry, so Back does not land on a lobby that counts down again.
    expect(window.history.length).toBe(entries);
    cleanup();

    // At zero the board is known at once, so "Starting…" is only observable on a started lobby with no board yet.
    serve([lobby({ startedAt: Date.now(), matchId: null, seats: [seat({ state: "ready" }), seat({ role: "guest", player: BO, state: "ready" })] })]);
    show();
    expect(await screen.findByTestId(lobbyTestid.countdown, undefined, SLOW)).toHaveTextContent("Starting…");
  });

  describe("the lobby countdown's repaint pace", () => {
    const NOW = 1_700_000_000_000;
    /** Finer than the pace, so no tick shares a step with another. */
    const STEP_MS = 250;

    /** A started lobby, with no board yet when `matchId` is null so the countdown runs out without navigating away. */
    function started(matchId: string | null = null): LobbyView {
      return lobby({
        startedAt: NOW,
        matchId,
        seats: [seat({ state: "ready" }), seat({ role: "guest", player: BO, state: "ready" })],
      });
    }

    /** Fake time in small steps, each its own `act`: one `act` would batch every tick into a single commit. */
    function advance(ms: number): void {
      for (let spent = 0; spent < ms; spent += STEP_MS) {
        act(() => {
          vi.advanceTimersByTime(STEP_MS);
        });
      }
    }

    function pace(): void {
      vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"] });
      vi.setSystemTime(NOW);
    }

    it("the lobby countdown repaints once a second", () => {
      pace();
      let commits = 0;
      render(
        <Profiler id="lobby-countdown" onRender={() => (commits += 1)}>
          <Countdown view={started()} />
        </Profiler>,
      );
      const settled = commits;
      advance(10 * 1_000);
      // One commit per countdown second at a 1 s pace, then silence: the 3 s countdown ticks 3 times.
      expect(commits - settled).toBe(LOBBY_START_COUNTDOWN_SECONDS * (1_000 / LOBBY_COUNTDOWN_TICK_MS));
      expect(commits - settled).toBeLessThanOrEqual(10);
    });

    it("each repaint shows the whole seconds left, then nothing after zero", () => {
      pace();
      let commits = 0;
      render(
        <Profiler id="lobby-countdown" onRender={() => (commits += 1)}>
          <Countdown view={started("m-1")} />
        </Profiler>,
      );
      const countdown = screen.getByTestId(lobbyTestid.countdown);
      expect(countdown).toHaveTextContent("The game starts in 3 seconds…");
      advance(1_000);
      expect(countdown).toHaveTextContent("The game starts in 2 seconds…");
      advance(1_000);
      expect(countdown).toHaveTextContent("The game starts in 1 second…");
      expect(countdown.textContent).not.toContain("in 0…");
      advance(1_000);
      expect(countdown).toHaveTextContent("Starting…");
      const atZero = commits;
      advance(9_000);
      expect(commits).toBe(atZero);
    });
  });

  it("R3730004 neither member can Leave a started lobby while it counts down", async () => {
    for (const you of ["host", "guest"] as const) {
      serve([lobby({ you, startedAt: Date.now(), matchId: "m-1", seats: [seat({ state: "ready" }), seat({ role: "guest", player: BO, state: "ready" })] })]);
      show();
      await screen.findByTestId(lobbyTestid.countdown, undefined, SLOW);
      expect(screen.getByTestId(lobbyTestid.leave)).toBeDisabled();
      cleanup();
    }
  });

  it("R3730000 the lobby reads itself again while the social socket is down", async () => {
    const server = serve([lobby({ seats: [seat(), seat({ role: "guest", player: null })] }), lobby()]);
    show();
    expect(await screen.findByTestId(lobbyTestid.invite, undefined, SLOW)).toBeInTheDocument();
    await waitFor(
      () => {
        expect(screen.queryByTestId(lobbyTestid.invite)).toBeNull();
      },
      { timeout: LOBBY_POLL_MS * 2 },
    );
    expect(server.to("GET", `/api/lobbies/${CODE}`).length).toBeGreaterThanOrEqual(2);
    const seats = screen.getAllByTestId(lobbyTestid.seat);
    expect(within(seats[1] ?? document.body).getByText("Bo#2")).toBeInTheDocument();
  }, LOBBY_POLL_MS * 4);

  it("R3730000 the lobby reads once when the social socket comes up, for what changed before it held one", async () => {
    const fake = fakeSockets();
    setSocialSocketFactory(fake.factory);
    try {
      vi.useFakeTimers();
      const server = serve([lobby({ seats: [seat(), seat({ role: "guest", player: null })] }), lobby()]);
      const reads = (): number => server.to("GET", `/api/lobbies/${CODE}`).length;
      show();
      await settle({ advance: 0 });
      expect(screen.getByTestId(lobbyTestid.invite)).toBeInTheDocument();
      expect(reads()).toBe(1);
      // The guest entered while the tab held no socket: the server pushed it to nobody.
      const socket = must(fake.sockets.at(-1), "the tab's social socket");
      socket.open();
      socket.deliver({ type: "social", incoming: [], outgoing: [], unread: {} });
      await settle({ advance: 0 });
      expect(reads(), "the socket came up: one read, with no push and no poll").toBe(2);
      expect(screen.queryByTestId(lobbyTestid.invite)).toBeNull();
      const seats = screen.getAllByTestId(lobbyTestid.seat);
      expect(within(seats[1] ?? document.body).getByText("Bo#2")).toBeInTheDocument();
      await settle({ advance: LOBBY_POLL_MS * 2 });
      expect(reads(), "live, the lobby sends no poll").toBe(2);
    } finally {
      setSocialSocketFactory(null);
    }
  });

  // #6015 (spec 54 failed four staging runs): the host's read for the guest's pick was still out when the
  // push for the Ready came, joined it (R3206000's sharing), and the screen showed "Deck chosen" for good.
  it("R6015000 a push while a read of the lobby is out reads it again, never joining the read sent before the push", async () => {
    const fake = fakeSockets();
    setSocialSocketFactory(fake.factory);
    try {
      vi.useFakeTimers();
      const guest = (state: LobbySeat["state"]): LobbyView =>
        lobby({ seats: [seat({ state: "ready", random: true }), seat({ role: "guest", player: BO, state, random: state !== "choosing" })] });
      // The pick's read is answered only when the test says, as a slow one is.
      let answerPickRead: (reply: Reply) => void = () => undefined;
      let reads = 0;
      const server = serve([], (call) => {
        if (call.method !== "GET" || call.path !== `/api/lobbies/${CODE}`) return undefined;
        reads += 1;
        if (reads <= 2) return { status: 200, body: guest("choosing") };
        if (reads === 3) {
          return new Promise<Reply>((resolve) => {
            answerPickRead = resolve;
          });
        }
        return { status: 200, body: guest("ready") };
      });
      const guestSeat = (): HTMLElement => must(screen.getAllByTestId(lobbyTestid.seat)[1], "the guest's seat");
      show();
      await settle({ advance: 0 });
      const socket = must(fake.sockets.at(-1), "the tab's social socket");
      socket.open();
      socket.deliver({ type: "social", incoming: [], outgoing: [], unread: {} });
      await settle({ advance: 0 });
      expect(reads, "the first read, and the one as the socket came up").toBe(2);
      expect(guestSeat()).toHaveAttribute("data-state", "choosing");

      // The guest picks: the push's read goes out, and the server answers it from before the Ready.
      socket.deliver({ type: "lobby", code: CODE });
      await settle({ advance: 0 });
      expect(reads).toBe(3);
      // The guest readies while that read is still out.
      socket.deliver({ type: "lobby", code: CODE });
      await settle({ advance: 0 });
      expect(reads, "the Ready's push sends a read of its own").toBe(4);
      expect(guestSeat()).toHaveAttribute("data-state", "ready");
      answerPickRead({ status: 200, body: guest("chosen") });
      await settle({ advance: 0 });
      expect(guestSeat()).toHaveAttribute("data-state", "ready");
      expect(server.to("GET", `/api/lobbies/${CODE}`)).toHaveLength(4);
      await settle({ advance: LOBBY_POLL_MS * 2 });
      expect(reads, "live, the lobby sends no poll").toBe(4);
    } finally {
      setSocialSocketFactory(null);
    }
  });

  it("R4021000 a failed re-read keeps the lobby, its pick and its Leave, and reads again within LOBBY_POLL_MS while live", async () => {
    const fake = fakeSockets();
    setSocialSocketFactory(fake.factory);
    try {
      vi.useFakeTimers();
      const empty = lobby({ settings: { format: "duel", mode: "bo1" }, seats: [seat(), seat({ role: "guest", player: null })] });
      const server = serve(
        [empty, empty, refusal(500, "busy", "the lobby is busy"), lobby({ settings: { format: "duel", mode: "bo1" } })],
        (call) =>
          call.method === "GET" && call.path === "/api/decks"
            ? { status: 200, body: DECKS_WITH_DISTINCT_DEFAULT }
            : undefined,
      );
      const reads = (): number => server.to("GET", `/api/lobbies/${CODE}`).length;
      show();
      await settle({ advance: 0 });
      expect(reads()).toBe(1);
      const socket = must(fake.sockets.at(-1), "the tab's social socket");
      socket.open();
      socket.deliver({ type: "social", incoming: [], outgoing: [], unread: {} });
      await settle({ advance: 0 });
      expect(reads(), "the socket came up: one read").toBe(2);
      const picker = screen.getByTestId<HTMLSelectElement>(lobbyTestid.deckSelect);
      expect(picker.value).toBe("d-starter");
      fireEvent.change(picker, { target: { value: "d-pyre" } });
      // The push's read fails while the socket is live: the lobby on screen stays.
      socket.deliver({ type: "lobby", code: CODE });
      await settle({ advance: 0 });
      expect(server.to("POST", `/api/lobbies/${CODE}/pick`)).toHaveLength(1);
      expect(screen.getByTestId(lobbyTestid.leave)).toBeInTheDocument();
      expect(screen.getByTestId<HTMLSelectElement>(lobbyTestid.deckSelect).value).toBe("d-pyre");
      expect(screen.queryByText("The lobby didn't load.")).toBeNull();
      const before = reads();
      await settle({ advance: LOBBY_POLL_MS });
      expect(reads(), "the failed re-read retries once within LOBBY_POLL_MS while live").toBe(before + 1);
      const seats = screen.getAllByTestId(lobbyTestid.seat);
      expect(within(seats[1] ?? document.body).getByText("Bo#2")).toBeInTheDocument();
    } finally {
      setSocialSocketFactory(null);
    }
  });

  it("R4021000 an action's refusal survives a failed re-read", async () => {
    const fake = fakeSockets();
    setSocialSocketFactory(fake.factory);
    try {
      vi.useFakeTimers();
      serve([lobby(), refusal(500, "busy", "the lobby is busy"), lobby()], (call) =>
        call.method === "POST" && call.path === `/api/lobbies/${CODE}/settings`
          ? refusal(409, "busy", "the lobby is busy")
          : undefined,
      );
      show();
      await settle({ advance: 0 });
      fireEvent.change(screen.getByTestId(lobbyTestid.settings), { target: { value: "bo1" } });
      await settle({ advance: 0 });
      expect(screen.getByTestId(lobbyTestid.error)).toHaveTextContent("the lobby is busy");
      const socket = must(fake.sockets.at(-1), "the tab's social socket");
      socket.deliver({ type: "lobby", code: CODE });
      await settle({ advance: 0 });
      expect(screen.getByTestId(lobbyTestid.error)).toHaveTextContent("the lobby is busy");
      expect(screen.queryByText("The lobby didn't load.")).toBeNull();
      expect(screen.getByTestId(lobbyTestid.leave)).toBeInTheDocument();
    } finally {
      setSocialSocketFactory(null);
    }
  });

  it("R3730004 R4021000 a 404 re-read closes the lobby", async () => {
    const fake = fakeSockets();
    setSocialSocketFactory(fake.factory);
    try {
      vi.useFakeTimers();
      serve([lobby(), { status: 404, body: { error: { code: "not_found", message: "gone" } } }]);
      show();
      await settle({ advance: 0 });
      expect(screen.getByTestId(lobbyTestid.leave)).toBeInTheDocument();
      const socket = must(fake.sockets.at(-1), "the tab's social socket");
      socket.open();
      socket.deliver({ type: "social", incoming: [], outgoing: [], unread: {} });
      socket.deliver({ type: "lobby", code: CODE });
      await settle({ advance: 0 });
      expect(screen.getByTestId(lobbyTestid.closed)).toHaveTextContent("This lobby is closed.");
    } finally {
      setSocialSocketFactory(null);
    }
  });

  it("R3205000 R3730002 the lobby's own reads keep running while the tab is hidden", async () => {
    Object.defineProperty(document, "visibilityState", { configurable: true, get: () => "hidden" });
    try {
      const server = serve([lobby()]);
      show();
      expect(await screen.findByTestId(lobbyTestid.leave, undefined, SLOW)).toBeInTheDocument();
      await waitFor(
        () => {
          expect(server.to("GET", `/api/lobbies/${CODE}`).length).toBeGreaterThanOrEqual(2);
        },
        { timeout: LOBBY_POLL_MS * 2 },
      );
    } finally {
      Reflect.deleteProperty(document, "visibilityState");
    }
  }, LOBBY_POLL_MS * 4);

  it("R8986000 the lobby reads on the worker's ticks while the page's timers are held", async () => {
    // The page's interval is faked and never advanced: a long-hidden tab's, as good as stopped.
    vi.useFakeTimers();
    const made = fakeWorkers();
    setVisibility("hidden");
    try {
      const server = serve([lobby()]);
      show();
      await settle({ advance: 0 });
      expect(screen.getByTestId(lobbyTestid.leave)).toBeInTheDocument();
      const worker = must(made[0], "the lobby's worker");
      expect([...worker.waits().values()]).toEqual([LOBBY_POLL_MS]);

      const reads = (): number => server.to("GET", `/api/lobbies/${CODE}`).length;
      const before = reads();
      for (let tick = 1; tick <= 3; tick += 1) {
        act(() => {
          worker.tick();
        });
        await settle({ advance: 0 });
        expect(reads()).toBe(before + tick);
      }
      // An answered read does not restart the wait, so its pace does not move.
      expect(worker.posted).toHaveLength(1);

      cleanup();
      expect(worker.terminated, "no wait, no worker").toBe(true);
      expect(made).toHaveLength(1);
    } finally {
      cleanup();
      resetVisibility();
    }
  });

  it("R8986000 a lobby that reads closed stops its ticks, and one that failed to load keeps them", async () => {
    vi.useFakeTimers();
    const made = fakeWorkers();
    try {
      serve([{ status: 404, body: { error: { code: "not_found", message: "that lobby isn't open" } } }]);
      show();
      await settle({ advance: 0 });
      expect(screen.getByTestId(lobbyTestid.closed)).toBeInTheDocument();
      // The wait began with the screen, and the closed read ended it and its worker.
      const ended = must(made[0], "the worker of the wait while loading");
      expect(ended.terminated).toBe(true);
      expect(ended.waits().size).toBe(0);
      expect(made).toHaveLength(1);
      cleanup();

      serve([{ status: 500, body: { error: { code: "internal", message: "broke" } } }]);
      show();
      await settle({ advance: 0 });
      expect(screen.getByTestId(lobbyTestid.error)).toBeInTheDocument();
      const kept = must(made[1], "the failed lobby's worker");
      expect(kept.terminated).toBe(false);
      expect([...kept.waits().values()]).toEqual([LOBBY_POLL_MS]);
    } finally {
      cleanup();
    }
  });

  it("R3730004 a closed lobby says so, and a member who reads it as a visitor was removed", async () => {
    serve([{ status: 404, body: { error: { code: "not_found", message: "that lobby isn't open" } } }]);
    show();
    expect(await screen.findByTestId(lobbyTestid.closed, undefined, SLOW)).toHaveTextContent("This lobby is closed.");
    cleanup();

    serve([lobby({ you: "guest" }), lobby({ you: null, seats: [seat(), seat({ role: "guest", player: null })] })]);
    show();
    fireEvent.click(await screen.findByTestId(lobbyTestid.leave, undefined, SLOW));
    expect(await screen.findByTestId(lobbyTestid.removed, undefined, SLOW)).toHaveTextContent("You were removed from this lobby.");
    expect(screen.getByTestId(lobbyTestid.enter)).toBeInTheDocument();
  });

  it("R9058000 a closed lobby offers Back to Play", async () => {
    serve([{ status: 404, body: { error: { code: "not_found", message: "that lobby isn't open" } } }]);
    show();
    const closed = await screen.findByTestId(lobbyTestid.closed, undefined, SLOW);
    expect(within(closed).getByRole("link", { name: "Back to Play" })).toHaveAttribute("href", "/play");
  });

  it("R3730006 a read that cannot reach the server says so, and the poll's next answered read brings the lobby back", async () => {
    serve([lobby()]);
    const answered = globalThis.fetch;
    let reachable = false;
    vi.stubGlobal("fetch", (input: RequestInfo | URL, init?: RequestInit) =>
      reachable ? answered(input, init) : Promise.reject(new TypeError("Failed to fetch")),
    );
    show();
    const alert = await screen.findByTestId(lobbyTestid.error, undefined, SLOW);
    expect(alert).toHaveTextContent(API_UNREACHABLE_MESSAGE);
    expect(screen.queryByTestId(lobbyTestid.leave)).toBeNull();
    reachable = true;
    // The social socket is down, so the lobby's own poll reads it again (R3730000).
    expect(await screen.findByTestId(lobbyTestid.leave, undefined, { timeout: LOBBY_POLL_MS * 2 })).toBeInTheDocument();
    expect(screen.queryByTestId(lobbyTestid.error)).toBeNull();
  }, LOBBY_POLL_MS * 4);

  it("R3730006 with no lobby under the code, the classic room joins at once", async () => {
    const server = serve([{ kind: "room", code: CODE, mode: "random", host: { profileId: "p-ana", username: "Ana#1" } }], (call) =>
      call.method === "POST" && call.path === `/api/rooms/${CODE}/join`
        ? { status: 200, body: { matchId: "m-7", seriesId: null, code: CODE, seat: "p2", mode: "random" } }
        : undefined,
    );
    show();
    const card = await screen.findByTestId(lobbyTestid.joinCard, undefined, SLOW);
    expect(card).toHaveTextContent("Ana#1");
    fireEvent.click(within(card).getByTestId(lobbyTestid.joinRoom));
    await waitFor(() => {
      expect(window.location.pathname).toBe("/match/m-7");
    }, SLOW);
    expect(server.to("POST", `/api/rooms/${CODE}/join`)[0]?.body).toMatchObject({ mode: "random" });
  });

  it("R2094000 R3730006 a co-op lobby starts on the device's last co-op pick, and a pick made is remembered", async () => {
    window.localStorage.setItem(COOP_DECK_KEY, "random");
    const server = serve([lobby({ settings: { format: "coop", difficulty: "easy" } })]);
    show();
    const picker = await screen.findByTestId<HTMLSelectElement>(lobbyTestid.deckSelect, undefined, SLOW);
    await waitFor(() => {
      expect(picker).toBeEnabled();
    }, SLOW);
    expect(picker.value).toBe("random");
    fireEvent.change(picker, { target: { value: "d-pyre" } });
    await waitFor(() => {
      expect(server.to("POST", `/api/lobbies/${CODE}/pick`)[0]?.body).toEqual({ deckId: "d-pyre" });
    }, SLOW);
    expect(window.localStorage.getItem(COOP_DECK_KEY)).toBe("d-pyre");
    cleanup();

    window.localStorage.setItem(COOP_DECK_KEY, "d-gone");
    serve([lobby({ settings: { format: "coop", difficulty: "easy" } })]);
    show();
    await waitFor(() => {
      expect(screen.getByTestId<HTMLSelectElement>(lobbyTestid.deckSelect).value).toBe("d-pyre");
    }, SLOW);
  });

  it("R2094000 R3730006 a classic co-op room's join card starts on the remembered deck, and remembers the pick it joins with", async () => {
    window.localStorage.setItem(COOP_DECK_KEY, "d-pyre");
    const server = serve([{ kind: "coopRoom", code: CODE, difficulty: "easy", host: { profileId: "p-ana", username: "Ana#1" } }], (call) =>
      call.method === "POST" && call.path === `/api/duos/rooms/${CODE}/join` ? { status: 200, body: { matchId: "m-9" } } : undefined,
    );
    show();
    const card = await screen.findByTestId(lobbyTestid.joinCard, undefined, SLOW);
    const picker = within(card).getByTestId<HTMLSelectElement>(lobbyTestid.deckSelect);
    await waitFor(() => {
      expect(picker.value).toBe("d-pyre");
    }, SLOW);
    fireEvent.change(picker, { target: { value: "random" } });
    expect(picker.value).toBe("random");
    fireEvent.click(within(card).getByTestId(lobbyTestid.joinRoom));
    await waitFor(() => {
      expect(window.location.pathname).toBe("/duos/m-9");
    }, SLOW);
    expect(server.to("POST", `/api/duos/rooms/${CODE}/join`)[0]?.body).toMatchObject({ random: true });
    expect(window.localStorage.getItem(COOP_DECK_KEY)).toBe("random");
  });

  describe("R3730006 a refused join's alert lasts until the next pick or Join", () => {
    const FULL = "This room is full.";
    const roomJoin = `/api/rooms/${CODE}/join`;
    /** A classic room of `mode` whose first join is refused; a later one joins `m-8` when `thenJoins`. */
    function refusedRoom(mode: "bo1" | "bo3" | "random", thenJoins = false, decks: object = DECKS_WITH_DISTINCT_DEFAULT): StubServer {
      let joins = 0;
      return serve([{ kind: "room", code: CODE, mode, host: { profileId: "p-ana", username: "Ana#1" } }], (call) => {
        if (call.method === "GET" && call.path === "/api/decks") return { status: 200, body: decks };
        if (call.method !== "POST" || call.path !== roomJoin) return undefined;
        joins += 1;
        return joins > 1 && thenJoins
          ? { status: 200, body: { matchId: "m-8", seriesId: null, code: CODE, seat: "p2", mode } }
          : refusal(409, "full", FULL);
      });
    }
    async function refuseOnce(server: StubServer): Promise<HTMLElement> {
      const card = await screen.findByTestId(lobbyTestid.joinCard, undefined, SLOW);
      const join = within(card).getByTestId(lobbyTestid.joinRoom);
      // The saved decks and trios have loaded (a random room's lean picker has options from the start).
      await waitFor(() => {
        expect(within(card).queryAllByRole("option").length).toBeGreaterThan(0);
      }, SLOW);
      fireEvent.click(join);
      expect(await within(card).findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent(FULL);
      expect(server.to("POST", roomJoin)).toHaveLength(1);
      return card;
    }

    it("R3730006 a refused join's alert goes when the deck changes, with no new join sent", async () => {
      const server = refusedRoom("bo1");
      show();
      const card = await refuseOnce(server);
      fireEvent.change(within(card).getByTestId(lobbyTestid.deckSelect), { target: { value: "d-pyre" } });
      expect(within(card).queryByTestId(lobbyTestid.error)).toBeNull();
      expect(server.to("POST", roomJoin)).toHaveLength(1);
    });

    it("R3730006 a refused join's alert goes when the trio changes, with no new join sent", async () => {
      const trios = ["t-a", "t-b"].map((id) => ({ id, name: `Trio ${id}`, deckIds: [null, null, null], createdAt: 0, updatedAt: 0 }));
      const server = refusedRoom("bo3", false, { ...DECKS, trios });
      show();
      const card = await refuseOnce(server);
      fireEvent.change(within(card).getByTestId(lobbyTestid.trioSelect), { target: { value: "t-b" } });
      expect(within(card).queryByTestId(lobbyTestid.error)).toBeNull();
      expect(server.to("POST", roomJoin)).toHaveLength(1);
    });

    it("R3730006 a refused join's alert goes when the lean changes, with no new join sent", async () => {
      const server = refusedRoom("random");
      show();
      const card = await refuseOnce(server);
      fireEvent.change(within(card).getByTestId(lobbyTestid.lean), { target: { value: "newest" } });
      expect(within(card).queryByTestId(lobbyTestid.error)).toBeNull();
      expect(server.to("POST", roomJoin)).toHaveLength(1);
    });

    it("R3730006 Join after a refused join still sends and navigates", async () => {
      const server = refusedRoom("bo1", true);
      show();
      const card = await refuseOnce(server);
      fireEvent.click(within(card).getByTestId(lobbyTestid.joinRoom));
      await waitFor(() => {
        expect(window.location.pathname).toBe("/match/m-8");
      }, SLOW);
      expect(server.to("POST", roomJoin)).toHaveLength(2);
      expect(screen.queryByTestId(lobbyTestid.error)).toBeNull();
    });
  });

  it("R3731000 a guest switches team and the host moves a player across", async () => {
    const KAI = { profileId: "p-kai", username: "Kai#3", status: "online" as const };
    const DEE = { profileId: "p-dee", username: "Dee#4", status: "online" as const };
    const twoVTwo = (you: LobbyView["you"], players: readonly (LobbySeat["player"])[]): LobbyView =>
      lobby({
        settings: { format: "2v2" },
        you,
        seats: (["host", "guest", "guest2", "guest3"] as const).map((role, index) => seat({ role, player: players[index] ?? null })),
      });
    const teamNames = (): (string | null)[] => screen.getAllByTestId(lobbyTestid.team).map((team) => team.getAttribute("aria-label"));

    // A guest on the host's team: the teams from their seat, a 2v2's words for the format, and Switch team.
    const guest = serve([twoVTwo("guest", [ANA, BO, null, KAI]), twoVTwo("guest3", [ANA, DEE, KAI, BO])]);
    show();
    const switchTeam = await screen.findByTestId(lobbyTestid.switchTeam, undefined, SLOW);
    expect(screen.getAllByTestId(lobbyTestid.team).map((team) => team.getAttribute("data-team"))).toEqual(["1", "2"]);
    expect(teamNames()).toEqual(["Your team", "Other team"]);
    expect(screen.getByTestId(lobbyTestid.settings)).toHaveTextContent("2v2 · two teams of two · unranked");
    expect(screen.queryAllByTestId(lobbyTestid.move)).toHaveLength(0);
    expect(screen.queryByTestId(lobbyTestid.start)).toBeNull();
    fireEvent.click(switchTeam);
    await waitFor(() => {
      expect(guest.to("POST", `/api/lobbies/${CODE}/team`).map((call) => call.body)).toEqual([{}]);
    }, SLOW);
    // Read again on the other team, whose seat the host's team now fills: Switch team waits for a seat.
    await waitFor(() => {
      expect(teamNames()).toEqual(["Host's team", "Your team"]);
    }, SLOW);
    expect(screen.getByTestId(lobbyTestid.switchTeam)).toBeDisabled();
    cleanup();

    // The host: no Switch team, a Move on every seat but their own, and a seat dragged onto another.
    const hosting = serve([twoVTwo("host", [ANA, BO, KAI, DEE])]);
    show();
    await screen.findAllByTestId(lobbyTestid.move, undefined, SLOW);
    expect(screen.queryByTestId(lobbyTestid.switchTeam)).toBeNull();
    const seatOf = (role: string): HTMLElement => must(screen.getAllByTestId(lobbyTestid.seat).find((each) => each.getAttribute("data-seat") === role), role);
    expect(within(seatOf("host")).queryByTestId(lobbyTestid.move)).toBeNull();
    const moves = (): unknown[] => hosting.to("POST", `/api/lobbies/${CODE}/move`).map((call) => call.body);
    // The other team is full, so Kai's Move swaps them onto the host's team's seat.
    fireEvent.click(within(seatOf("guest2")).getByTestId(lobbyTestid.move));
    await waitFor(() => {
      expect(moves()).toEqual([{ profileId: "p-kai", seat: "guest" }]);
    }, SLOW);
    await waitFor(() => {
      expect(within(seatOf("guest3")).getByTestId(lobbyTestid.move)).toBeEnabled();
    }, SLOW);
    const held = new Map<string, string>();
    const transfer = {
      setData: (type: string, value: string) => {
        held.set(type, value);
      },
      getData: (type: string) => held.get(type) ?? "",
      get types() {
        return [...held.keys()];
      },
      effectAllowed: "none",
      dropEffect: "none",
    };
    fireEvent.dragStart(seatOf("guest3"), { dataTransfer: transfer });
    fireEvent.dragOver(seatOf("host"), { dataTransfer: transfer });
    fireEvent.drop(seatOf("host"), { dataTransfer: transfer });
    fireEvent.drop(seatOf("guest3"), { dataTransfer: transfer });
    fireEvent.dragOver(seatOf("guest"), { dataTransfer: transfer });
    fireEvent.drop(seatOf("guest"), { dataTransfer: transfer });
    await waitFor(() => {
      expect(moves()).toEqual([
        { profileId: "p-kai", seat: "guest" },
        { profileId: "p-dee", seat: "guest" },
      ]);
    }, SLOW);
    // A started 2v2 opens the Duos board, as a co-op lobby does.
    expect(boardOf({ ...twoVTwo("guest", [ANA, BO, KAI, DEE]), startedAt: 1, matchId: "dm-2" })).toBe("/duos/dm-2");
  });

  it("R9586000 a translated seat follows its player readying, unreadying and leaving", async () => {
    const fake = fakeSockets();
    setSocialSocketFactory(fake.factory);
    try {
      vi.useFakeTimers();
      const coop = (guest: Partial<LobbySeat>): LobbyView =>
        lobby({ settings: { format: "coop", difficulty: "easy" }, seats: [seat(), seat({ role: "guest", player: BO, ...guest })] });
      let held = coop({});
      serve([], (call) =>
        call.method === "GET" && call.path === `/api/lobbies/${CODE}` ? { status: 200, body: held } : undefined,
      );
      show();
      await settle({ advance: 0 });
      const socket = must(fake.sockets.at(-1), "the tab's social socket");
      socket.open();
      socket.deliver({ type: "social", incoming: [], outgoing: [], unread: {} });
      await settle({ advance: 0 });
      const guestSeat = (): HTMLElement => must(screen.getAllByTestId(lobbyTestid.seat)[1], "the guest's seat");
      const stateLine = (): string => guestSeat().querySelector(".lobby-seat__state")?.textContent ?? "";
      const name = (): string => guestSeat().querySelector(".lobby-seat__name")?.textContent ?? "";
      const push = async (next: LobbyView): Promise<void> => {
        translatePage(document.body);
        held = next;
        socket.deliver({ type: "lobby", code: CODE });
        await settle({ advance: 0 });
      };
      expect(stateLine()).toBe("Choosing a deck…");

      await push(coop({ state: "ready", deck: "Pyre Control" }));
      expect(stateLine()).toBe("Pyre Control ·  Ready");

      // Unready: the deck's name and the check mark go.
      await push(coop({ state: "chosen", deck: "Pyre Control" }));
      expect(stateLine()).toBe("Pyre Control");

      await push(coop({ state: "ready", random: true }));
      expect(stateLine()).toBe("Random deck ·  Ready");

      // The seat's player changes: the old name does not stay.
      await push(coop({ player: { ...BO, username: "Cy#3" }, state: "choosing" }));
      expect(name()).toBe("Cy#3");
      expect(stateLine()).toBe("Choosing a deck…");

      await push(coop({ player: null }));
      expect(screen.getAllByTestId(lobbyTestid.seat)).toHaveLength(3);
      expect(screen.getByTestId(lobbyTestid.invite)).toHaveTextContent("Invite a friend");
    } finally {
      setSocialSocketFactory(null);
    }
  });

  it("R3730000 a seat's presence is in the player's words, as the friends list says it", async () => {
    await setLocale("zh-CN");
    serve([lobby({ seats: [seat(), seat({ role: "guest", player: { ...BO, status: "inMatch" } })] })]);
    show();
    const seats = await screen.findAllByTestId(lobbyTestid.seat, undefined, SLOW);
    expect(seats[0]).toHaveTextContent("在线");
    expect(seats[1]).toHaveTextContent("对局中");
  });
});

describe("R2108000 the lobby's wait", () => {
  /** A server whose lobby read hangs until the test answers it. */
  function hangLobbyRead(): { answer: (reply: Reply) => void } {
    const box: { answer: (reply: Reply) => void } = { answer: () => undefined };
    serve([], (call) => {
      if (call.method !== "GET" || call.path !== `/api/lobbies/${CODE}`) return undefined;
      return new Promise<Reply>((resolve) => {
        box.answer = resolve;
      });
    });
    return box;
  }

  it("R2108000 the lobby wait draws a skeleton panel while the read is pending, and the lobby card once ready", async () => {
    vi.useFakeTimers();
    const hanging = hangLobbyRead();
    show();
    await settle({ advance: 0 });
    // Before the delay the panel reserves its shape, hidden; no lobby card yet.
    expect(screen.getByTestId(shellTestid.loading).closest(".shell-panel")).toHaveAttribute("data-shown", "false");
    expect(screen.queryByTestId(lobbyTestid.leave)).toBeNull();
    await settle({ advance: SKELETON_DELAY_MS });
    const status = screen.getByTestId(shellTestid.loading);
    expect(status).toHaveTextContent("Loading the lobby…");
    expectSkeleton(status, "panel");
    expect(screen.getByTestId(shellTestid.loading).closest(".shell-panel")).toHaveAttribute("data-shown", "true");
    expect(screen.queryByTestId(lobbyTestid.leave)).toBeNull();
    // The read answers: the lobby card replaces the wait.
    hanging.answer({ status: 200, body: lobby() });
    await settle({ advance: 0 });
    expect(screen.getByTestId(lobbyTestid.leave)).toBeInTheDocument();
    expect(screen.getByTestId(lobbyTestid.code)).toHaveTextContent(CODE);
    expect(screen.queryByTestId(shellTestid.loading)).toBeNull();
  });

  it("R2108000 the lobby's slow wait explains the cold server and offers a way home", async () => {
    vi.useFakeTimers();
    hangLobbyRead();
    show();
    await settle({ advance: 0 });
    // A way home from the first paint, above the wait; no slow notice yet.
    expect(screen.getByTestId(navTestid.back)).toBeInTheDocument();
    expect(screen.queryByTestId(shellTestid.slow)).toBeNull();
    await settle({ advance: GATE_SLOW_NOTICE_SECONDS * 1000 });
    const slow = screen.getByTestId(shellTestid.slow);
    expect(slow.textContent).toMatch(/waking up/);
    expect(slow.textContent).toMatch(/up to a minute/);
    expect(screen.getByTestId(shellTestid.home)).toBeInTheDocument();
    expect(screen.getByTestId(shellTestid.loading)).toHaveTextContent("Loading the lobby…");
  });
});

describe("#1568 decks that could not be read", () => {
  const LIMITED: Reply = { status: 429, body: { error: { code: "rate_limited", message: "Too many requests.", details: { retryAfterMs: 60_000 } } } };
  const FAILED = /^Your decks didn't load\. Something went wrong on our side\. Try again in a moment\. Error 500 · The decks are out of reach\.$/;

  /** R7364000: the deck's failed state, once it is drawn: compact, and polite since it arrived with the screen. */
  async function decksFailed(): Promise<HTMLElement> {
    const root = expectLoadFailed(await screen.findByTestId(lobbyTestid.decksRetry, undefined, SLOW), "Your decks didn't load.");
    expect(root).toHaveAttribute("role", "status");
    expect(root).toHaveClass("failed-state--compact");
    return root;
  }

  /** A server whose first read of the decks is refused, counting the reads. */
  function serveFailingDecks(reads: readonly (LobbyRead | Reply)[], count: { decks: number }, special?: (call: Call) => Reply | undefined): StubServer {
    return serve(reads, (call) => {
      if (call.method === "GET" && call.path === "/api/decks") {
        count.decks += 1;
        if (count.decks === 1) return refusal(500, "internal", "The decks are out of reach.");
      }
      return special?.(call);
    });
  }

  it("#1568 the lobby's deck says why, with Try again, which reads the decks again and offers them", async () => {
    const count = { decks: 0 };
    serveFailingDecks([lobby({ settings: { format: "duel", mode: "bo1" } })], count);
    show();
    await decksFailed();
    expect(screen.getByTestId(lobbyTestid.decksRetry)).toHaveAccessibleDescription(FAILED);
    fireEvent.click(screen.getByTestId(lobbyTestid.decksRetry));
    await waitFor(() => {
      const picker = screen.getByTestId<HTMLSelectElement>(lobbyTestid.deckSelect);
      expect([...picker.options].map((option) => option.textContent)).toEqual(["Pyre Control"]);
    }, SLOW);
    expect(count.decks).toBe(2);
    expect(screen.queryByTestId(lobbyTestid.decksRetry)).toBeNull();
  });

  it("#1568 a classic room's join card says why too, and Try again offers the decks", async () => {
    const count = { decks: 0 };
    serveFailingDecks([{ kind: "room", code: CODE, mode: "bo1", host: { profileId: "p-ana", username: "Ana#1" } }], count);
    show();
    await decksFailed();
    fireEvent.click(screen.getByTestId(lobbyTestid.decksRetry));
    await waitFor(() => {
      const picker = screen.getByTestId<HTMLSelectElement>(lobbyTestid.deckSelect);
      expect([...picker.options].map((option) => option.textContent)).toEqual(["Pyre Control"]);
    }, SLOW);
    expect(count.decks).toBe(2);
  });

  it("R192 a rate-limited read holds Try again through the wait; another failure retries at once", async () => {
    const count = { decks: 0 };
    serve([lobby({ settings: { format: "duel", mode: "bo1" } })], (call) => {
      if (call.method === "GET" && call.path === "/api/decks") {
        count.decks += 1;
        return LIMITED;
      }
      return undefined;
    });
    show();
    expect(await decksFailed()).toHaveTextContent("Too many requests at once.");
    const held = screen.getByTestId(lobbyTestid.decksRetry);
    expect(held).toBeDisabled();
    expect(held).toHaveTextContent(/Try again in \d+ s/);
    expect(held).toHaveAccessibleDescription(/Too many requests at once/);
    fireEvent.click(held);
    expect(count.decks).toBe(1);
    cleanup();

    const other = { decks: 0 };
    serveFailingDecks([lobby({ settings: { format: "duel", mode: "bo1" } })], other);
    show();
    await decksFailed();
    const open = screen.getByTestId(lobbyTestid.decksRetry);
    expect(open).toBeEnabled();
    expect(open).toHaveTextContent("Try again");
  });

  it("#1568 an All Random lobby needs no deck, so a failed read asks nothing of it", async () => {
    const count = { decks: 0 };
    serveFailingDecks([lobby()], count);
    show();
    expect(await screen.findByTestId(lobbyTestid.ready, undefined, SLOW)).toBeEnabled();
    await waitFor(() => {
      expect(count.decks).toBe(1);
    }, SLOW);
    expect(screen.queryByTestId(lobbyTestid.decksRetry)).toBeNull();
  });
});

describe("R7364000 the lobby screen's failed reads", () => {
  it("R7364000 the lobby, its decks and its friends each draw the failed state", async () => {
    let lobbyFails = true;
    const open = lobby({ settings: { format: "duel", mode: "bo1" }, seats: [seat(), seat({ role: "guest", player: null })] });
    serve([open], (call) => {
      if (call.method !== "GET") return undefined;
      if (call.path === `/api/lobbies/${CODE}` && lobbyFails) return refusal(500, "internal", "The lobby is out of reach.");
      if (call.path === "/api/decks") return refusal(500, "internal", "The decks are out of reach.");
      if (call.path === "/api/friends") return refusal(500, "internal", "The friends are out of reach.");
      return undefined;
    });
    show();
    const whole = expectLoadFailed(await screen.findByTestId(lobbyTestid.error, undefined, SLOW), "The lobby didn't load.");
    expect(whole).toHaveAttribute("role", "status");
    expect(whole).not.toHaveClass("failed-state--compact");
    expect(screen.queryByRole("alert")).toBeNull();

    lobbyFails = false;
    fireEvent.click(within(whole).getByTestId(loadFailedTestid.retry));
    for (const [retry, what] of [
      [lobbyTestid.decksRetry, "Your decks didn't load."],
      [lobbyTestid.friendsRetry, "Your friends didn't load."],
    ] as const) {
      const root = expectLoadFailed(await screen.findByTestId(retry, undefined, SLOW), what);
      expect(root).toHaveAttribute("role", "status");
      expect(root).toHaveClass("failed-state--compact");
    }
    expect(screen.queryByText("The lobby didn't load.")).toBeNull();
  });
});

describe("R3874000 an invite refused on Play together", () => {
  const MESSAGE = "too many invites; try again later";

  it("R3874000 the lobby it opened says the refusal once, in the server's words, until the next request", async () => {
    holdInviteRefusal(CODE, MESSAGE);
    serve([lobby()]);
    show();
    expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent(MESSAGE);
    fireEvent.change(screen.getByTestId(lobbyTestid.settings), { target: { value: "bo1" } });
    await waitFor(() => {
      expect(screen.queryByTestId(lobbyTestid.error)).toBeNull();
    }, SLOW);
    cleanup();

    serve([lobby()]);
    show();
    await screen.findByTestId(lobbyTestid.code, undefined, SLOW);
    expect(screen.queryByTestId(lobbyTestid.error)).toBeNull();
  });

  it("R3874000 a refusal held for another lobby is not said here", async () => {
    holdInviteRefusal("OTHER2", MESSAGE);
    serve([lobby()]);
    show();
    await screen.findByTestId(lobbyTestid.code, undefined, SLOW);
    expect(screen.queryByTestId(lobbyTestid.error)).toBeNull();
    expect(takeInviteRefusal("OTHER2")).toBe(MESSAGE);
  });
});

describe("#6254 refusals the server words in English", () => {
  const FULL = "This lobby is full.";
  const TAKING_OVER = "a new server is taking over; try again";

  const visitor = (): LobbyView => lobby({ you: null, seats: [seat(), seat({ role: "guest", player: null })] });

  function refusedEnter(): void {
    serve([visitor()], (call) =>
      call.method === "POST" && call.path === `/api/lobbies/${CODE}/enter` ? refusal(409, "full", FULL) : undefined,
    );
    show();
  }

  it("#6254 a full lobby refusing Join lobby reads in Chinese for a Chinese reader", async () => {
    await setLocale("zh-CN");
    refusedEnter();
    fireEvent.click(await screen.findByTestId(lobbyTestid.enter, undefined, SLOW));
    expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent("这个大厅已满。");
  });

  it("#6254 a full lobby refusing Join lobby reads unchanged in English", async () => {
    refusedEnter();
    fireEvent.click(await screen.findByTestId(lobbyTestid.enter, undefined, SLOW));
    expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent(FULL);
  });

  it("#6254 a held invite refusal as full reads in Chinese for a Chinese reader", async () => {
    await setLocale("zh-CN");
    holdInviteRefusal(CODE, FULL);
    serve([lobby()]);
    show();
    expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent("这个大厅已满。");
  });

  it("#6254 a lobby action refused while a new server takes over reads in Chinese for a Chinese reader", async () => {
    await setLocale("zh-CN");
    serve([lobby()], (call) =>
      call.method === "POST" && call.path === `/api/lobbies/${CODE}/settings`
        ? refusal(503, "unavailable", TAKING_OVER)
        : undefined,
    );
    show();
    fireEvent.change(await screen.findByTestId(lobbyTestid.settings, undefined, SLOW), { target: { value: "bo1" } });
    expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent("新的服务器正在接管，请重试。");
  });
});

describe("#6465 refusals follow a later language switch", () => {
  const FULL = "This lobby is full.";

  const visitor = (): LobbyView => lobby({ you: null, seats: [seat(), seat({ role: "guest", player: null })] });

  it("#6465 a refused lobby action follows a later language switch", async () => {
    serve([lobby()], (call) =>
      call.method === "POST" && call.path === `/api/lobbies/${CODE}/settings` ? refusal(409, "full", FULL) : undefined,
    );
    show();
    fireEvent.change(await screen.findByTestId(lobbyTestid.settings, undefined, SLOW), { target: { value: "bo1" } });
    expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent(FULL);
    await setLocale("zh-CN");
    expect(screen.getByTestId(lobbyTestid.error)).toHaveTextContent("这个大厅已满。");
  });

  it("#6465 a refused join follows a later language switch", async () => {
    serve([visitor()], (call) =>
      call.method === "POST" && call.path === `/api/lobbies/${CODE}/enter` ? refusal(409, "full", FULL) : undefined,
    );
    show();
    fireEvent.click(await screen.findByTestId(lobbyTestid.enter, undefined, SLOW));
    expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent(FULL);
    await setLocale("zh-CN");
    expect(screen.getByTestId(lobbyTestid.error)).toHaveTextContent("这个大厅已满。");
  });

  it("#6465 a held invite refusal follows a later language switch", async () => {
    holdInviteRefusal(CODE, FULL);
    serve([lobby()]);
    show();
    expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent(FULL);
    await setLocale("zh-CN");
    expect(screen.getByTestId(lobbyTestid.error)).toHaveTextContent("这个大厅已满。");
  });
});

/** R5801001: a co-op lobby where the member is Ready on Starter Deck and picks Pyre Control, the server refusing it. */
function refusedPick(
  answer: Reply,
  reads: readonly (LobbyRead | Reply)[] = [],
): { server: StubServer; held: LobbyView } {
  const held = lobby({
    settings: { format: "coop", difficulty: "easy" },
    yourPick: { mode: "bo1", deckId: "d-starter" },
    seats: [seat({ state: "ready", deck: "Starter Deck" }), seat({ role: "guest", player: BO })],
  });
  const server = serve([held, ...reads], (call) => {
    if (call.method === "POST" && call.path === `/api/lobbies/${CODE}/pick`) return answer;
    if (call.method === "GET" && call.path === "/api/decks") return { status: 200, body: DECKS_WITH_DISTINCT_DEFAULT };
    return undefined;
  });
  return { server, held };
}

describe("R5801000 the invite panel's friends read", () => {
  const OPEN = [lobby({ seats: [seat(), seat({ role: "guest", player: null })] })];
  const CY = { profileId: "p-cy", username: "Cy#3", status: "online" as const };
  const friendsAnswer = { status: 200, body: { friends: [CY], incoming: [], outgoing: [], blocked: [] } };

  it("R5801000 a first friends read that fails says so with Try again, not the empty-list note, and Try again offers the list", async () => {
    let friends = 0;
    const server = serve(OPEN, (call) => {
      if (call.method !== "GET" || call.path !== "/api/friends") return undefined;
      friends += 1;
      return friends === 1 ? refusal(500, "internal", "The friends are out of reach.") : friendsAnswer;
    });
    show();
    const failed = expectLoadFailed(await screen.findByTestId(lobbyTestid.friendsRetry, undefined, SLOW), "Your friends didn't load.");
    expect(failed).toHaveTextContent("The friends are out of reach.");
    expect(screen.queryByText(/Add friends on the Friends page/)).toBeNull();
    fireEvent.click(screen.getByTestId(lobbyTestid.friendsRetry));
    await waitFor(() => {
      expect(screen.getByText("Cy#3")).toBeInTheDocument();
    }, SLOW);
    expect(screen.getByTestId(lobbyTestid.inviteFriend)).toBeInTheDocument();
    expect(screen.queryByTestId(lobbyTestid.friendsRetry)).toBeNull();
    expect(server.to("GET", "/api/friends")).toHaveLength(2);
  });

  it("R5801000 a friends push whose re-read fails keeps the friends and their Invite buttons", async () => {
    const fake = fakeSockets();
    setSocialSocketFactory(fake.factory);
    try {
      vi.useFakeTimers();
      let friends = 0;
      const server = serve(OPEN, (call) => {
        if (call.method !== "GET" || call.path !== "/api/friends") return undefined;
        friends += 1;
        return friends === 1 ? friendsAnswer : refusal(500, "internal", "The friends are out of reach.");
      });
      show();
      await settle({ advance: 0 });
      expect(screen.getByText("Cy#3")).toBeInTheDocument();
      const socket = must(fake.sockets.at(-1), "the tab's social socket");
      socket.open();
      socket.deliver({ type: "friends" });
      await settle({ advance: 0 });
      expect(server.to("GET", "/api/friends").length, "the push read the friends again").toBeGreaterThanOrEqual(2);
      expect(screen.getByText("Cy#3")).toBeInTheDocument();
      expect(screen.getByTestId(lobbyTestid.inviteFriend)).toBeInTheDocument();
      expect(screen.queryByTestId(lobbyTestid.friendsRetry)).toBeNull();
      expect(screen.queryByText("Your friends didn't load.")).toBeNull();
    } finally {
      setSocialSocketFactory(null);
    }
  });

  it("R5801000 a successful read with no friends still shows the Add friends note", async () => {
    serve(OPEN);
    show();
    expect(await screen.findByText(/Add friends on the Friends page/, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId(lobbyTestid.friendsRetry)).toBeNull();
  });
});

describe("R8891000 the invite list follows who is online", () => {
  const OPEN = lobby({ seats: [seat(), seat({ role: "guest", player: null })] });
  type Status = "online" | "inMatch" | "offline";

  /** A lobby with an empty seat and one friend, whose status and reads each test moves. */
  function serveCy(first: Status): { server: StubServer; cy: { status: Status; fails: boolean; seatFilled: boolean } } {
    const cy = { status: first, fails: false, seatFilled: false };
    const server = serve([OPEN], (call) => {
      if (call.method !== "GET") return undefined;
      if (call.path === `/api/lobbies/${CODE}` && cy.seatFilled) return { status: 200, body: lobby() };
      if (call.path !== "/api/friends") return undefined;
      if (cy.fails) return refusal(500, "internal", "The friends are out of reach.");
      const friends = [{ profileId: "p-cy", username: "Cy#3", status: cy.status }];
      return { status: 200, body: { friends, incoming: [], outgoing: [], blocked: [] } };
    });
    return { server, cy };
  }

  const friendReads = (server: StubServer): number => server.to("GET", "/api/friends").length;
  const cyRow = (): HTMLElement => must(screen.getByText("Cy#3").closest("li"), "Cy's row");

  async function open(): Promise<void> {
    vi.useFakeTimers();
    show();
    await settle({ advance: 0 });
  }

  afterEach(() => {
    resetVisibility();
    setSocialSocketFactory(null);
  });

  it("R8891000 a friend read as offline and online on the next poll gains an Invite button, with no push and no click", async () => {
    const { server, cy } = serveCy("offline");
    await open();
    expect(cyRow()).toHaveAttribute("data-status", "offline");
    expect(screen.queryByTestId(lobbyTestid.inviteFriend)).toBeNull();
    cy.status = "online";
    await settle({ advance: FRIENDS_POLL_MS - 1 });
    expect(friendReads(server), "no faster than the friends panel").toBe(1);
    await settle({ advance: 1 });
    expect(friendReads(server)).toBe(2);
    expect(cyRow()).toHaveAttribute("data-status", "online");
    expect(screen.getByTestId(lobbyTestid.inviteFriend)).toBeEnabled();
  });

  it("R8891000 a friend who goes offline between polls loses the Invite button", async () => {
    const { cy } = serveCy("online");
    await open();
    expect(screen.getByTestId(lobbyTestid.inviteFriend)).toBeInTheDocument();
    cy.status = "offline";
    await settle({ advance: FRIENDS_POLL_MS });
    expect(cyRow()).toHaveAttribute("data-status", "offline");
    expect(screen.queryByTestId(lobbyTestid.inviteFriend)).toBeNull();
  });

  it("R8891000 a friends push reads the list at once, before the next poll", async () => {
    const fake = fakeSockets();
    setSocialSocketFactory(fake.factory);
    const { server, cy } = serveCy("offline");
    await open();
    const socket = must(fake.sockets.at(-1), "the tab's social socket");
    socket.open();
    cy.status = "online";
    socket.deliver({ type: "friends" });
    await settle({ advance: 0 });
    expect(friendReads(server)).toBe(2);
    expect(screen.getByTestId(lobbyTestid.inviteFriend)).toBeInTheDocument();
  });

  it("R8891000 a hidden tab reads no friends, and the list refreshes once when it shows", async () => {
    const { server, cy } = serveCy("offline");
    await open();
    act(() => {
      setVisibility("hidden");
    });
    cy.status = "online";
    await settle({ advance: FRIENDS_POLL_MS * 3 });
    expect(friendReads(server)).toBe(1);
    act(() => {
      setVisibility("visible");
    });
    await settle({ advance: 0 });
    expect(friendReads(server)).toBe(2);
    expect(cyRow()).toHaveAttribute("data-status", "online");
    expect(screen.getByTestId(lobbyTestid.inviteFriend)).toBeInTheDocument();
  });

  it("R8891000 a friend already invited stays Invited after a refresh", async () => {
    const { server, cy } = serveCy("online");
    await open();
    fireEvent.click(screen.getByTestId(lobbyTestid.inviteFriend));
    await settle({ advance: 0 });
    expect(screen.getByTestId(lobbyTestid.inviteFriend)).toHaveTextContent("Invited");
    for (const status of ["inMatch", "offline", "online"] as const) {
      cy.status = status;
      await settle({ advance: FRIENDS_POLL_MS });
      expect(cyRow()).toHaveAttribute("data-status", status);
    }
    expect(friendReads(server)).toBe(4);
    const invite = screen.getByTestId(lobbyTestid.inviteFriend);
    expect(invite).toHaveTextContent("Invited");
    expect(invite).toBeDisabled();
  });

  it("R8891000 a later poll that fails keeps the list", async () => {
    const { server, cy } = serveCy("online");
    await open();
    cy.fails = true;
    await settle({ advance: FRIENDS_POLL_MS });
    expect(friendReads(server)).toBe(2);
    expect(cyRow()).toHaveAttribute("data-status", "online");
    expect(screen.getByTestId(lobbyTestid.inviteFriend)).toBeInTheDocument();
    expect(screen.queryByTestId(lobbyTestid.friendsRetry)).toBeNull();
  });

  it("R8891000 once the seat fills, the invite list is gone and no more friends reads are made", async () => {
    const { server, cy } = serveCy("online");
    await open();
    expect(screen.getByTestId(lobbyTestid.inviteFriend)).toBeInTheDocument();
    cy.seatFilled = true;
    await settle({ advance: LOBBY_POLL_MS });
    expect(screen.queryByText("Cy#3")).toBeNull();
    const before = friendReads(server);
    await settle({ advance: FRIENDS_POLL_MS * 2 });
    expect(friendReads(server)).toBe(before);
  });
});

describe("R9417000 an invite lasts until the friend takes a seat", () => {
  const CY = { profileId: "p-cy", username: "Cy#3", status: "online" as const };
  const DEE = { profileId: "p-dee", username: "Dee#4", status: "online" as const };
  const INVITE = `/api/lobbies/${CODE}/invite`;

  /** A 2v2 with two seats always empty, so the list stays; `room.guest` is who holds the second. */
  async function open(guest: LobbySeat["player"] = null): Promise<{ server: StubServer; room: { guest: LobbySeat["player"]; invite: () => Reply | Promise<Reply> } }> {
    const room = { guest, invite: (): Reply | Promise<Reply> => ({ status: 204 }) };
    const server = serve([], (call) => {
      if (call.path === INVITE) return room.invite();
      if (call.path === `/api/lobbies/${CODE}/remove`) {
        room.guest = null;
        return { status: 204 };
      }
      if (call.method !== "GET") return undefined;
      if (call.path === "/api/friends") return { status: 200, body: { friends: [CY, DEE], incoming: [], outgoing: [], blocked: [] } };
      if (call.path !== `/api/lobbies/${CODE}`) return undefined;
      const seats = (["host", "guest", "guest2", "guest3"] as const).map((role) =>
        seat({ role, player: role === "host" ? ANA : role === "guest" ? room.guest : null }),
      );
      return { status: 200, body: lobby({ settings: { format: "2v2" }, seats }) };
    });
    vi.useFakeTimers();
    show();
    await settle({ advance: 0 });
    return { server, room };
  }

  const row = (name: string): HTMLElement => must(screen.getByText(name, { selector: ".lobby__friend-name" }).closest("li"), name);
  const button = (name: string): HTMLElement => within(row(name)).getByTestId(lobbyTestid.inviteFriend);
  const press = async (name: string): Promise<void> => {
    fireEvent.click(button(name));
    await settle({ advance: 0 });
  };

  /** Holds the invite's answer until the returned call. */
  function holdInvite(room: { invite: () => Reply | Promise<Reply> }): (reply: Reply) => Promise<void> {
    let answer: (reply: Reply) => void = () => undefined;
    room.invite = () =>
      new Promise<Reply>((resolve) => {
        answer = resolve;
      });
    return async (reply) => {
      answer(reply);
      await settle({ advance: 0 });
    };
  }

  function expectInvitable(name: string): void {
    expect(button(name)).toBeEnabled();
    expect(button(name)).toHaveTextContent(/^Invite$/);
  }

  it("R9417000 a friend invited, seated and gone can be invited again", async () => {
    const { server, room } = await open();
    await press("Cy#3");
    expect(button("Cy#3")).toHaveTextContent("Invited");
    room.guest = CY;
    await settle({ advance: LOBBY_POLL_MS });
    expect(within(row("Cy#3")).queryByTestId(lobbyTestid.inviteFriend)).toBeNull();
    room.guest = null;
    await settle({ advance: LOBBY_POLL_MS });
    expectInvitable("Cy#3");
    await press("Cy#3");
    expect(server.to("POST", INVITE)).toHaveLength(2);
  });

  it("R9417000 a friend the host removed can be invited again", async () => {
    const { server, room } = await open();
    await press("Cy#3");
    room.guest = CY;
    await settle({ advance: LOBBY_POLL_MS });
    fireEvent.click(screen.getByTestId(lobbyTestid.remove));
    await settle({ advance: 0 });
    expectInvitable("Cy#3");
    await press("Cy#3");
    expect(server.to("POST", INVITE)).toHaveLength(2);
  });

  it("R9417000 a friend seated before their invite is answered can be invited again once they leave", async () => {
    const { room } = await open();
    const answer = holdInvite(room);
    await press("Cy#3");
    room.guest = CY;
    await settle({ advance: LOBBY_POLL_MS });
    expect(within(row("Cy#3")).queryByTestId(lobbyTestid.inviteFriend)).toBeNull();
    await answer({ status: 204 });
    room.guest = null;
    await settle({ advance: LOBBY_POLL_MS });
    expectInvitable("Cy#3");
  });

  it("R9417000 two presses before the answer send one invite", async () => {
    const { server, room } = await open();
    const answer = holdInvite(room);
    await press("Cy#3");
    await press("Cy#3");
    expect(server.to("POST", INVITE)).toHaveLength(1);
    expect(button("Dee#4")).toBeDisabled();
    await answer({ status: 204 });
    expect(button("Cy#3")).toHaveTextContent("Invited");
    expectInvitable("Dee#4");
  });

  it("R9417000 a seated friend shows no Invite button", async () => {
    await open(CY);
    expect(row("Cy#3")).toHaveTextContent("Online");
    expect(within(row("Cy#3")).queryByTestId(lobbyTestid.inviteFriend)).toBeNull();
    expectInvitable("Dee#4");
  });

  it("R9417000 a refused invite says why and leaves the button live", async () => {
    const { room } = await open();
    room.invite = () => refusal(429, "rate_limited", "too many invites; try again later");
    await press("Cy#3");
    expect(screen.getByTestId(lobbyTestid.error)).toHaveTextContent("too many invites; try again later");
    expectInvitable("Cy#3");
  });
});

describe("R5801001 a refused pick puts the picker back", () => {
  const picked = async (): Promise<HTMLSelectElement> => {
    show();
    await settle({ advance: 0 });
    const picker = screen.getByTestId<HTMLSelectElement>(lobbyTestid.deckSelect);
    expect(picker.value).toBe("d-starter");
    fireEvent.change(picker, { target: { value: "d-pyre" } });
    await settle({ advance: 0 });
    return screen.getByTestId<HTMLSelectElement>(lobbyTestid.deckSelect);
  };
  const agrees = (): void => {
    expect(screen.getByTestId<HTMLSelectElement>(lobbyTestid.deckSelect).value).toBe("d-starter");
    const seats = screen.getAllByTestId(lobbyTestid.seat);
    expect(seats[0]).toHaveTextContent("Starter Deck");
    expect(screen.getByTestId(lobbyTestid.ready)).toHaveAttribute("data-ready", "true");
    expect(screen.getByTestId(lobbyTestid.ready)).toHaveTextContent("Not ready");
  };

  it("R5801001 a pick the server refuses with 409 changed puts the picker back on the held deck, the seat line and Ready unchanged", async () => {
    vi.useFakeTimers();
    const { server } = refusedPick(refusal(409, "changed", "The lobby changed; try again."));
    await picked();
    expect(server.to("POST", `/api/lobbies/${CODE}/pick`)).toHaveLength(1);
    expect(screen.getByTestId(lobbyTestid.error)).toHaveTextContent("The lobby changed; try again.");
    agrees();
  });

  it("R5801001 a 422 loadout_invalid refusal puts the picker back too", async () => {
    vi.useFakeTimers();
    const { server } = refusedPick(refusal(422, "loadout_invalid", "That deck does not pass the deck rules."));
    await picked();
    expect(server.to("POST", `/api/lobbies/${CODE}/pick`)).toHaveLength(1);
    expect(screen.getByTestId(lobbyTestid.error)).toHaveTextContent("That deck does not pass the deck rules.");
    agrees();
  });

  it("R5801001 the trio select goes back too in a best-of-three duel lobby", async () => {
    vi.useFakeTimers();
    const trios = ["t-a", "t-b"].map((id) => ({ id, name: `Trio ${id}`, deckIds: [null, null, null], createdAt: 0, updatedAt: 0 }));
    const held = lobby({
      settings: { format: "duel", mode: "bo3" },
      yourPick: { mode: "bo3", trioId: "t-a" },
      seats: [seat({ state: "ready", deck: "Trio t-a" }), seat({ role: "guest", player: BO })],
    });
    const server = serve([held], (call) => {
      if (call.method === "POST" && call.path === `/api/lobbies/${CODE}/pick`) return refusal(409, "changed", "The lobby changed; try again.");
      if (call.method === "GET" && call.path === "/api/decks") return { status: 200, body: { ...DECKS, trios } };
      return undefined;
    });
    show();
    await settle({ advance: 0 });
    const picker = screen.getByTestId<HTMLSelectElement>(lobbyTestid.trioSelect);
    expect(picker.value).toBe("t-a");
    fireEvent.change(picker, { target: { value: "t-b" } });
    await settle({ advance: 0 });
    expect(server.to("POST", `/api/lobbies/${CODE}/pick`)).toHaveLength(1);
    expect(screen.getByTestId(lobbyTestid.error)).toHaveTextContent("The lobby changed; try again.");
    expect(screen.getByTestId<HTMLSelectElement>(lobbyTestid.trioSelect).value).toBe("t-a");
    expect(screen.getByTestId(lobbyTestid.ready)).toHaveAttribute("data-ready", "true");
  });

  it("R5801001 a refused pick followed by a failed re-read keeps the local pick (R4021000)", async () => {
    vi.useFakeTimers();
    const { server } = refusedPick(refusal(409, "changed", "The lobby changed; try again."), [
      refusal(500, "busy", "the lobby is busy"),
    ]);
    // The first read is the held lobby; the re-read after the refusal then fails.
    const picker = await picked();
    expect(server.to("POST", `/api/lobbies/${CODE}/pick`)).toHaveLength(1);
    expect(picker.value).toBe("d-pyre");
    expect(screen.queryByText("The lobby didn't load.")).toBeNull();
  });
});

describe("R6209000 taking a seat answers the lobby's invite", () => {
  /** What the tab holds for the inbox, as the bell reads it. */
  function Held(): ReactElement {
    return (
      <ul>
        {useInvites().map((held) => (
          <li key={held.code} data-testid="held-invite" data-code={held.code} />
        ))}
      </ul>
    );
  }

  function invite(code: string, format: "duel" | "coop" | "2v2"): void {
    act(() => {
      noteInvite({ code, format, from: { profileId: "p-ana", username: "Ana#1" } });
    });
  }

  afterEach(() => {
    forgetInvites();
  });

  it("R6209000 taking a seat in the lobby drops its held invite, its toast with it, and keeps another lobby's invite", async () => {
    invite(CODE, "duel");
    invite("OTHER1", "coop");
    serve([lobby()]);
    render(
      <>
        <LobbyScreen token="tok-lobby" code={CODE} />
        <LobbyInviteToast />
        <Held />
      </>,
    );
    expect(await screen.findByTestId(lobbyTestid.leave, undefined, SLOW)).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.getAllByTestId("held-invite").map((held) => held.getAttribute("data-code"))).toEqual(["OTHER1"]);
    }, SLOW);
    const toasts = screen.getAllByTestId(lobbyTestid.inviteToast);
    expect(toasts).toHaveLength(1);
    expect(toasts[0]).toHaveTextContent("co-op lobby");
  });

  it("R6209000 reading the lobby without a seat leaves its invite and its toast", async () => {
    invite(CODE, "duel");
    serve([lobby({ you: null, seats: [seat(), seat({ role: "guest", player: BO })] })]);
    render(
      <>
        <LobbyScreen token="tok-lobby" code={CODE} />
        <LobbyInviteToast />
        <Held />
      </>,
    );
    expect(await screen.findByTestId(lobbyTestid.code, undefined, SLOW)).toBeInTheDocument();
    expect(screen.getAllByTestId(lobbyTestid.inviteToast)).toHaveLength(1);
    expect(screen.getAllByTestId("held-invite").map((held) => held.getAttribute("data-code"))).toEqual([CODE]);
  });
});

describe("R6371000 an All random lobby's Format pick", () => {
  const inCore = (over: Partial<LobbyView> = {}): LobbyView =>
    lobby({ settings: { format: "duel", mode: "random", cardFormat: "core" }, ...over });

  afterEach(() => {
    window.localStorage.clear();
  });

  it("R6371000 the host picks it as a setting and it is kept on the device; All sets sends none", async () => {
    const server = serve([lobby()]);
    show();
    const picker = (await screen.findByTestId(lobbyTestid.cardFormat, undefined, SLOW)) as HTMLSelectElement;
    expect(picker.value).toBe("all");
    expect(picker).toBeEnabled();
    fireEvent.change(picker, { target: { value: "classic" } });
    await waitFor(() => {
      expect(server.to("POST", `/api/lobbies/${CODE}/settings`)[0]?.body).toEqual({ mode: "random", cardFormat: "classic" });
    }, SLOW);
    expect(window.localStorage.getItem("jackioh.play.format")).toBe("classic");
    fireEvent.change(picker, { target: { value: "all" } });
    await waitFor(() => {
      expect(server.to("POST", `/api/lobbies/${CODE}/settings`)).toHaveLength(2);
    }, SLOW);
    expect(server.to("POST", `/api/lobbies/${CODE}/settings`)[1]?.body).toEqual({ mode: "random" });
  });

  it("R6371000 a guest sees the host's format and cannot change it; another mode shows none", async () => {
    const server = serve([inCore({ you: "guest" })]);
    show();
    const picker = (await screen.findByTestId(lobbyTestid.cardFormat, undefined, SLOW)) as HTMLSelectElement;
    expect(picker.value).toBe("core");
    expect(picker).toBeDisabled();
    expect(server.to("POST", `/api/lobbies/${CODE}/settings`)).toHaveLength(0);
    cleanup();

    serve([lobby({ settings: { format: "duel", mode: "bo1" } })]);
    show();
    await screen.findByTestId(lobbyTestid.settings, undefined, SLOW);
    expect(screen.queryByTestId(lobbyTestid.cardFormat)).toBeNull();
  });

  it("R6371000 More cards from lists only the format's sets, and a lean outside it is not sent", async () => {
    window.localStorage.setItem("jackioh.play.leanSet", "Stinkyscape");
    const server = serve([inCore()]);
    show();
    const lean = (await screen.findByTestId(lobbyTestid.lean, undefined, SLOW)) as HTMLSelectElement;
    expect([...lean.options].map((option) => option.value)).toEqual(["", "newest", "Core"]);
    expect(lean.value).toBe("");
    fireEvent.click(await screen.findByTestId(lobbyTestid.ready, undefined, SLOW));
    await waitFor(() => {
      expect(server.to("POST", `/api/lobbies/${CODE}/pick`)).toHaveLength(1);
    }, SLOW);
    expect(server.to("POST", `/api/lobbies/${CODE}/pick`)[0]?.body).toEqual({ mode: "random" });
    // The lean the device kept is still there for All sets.
    expect(window.localStorage.getItem("jackioh.play.leanSet")).toBe("Stinkyscape");
  });
});

describe("R10807001 a Jlore Jlards lobby's level", () => {
  const atLevel = (complexity: number, over: Partial<LobbyView> = {}): LobbyView =>
    lobby({ settings: { format: "duel", mode: "jlards", complexity }, ...over });

  afterEach(() => {
    window.localStorage.clear();
  });

  it("R10807001 the host picks it and the device keeps it; the whole mode names none", async () => {
    const server = serve([atLevel(2)]);
    show();
    expect(await screen.findByTestId(jlardsTestid.complexityLevel(2), undefined, SLOW)).toBeChecked();
    fireEvent.click(screen.getByTestId(jlardsTestid.complexityLevel(1)));
    await waitFor(() => {
      expect(server.to("POST", `/api/lobbies/${CODE}/settings`)[0]?.body).toEqual({ mode: "jlards", complexity: 1 });
    }, SLOW);
    expect(window.localStorage.getItem(COMPLEXITY_KEY)).toBe("1");
    fireEvent.click(screen.getByTestId(jlardsTestid.complexityLevel(4)));
    await waitFor(() => {
      expect(server.to("POST", `/api/lobbies/${CODE}/settings`)[1]?.body).toEqual({ mode: "jlards" });
    }, SLOW);
  });

  it("R10807001 a guest reads it before Ready and cannot change it, and a room's card says it before the join", async () => {
    serve([atLevel(1, { you: "guest" })]);
    show();
    expect(await screen.findByTestId(jlardsTestid.complexityLine, undefined, SLOW)).toHaveTextContent("Complexity: Level 1");
    expect(screen.queryByTestId(jlardsTestid.complexity)).toBeNull();
    cleanup();

    serve([{ kind: "room", code: CODE, mode: "jlards", host: { profileId: "p-ana", username: "Ana#1" }, complexity: 3 }]);
    show();
    const card = await screen.findByTestId(lobbyTestid.joinCard, undefined, SLOW);
    expect(within(card).getByTestId(jlardsTestid.complexityLine)).toHaveAttribute("data-value", "3");
  });
});

describe("R9176000 a 1v1 lobby opens on the deck used last", () => {
  const complete = (id: string) => ({
    id,
    name: `Deck ${id}`,
    cards: Array.from({ length: DECK_SIZE }, (_, index) => `card-${String(index)}`),
    catalogVersion: "v1",
    portrait: null,
    createdAt: 0,
    updatedAt: 0,
  });
  const trioOf = (id: string) => ({ id, name: `Trio ${id}`, deckIds: ["d-one", "d-two", "d-three"], createdAt: 0, updatedAt: 0 });
  const THREE = { ...DECKS, decks: [complete("d-one"), complete("d-two"), complete("d-three")], trios: [trioOf("t-one"), trioOf("t-two")] };
  const PICK = `/api/lobbies/${CODE}/pick`;
  const READY = `/api/lobbies/${CODE}/ready`;
  const duel = (mode: "bo1" | "bo3", over: Partial<LobbyView> = {}): LobbyView => lobby({ settings: { format: "duel", mode }, ...over });

  function remembered(deckId: string | null, trioId: string | null = null, mode: "bo1" | "bo3" | "random" = "random"): void {
    window.localStorage.setItem(CHALLENGE_CHOICE_KEY, JSON.stringify({ mode, deckId, trioId }));
  }

  function serveThree(reads: readonly LobbyRead[], special?: Handler, decks: object = THREE): StubServer {
    return serve(reads, (call) => {
      const answer = special?.(call);
      if (answer !== undefined) return answer;
      return call.method === "GET" && call.path === "/api/decks" ? { status: 200, body: decks } : undefined;
    });
  }

  /** The picker once the decks are read and it shows `value`. */
  async function picker(testid: string, value: string): Promise<HTMLSelectElement> {
    const select = await screen.findByTestId<HTMLSelectElement>(testid, undefined, SLOW);
    await waitFor(() => {
      expect(select).toBeEnabled();
      expect(select.value).toBe(value);
    }, SLOW);
    return select;
  }

  async function pressReady(server: StubServer): Promise<void> {
    fireEvent.click(screen.getByTestId(lobbyTestid.ready));
    await waitFor(() => {
      expect(server.to("POST", READY)).toHaveLength(1);
    }, SLOW);
  }

  it("R9176000 a 1v1 lobby with no pick sent starts on the remembered deck, and in Conquest on the remembered trio", async () => {
    remembered("d-three", "t-two");
    serveThree([duel("bo1")]);
    show();
    await picker(lobbyTestid.deckSelect, "d-three");
    cleanup();

    serveThree([duel("bo3")]);
    show();
    await picker(lobbyTestid.trioSelect, "t-two");
  });

  it("R9176000 a pick the server holds wins over the remembered one", async () => {
    remembered("d-three", "t-two");
    serveThree([duel("bo1", { yourPick: { mode: "bo1", deckId: "d-two" } })]);
    show();
    await picker(lobbyTestid.deckSelect, "d-two");
    cleanup();

    serveThree([duel("bo3", { yourPick: { mode: "bo3", trioId: "t-one" } })]);
    show();
    await picker(lobbyTestid.trioSelect, "t-one");
  });

  it("R9176000 a deleted remembered deck falls back to the first complete deck", async () => {
    remembered("d-gone", "t-gone");
    const unfinished = { ...complete("d-unfinished"), cards: [] };
    const openTrio = { ...trioOf("t-open"), deckIds: [null, null, null] };
    const decks = { ...THREE, decks: [unfinished, ...THREE.decks], trios: [openTrio, ...THREE.trios] };
    serveThree([duel("bo1")], undefined, decks);
    show();
    await picker(lobbyTestid.deckSelect, "d-one");
    cleanup();

    serveThree([duel("bo3")], undefined, decks);
    show();
    await picker(lobbyTestid.trioSelect, "t-one");
  });

  it("R9176000 a pick the server takes, from the picker or from Ready, is remembered without its mode", async () => {
    remembered("d-one", "t-one");
    const deckServer = serveThree([duel("bo1")]);
    show();
    fireEvent.change(await picker(lobbyTestid.deckSelect, "d-one"), { target: { value: "d-three" } });
    await waitFor(() => {
      expect(readChallengeChoice()).toEqual({ mode: "random", deckId: "d-three", trioId: "t-one" });
    }, SLOW);
    expect(deckServer.to("POST", PICK)).toHaveLength(1);
    cleanup();

    serveThree([duel("bo3")]);
    show();
    fireEvent.change(await picker(lobbyTestid.trioSelect, "t-one"), { target: { value: "t-two" } });
    await waitFor(() => {
      expect(readChallengeChoice()).toEqual({ mode: "random", deckId: "d-three", trioId: "t-two" });
    }, SLOW);
    cleanup();

    remembered("d-gone");
    const sending = serveThree([duel("bo1")]);
    show();
    await picker(lobbyTestid.deckSelect, "d-one");
    await pressReady(sending);
    expect(sending.to("POST", PICK)[0]?.body).toEqual({ mode: "bo1", deckId: "d-one" });
    expect(readChallengeChoice()).toEqual({ mode: "random", deckId: "d-one", trioId: null });
    cleanup();

    // Ready on a pick the server already holds sends none, and keeps it all the same.
    remembered("d-gone", null, "bo3");
    const holding = serveThree([duel("bo1", { yourPick: { mode: "bo1", deckId: "d-two" } })]);
    show();
    await picker(lobbyTestid.deckSelect, "d-two");
    await pressReady(holding);
    expect(holding.to("POST", PICK)).toHaveLength(0);
    expect(readChallengeChoice()).toEqual({ mode: "bo3", deckId: "d-two", trioId: null });
  });

  it("R9176000 Ready can be pressed from the moment the picker shows the default deck", async () => {
    remembered("d-gone");
    serveThree([duel("bo1")]);
    // Told right after each commit, before React runs passive effects.
    const readyWithDeck: boolean[] = [];
    const watch = new MutationObserver(() => {
      const select = screen.queryByTestId<HTMLSelectElement>(lobbyTestid.deckSelect);
      const ready = screen.queryByTestId<HTMLButtonElement>(lobbyTestid.ready);
      if (select !== null && ready !== null && !select.disabled && select.value === "d-one") readyWithDeck.push(!ready.disabled);
    });
    watch.observe(document.body, { subtree: true, childList: true, attributes: true });
    show();
    await picker(lobbyTestid.deckSelect, "d-one");
    await waitFor(() => {
      expect(readyWithDeck).not.toHaveLength(0);
    }, SLOW);
    watch.disconnect();
    expect(readyWithDeck[0]).toBe(true);
  });

  it("R9176000 R5801001 a refused pick with none held is not remembered, and the picker goes back to the default", async () => {
    remembered("d-two");
    const server = serveThree([duel("bo1")], (call) =>
      call.method === "POST" && call.path === PICK ? refusal(422, "loadout_invalid", "That deck does not pass the deck rules.") : undefined,
    );
    show();
    const select = await picker(lobbyTestid.deckSelect, "d-two");
    fireEvent.change(select, { target: { value: "d-three" } });
    expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent("That deck does not pass the deck rules.");
    await picker(lobbyTestid.deckSelect, "d-two");
    expect(readChallengeChoice().deckId).toBe("d-two");

    remembered("d-gone");
    fireEvent.click(screen.getByTestId(lobbyTestid.ready));
    await waitFor(() => {
      expect(server.to("POST", PICK)).toHaveLength(2);
      expect(screen.getByTestId(lobbyTestid.ready)).toBeEnabled();
    }, SLOW);
    expect(readChallengeChoice().deckId).toBe("d-gone");
    expect(server.to("POST", READY)).toHaveLength(0);
  });

  it("R9176000 a classic 1v1 room's join card starts on the remembered deck and remembers the one it joins with; a refused join remembers nothing", async () => {
    const roomJoin = `/api/rooms/${CODE}/join`;
    const room = (mode: "bo1" | "bo3"): LobbyRead => ({ kind: "room", code: CODE, mode, host: { profileId: "p-ana", username: "Ana#1" } });
    const joined = { status: 200, body: { matchId: "m-8", seriesId: null, code: CODE, seat: "p2", mode: "bo1" } };
    remembered("d-two", "t-two");
    let joins = 0;
    const server = serveThree([room("bo1")], (call) => {
      if (call.method !== "POST" || call.path !== roomJoin) return undefined;
      joins += 1;
      return joins > 1 ? joined : refusal(409, "full", "This room is full.");
    });
    show();
    const card = await screen.findByTestId(lobbyTestid.joinCard, undefined, SLOW);
    const select = await picker(lobbyTestid.deckSelect, "d-two");
    fireEvent.change(select, { target: { value: "d-three" } });
    fireEvent.click(within(card).getByTestId(lobbyTestid.joinRoom));
    expect(await within(card).findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent("This room is full.");
    expect(readChallengeChoice()).toEqual({ mode: "random", deckId: "d-two", trioId: "t-two" });
    fireEvent.click(within(card).getByTestId(lobbyTestid.joinRoom));
    await waitFor(() => {
      expect(window.location.pathname).toBe("/match/m-8");
    }, SLOW);
    expect(server.to("POST", roomJoin)[1]?.body).toEqual({ mode: "bo1", deckId: "d-three" });
    expect(readChallengeChoice()).toEqual({ mode: "random", deckId: "d-three", trioId: "t-two" });
    cleanup();

    at(`/lobby/${CODE}`);
    serveThree([room("bo3")]);
    show();
    await picker(lobbyTestid.trioSelect, "t-two");
  });

  it("R9176000 a duel's pick leaves the co-op memory alone, and a co-op or 2v2 pick leaves the challenge memory alone", async () => {
    window.localStorage.setItem(COOP_DECK_KEY, "random");
    remembered("d-one");
    const duelServer = serveThree([duel("bo1")]);
    show();
    fireEvent.change(await picker(lobbyTestid.deckSelect, "d-one"), { target: { value: "d-two" } });
    await waitFor(() => {
      expect(readChallengeChoice().deckId).toBe("d-two");
    }, SLOW);
    expect(duelServer.to("POST", PICK)).toHaveLength(1);
    expect(window.localStorage.getItem(COOP_DECK_KEY)).toBe("random");
    cleanup();

    for (const settings of [{ format: "coop", difficulty: "easy" }, { format: "2v2" }] as const) {
      window.localStorage.setItem(COOP_DECK_KEY, "random");
      const server = serveThree([lobby({ settings })]);
      show();
      fireEvent.change(await picker(lobbyTestid.deckSelect, "random"), { target: { value: "d-three" } });
      await waitFor(() => {
        expect(server.to("POST", PICK)).toHaveLength(1);
      }, SLOW);
      expect(window.localStorage.getItem(COOP_DECK_KEY)).toBe("d-three");
      expect(readChallengeChoice()).toEqual({ mode: "random", deckId: "d-two", trioId: null });
      cleanup();
    }
  });
});

describe("a guest in the lobby (R10420003)", () => {
  const KEY = `${DEVICE_KEY_PREFIX}guest`;

  function showGuest(): void {
    clearSession();
    keepGuest(KEY);
    render(<LobbyScreen token={KEY} code={CODE} />);
  }

  afterEach(forgetGuest);

  it("R10420003 a guest picks among the ready-made decks and gets Ready, and asks for nothing an account has", async () => {
    const server = serve([lobby({ you: "guest", settings: { format: "duel", mode: "bo1" } })]);
    showGuest();
    const picker = await screen.findByTestId<HTMLSelectElement>(lobbyTestid.deckSelect, undefined, SLOW);
    expect([...picker.options].map((option) => option.value)).toEqual(READY_DECKS.map((deck) => deck.id));
    fireEvent.change(picker, { target: { value: "blitz" } });
    await waitFor(() => {
      expect(server.to("POST", `/api/lobbies/${CODE}/pick`)[0]?.body).toEqual({ mode: "bo1", readyDeck: "blitz" });
    }, SLOW);
    await waitFor(() => {
      expect(screen.getByTestId(lobbyTestid.ready)).toBeEnabled();
    }, SLOW);
    fireEvent.click(screen.getByTestId(lobbyTestid.ready));
    await waitFor(() => {
      expect(server.to("POST", `/api/lobbies/${CODE}/ready`)[0]?.body).toEqual({ ready: true });
    }, SLOW);
    expect(server.calls.filter((call) => !call.path.startsWith("/api/lobbies/")).map((call) => call.path)).toEqual([]);
    expect(new Set(server.calls.map((call) => call.headers.authorization))).toEqual(new Set([`Device ${KEY}`]));
    expect(window.localStorage.getItem(CHALLENGE_CHOICE_KEY), "no account's deck is remembered").toBeNull();
  });

  it("R10420003 a guest's seat names their deck, not its id", async () => {
    const ready = seat({ role: "guest", player: BO, state: "ready", deck: "blitz" });
    serve([lobby({ you: "guest", settings: { format: "duel", mode: "bo1" }, seats: [seat(), ready] })]);
    showGuest();
    expect(await screen.findByText("Blitz ·", undefined, SLOW)).toBeInTheDocument();
  });

  it("R10420003 All random asks a guest for no deck", async () => {
    const server = serve([lobby({ you: "guest" })]);
    showGuest();
    fireEvent.click(await screen.findByTestId(lobbyTestid.ready, undefined, SLOW));
    await waitFor(() => {
      expect(server.to("POST", `/api/lobbies/${CODE}/pick`)[0]?.body).toEqual({ mode: "random" });
    }, SLOW);
  });

  it("R10420003 a host's change to a mode that needs an account is said, and Ready is off", async () => {
    serve([lobby({ you: "guest", settings: { format: "duel", mode: "bo3" } })]);
    showGuest();
    expect(await screen.findByTestId(lobbyTestid.needsAccount, undefined, SLOW)).toHaveTextContent("Conquest needs an account. Ask the host for another mode.");
    expect(screen.getByTestId(lobbyTestid.ready)).toBeDisabled();
    expect(screen.getByTestId(lobbyTestid.leave)).toBeEnabled();
  });

  it("R10637001 a guest brings a ready-made deck or a random one to co-op and a 2v2", async () => {
    for (const settings of [{ format: "coop", difficulty: "easy" }, { format: "2v2" }] as const) {
      window.localStorage.setItem(COOP_DECK_KEY, "d-saved");
      const server = serve([lobby({ you: "guest", settings })]);
      showGuest();
      const picker = await screen.findByTestId<HTMLSelectElement>(lobbyTestid.deckSelect, undefined, SLOW);
      expect(screen.queryByTestId(lobbyTestid.needsAccount)).toBeNull();
      expect([...picker.options].map((option) => option.value)).toEqual(["random", ...READY_DECKS.map((deck) => deck.id)]);
      fireEvent.change(picker, { target: { value: "blitz" } });
      await waitFor(() => {
        expect(server.to("POST", `/api/lobbies/${CODE}/pick`).map((call) => call.body)).toEqual([{ readyDeck: "blitz" }]);
      }, SLOW);
      expect(window.localStorage.getItem(COOP_DECK_KEY), "an account's own deck stays remembered").toBe("d-saved");
      await waitFor(() => {
        expect(picker).toBeEnabled();
      }, SLOW);
      fireEvent.change(screen.getByTestId(lobbyTestid.deckSelect), { target: { value: "random" } });
      await waitFor(() => {
        expect(server.to("POST", `/api/lobbies/${CODE}/pick`)[1]?.body).toEqual({ random: true });
      }, SLOW);
      cleanup();
    }
  });

  it("R10637001 a ready-made deck the server holds for a guest is not sent again with Ready", async () => {
    const held = lobby({ you: "guest", settings: { format: "coop", difficulty: "easy" }, yourPick: { mode: "bo1", readyDeck: "blitz" } });
    const server = serve([held]);
    showGuest();
    expect(await screen.findByTestId(lobbyTestid.deckSelect, undefined, SLOW)).toHaveValue("blitz");
    fireEvent.click(screen.getByTestId(lobbyTestid.ready));
    await waitFor(() => {
      expect(server.to("POST", `/api/lobbies/${CODE}/ready`)).toHaveLength(1);
    }, SLOW);
    expect(server.to("POST", `/api/lobbies/${CODE}/pick`)).toHaveLength(0);
  });

  it("R10637000 a guest hosts and readies Jlore Jlards where it is open", async () => {
    for (const open of [true, false]) {
      noteJlardsOpen(open);
      serve([lobby({ settings: { format: "duel", mode: "bo1" } })]);
      showGuest();
      const modes = await screen.findByTestId<HTMLSelectElement>(lobbyTestid.settings, undefined, SLOW);
      expect([...modes.options].map((option) => option.value).sort()).toEqual(open ? ["bo1", "jlards", "random"] : ["bo1", "random"]);
      cleanup();
    }
    const server = serve([lobby({ you: "guest", settings: { format: "duel", mode: "jlards" } })]);
    showGuest();
    fireEvent.click(await screen.findByTestId(lobbyTestid.ready, undefined, SLOW));
    await waitFor(() => {
      expect(server.to("POST", `/api/lobbies/${CODE}/pick`)[0]?.body).toEqual({ mode: "jlards" });
    }, SLOW);
    noteJlardsOpen(null);
  });

  it("R10420003 with a seat free, a guest has the link to send and no friends to ask", async () => {
    const server = serve([lobby({ seats: [seat(), seat({ role: "guest", player: null })] })]);
    showGuest();
    fireEvent.click(await screen.findByTestId(lobbyTestid.invite, undefined, SLOW));
    expect(document.activeElement).toHaveTextContent("Invite");
    expect(screen.getByText("Send a friend the link or the code to play them here.")).toBeInTheDocument();
    expect(server.to("GET", "/api/friends")).toHaveLength(0);
  });

  it("R10420003 a lobby no guest may enter says it needs an account, and a sign-in comes back to it", async () => {
    serve([refusal(403, "device_forbidden", "this needs an account; sign up to use it")]);
    showGuest();
    const card = await screen.findByTestId(lobbyTestid.needsAccount, undefined, SLOW);
    expect(card).toHaveTextContent("This lobby needs an account.");
    fireEvent.click(within(card).getByRole("link", { name: "Sign in" }));
    expect(window.location.pathname).toBe("/login");
    expect(readRoomLink()?.code).toBe(CODE);
  });
});
