// `/match/<id>`: the board specs 05 and 06 drive, with the socket faked. A `view` frame with no `legal`
// leaves `waitForMyTurn` waiting forever, so the route says so out loud (SURFACE §11.3); legality is
// the engine's (BUILD M5-T2, CLAUDE.md rule 7).

import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { act, cleanup, fireEvent, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import type { ReactElement } from "react";

import { registeredCatalog } from "@jackioh/engine";
import type { ActionBody, PlayerView } from "@jackioh/shared";

import { DEVICE_KEY_PREFIX, DISCONNECT_GRACE_SECONDS, MATCH_OVER_CLOSE_CODE, MULLIGAN_CLOCK_MS, POST_GAME_FRAME_VERSION, RANK_STREAK_FLAME_LENGTH as N, SEAT_TAKEN_CLOSE_CODE, SERIES_MAX_GAMES, SERIES_POLL_SECONDS, SERIES_WINS_NEEDED, TURN_CLOCK_STEP_SECONDS, WS_CLOSE_ACCOUNT_FULL, WS_CLOSE_ADDRESS_FULL, WS_CLOSE_NOT_FOUND } from "@jackioh/server-config";
import { CASUAL_LINE_EVERY_GAMES, noteCasualGame } from "../net/casualGame.ts";

import { setAudioEngineForTests } from "../audio/engine.ts";
import { resetAudioSettingsForTests } from "../audio/settings.ts";
import { fakeAudioEngine, type FakeAudioEngine } from "../audio/test/fakeAudio.ts";
import { shellTestid } from "../auth/testids.ts";
import { COARSE_POINTER_QUERY } from "../breakpoints.ts";
import { HAPTIC_PATTERNS, resetSharedHapticsForTests } from "../haptics/haptics.ts";
import { resetHapticsSettingsForTests } from "../haptics/settings.ts";
import { MATCH_RANKS_READ_ATTEMPTS, MATCH_RANKS_RETRY_MS } from "../game/config.ts";
import { resetProficiencySyncForTests, useProficiencyAccountSync, type ProficiencyAccountApi } from "../cards/proficiencySync.ts";
import { __resetWalletForTests } from "../economy/wallet.ts";
import type { Account } from "../net/gate.ts";

import { DRAG_THRESHOLD_PX } from "../game/drag/model.ts";
import { NOT_CONNECTED_ERROR, VOIDED_CLOSE_CODE, type SocketLike } from "../game/net.ts";
import { baseView, card, emptySide, opponentModifiers, pendingFor, unit, yourModifiers } from "../test/fixtures.ts";
import { formatClock } from "../game/Clock.tsx";
import { minuteSecondText } from "../game/countWords.ts";
import { TURN_CLOCK_FINAL_MS, TURN_CLOCK_LAST_MS } from "../game/clockConstants.ts";
import { reportBotTestid } from "../bots/testids.ts";
import { leaveMatchTestid } from "../game/ConfirmLeaveMatch.tsx";
import { connectionWords, watchConnectionWords } from "../game/connectionWords.ts";
import { modifierListTestid } from "../game/ModifierList.tsx";
import { resultRevealMs } from "../game/Result.tsx";
import { streakWords } from "../rank/StreakFlame.tsx";
import MatchRoute, { matchTestid, promptHolderOf, withoutToken } from "./match.tsx";
import { resetLocaleForTests, setLocale, t } from "../i18n/i18n.ts";
import { currentTitleFor } from "../net/head.ts";
import { navigate, paths, usePathname } from "../net/navigate.ts";
import { faceTestid } from "../profile/ProfileFace.tsx";
import { rankMovesTestid } from "../rank/RankMoves.tsx";
import { replayTestid } from "../replay/ReplayPlayer.tsx";
import { gifTestid } from "../replay/ShareGif.tsx";
import { writeSettings } from "../settings/index.ts";
import { dropPlayerStatsCache, readPlayerStats } from "../stats/store.ts";
import { sidelineTestid } from "../sideline/testids.ts";
import { pressBack } from "../test/history.ts";
import { foldedReplaySteps } from "../test/replay.ts";
import { signIn } from "../test/stubServer.ts";
import { settle } from "../test/settle.ts";
import { restoreWakeLock, stubWakeLock, type WakeLockStub } from "../test/wakeLock.ts";
import { readSheet, resetVisibility, setVisibility } from "../test/setup.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { SKELETON_DELAY_MS } from "../skeleton/Skeleton.tsx";
import { navTestid } from "./nav.tsx";
import { rematchTestid } from "./Rematch.tsx";

vi.mock("../net/navigate.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/navigate.ts")>();
  return { ...actual, navigate: vi.fn() };
});

// R768000: "Share the last turn" makes a GIF at once; the export itself is `gif/export.test.ts`'s.
vi.mock("../replay/gif/export.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../replay/gif/export.ts")>();
  return { ...actual, exportGif: vi.fn(() => new Promise(() => undefined)), canShareFile: vi.fn(() => false), shareGif: vi.fn() };
});

class FakeSocket implements SocketLike {
  readyState = 0;
  onopen: ((event: unknown) => void) | null = null;
  onmessage: ((event: { data: unknown }) => void) | null = null;
  onclose: ((event: { code: number; reason: string; wasClean: boolean }) => void) | null = null;
  onerror: ((event: unknown) => void) | null = null;
  readonly sent: string[] = [];

  constructor(readonly url: string) {}

  send(data: string): void {
    this.sent.push(data);
  }

  close(): void {
    this.readyState = 3;
  }

  frames(): Record<string, unknown>[] {
    return this.sent.map((text) => JSON.parse(text) as Record<string, unknown>);
  }
}

let sockets: FakeSocket[] = [];

function socketFactory(url: string): SocketLike {
  const socket = new FakeSocket(url);
  sockets.push(socket);
  return socket;
}

function live(): FakeSocket {
  const last = sockets.at(-1);
  if (last === undefined) throw new Error("no socket was opened");
  return last;
}

/** Open the socket and push one view, the way the actor does on attach (§9.5). */
function attach(extra: Record<string, unknown> = {}): void {
  act(() => {
    live().readyState = 1;
    live().onopen?.({});
    live().onmessage?.({
      data: JSON.stringify({ type: "view", view: baseView({ viewer: "p1", active: "p1" }), ...extra }),
    });
  });
}

/** A replay's pages are asked as the stored session (R194), not the route's `token`; cleared as the test ends. */
function signInForReplay(): void {
  signIn("tok");
  onTestFinished(() => {
    window.localStorage.clear();
  });
}

function pushView(view: PlayerView): void {
  act(() => {
    live().onmessage?.({ data: JSON.stringify({ type: "view", view, legal: [] }) });
  });
}

beforeEach(() => {
  sockets = [];
  // R5489000: the paid-game announcement dedupes by game id for the page's lifetime; a new test is a new page.
  __resetWalletForTests();
  vi.stubGlobal(
    "fetch",
    vi.fn(() =>
      Promise.resolve({
        ok: true,
        status: 200,
        text: () => Promise.resolve(JSON.stringify({ version: "v1", defs: {} })),
      } as unknown as Response),
    ),
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("the networked board", () => {
  it("renders the board from the view alone, and names the frame that is missing", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();

    // §10.8's view is enough to draw the board.
    expect(screen.getByTestId("hero-you")).toBeInTheDocument();
    expect(screen.getByTestId("hero-opponent")).toBeInTheDocument();
    expect(screen.getByTestId("zone-you-units-1")).toBeInTheDocument();
    expect(screen.getByTestId("zone-you-backrow-5")).toBeInTheDocument();

    // ...and not enough to click anything, which is the gap the notice names.
    expect(screen.getByTestId("missing-legal-frame")).toBeInTheDocument();
    expect(screen.getByTestId("end-turn")).toBeDisabled();
  });

  it("comes alive on a view that carries the list, and the click goes out as an `action`", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();

    const legal: ActionBody[] = [{ type: "endTurn" }];
    act(() => {
      live().onmessage?.({
        data: JSON.stringify({ type: "view", view: baseView({ viewer: "p1", active: "p1" }), legal }),
      });
    });

    expect(screen.queryByTestId("missing-legal-frame")).toBeNull();
    const endTurn = screen.getByTestId("end-turn");
    expect(endTurn).not.toBeDisabled();

    fireEvent.click(endTurn);
    const sent = live().frames().at(-1) as { type: string; action: Record<string, unknown> };
    expect(sent.type).toBe("action");
    expect(sent.action.type).toBe("endTurn");
    expect(typeof sent.action.nonce).toBe("string");
  });

  it("R9058000 a finished online match's last way out is Main menu, which goes to /play and is not the primary", async () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ view: baseView({ viewer: "p1", active: "p1", result: { winner: "p1", reason: "hero-death" } }) });

    const menu = await screen.findByTestId("result-back");
    expect(menu).toHaveAccessibleName("Main menu");
    expect(menu).toHaveAttribute("data-route", paths.play);
    // The panel's first action wears the primary (buttons.css).
    expect(menu.matches(".result-overlay__actions > :first-child")).toBe(false);
    const buttons = [...(menu.parentElement?.querySelectorAll(":scope > button") ?? [])];
    expect(buttons.slice(buttons.indexOf(menu) + 1).map((button) => button.textContent)).toEqual(["View the board"]);

    vi.mocked(navigate).mockClear();
    fireEvent.click(menu);
    expect(vi.mocked(navigate)).toHaveBeenCalledWith("/play");
  });

  it("R9058000 a refused match offers Back to Play, and a refusal mid-game says Head back to Play", async () => {
    const logged = vi.spyOn(console, "error").mockImplementation(() => undefined);
    onTestFinished(() => {
      logged.mockRestore();
    });
    const refuse = (): void => {
      act(() => {
        live().onclose?.({ code: FORBIDDEN_CLOSE, reason: "", wasClean: true });
      });
    };

    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    refuse();
    // R9575000: the account is read first, and names no match here.
    await screen.findByTestId("match-refused");
    expect(within(screen.getByTestId("match-connecting")).getByRole("link", { name: "Back to Play" })).toHaveAttribute("href", "/play");
    cleanup();

    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    refuse();
    expect(document.body.textContent).toContain("Head back to Play.");
    expect(document.body.textContent).not.toContain("lobby");
  });

  /** #1378: a failed network never leaves the board naming def ids. */
  it("#1378 names the board's cards from the shipped catalog on the first view, asking for no catalog, while every request fails", () => {
    const requests = vi.fn((input: unknown) => Promise.reject(new TypeError(`Failed to fetch ${String(input)}`)));
    vi.stubGlobal("fetch", requests);

    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({
      view: baseView({
        viewer: "p1",
        active: "p1",
        you: emptySide("p1", { hand: [card({ instanceId: "h-1378", defId: "core-002" })] }),
      }),
      legal: [{ type: "endTurn" }],
    });

    expect(screen.getByTestId("hand-card-h-1378").querySelector(".card-name")?.textContent).toBe(
      registeredCatalog()["core-002"]?.name,
    );
    expect(requests.mock.calls.map(([url]) => String(url)).filter((url) => /\/api\/catalog$/u.test(url))).toEqual([]);
  });

  it("shows a holding panel until the first view lands", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    expect(screen.getByTestId("match-connecting")).toBeInTheDocument();
    expect(screen.queryByTestId("hero-you")).toBeNull();
  });

  it("relays the actor's refusal verbatim (§9.3)", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    act(() => {
      live().onmessage?.({
        data: JSON.stringify({
          type: "error",
          code: "illegal_action",
          message: "it is not your turn",
          nonce: "n1",
        }),
      });
    });
    expect(screen.getByTestId("action-error")).toHaveTextContent("it is not your turn");
  });

  it("publishes the seat on window.__jackioh, as e2e/support/types.ts expects", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    const handle = (window as unknown as { __jackioh?: { seat?: string; seed?: string } }).__jackioh;
    expect(handle?.seat).toBe("p1");
    // And no seed: the server never sends one, because (seed, log) is the library order (§9.3).
    expect(handle?.seed).toBe("");
  });
});

describe("R8750000 a networked match's Disenchant drag", () => {
  it("R8750000 a networked match sends the disenchant once", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({
      view: baseView({
        viewer: "p1",
        active: "p1",
        you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-005", disenchantable: true })] }),
        opponent: emptySide("p2", { hand: { count: 3 }, units: [unit("p2", { instanceId: "e1" }), null, null, null, null] }),
      }),
      legal: [
        { type: "play", instanceId: "h1", targets: [{ pick: "instance", instanceId: "e1" }] },
        { type: "disenchant", instanceId: "h1" },
      ],
    });
    let under: Element[] = [];
    document.elementsFromPoint = (() => under) as Document["elementsFromPoint"];
    onTestFinished(() => {
      delete (document as Partial<Document>).elementsFromPoint;
      document.documentElement.removeAttribute("data-dragging");
    });

    const source = screen.getByTestId("hand-card-h1");
    under = [source];
    fireEvent.pointerDown(source, { pointerId: 1, button: 0, clientX: 200, clientY: 400 });
    fireEvent.pointerMove(window, { pointerId: 1, clientX: 200, clientY: 400 - DRAG_THRESHOLD_PX });
    const mark = document.querySelector('[data-testid="graveyard-you"] > .pile-drop');
    if (mark === null) throw new Error("no drop area");
    under = [mark];
    fireEvent.pointerMove(window, { pointerId: 1, clientX: 200, clientY: 360 });
    fireEvent.pointerUp(window, { pointerId: 1, button: 0, clientX: 200, clientY: 360 });

    const actions = live().frames().filter((frame) => frame.type === "action") as { action: Record<string, unknown> }[];
    expect(actions.map(({ action }) => ({ type: action.type, instanceId: action.instanceId }))).toEqual([{ type: "disenchant", instanceId: "h1" }]);
  });
});

describe("R6371000 the game's format badge", () => {
  const frame = (extra: Record<string, unknown> = {}): void => {
    act(() => {
      live().onmessage?.({ data: JSON.stringify({ type: "portraits", p1: "gary", p2: "shredder", ...extra }) });
    });
  };

  it("R6371000 the board's rail names the format the server sent, a drawn Random format as the one drawn", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    expect(screen.queryByTestId(matchTestid.format)).toBeNull();
    frame({ format: "core" });
    expect(screen.getByTestId(matchTestid.format)).toHaveTextContent("Core");
    // The server drew it from a Random pick: the frame names what was drawn, and a reconnect names it again.
    frame({ format: "stinkyscape" });
    expect(screen.getByTestId(matchTestid.format)).toHaveTextContent("Stinkyscape");
    expect(screen.getByTestId(matchTestid.format).getAttribute("data-format")).toBe("stinkyscape");
  });

  it("R6371000 a game that names none, or All sets, wears no badge", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    frame();
    expect(screen.queryByTestId(matchTestid.format)).toBeNull();
    frame({ format: "all" });
    expect(screen.queryByTestId(matchTestid.format)).toBeNull();
  });
});

describe("the series banner on a series game (R259)", () => {
  /** A Conquest game's series, as `GET /api/matches/:id/series` answers it. */
  function seriesAnswer(over: boolean): Record<string, unknown> {
    const decks = [0, 1, 2].map((slot) => ({
      slot,
      name: `Deck ${String(slot + 1)}`,
      cards: [],
      won: over && slot === 0,
      games: slot === 0 ? 1 : 0,
    }));
    return {
      series: {
        id: "series-1",
        status: over ? "picking" : "playing",
        gameNo: over ? 2 : 1,
        winsNeeded: SERIES_WINS_NEEDED,
        maxGames: SERIES_MAX_GAMES,
        pickDeadline: null,
        now: 0,
        currentMatchId: over ? null : "m-1",
        ranked: true,
        you: { seat: "p1", wins: over ? 1 : 0, trioName: "Main trio", decks, pick: null, autoPick: false },
        opponent: { wins: 0, decks: decks.map(({ slot }) => ({ slot, won: false })), picked: false },
        games: [],
        result: null,
      },
    };
  }

  it("R259 shows the score, and once the game is over the way on to the next game", async () => {
    let gameOver = false;
    vi.stubGlobal(
      "fetch",
      vi.fn((url: string) =>
        Promise.resolve({
          ok: true,
          status: 200,
          text: () =>
            Promise.resolve(
              JSON.stringify(url.includes("/api/matches/m-1/series") ? seriesAnswer(gameOver) : { version: "v1", defs: {} }),
            ),
        } as unknown as Response),
      ),
    );
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();

    const banner = await screen.findByTestId("series-banner");
    expect(banner).toHaveTextContent("You 0 – 0 Opponent");
    expect(screen.queryByTestId("series-banner-continue")).toBeNull();

    gameOver = true;
    act(() => {
      live().onmessage?.({
        data: JSON.stringify({
          type: "view",
          view: baseView({ viewer: "p1", active: "p1", result: { winner: "p1", reason: "hero-death" } }),
        }),
      });
    });

    const next = await screen.findByTestId("series-banner-continue");
    expect(next).toHaveTextContent("Continue to game 2");
    expect(next).toHaveAttribute("href", "/series/series-1");
    expect(screen.getByTestId("series-banner")).toHaveTextContent("You 1 – 0 Opponent");
  });

  it("shows no banner on a game that is not in a series", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn((url: string) =>
        Promise.resolve({
          ok: true,
          status: 200,
          text: () => Promise.resolve(JSON.stringify(url.includes("/series") ? { series: null } : { version: "v1", defs: {} })),
        } as unknown as Response),
      ),
    );
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    await act(async () => {
      await Promise.resolve();
    });

    expect(screen.queryByTestId("series-banner")).toBeNull();
  });
});

