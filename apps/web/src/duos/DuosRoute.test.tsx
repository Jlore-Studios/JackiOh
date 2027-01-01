// `/duos/<matchId>`'s connection line, as `routes/match.test.tsx`'s, over a fake `WebSocket` and stubbed
// `fetch` (`test/stubServer.ts`), read on the holding panel before any view; the board's chrome draws the same.

import { Profiler } from "react";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import type { ReactElement } from "react";

import type { PlayerView } from "@jackioh/shared";
import { DEVICE_KEY_PREFIX, DISCONNECT_GRACE_SECONDS, SEAT_TAKEN_CLOSE_CODE, SERIES_POLL_SECONDS, WS_CLOSE_ADDRESS_FULL } from "@jackioh/server-config";

import { setAudioEngineForTests } from "../audio/engine.ts";
import { resetAudioSettingsForTests } from "../audio/settings.ts";
import { fakeAudioEngine, fakeScope, type FakeAudioEngine } from "../audio/test/fakeAudio.ts";
import { shellTestid } from "../auth/testids.ts";
import { COARSE_POINTER_QUERY } from "../breakpoints.ts";
import { MS_PER_SECOND, TURN_CLOCK_FINAL_MS, TURN_CLOCK_LAST_MS } from "../game/clockConstants.ts";
import { formatClock } from "../game/Clock.tsx";
import { leaveMatchTestid } from "../game/ConfirmLeaveMatch.tsx";
import { VOIDED_CLOSE_CODE, type SocketLike } from "../game/net.ts";
import { PLAY_LEAN_SET_KEY } from "../game/playLean.ts";
import { keepGuest } from "../net/guest.ts";
import { E2E_SESSION_STORAGE_KEY } from "../net/session.ts";
import { resetLocaleForTests, setLocale, t } from "../i18n/i18n.ts";
import { minuteSecondText } from "../game/countWords.ts";
import { currentTitleFor } from "../net/head.ts";
import { navigate, paths, usePathname } from "../net/navigate.ts";
import { navTestid } from "../routes/nav.tsx";
import { tokenFromProtocols } from "../net/socketProtocols.ts";
import { HAPTIC_PATTERNS, resetSharedHapticsForTests } from "../haptics/haptics.ts";
import { resetHapticsSettingsForTests } from "../haptics/settings.ts";
import { __resetSettingsForTests } from "../settings/store.ts";
import { writeSettings } from "../settings/index.ts";
import { sidelineTestid } from "../sideline/testids.ts";
import { SKELETON_DELAY_MS } from "../skeleton/Skeleton.tsx";
import { baseView, duosTeamView, duosView, pendingFor } from "../test/fixtures.ts";
import { pressBack } from "../test/history.ts";
import { settle } from "../test/settle.ts";
import { readSheet, resetVisibility, setVisibility } from "../test/setup.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { restoreWakeLock, stubWakeLock, type WakeLockStub } from "../test/wakeLock.ts";
import { at, must, refusal, stubServer, type Call, type Reply, type StubServer } from "../test/stubServer.ts";
import type { DuosView } from "../wire/generated/DuosView.ts";
import type { DuosAgainStatus } from "../net/duos.ts";
import { DUOS_CLOCK_TICK_MS } from "./config.ts";
import { DuosRoute } from "./DuosRoute.tsx";
import { duosTestid } from "./testids.ts";

let sockets: FakeDuosSocket[] = [];

class FakeDuosSocket implements SocketLike {
  readyState = 0;
  onopen: ((event: unknown) => void) | null = null;
  onmessage: ((event: { data: unknown }) => void) | null = null;
  onclose: ((event: { code: number; reason: string; wasClean: boolean }) => void) | null = null;
  onerror: ((event: unknown) => void) | null = null;

  constructor(
    readonly url: string,
    readonly protocols: readonly string[] = [],
  ) {
    sockets.push(this);
  }

  send(): void {}

  close(): void {
    this.readyState = 3;
  }
}

function latest(): FakeDuosSocket {
  return must(sockets.at(-1), "a socket");
}

beforeEach(() => {
  sockets = [];
  vi.stubGlobal("WebSocket", FakeDuosSocket);
  window.localStorage.clear();
  window.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify({ accessToken: "tok-duos" }));
  stubServer((call) =>
    call.method === "GET" && call.path === "/api/catalog" ? { status: 200, body: { version: "v1", defs: {} } } : undefined,
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  window.localStorage.clear();
});

describe("the co-op route's connection line", () => {
  it("offers Reconnect now only while reconnecting, and a click opens a socket at once", () => {
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    expect(sockets).toHaveLength(1);
    expect(screen.queryByTestId(duosTestid.reconnect)).toBeNull();

    // The way a dead network drops a socket: an unclean close that backs off.
    act(() => {
      latest().onclose?.({ code: 1006, reason: "", wasClean: false });
    });
    expect(screen.getByTestId(duosTestid.connection)).toHaveAttribute("data-connection", "reconnecting");
    const button = screen.getByTestId(duosTestid.reconnect);
    expect(screen.getByTestId(duosTestid.connecting)).toContainElement(button);
    expect(button).toHaveTextContent("Reconnect now");

    fireEvent.click(button);
    expect(sockets).toHaveLength(2);

    act(() => {
      latest().readyState = 1;
      latest().onopen?.({});
    });
    expect(screen.getByTestId(duosTestid.connection)).toHaveAttribute("data-connection", "open");
    expect(screen.queryByTestId(duosTestid.reconnect)).toBeNull();
  });
});

describe("the co-op route before its first view", () => {
  it("R9577001 a seat the server has no room for yet says why, instead of Reconnecting…", () => {
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    act(() => {
      latest().onclose?.({ code: WS_CLOSE_ADDRESS_FULL, reason: "too many", wasClean: true });
    });
    expect(screen.getByTestId(duosTestid.connection)).toHaveTextContent("Too many players are connected from your network");
    expect(screen.getByTestId(duosTestid.connecting)).not.toHaveTextContent("Reconnecting…");
  });

  it("#1599 a co-op match voided before the first view says it is gone and offers Play together, not Joining", () => {
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    expect(screen.getByTestId(duosTestid.connecting)).toHaveTextContent("Joining the co-op match…");

    act(() => {
      latest().onclose?.({ code: VOIDED_CLOSE_CODE, reason: "", wasClean: true });
    });
    expect(screen.getByTestId(duosTestid.gone)).toHaveTextContent("This co-op match is no longer available.");
    expect(screen.getByTestId(duosTestid.connecting)).not.toHaveTextContent("Joining the co-op match…");
    expect(screen.queryByTestId("gate-loading")).toBeNull();
    expect(screen.queryByTestId(duosTestid.refused)).toBeNull();
    expect(screen.queryByTestId(duosTestid.reconnect)).toBeNull();
    expect(screen.getByRole("link", { name: "Back to Friends" })).toHaveAttribute("href", "/together");
    expect(sockets).toHaveLength(1);
  });

  it("R2108000 the co-op joining wait draws a skeleton panel past the delay and keeps the reconnect row", async () => {
    vi.useFakeTimers();
    onTestFinished(() => {
      vi.useRealTimers();
    });
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    await settle({ advance: 0 });
    // Before the delay the panel reserves its shape, hidden, with the words already there.
    expect(screen.getByTestId(duosTestid.connecting)).toHaveAttribute("data-shown", "false");
    expect(screen.getByTestId(duosTestid.connecting)).toHaveTextContent("Joining the co-op match…");
    expect(screen.getByTestId(duosTestid.connection)).toBeInTheDocument();
    await settle({ advance: SKELETON_DELAY_MS });
    const status = screen.getByTestId(shellTestid.loading);
    expect(status).toHaveTextContent("Joining the co-op match…");
    expectSkeleton(status, "panel");
    expect(screen.getByTestId(duosTestid.connecting)).toHaveAttribute("data-shown", "true");
    expect(screen.getByTestId(duosTestid.connection)).toBeInTheDocument();
  });
});