describe("withoutToken", () => {
  /** Printing the URL raw would put a live bearer token on screen and in the DOM. */
  it("strips the access token from the socket URL it displays", () => {
    const withToken =
      "wss://jackioh.com/ws/match?token=eyJhbGciOiJFUzI1NiJ9.SECRET.sig&matchId=abc";
    const shown = withoutToken(withToken);
    expect(shown).not.toContain("SECRET");
    expect(shown).not.toContain("token=");
    expect(shown).toContain("wss://jackioh.com/ws/match");
  });

  it("returns an unparseable value unchanged rather than throwing", () => {
    expect(withoutToken("not a url")).toBe("not a url");
  });
});

describe("R268 the mulligan clock beside End turn", () => {
  it("shows the one mulligan countdown on both sides, to the seat still choosing and to the one that is ready", () => {
    for (const mulligan of [
      { youReady: false, opponentReady: false },
      { youReady: true, opponentReady: false, kept: [] },
    ]) {
      render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
      const view = baseView({ viewer: "p1", active: "p1", turn: 0, phase: "mulligan", clockMs: 30_000, mulligan });
      act(() => {
        live().onopen?.({});
        live().onmessage?.({ data: JSON.stringify({ type: "view", view }) });
      });
      for (const id of ["clock-you", "clock-opponent"]) {
        const line = screen.getByTestId(id);
        expect(line, id).toHaveAttribute("data-kind", "mulligan");
        expect(line, id).toHaveAttribute("data-total-ms", String(MULLIGAN_CLOCK_MS));
        expect(line, id).toHaveTextContent("0:30");
      }
      cleanup();
      sockets = [];
    }
  });

  it("counts the mulligan window down between clock frames, off the frame's own deadline", () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "setTimeout", "clearTimeout", "performance", "Date"] });
    try {
      render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
      const now = 1_000_000;
      const view = baseView({ viewer: "p2", active: "p1", turn: 0, phase: "mulligan", clockMs: MULLIGAN_CLOCK_MS, mulligan: { youReady: true, opponentReady: false, kept: [] } });
      act(() => {
        live().onopen?.({});
        live().onmessage?.({ data: JSON.stringify({ type: "view", view }) });
        live().onmessage?.({
          data: JSON.stringify({
            type: "clock",
            now,
            clocks: { turnDeadline: null, promptDeadline: now + MULLIGAN_CLOCK_MS, graceDeadline: { p1: null, p2: null }, ceilingAt: now + 3_600_000 },
          }),
        });
      });
      expect(screen.getByTestId("clock-you")).toHaveTextContent(minuteSecondText(MULLIGAN_CLOCK_MS / 1000));
      act(() => {
        vi.advanceTimersByTime(10_000);
      });
      for (const id of ["clock-you", "clock-opponent"]) {
        expect(screen.getByTestId(id), id).toHaveTextContent(minuteSecondText(MULLIGAN_CLOCK_MS / 1000 - 10));
      }
    } finally {
      vi.useRealTimers();
    }
  });

  it("R79 counts an open engine prompt down in its dialog off the clock frame, whatever the device's clock says", () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "setTimeout", "clearTimeout", "performance", "Date"] });
    try {
      const leftMs = 23_000;
      // The server's frames: a prompt on its holder's own turn is under the turn clock, one off turn has its own.
      const cases = (["p1", "p2"] as const).flatMap((active) => [-600_000, 0, 600_000].map((skewMs) => ({ active, skewMs })));
      for (const { active, skewMs } of cases) {
        const where = `${active}'s turn, device clock ${String(skewMs)} ms off`;
        render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
        const now = Date.now() - skewMs;
        const pending = pendingFor("discover", [{ key: "mode:core-043", label: "Flood", defId: "core-043" }]);
        act(() => {
          live().onopen?.({});
          live().onmessage?.({ data: JSON.stringify({ type: "view", view: baseView({ viewer: "p1", active, pending }), legal: [] }) });
          live().onmessage?.({
            data: JSON.stringify({
              type: "clock",
              now,
              clocks: {
                turnDeadline: active === "p1" ? now + leftMs : null,
                promptDeadline: active === "p1" ? null : now + leftMs,
                graceDeadline: { p1: null, p2: null },
                ceilingAt: now + 3_600_000,
              },
            }),
          });
        });
        expect(screen.getByTestId("prompt-countdown"), where).toHaveTextContent(formatClock(leftMs));
        act(() => {
          vi.advanceTimersByTime(5_000);
        });
        expect(screen.getByTestId("prompt-countdown"), where).toHaveTextContent(formatClock(leftMs - 5_000));
        cleanup();
      }
    } finally {
      vi.useRealTimers();
    }
  });

  it("once the window closes, the clock is the active player's turn clock again", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    act(() => {
      live().onopen?.({});
      live().onmessage?.({ data: JSON.stringify({ type: "view", view: baseView({ viewer: "p1", active: "p2", clockMs: 60_000 }) }) });
    });
    expect(screen.getByTestId("clock-you")).toHaveTextContent("—");
    expect(screen.getByTestId("clock-opponent")).toHaveTextContent("1:00");
    expect(screen.getByTestId("clock-opponent")).not.toHaveAttribute("data-kind", "mulligan");
  });
});

describe("R439 the turn clock's last 30 seconds beside End turn", () => {
  /** R10197000: the turn clock's first step, which turn 4 runs on. */
  const firstStepMs = (TURN_CLOCK_STEP_SECONDS[0] ?? 0) * 1000;

  function clockFrame(now: number, ms: number | null): string {
    return JSON.stringify({
      type: "clock",
      now,
      clocks: {
        turnDeadline: ms === null ? null : now + ms,
        promptDeadline: null,
        graceDeadline: { p1: null, p2: null },
        ceilingAt: now + 3_600_000,
      },
    });
  }

  function clockRoot(): Element | null {
    return document.querySelector(".turn-mechanism .clock");
  }

  it("R439 counts the turn clock down between the server's frames and turns urgent at 30 seconds", () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "setTimeout", "clearTimeout", "performance", "Date"] });
    try {
      render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
      const now = 1_000_000;
      act(() => {
        live().onopen?.({});
        live().onmessage?.({ data: JSON.stringify({ type: "view", view: baseView({ viewer: "p1", active: "p1", turn: 3 }) }) });
        live().onmessage?.({ data: clockFrame(now, TURN_CLOCK_FINAL_MS + 5_000) });
      });
      expect(screen.getByTestId("clock-you")).toHaveAttribute("data-kind", "turn");
      expect(clockRoot()).toHaveAttribute("data-clock-urgency", "none");

      act(() => {
        vi.advanceTimersByTime(5_000);
      });
      expect(clockRoot()).toHaveAttribute("data-clock-urgency", "final");
      expect(clockRoot()).toHaveAttribute("data-clock-side", "you");
      expect(screen.getByTestId("clock-you")).toHaveTextContent(formatClock(TURN_CLOCK_FINAL_MS));
      expect(screen.getByTestId("turn-clock-fuse")).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it("R10197000 the match board's clock reads its full length from the view's turn", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    act(() => {
      live().onopen?.({});
      live().onmessage?.({ data: JSON.stringify({ type: "view", view: baseView({ viewer: "p1", active: "p1", turn: 13 }) }) });
      live().onmessage?.({ data: clockFrame(1_000_000, 90_000) });
    });
    expect(screen.getByTestId("turn-clock")).toHaveAttribute("data-total-ms", "90000");
    act(() => {
      live().onmessage?.({ data: JSON.stringify({ type: "view", view: baseView({ viewer: "p1", active: "p2", turn: 6 }) }) });
      live().onmessage?.({ data: clockFrame(1_001_000, 60_000) });
    });
    expect(screen.getByTestId("turn-clock")).toHaveAttribute("data-total-ms", "60000");
  });

  it("R439 a view on the next turn never reads the last turn's deadline, even before its own frame lands", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    const now = 1_000_000;
    act(() => {
      live().onopen?.({});
      live().onmessage?.({ data: JSON.stringify({ type: "view", view: baseView({ viewer: "p1", active: "p2", turn: 3 }) }) });
      live().onmessage?.({ data: clockFrame(now, TURN_CLOCK_LAST_MS / 2) });
    });
    expect(clockRoot()).toHaveAttribute("data-clock-side", "opponent");
    expect(clockRoot()).toHaveAttribute("data-clock-urgency", "last10");

    // The viewer's turn begins: its view first, the server's fresh frame just after.
    act(() => {
      live().onmessage?.({
        data: JSON.stringify({ type: "view", view: baseView({ viewer: "p1", active: "p1", turn: 4, clockMs: firstStepMs }) }),
      });
    });
    expect(clockRoot(), "the old turn's 5 seconds are not the new turn's").toHaveAttribute("data-clock-urgency", "none");
    expect(screen.getByTestId("clock-you")).toHaveTextContent(formatClock(firstStepMs));

    act(() => {
      live().onmessage?.({ data: clockFrame(now + 1_000, firstStepMs) });
    });
    expect(clockRoot()).toHaveAttribute("data-clock-urgency", "none");
    expect(screen.getByTestId("clock-you")).toHaveAttribute("data-kind", "turn");
  });

  it("R439 a finished game runs no clock and warns nobody", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    act(() => {
      live().onopen?.({});
      live().onmessage?.({
        data: JSON.stringify({
          type: "view",
          view: baseView({ viewer: "p1", active: "p1", phase: "over", result: { winner: "p2", reason: "hero-death" } }),
        }),
      });
      live().onmessage?.({ data: clockFrame(1_000_000, TURN_CLOCK_LAST_MS) });
    });
    expect(clockRoot()).toHaveAttribute("data-clock-urgency", "none");
    expect(screen.queryByTestId("turn-clock-fuse")).toBeNull();
  });

  /** `.hand-you::before` as the real sheets compute it: jsdom resolves the `:has()` against the mounted board. */
  function heartbeat(): { name: string; duration: string } {
    const hand = document.querySelector(".hand-you");
    if (hand === null) throw new Error("the viewer's hand is not on the board");
    const style = window.getComputedStyle(hand, "::before");
    return { name: style.animationName, duration: style.animationDuration };
  }

  /** Vitest stubs CSS imports, so the sheets go in by hand; without motion.css's `--ease-out` jsdom drops the animation. */
  function withClockSheets(): void {
    const sheet = document.createElement("style");
    sheet.textContent = `${readSheet("src/motion.css")}\n${readSheet("src/game/clock.css")}`;
    document.head.append(sheet);
    onTestFinished(() => sheet.remove());
  }

  /** A mounted board with `ms` left on `active`'s turn clock, seen from p1. */
  function boardAt(ms: number, active: "p1" | "p2" = "p1"): void {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    act(() => {
      live().onopen?.({});
      live().onmessage?.({ data: JSON.stringify({ type: "view", view: baseView({ viewer: "p1", active, turn: 3 }) }) });
      live().onmessage?.({ data: clockFrame(1_000_000, ms) });
    });
  }

  it("R439 the heartbeat glows under the viewer's hand in their last 30 seconds, quicker in the last 10", () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "setTimeout", "clearTimeout", "performance", "Date"] });
    try {
      withClockSheets();
      boardAt(TURN_CLOCK_FINAL_MS + 1_000);
      expect(clockRoot()).toHaveAttribute("data-clock-urgency", "none");
      expect(heartbeat().name, "no glow above 30 seconds").not.toBe("clock-heartbeat");

      act(() => {
        vi.advanceTimersByTime(1_000);
      });
      expect(clockRoot()).toHaveAttribute("data-clock-urgency", "final");
      expect(heartbeat()).toEqual({ name: "clock-heartbeat", duration: "1.2s" });

      act(() => {
        vi.advanceTimersByTime(TURN_CLOCK_FINAL_MS - TURN_CLOCK_LAST_MS);
      });
      expect(clockRoot()).toHaveAttribute("data-clock-urgency", "last10");
      expect(heartbeat()).toEqual({ name: "clock-heartbeat", duration: "0.7s" });
    } finally {
      vi.useRealTimers();
    }
  });

  it("R439 the heartbeat is not drawn on the opponent's turn or under either reduced-motion switch", () => {
    withClockSheets();
    const expectNoGlow = (where: string): void => {
      expect(clockRoot(), where).toHaveAttribute("data-clock-urgency", "last10");
      expect(heartbeat().name, where).not.toBe("clock-heartbeat");
    };

    boardAt(TURN_CLOCK_LAST_MS / 2, "p2");
    expectNoGlow("the opponent's turn");
    cleanup();

    const stopReducing = (): void => {
      writeSettings({ reduceMotion: false });
    };
    onTestFinished(stopReducing);
    writeSettings({ reduceMotion: true });
    boardAt(TURN_CLOCK_LAST_MS / 2);
    expectNoGlow("the settings switch");
    cleanup();
    stopReducing();

    // jsdom applies no `@media`: the query reaches the sheet as `data-motion="reduced"`, which Clock writes.
    const noop = (): void => undefined;
    const media = vi.spyOn(window, "matchMedia").mockImplementation((query: string) => ({
      media: query,
      matches: query.includes("prefers-reduced-motion"),
      onchange: null,
      addListener: noop,
      removeListener: noop,
      addEventListener: noop,
      removeEventListener: noop,
      dispatchEvent: () => false,
    }));
    onTestFinished(() => media.mockRestore());
    boardAt(TURN_CLOCK_LAST_MS / 2);
    expectNoGlow("the reduced-motion media query");
  });

  it("R79 names the prompt's holder from the view", () => {
    expect(promptHolderOf(null, "p1")).toBeNull();
    expect(promptHolderOf({ forYou: false, pendingFor: "p2" }, "p1")).toBe("p2");
    expect(
      promptHolderOf({ forYou: true, choiceId: "c", kind: "discover", options: [], min: 1, max: 1, prompt: "" }, "p2"),
    ).toBe("p2");
  });
});

/** `WS_CLOSE.forbidden` in crates/server/src/actor/ws_server.rs (R148): a refusal, final unless the account still names the match (R9575000). */
const FORBIDDEN_CLOSE = 4403;

// des-4, des-10, str-1: what a player reads around the online board. The ids, the socket URL and
// the protocol detail stay out of a production build; the console keeps the detail.
describe("the match screen in a player's words", () => {
  it("says each connection state in words", () => {
    expect(connectionWords("open")).toBe("Connected");
    expect(connectionWords("connecting")).toBe("Connecting…");
    expect(connectionWords("reconnecting")).toBe("Reconnecting…");
    expect(connectionWords("refused")).toBe("This match isn't available");
    expect(connectionWords("closed")).toBe("Disconnected");
  });

  it("#7099 watchConnectionWords names a first connect and a reconnect, and shares the match wording", () => {
    expect(watchConnectionWords("open", false)).toBe("Connected");
    expect(watchConnectionWords("closed", false)).toBe("Disconnected");
    expect(watchConnectionWords("connecting", false)).toBe("Connecting…");
    expect(watchConnectionWords("connecting", true)).toBe("Reconnecting…");
    expect(watchConnectionWords("refused", false)).toBe("This game can't be watched");
    expect(watchConnectionWords("open", false)).toBe(connectionWords("open"));
    expect(watchConnectionWords("closed", false)).toBe(connectionWords("closed"));
    expect(watchConnectionWords("connecting", false)).toBe(connectionWords("connecting"));
    expect(watchConnectionWords("connecting", true)).toBe(connectionWords("reconnecting"));
  });

  it("waits in the tavern panel, which says the server may be waking up", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    const panel = screen.getByTestId("match-connecting");
    expect(panel).toHaveClass("tavern");
    expect(panel).toHaveTextContent("Joining the match…");
    const status = screen.getByTestId("match-status");
    expect(status).toHaveTextContent("Connecting…");
    expect(status).toHaveAttribute("data-connection", "connecting");
  });

  it("R2108000 the joining wait draws a skeleton panel past the delay and keeps the reconnect row", async () => {
    vi.useFakeTimers();
    onTestFinished(() => {
      vi.useRealTimers();
    });
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    await settle({ advance: 0 });
    // Before the delay the panel reserves its shape, hidden, with the words already there.
    expect(screen.getByTestId("match-connecting")).toHaveAttribute("data-shown", "false");
    expect(screen.getByTestId("match-connecting")).toHaveTextContent("Joining the match…");
    expect(screen.getByTestId("match-status")).toBeInTheDocument();
    await settle({ advance: SKELETON_DELAY_MS });
    const status = screen.getByTestId(shellTestid.loading);
    expect(status).toHaveTextContent("Joining the match…");
    expectSkeleton(status, "panel");
    expect(screen.getByTestId("match-connecting")).toHaveAttribute("data-shown", "true");
    expect(screen.getByTestId("match-status")).toBeInTheDocument();
  });

  it("says a refused match isn't available, and keeps the server's reason for the console", async () => {
    const logged = vi.spyOn(console, "error").mockImplementation(() => undefined);
    try {
      render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
      act(() => {
        live().onclose?.({ code: FORBIDDEN_CLOSE, reason: "not a participant in this match", wasClean: true });
      });
      // R9575000: the account is read first, and names no match here.
      expect(await screen.findByTestId("match-refused")).toHaveTextContent("This match isn't available.");
      expect(screen.getByTestId("match-connecting").textContent).not.toMatch(/not a participant|socket/);
      expect(logged.mock.calls.flat().join(" ")).toMatch(/not a participant in this match/);
    } finally {
      logged.mockRestore();
    }
  });

  it("R9575000 a refused match the account still names keeps joining, and opens on the next socket", async () => {
    const asked: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((input: unknown) => {
        asked.push(String(input));
        const body = JSON.stringify({ currentMatchId: "m-1" });
        return Promise.resolve({ ok: true, status: 200, text: () => Promise.resolve(body) } as unknown as Response);
      }),
    );
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    act(() => {
      live().onclose?.({ code: WS_CLOSE_NOT_FOUND, reason: "no such match", wasClean: true });
    });
    expect(screen.queryByTestId("match-refused")).toBeNull();
    expect(screen.getByTestId("match-connecting")).toHaveTextContent("Joining the match…");
    await waitFor(() => {
      expect(sockets).toHaveLength(2);
    });
    expect(asked.some((url) => url.endsWith("/api/auth/me"))).toBe(true);
    attach();
    expect(screen.getByTestId("hero-you")).toBeInTheDocument();
  });

  it("#1599 a match voided before the first view says it is gone and offers Back to Play, not Joining", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    expect(screen.getByTestId("match-connecting")).toHaveTextContent("Joining the match…");

    act(() => {
      live().onclose?.({ code: VOIDED_CLOSE_CODE, reason: "voided", wasClean: true });
    });
    expect(screen.getByTestId("match-gone")).toHaveTextContent("This match is no longer available.");
    expect(screen.getByTestId("match-connecting")).not.toHaveTextContent("Joining the match…");
    expect(screen.queryByTestId("gate-loading")).toBeNull();
    expect(screen.queryByTestId("match-refused")).toBeNull();
    expect(screen.queryByTestId("match-reconnect")).toBeNull();
    expect(screen.getByRole("link", { name: "Back to Play" })).toHaveAttribute("href", "/play");
    // A voided match has no socket to reopen (R679).
    expect(sockets).toHaveLength(1);
  });

  it("names the connection on the board's bar in words", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    const status = screen.getByTestId("match-status");
    expect(status).toHaveTextContent("Connected");
    expect(status).toHaveAttribute("data-connection", "open");
  });

  it("says a read-only board in a player's words, with no build plan or repo path in it", () => {
    const logged = vi.spyOn(console, "error").mockImplementation(() => undefined);
    try {
      render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
      attach();
      const notice = screen.getByTestId("missing-legal-frame");
      expect(notice.textContent).not.toMatch(/BUILD M|SPEC §|apps\/|legalActions/);
      expect(notice).toHaveTextContent("Reload the page to rejoin the match.");
      expect(logged.mock.calls.flat().join(" ")).toMatch(/legalActions/);
    } finally {
      logged.mockRestore();
    }
  });

  it("puts Your turn in the tab while it is the player's turn", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    expect(document.title).toBe("Your turn · JackiOh");
    act(() => {
      live().onmessage?.({
        data: JSON.stringify({ type: "view", view: baseView({ viewer: "p1", active: "p2" }), legal: [] }),
      });
    });
    expect(document.title).toBe("Match · JackiOh");
  });

  it("#1792 puts Your turn in the tab while the seat still owes its mulligan, and takes it off once it is ready", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    const p2: Partial<PlayerView> = {
      viewer: "p2",
      active: "p1",
      turn: 0,
      phase: "mulligan",
      you: emptySide("p2"),
      opponent: emptySide("p1", { hand: { count: 4 } }),
    };
    attach({
      view: baseView({
        ...p2,
        mulligan: { youReady: false, opponentReady: false },
        pending: pendingFor("mulligan", [], { min: 0, max: 0 }),
      }),
      legal: [],
    });
    expect(document.title).toBe("Your turn · JackiOh");
    pushView(
      baseView({
        ...p2,
        mulligan: { youReady: true, opponentReady: false, kept: [] },
        pending: { forYou: false, pendingFor: "p1" },
      }),
    );
    expect(document.title).toBe("Match · JackiOh");
  });

  it("#1792 keeps Your turn off Player 1's tab once its mulligan is in, though the view names it active", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({
      view: baseView({
        viewer: "p1",
        active: "p1",
        turn: 0,
        phase: "mulligan",
        mulligan: { youReady: true, opponentReady: false, kept: [] },
        pending: { forYou: false, pendingFor: "p2" },
      }),
      legal: [],
    });
    expect(document.title).toBe("Match · JackiOh");
  });

  it("#1792 flags the tab for a prompt the viewer holds on the opponent's turn, and not for the opponent's on its own", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({
      view: baseView({
        viewer: "p1",
        active: "p2",
        pending: pendingFor("discover", [{ key: "mode:core-043", label: "Flood", defId: "core-043" }]),
      }),
      legal: [],
    });
    expect(document.title).toBe("Your turn · JackiOh");
    pushView(baseView({ viewer: "p1", active: "p1", pending: { forYou: false, pendingFor: "p2" } }));
    expect(document.title).toBe("Match · JackiOh");
  });

  it("#6765 keeps Your turn in the tab, in the new language, across a language switch the shell rewrites the title on", async () => {
    onTestFinished(() => {
      resetLocaleForTests();
    });
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    expect(document.title).toBe("Your turn · JackiOh");
    // The shell's `useDocumentHead` writes `currentTitleFor(path)` after the board's effects on a switch.
    await act(async () => {
      await setLocale("zh-CN");
    });
    act(() => {
      document.title = currentTitleFor(paths.match("m-1"));
    });
    expect(document.title).toBe("你的回合 · JackiOh");
    await act(async () => {
      await setLocale("en");
    });
    act(() => {
      document.title = currentTitleFor(paths.match("m-1"));
    });
    expect(document.title).toBe("Your turn · JackiOh");
  });

  it("#6765 shows the page's own title in the new language on a board not awaiting the viewer, and drops the override when the turn passes", async () => {
    onTestFinished(() => {
      resetLocaleForTests();
    });
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    pushView(baseView({ viewer: "p1", active: "p2" }));
    await act(async () => {
      await setLocale("zh-CN");
    });
    act(() => {
      document.title = currentTitleFor(paths.match("m-1"));
    });
    expect(document.title).toBe(`${t("Match")} · JackiOh`);
    expect(document.title).not.toContain("你的回合");
    expect(currentTitleFor(paths.match("m-1"))).toBe(document.title);
  });
});

/** Every profile picture under `root`, in order: its picture, its frame, and the username right after it (R10039002). */
function facesIn(root: Element | null): (string | null | undefined)[][] {
  return [...(root?.querySelectorAll(`[data-testid="${faceTestid}"]`) ?? [])].map((face) => {
    const next = face.nextElementSibling;
    const name = next?.matches("bdi.username") === true ? next : next?.querySelector("bdi.username");
    return [face.getAttribute("data-picture"), face.getAttribute("data-frame-worn"), name?.getAttribute("title")];
  });
}

describe("the match screen's ranks (R604, R612)", () => {
  /** Profile ids as the server sends them: keys, never shown (R1436). */
  const P1_ID = "c0ffee00-1234-4abc-9def-0123456789ab";
  const P2_ID = "deadbeef-5678-4cde-8f01-23456789abcd";
  const ranksBody = {
    ranked: true,
    seats: {
      p1: {
        profileId: P1_ID,
        username: "Max#3",
        rank: { tier: "normal", division: 3, pips: 1, pipsPerDivision: 3, floor: "rotten" },
        you: true,
      },
      p2: {
        profileId: P2_ID,
        username: "שרה",
        rank: { tier: "raisin", placementsPlayed: 2, placementGames: 5 },
        you: false,
      },
    },
  };

  function stubFetch(ranks: unknown): ReturnType<typeof vi.fn> {
    const fetchMock = vi.fn((url: string) =>
      Promise.resolve({
        ok: true,
        status: 200,
        text: () =>
          Promise.resolve(
            JSON.stringify(String(url).includes("/ranks") ? ranks : { version: "v1", defs: {} }),
          ),
      } as unknown as Response),
    );
    vi.stubGlobal("fetch", fetchMock);
    return fetchMock;
  }

  it("shows the full line on desktop and a compact line for phones, both with both seats", async () => {
    stubFetch(ranksBody);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });

    const banner = await screen.findByTestId("match-ranks");
    const full = banner.querySelector(".match-ranks__full");
    expect(full).toHaveTextContent("Ranked match");
    expect(full).toHaveTextContent("Max#3 (you) Normal Grape III");
    expect(full).toHaveTextContent("שרה Raisin");
    const short = banner.querySelector(".match-ranks__short");
    expect(short).toHaveTextContent("Normal III");
    expect(short).toHaveTextContent("Raisin");
    // #2932: the compact line's words ride spans the top strip hides visually (board.css), the crests carrying the ranks, so
    // a screen reader reads the same sentence: the label once, each seat's rank words once.
    expect(short?.querySelectorAll(".match-ranks__label")).toHaveLength(1);
    expect(short?.querySelector(".match-ranks__label")).toHaveTextContent("Ranked ·");
    expect([...(short?.querySelectorAll(".match-ranks__tier") ?? [])].map((tier) => tier.textContent)).toEqual(["Normal III", "Raisin"]);
    expect(short?.textContent).toMatch(/^Ranked · Max#3 \(you\)\s*Normal III vs/);
    // #1650: a small crest beside each seat's words on both lines, which carry no pips or placements words.
    for (const name of ["Normal Grape III · 1/3 pips", "Raisin · 2/5 placements"]) {
      const crests = within(banner).getAllByRole("img", { name, hidden: true });
      expect(crests).toHaveLength(2);
      for (const crest of crests) expect(crest).toHaveAttribute("data-size", "small");
    }
    expect(banner.textContent).not.toMatch(/pips|placements/);
    const names = [...(short?.querySelectorAll("bdi.username") ?? [])];
    expect(names.map((name) => name.getAttribute("title"))).toEqual(["Max#3", "שרה"]);
  });

  it("R1436 names both seats by username, isolated, and shows no profile id nor any slice of one", async () => {
    stubFetch(ranksBody);
    const { container } = render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });

    const banner = await screen.findByTestId("match-ranks");
    for (const line of [".match-ranks__full", ".match-ranks__short"]) {
      const names = [...(banner.querySelector(line)?.querySelectorAll("bdi.username") ?? [])];
      expect(names.map((name) => name.getAttribute("title"))).toEqual(["Max#3", "שרה"]);
    }
    const names = [...(banner.querySelector(".match-ranks__full")?.querySelectorAll("bdi.username") ?? [])];
    expect(names[1]?.querySelector(":scope > bdi")).toHaveAttribute("dir", "auto");
    const text = container.textContent;
    for (const id of [P1_ID, P2_ID]) {
      expect(text).not.toContain(id);
      expect(text).not.toContain(id.slice(0, 8));
    }
  });

  it("R1436 a seat without a profile id and username is not a ranks body: no banner", async () => {
    const fetchMock = stubFetch({
      ranked: true,
      // The body a server before usernames sent: both seats named by a tag alone.
      seats: {
        p1: { tag: "ABC123", rank: ranksBody.seats.p1.rank, you: true },
        p2: { tag: "DEF456", rank: ranksBody.seats.p2.rank, you: false },
      },
    });
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    await screen.findByTestId("hero-you");
    await waitFor(() => {
      expect(fetchMock).toHaveBeenCalledWith(expect.stringContaining("/ranks"), expect.anything());
    });
    await act(async () => {});
    expect(screen.queryByTestId("match-ranks")).toBeNull();
  });

  it("says an unranked match moves nothing, and stays silent when the read is not a ranks body", async () => {
    stubFetch({ ...ranksBody, ranked: false });
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });

    expect(await screen.findByTestId("match-ranks")).toHaveTextContent("Unranked match");

    cleanup();
    const fetchMock = stubFetch({ version: "v1", defs: {} });
    render(<MatchRoute matchId="m-2" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    await screen.findByTestId("hero-you");
    await waitFor(() => {
      expect(fetchMock).toHaveBeenCalledWith(expect.stringContaining("/ranks"), expect.anything());
    });
    await act(async () => {});
    expect(screen.queryByTestId("match-ranks")).toBeNull();
  });

  it("R10039002 the match bar draws each seat's picture before its name on both lines, the default for a seat with none, held still", async () => {
    const { p1, p2 } = ranksBody.seats;
    stubFetch({ ...ranksBody, seats: { p1, p2: { ...p2, face: { picture: "picture-void", frame: "frame-prism" } } } });
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });

    const banner = await screen.findByTestId("match-ranks");
    for (const line of [".match-ranks__full", ".match-ranks__short"]) {
      expect(facesIn(banner.querySelector(line)), line).toEqual([
        ["picture-standard", "frame-plain", "Max#3"],
        ["picture-void", "frame-prism", "שרה"],
      ]);
    }
    // The art is its own chunk; a Mythic pair in the bar leaves the loop budget to the board.
    await waitFor(() => {
      expect(banner.querySelectorAll(".face-art")).toHaveLength(4);
    });
    for (const art of banner.querySelectorAll(".face-art")) expect(art).toHaveAttribute("data-loop-motion", "held");
  });

  function withStreaks(p1: number, p2: number, ranked = true): unknown {
    return { ranked, seats: { p1: { ...ranksBody.seats.p1, streak: p1 }, p2: { ...ranksBody.seats.p2, streak: p2 } } };
  }

  it("R2101000 a ranked match's line shows each seat's flame and count at or past RANK_STREAK_FLAME_LENGTH, on both lines", async () => {
    stubFetch(withStreaks(N, N + 2));
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });

    const banner = await screen.findByTestId("match-ranks");
    for (const line of [".match-ranks__full", ".match-ranks__short"]) {
      const flames = [...(banner.querySelector(line)?.querySelectorAll(".streak-flame") ?? [])];
      expect(flames.map((flame) => flame.getAttribute("aria-label"))).toEqual([streakWords(N), streakWords(N + 2)]);
      expect(flames.map((flame) => flame.textContent)).toEqual([String(N), String(N + 2)]);
    }
    expect(banner).toHaveTextContent(`Max#3 (you) ${String(N)} Normal Grape III`);
  });

  for (const row of [
    { name: "below the threshold or after a loss", ranks: withStreaks(N - 1, 0), line: "Ranked match" },
    { name: "on an unranked (casual) match, whatever the streaks", ranks: withStreaks(N + 1, N + 1, false), line: "Unranked match" },
  ]) {
    it(`R2101000 no seat shows a flame ${row.name}`, async () => {
      stubFetch(row.ranks);
      render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
      attach({ legal: [{ type: "endTurn" }] });

      const banner = await screen.findByTestId("match-ranks");
      expect(banner).toHaveTextContent(row.line);
      expect(banner.querySelector(".streak-flame")).toBeNull();
    });
  }
});