describe("R3767000 a co-op game another tab or device took the seat of", () => {
  function open(): void {
    act(() => {
      latest().readyState = 1;
      latest().onopen?.({});
    });
  }
  function push(view: DuosView): void {
    act(() => {
      latest().onmessage?.({ data: JSON.stringify({ type: "view", view, legal: [] }) });
    });
  }
  function seatTaken(): void {
    act(() => {
      latest().onclose?.({ code: SEAT_TAKEN_CLOSE_CODE, reason: "", wasClean: true });
    });
  }

  it("R3767000 before the first view the replaced tab says the game is open elsewhere with Play here, not Joining; a press opens one socket", () => {
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    seatTaken();
    expect(screen.getByTestId(duosTestid.elsewhere)).toHaveTextContent(
      "This game is open in another tab or on another device.",
    );
    expect(screen.getByTestId(duosTestid.connecting)).not.toHaveTextContent("Joining the co-op match…");
    expect(screen.queryByTestId("gate-loading")).toBeNull();
    expect(screen.queryByTestId(duosTestid.reconnect)).toBeNull();
    expect(screen.queryByTestId(duosTestid.gone)).toBeNull();
    expect(sockets).toHaveLength(1);

    fireEvent.click(screen.getByTestId(duosTestid.playHere));
    expect(sockets).toHaveLength(2);
    expect(screen.getByTestId(duosTestid.connection)).toHaveAttribute("data-connection", "connecting");

    open();
    expect(screen.getByTestId(duosTestid.connection)).toHaveAttribute("data-connection", "open");
    expect(screen.queryByTestId(duosTestid.elsewhere)).toBeNull();
  });

  it("R3767000 on a live board the connection line says so and offers Play here, never Reconnect now", () => {
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    open();
    push(duosView(1));
    seatTaken();

    const line = screen.getByTestId(duosTestid.connection);
    expect(line).toHaveAttribute("data-connection", "elsewhere");
    expect(line).toHaveTextContent("This game is open in another tab or on another device");
    expect(screen.getByTestId(duosTestid.playHere)).toHaveTextContent("Play here");
    expect(screen.queryByTestId(duosTestid.reconnect)).toBeNull();
    expect(sockets).toHaveLength(1);

    fireEvent.click(screen.getByTestId(duosTestid.playHere));
    expect(sockets).toHaveLength(2);
  });
});

describe("the co-op route's token", () => {
  it("R1115000 the socket carries the gate's token, and a renewed one reopens a socket refused with 4401", () => {
    const { rerender } = render(<DuosRoute matchId="dm-1" token="tok-old" />);
    expect(sockets).toHaveLength(1);
    expect(tokenFromProtocols(latest().protocols)).toBe("tok-old");
    expect(latest().url).not.toContain("tok-");
    act(() => {
      latest().onclose?.({ code: 4401, reason: "sign in first", wasClean: false });
    });
    expect(screen.getByTestId(duosTestid.refused)).toBeInTheDocument();
    rerender(<DuosRoute matchId="dm-1" token="tok-new" />);
    expect(sockets).toHaveLength(2);
    expect(tokenFromProtocols(latest().protocols)).toBe("tok-new");
    expect(latest().url).not.toContain("tok-");
  });
});

describe("the co-op route's tab title (#1792)", () => {
  function open(): void {
    act(() => {
      latest().readyState = 1;
      latest().onopen?.({});
    });
  }
  /** The title reads the view alone, so nothing is legal. */
  function push(view: DuosView): void {
    act(() => {
      latest().onmessage?.({ data: JSON.stringify({ type: "view", view, legal: [] }) });
    });
  }
  function a1(round: number, own: Partial<PlayerView>, ended: boolean[] = [false, false]): DuosView {
    return { ...duosView(round), own: baseView(own), team: { ...duosTeamView("a"), ended } };
  }

  it("#1792 says Your turn while the seat owes its mulligan, not once it is ready, nor while round 0 waits on the other duel", () => {
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    open();
    push(
      a1(0, {
        turn: 0,
        phase: "mulligan",
        mulligan: { youReady: false, opponentReady: false },
        pending: pendingFor("mulligan", [], { min: 0, max: 0 }),
      }),
    );
    expect(document.title).toBe("Your turn · JackiOh");
    push(
      a1(0, {
        turn: 0,
        phase: "mulligan",
        mulligan: { youReady: true, opponentReady: false, kept: [] },
        pending: { forYou: false, pendingFor: "p2" },
      }),
    );
    expect(document.title).toBe("Duos · JackiOh");
    // Its duel's mulligans are in and it is that duel's active Player 1, but the round has not opened.
    push(a1(0, { turn: 0 }));
    expect(document.title).toBe("Duos · JackiOh");
  });

  it("#1792 says Your turn for a prompt the seat holds, even once it has ended its turn, and not for the enemy's on its own turn", () => {
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    open();
    const flood = pendingFor("discover", [{ key: "mode:core-043", label: "Flood", defId: "core-043" }]);
    push(a1(3, {}));
    expect(document.title).toBe("Your turn · JackiOh");
    push(a1(3, { pending: { forYou: false, pendingFor: "p2" } }));
    expect(document.title).toBe("Duos · JackiOh");
    push(a1(3, { active: "p2", pending: flood }));
    expect(document.title).toBe("Your turn · JackiOh");
    push(a1(3, {}, [true, false]));
    expect(document.title).toBe("Duos · JackiOh");
    push(a1(3, { pending: flood }, [true, false]));
    expect(document.title).toBe("Your turn · JackiOh");
  });

  it("#6765 keeps Your turn in the tab, in the new language, across a language switch the shell rewrites the title on", async () => {
    onTestFinished(() => {
      resetLocaleForTests();
    });
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    open();
    push(a1(3, {}));
    expect(document.title).toBe("Your turn · JackiOh");
    // The shell's `useDocumentHead` writes `currentTitleFor(path)` after the board's effects on a switch.
    await act(async () => {
      await setLocale("zh-CN");
    });
    act(() => {
      document.title = currentTitleFor(paths.duos("dm-1"));
    });
    expect(document.title).toBe("你的回合 · JackiOh");
    await act(async () => {
      await setLocale("en");
    });
    act(() => {
      document.title = currentTitleFor(paths.duos("dm-1"));
    });
    expect(document.title).toBe("Your turn · JackiOh");
  });

  it("#6765 shows the page's own title in the new language on a board not awaiting the seat, and drops the override when the move passes", async () => {
    onTestFinished(() => {
      resetLocaleForTests();
    });
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    open();
    push(a1(3, {}));
    push(a1(3, {}, [true, false]));
    await act(async () => {
      await setLocale("zh-CN");
    });
    act(() => {
      document.title = currentTitleFor(paths.duos("dm-1"));
    });
    expect(document.title).toBe(`${t("Duos")} · JackiOh`);
    expect(document.title).not.toContain("你的回合");
    expect(currentTitleFor(paths.duos("dm-1"))).toBe(document.title);
  });
});