describe("R2388000 a ranked match's result shows the rank it moved each seat to", () => {
  const P1_ID = "c0ffee00-1234-4abc-9def-0123456789ab";
  const P2_ID = "deadbeef-5678-4cde-8f01-23456789abcd";
  const p1 = { profileId: P1_ID, username: "Max#3", streak: 0, you: true };
  const p2 = { profileId: P2_ID, username: "Rowan", streak: 0, you: false };
  const finished = baseView({ viewer: "p1", active: "p1", result: { winner: "p1", reason: "hero-death" } });

  async function advance(ms: number): Promise<void> {
    await act(async () => {
      await vi.advanceTimersByTimeAsync(ms);
    });
  }

  /**
   * Every `/ranks` URL answers the next body in turn (the last one repeats) and counts the
   * read. An `Error` entry rejects instead, like a failed fetch at game over.
   */
  function stubReads(bodies: unknown[]): () => number {
    let reads = 0;
    const fetchMock = vi.fn((url: string) => {
      if (String(url).includes("/ranks")) {
        const body = bodies[Math.min(reads, bodies.length - 1)];
        reads += 1;
        if (body instanceof Error) return Promise.reject(body);
        return Promise.resolve({
          ok: true,
          status: 200,
          text: () => Promise.resolve(JSON.stringify(body)),
        } as unknown as Response);
      }
      return Promise.resolve({
        ok: true,
        status: 200,
        text: () => Promise.resolve(JSON.stringify({ version: "v1", defs: {} })),
      } as unknown as Response);
    });
    vi.stubGlobal("fetch", fetchMock);
    return () => reads;
  }

  const beforeP1 = { tier: "normal", division: 1, pips: 2, pipsPerDivision: 3, floor: "normal" };
  const beforeP2 = { tier: "raisin", placementsPlayed: 2, placementGames: 5 };
  const before = {
    ranked: true,
    seats: { p1: { ...p1, rank: beforeP1 }, p2: { ...p2, rank: beforeP2 } },
  };
  const afterP1 = { tier: "large", division: 3, pips: 0, pipsPerDivision: 3, floor: "normal" };
  const afterP2 = { tier: "raisin", placementsPlayed: 3, placementGames: 5 };
  const moved = {
    ranked: true,
    seats: {
      p1: { ...p1, rank: afterP1, rankBefore: beforeP1, rankAfter: afterP1 },
      p2: { ...p2, rank: afterP2, rankBefore: beforeP2, rankAfter: afterP2 },
    },
  };

  /** One move as it reads: the name, the crest before and the crest after by name, and the caption. */
  function moveRead(move: HTMLElement): (string | null)[] {
    const crests = within(move)
      .getAllByRole("img")
      .map((crest) => crest.getAttribute("aria-label"));
    return [
      move.querySelector(".rank-move__name")?.textContent ?? null,
      ...crests,
      move.querySelector(".rank-move__caption")?.textContent ?? null,
    ];
  }

  /** `before` to `moved`: each seat's move as `moveRead` reads it. */
  const readP1 = ["Max#3 (you)", "Normal Grape I · 2/3 pips", "Large Grape III · 0/3 pips", "Large Grape III"];
  const readP2 = ["Rowan", "Raisin · 2/5 placements", "Raisin · 3/5 placements", "Raisin"];

  function buttonsRow(): Element {
    const row = screen.getByTestId("result-overlay").querySelector(".result-overlay__actions");
    if (row === null) throw new Error("the result panel has no row of buttons");
    return row;
  }

  it("R2388000 the result panel shows each seat's move once the record lands, and the bar the rank after", async () => {
    vi.useFakeTimers();
    onTestFinished(() => {
      vi.useRealTimers();
    });
    const reads = stubReads([before, before, moved]);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    await advance(0);
    expect(screen.getByTestId("match-ranks")).toHaveTextContent("Max#3 (you) Normal Grape I");

    pushView(finished);
    await advance(0);
    expect(screen.queryByTestId("match-rank-move")).toBeNull();

    await advance(MATCH_RANKS_RETRY_MS);
    const moves = screen.getAllByTestId("match-rank-move");
    expect(moves.map((move) => move.getAttribute("data-seat"))).toEqual(["p1", "p2"]);
    expect(moves.map(moveRead)).toEqual([readP1, readP2]);
    const full = screen.getByTestId("match-ranks").querySelector(".match-ranks__full");
    expect(full).toHaveTextContent("Max#3 (you) Large Grape III");
    expect(full?.textContent).not.toContain("Normal Grape");
    expect(reads()).toBe(3);
    await advance(MATCH_RANKS_RETRY_MS * MATCH_RANKS_READ_ATTEMPTS);
    expect(reads()).toBe(3);
  });

  it("R2388000 a Jlorious seat shows its position and a bot's seat its rank, as the bar does", async () => {
    vi.useFakeTimers();
    onTestFinished(() => {
      vi.useRealTimers();
    });
    const jloriousBefore = { tier: "jlorious", position: 12 };
    const jloriousAfter = { tier: "jlorious", position: 9 };
    const mythicBefore = { tier: "mythic", division: 1, pips: 4, pipsPerDivision: 5, floor: "mythic" };
    const mythicAfter = { tier: "mythic", division: 1, pips: 3, pipsPerDivision: 5, floor: "mythic" };
    stubReads([
      {
        ranked: true,
        seats: {
          p1: { ...p1, rank: jloriousAfter, rankBefore: jloriousBefore, rankAfter: jloriousAfter },
          p2: { ...p2, rank: mythicAfter, rankBefore: mythicBefore, rankAfter: mythicAfter },
        },
      },
    ]);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ view: finished });
    await advance(0);

    const moves = screen.getAllByTestId("match-rank-move");
    expect(moves.map((move) => move.getAttribute("data-seat"))).toEqual(["p1", "p2"]);
    expect(moves.map(moveRead)).toEqual([
      ["Max#3 (you)", "Jlorious #12", "Jlorious #9", "Jlorious"],
      ["Rowan", "Mythic Grape I · 4/5 pips", "Mythic Grape I · 3/5 pips", "Mythic Grape I"],
    ]);
    const full = screen.getByTestId("match-ranks").querySelector(".match-ranks__full");
    expect(full).toHaveTextContent("Max#3 (you) #9 Jlorious");
    expect(full).toHaveTextContent("Rowan Mythic Grape I");
  });

  it("R2388000 an unranked match's result shows no move and reads the ranks once more", async () => {
    vi.useFakeTimers();
    onTestFinished(() => {
      vi.useRealTimers();
    });
    const reads = stubReads([{ ...before, ranked: false }]);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    // R3206000: the read the match opens with lands before the result does; one still out would be the one shared.
    await advance(0);
    attach({ view: finished });
    await advance(MATCH_RANKS_RETRY_MS * MATCH_RANKS_READ_ATTEMPTS);

    expect(screen.queryByTestId("match-rank-move")).toBeNull();
    expect(reads()).toBe(2);
  });

  const face = { picture: "picture-void", frame: "frame-ink" };
  /** What `facesIn` reads of the two seats when p1 wears `face` and p2 nothing. */
  const facesRead = [
    ["picture-void", "frame-ink", "Max#3"],
    ["picture-standard", "frame-plain", "Rowan"],
  ];

  it("R10039002 a ranked result shows each player's picture on their move", async () => {
    vi.useFakeTimers();
    onTestFinished(() => {
      vi.useRealTimers();
    });
    stubReads([{ ...moved, seats: { ...moved.seats, p1: { ...moved.seats.p1, face } } }]);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ view: finished });
    await advance(0);

    const overlay = within(screen.getByTestId("result-overlay"));
    expect(overlay.getAllByTestId(rankMovesTestid.move).map((move) => facesIn(move))).toEqual(facesRead.map((read) => [read]));
    expect(overlay.queryByTestId(rankMovesTestid.faces)).toBeNull();
  });

  it("R10039002 an unranked result shows both players and their pictures on one line, with no move", async () => {
    vi.useFakeTimers();
    onTestFinished(() => {
      vi.useRealTimers();
    });
    stubReads([{ ranked: false, seats: { ...before.seats, p1: { ...before.seats.p1, face } } }]);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ view: finished });
    await advance(0);

    const overlay = within(screen.getByTestId("result-overlay"));
    expect(facesIn(overlay.getByTestId(rankMovesTestid.faces))).toEqual(facesRead);
    expect(overlay.queryByTestId(rankMovesTestid.move)).toBeNull();
  });

  it("R2388000 a ranked read whose record never comes stops after MATCH_RANKS_READ_ATTEMPTS reads", async () => {
    vi.useFakeTimers();
    onTestFinished(() => {
      vi.useRealTimers();
    });
    const reads = stubReads([before]);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    // R3206000: the read the match opens with lands before the result does; one still out would be the one shared.
    await advance(0);
    attach({ view: finished });
    await advance(MATCH_RANKS_RETRY_MS * (MATCH_RANKS_READ_ATTEMPTS + 2));

    expect(reads()).toBe(1 + MATCH_RANKS_READ_ATTEMPTS);
    expect(screen.queryByTestId("match-rank-move")).toBeNull();
    expect(screen.getByTestId("match-ranks")).toHaveTextContent("Max#3 (you) Normal Grape I");
  });

  it("R2388000 a rejected post-game ranks read retries until the record lands", async () => {
    vi.useFakeTimers();
    onTestFinished(() => {
      vi.useRealTimers();
    });
    const reads = stubReads([before, new Error("offline at game over"), new Error("still offline"), moved]);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    await advance(0);
    expect(screen.getByTestId("match-ranks")).toHaveTextContent("Max#3 (you) Normal Grape I");

    pushView(finished);
    await advance(0);
    // The first post-game read failed: no moves yet, and the pre-game ranks stay on screen.
    expect(screen.queryByTestId("match-rank-move")).toBeNull();
    expect(screen.getByTestId("match-ranks")).toHaveTextContent("Max#3 (you) Normal Grape I");

    await advance(MATCH_RANKS_RETRY_MS);
    expect(screen.queryByTestId("match-rank-move")).toBeNull();

    await advance(MATCH_RANKS_RETRY_MS);
    const moves = screen.getAllByTestId("match-rank-move");
    expect(moves.map((move) => move.getAttribute("data-seat"))).toEqual(["p1", "p2"]);
    expect(moves.map(moveRead)).toEqual([readP1, readP2]);
    expect(reads()).toBe(4);
    expect(reads()).toBeLessThanOrEqual(1 + MATCH_RANKS_READ_ATTEMPTS);
    await advance(MATCH_RANKS_RETRY_MS * MATCH_RANKS_READ_ATTEMPTS);
    expect(reads()).toBe(4);
  });

  it("R2388000 a malformed post-game ranks body retries within the same budget", async () => {
    vi.useFakeTimers();
    onTestFinished(() => {
      vi.useRealTimers();
    });
    const reads = stubReads([before, { version: "v1", defs: {} }, moved]);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    await advance(0);

    pushView(finished);
    await advance(0);
    // A garbled answer is as transient as a failed one: no moves yet, pre-game ranks stay visible.
    expect(screen.queryByTestId("match-rank-move")).toBeNull();
    expect(screen.getByTestId("match-ranks")).toHaveTextContent("Max#3 (you) Normal Grape I");

    await advance(MATCH_RANKS_RETRY_MS);
    const moves = screen.getAllByTestId("match-rank-move");
    expect(moves.map((move) => move.getAttribute("data-seat"))).toEqual(["p1", "p2"]);
    expect(moves.map(moveRead)).toEqual([readP1, readP2]);
    expect(reads()).toBe(3);
    await advance(MATCH_RANKS_RETRY_MS * MATCH_RANKS_READ_ATTEMPTS);
    expect(reads()).toBe(3);
  });

  /** Fake timers, the ranks reads stubbed, and a live ranked match that then ends. */
  async function finishLive(bodies: unknown[]): Promise<ReturnType<typeof render> & { reads: () => number }> {
    vi.useFakeTimers();
    onTestFinished(() => {
      vi.useRealTimers();
    });
    const reads = stubReads(bodies);
    const rendered = render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    await advance(0);
    pushView(finished);
    await advance(0);
    return { ...rendered, reads };
  }

  const waitingRoom = (): HTMLElement | null => screen.queryByTestId("match-rank-moves-waiting");

  it("R2388000 the moves sit under the reason, outside the buttons' row, and the first way on stays the primary", async () => {
    await finishLive([before, moved]);
    await advance(MATCH_RANKS_RETRY_MS);

    const overlay = screen.getByTestId("result-overlay");
    const block = screen.getAllByTestId("match-rank-move")[0]?.parentElement;
    expect(block?.parentElement).toBe(overlay);
    expect(block?.previousElementSibling).toBe(overlay.querySelector(".result-overlay__reason"));
    expect(buttonsRow().querySelector('[data-testid="match-rank-move"]')).toBeNull();
    await advance(resultRevealMs());
    expect(buttonsRow().querySelector("button, a")).toBe(document.activeElement);
    // The row begins as it did: the rematch block, whose place paints the primary (buttons.css).
    expect(buttonsRow().firstElementChild).toHaveClass("rematch");
  });

  it("R2388000 a ranked result keeps the moves' room until the record lands", async () => {
    await finishLive([before, before, moved]);

    const room = waitingRoom();
    expect(room).toHaveAttribute("aria-hidden", "true");
    expect(room?.querySelectorAll(".rank-move")).toHaveLength(2);
    expect(screen.queryByTestId("match-rank-move")).toBeNull();

    await advance(MATCH_RANKS_RETRY_MS);
    expect(waitingRoom()).toBeNull();
    expect(screen.getAllByTestId("match-rank-move")).toHaveLength(2);
  });

  for (const row of [
    { name: "a body with no record", answer: before as unknown },
    { name: "rejected reads", answer: new Error("offline at game over") as unknown },
    { name: "malformed bodies", answer: { version: "v1", defs: {} } as unknown },
  ]) {
    it(`R2388000 the kept room is released when the reads end with no record: ${row.name}`, async () => {
      const { reads } = await finishLive([before, row.answer]);
      // The last read is still to come: the room is kept up to it.
      await advance(MATCH_RANKS_RETRY_MS * (MATCH_RANKS_READ_ATTEMPTS - 2));
      expect(reads()).toBe(MATCH_RANKS_READ_ATTEMPTS);
      expect(waitingRoom()).not.toBeNull();

      await advance(MATCH_RANKS_RETRY_MS);
      expect(reads()).toBe(1 + MATCH_RANKS_READ_ATTEMPTS);
      expect(waitingRoom()).toBeNull();
      expect(screen.queryByTestId("match-rank-move")).toBeNull();
    });
  }

  it("R2388000 a rematch in the same mounted route keeps its room again after a match whose reads ran out", async () => {
    const { rerender } = await finishLive([before]);
    await advance(MATCH_RANKS_RETRY_MS * MATCH_RANKS_READ_ATTEMPTS);
    expect(waitingRoom()).toBeNull();

    rerender(<MatchRoute matchId="m-2" token="tok" socketFactory={socketFactory} />);
    attach();
    await advance(0);
    pushView(finished);
    await advance(0);
    expect(waitingRoom()).not.toBeNull();
  });

  it("R2388000 no room is kept for an unranked match", async () => {
    await finishLive([{ ...before, ranked: false }]);
    expect(screen.getByTestId("result-overlay")).toBeInTheDocument();
    expect(waitingRoom()).toBeNull();
    expect(screen.queryByTestId("match-rank-move")).toBeNull();
  });

  it("R2388000 no room is kept for a voided match", async () => {
    vi.useFakeTimers();
    onTestFinished(() => {
      vi.useRealTimers();
    });
    stubReads([before]);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    await advance(0);
    pushView(baseView({ viewer: "p1", active: "p1", result: { winner: "draw", reason: "voided" } }));
    await advance(0);

    expect(screen.getByTestId("result-overlay")).toBeInTheDocument();
    expect(waitingRoom()).toBeNull();
  });

  it("R2388000 no room is kept for a series between games", async () => {
    vi.useFakeTimers();
    onTestFinished(() => {
      vi.useRealTimers();
    });
    stubReads([before]);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    const player = { username: "", wins: 0, decks: [], mustPick: true, locked: false, pick: null };
    const series = {
      id: "series-1",
      status: "picking",
      gameNo: 2,
      winsNeeded: SERIES_WINS_NEEDED,
      maxGames: SERIES_MAX_GAMES,
      pickDeadline: null,
      now: 0,
      currentMatchId: null,
      ranked: true,
      you: player,
      opponent: { ...player, mustPick: false },
      games: [],
      result: null,
    };
    act(() => {
      live().onmessage?.({ data: JSON.stringify({ type: "series", v: POST_GAME_FRAME_VERSION, series }) });
    });
    await advance(0);
    pushView(finished);
    await advance(0);

    expect(screen.getByTestId("result-series-continue")).toBeInTheDocument();
    expect(waitingRoom()).toBeNull();
  });

  it("R2388000 unmounting while a post-game ranks retry waits sends nothing further", async () => {
    vi.useFakeTimers();
    onTestFinished(() => {
      vi.useRealTimers();
    });
    const reads = stubReads([before, new Error("offline at game over"), moved]);
    const { unmount } = render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    await advance(0);

    pushView(finished);
    await advance(0);
    expect(reads()).toBe(2);

    act(() => {
      unmount();
    });
    await advance(MATCH_RANKS_RETRY_MS * MATCH_RANKS_READ_ATTEMPTS);
    expect(reads()).toBe(2);
  });
});

describe("the daily Jlore cap on a finished ladder match (R1483000)", () => {
  const finished = baseView({ viewer: "p1", active: "p1", result: { winner: "p1", reason: "hero-death" } });

  function push(view: ReturnType<typeof baseView>, extra: Record<string, unknown> = {}): void {
    act(() => {
      live().onmessage?.({ data: JSON.stringify({ type: "view", view, ...extra }) });
    });
  }

  it("R1483000 shows Daily Jlore reached only on a capped finished match", async () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    // The flag on a game still being played says nothing: the line is the finished game's.
    push(baseView({ viewer: "p1", active: "p1" }), { jloreCapped: true });
    expect(screen.queryByTestId("result-daily-jlore")).toBeNull();

    push(finished, { jloreCapped: true });
    expect(await screen.findByTestId("result-daily-jlore")).toHaveTextContent("Daily Jlore reached");
    cleanup();

    for (const extra of [{ jloreCapped: false }, {}]) {
      render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
      attach({ view: finished, ...extra });
      expect(await screen.findByTestId("result-back")).toBeInTheDocument();
      expect(screen.queryByTestId("result-daily-jlore")).toBeNull();
      cleanup();
    }
  });
});

describe("R169 the modifier list at the online table", () => {
  /** The panel's headings, in order: who each group of labels belongs to. */
  function headings(panel: HTMLElement): (string | null)[] {
    return Array.from(panel.querySelectorAll(".modifier-list__who"), (who) => who.textContent);
  }

  it("R169 shows the chip with both sides' count and opens every label under You and Opponent, never AI", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({
      view: baseView({
        viewer: "p1",
        active: "p1",
        you: emptySide("p1", { modifiers: yourModifiers }),
        opponent: emptySide("p2", { hand: { count: 4 }, modifiers: opponentModifiers }),
      }),
    });

    const chip = screen.getByTestId(modifierListTestid.chip);
    expect(chip).toHaveAttribute("data-count", String(yourModifiers.length + opponentModifiers.length));

    fireEvent.click(chip);
    const panel = screen.getByTestId(modifierListTestid.panel);
    for (const modifier of yourModifiers) {
      expect(panel.querySelector('[data-side="you"]')).toHaveTextContent(modifier.label);
    }
    for (const modifier of opponentModifiers) {
      expect(panel.querySelector('[data-side="opponent"]')).toHaveTextContent(modifier.label);
    }
    expect(headings(panel)).toEqual(["You", "Opponent"]);
  });

  it("R169 a long modifier on the opponent's side alone shows the chip too", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({
      view: baseView({
        viewer: "p1",
        active: "p1",
        opponent: emptySide("p2", { hand: { count: 4 }, modifiers: opponentModifiers }),
      }),
    });

    const chip = screen.getByTestId(modifierListTestid.chip);
    expect(chip).toHaveAttribute("data-count", "1");
    expect(chip).toHaveAccessibleName("1 active modifier");

    fireEvent.click(chip);
    expect(headings(screen.getByTestId(modifierListTestid.panel))).toEqual(["Opponent"]);
  });

  it("R169 shows no chip while no modifier is live", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    expect(screen.queryByTestId(modifierListTestid.chip)).toBeNull();
  });
});

describe("R3933000 the online board's opponent hero", () => {
  const RANK = { tier: "raisin", placementsPlayed: 2, placementGames: 5 };

  /** A fetch that answers `/ranks` with the body and the catalog with an empty one. */
  function stubFetch(ranks: unknown): ReturnType<typeof vi.fn> {
    const fetchMock = vi.fn((url: string) =>
      Promise.resolve({
        ok: true,
        status: 200,
        text: () =>
          Promise.resolve(
            JSON.stringify(String(url).includes("/ranks") ? ranks : { version: "v1", defs: {} }),
          ),
      } as unknown as Response),
    );
    vi.stubGlobal("fetch", fetchMock);
    return fetchMock;
  }

  const ranksNaming = (opponent: string): unknown => ({
    ranked: false,
    seats: {
      p1: { profileId: "id-1", username: "Max#3", rank: RANK, you: true },
      p2: { profileId: "id-2", username: opponent, rank: RANK, you: false },
    },
  });

  const seatLabel = (testId: string): HTMLElement | null =>
    screen.getByTestId(testId).querySelector<HTMLElement>(".hero-seat");

  it("R3933000 the opponent hero reads the opponent's username and your own still reads You", async () => {
    stubFetch(ranksNaming("Bob#12"));
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    await screen.findByTestId(matchTestid.ranks);

    await waitFor(() => expect(seatLabel("hero-opponent")).toHaveTextContent("Bob#12"));
    expect(seatLabel("hero-you")).toHaveTextContent("You");
  });

  it("R3933000 with no ranks read yet the opponent hero reads Opponent", () => {
    vi.stubGlobal("fetch", vi.fn(() => Promise.reject(new Error("offline"))));
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();

    expect(seatLabel("hero-opponent")).toHaveTextContent("Opponent");
    expect(seatLabel("hero-you")).toHaveTextContent("You");
  });

  it("R3933000 an empty username reads Opponent", async () => {
    const fetchMock = stubFetch(ranksNaming(""));
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    await screen.findByTestId(matchTestid.ranks);

    expect(fetchMock).toHaveBeenCalledWith(expect.stringContaining("/ranks"), expect.anything());
    expect(seatLabel("hero-opponent")).toHaveTextContent("Opponent");
  });
});

describe("R2990004 the watchers' emotes at the online table", () => {
  function deliver(frame: Record<string, unknown>): void {
    act(() => {
      live().onmessage?.({ data: JSON.stringify(frame) });
    });
  }

  function watchers(): (string | null)[] {
    return screen.queryAllByTestId(sidelineTestid.emote).map((show) => show.getAttribute("data-watcher"));
  }

  afterEach(() => {
    writeSettings({ muteSpectatorEmotes: false });
  });

  it("R2990000 a relayed spectatorEmote shows in the sideline strip under the watcher's name, and the board offers no menu", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    expect(screen.queryByTestId(sidelineTestid.strip)).toBeNull();

    deliver({ type: "spectatorEmote", watcher: "Wes#13", emote: "party" });

    const strip = screen.getByTestId(sidelineTestid.strip);
    expect(within(strip).getByTestId(sidelineTestid.emote)).toHaveAttribute("data-emote", "party");
    expect(strip).toHaveTextContent("Wes#13");
    expect(screen.queryByTestId(sidelineTestid.menu)).toBeNull();
    // Cosmetic: nothing went back out for it.
    expect(live().frames().map((frame) => frame.type)).toEqual(["hello"]);
  });

  it("R2990004 Mute hides the watchers' emotes for the rest of the match", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    deliver({ type: "spectatorEmote", watcher: "Wes#13", emote: "party" });
    expect(watchers()).toEqual(["Wes#13"]);

    fireEvent.click(screen.getByTestId(sidelineTestid.mute));
    expect(watchers()).toEqual([]);
    deliver({ type: "spectatorEmote", watcher: "Ann#2", emote: "sob" });
    expect(watchers()).toEqual([]);
    expect(screen.getByTestId(sidelineTestid.mute)).toHaveTextContent("Spectators muted");
  });

  it("R2990004 with muteSpectatorEmotes on, a watcher's emote never shows", () => {
    writeSettings({ muteSpectatorEmotes: true });
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    deliver({ type: "spectatorEmote", watcher: "Wes#13", emote: "party" });
    expect(screen.queryByTestId(sidelineTestid.strip)).toBeNull();
  });
});

describe("the XP reveal on a finished match (#1664)", () => {
  const finished = baseView({ viewer: "p1", active: "p1", result: { winner: "p1", reason: "hero-death" } });
  const economy = {
    jlore: 30,
    xp: 540,
    jloreCapped: false,
    tracks: [
      {
        setId: "Core",
        before: { level: 1, xp: 60, levelXp: 100, xpToNext: 40 },
        after: { level: 2, xp: 130, levelXp: 200, xpToNext: 170 },
        levels: [{ level: 2, rewards: { jlore: 25, setPacks: 2, cardTokens: 3 } }],
      },
    ],
    quests: [{ questId: "win-3", title: "Win 3 games", jlore: 80, xp: 4000 }],
  };

  function push(view: ReturnType<typeof baseView>, extra: Record<string, unknown> = {}): void {
    act(() => {
      live().onmessage?.({ data: JSON.stringify({ type: "view", view, ...extra }) });
    });
  }

  /** `announceWallet`'s event, counted: the pill reads the wallet again for each. */
  function watchWallet(): () => number {
    let count = 0;
    const onChanged = (): void => {
      count += 1;
    };
    window.addEventListener("jackioh:wallet-changed", onChanged);
    onTestFinished(() => {
      window.removeEventListener("jackioh:wallet-changed", onChanged);
    });
    return () => count;
  }

  it("#1664 plays the tracks and lists the quests under the result once the server's economy arrives and the panel is in", () => {
    vi.useFakeTimers();
    onTestFinished(() => {
      vi.useRealTimers();
    });
    const announced = watchWallet();
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    // The result lands first; the economy comes with the view that follows its write.
    push(finished);
    expect(screen.getByTestId("result-back")).toBeInTheDocument();
    expect(screen.queryByTestId("xp-reveal")).toBeNull();
    expect(announced()).toBe(0);

    push(finished, { economy });
    expect(announced()).toBe(1);
    // The panel waits out the effects layer's Victory, and the bars wait for it: they play where they are seen.
    expect(screen.getByTestId("result-overlay")).toHaveAttribute("data-revealed", "false");
    expect(screen.queryByTestId("xp-reveal")).toBeNull();
    act(() => {
      vi.advanceTimersByTime(resultRevealMs());
    });
    expect(screen.getByTestId("result-overlay")).toHaveAttribute("data-revealed", "true");
    expect(screen.getByTestId("xp-reveal-bar-Core")).toHaveTextContent("Core track");
    expect(screen.getByTestId("xp-reveal-level-Core")).toHaveAttribute("data-level", "1");
    expect(screen.getByTestId("xp-reveal-quest-win-3")).toHaveTextContent("Win 3 games");
    expect(screen.getByTestId("xp-reveal-quest-win-3")).toHaveTextContent("80 Jlore · 4,000 XP");
    expect(announced()).toBe(1);

    // Every later view of the seat carries it: the bars play on and the pill is told once.
    push(finished, { economy });
    expect(screen.getAllByTestId("xp-reveal")).toHaveLength(1);
    expect(announced()).toBe(1);
  });

  it("#1664 shows nothing, and tells the pill nothing, for a match that paid no economy", async () => {
    const announced = watchWallet();
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ view: finished });
    expect(await screen.findByTestId("result-back")).toBeInTheDocument();
    expect(screen.queryByTestId("xp-reveal")).toBeNull();
    expect(announced()).toBe(0);
  });

  it("#1664 an economy on a game still being played shows no bars", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ economy });
    expect(screen.queryByTestId("xp-reveal")).toBeNull();
  });

  it("R4977000 a paid result loads the account's card proficiency again, once however many views carry it", async () => {
    onTestFinished(() => {
      resetProficiencySyncForTests();
    });
    const load = vi.fn(() => Promise.resolve({ cards: [] }));
    const api: ProficiencyAccountApi = { load, put: vi.fn(() => Promise.resolve({ cards: [] })) };
    const account: Account = {
      kind: "ready",
      token: "tok",
      me: { profile: { id: "p1", status: "active" }, needsInviteCode: false, emailVerified: true, currentMatchId: null, email: "p1@example.com" },
    };
    // The shared sync every gated screen mounts (`Gated`, main.tsx) has loaded the account's copy once.
    renderHook(() => {
      useProficiencyAccountSync(account, api);
    });
    await settle();
    expect(load).toHaveBeenCalledTimes(1);

    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    push(finished);
    await settle();
    expect(load).toHaveBeenCalledTimes(1);

    push(finished, { economy });
    await settle();
    expect(load).toHaveBeenCalledTimes(2);

    // Every later view of the seat carries the economy: no further load.
    push(finished, { economy });
    await settle();
    expect(load).toHaveBeenCalledTimes(2);
  });
});

describe("the death screen's rematch offers (R672)", () => {
  /** A finished game of a series in this status, shaped like the R259 block's answer. */
  function seriesIn(status: string): Record<string, unknown> {
    const decks = [0, 1, 2].map((slot) => ({
      slot,
      name: `Deck ${String(slot + 1)}`,
      cards: [],
      won: false,
      games: 0,
    }));
    return {
      id: "series-1",
      status,
      gameNo: 1,
      winsNeeded: SERIES_WINS_NEEDED,
      maxGames: SERIES_MAX_GAMES,
      pickDeadline: null,
      now: 0,
      currentMatchId: "m-1",
      ranked: true,
      you: { seat: "p1", wins: 0, trioName: "Main trio", decks, pick: null, autoPick: false },
      opponent: { wins: 0, decks: decks.map(({ slot }) => ({ slot, won: false })), picked: false },
      games: [],
      result: null,
    };
  }

  /** `GET /api/matches/m-1/series` answers this series (or none); `/rematch` says the opponent is here. */
  function stubMatchFetch(series: Record<string, unknown> | null): void {
    vi.stubGlobal(
      "fetch",
      vi.fn((url: string) =>
        Promise.resolve({
          ok: true,
          status: 200,
          text: () =>
            Promise.resolve(
              JSON.stringify(
                String(url).includes("/api/matches/m-1/rematch")
                  ? { youOffered: null, opponentOffer: null, opponentHere: true, matchId: null }
                  : String(url).includes("/series")
                    ? { series }
                    : { version: "v1", defs: {} },
              ),
            ),
        } as unknown as Response),
      ),
    );
  }

  function finish(): void {
    attach({
      view: baseView({ viewer: "p1", active: "p1", result: { winner: "p1", reason: "hero-death" } }),
    });
  }

  it("offers a rematch on a finished game that is in no series", async () => {
    stubMatchFetch(null);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    finish();

    expect(await screen.findByTestId("rematch-offer")).toBeInTheDocument();
    expect(screen.getByTestId("rematch-double")).toBeInTheDocument();
  });

  for (const state of ["playing", "over"] as const) {
    it(`shows no rematch on a series game while it is ${state}: the continue flow owns what comes next`, async () => {
      stubMatchFetch(seriesIn(state));
      render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
      finish();

      // The banner read the series (so the hook ran), yet no rematch rendered for it.
      await screen.findByTestId("series-banner");
      await act(async () => {});
      expect(screen.queryByTestId("rematch-offer")).toBeNull();
      expect(screen.queryByTestId("rematch-double")).toBeNull();
    });
  }

  it("takes the seat to the rematch even after View the board folded the panel", async () => {
    vi.mocked(navigate).mockClear();
    // The rematch answers are held back until the panel is folded, so nothing can have navigated yet.
    const releaseRematch: Array<(body: string) => void> = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((url: string) =>
        Promise.resolve({
          ok: true,
          status: 200,
          text: () => {
            if (String(url).includes("/api/matches/m-1/rematch")) {
              return new Promise<string>((resolve) => {
                releaseRematch.push(resolve);
              });
            }
            return Promise.resolve(
              JSON.stringify(String(url).includes("/series") ? { series: null } : { version: "v1", defs: {} }),
            );
          },
        } as unknown as Response),
      ),
    );
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    finish();

    // Fold the panel to its chip: the buttons unmount with it.
    fireEvent.click(await screen.findByTestId("result-view-board"));
    expect(screen.getByTestId("result-reopen")).toBeInTheDocument();
    expect(screen.queryByTestId("rematch-offer")).toBeNull();
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();

    // The matching offer lands afterwards: the watcher outlives the fold and navigates.
    // (The buttons' released poll is dropped by their unmount guard.)
    await act(async () => {
      for (const release of releaseRematch) {
        release(JSON.stringify({ youOffered: 1, opponentOffer: 1, opponentHere: true, matchId: "match-2" }));
      }
    });
    await waitFor(() => {
      expect(vi.mocked(navigate)).toHaveBeenCalledWith("/match/match-2");
    });
  });

  /** The test above's held rematch answers, plus `stubReplayFetch`'s replay pages and this `/series`. */
  function stubHeldRematchFetch(series: Record<string, unknown> | null): Array<(body: string) => void> {
    signInForReplay();
    const steps = foldedReplaySteps();
    const releaseRematch: Array<(body: string) => void> = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((url: string) => {
        const address = new URL(String(url), "http://localhost");
        if (address.pathname === "/api/matches/m-1/rematch") {
          return Promise.resolve({
            ok: true,
            status: 200,
            text: () =>
              new Promise<string>((resolve) => {
                releaseRematch.push(resolve);
              }),
          } as unknown as Response);
        }
        const body = address.pathname === "/api/replays/m-1"
          ? (() => {
              const from = Number(address.searchParams.get("from") ?? "0");
              const count = Number(address.searchParams.get("count") ?? "1");
              return { matchId: "m-1", from, steps: steps.slice(from, from + count), total: steps.length };
            })()
          : address.pathname.endsWith("/series")
            ? { series }
            : { version: "v1", defs: {} };
        return Promise.resolve({ ok: true, status: 200, text: () => Promise.resolve(JSON.stringify(body)) } as unknown as Response);
      }),
    );
    return releaseRematch;
  }

  const AGREED = JSON.stringify({ youOffered: 1, opponentOffer: 1, opponentHere: true, matchId: "match-2" });

  it("takes the seat to the rematch even from the finished match's replay", async () => {
    vi.mocked(navigate).mockClear();
    // Held until the replay is open: the board's polls are then dropped by their unmount guard, so only
    // a watcher mounted beside the replay can navigate.
    const releaseRematch = stubHeldRematchFetch(null);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    finish();

    fireEvent.click(await screen.findByTestId(matchTestid.watchReplay));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();

    await act(async () => {
      for (const release of releaseRematch) release(AGREED);
    });
    await waitFor(() => {
      expect(vi.mocked(navigate)).toHaveBeenCalledWith("/match/match-2");
    });
  });

  it("R10420003 a guest's finished game offers a rematch and no replay, and reads nothing an account has", async () => {
    stubMatchFetch(null);
    render(<MatchRoute matchId="m-1" token={`${DEVICE_KEY_PREFIX}guest`} socketFactory={socketFactory} />);
    finish();
    expect(await screen.findByTestId("rematch-offer")).toBeInTheDocument();
    expect(screen.queryByTestId(matchTestid.watchReplay)).toBeNull();
    expect(screen.queryByTestId(matchTestid.shareLastTurn)).toBeNull();
    const asked = vi.mocked(fetch).mock.calls.map(([input]) => new URL(String(input), "http://localhost").pathname);
    expect([...new Set(asked)]).toEqual(["/api/matches/m-1/rematch"]);
  });

  it("R10420006 one quiet line after a guest's first Casual game and every fifth after it, and after no other", async () => {
    stubMatchFetch(null);
    const says = async (matchId: string): Promise<boolean> => {
      render(<MatchRoute matchId={matchId} token={`${DEVICE_KEY_PREFIX}guest`} socketFactory={socketFactory} />);
      finish();
      await screen.findByTestId("result-back");
      const line = screen.queryByTestId(matchTestid.accountKeeps);
      if (line !== null) expect(line).toHaveTextContent("An account keeps your rank, decks and cards.");
      cleanup();
      return line !== null;
    };
    expect(await says("m-lobby"), "a private lobby's game").toBe(false);
    const said: number[] = [];
    for (let game = 1; game <= CASUAL_LINE_EVERY_GAMES + 2; game += 1) {
      noteCasualGame(`m-${String(game)}`);
      noteCasualGame(`m-${String(game)}`);
      if (await says(`m-${String(game)}`)) said.push(game);
    }
    expect(said).toEqual([1, CASUAL_LINE_EVERY_GAMES + 1]);
    expect(await says("m-lobby")).toBe(false);
  });

  it("takes a series game's seat to no rematch from the board or from its replay, and Back shows the result again", async () => {
    vi.mocked(navigate).mockClear();
    const releaseRematch = stubHeldRematchFetch(seriesIn("playing"));
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    finish();

    // The board: once the series is in, nothing that navigates is still polling, so the agreed answer goes nowhere.
    await screen.findByTestId("series-banner");
    await act(async () => {
      for (const release of releaseRematch) release(AGREED);
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();

    // The replay: no watcher mounts beside it either.
    fireEvent.click(await screen.findByTestId(matchTestid.watchReplay));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    await act(async () => {
      for (const release of releaseRematch) release(AGREED);
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId(replayTestid.back));
    expect(await screen.findByTestId(matchTestid.watchReplay)).toBeInTheDocument();
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
    expect(screen.queryByTestId("rematch-offer")).toBeNull();
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();
  });
});

describe("R3213000 the post-game frames on the board", () => {
  const PERIOD = SERIES_POLL_SECONDS * 1000;
  const FINISHED = baseView({ viewer: "p1", active: "p1", result: { winner: "p1", reason: "hero-death" } });

  /** A series game's series in this status, at this game, as the R259 block's answer is shaped. */
  function seriesAt(status: "playing" | "picking", gameNo: number): Record<string, unknown> {
    const decks = [0, 1, 2].map((slot) => ({ slot, name: `Deck ${String(slot + 1)}`, cards: [], won: false, games: 0 }));
    return {
      id: "series-1",
      status,
      gameNo,
      winsNeeded: SERIES_WINS_NEEDED,
      maxGames: SERIES_MAX_GAMES,
      pickDeadline: null,
      now: 0,
      currentMatchId: status === "playing" ? "m-1" : null,
      ranked: true,
      you: { seat: "p1", wins: gameNo - 1, trioName: "Main trio", decks, pick: null, autoPick: false },
      opponent: { wins: 0, decks: decks.map(({ slot }) => ({ slot, won: false })), picked: false },
      games: [],
      result: null,
    };
  }

  /** `/series` answers this series (or none), `/rematch` that the opponent is here; it returns the calls. */
  function stubPostGameFetch(series: Record<string, unknown> | null): { rematch: () => number; series: () => number } {
    const fetchMock = vi.fn((url: string) =>
      Promise.resolve({
        ok: true,
        status: 200,
        text: () =>
          Promise.resolve(
            JSON.stringify(
              String(url).includes("/api/matches/m-1/rematch")
                ? { youOffered: null, opponentOffer: null, opponentHere: true, matchId: null }
                : String(url).includes("/api/matches/m-1/series")
                  ? { series }
                  : { version: "v1", defs: {} },
            ),
          ),
      } as unknown as Response),
    );
    vi.stubGlobal("fetch", fetchMock);
    const count = (path: string) => (): number => fetchMock.mock.calls.filter(([url]) => String(url).includes(path)).length;
    return { rematch: count("/api/matches/m-1/rematch"), series: count("/api/matches/m-1/series") };
  }

  function deliver(frame: Record<string, unknown>): void {
    act(() => {
      live().onmessage?.({ data: JSON.stringify(frame) });
    });
  }

  function drop(): void {
    act(() => {
      live().onclose?.({ code: 1006, reason: "", wasClean: false });
    });
  }

  afterEach(() => {
    vi.useRealTimers();
  });

  it("R3213000 while the socket pushes the rematch status, the board reads none through the result, and reads it once the socket drops", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const reads = stubPostGameFetch(null);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    deliver({ type: "rematch", v: POST_GAME_FRAME_VERSION, youOffered: null, opponentOffer: 2, opponentHere: true, matchId: null, mode: "bo1" });
    pushView(FINISHED);
    await settle({ advance: 3 * PERIOD });

    expect(reads.rematch()).toBe(0);
    expect(screen.getByTestId("rematch-incoming")).toHaveTextContent(/double-or-nothing/i);

    drop();
    await settle({ advance: 0 });
    expect(reads.rematch()).toBe(1);
  });

  it("R3213000 while the socket pushes the series, the board reads it no more through the result, and reads it once the socket drops", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const reads = stubPostGameFetch(seriesAt("playing", 1));
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    deliver({ type: "series", v: POST_GAME_FRAME_VERSION, series: seriesAt("playing", 1) });
    await settle({ advance: 0 });
    // The mount's read went out before the socket's greeting.
    const mounted = reads.series();

    pushView(FINISHED);
    deliver({ type: "series", v: POST_GAME_FRAME_VERSION, series: seriesAt("picking", 2) });
    await settle({ advance: 3 * PERIOD });

    expect(reads.series()).toBe(mounted);
    expect(screen.getByTestId("series-banner-continue")).toHaveTextContent("Continue to game 2");
    expect(screen.getByTestId("series-banner")).toHaveTextContent("You 1 – 0 Opponent");
    // A series game offers no rematch, so nothing reads one either.
    expect(reads.rematch()).toBe(0);

    drop();
    await settle({ advance: 0 });
    expect(reads.series()).toBe(mounted + 1);
    await settle({ advance: PERIOD });
    expect(reads.series()).toBe(mounted + 2);
  });

  it("R3694000 a finished match's socket closed with MATCH_OVER_CLOSE_CODE keeps the result panel, shows no error line, offers no rematch and reads its status once", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const reads = stubPostGameFetch(null);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    deliver({ type: "rematch", v: POST_GAME_FRAME_VERSION, youOffered: null, opponentOffer: null, opponentHere: true, matchId: null, mode: "bo1" });
    pushView(FINISHED);
    await settle({ advance: 0 });
    expect(screen.getByTestId("rematch-offer")).toBeInTheDocument();

    // The rematch window is over: the server closes the socket for good.
    act(() => {
      live().onclose?.({ code: MATCH_OVER_CLOSE_CODE, reason: "the match is over", wasClean: true });
    });
    await settle({ advance: 0 });

    expect(screen.getByTestId("match-status")).toHaveAttribute("data-connection", "closed");
    expect(screen.getByTestId("result-overlay")).toBeInTheDocument();
    expect(screen.getByTestId("result-back")).toBeInTheDocument();
    for (const absent of ["action-error", "match-gone", "rematch-offer", "rematch-double", "rematch-incoming"]) {
      expect(screen.queryByTestId(absent), absent).toBeNull();
    }
    // Nothing reconnects, and the status is read once (a rematch made in the window's last moment).
    expect(sockets).toHaveLength(1);
    expect(reads.rematch()).toBe(1);
    await settle({ advance: 3 * PERIOD });
    expect(reads.rematch()).toBe(1);
  });

  it("R3791000 the board's result panel says the opponent has left once the socket's rematch frame says so, and the waiting line gives way", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    stubPostGameFetch(null);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    deliver({ type: "rematch", v: POST_GAME_FRAME_VERSION, youOffered: 1, opponentOffer: null, opponentHere: true, matchId: null, mode: "bo1" });
    pushView(FINISHED);
    await settle({ advance: 0 });
    expect(screen.getByTestId("rematch-status")).toHaveTextContent(/waiting for your opponent/i);
    expect(screen.queryByTestId("rematch-left")).toBeNull();

    deliver({ type: "rematch", v: POST_GAME_FRAME_VERSION, youOffered: 1, opponentOffer: null, opponentHere: false, matchId: null, mode: "bo1" });
    await settle({ advance: 0 });
    expect(screen.getByTestId("rematch-left")).toHaveTextContent("Your opponent has left.");
    for (const absent of ["rematch-status", "rematch-offer", "rematch-double"]) {
      expect(screen.queryByTestId(absent), absent).toBeNull();
    }
  });

  it("R3791000 a game that ended by the opponent's disconnect leaves the saying to the result", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    stubPostGameFetch(null);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    deliver({ type: "rematch", v: POST_GAME_FRAME_VERSION, youOffered: null, opponentOffer: null, opponentHere: false, matchId: null, mode: "bo1" });
    pushView(baseView({ viewer: "p1", active: "p1", result: { winner: "p1", reason: "disconnect" } }));
    await settle({ advance: 0 });

    expect(screen.getByTestId("result-overlay")).toHaveTextContent("Your opponent left the match.");
    expect(screen.queryByTestId("rematch-left")).toBeNull();
  });
});