describe("R2092000 Play again on the co-op result", () => {
  const AGAIN = "/api/duos/matches/dm-1/again";
  const FINISHED = duosView(3, { outcome: "win", winner: "b", reason: "concede" });
  const HERE: DuosAgainStatus = { youOffered: false, teammateOffered: false, teammateHere: true, matchId: null };

  function serve(
    status: () => DuosAgainStatus,
    offer: (call: Call) => Reply = () => ({ status: 200, body: { matchId: null } }),
  ): StubServer {
    return stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/catalog") return { status: 200, body: { version: "v1", defs: {} } };
      if (call.method === "GET" && call.path === AGAIN) return { status: 200, body: status() };
      if (call.method === "POST" && call.path === AGAIN) return offer(call);
      if (call.method === "GET" && call.path === "/api/duos/matches/dm-1/replay")
        return { status: 200, body: { seat: "a1", steps: [duosView(0), FINISHED] } };
      return undefined;
    });
  }

  function finished(token = "tok-duos") {
    const route = render(<DuosRoute matchId="dm-1" token={token} />);
    act(() => {
      latest().readyState = 1;
      latest().onopen?.({});
    });
    act(() => {
      latest().onmessage?.({ data: JSON.stringify({ type: "view", view: FINISHED, legal: [] }) });
    });
    return route;
  }

  async function flush(): Promise<void> {
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
  }

  beforeEach(() => {
    at("/duos/dm-1");
  });

  afterEach(() => {
    vi.useRealTimers();
    at("/");
  });

  it("R2092000 a live game's result offers Play again, a press sends one offer with the device's lean pick, and the status waits for the teammate", async () => {
    window.localStorage.setItem(PLAY_LEAN_SET_KEY, "Classic");
    let offered = false;
    const server = serve(
      () => ({ ...HERE, youOffered: offered }),
      () => {
        offered = true;
        return { status: 200, body: { matchId: null } };
      },
    );
    finished();
    await flush();

    const play = screen.getByTestId(duosTestid.resultAgain);
    expect(play).toHaveTextContent("Play again");
    fireEvent.click(play);
    expect(play).toBeDisabled();
    expect(play).toHaveAttribute("aria-busy", "true");
    await flush();

    const posts = server.to("POST", AGAIN);
    expect(posts).toHaveLength(1);
    expect(posts[0]?.body).toEqual({ leanSet: "Classic" });
    const line = screen.getByTestId(duosTestid.resultAgainStatus);
    expect(line).toHaveAttribute("role", "status");
    expect(line).toHaveTextContent("Waiting for your teammate…");
    expect(screen.getByTestId(duosTestid.resultAgain)).not.toBeDisabled();
  });

  it("R10637002 a guest's result offers Play again with their key, and no replay and no way to Friends", async () => {
    const key = `${DEVICE_KEY_PREFIX}guest`;
    window.localStorage.clear();
    keepGuest(key);
    const server = serve(() => HERE);
    finished(key);
    await flush();
    expect(tokenFromProtocols(latest().protocols)).toBeNull();
    fireEvent.click(screen.getByTestId(duosTestid.resultAgain));
    await flush();
    expect(server.to("POST", AGAIN).map((call) => call.headers.authorization)).toEqual([`Device ${key}`]);
    expect(screen.queryByTestId(duosTestid.resultReplay)).toBeNull();
    expect(screen.queryByTestId(duosTestid.resultBack)).toBeNull();
    expect(screen.queryByText("Back to Friends")).toBeNull();
    fireEvent.click(screen.getByTestId(duosTestid.resultMenu));
    expect(window.location.pathname).toBe(paths.play);
  });

  it("R10637002 a guest refused a game goes back to Play", () => {
    render(<DuosRoute matchId="dm-1" token={`${DEVICE_KEY_PREFIX}guest`} />);
    act(() => {
      latest().onclose?.({ code: VOIDED_CLOSE_CODE, reason: "", wasClean: true });
    });
    expect(screen.getByRole("link", { name: "Back to Play" })).toHaveAttribute("href", paths.play);
  });

  it("R4742000 a live game's result offers Main menu after Back to Play together, which leaves for the Play menu", async () => {
    serve(() => HERE);
    finished();
    await flush();

    const back = screen.getByTestId(duosTestid.resultBack);
    const menu = screen.getByTestId(duosTestid.resultMenu);
    expect(menu).toHaveTextContent("Main menu");
    expect(back.compareDocumentPosition(menu) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(menu.parentElement).toBe(back.parentElement);

    fireEvent.click(menu);
    expect(window.location.pathname).toBe(paths.play);
  });

  it("R2092000 with the teammate's offer read, the panel says the teammate wants to play again, and a press makes the offer", async () => {
    const server = serve(() => ({ ...HERE, teammateOffered: true }));
    finished();
    await flush();

    const line = screen.getByTestId(duosTestid.resultAgainStatus);
    expect(line).toHaveTextContent("Your teammate wants to play again");
    expect(screen.getByTestId(duosTestid.resultAgain)).toHaveTextContent("Play again");
    fireEvent.click(screen.getByTestId(duosTestid.resultAgain));
    await flush();
    const posts = server.to("POST", AGAIN);
    expect(posts).toHaveLength(1);
    expect(posts[0]?.body).toEqual({});
  });

  it("R2092000 an offer answered with the new match takes the board to /duos/<id>, whose socket is the new match's, not the old one's", async () => {
    serve(
      () => ({ ...HERE, teammateOffered: true }),
      () => ({ status: 200, body: { matchId: "dm-2" } }),
    );
    const route = finished();
    await flush();

    fireEvent.click(screen.getByTestId(duosTestid.resultAgain));
    await flush();
    expect(window.location.pathname).toBe("/duos/dm-2");

    const old = latest();
    route.rerender(<DuosRoute matchId="dm-2" token="tok-duos" />);
    expect(latest()).not.toBe(old);
    expect(latest().url).toContain("matchId=dm-2");
    expect(old.readyState).toBe(3);
    expect(screen.queryByTestId(duosTestid.result)).toBeNull();
    expect(screen.getByTestId(duosTestid.connecting)).toBeInTheDocument();
  });

  it("R2092000 a status read naming the new match takes the board there too", async () => {
    const server = serve(() => ({ ...HERE, youOffered: true, teammateOffered: true, matchId: "dm-3" }));
    finished();
    await flush();
    expect(window.location.pathname).toBe("/duos/dm-3");
    expect(server.to("POST", AGAIN)).toHaveLength(0);
  });

  it("R2092000 a teammate who has left hides Play again and is named in the status", async () => {
    serve(() => ({ ...HERE, teammateHere: false }));
    finished();
    await flush();
    expect(screen.queryByTestId(duosTestid.resultAgain)).toBeNull();
    expect(screen.getByTestId(duosTestid.resultAgainStatus)).toHaveTextContent("Your teammate has left");
  });

  it("R2092000 a refused offer shows the server's words", async () => {
    const words = "The cards changed since this game. Start a new one.";
    const server = serve(() => ({ ...HERE }), () => refusal(409, "update_required", words));
    finished();
    await flush();

    fireEvent.click(screen.getByTestId(duosTestid.resultAgain));
    await flush();
    const line = screen.getByTestId(duosTestid.resultAgainStatus);
    expect(line).toHaveAttribute("role", "alert");
    expect(line).toHaveTextContent(words);
    expect(screen.getByTestId(duosTestid.resultAgain)).not.toBeDisabled();
    expect(window.location.pathname).toBe("/duos/dm-1");
    expect(server.to("POST", AGAIN)).toHaveLength(1);
  });

  it("R2092000 folding the result to Result and opening it again keeps the waiting status", async () => {
    let offered = false;
    const server = serve(
      () => ({ ...HERE, youOffered: offered }),
      () => {
        offered = true;
        return { status: 200, body: { matchId: null } };
      },
    );
    finished();
    await flush();

    fireEvent.click(screen.getByTestId(duosTestid.resultAgain));
    await flush();
    expect(screen.getByTestId(duosTestid.resultAgainStatus)).toHaveTextContent("Waiting for your teammate…");

    fireEvent.click(screen.getByTestId(duosTestid.resultBoard));
    expect(screen.queryByTestId(duosTestid.result)).toBeNull();

    fireEvent.click(screen.getByTestId(duosTestid.resultReopen));
    expect(screen.getByTestId(duosTestid.resultAgainStatus)).toHaveTextContent("Waiting for your teammate…");
    expect(server.to("POST", AGAIN)).toHaveLength(1);
  });

  it("R2092000 the status is read again every SERIES_POLL_SECONDS while the result is up", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    let wants = false;
    const server = serve(() => ({ ...HERE, teammateOffered: wants }));
    finished();
    await flush();
    expect(server.to("GET", AGAIN)).toHaveLength(1);
    expect(screen.queryByTestId(duosTestid.resultAgainStatus)).toBeNull();

    wants = true;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(SERIES_POLL_SECONDS * MS_PER_SECOND + 1);
    });
    await flush();
    expect(server.to("GET", AGAIN)).toHaveLength(2);
    expect(screen.getByTestId(duosTestid.resultAgainStatus)).toHaveTextContent("Your teammate wants to play again");
  });

  it("R7243000 a finished co-op board in elsewhere reads no Play again status and does not navigate; after Play here it reads it and navigates", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    let status: DuosAgainStatus = { ...HERE, youOffered: true };
    const server = serve(() => status);
    finished();
    await flush();
    expect(server.to("GET", AGAIN)).toHaveLength(1);

    // Another device takes the seat; the teammate and this player's offer make the new match meanwhile.
    act(() => {
      latest().onclose?.({ code: SEAT_TAKEN_CLOSE_CODE, reason: "", wasClean: true });
    });
    expect(screen.getByTestId(duosTestid.connection)).toHaveAttribute("data-connection", "elsewhere");
    status = { ...HERE, youOffered: true, teammateOffered: true, matchId: "dm-9" };
    await act(async () => {
      await vi.advanceTimersByTimeAsync(3 * SERIES_POLL_SECONDS * MS_PER_SECOND);
    });
    await flush();
    expect(server.to("GET", AGAIN)).toHaveLength(1);
    expect(window.location.pathname).toBe(paths.duos("dm-1"));
    expect(screen.getByTestId(duosTestid.playHere)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(duosTestid.playHere));
    expect(sockets).toHaveLength(2);
    act(() => {
      latest().readyState = 1;
      latest().onopen?.({});
    });
    act(() => {
      latest().onmessage?.({ data: JSON.stringify({ type: "view", view: FINISHED, legal: [] }) });
    });
    await flush();
    expect(server.to("GET", AGAIN).length).toBeGreaterThan(1);
    expect(window.location.pathname).toBe(paths.duos("dm-9"));
  });

  it("R2092000 an offer made before opening the replay still takes the seat to the named new match", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    let status: DuosAgainStatus = { ...HERE, youOffered: true };
    const server = serve(() => status);
    finished();
    await flush();
    expect(server.to("GET", AGAIN)).toHaveLength(1);

    fireEvent.click(screen.getByTestId(duosTestid.resultReplay));
    await screen.findByTestId(duosTestid.replay);

    status = { ...HERE, youOffered: true, teammateOffered: true, matchId: "dm-9" };
    await act(async () => {
      await vi.advanceTimersByTimeAsync(SERIES_POLL_SECONDS * MS_PER_SECOND + 1);
    });
    await flush();
    expect(server.to("GET", AGAIN).length).toBeGreaterThan(1);
    expect(window.location.pathname).toBe(paths.duos("dm-9"));
  });

  it("R3205000 a hidden tab's Play again status reads nothing, reads once when the tab shows, and goes on at its pace", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const period = SERIES_POLL_SECONDS * MS_PER_SECOND;
    const server = serve(() => HERE);
    try {
      finished();
      await flush();
      expect(server.to("GET", AGAIN)).toHaveLength(1);

      setVisibility("hidden");
      await act(async () => {
        await vi.advanceTimersByTimeAsync(3 * period + 1);
      });
      await flush();
      expect(server.to("GET", AGAIN)).toHaveLength(1);

      setVisibility("visible");
      await flush();
      expect(server.to("GET", AGAIN)).toHaveLength(2);

      await act(async () => {
        await vi.advanceTimersByTimeAsync(period);
      });
      await flush();
      expect(server.to("GET", AGAIN)).toHaveLength(3);
    } finally {
      resetVisibility();
    }
  });
});