describe("a socket refused mid-game", () => {
  it("tells the player in words, not with the server's reason", () => {
    const logged = vi.spyOn(console, "error").mockImplementation(() => undefined);
    try {
      render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
      attach({ legal: [{ type: "endTurn" }] });
      act(() => {
        live().onclose?.({ code: FORBIDDEN_CLOSE, reason: "", wasClean: true });
      });
      expect(document.body.textContent).not.toMatch(/refused this match socket/);
      expect(screen.getByTestId("match-status")).toHaveAttribute("data-connection", "refused");
      expect(document.body.textContent).toMatch(/This match isn't available/);
      // A refusal is settled: no retry is offered.
      expect(screen.queryByTestId("match-reconnect")).toBeNull();
    } finally {
      logged.mockRestore();
    }
  });
});

describe("a match voided mid-game (#1899)", () => {
  it("#1899 a match voided on a live board says it is gone and offers Back to Play, not a reconnect", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    expect(screen.queryByTestId("match-gone")).toBeNull();

    act(() => {
      live().onclose?.({ code: VOIDED_CLOSE_CODE, reason: "voided", wasClean: true });
    });
    expect(screen.getByTestId("match-status")).toHaveAttribute("data-connection", "closed");
    expect(screen.getByTestId("match-gone")).toHaveTextContent("This match is no longer available.");
    expect(screen.getByTestId("hero-you")).toBeInTheDocument();
    expect(screen.queryByTestId("match-reconnect")).toBeNull();
    expect(sockets).toHaveLength(1);

    const link = within(screen.getByTestId("match-gone")).getByRole("link", { name: "Back to Play" });
    expect(link).toHaveAttribute("href", "/play");
    vi.mocked(navigate).mockClear();
    fireEvent.click(link);
    expect(vi.mocked(navigate)).toHaveBeenCalledWith("/play");
  });

  it("#1899 a voided result's view, then the void's close, shows the gone notice", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    // What the server sends a voided match: its last view, then the close (R679).
    pushView(baseView({ viewer: "p1", active: "p1", phase: "over", result: { winner: "draw", reason: "voided" } }));
    act(() => {
      live().onclose?.({ code: VOIDED_CLOSE_CODE, reason: "voided", wasClean: true });
    });
    expect(screen.getByTestId("match-gone")).toHaveTextContent("This match is no longer available.");
    expect(screen.getByTestId("match-status")).toHaveAttribute("data-connection", "closed");
  });

  it("#1899 an ordinary drop mid-game still says Reconnecting… with Reconnect now, and no gone notice", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    act(() => {
      live().onclose?.({ code: 1006, reason: "", wasClean: false });
    });
    const status = screen.getByTestId("match-status");
    expect(status).toHaveAttribute("data-connection", "reconnecting");
    expect(status).toHaveTextContent("Reconnecting…");
    expect(screen.getByTestId("match-reconnect")).toHaveTextContent("Reconnect now");
    expect(screen.queryByTestId("match-gone")).toBeNull();
  });
});

describe("#10283 a finished board's status line", () => {
  it("#10283 a finished board closed past its rematch window says Game over, never Disconnected", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    pushView(baseView({ viewer: "p1", active: "p1", result: { winner: "p1", reason: "hero-death" } }));
    act(() => {
      live().onclose?.({ code: MATCH_OVER_CLOSE_CODE, reason: "the match is over", wasClean: true });
    });
    const status = screen.getByTestId("match-status");
    expect(status).toHaveAttribute("data-connection", "closed");
    expect(status).toHaveTextContent("Game over");
    expect(status).not.toHaveTextContent("Disconnected");
    expect(status.parentElement).toHaveTextContent("Online match");
    expect(screen.queryByTestId("match-reconnect")).toBeNull();
    expect(screen.queryByTestId("match-play-here")).toBeNull();
  });

  it("#10283 a voided board names the voided state, with no Reconnect or Play here", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    // What the server sends a voided match: its last view, then the close (R679).
    pushView(baseView({ viewer: "p1", active: "p1", phase: "over", result: { winner: "draw", reason: "voided" } }));
    act(() => {
      live().onclose?.({ code: VOIDED_CLOSE_CODE, reason: "voided", wasClean: true });
    });
    const status = screen.getByTestId("match-status");
    expect(status).toHaveAttribute("data-connection", "closed");
    expect(status).toHaveTextContent("This match is no longer available.");
    expect(screen.queryByTestId("match-reconnect")).toBeNull();
    expect(screen.queryByTestId("match-play-here")).toBeNull();
  });

  it("#10283 a finished board whose socket is still open keeps the live line", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    pushView(baseView({ viewer: "p1", active: "p1", result: { winner: "p1", reason: "hero-death" } }));
    const status = screen.getByTestId("match-status");
    expect(status).toHaveAttribute("data-connection", "open");
    expect(status).toHaveTextContent("Connected");
  });
});

describe("R9577001 a seat the server has no room for yet", () => {
  const refuse = (code: number): void => {
    act(() => {
      live().onclose?.({ code, reason: "too many", wasClean: true });
    });
  };

  it("R9577001 says what happened before the first view, instead of Reconnecting…", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    refuse(WS_CLOSE_ADDRESS_FULL);
    expect(screen.getByTestId("match-connecting")).toHaveTextContent("Too many players are connected from your network");
    expect(screen.getByTestId("match-connecting")).not.toHaveTextContent("Reconnecting…");
    expect(screen.getByTestId("match-reconnect")).toHaveTextContent("Reconnect now");
  });

  it("R9577001 says what happened on a live board, instead of Reconnecting…", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    refuse(WS_CLOSE_ACCOUNT_FULL);
    expect(screen.getByTestId("match-status")).toHaveTextContent("Too many tabs or devices are connected to your account");
    expect(screen.getByTestId("match-status")).not.toHaveTextContent("Reconnecting…");
  });
});

describe("R7097000 an emote picked while the match socket is down", () => {
  const emoteFrames = (): Record<string, unknown>[] => live().frames().filter((frame) => frame.type === "emote");

  it("R7097000 a dropped socket greys the menu and shows no bubble; the reopened socket sends the pick", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    act(() => {
      live().onclose?.({ code: 1006, reason: "", wasClean: false });
    });
    expect(screen.getByTestId("match-status")).toHaveAttribute("data-connection", "reconnecting");

    fireEvent.click(screen.getByTestId("hero-you"));
    expect(screen.getByTestId("emote-menu")).toHaveAttribute("data-offline", "true");
    const item = within(screen.getByTestId("emote-menu")).getAllByRole("menuitem").at(0);
    if (item === undefined) throw new Error("the menu has no items");
    expect(item).toBeDisabled();
    fireEvent.click(item);
    expect(screen.queryByTestId("emote-bubble")).toBeNull();
    expect(emoteFrames()).toHaveLength(0);

    // The socket comes back (the status line's Reconnect now opens a fresh one): the same menu works.
    fireEvent.click(screen.getByTestId("match-reconnect"));
    attach({ legal: [{ type: "endTurn" }] });
    expect(screen.getByTestId("match-status")).toHaveAttribute("data-connection", "open");
    const menu = screen.queryByTestId("emote-menu");
    if (menu === null) fireEvent.click(screen.getByTestId("hero-you"));
    expect(screen.getByTestId("emote-menu")).not.toHaveAttribute("data-offline");
    const open = within(screen.getByTestId("emote-menu")).getAllByRole("menuitem").at(0);
    if (open === undefined) throw new Error("the menu has no items");
    expect(open).toBeEnabled();
    fireEvent.click(open);
    expect(within(screen.getByTestId("hero-you")).getByTestId("emote-bubble")).toBeInTheDocument();
    expect(emoteFrames()).toHaveLength(1);
  });
});

describe("R3767000 a game another tab or device took the seat of", () => {
  function seatTaken(): void {
    act(() => {
      live().onclose?.({ code: SEAT_TAKEN_CLOSE_CODE, reason: "", wasClean: true });
    });
  }

  it("R3767000 before the first view the replaced tab says the game is open elsewhere with Play here, not Joining; a press opens one socket", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    seatTaken();
    expect(screen.getByTestId("match-elsewhere")).toHaveTextContent(
      "This game is open in another tab or on another device.",
    );
    expect(screen.queryByTestId("gate-loading")).toBeNull();
    expect(screen.queryByTestId("match-reconnect")).toBeNull();
    expect(sockets).toHaveLength(1);

    fireEvent.click(screen.getByTestId("match-play-here"));
    expect(sockets).toHaveLength(2);

    attach({ legal: [{ type: "endTurn" }] });
    expect(screen.getByTestId("match-status")).toHaveAttribute("data-connection", "open");
    expect(screen.queryByTestId("match-elsewhere")).toBeNull();
    expect(screen.queryByTestId("match-play-here")).toBeNull();
  });

  it("R3767000 on a live board the status line says so and offers Play here, never Reconnect now or the gone notice", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    seatTaken();

    const status = screen.getByTestId("match-status");
    expect(status).toHaveAttribute("data-connection", "elsewhere");
    expect(status).toHaveTextContent("This game is open in another tab or on another device");
    expect(status).toHaveTextContent(connectionWords("elsewhere"));
    expect(screen.getByTestId("match-play-here")).toHaveTextContent("Play here");
    expect(screen.queryByTestId("match-reconnect")).toBeNull();
    expect(screen.queryByTestId("match-gone")).toBeNull();
    expect(screen.getByTestId("hero-you")).toBeInTheDocument();
    expect(sockets).toHaveLength(1);

    fireEvent.click(screen.getByTestId("match-play-here"));
    expect(sockets).toHaveLength(2);
    expect(screen.getByTestId("match-status")).toHaveAttribute("data-connection", "connecting");
  });
});

describe("R8492000 a tab that does not hold the seat has no turn clock, beats or Your turn title", () => {
  const NOW = 1_000_000;
  // A server view always carries `clockMs`: the board would draw it as a frozen clock where its slot is null.
  const TURN = baseView({ viewer: "p1", active: "p1", turn: 3, clockMs: 20_000 });
  let engine: FakeAudioEngine;
  let vibrate: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "setTimeout", "clearTimeout", "performance", "Date"] });
    engine = fakeAudioEngine();
    setAudioEngineForTests(engine);
    vibrate = vi.fn(() => true);
    Object.defineProperty(navigator, "vibrate", { configurable: true, value: vibrate });
    const noop = (): void => undefined;
    vi.spyOn(window, "matchMedia").mockImplementation((query: string) => ({
      media: query,
      matches: query === COARSE_POINTER_QUERY,
      onchange: null,
      addListener: noop,
      removeListener: noop,
      addEventListener: noop,
      removeEventListener: noop,
      dispatchEvent: () => false,
    }));
    resetHapticsSettingsForTests();
    resetSharedHapticsForTests();
    resetAudioSettingsForTests();
  });

  afterEach(() => {
    cleanup();
    vi.useRealTimers();
    setAudioEngineForTests(null);
    Reflect.deleteProperty(navigator, "vibrate");
    resetHapticsSettingsForTests();
    resetSharedHapticsForTests();
    resetAudioSettingsForTests();
  });

  /** The clock alarm's beats: `playSfx` calls marked `alarm: true`, on the engine or on any scope it made. */
  function alarmBeats(): number {
    const sinks = [engine, ...engine.scope.mock.results.map((result) => result.value as { playSfx: FakeAudioEngine["playSfx"] })];
    return sinks.flatMap((sink) => sink.playSfx.mock.calls.filter((call) => call[3]?.alarm === true)).length;
  }
  function clockFrame(ms: number): void {
    act(() => {
      live().onmessage?.({
        data: JSON.stringify({
          type: "clock",
          now: NOW,
          clocks: {
            turnDeadline: NOW + ms,
            promptDeadline: null,
            graceDeadline: { p1: null, p2: null },
            ceilingAt: NOW + 3_600_000,
          },
        }),
      });
    });
  }
  /** One second at a time, so the alarm reads each reading as a player's page would. */
  function run(ms: number): void {
    for (let elapsed = 0; elapsed < ms; elapsed += 1000) {
      act(() => {
        vi.advanceTimersByTime(1000);
      });
    }
  }
  const turnClock = (): Element | null => document.querySelector(".turn-mechanism .clock");

  /** The board is up on the viewer's own turn, 20 s on the turn deadline. */
  function boardUp(): void {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    act(() => {
      live().readyState = 1;
      live().onopen?.({});
      live().onmessage?.({ data: JSON.stringify({ type: "view", view: TURN, legal: [{ type: "endTurn" }] }) });
    });
    clockFrame(20_000);
  }
  function close(code: number): void {
    act(() => {
      live().onclose?.({ code, reason: "", wasClean: true });
    });
  }
  /** Quiet as of the close: a beat booked a moment ahead before it may still sound, but no new one is booked. */
  function expectQuiet(booked: number): void {
    expect(turnClock()).toBeNull();
    expect(document.title).toBe("Match · JackiOh");
    run(25_000);
    expect(turnClock()).toBeNull();
    expect(alarmBeats()).toBe(booked);
    expect(vibrate).not.toHaveBeenCalled();
    expect(document.title).toBe("Match · JackiOh");
  }

  it("R8492000 holds the clock, its beats and the title while the seat is held, the control of the tests below", () => {
    boardUp();
    expect(turnClock()).not.toBeNull();
    expect(document.title).toBe("Your turn · JackiOh");
    run(25_000);
    expect(alarmBeats()).toBeGreaterThan(0);
    expect(vibrate).toHaveBeenCalledWith([...HAPTIC_PATTERNS.rope]);
  });

  it("R8492000 after a 4412 close the clock is gone, no beat sounds as the deadline passes, nothing buzzes and the title is plain", () => {
    boardUp();
    const booked = alarmBeats();
    close(SEAT_TAKEN_CLOSE_CODE);
    expect(screen.getByTestId("match-status")).toHaveAttribute("data-connection", "elsewhere");
    expectQuiet(booked);
  });

  it("R8492000 Play here, then a new view and clock frame, brings the clock, its beats and the title back", () => {
    boardUp();
    const booked = alarmBeats();
    close(SEAT_TAKEN_CLOSE_CODE);
    run(5_000);
    fireEvent.click(screen.getByTestId("match-play-here"));
    act(() => {
      live().readyState = 1;
      live().onopen?.({});
      live().onmessage?.({ data: JSON.stringify({ type: "view", view: TURN, legal: [{ type: "endTurn" }] }) });
    });
    // The old frame is the old deadline: no clock is drawn, none beats, while the fresh frame is awaited.
    expect(screen.getByTestId("match-status")).toHaveAttribute("data-connection", "open");
    expect(turnClock()).toBeNull();
    run(25_000);
    expect(turnClock()).toBeNull();
    expect(alarmBeats()).toBe(booked);
    expect(vibrate).not.toHaveBeenCalled();

    clockFrame(20_000);
    expect(turnClock()).toHaveAttribute("data-clock-side", "you");
    expect(document.title).toBe("Your turn · JackiOh");
    run(25_000);
    expect(alarmBeats()).toBeGreaterThan(0);
    expect(vibrate).toHaveBeenCalledWith([...HAPTIC_PATTERNS.rope]);
  });

  it("R8492000 a refusal after the board is up is quiet the same way", () => {
    boardUp();
    const booked = alarmBeats();
    close(FORBIDDEN_CLOSE);
    expect(screen.getByTestId("match-status")).toHaveAttribute("data-connection", "refused");
    expectQuiet(booked);
  });

  it("R8492000 a match called off after the board is up (closed with no result) is quiet the same way", () => {
    boardUp();
    const booked = alarmBeats();
    close(VOIDED_CLOSE_CODE);
    expect(screen.getByTestId("match-status")).toHaveAttribute("data-connection", "closed");
    expectQuiet(booked);
  });

  it("R8492000 a tab that is only reconnecting keeps its clock counting and its alarm armed", () => {
    boardUp();
    close(1006);
    expect(screen.getByTestId("match-status")).toHaveAttribute("data-connection", "reconnecting");
    expect(turnClock()).toHaveAttribute("data-clock-side", "you");
    expect(document.title).toBe("Your turn · JackiOh");
    run(25_000);
    expect(alarmBeats()).toBeGreaterThan(0);
  });
});

describe("R7243000 a finished game another tab or device took the seat of", () => {
  const PERIOD = SERIES_POLL_SECONDS * 1000;
  const FINISHED = baseView({ viewer: "p1", active: "p1", result: { winner: "p1", reason: "hero-death" } });

  /** `/rematch` answers that no rematch exists, until `made()` says the other seat's offer has made one. */
  function stubRematch(made: () => boolean): () => number {
    const fetchMock = vi.fn((url: string) =>
      Promise.resolve({
        ok: true,
        status: 200,
        text: () =>
          Promise.resolve(
            JSON.stringify(
              String(url).includes("/api/matches/m-1/rematch")
                ? { youOffered: 1, opponentOffer: 1, opponentHere: true, matchId: made() ? "match-2" : null }
                : String(url).includes("/api/matches/m-1/series")
                  ? { series: null }
                  : { version: "v1", defs: {} },
            ),
          ),
      } as unknown as Response),
    );
    vi.stubGlobal("fetch", fetchMock);
    return () => fetchMock.mock.calls.filter(([url]) => String(url).includes("/api/matches/m-1/rematch")).length;
  }

  /** The board is up with its result and the socket open; the close after it is the seat taken. */
  async function finishedThenTaken(): Promise<void> {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    pushView(FINISHED);
    await settle({ advance: 0 });
    act(() => {
      live().onclose?.({ code: SEAT_TAKEN_CLOSE_CODE, reason: "", wasClean: true });
    });
  }

  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    vi.mocked(navigate).mockClear();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("R7243000 a finished board whose seat another device took polls no rematch and follows none", async () => {
    let made = false;
    const reads = stubRematch(() => made);
    await finishedThenTaken();
    made = true;
    const before = reads();
    await settle({ advance: 3 * PERIOD });

    expect(screen.getByTestId("match-status")).toHaveAttribute("data-connection", "elsewhere");
    expect(screen.getByTestId("match-play-here")).toBeInTheDocument();
    expect(screen.getByTestId("result-overlay")).toBeInTheDocument();
    expect(reads()).toBe(before);
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();
    expect(sockets).toHaveLength(1);
  });

  it("R7243000 Play here on that board brings the follow back: the pushed rematch frame naming a match navigates", async () => {
    let made = false;
    stubRematch(() => made);
    await finishedThenTaken();
    made = true;
    await settle({ advance: PERIOD });
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId("match-play-here"));
    expect(sockets).toHaveLength(2);
    attach();
    pushView(FINISHED);
    act(() => {
      live().onmessage?.({
        data: JSON.stringify({
          type: "rematch",
          v: POST_GAME_FRAME_VERSION,
          youOffered: 1,
          opponentOffer: 1,
          opponentHere: true,
          matchId: "match-2",
          mode: "bo1",
        }),
      });
    });
    await settle({ advance: 0 });
    expect(vi.mocked(navigate)).toHaveBeenCalledWith("/match/match-2");
  });
});

describe("Reconnect now", () => {
  /** Drop the live socket the way a dead network does: an unclean close that backs off. */
  function drop(): void {
    act(() => {
      live().onclose?.({ code: 1006, reason: "", wasClean: false });
    });
  }

  it("shows only while the socket is reconnecting, and a click opens a socket at once", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    expect(screen.queryByTestId("match-reconnect")).toBeNull();

    attach({ legal: [{ type: "endTurn" }] });
    expect(screen.queryByTestId("match-reconnect")).toBeNull();

    drop();
    expect(screen.getByTestId("match-status")).toHaveAttribute("data-connection", "reconnecting");
    expect(screen.getByTestId("match-reconnect")).toHaveTextContent("Reconnect now");

    fireEvent.click(screen.getByTestId("match-reconnect"));
    expect(sockets).toHaveLength(2);

    attach({ legal: [{ type: "endTurn" }] });
    expect(screen.getByTestId("match-status")).toHaveAttribute("data-connection", "open");
    expect(screen.queryByTestId("match-reconnect")).toBeNull();
  });

  it("is offered on the holding panel too, when the first socket drops before any view", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    drop();
    expect(screen.getByTestId("match-connecting")).toContainElement(screen.getByTestId("match-reconnect"));

    fireEvent.click(screen.getByTestId("match-reconnect"));
    expect(sockets).toHaveLength(2);
  });

  it("a reconnect's first view takes down the not-connected alert", () => {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ legal: [{ type: "endTurn" }] });
    drop();

    fireEvent.click(screen.getByTestId("end-turn"));
    expect(screen.getByTestId("action-error")).toHaveTextContent(NOT_CONNECTED_ERROR);

    fireEvent.click(screen.getByTestId("match-reconnect"));
    act(() => {
      live().readyState = 1;
      live().onopen?.({});
    });
    // An open alone proves nothing: the alert stays until the server answers.
    expect(screen.getByTestId("action-error")).toHaveTextContent(NOT_CONNECTED_ERROR);

    act(() => {
      live().onmessage?.({
        data: JSON.stringify({
          type: "view",
          view: baseView({ viewer: "p1", active: "p1" }),
          legal: [{ type: "endTurn" }],
        }),
      });
    });
    expect(screen.queryByTestId("action-error")).toBeNull();
  });
});

describe("R768000 a finished match's replay from its result panel", () => {
  const steps = foldedReplaySteps();

  /**
   * `GET /api/replays/m-1?from=&count=` answers the folded game's steps, or never when `pages` is
   * `"pending"`; the rematch read says whether the opponent is still here (`opponentHere`); anything
   * else the catalog.
   */
  function stubReplayFetch(ranks?: unknown, pages: "served" | "pending" = "served", opponentHere = false): string[] {
    signInForReplay();
    const asked: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((url: string) => {
        const address = new URL(String(url), "http://localhost");
        if (pages === "pending" && address.pathname === "/api/replays/m-1") return new Promise<Response>(() => undefined);
        const body = address.pathname === "/api/replays/m-1"
          ? (() => {
              asked.push(address.search);
              const from = Number(address.searchParams.get("from") ?? "0");
              const count = Number(address.searchParams.get("count") ?? "1");
              return { matchId: "m-1", from, steps: steps.slice(from, from + count), total: steps.length };
            })()
          : address.pathname.endsWith("/ranks") && ranks !== undefined
            ? ranks
            : address.pathname.endsWith("/series")
              ? { series: null }
              : address.pathname.endsWith("/rematch")
                ? { youOffered: null, opponentOffer: null, opponentHere, matchId: null }
                : { version: "v1", defs: {} };
        return Promise.resolve({ ok: true, status: 200, text: () => Promise.resolve(JSON.stringify(body)) } as unknown as Response);
      }),
    );
    return asked;
  }

  function finish(): void {
    attach({ view: baseView({ viewer: "p1", active: "p1", result: { winner: "p1", reason: "hero-death" } }) });
  }

  it("R768000 Watch the replay loads the match's replay at step 0, and Back returns to the board", async () => {
    const asked = stubReplayFetch();
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    finish();

    fireEvent.click(await screen.findByTestId(matchTestid.watchReplay));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    expect(asked[0]).toContain("from=0");

    fireEvent.click(screen.getByTestId(replayTestid.back));
    expect(await screen.findByTestId(matchTestid.watchReplay)).toBeInTheDocument();
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
  });

  it("R4734000 after Watch the replay and Back, the result and its Rematch are in with no wait", async () => {
    stubReplayFetch(undefined, "served", true);
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    pushView(baseView({ viewer: "p1", active: "p1", result: { winner: "p1", reason: "hero-death" } }));
    // The result arrived on the mounted board: it waits for the effects layer's Victory.
    expect(screen.getByTestId("result-overlay")).toHaveAttribute("data-revealed", "false");

    fireEvent.click(await screen.findByTestId(matchTestid.watchReplay));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    fireEvent.click(screen.getByTestId(replayTestid.back));

    // Back mounts a fresh board on the finished game: nothing plays, so nothing is waited for.
    expect(await screen.findByTestId("rematch-offer")).toBeInTheDocument();
    expect(screen.getByTestId("result-overlay")).toHaveAttribute("data-revealed", "true");
    expect(screen.getByTestId("result-overlay").style.animationDelay).toBe("");
  });

  it("#3698 the match's replay names the opponent as the ranks read does", async () => {
    stubReplayFetch({
      ranked: false,
      seats: {
        p1: { profileId: "id-1", username: "Max#3", rank: { tier: "raisin", placementsPlayed: 2, placementGames: 5 }, you: true },
        p2: { profileId: "id-2", username: "Bob#12", rank: { tier: "raisin", placementsPlayed: 2, placementGames: 5 }, you: false },
      },
    });
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    finish();
    await screen.findByTestId(matchTestid.ranks);

    fireEvent.click(await screen.findByTestId(matchTestid.watchReplay));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    expect(screen.getByTestId("hero-opponent").querySelector(".hero-seat")).toHaveTextContent("Bob#12");
  });

  it("R768000 Share the last turn opens it at its last step with Share as GIF open", async () => {
    stubReplayFetch();
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    finish();

    fireEvent.click(await screen.findByTestId(matchTestid.shareLastTurn));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", String(steps.length - 1)));
    await waitFor(() => expect(screen.getByTestId(gifTestid.toggle)).toHaveAttribute("aria-expanded", "true"));
  });

  /** R4619000: the finished match at `/match/m-1`, with `/play` the page before it. */
  function finishedFromPlay(): void {
    window.history.replaceState(null, "", paths.play);
    window.history.pushState(null, "", paths.match("m-1"));
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    finish();
  }

  it("R4619000 one Back on a finished match's replay returns to its result, with no leave question", async () => {
    stubReplayFetch();
    finishedFromPlay();
    fireEvent.click(await screen.findByTestId(matchTestid.watchReplay));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));

    await pressBack();
    expect(await screen.findByTestId(matchTestid.watchReplay)).toBeInTheDocument();
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
    expect(screen.queryByTestId(leaveMatchTestid.dialog)).toBeNull();
    expect(window.location.pathname).toBe(paths.match("m-1"));
  });

  it("R4619000 Back closes a replay that is still loading", async () => {
    stubReplayFetch(undefined, "pending");
    finishedFromPlay();
    fireEvent.click(await screen.findByTestId(matchTestid.watchReplay));
    await screen.findByTestId(replayTestid.loading);

    await pressBack();
    expect(await screen.findByTestId(matchTestid.watchReplay)).toBeInTheDocument();
    expect(screen.queryByTestId(replayTestid.loading)).toBeNull();
    expect(window.location.pathname).toBe(paths.match("m-1"));
  });

  it("R4619000 the Share as GIF row is no layer: with it open, one Back closes the replay", async () => {
    stubReplayFetch();
    finishedFromPlay();
    fireEvent.click(await screen.findByTestId(matchTestid.shareLastTurn));
    await waitFor(() => expect(screen.getByTestId(gifTestid.toggle)).toHaveAttribute("aria-expanded", "true"));

    await pressBack();
    expect(await screen.findByTestId(matchTestid.watchReplay)).toBeInTheDocument();
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
  });

  it("R768000 a game still being played offers neither", () => {
    stubReplayFetch();
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    expect(screen.queryByTestId(matchTestid.watchReplay)).toBeNull();
    expect(screen.queryByTestId(matchTestid.shareLastTurn)).toBeNull();
  });

  it("a voided match's result offers neither, since the server keeps no record of it", async () => {
    stubReplayFetch();
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ view: baseView({ viewer: "p1", active: "p1", phase: "over", result: { winner: "draw", reason: "voided" } }) });
    expect(await screen.findByTestId("result-back")).toBeInTheDocument();
    expect(screen.queryByTestId(matchTestid.watchReplay)).toBeNull();
    expect(screen.queryByTestId(matchTestid.shareLastTurn)).toBeNull();
  });
});