describe("R4619000 Back closes the co-op result's replay", () => {
  const FINISHED = duosView(3, { outcome: "win", winner: "b", reason: "concede" });

  beforeEach(() => {
    at(paths.play);
    window.history.pushState(null, "", paths.duos("dm-1"));
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/catalog") return { status: 200, body: { version: "v1", defs: {} } };
      if (call.method === "GET" && call.path === "/api/duos/matches/dm-1/replay") return { status: 200, body: { seat: "a1", steps: [duosView(0), FINISHED] } };
      return undefined;
    });
  });

  afterEach(() => {
    at("/");
  });

  it("R4619000 one Back on a finished co-op match's replay returns to its result on /duos/:id", async () => {
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    act(() => {
      latest().readyState = 1;
      latest().onopen?.({});
    });
    act(() => {
      latest().onmessage?.({ data: JSON.stringify({ type: "view", view: FINISHED, legal: [] }) });
    });
    fireEvent.click(await screen.findByTestId(duosTestid.resultReplay));
    await screen.findByTestId(duosTestid.replay);

    await pressBack();
    expect(await screen.findByTestId(duosTestid.resultReplay)).toBeInTheDocument();
    expect(screen.queryByTestId(duosTestid.replay)).toBeNull();
    expect(window.location.pathname).toBe(paths.duos("dm-1"));
  });
});

describe("R6234000 the co-op result sting on the route", () => {
  const LOST = duosView(3, { outcome: "win", winner: "b", reason: "concede" });
  let engine: FakeAudioEngine;

  beforeEach(() => {
    at(paths.play);
    window.history.pushState(null, "", paths.duos("dm-1"));
    engine = fakeAudioEngine();
    setAudioEngineForTests(engine);
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/catalog") return { status: 200, body: { version: "v1", defs: {} } };
      if (call.method === "GET" && call.path === "/api/duos/matches/dm-1/replay") return { status: 200, body: { seat: "a1", steps: [duosView(0), LOST] } };
      return undefined;
    });
  });

  afterEach(() => {
    setAudioEngineForTests(null);
    at("/");
  });

  const defeats = (): number => engine.playSfx.mock.calls.filter(([id]) => id === "defeat").length;
  function open(): void {
    act(() => {
      latest().readyState = 1;
      latest().onopen?.({});
    });
  }
  function push(view: DuosView): void {
    act(() => {
      latest().onmessage?.({ data: JSON.stringify({ type: "view", view, legal: [] }) });
    });
  }

  it("R6234000 a concede's sting plays once across Watch the replay and Back", async () => {
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    open();
    push(duosView(2));
    expect(defeats(), "no sting while the game is live").toBe(0);
    push(LOST);
    await screen.findByTestId(duosTestid.resultReplay);
    expect(defeats(), "the concede loss stings once").toBe(1);

    fireEvent.click(screen.getByTestId(duosTestid.resultReplay));
    await screen.findByTestId(duosTestid.replay);
    await pressBack();
    expect(await screen.findByTestId(duosTestid.resultReplay)).toBeInTheDocument();
    expect(defeats(), "Back from the replay stings nothing more").toBe(1);
  });

  it("R6234000 a new match id stings again", async () => {
    const view = render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    open();
    push(LOST);
    await screen.findByTestId(duosTestid.resultReplay);
    expect(defeats()).toBe(1);

    view.rerender(<DuosRoute matchId="dm-2" token="tok-duos" />);
    open();
    push(duosView(1));
    push(LOST);
    await screen.findByTestId(duosTestid.resultReplay);
    expect(defeats(), "Play again's match stings its own ending").toBe(2);
  });
});