// R2479000: the leave guard (R1754000) holds every way off a live online board. The real `navigate`
// goes back in for these tests so that the board's Back meets the guard; the rest keep the bare mock.
describe("#8768 a reported bot stays reported for its match", () => {
  const REPORT = "/api/matches/m-1/report-bot";
  const FINISHED = baseView({ viewer: "p1", active: "p1", result: { winner: "p1", reason: "hero-death" } });

  /**
   * The report answers 204 once `answer` settles, the replay pages serve the folded game, and anything else the
   * catalog. Returns the report requests alone: the route sends others.
   */
  function stubReportFetch(answer: Promise<void> = Promise.resolve()): string[] {
    signInForReplay();
    const steps = foldedReplaySteps();
    const reports: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((url: string) => {
        const address = new URL(String(url), "http://localhost");
        if (address.pathname === REPORT) {
          reports.push(address.pathname);
          return answer.then(() => ({ ok: true, status: 204, text: () => Promise.resolve("") }) as unknown as Response);
        }
        const body = address.pathname === "/api/replays/m-1"
          ? (() => {
              const from = Number(address.searchParams.get("from") ?? "0");
              const count = Number(address.searchParams.get("count") ?? "1");
              return { matchId: "m-1", from, steps: steps.slice(from, from + count), total: steps.length };
            })()
          : address.pathname.endsWith("/series")
            ? { series: null }
            : address.pathname.endsWith("/rematch")
              ? { youOffered: null, opponentOffer: null, opponentHere: false, matchId: null }
              : { version: "v1", defs: {} };
        return Promise.resolve({ ok: true, status: 200, text: () => Promise.resolve(JSON.stringify(body)) } as unknown as Response);
      }),
    );
    return reports;
  }

  /** A finished match whose other seat the server marked automated. */
  function finishAgainstBot(): void {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ view: FINISHED });
    act(() => {
      live().onmessage?.({
        data: JSON.stringify({ type: "portraits", p1: "gary", p2: "shredder", automated: { p1: false, p2: true } }),
      });
    });
  }

  function expectThanked(reports: string[]): void {
    expect(screen.getByTestId(reportBotTestid.done)).toBeInTheDocument();
    expect(screen.queryByTestId(reportBotTestid.button)).toBeNull();
    expect(reports).toEqual([REPORT]);
  }

  it("#8768 the thanks stays after View the board and Result", async () => {
    const reports = stubReportFetch();
    finishAgainstBot();
    fireEvent.click(await screen.findByTestId(reportBotTestid.button));
    await screen.findByTestId(reportBotTestid.done);

    fireEvent.click(screen.getByTestId("result-view-board"));
    expect(screen.queryByTestId(reportBotTestid.done)).toBeNull();
    fireEvent.click(screen.getByTestId("result-reopen"));
    expectThanked(reports);
  });

  it("#8768 the thanks stays after Watch the replay and Back", async () => {
    const reports = stubReportFetch();
    finishAgainstBot();
    fireEvent.click(await screen.findByTestId(reportBotTestid.button));
    await screen.findByTestId(reportBotTestid.done);

    fireEvent.click(screen.getByTestId(matchTestid.watchReplay));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    fireEvent.click(screen.getByTestId(replayTestid.back));
    await screen.findByTestId(matchTestid.watchReplay);
    expectThanked(reports);
  });

  it("#8768 a report still in flight when the panel folds comes back as sending, then as the thanks", async () => {
    let release: () => void = () => undefined;
    const reports = stubReportFetch(
      new Promise<void>((resolve) => {
        release = resolve;
      }),
    );
    finishAgainstBot();
    fireEvent.click(await screen.findByTestId(reportBotTestid.button));

    fireEvent.click(screen.getByTestId("result-view-board"));
    fireEvent.click(screen.getByTestId("result-reopen"));
    expect(screen.getByTestId(reportBotTestid.button)).toBeDisabled();

    release();
    await settle();
    expectThanked(reports);
  });
});

describe("R8804000 a finished game with a player's bot offers no rematch", () => {
  const RESULT_VIEW = baseView({ viewer: "p1", active: "p1", result: { winner: "p1", reason: "hero-death" } });

  /** Everything the route asks for, answered; returns the paths of the rematch requests alone. */
  function stubFetch(): string[] {
    signInForReplay();
    const steps = foldedReplaySteps();
    const asked: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((url: string) => {
        const { pathname, searchParams } = new URL(String(url), "http://localhost");
        if (pathname.endsWith("/rematch")) asked.push(pathname);
        const from = Number(searchParams.get("from") ?? "0");
        const count = Number(searchParams.get("count") ?? "1");
        const body = pathname === "/api/replays/m-1"
          ? { matchId: "m-1", from, steps: steps.slice(from, from + count), total: steps.length }
          : pathname.endsWith("/series")
            ? { series: null }
            : pathname.endsWith("/rematch")
              ? { youOffered: null, opponentOffer: null, opponentHere: true, matchId: null, mode: "random" }
              : { version: "v1", defs: {} };
        return Promise.resolve({ ok: true, status: 200, text: () => Promise.resolve(JSON.stringify(body)) } as unknown as Response);
      }),
    );
    return asked;
  }

  /** The finished match as the server sends it: the mark (or none) before the view. */
  function finishMarked(automated: { p1: boolean; p2: boolean } | null): void {
    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    act(() => {
      live().readyState = 1;
      live().onopen?.({});
      for (const frame of [
        { type: "portraits", p1: "gary", p2: "shredder", ...(automated === null ? {} : { automated }) },
        { type: "view", view: RESULT_VIEW },
      ]) {
        live().onmessage?.({ data: JSON.stringify(frame) });
      }
    });
  }

  async function pollPeriods(): Promise<void> {
    await act(async () => {
      await vi.advanceTimersByTimeAsync(3 * SERIES_POLL_SECONDS * 1000);
    });
  }

  function expectNoRematch(): void {
    for (const testid of Object.values(rematchTestid)) expect(screen.queryByTestId(testid)).toBeNull();
  }

  it("R8804000 a finished game against a player's bot shows no rematch, sends no rematch request and still offers Report bot", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    onTestFinished(() => {
      vi.useRealTimers();
    });
    const asked = stubFetch();
    finishMarked({ p1: false, p2: true });
    await pollPeriods();
    expectNoRematch();
    const report = screen.getByTestId(reportBotTestid.button);
    const replay = screen.getByTestId(matchTestid.watchReplay);
    expect(screen.getByTestId(matchTestid.shareLastTurn)).toBeInTheDocument();
    expect(screen.getByTestId("result-back")).toBeInTheDocument();
    // The panel's first action wears the primary: the replay, never the report.
    const primary = ".result-overlay__actions > :first-child";
    expect(replay.matches(primary)).toBe(true);
    expect(report.matches(primary)).toBe(false);

    fireEvent.click(screen.getByTestId("result-view-board"));
    await pollPeriods();
    fireEvent.click(screen.getByTestId("result-reopen"));

    fireEvent.click(screen.getByTestId(matchTestid.watchReplay));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    await pollPeriods();
    fireEvent.click(screen.getByTestId(replayTestid.back));
    await screen.findByTestId(matchTestid.watchReplay);

    act(() => {
      live().onclose?.({ code: 1006, reason: "", wasClean: false });
    });
    await pollPeriods();
    expectNoRematch();
    expect(asked).toEqual([]);
  });

  it("R8804000 the bot's own seat, watched by its owner, offers none either", async () => {
    const asked = stubFetch();
    finishMarked({ p1: true, p2: false });
    await settle();
    expectNoRematch();
    expect(asked).toEqual([]);
  });

  it.each([null, { p1: false, p2: false }])("R8804000 a game with no seat marked automated keeps its rematch (%o)", async (automated) => {
    const asked = stubFetch();
    finishMarked(automated);
    expect(await screen.findByTestId(rematchTestid.offer)).toBeInTheDocument();
    expect(screen.getByTestId(rematchTestid.double)).toBeInTheDocument();
    expect(asked).not.toEqual([]);
  });
});

describe("R2479000 Back in a live online match asks first, and names the disconnect grace", () => {
  const WORDS = `It goes on without you. Come back within ${String(DISCONNECT_GRACE_SECONDS)} seconds or it counts as a loss.`;
  const AT = paths.match("m-1");
  const over = baseView({ viewer: "p1", active: "p1", phase: "over", result: { winner: "p2", reason: "hero-death" } });

  /** The match, and what a move off it lands on: `usePathname`'s `popstate` listener needs a reader. */
  function Shell(): ReactElement {
    const path = usePathname();
    return path === AT ? (
      <MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />
    ) : (
      <p data-testid="elsewhere">{path}</p>
    );
  }

  /** The browser's Back, waited for until its `popstate` has fired. */
  async function browserBack(): Promise<void> {
    await act(async () => {
      const popped = new Promise((resolve) => {
        window.addEventListener("popstate", resolve, { once: true });
      });
      window.history.back();
      await popped;
    });
  }

  beforeEach(async () => {
    const actual = await vi.importActual<typeof import("../net/navigate.ts")>("../net/navigate.ts");
    vi.mocked(navigate).mockImplementation(actual.navigate);
    window.history.replaceState(null, "", paths.play);
    window.history.pushState(null, "", AT);
  });

  afterEach(() => {
    vi.mocked(navigate).mockReset();
  });

  it("R2479000 the board's Back on a live match asks first and stays; Stay sends nothing, Leave goes to the menu", () => {
    render(<Shell />);
    attach();
    const sent = live().sent.length;

    fireEvent.click(screen.getByTestId(navTestid.back));
    const dialog = screen.getByTestId(leaveMatchTestid.dialog);
    expect(window.location.pathname).toBe(AT);
    expect(dialog).toHaveTextContent("Leave the match?");
    expect(dialog).toHaveTextContent(WORDS);
    expect(document.activeElement).toBe(screen.getByTestId(leaveMatchTestid.stay));

    fireEvent.click(screen.getByTestId(leaveMatchTestid.stay));
    expect(screen.queryByTestId(leaveMatchTestid.dialog)).toBeNull();
    expect(window.location.pathname).toBe(AT);
    expect(live().sent).toHaveLength(sent);

    fireEvent.click(screen.getByTestId(navTestid.back));
    fireEvent.click(screen.getByTestId(leaveMatchTestid.leave));
    expect(window.location.pathname).toBe(paths.landing);
    expect(screen.getByTestId("elsewhere")).toHaveTextContent(paths.landing);
  });

  it("R2479000 Escape and the browser's Back on the question answer Stay", async () => {
    render(<Shell />);
    attach();

    fireEvent.click(screen.getByTestId(navTestid.back));
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByTestId(leaveMatchTestid.dialog)).toBeNull();
    expect(window.location.pathname).toBe(AT);

    fireEvent.click(screen.getByTestId(navTestid.back));
    await browserBack();
    expect(screen.queryByTestId(leaveMatchTestid.dialog)).toBeNull();
    expect(window.location.pathname).toBe(AT);
  });

  it("R2479000 the browser's Back off a live match is held the same way, and Leave goes back", async () => {
    render(<Shell />);
    attach();

    await browserBack();
    expect(window.location.pathname).toBe(AT);
    expect(screen.getByTestId(leaveMatchTestid.dialog)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(leaveMatchTestid.stay));
    // This Back takes two steps over the dialog's spent back-layer entry, so it waits for the question.
    await browserBack();
    await screen.findByTestId(leaveMatchTestid.dialog);
    expect(window.location.pathname).toBe(AT);

    fireEvent.click(screen.getByTestId(leaveMatchTestid.leave));
    await waitFor(() => {
      expect(window.location.pathname).toBe(paths.play);
    });
    expect(await screen.findByTestId("elsewhere")).toHaveTextContent(paths.play);
  });

  it("R2479000 once the view has a result the question closes and Back leaves at once", () => {
    render(<Shell />);
    attach();

    fireEvent.click(screen.getByTestId(navTestid.back));
    expect(screen.getByTestId(leaveMatchTestid.dialog)).toBeInTheDocument();

    pushView(over);
    expect(screen.queryByTestId(leaveMatchTestid.dialog)).toBeNull();

    fireEvent.click(screen.getByTestId(navTestid.back));
    expect(screen.queryByTestId(leaveMatchTestid.dialog)).toBeNull();
    expect(window.location.pathname).toBe(paths.landing);
  });

  it("R2479000 a match voided or refused mid-game is left at once", () => {
    render(<Shell />);
    attach();

    act(() => {
      live().onclose?.({ code: VOIDED_CLOSE_CODE, reason: "voided", wasClean: true });
    });
    fireEvent.click(screen.getByTestId(navTestid.back));
    expect(screen.queryByTestId(leaveMatchTestid.dialog)).toBeNull();
    expect(window.location.pathname).toBe(paths.landing);

    const logged = vi.spyOn(console, "error").mockImplementation(() => undefined);
    try {
      act(() => {
        navigate(AT);
      });
      attach();
      act(() => {
        live().onclose?.({ code: FORBIDDEN_CLOSE, reason: "", wasClean: true });
      });
      fireEvent.click(screen.getByTestId(navTestid.back));
      expect(screen.queryByTestId(leaveMatchTestid.dialog)).toBeNull();
      expect(window.location.pathname).toBe(paths.landing);
    } finally {
      logged.mockRestore();
    }
  });

  it("R2479000 a forced move goes at once, an unforced one is held, and the guard leaves with the route", () => {
    render(<Shell />);
    attach();

    act(() => {
      navigate(paths.together);
    });
    expect(screen.getByTestId(leaveMatchTestid.dialog)).toBeInTheDocument();
    expect(window.location.pathname).toBe(AT);
    fireEvent.click(screen.getByTestId(leaveMatchTestid.stay));

    act(() => {
      navigate(paths.play, { force: true });
    });
    expect(window.location.pathname).toBe(paths.play);
    expect(screen.queryByTestId(leaveMatchTestid.dialog)).toBeNull();
    expect(screen.getByTestId("elsewhere")).toBeInTheDocument();

    act(() => {
      navigate(paths.landing);
    });
    expect(window.location.pathname).toBe(paths.landing);
  });
});

describe("R8940000 an online match's record", () => {
  it("R8940000 an online match lost while disconnected counts when it is reopened on its result", () => {
    window.localStorage.clear();
    dropPlayerStatsCache();
    onTestFinished(() => {
      window.localStorage.clear();
      dropPlayerStatsCache();
    });
    const first = render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach();
    first.unmount();
    expect(readPlayerStats().games).toBe(0);

    render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />);
    attach({ view: baseView({ viewer: "p1", result: { winner: "p2", reason: "disconnect" } }) });
    expect(readPlayerStats()).toMatchObject({ games: 1, losses: 1 });
  });
});

describe("R9562000 a live match keeps the phone's screen on", () => {
  const OVER = baseView({ viewer: "p1", active: "p1", result: { winner: "p1", reason: "hero-death" } });
  let lock: WakeLockStub;

  beforeEach(() => {
    lock = stubWakeLock();
  });

  afterEach(() => {
    restoreWakeLock();
    resetVisibility();
  });

  function mount(): () => void {
    return render(<MatchRoute matchId="m-1" token="tok" socketFactory={socketFactory} />).unmount;
  }
  async function hideAndShow(): Promise<void> {
    act(() => {
      setVisibility("hidden");
    });
    act(() => {
      setVisibility("visible");
    });
    await settle();
  }
  async function closedBy(code: number): Promise<void> {
    act(() => {
      live().onclose?.({ code, reason: "", wasClean: true });
    });
    await settle();
  }

  it("R9562000 a live match holds one lock until its result, and showing the page after it asks nothing", async () => {
    mount();
    await settle();
    expect(lock.requests()).toBe(0);
    attach();
    pushView(baseView({ viewer: "p1", active: "p2" }));
    await settle();
    expect(lock.requests()).toBe(1);
    expect(lock.live()).toBe(1);

    await hideAndShow();
    expect(lock.requests()).toBe(2);
    expect(lock.live()).toBe(1);

    pushView(OVER);
    await settle();
    expect(lock.live()).toBe(0);
    await hideAndShow();
    expect(lock.requests()).toBe(2);
  });

  it("R9562000 a refused socket or leaving the match releases the lock", async () => {
    mount();
    attach();
    await settle();
    expect(lock.live()).toBe(1);
    await closedBy(FORBIDDEN_CLOSE);
    expect(lock.live()).toBe(0);
    cleanup();

    const leave = mount();
    attach();
    await settle();
    expect(lock.live()).toBe(1);
    leave();
    expect(lock.live()).toBe(0);
    expect(lock.requests()).toBe(2);
  });

  it("R9562000 a seat taken by another device releases the lock, and Play here takes it back", async () => {
    mount();
    attach();
    await settle();
    await closedBy(SEAT_TAKEN_CLOSE_CODE);
    expect(lock.live()).toBe(0);
    await hideAndShow();
    expect(lock.requests()).toBe(1);

    fireEvent.click(screen.getByTestId("match-play-here"));
    await settle();
    expect(lock.requests()).toBe(2);
    expect(lock.live()).toBe(1);
  });
});