describe("R2881000 the co-op seat's watcher count", () => {
  function deliver(frame: Record<string, unknown>): void {
    act(() => {
      latest().onmessage?.({ data: JSON.stringify(frame) });
    });
  }

  it("R2881000 a co-op seat is told how many friends watch", () => {
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    act(() => {
      latest().readyState = 1;
      latest().onopen?.({});
    });
    deliver({ type: "view", view: duosView(1), legal: [] });
    expect(screen.queryByTestId(duosTestid.watchers)).toBeNull();

    deliver({ type: "watchers", count: 1 });
    expect(screen.getByTestId(duosTestid.watchers)).toHaveTextContent("A friend is watching");
    deliver({ type: "watchers", count: 3 });
    expect(screen.getByTestId(duosTestid.watchers)).toHaveTextContent("3 friends are watching");
    expect(screen.getByTestId(duosTestid.watchers)).toHaveAttribute("data-count", "3");
    deliver({ type: "watchers", count: 0 });
    expect(screen.queryByTestId(duosTestid.watchers)).toBeNull();
  });
});

describe("R2990004 the watchers' emotes on the co-op board", () => {
  function deliver(frame: Record<string, unknown>): void {
    act(() => {
      latest().onmessage?.({ data: JSON.stringify(frame) });
    });
  }

  function joined(): void {
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    act(() => {
      latest().readyState = 1;
      latest().onopen?.({});
    });
    deliver({ type: "view", view: duosView(1), legal: [] });
  }

  function watchers(): (string | null)[] {
    return screen.queryAllByTestId(sidelineTestid.emote).map((show) => show.getAttribute("data-watcher"));
  }

  afterEach(() => {
    writeSettings({ muteSpectatorEmotes: false });
  });

  it("R2990000 a relayed spectatorEmote shows in the sideline strip by name, on whichever board the portal shows", () => {
    joined();
    expect(screen.queryByTestId(sidelineTestid.strip)).toBeNull();

    deliver({ type: "spectatorEmote", watcher: "Wes#13", emote: "salute" });

    expect(screen.getAllByTestId(sidelineTestid.strip)).toHaveLength(1);
    expect(screen.getByTestId(sidelineTestid.emote)).toHaveAttribute("data-emote", "salute");
    expect(screen.getByTestId(sidelineTestid.strip)).toHaveTextContent("Wes#13");
    expect(screen.queryByTestId(sidelineTestid.menu)).toBeNull();

    fireEvent.click(screen.getByTestId(duosTestid.portal));
    expect(screen.getAllByTestId(sidelineTestid.strip)).toHaveLength(1);
    expect(watchers()).toEqual(["Wes#13"]);
  });

  it("R2990004 Mute hides the watchers' emotes for the rest of the game", () => {
    joined();
    deliver({ type: "spectatorEmote", watcher: "Wes#13", emote: "salute" });
    fireEvent.click(screen.getByTestId(sidelineTestid.mute));

    expect(watchers()).toEqual([]);
    deliver({ type: "spectatorEmote", watcher: "Ann#2", emote: "gasp" });
    expect(watchers()).toEqual([]);
    expect(screen.getByTestId(sidelineTestid.mute)).toBeDisabled();
  });

  it("R2990004 with muteSpectatorEmotes on, a watcher's emote never shows on the co-op board", () => {
    writeSettings({ muteSpectatorEmotes: true });
    joined();
    deliver({ type: "spectatorEmote", watcher: "Wes#13", emote: "salute" });
    expect(screen.queryByTestId(sidelineTestid.strip)).toBeNull();
  });
});

// R2973000: the leave guard (R1754000) holds every way off a live co-op board, naming the teammate and the
// AI taking the seat. The real `navigate` goes back in so the board's Back meets the guard.
describe("R2973000 leaving a live co-op game asks first, and names the teammate and the AI", () => {
  const AT = paths.duos("dm-1");
  const WORDS = `Your teammate plays on without you. After ${String(DISCONNECT_GRACE_SECONDS)} seconds the AI plays your seat until you come back.`;
  const FINISHED = duosView(3, { outcome: "win", winner: "b", reason: "concede" });

  /** The board and where a move off it lands: `usePathname`'s listener needs a reader. */
  function Shell(): ReactElement {
    const path = usePathname();
    return path === AT ? <DuosRoute matchId="dm-1" token="tok-duos" /> : <p data-testid="elsewhere">{path}</p>;
  }

  function open(): void {
    act(() => {
      latest().readyState = 1;
      latest().onopen?.({});
    });
  }

  /** The title reads the view alone, so nothing is legal. */
  function push(view: DuosView): void {
    act(() => {
      latest().onmessage?.({ data: JSON.stringify({ type: "view", view, legal: [] }) });
    });
  }

  beforeEach(() => {
    at(AT);
  });

  afterEach(() => {
    at("/");
  });

  it("R2973000 the co-op Back on a live game asks first and stays; Stay keeps the board, Leave goes to Play together", () => {
    render(<Shell />);
    open();
    push(duosView(1));

    fireEvent.click(screen.getByTestId(navTestid.back));
    const dialog = screen.getByTestId(leaveMatchTestid.dialog);
    expect(window.location.pathname).toBe(AT);
    expect(dialog).toHaveTextContent("Leave the match?");
    expect(dialog).toHaveTextContent(WORDS);
    expect(document.activeElement).toBe(screen.getByTestId(leaveMatchTestid.stay));

    fireEvent.click(screen.getByTestId(leaveMatchTestid.stay));
    expect(screen.queryByTestId(leaveMatchTestid.dialog)).toBeNull();
    expect(window.location.pathname).toBe(AT);

    fireEvent.click(screen.getByTestId(navTestid.back));
    fireEvent.click(screen.getByTestId(leaveMatchTestid.leave));
    expect(window.location.pathname).toBe(paths.together);
    expect(screen.getByTestId("elsewhere")).toHaveTextContent(paths.together);
  });

  it("R2973000 a finished co-op game asks nothing", () => {
    render(<Shell />);
    open();
    push(FINISHED);

    fireEvent.click(screen.getByTestId(navTestid.back));
    expect(screen.queryByTestId(leaveMatchTestid.dialog)).toBeNull();
    expect(window.location.pathname).toBe(paths.together);
  });

  it("R2973000 a closed co-op socket asks nothing", () => {
    render(<Shell />);
    open();
    push(duosView(1));

    act(() => {
      latest().onclose?.({ code: VOIDED_CLOSE_CODE, reason: "", wasClean: true });
    });
    fireEvent.click(screen.getByTestId(navTestid.back));
    expect(screen.queryByTestId(leaveMatchTestid.dialog)).toBeNull();
    expect(window.location.pathname).toBe(paths.together);
  });

  it("R2973000 Play again's forced move is not held", () => {
    render(<Shell />);
    open();
    push(duosView(1));

    fireEvent.click(screen.getByTestId(navTestid.back));
    expect(screen.getByTestId(leaveMatchTestid.dialog)).toBeInTheDocument();

    act(() => {
      navigate(paths.duos("dm-2"), { force: true });
    });
    expect(window.location.pathname).toBe(paths.duos("dm-2"));
    expect(screen.queryByTestId(leaveMatchTestid.dialog)).toBeNull();
    expect(screen.getByTestId("elsewhere")).toHaveTextContent(paths.duos("dm-2"));
  });
});

describe("R6224000 the co-op round clock's last 30 seconds", () => {
  const NOW = 5_000_000;
  const OWED = {
    turn: 0,
    phase: "mulligan" as const,
    mulligan: { youReady: false, opponentReady: false },
    pending: pendingFor("mulligan", [], { min: 0, max: 0 }),
  };
  const ANSWERED = {
    turn: 0,
    phase: "mulligan" as const,
    mulligan: { youReady: true, opponentReady: false, kept: [] },
    pending: { forYou: false as const, pendingFor: "p2" as const },
  };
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
    __resetSettingsForTests();
  });

  function open(): void {
    act(() => {
      latest().readyState = 1;
      latest().onopen?.({});
    });
  }
  function push(view: DuosView): void {
    act(() => {
      latest().onmessage?.({ data: JSON.stringify({ type: "view", view, legal: [] }) });
    });
  }
  function a1(round: number, own: Partial<PlayerView>, ended: boolean[] = [false, false]): DuosView {
    return { ...duosView(round), own: baseView(own), team: { ...duosTeamView("a"), ended } };
  }
  /** A `clock` frame whose round deadline is `ms` from now, with the teammate's grace `graceMs` from now. */
  function clockFrame(ms: number, graceMs: number | null = null): void {
    act(() => {
      latest().onmessage?.({
        data: JSON.stringify({
          type: "clock",
          now: NOW,
          roundDeadline: NOW + ms,
          graceDeadlines: { a1: null, a2: graceMs === null ? null : NOW + graceMs, b1: null, b2: null },
        }),
      });
    });
  }
  /** The teammate's socket as down with no AI yet, so its grace countdown reads. */
  function teammateDown(): void {
    act(() => {
      latest().onmessage?.({ data: JSON.stringify({ type: "teammate", connected: false, aiPlaying: false }) });
    });
  }
  /** One render per tick, so the alarm reads each reading as a player's page would. */
  function run(ms: number): void {
    for (let elapsed = 0; elapsed < ms; elapsed += DUOS_CLOCK_TICK_MS) {
      act(() => {
        vi.advanceTimersByTime(DUOS_CLOCK_TICK_MS);
      });
    }
  }
  function scopes(): ReturnType<typeof fakeScope>[] {
    return engine.scope.mock.results.map((result) => result.value as ReturnType<typeof fakeScope>);
  }
  /** The clock alarm's beats: a scope's `playSfx` calls marked `alarm: true`. */
  function alarmBeats(): { scope: ReturnType<typeof fakeScope>; id: string }[] {
    return scopes().flatMap((scope) =>
      scope.playSfx.mock.calls
        .filter((call) => call[3]?.alarm === true)
        .map((call) => ({ scope, id: String(call[0]) })),
    );
  }
  function start(view: DuosView, ms: number): void {
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    open();
    push(view);
    clockFrame(ms);
  }
  const urgency = (): string | null => screen.getByTestId(duosTestid.clock).getAttribute("data-urgency");

  it.each([false, true])(
    "R6224000 reads none at 31 s, final at 30 s and last10 at 10 s, for a seat that has ended its turn: %s",
    (ended) => {
      start(a1(3, {}, [ended, false]), TURN_CLOCK_FINAL_MS + MS_PER_SECOND);
      const clock = screen.getByTestId(duosTestid.clock);
      expect(clock).toHaveAttribute("data-urgency", "none");
      expect(clock).toHaveAttribute("data-motion", "full");
      run(MS_PER_SECOND);
      expect(urgency()).toBe("final");
      run(TURN_CLOCK_FINAL_MS - TURN_CLOCK_LAST_MS);
      expect(urgency()).toBe("last10");
    },
  );

  it("R6224000 reads data-motion reduced under Reduce motion", () => {
    writeSettings({ reduceMotion: true });
    start(a1(3, {}), 20 * MS_PER_SECOND);
    expect(screen.getByTestId(duosTestid.clock)).toHaveAttribute("data-motion", "reduced");
    expect(urgency()).toBe("final");
  });

  it("the duos clocks repaint once a second", () => {
    let commits = 0;
    render(
      <Profiler id="duos-clocks" onRender={() => (commits += 1)}>
        <DuosRoute matchId="dm-1" token="tok-duos" />
      </Profiler>,
    );
    open();
    push(a1(3, {}));
    teammateDown();
    clockFrame(60 * MS_PER_SECOND, 60 * MS_PER_SECOND);
    const settled = commits;
    // Finer than the pace, so no two ticks share a step.
    for (let spent = 0; spent < 10 * MS_PER_SECOND; spent += 250) {
      act(() => {
        vi.advanceTimersByTime(250);
      });
    }
    expect(commits - settled).toBe((10 * MS_PER_SECOND) / DUOS_CLOCK_TICK_MS);
    expect(commits - settled).toBeLessThanOrEqual(10);
  });

  it("the duos clocks stop repainting once their deadlines reach zero", () => {
    let commits = 0;
    render(
      <Profiler id="duos-clocks" onRender={() => (commits += 1)}>
        <DuosRoute matchId="dm-1" token="tok-duos" />
      </Profiler>,
    );
    open();
    push(a1(3, {}));
    teammateDown();
    clockFrame(3 * MS_PER_SECOND, 3 * MS_PER_SECOND);
    run(5 * MS_PER_SECOND);
    expect(screen.getByTestId(duosTestid.clock)).toHaveAttribute("data-ms", "0");
    expect(screen.queryByTestId(duosTestid.teammateGrace)).toBeNull();
    const stopped = commits;
    run(5 * MS_PER_SECOND);
    expect(commits).toBe(stopped);
  });

  it("each repaint shows the whole seconds left at that moment", () => {
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    open();
    push(a1(3, {}));
    teammateDown();
    clockFrame(14_300, 14_300);
    const clock = (): HTMLElement => screen.getByTestId(duosTestid.clock);
    const grace = (): HTMLElement => screen.getByTestId("duos-teammate-grace");
    expect(clock()).toHaveTextContent(minuteSecondText(15));
    expect(grace()).toHaveTextContent(formatClock(14_300));
    for (let step = 0; step < 5; step += 1) {
      run(MS_PER_SECOND);
      expect(clock()).toHaveTextContent(minuteSecondText(14 - step));
      expect(grace()).toHaveTextContent(formatClock(14_300 - (step + 1) * MS_PER_SECOND));
    }
  });

  it("urgency flips within a second of its threshold", () => {
    // 30.3 s left: past the 30 s line, and off the whole second so the lag is exercised.
    start(a1(3, {}), TURN_CLOCK_FINAL_MS + 300);
    expect(urgency()).toBe("none");
    run(MS_PER_SECOND);
    expect(urgency()).toBe("final");
    // 10.3 s left after the long stretch: still final, then last10 within a second.
    run(TURN_CLOCK_FINAL_MS - TURN_CLOCK_LAST_MS - MS_PER_SECOND);
    expect(urgency()).toBe("final");
    run(MS_PER_SECOND);
    expect(urgency()).toBe("last10");
  });

  it("R6224000 beats once for each second of the last 30 on the seat's running turn", () => {
    start(a1(3, {}), TURN_CLOCK_FINAL_MS + MS_PER_SECOND);
    run(TURN_CLOCK_FINAL_MS + MS_PER_SECOND);
    const ids = alarmBeats().map((beat) => beat.id);
    expect(ids).toHaveLength(30);
    expect(ids.slice(0, 20).every((id) => id === "heartbeat")).toBe(true);
    expect(ids.slice(20).every((id) => id === "clockTick")).toBe(true);
    expect(engine.playSfx.mock.calls.filter((call) => call[3]?.alarm === true)).toHaveLength(0);
  });

  it("R6224000 beats every second on an off-second deadline, as a mid-round join reads", () => {
    start(a1(3, {}), TURN_CLOCK_FINAL_MS + 500);
    // A tick a step, as the page reads them: one `act` per step, so no two ticks batch into one read.
    for (let spent = 0; spent < TURN_CLOCK_FINAL_MS + MS_PER_SECOND; spent += 250) {
      act(() => {
        vi.advanceTimersByTime(250);
      });
    }
    const ids = alarmBeats().map((beat) => beat.id);
    expect(ids).toHaveLength(30);
    expect(ids.slice(0, 20).every((id) => id === "heartbeat")).toBe(true);
    expect(ids.slice(20).every((id) => id === "clockTick")).toBe(true);
  });

  it("R6224000 plans no beat once the seat ends its turn, nor for a seat that had ended", () => {
    start(a1(3, {}), TURN_CLOCK_FINAL_MS + MS_PER_SECOND);
    run(11 * MS_PER_SECOND);
    const before = alarmBeats().length;
    expect(before).toBeGreaterThan(0);
    push(a1(3, {}, [true, false]));
    run(20 * MS_PER_SECOND);
    expect(alarmBeats()).toHaveLength(before);
    cleanup();
    engine.scope.mockClear();
    sockets = [];
    start(a1(3, {}, [true, false]), TURN_CLOCK_FINAL_MS + MS_PER_SECOND);
    run(TURN_CLOCK_FINAL_MS + MS_PER_SECOND);
    expect(alarmBeats()).toHaveLength(0);
    expect(urgency()).toBe("last10");
  });

  it("R6224000 round 0 beats while the mulligan is owed and stops once it is answered; waiting on the other duel is silent", () => {
    start(a1(0, OWED), 12 * MS_PER_SECOND);
    run(2 * MS_PER_SECOND);
    const before = alarmBeats().length;
    expect(before).toBeGreaterThan(0);
    push(a1(0, ANSWERED));
    run(10 * MS_PER_SECOND);
    expect(alarmBeats()).toHaveLength(before);
    cleanup();
    engine.scope.mockClear();
    sockets = [];
    start(a1(0, { turn: 0 }), 12 * MS_PER_SECOND);
    run(12 * MS_PER_SECOND);
    expect(alarmBeats()).toHaveLength(0);
  });

  it("R6224000 beats for a prompt the seat holds but does not buzz for it", () => {
    start(
      a1(3, { active: "p2", pending: pendingFor("discover", [{ key: "mode:core-043", label: "Flood", defId: "core-043" }]) }),
      12 * MS_PER_SECOND,
    );
    run(12 * MS_PER_SECOND);
    expect(alarmBeats().length).toBeGreaterThan(0);
    expect(vibrate).not.toHaveBeenCalled();
  });

  it("R6224000 buzzes once as the own running round crosses 10 s, never in round 0 nor after the seat ended", () => {
    start(a1(3, {}), 12 * MS_PER_SECOND);
    run(MS_PER_SECOND);
    expect(vibrate).not.toHaveBeenCalled();
    run(MS_PER_SECOND);
    expect(vibrate).toHaveBeenCalledTimes(1);
    expect(vibrate).toHaveBeenCalledWith([...HAPTIC_PATTERNS.rope]);
    run(10 * MS_PER_SECOND);
    expect(vibrate).toHaveBeenCalledTimes(1);
    cleanup();
    sockets = [];
    start(a1(0, OWED), 12 * MS_PER_SECOND);
    run(12 * MS_PER_SECOND);
    cleanup();
    sockets = [];
    start(a1(3, {}, [true, false]), 12 * MS_PER_SECOND);
    run(12 * MS_PER_SECOND);
    expect(vibrate).toHaveBeenCalledTimes(1);
  });

  it("R6224000 flipping the shown duel inside the last 30 s plays no second beat for a second, and leaving cuts the rest", () => {
    const { unmount } = render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    open();
    push(a1(3, {}));
    clockFrame(15_300);
    run(5 * MS_PER_SECOND);
    fireEvent.click(screen.getByTestId(duosTestid.portal));
    run(11 * MS_PER_SECOND);
    const beats = alarmBeats();
    expect(beats).toHaveLength(15);
    const scope = must(beats[0], "a beat").scope;
    expect(beats.every((beat) => beat.scope === scope)).toBe(true);
    expect(scope.close).not.toHaveBeenCalled();
    unmount();
    expect(scope.close).toHaveBeenCalledTimes(1);
  });

  it("R6224000 leaving the board plays no beat after it", () => {
    start(a1(3, {}), 15_300);
    run(5 * MS_PER_SECOND);
    const scope = must(alarmBeats()[0], "a beat").scope;
    cleanup();
    expect(scope.close).toHaveBeenCalled();
    const before = alarmBeats().length;
    run(10 * MS_PER_SECOND);
    expect(alarmBeats()).toHaveLength(before);
  });

  it("R6224000 a new round's view hides the old frame until its own clock arrives", () => {
    start(a1(3, {}), 20 * MS_PER_SECOND);
    run(MS_PER_SECOND);
    const before = alarmBeats().length;
    push(a1(4, {}));
    expect(screen.queryByTestId(duosTestid.clock)).toBeNull();
    run(12 * MS_PER_SECOND);
    expect(vibrate).not.toHaveBeenCalled();
    expect(alarmBeats()).toHaveLength(before);
    clockFrame(90 * MS_PER_SECOND);
    expect(urgency()).toBe("none");
  });

  describe("R8492000 a tab that does not hold the seat has no round clock, beats or Your turn title", () => {
    function close(code: number): void {
      act(() => {
        latest().onclose?.({ code, reason: "", wasClean: true });
      });
    }
    const connection = (): string | null =>
      screen.getByTestId(duosTestid.connection).getAttribute("data-connection");
    /** Quiet as of the close: a beat booked a moment ahead before it may still sound, but no new one is booked. */
    function expectQuiet(booked: number): void {
      expect(screen.queryByTestId(duosTestid.clock)).toBeNull();
      expect(document.title).toBe("Duos · JackiOh");
      run(25 * MS_PER_SECOND);
      expect(screen.queryByTestId(duosTestid.clock)).toBeNull();
      expect(alarmBeats()).toHaveLength(booked);
      expect(vibrate).not.toHaveBeenCalled();
      expect(document.title).toBe("Duos · JackiOh");
    }

    it("R8492000 holds the clock, its beats and the title while the seat is held, the control of the tests below", () => {
      start(a1(3, {}), 20 * MS_PER_SECOND);
      expect(screen.getByTestId(duosTestid.clock)).toBeInTheDocument();
      expect(document.title).toBe("Your turn · JackiOh");
      run(25 * MS_PER_SECOND);
      expect(alarmBeats().length).toBeGreaterThan(0);
      expect(vibrate).toHaveBeenCalledWith([...HAPTIC_PATTERNS.rope]);
    });

    it("R8492000 a 4412 with the board up leaves no round clock, no beat, no buzz and no Your turn title; Play here brings them back", () => {
      start(a1(3, {}), 20 * MS_PER_SECOND);
      const booked = alarmBeats().length;
      close(SEAT_TAKEN_CLOSE_CODE);
      expect(connection()).toBe("elsewhere");
      expectQuiet(booked);

      fireEvent.click(screen.getByTestId(duosTestid.playHere));
      open();
      push(a1(3, {}));
      // The old frame is the old deadline: it is not drawn while the fresh one is awaited.
      expect(connection()).toBe("open");
      expect(screen.queryByTestId(duosTestid.clock)).toBeNull();
      run(25 * MS_PER_SECOND);
      expect(alarmBeats()).toHaveLength(booked);
      expect(vibrate).not.toHaveBeenCalled();

      clockFrame(20 * MS_PER_SECOND);
      expect(screen.getByTestId(duosTestid.clock)).toBeInTheDocument();
      expect(document.title).toBe("Your turn · JackiOh");
      run(25 * MS_PER_SECOND);
      expect(alarmBeats().length).toBeGreaterThan(0);
      expect(vibrate).toHaveBeenCalledWith([...HAPTIC_PATTERNS.rope]);
    });

    it("R8492000 a match called off after the board is up (closed with no result) is quiet the same way", () => {
      start(a1(3, {}), 20 * MS_PER_SECOND);
      const booked = alarmBeats().length;
      close(VOIDED_CLOSE_CODE);
      expect(connection()).toBe("closed");
      expectQuiet(booked);
    });

    it("R8492000 a refusal after the board is up is quiet the same way", () => {
      start(a1(3, {}), 20 * MS_PER_SECOND);
      const booked = alarmBeats().length;
      close(4403);
      expect(connection()).toBe("refused");
      expectQuiet(booked);
    });

    it("R8492000 a tab that is only reconnecting keeps its round clock counting and its alarm armed", () => {
      start(a1(3, {}), 20 * MS_PER_SECOND);
      close(1006);
      expect(connection()).toBe("reconnecting");
      expect(screen.getByTestId(duosTestid.clock)).toBeInTheDocument();
      expect(document.title).toBe("Your turn · JackiOh");
      run(25 * MS_PER_SECOND);
      expect(alarmBeats().length).toBeGreaterThan(0);
    });
  });

  it("R6224000 duos.css declares the urgent rules", () => {
    const sheet = readSheet("src/duos/duos.css");
    expect(sheet).toContain('.duos-clock[data-urgency="final"]');
    expect(sheet).toContain('[data-urgency="last10"]');
  });
});

describe("R6428000 the co-op teammate strip counts down the teammate's disconnect grace", () => {
  const NOW = 7_000_000;
  const NONE = { a1: null, a2: null, b1: null, b2: null };

  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "setTimeout", "clearTimeout", "performance", "Date"] });
  });

  afterEach(() => {
    cleanup();
    vi.useRealTimers();
  });

  function deliver(frame: Record<string, unknown>): void {
    act(() => {
      latest().onmessage?.({ data: JSON.stringify(frame) });
    });
  }
  function start(): void {
    render(<DuosRoute matchId="dm-1" token="tok-duos" />);
    act(() => {
      latest().readyState = 1;
      latest().onopen?.({});
    });
    deliver({ type: "view", view: duosView(2), legal: [] });
  }
  function teammate(connected: boolean, aiPlaying = false): void {
    deliver({ type: "teammate", connected, aiPlaying });
  }
  /** A clock frame with the given graces, in ms from `NOW`. */
  function graces(over: Partial<Record<"a1" | "a2" | "b1" | "b2", number>>): void {
    const deadlines = { ...NONE };
    for (const [seat, ms] of Object.entries(over)) deadlines[seat as keyof typeof deadlines] = (NOW + ms) as never;
    deliver({ type: "clock", now: NOW, roundDeadline: null, graceDeadlines: deadlines });
  }
  const countdown = (): HTMLElement | null => screen.queryByTestId(duosTestid.teammateGrace);

  it("R6428000 reads the teammate's grace on the strip, and a later tick shows fewer seconds", () => {
    start();
    teammate(false);
    graces({ a2: 42 * MS_PER_SECOND });
    expect(countdown()).toHaveAttribute("data-ms", String(42 * MS_PER_SECOND));
    expect(countdown()).toHaveTextContent("Disconnected: the AI plays for them in 0:42");
    act(() => {
      vi.advanceTimersByTime(5 * MS_PER_SECOND);
    });
    expect(Number(countdown()?.getAttribute("data-ms"))).toBeLessThan(42 * MS_PER_SECOND);
    expect(countdown()).toHaveTextContent("0:37");
  });

  it("R6428000 switches to the AI line when the AI steps in, and clears when the teammate returns", () => {
    start();
    teammate(false);
    graces({ a2: 42 * MS_PER_SECOND });
    teammate(false, true);
    expect(countdown()).toBeNull();
    expect(screen.getByTestId(duosTestid.teammateStrip)).toHaveTextContent("Disconnected: the AI is playing for them");
    teammate(true);
    graces({});
    expect(countdown()).toBeNull();
    expect(screen.getByTestId(duosTestid.teammateStrip)).not.toHaveTextContent("Disconnected");
  });

  it("R6428000 reads only the teammate's own seat: graces for the local seat and the enemy draw nothing", () => {
    start();
    teammate(false);
    graces({ a1: 30 * MS_PER_SECOND, b1: 20 * MS_PER_SECOND, b2: 10 * MS_PER_SECOND });
    expect(countdown()).toBeNull();
    expect(screen.getByTestId(duosTestid.teammateStrip)).toHaveTextContent(/Disconnected$/);
  });
});

describe("R9562000 a live co-op game keeps the phone's screen on", () => {
  let lock: WakeLockStub;

  beforeEach(() => {
    lock = stubWakeLock();
  });

  afterEach(() => {
    restoreWakeLock();
    resetVisibility();
  });

  function mount(): () => void {
    return render(<DuosRoute matchId="dm-1" token="tok-duos" />).unmount;
  }
  async function board(): Promise<void> {
    act(() => {
      latest().readyState = 1;
      latest().onopen?.({});
    });
    await push(duosView(1));
  }
  async function push(view: DuosView): Promise<void> {
    act(() => {
      latest().onmessage?.({ data: JSON.stringify({ type: "view", view, legal: [] }) });
    });
    await settle();
  }
  async function closedBy(code: number): Promise<void> {
    act(() => {
      latest().onclose?.({ code, reason: "", wasClean: true });
    });
    await settle();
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

  it("R9562000 a live co-op match holds one lock until its result, a refusal or leaving", async () => {
    mount();
    await settle();
    expect(lock.requests()).toBe(0);
    await board();
    await push(duosView(2));
    expect(lock.requests()).toBe(1);
    expect(lock.live()).toBe(1);
    await hideAndShow();
    expect(lock.requests()).toBe(2);
    expect(lock.live()).toBe(1);
    await push(duosView(3, { outcome: "win", winner: "b", reason: "concede" }));
    expect(lock.live()).toBe(0);
    await hideAndShow();
    expect(lock.requests()).toBe(2);
    cleanup();

    mount();
    await board();
    expect(lock.live()).toBe(1);
    // 4403: the server refuses the seat.
    await closedBy(4403);
    expect(lock.live()).toBe(0);
    cleanup();

    const leave = mount();
    await board();
    expect(lock.live()).toBe(1);
    leave();
    expect(lock.live()).toBe(0);
    expect(lock.requests()).toBe(4);
  });

  it("R9562000 a co-op seat taken by another device releases the lock", async () => {
    mount();
    await board();
    await closedBy(SEAT_TAKEN_CLOSE_CODE);
    expect(lock.live()).toBe(0);
    await hideAndShow();
    expect(lock.requests()).toBe(1);

    fireEvent.click(screen.getByTestId(duosTestid.playHere));
    await settle();
    expect(lock.requests()).toBe(2);
    expect(lock.live()).toBe(1);
  });
});
