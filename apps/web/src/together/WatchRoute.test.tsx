// #936 S7 B50: `/watch/:matchId?friend=<id>`, a friend's live game (`useWatch`, read through
// `WatchRoute`). Reconnect is offered while a reopen waits (#1691) and once they run out, its click
// starting the attempts over (#1570); the rail offers the newest view's live modifiers (R169); the
// socket's loadouts dress both seats (R1834004).
// The socket is a fake `WebSocket` the test drives frame by frame; the friends list and the catalog are
// a stubbed `fetch` (`test/stubServer.ts`). Under fake timers `waitFor` hangs, so those tests advance time.
// #2974: the watched turn clock counts down from each frame's `clockMs` (fake `performance` and `setInterval`),
// silently, and a finished game's status line says "Game over" after its socket closes. R2990000, R2990001:
// the watcher's dealt hand, its pick on the watch socket and the other watchers' relays, 1v1 and co-op.

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { registeredCatalog } from "@jackioh/engine";
import { SEAT_TAKEN_CLOSE_CODE, SPECTATE_DELAY_MS, WS_CLOSE_ACCOUNT_FULL, WS_CLOSE_ADDRESS_FULL, WS_CLOSE_FORBIDDEN } from "@jackioh/server-config";

import { setAudioEngineForTests } from "../audio/engine.ts";
import { fakeAudioEngine, type FakeAudioEngine } from "../audio/test/fakeAudio.ts";
import { DEFAULT_CARD_COSMETICS, cosmeticsOf } from "../cards/cosmetics.ts";
import { duosTestid } from "../duos/testids.ts";
import { MS_PER_SECOND } from "../game/clockConstants.ts";
import { modifierListTestid } from "../game/ModifierList.tsx";
import { SILENT_SOCKET_MS, UNAUTHORIZED_CLOSE_CODE, WAKE_PROBE_MS } from "../game/net.ts";
import { socketProtocols, tokenFromProtocols } from "../net/socketProtocols.ts";
import type { Friend } from "../net/social.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { sidelineTestid } from "../sideline/testids.ts";
import { baseView, card, duosView, emptySide, opponentModifiers, unit, yourModifiers } from "../test/fixtures.ts";
import { resetVisibility } from "../test/setup.ts";
import { must, signIn, stubServer } from "../test/stubServer.ts";
import { WATCH_RECONNECT_ATTEMPTS, WATCH_RECONNECT_MS } from "./config.ts";
import { watchCoopOf, watchFriendOf, watchLink } from "./watchLink.ts";
import { WatchRoute } from "./WatchRoute.tsx";

/** A stubbed round trip plus a lazy route chunk can outrun the 1 s default under load. */
const SLOW = { timeout: 5_000 } as const;

const ANN: Friend = {
  profileId: "f-ann",
  username: "Ann#2",
  status: "inMatch",
  matchId: "m-watch",
  watchable: true,
  since: "2026-10-01T00:00:00.000Z",
};

function serve(): void {
  stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/friends") {
      return { status: 200, body: { friends: [ANN], incoming: [], outgoing: [], blocked: [] } };
    }
    if (call.method === "GET" && call.path === "/api/catalog") return { status: 200, body: { version: "v1", defs: {} } };
    return undefined;
  });
}

let sockets: FakeWatchSocket[] = [];

type Listener = (event: { data?: unknown }) => void;

class FakeWatchSocket {
  readonly sent: string[] = [];
  closed = false;
  readyState = 0;
  private readonly listeners = new Map<string, Listener[]>();

  constructor(
    readonly url: string,
    readonly protocols: readonly string[] = [],
  ) {
    sockets.push(this);
  }

  addEventListener(type: string, listener: Listener): void {
    this.listeners.set(type, [...(this.listeners.get(type) ?? []), listener]);
  }

  send(data: string): void {
    this.sent.push(data);
  }

  close(): void {
    this.readyState = 3;
    this.closed = true;
  }

  emit(type: "open" | "message" | "close", event: { data?: unknown; code?: number } = {}): void {
    if (type === "open") this.readyState = 1;
    if (type === "close") this.readyState = 3;
    act(() => {
      for (const listener of this.listeners.get(type) ?? []) listener(event);
    });
  }

  frame(frame: Record<string, unknown>): void {
    this.emit("message", { data: JSON.stringify(frame) });
  }
}

function latest(): FakeWatchSocket {
  return must(sockets.at(-1), "a socket");
}

async function advance(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

/** #2974: the clock reads `performance.now()` and repaints on an interval, so both are faked with the timeouts. */
function fakeClockTimers(): void {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "performance"] });
}

function wakeTab(): void {
  act(() => {
    Object.defineProperty(document, "visibilityState", { configurable: true, get: () => "visible" });
    document.dispatchEvent(new Event("visibilitychange"));
  });
}

function connection(testId: string): string | null {
  return screen.getByTestId(testId).getAttribute("data-connection");
}

/** R8491000: the gate's token is a prop; the returned function hands the route a renewed one. */
function watch(token = "tok-watch"): (next: string) => void {
  const view = render(<WatchRoute matchId="m-watch" friendId="f-ann" token={token} />);
  return (next) => view.rerender(<WatchRoute matchId="m-watch" friendId="f-ann" token={next} />);
}

/** R8491000: the budget's close code (`ws_server.rs`, `rate_limited`) and a server fault's. */
const BUDGET_CLOSE_CODE = 4429;
const FAULT_CLOSE_CODE = 1011;

function forbidden(socket: FakeWatchSocket, message: string): void {
  socket.emit("open");
  socket.frame({ type: "error", code: "forbidden", message });
}

beforeEach(() => {
  sockets = [];
  vi.stubGlobal("WebSocket", FakeWatchSocket);
  window.localStorage.clear();
  signIn("tok-watch");
  serve();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  window.localStorage.clear();
});

describe("B50 the watch screen", () => {
  it("B50 opens /ws/watch with the token, the match and the friend, and says hello once it opens", () => {
    watch();
    expect(sockets).toHaveLength(1);
    const socket = latest();
    const url = new URL(socket.url);
    expect(url.pathname).toBe("/ws/watch");
    // R1379000: the token is offered as a subprotocol, never in the address.
    expect(url.searchParams.has("token")).toBe(false);
    expect(tokenFromProtocols(socket.protocols)).toBe("tok-watch");
    expect(url.searchParams.get("matchId")).toBe("m-watch");
    expect(url.searchParams.get("friendId")).toBe("f-ann");
    expect(connection("watch-screen")).toBe("connecting");
    expect(socket.sent).toEqual([]);

    socket.emit("open");
    expect(connection("watch-screen")).toBe("open");
    expect(socket.sent.map((text) => JSON.parse(text) as unknown)).toEqual([{ type: "hello", matchId: "m-watch", friendId: "f-ann" }]);
  });

  it("B50 waits, naming the delay, until a view draws the friend's board read-only", async () => {
    watch();
    const socket = latest();
    socket.emit("open");
    expect(screen.getByTestId("watch-waiting")).toHaveTextContent(String(Math.round(SPECTATE_DELAY_MS / MS_PER_SECOND)));
    expect(screen.queryByTestId("game")).toBeNull();

    socket.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    expect(screen.queryByTestId("watch-waiting")).toBeNull();
    expect(screen.getByTestId("watch-status").getAttribute("data-connection")).toBe("open");
    expect(screen.getByTestId("game").getAttribute("data-replay")).toBe("true");
    await waitFor(() => {
      expect(screen.getByTestId("watch-status")).toHaveTextContent("Ann#2");
    }, SLOW);
    // The screen sends nothing after its hello (rule 7).
    expect(socket.sent).toHaveLength(1);
  });

  it("#10475 the loading line and the badge read the shared delay, in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      watch();
      const socket = latest();
      socket.emit("open");
      const seconds = arabicDigits(Math.round(SPECTATE_DELAY_MS / MS_PER_SECOND));
      expect(screen.getByTestId("watch-waiting")).toHaveTextContent(
        `What you watch runs ${seconds} seconds behind the game.`,
      );
      socket.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
      expect(screen.queryByTestId("watch-waiting")).toBeNull();
      expect(screen.getByTestId("watch-status")).toHaveTextContent(`${seconds} s behind`);
    } finally {
      restore();
    }
  });

  it("R10040000 a watcher's board draws both heroes", () => {
    watch();
    const socket = latest();
    socket.emit("open");
    socket.frame({ type: "portraits", p1: "ky", p2: "zephrys", emotes: [], format: "all" });
    socket.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    expect(screen.getByTestId("hero-you").querySelector('[data-portrait-art="ky"]')).not.toBeNull();
    expect(screen.getByTestId("hero-opponent").querySelector('[data-portrait-art="zephrys"]')).not.toBeNull();
  });

  it("#1378 names the friend's cards from the catalog the client ships and asks the server for none", () => {
    const server = stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/friends") {
        return { status: 200, body: { friends: [ANN], incoming: [], outgoing: [], blocked: [] } };
      }
      return { status: 503, body: { error: { code: "unavailable", message: "down" } } };
    });
    watch();
    latest().emit("open");
    latest().frame({
      type: "view",
      view: baseView({ viewer: "p1", you: emptySide("p1", { hand: [card({ instanceId: "h-1378", defId: "core-001" })] }) }),
      legal: [],
    });

    expect(screen.getByTestId("hand-card-h-1378").querySelector(".card-name")?.textContent).toBe(registeredCatalog()["core-001"]?.name);
    expect(server.to("GET", "/api/catalog")).toEqual([]);
  });

  it("B50 a forbidden frame is the refused screen with the way back, never reopened", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    const socket = latest();
    socket.emit("open");
    socket.frame({ type: "error", code: "forbidden", message: "you may not watch this match" });
    socket.emit("close", { code: WS_CLOSE_FORBIDDEN });

    expect(screen.getByTestId("watch-refused")).toBeInTheDocument();
    expect(connection("watch-screen")).toBe("refused");
    expect(screen.getByTestId("watch-back").getAttribute("href")).toBe("/together");
    expect(screen.queryByTestId("watch-reconnect")).toBeNull();
    await advance(WATCH_RECONNECT_MS * (WATCH_RECONNECT_ATTEMPTS + 1));
    expect(sockets).toHaveLength(1);
  });

  it("R1379000 the watch socket offers jackioh.v1 and the token as a subprotocol", () => {
    watch();
    expect(latest().protocols).toEqual(socketProtocols("tok-watch"));
    expect(latest().url).not.toContain("tok-watch");
  });

  it("R1379000 a watch socket refused for its sign-in is the refused screen and never reopened", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    const socket = latest();
    socket.emit("open");
    socket.frame({ type: "error", code: "forbidden", message: "sign in first" });
    socket.emit("close", { code: UNAUTHORIZED_CLOSE_CODE });

    expect(screen.getByTestId("watch-refused")).toBeInTheDocument();
    expect(connection("watch-screen")).toBe("refused");
    await advance(WATCH_RECONNECT_MS * (WATCH_RECONNECT_ATTEMPTS + 1));
    expect(sockets).toHaveLength(1);
  });

  it("R1379000 a reconnect after the session was renewed offers the renewed token", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const renew = watch();
    const first = latest();
    first.emit("open");
    renew("tok-renewed");
    first.emit("close");
    await advance(WATCH_RECONNECT_MS);
    expect(sockets).toHaveLength(2);

    const second = latest();
    expect(tokenFromProtocols(second.protocols)).toBe("tok-renewed");
    expect(second.url).not.toContain("tok-");
    second.emit("open");
    expect(connection("watch-screen")).toBe("open");
  });

  it("R8491000 a forbidden frame then 4401, the token unchanged, is the refused screen and opens no socket however long it waits", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const renew = watch();
    const socket = latest();
    forbidden(socket, "sign in first");
    socket.emit("close", { code: UNAUTHORIZED_CLOSE_CODE });
    expect(connection("watch-screen")).toBe("refused");
    await advance(WATCH_RECONNECT_MS * (WATCH_RECONNECT_ATTEMPTS + 1));
    renew("tok-watch");
    await advance(WATCH_RECONNECT_MS * (WATCH_RECONNECT_ATTEMPTS + 1));
    expect(sockets).toHaveLength(1);
  });

  it("R8491000 a different token handed down after the 4401 opens exactly one socket offering it, and a 4401 on that socket is final", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const renew = watch();
    const first = latest();
    forbidden(first, "sign in first");
    first.emit("close", { code: UNAUTHORIZED_CLOSE_CODE });
    expect(connection("watch-screen")).toBe("refused");

    renew("tok-renewed");
    expect(sockets).toHaveLength(2);
    const second = latest();
    expect(tokenFromProtocols(second.protocols)).toBe("tok-renewed");
    expect(connection("watch-screen")).toBe("connecting");

    forbidden(second, "sign in first");
    second.emit("close", { code: UNAUTHORIZED_CLOSE_CODE });
    expect(connection("watch-screen")).toBe("refused");
    await advance(WATCH_RECONNECT_MS * (WATCH_RECONNECT_ATTEMPTS + 1));
    expect(sockets).toHaveLength(2);

    renew("tok-renewed");
    renew("tok-third");
    expect(sockets).toHaveLength(3);
    expect(tokenFromProtocols(latest().protocols)).toBe("tok-third");
  });

  it("R8491000 a token renewed before the 4401 arrives opens one more socket at once", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const renew = watch();
    const first = latest();
    forbidden(first, "sign in first");
    renew("tok-renewed");
    expect(sockets).toHaveLength(1);
    first.emit("close", { code: UNAUTHORIZED_CLOSE_CODE });
    expect(sockets).toHaveLength(2);
    expect(tokenFromProtocols(latest().protocols)).toBe("tok-renewed");
    await advance(WATCH_RECONNECT_MS * (WATCH_RECONNECT_ATTEMPTS + 1));
    expect(sockets).toHaveLength(2);
  });

  it("R9577001 a watch the server has no room for reads as connecting and reopens after WATCH_RECONNECT_MS", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    for (const [closed, code] of [WS_CLOSE_ACCOUNT_FULL, WS_CLOSE_ADDRESS_FULL].entries()) {
      const socket = latest();
      forbidden(socket, "no room");
      socket.emit("close", { code });
      expect(connection("watch-screen")).toBe("connecting");
      expect(sockets).toHaveLength(closed + 1);
      await advance(WATCH_RECONNECT_MS);
      expect(sockets).toHaveLength(closed + 2);
    }
  });

  it.each([
    ["1011", FAULT_CLOSE_CODE],
    ["4429", BUDGET_CLOSE_CODE],
  ])("R8491000 a forbidden frame then %s reads as connecting and reopens after WATCH_RECONNECT_MS, within WATCH_RECONNECT_ATTEMPTS", async (_name, code) => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    for (let attempt = 0; attempt < WATCH_RECONNECT_ATTEMPTS; attempt += 1) {
      const socket = latest();
      forbidden(socket, "fault");
      socket.emit("close", { code });
      expect(connection("watch-screen")).toBe("connecting");
      expect(sockets).toHaveLength(attempt + 1);
      await advance(WATCH_RECONNECT_MS);
      expect(sockets).toHaveLength(attempt + 2);
    }
    forbidden(latest(), "fault");
    latest().emit("close", { code });
    expect(connection("watch-screen")).toBe("closed");
    expect(screen.getByTestId("watch-reconnect")).toBeInTheDocument();
    await advance(WATCH_RECONNECT_MS * (WATCH_RECONNECT_ATTEMPTS + 1));
    expect(sockets).toHaveLength(WATCH_RECONNECT_ATTEMPTS + 1);
  });

  it("R8491000 a forbidden frame then 4403 is the refused screen and never reopens, whatever token follows", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const renew = watch();
    const socket = latest();
    forbidden(socket, "you may not watch this match");
    socket.emit("close", { code: WS_CLOSE_FORBIDDEN });
    expect(connection("watch-screen")).toBe("refused");
    renew("tok-renewed");
    await advance(WATCH_RECONNECT_MS * (WATCH_RECONNECT_ATTEMPTS + 1));
    expect(sockets).toHaveLength(1);
  });

  it("R8491000 a token renewal while the socket is open opens no second socket", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const renew = watch();
    const socket = latest();
    socket.emit("open");
    renew("tok-renewed");
    await advance(WATCH_RECONNECT_MS * (WATCH_RECONNECT_ATTEMPTS + 1));
    expect(sockets).toHaveLength(1);
    expect(connection("watch-screen")).toBe("open");
  });

  it("B50 with no friend named it is refused and opens no socket", () => {
    render(<WatchRoute matchId="m-watch" friendId="" token="tok-watch" />);
    expect(screen.getByTestId("watch-refused")).toBeInTheDocument();
    expect(connection("watch-screen")).toBe("refused");
    expect(sockets).toHaveLength(0);
  });

  it("B50 an unexpected close keeps the last view, says Reconnecting, and opens again WATCH_RECONNECT_MS later", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    const first = latest();
    first.emit("open");
    first.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    first.emit("close");

    expect(screen.getByTestId("watch-status").getAttribute("data-connection")).toBe("connecting");
    expect(screen.getByTestId("game")).toBeInTheDocument();
    await advance(WATCH_RECONNECT_MS - 1);
    expect(sockets).toHaveLength(1);
    await advance(1);
    expect(sockets).toHaveLength(2);

    const second = latest();
    second.emit("open");
    expect(screen.getByTestId("watch-status").getAttribute("data-connection")).toBe("open");
    expect(second.sent.map((text) => JSON.parse(text) as unknown)).toEqual([{ type: "hello", matchId: "m-watch", friendId: "f-ann" }]);
  });

  it("#7038 the first open says Connecting, not Reconnecting, before any drop", () => {
    watch();
    const socket = latest();
    // A view drawn while still connecting, with no close seen: the word is the first attempt's.
    socket.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });

    expect(screen.getByTestId("watch-status").getAttribute("data-connection")).toBe("connecting");
    expect(screen.getByTestId("watch-status")).toHaveTextContent("Connecting…");
    expect(screen.getByTestId("watch-status")).not.toHaveTextContent("Reconnecting…");
  });

  it("#7038 an unexpected close says Reconnecting while the retry is under way", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    const first = latest();
    first.emit("open");
    first.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    expect(screen.getByTestId("watch-status")).toHaveTextContent("Connected");
    first.emit("close");

    expect(screen.getByTestId("watch-status").getAttribute("data-connection")).toBe("connecting");
    expect(screen.getByTestId("watch-status")).toHaveTextContent("Reconnecting…");

    await advance(WATCH_RECONNECT_MS);
    expect(sockets).toHaveLength(2);
    latest().emit("open");
    expect(screen.getByTestId("watch-status").getAttribute("data-connection")).toBe("open");
    expect(screen.getByTestId("watch-status")).toHaveTextContent("Connected");
  });

  it("B50 stops after WATCH_RECONNECT_ATTEMPTS reconnects that never open", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    for (let attempt = 1; attempt <= WATCH_RECONNECT_ATTEMPTS; attempt += 1) {
      latest().emit("close");
      await advance(WATCH_RECONNECT_MS);
      expect(sockets).toHaveLength(attempt + 1);
    }
    latest().emit("close");
    expect(connection("watch-screen")).toBe("closed");
    await advance(WATCH_RECONNECT_MS * 2);
    expect(sockets).toHaveLength(WATCH_RECONNECT_ATTEMPTS + 1);
  });

  it("B50 a finished game is not reopened", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    const socket = latest();
    socket.emit("open");
    socket.frame({ type: "view", view: baseView({ viewer: "p1", result: { winner: "p1", reason: "concede" } }), legal: [] });
    socket.emit("close");

    expect(screen.getByTestId("watch-status").getAttribute("data-connection")).toBe("closed");
    expect(screen.queryByTestId("watch-reconnect")).toBeNull();
    await advance(WATCH_RECONNECT_MS);
    expect(sockets).toHaveLength(1);
  });

  it("R1441 probes a silent watch socket on tab visibility and replaces it if unresponsive", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date", "performance"] });
    watch();
    const first = latest();
    first.emit("open");
    first.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    expect(first.sent).toHaveLength(1);

    await advance(SILENT_SOCKET_MS + 1);
    wakeTab();
    expect(first.sent.map((text) => JSON.parse(text) as unknown)).toEqual([
      { type: "hello", matchId: "m-watch", friendId: "f-ann" },
      { type: "hello", matchId: "m-watch", friendId: "f-ann" },
    ]);
    expect(sockets).toHaveLength(1);

    await advance(WAKE_PROBE_MS);
    expect(first.closed).toBe(true);
    expect(sockets).toHaveLength(2);
    expect(connection("watch-screen")).toBe("connecting");

    const second = latest();
    second.emit("open");
    expect(connection("watch-screen")).toBe("open");
    expect(second.sent.map((text) => JSON.parse(text) as unknown)).toEqual([
      { type: "hello", matchId: "m-watch", friendId: "f-ann" },
    ]);

    first.frame({ type: "view", view: baseView({ viewer: "p1", turn: 9 }), legal: [] });
    expect(screen.getByTestId("game")).toBeInTheDocument();
  });

  it("R1441 R1103000 keeps a quiet watch socket that answers the wake probe", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date", "performance"] });
    watch();
    const socket = latest();
    socket.emit("open");
    socket.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    expect(socket.sent).toHaveLength(1);

    await advance(SILENT_SOCKET_MS + 1);
    wakeTab();
    expect(socket.sent).toHaveLength(2);

    // The server answers a watcher's hello with the view it last sent.
    socket.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    await advance(WAKE_PROBE_MS * 2);

    expect(sockets).toHaveLength(1);
    expect(socket.closed).toBe(false);
    expect(connection("watch-screen")).toBe("open");

    wakeTab();
    expect(socket.sent).toHaveLength(2);
  });

  it("R1441 does not probe a watch socket heard within the ping interval", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date", "performance"] });
    watch();
    const socket = latest();
    socket.emit("open");
    socket.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    expect(socket.sent).toHaveLength(1);

    await advance(SILENT_SOCKET_MS - 1000);
    wakeTab();
    expect(socket.sent).toHaveLength(1);
    await advance(WAKE_PROBE_MS);
    expect(sockets).toHaveLength(1);
    expect(socket.closed).toBe(false);
  });

  it("R1441 does not probe or reopen a finished or refused game on wake", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date", "performance"] });
    watch();
    const socket = latest();
    socket.emit("open");
    socket.frame({
      type: "view",
      view: baseView({ viewer: "p1", result: { winner: "p1", reason: "concede" } }),
      legal: [],
    });
    expect(socket.sent).toHaveLength(1);

    await advance(SILENT_SOCKET_MS + 1);
    wakeTab();
    expect(socket.sent).toHaveLength(1);
    await advance(WAKE_PROBE_MS);
    expect(sockets).toHaveLength(1);

    socket.emit("close");
    expect(connection("watch-screen")).toBe("closed");
    await advance(SILENT_SOCKET_MS + 1);
    wakeTab();
    expect(sockets).toHaveLength(1);

    cleanup();
    sockets = [];
    watch();
    const refusedSocket = latest();
    refusedSocket.emit("open");
    refusedSocket.frame({ type: "error", code: "forbidden", message: "refused" });
    refusedSocket.emit("close", { code: WS_CLOSE_FORBIDDEN });
    expect(connection("watch-screen")).toBe("refused");

    await advance(SILENT_SOCKET_MS + 1);
    wakeTab();
    expect(sockets).toHaveLength(1);
  });

  it("R1441 wake replacements respect WATCH_RECONNECT_ATTEMPTS", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date", "performance"] });
    watch();
    const first = latest();
    first.emit("open");
    first.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });

    for (let attempt = 1; attempt <= WATCH_RECONNECT_ATTEMPTS; attempt += 1) {
      await advance(SILENT_SOCKET_MS + 1);
      wakeTab();
      if (attempt === 1) {
        await advance(WAKE_PROBE_MS);
      }
      expect(sockets).toHaveLength(attempt + 1);
    }

    await advance(SILENT_SOCKET_MS + 1);
    wakeTab();
    expect(connection("watch-screen")).toBe("closed");
    expect(screen.getByTestId("watch-reconnect")).toBeInTheDocument();
    expect(sockets).toHaveLength(WATCH_RECONNECT_ATTEMPTS + 1);
    expect(latest().closed).toBe(true);
    expect(sockets.every((s) => s.closed)).toBe(true);

    await advance(SILENT_SOCKET_MS + 1);
    wakeTab();
    expect(sockets).toHaveLength(WATCH_RECONNECT_ATTEMPTS + 1);
  });

  it("#1570 once the reopens run out, Reconnect now opens the watch socket again and the live view resumes", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    const first = latest();
    first.emit("open");
    first.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    first.emit("close");

    for (let attempt = 1; attempt <= WATCH_RECONNECT_ATTEMPTS; attempt += 1) {
      expect(connection("watch-status")).toBe("connecting");
      expect(screen.getByTestId("watch-reconnect")).toBeInTheDocument();
      await advance(WATCH_RECONNECT_MS);
      expect(sockets).toHaveLength(attempt + 1);
      latest().emit("close");
    }

    expect(connection("watch-status")).toBe("closed");
    expect(screen.getByTestId("watch-status")).toHaveTextContent("Disconnected");
    expect(screen.getByTestId("watch-reconnect")).toHaveTextContent("Reconnect now");

    fireEvent.click(screen.getByTestId("watch-reconnect"));
    expect(sockets).toHaveLength(WATCH_RECONNECT_ATTEMPTS + 2);
    expect(connection("watch-status")).toBe("connecting");
    expect(screen.getByTestId("watch-reconnect")).toBeInTheDocument();

    const again = latest();
    again.emit("open");
    expect(connection("watch-status")).toBe("open");
    expect(again.sent.map((text) => JSON.parse(text) as unknown)).toEqual([
      { type: "hello", matchId: "m-watch", friendId: "f-ann" },
    ]);

    again.frame({
      type: "view",
      view: baseView({ viewer: "p1", you: emptySide("p1", { hand: [card({ instanceId: "h-1570", defId: "core-001" })] }) }),
      legal: [],
    });
    expect(screen.getByTestId("hand-card-h-1570")).toBeInTheDocument();
    expect(screen.queryByTestId("watch-reconnect")).toBeNull();
  });

  it("#1691 offers Reconnect now while a reopen waits, and its click opens the socket at once", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    const first = latest();
    first.emit("open");
    first.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    expect(connection("watch-status")).toBe("open");
    expect(screen.queryByTestId("watch-reconnect")).toBeNull();

    first.emit("close");
    expect(connection("watch-status")).toBe("connecting");
    expect(sockets).toHaveLength(1);
    fireEvent.click(screen.getByTestId("watch-reconnect"));
    expect(sockets).toHaveLength(2);

    await advance(WATCH_RECONNECT_MS);
    expect(sockets).toHaveLength(2);

    latest().emit("open");
    expect(connection("watch-status")).toBe("open");
    expect(screen.queryByTestId("watch-reconnect")).toBeNull();
  });

  it("#1570 offers Reconnect now on the waiting panel when no view came, and its click starts the reopens over", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();

    for (let attempt = 1; attempt <= WATCH_RECONNECT_ATTEMPTS; attempt += 1) {
      latest().emit("close");
      expect(screen.queryByTestId("watch-reconnect")).toBeNull();
      await advance(WATCH_RECONNECT_MS);
    }

    latest().emit("close");
    expect(connection("watch-screen")).toBe("closed");
    expect(screen.getByTestId("watch-waiting")).toContainElement(screen.getByTestId("watch-reconnect"));

    fireEvent.click(screen.getByTestId("watch-reconnect"));
    expect(sockets).toHaveLength(WATCH_RECONNECT_ATTEMPTS + 2);
    expect(connection("watch-screen")).toBe("connecting");

    latest().emit("close");
    expect(connection("watch-screen")).toBe("connecting");
    expect(screen.queryByTestId("watch-reconnect")).toBeNull();
    await advance(WATCH_RECONNECT_MS);
    expect(sockets).toHaveLength(WATCH_RECONNECT_ATTEMPTS + 3);

    latest().emit("open");
    latest().frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    expect(screen.queryByTestId("watch-waiting")).toBeNull();
    expect(screen.getByTestId("game")).toBeInTheDocument();
  });

  it("#1599 once the reopens run out before any view, says the game can no longer be reached, with Reconnect now and the way back, not Joining", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    expect(screen.getByTestId("watch-waiting")).toHaveTextContent("Joining as a watcher…");

    for (let attempt = 1; attempt <= WATCH_RECONNECT_ATTEMPTS; attempt += 1) {
      latest().emit("close");
      expect(screen.queryByTestId("watch-gone")).toBeNull();
      await advance(WATCH_RECONNECT_MS);
    }

    latest().emit("close");
    expect(connection("watch-screen")).toBe("closed");
    expect(screen.getByTestId("watch-gone")).toHaveTextContent("This game can no longer be reached.");
    const panel = screen.getByTestId("watch-waiting");
    expect(panel).not.toHaveTextContent("Joining as a watcher…");
    expect(screen.queryByTestId("gate-loading")).toBeNull();
    expect(screen.queryByTestId("watch-refused")).toBeNull();
    const back = screen.getByTestId("watch-back");
    expect(panel).toContainElement(back);
    expect(back).toHaveAttribute("href", "/together");
    expect(panel).toContainElement(screen.getByTestId("watch-reconnect"));
  });
});

describe("R7241000 a watch another tab or device took", () => {
  it("R7241000 a watch closed with SEAT_TAKEN_CLOSE_CODE stops in elsewhere and opens no socket however long it waits", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    const first = latest();
    first.emit("open");
    first.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    first.emit("close", { code: SEAT_TAKEN_CLOSE_CODE });

    expect(connection("watch-status")).toBe("elsewhere");
    expect(screen.getByTestId("watch-status")).toHaveTextContent("This game is open in another tab or on another device");
    expect(screen.getByTestId("game")).toBeInTheDocument();
    expect(screen.getByTestId("watch-reconnect")).toHaveTextContent("Watch here");
    expect(screen.queryByTestId("watch-gone")).toBeNull();
    await advance(WATCH_RECONNECT_MS * 10);
    expect(sockets).toHaveLength(1);
  });

  it("R7241000 before the first view the replaced tab says the game is open elsewhere with Watch here, not Joining; a press opens one socket", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    latest().emit("close", { code: SEAT_TAKEN_CLOSE_CODE });

    expect(connection("watch-screen")).toBe("elsewhere");
    expect(screen.getByTestId("watch-elsewhere")).toHaveTextContent(
      "This game is open in another tab or on another device.",
    );
    expect(screen.queryByTestId("gate-loading")).toBeNull();
    expect(screen.getByTestId("watch-waiting")).toContainElement(screen.getByTestId("watch-reconnect"));
    expect(screen.getByTestId("watch-reconnect")).toHaveTextContent("Watch here");
    expect(screen.getByTestId("watch-back")).toHaveAttribute("href", "/together");
    await advance(WATCH_RECONNECT_MS * 10);
    expect(sockets).toHaveLength(1);

    fireEvent.click(screen.getByTestId("watch-reconnect"));
    expect(sockets).toHaveLength(2);

    latest().emit("open");
    latest().frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    expect(connection("watch-status")).toBe("open");
    expect(screen.queryByTestId("watch-elsewhere")).toBeNull();
    expect(screen.getByTestId("game")).toBeInTheDocument();
  });

  it("R7241000 Watch here opens exactly one socket", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    const first = latest();
    first.emit("open");
    first.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    first.emit("close", { code: SEAT_TAKEN_CLOSE_CODE });
    expect(connection("watch-status")).toBe("elsewhere");

    fireEvent.click(screen.getByTestId("watch-reconnect"));
    expect(sockets).toHaveLength(2);
    await advance(WATCH_RECONNECT_MS * 10);
    expect(sockets).toHaveLength(2);

    const second = latest();
    second.emit("open");
    expect(connection("watch-status")).toBe("open");
    expect(second.sent.map((text) => JSON.parse(text) as unknown)).toEqual([
      { type: "hello", matchId: "m-watch", friendId: "f-ann" },
    ]);
    second.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    expect(screen.getByTestId("game")).toBeInTheDocument();
    expect(screen.queryByTestId("watch-reconnect")).toBeNull();
  });

  it("R7241000 a 1000 or 1006 close still reconnects as before", async () => {
    for (const code of [1000, 1006]) {
      cleanup();
      sockets = [];
      vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
      watch();
      const first = latest();
      first.emit("open");
      first.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
      first.emit("close", { code });

      expect(connection("watch-status")).toBe("connecting");
      expect(screen.getByTestId("watch-reconnect")).toHaveTextContent("Reconnect now");
      await advance(WATCH_RECONNECT_MS);
      expect(sockets).toHaveLength(2);
      vi.useRealTimers();
    }
  });
});

describe("R8766000 only a delivered view starts the reopen tries over", () => {
  /** Opens and drops `count` sockets in turn, each after `deliver`; each drop reopens one. */
  async function dropAndReopen(count: number, deliver: (socket: FakeWatchSocket) => void = () => undefined): Promise<void> {
    for (let drop = 0; drop < count; drop += 1) {
      const before = sockets.length;
      latest().emit("open");
      deliver(latest());
      latest().emit("close");
      expect(connection("watch-screen")).toBe("connecting");
      await advance(WATCH_RECONNECT_MS);
      expect(sockets).toHaveLength(before + 1);
    }
  }

  async function refuseAndReopen(count: number): Promise<void> {
    for (let refusal = 0; refusal < count; refusal += 1) {
      const before = sockets.length;
      forbidden(latest(), "fault");
      latest().emit("close", { code: FAULT_CLOSE_CODE });
      await advance(WATCH_RECONNECT_MS);
      expect(sockets).toHaveLength(before + 1);
    }
  }

  it.each([
    ["1v1", false, baseView({ viewer: "p1" })],
    ["co-op", true, duosView(1)],
  ])("R8766000 a %s watch that delivered a view starts its tries over", async (_name, coop, view) => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    render(<WatchRoute matchId="m-watch" friendId="f-ann" token="tok-watch" coop={coop} />);
    // Spend some of the tries first, so there is a count to start over.
    await dropAndReopen(WATCH_RECONNECT_ATTEMPTS - 1);
    latest().emit("open");
    latest().frame({ type: "view", view, legal: [] });
    latest().emit("close");
    await advance(WATCH_RECONNECT_MS);

    // That drop spent the first try of the new count.
    await dropAndReopen(WATCH_RECONNECT_ATTEMPTS - 1);
    latest().emit("open");
    latest().emit("close");
    expect(connection("watch-screen")).toBe("closed");
    expect(screen.getByTestId("watch-reconnect")).toBeInTheDocument();
  });

  it("R8766000 frames before the first view do not start the tries over", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    const greet = (socket: FakeWatchSocket): void => {
      socket.frame({ type: "loadouts", p1: DEFAULT_CARD_COSMETICS, p2: DEFAULT_CARD_COSMETICS });
      socket.frame({ type: "spectatorHand", emotes: ["wave"] });
    };
    await dropAndReopen(WATCH_RECONNECT_ATTEMPTS, greet);
    latest().emit("open");
    greet(latest());
    latest().emit("close");
    expect(connection("watch-screen")).toBe("closed");
    expect(sockets).toHaveLength(WATCH_RECONNECT_ATTEMPTS + 1);
  });

  it("R8766000 Reconnect after refused sockets ran the tries out opens one socket and starts the count over", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    await refuseAndReopen(WATCH_RECONNECT_ATTEMPTS);
    forbidden(latest(), "fault");
    latest().emit("close", { code: FAULT_CLOSE_CODE });
    expect(connection("watch-screen")).toBe("closed");

    fireEvent.click(screen.getByTestId("watch-reconnect"));
    expect(sockets).toHaveLength(WATCH_RECONNECT_ATTEMPTS + 2);
    await refuseAndReopen(WATCH_RECONNECT_ATTEMPTS);
    forbidden(latest(), "fault");
    latest().emit("close", { code: FAULT_CLOSE_CODE });
    expect(connection("watch-screen")).toBe("closed");
    expect(sockets).toHaveLength(2 * (WATCH_RECONNECT_ATTEMPTS + 1));
  });
});

describe("R8942000 the network coming back to a watch", () => {
  function cameOnline(): void {
    act(() => {
      window.dispatchEvent(new Event("online"));
    });
  }

  function watchedView(result: { winner: "p1"; reason: "concede" } | null = null): Record<string, unknown> {
    return { type: "view", view: baseView({ viewer: "p1", result }), legal: [] };
  }

  /** Drops the latest socket of a running watch until the tries are spent, the last reopened one still connecting. */
  async function spendTries(): Promise<void> {
    latest().emit("open");
    latest().frame(watchedView());
    for (let attempt = 1; attempt <= WATCH_RECONNECT_ATTEMPTS; attempt += 1) {
      latest().emit("close");
      await advance(WATCH_RECONNECT_MS);
    }
  }

  it("R8942000 online reopens a watch that ran out of tries, with a full set of tries", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    await spendTries();
    latest().emit("close");
    expect(connection("watch-screen")).toBe("closed");

    const opened = sockets.length;
    cameOnline();
    expect(sockets).toHaveLength(opened + 1);
    expect(connection("watch-screen")).toBe("connecting");

    for (let attempt = 1; attempt <= WATCH_RECONNECT_ATTEMPTS; attempt += 1) {
      latest().emit("close");
      expect(connection("watch-screen")).toBe("connecting");
      await advance(WATCH_RECONNECT_MS);
    }
    expect(sockets).toHaveLength(opened + 1 + WATCH_RECONNECT_ATTEMPTS);
  });

  it("R8942000 online reopens a watch whose silent last socket the wake probe has just given up", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date", "performance"] });
    watch();
    await spendTries();
    const last = latest();
    const opened = sockets.length;
    await advance(SILENT_SOCKET_MS + 1);

    cameOnline();
    expect(last.closed).toBe(true);
    expect(sockets).toHaveLength(opened + 1);
    expect(connection("watch-screen")).toBe("connecting");
  });

  it("R8942000 online while a reopen waits opens one socket at once", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    latest().emit("open");
    latest().frame(watchedView());
    latest().emit("close");
    expect(sockets).toHaveLength(1);

    cameOnline();
    expect(sockets).toHaveLength(2);
    await advance(WATCH_RECONNECT_MS);
    expect(sockets).toHaveLength(2);
  });

  it("R8942000 online leaves a healthy open watch socket alone", () => {
    watch();
    const socket = latest();
    socket.emit("open");
    socket.frame(watchedView());

    cameOnline();
    expect(sockets).toHaveLength(1);
    expect(socket.closed).toBe(false);
    expect(socket.sent).toHaveLength(1);
    expect(connection("watch-screen")).toBe("open");
  });

  it.each([
    [
      "finished",
      "closed",
      (socket: FakeWatchSocket): void => {
        socket.emit("open");
        socket.frame(watchedView({ winner: "p1", reason: "concede" }));
        socket.emit("close");
      },
    ],
    [
      "refused",
      "refused",
      (socket: FakeWatchSocket): void => {
        forbidden(socket, "you may not watch this match");
        socket.emit("close", { code: WS_CLOSE_FORBIDDEN });
      },
    ],
    [
      "elsewhere",
      "elsewhere",
      (socket: FakeWatchSocket): void => {
        socket.emit("open");
        socket.frame(watchedView());
        socket.emit("close", { code: SEAT_TAKEN_CLOSE_CODE });
      },
    ],
  ])("R8942000 online opens nothing on a watch that is %s", async (_name, settled, settle) => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    settle(latest());

    cameOnline();
    await advance(WATCH_RECONNECT_MS);
    expect(sockets).toHaveLength(1);
    expect(screen.getByTestId("watch-screen").getAttribute("data-connection")).toBe(settled);
  });

  it("R8942000 online opens nothing after the watch screen unmounts", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    latest().emit("close");
    cleanup();

    cameOnline();
    await advance(WATCH_RECONNECT_MS);
    expect(sockets).toHaveLength(1);
  });

  it("R8942000 a tab turning visible does not reopen a watch out of tries", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date", "performance"] });
    watch();
    await spendTries();
    latest().emit("close");
    const opened = sockets.length;
    await advance(SILENT_SOCKET_MS + 1);

    wakeTab();
    expect(sockets).toHaveLength(opened);
    expect(connection("watch-screen")).toBe("closed");
    resetVisibility();
  });
});

describe("R169 the modifier list on the watch screen", () => {
  function headings(panel: HTMLElement): (string | null)[] {
    return Array.from(panel.querySelectorAll(".modifier-list__who"), (who) => who.textContent);
  }

  it("R169 a view with live modifiers shows the chip, which opens every label under You and Opponent", () => {
    watch();
    const socket = latest();
    socket.emit("open");
    socket.frame({
      type: "view",
      view: baseView({
        viewer: "p1",
        you: emptySide("p1", { modifiers: yourModifiers }),
        opponent: emptySide("p2", { hand: { count: 4 }, modifiers: opponentModifiers }),
      }),
      legal: [],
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

  it("R169 the chip follows the newest view and goes once a view lists no modifier", () => {
    watch();
    const socket = latest();
    socket.emit("open");
    socket.frame({
      type: "view",
      view: baseView({ viewer: "p1", opponent: emptySide("p2", { hand: { count: 4 }, modifiers: opponentModifiers }) }),
      legal: [],
    });
    expect(screen.getByTestId(modifierListTestid.chip)).toHaveAttribute("data-count", "1");

    socket.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    expect(screen.queryByTestId(modifierListTestid.chip)).toBeNull();
    expect(screen.getByTestId("game")).toBeInTheDocument();
  });

  it("R169 shows no chip while the view lists no modifier", () => {
    watch();
    const socket = latest();
    socket.emit("open");
    socket.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    expect(screen.getByTestId("game")).toBeInTheDocument();
    expect(screen.queryByTestId(modifierListTestid.chip)).toBeNull();
  });
});

describe("R1834004 the watched board wears both seats' loadouts", () => {
  it("R1834004 a watched board dresses both seats from the watch socket's loadouts, a card's picks sent first kept for them", () => {
    const borders = cosmeticsOf("border").filter((cosmetic) => !cosmetic.default);
    const [seatBorder, cardBorder, theirBorder] = borders.map((cosmetic) => cosmetic.id);
    const table = cosmeticsOf("table").find((cosmetic) => !cosmetic.default)?.id;
    watch();
    const socket = latest();
    socket.emit("open");
    socket.frame({ type: "cardLoadouts", seat: "p1", cards: [{ cardId: "core-001", border: cardBorder }] });
    socket.frame({
      type: "loadouts",
      p1: { ...DEFAULT_CARD_COSMETICS, border: seatBorder },
      p2: { ...DEFAULT_CARD_COSMETICS, table },
    });
    socket.frame({ type: "cardLoadouts", seat: "p2", cards: [{ cardId: "core-004", border: theirBorder }] });
    socket.frame({
      type: "view",
      view: baseView({
        viewer: "p1",
        you: emptySide("p1", { hand: [card({ instanceId: "h-1", defId: "core-001" }), card({ instanceId: "h-2", defId: "core-002" })] }),
        opponent: emptySide("p2", { hand: { count: 2 }, units: [unit("p2"), null, null, null, null] }),
      }),
      legal: [],
    });

    // Nobody wears the device's picks here: the lower seat's card wears its own pick, and a card with
    // none its kind's default, never the seat's border (R1953001).
    expect(screen.getByTestId("hand-card-h-1").querySelector(".cf")?.getAttribute("data-frame")).toBe(cardBorder);
    expect(screen.getByTestId("hand-card-h-2").querySelector(".cf")?.hasAttribute("data-frame")).toBe(false);
    expect(document.querySelector('.card[data-owner="p2"] > .cf')?.getAttribute("data-frame")).toBe(theirBorder);
    expect(document.querySelector(".field")?.getAttribute("data-their-table")).toBe(table);
  });
});

describe("#2974 the watched turn clock and a finished game's status", () => {
  let engine: FakeAudioEngine;

  beforeEach(() => {
    engine = fakeAudioEngine();
    setAudioEngineForTests(engine);
  });

  afterEach(() => {
    setAudioEngineForTests(null);
    Reflect.deleteProperty(window.navigator, "vibrate");
  });

  function clockText(): string | null {
    return screen.getByTestId("watch-clock").textContent;
  }

  it("#2974 a frame's clockMs counts down from its arrival and a new frame resets it", async () => {
    fakeClockTimers();
    watch();
    const socket = latest();
    socket.emit("open");
    socket.frame({ type: "view", view: baseView({ viewer: "p1", clockMs: 60 * MS_PER_SECOND }), legal: [] });
    expect(clockText()).toBe("1:00");

    await advance(10 * MS_PER_SECOND);
    expect(clockText()).toBe("0:50");
    expect(screen.getByTestId("watch-clock").getAttribute("data-remaining-ms")).toBe("50000");

    socket.frame({ type: "view", view: baseView({ viewer: "p1", clockMs: 60 * MS_PER_SECOND }), legal: [] });
    expect(clockText()).toBe("1:00");

    await advance(MS_PER_SECOND);
    expect(clockText()).toBe("0:59");
    socket.frame({ type: "view", view: baseView({ viewer: "p1", clockMs: 30 * MS_PER_SECOND }), legal: [] });
    expect(clockText()).toBe("0:30");

    await advance(40 * MS_PER_SECOND);
    expect(clockText()).toBe("0:00");
    expect(screen.getByTestId("watch-clock").getAttribute("data-remaining-ms")).toBe("0");

    socket.frame({ type: "view", view: baseView({ viewer: "p1", clockMs: null }), legal: [] });
    expect(screen.queryByTestId("watch-clock")).toBeNull();
  });

  it("#2974 the watched clock sounds no alarm and buzzes nothing", async () => {
    fakeClockTimers();
    const vibrate = vi.fn(() => true);
    Object.defineProperty(window.navigator, "vibrate", { configurable: true, value: vibrate });
    watch();
    const socket = latest();
    socket.emit("open");
    // Twelve seconds is inside the final thirty, where the player's own clock heartbeats and then ticks.
    socket.frame({ type: "view", view: baseView({ viewer: "p1", clockMs: 12 * MS_PER_SECOND }), legal: [] });
    expect(clockText()).toBe("0:12");

    await advance(15 * MS_PER_SECOND);

    expect(clockText()).toBe("0:00");
    expect(engine.playSfx.mock.calls.filter(([id]) => id === "heartbeat" || id === "clockTick")).toEqual([]);
    expect(vibrate).not.toHaveBeenCalled();
  });

  it("#2974 a finished game's frame and its socket's close say Game over, never Disconnected", () => {
    fakeClockTimers();
    watch();
    const socket = latest();
    socket.emit("open");
    socket.frame({ type: "view", view: baseView({ viewer: "p1", result: { winner: "p1", reason: "concede" }, clockMs: 5 * MS_PER_SECOND }), legal: [] });

    expect(screen.getByTestId("watch-status")).toHaveTextContent("Game over");
    expect(screen.getByTestId("watch-status")).not.toHaveTextContent("Connected");
    expect(screen.queryByTestId("watch-clock")).toBeNull();

    socket.emit("close");

    expect(screen.getByTestId("watch-status")).toHaveTextContent("Game over");
    expect(screen.getByTestId("watch-status")).not.toHaveTextContent("Disconnected");
    expect(connection("watch-status")).toBe("closed");
    expect(screen.queryByTestId("watch-reconnect")).toBeNull();
  });

  it("#2974 R2881000 a co-op watch shows the same ticking clock and a finished co-op game says Game over", async () => {
    fakeClockTimers();
    render(<WatchRoute matchId="m-watch" friendId="f-ann" token="tok-watch" coop />);
    const socket = latest();
    socket.emit("open");
    socket.frame({ type: "view", view: { ...duosView(1), own: baseView({ clockMs: 60 * MS_PER_SECOND }) }, legal: [] });
    expect(clockText()).toBe("1:00");

    await advance(10 * MS_PER_SECOND);
    expect(clockText()).toBe("0:50");

    socket.frame({ type: "view", view: { ...duosView(2), own: baseView({ clockMs: 30 * MS_PER_SECOND }) }, legal: [] });
    expect(clockText()).toBe("0:30");
    expect(screen.getByTestId("watch-status")).toHaveTextContent("Connected");

    socket.frame({ type: "view", view: duosView(3, { outcome: "win", winner: "a", reason: "concede" }), legal: [] });
    socket.emit("close");

    expect(screen.getByTestId("watch-status")).toHaveTextContent("Game over");
    expect(screen.getByTestId("watch-status")).not.toHaveTextContent("Disconnected");
    expect(screen.queryByTestId("watch-clock")).toBeNull();
  });
});

describe("R2881000 watching a friend's co-op game", () => {
  function watchCoop(): void {
    render(<WatchRoute matchId="m-watch" friendId="f-ann" token="tok-watch" coop />);
  }

  it("R2881000 a co-op watch opens /ws/watch, says hello and draws the friend's seat on the co-op board, offered nothing", async () => {
    watchCoop();
    const socket = latest();
    expect(new URL(socket.url).pathname).toBe("/ws/watch");
    socket.emit("open");
    expect(socket.sent.map((text) => JSON.parse(text) as unknown)).toEqual([{ type: "hello", matchId: "m-watch", friendId: "f-ann" }]);
    expect(screen.getByTestId("watch-waiting")).toBeInTheDocument();

    socket.frame({ type: "view", view: duosView(1), legal: [] });

    expect(screen.queryByTestId("watch-waiting")).toBeNull();
    expect(screen.getByTestId(duosTestid.portal)).toBeInTheDocument();
    expect(screen.queryByTestId(duosTestid.both)).toBeNull();
    expect(screen.queryByTestId(duosTestid.concede)).toBeNull();
    for (const board of screen.getAllByTestId("game")) expect(board.getAttribute("data-replay")).toBe("true");
    expect(screen.getByTestId("watch-status").getAttribute("data-connection")).toBe("open");
    await waitFor(() => {
      expect(screen.getByTestId("watch-status")).toHaveTextContent("Ann#2");
    }, SLOW);
    // The screen sends nothing after its hello (rule 7).
    expect(socket.sent).toHaveLength(1);
  });

  it("R2881000 a co-op watch's forbidden frame shows the can't-watch panel", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watchCoop();
    const socket = latest();
    socket.emit("open");
    socket.frame({ type: "error", code: "forbidden", message: "you may not watch this match" });
    socket.emit("close", { code: WS_CLOSE_FORBIDDEN });

    expect(screen.getByTestId("watch-refused")).toBeInTheDocument();
    expect(connection("watch-screen")).toBe("refused");
    await advance(WATCH_RECONNECT_MS * (WATCH_RECONNECT_ATTEMPTS + 1));
    expect(sockets).toHaveLength(1);
  });

  it("R2881000 a co-op view with the result ends the watch: its close reopens nothing", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watchCoop();
    latest().emit("open");
    latest().frame({ type: "view", view: duosView(2), legal: [] });
    latest().emit("close");
    await advance(WATCH_RECONNECT_MS);
    expect(sockets).toHaveLength(2);

    const socket = latest();
    socket.emit("open");
    socket.frame({ type: "view", view: duosView(3, { outcome: "win", winner: "a", reason: "concede" }), legal: [] });
    socket.emit("close");

    expect(screen.getByTestId("watch-status").getAttribute("data-connection")).toBe("closed");
    expect(screen.queryByTestId("watch-reconnect")).toBeNull();
    await advance(WATCH_RECONNECT_MS * (WATCH_RECONNECT_ATTEMPTS + 1));
    expect(sockets).toHaveLength(2);
  });

  it("R2881000 a co-op friend's watch link carries coop=1, which watchCoopOf reads", () => {
    const searchOf = (link: string): string => new URL(link, "https://jackioh.test").search;
    const coop = watchLink("m-watch", "f-ann", { coop: true });
    const plain = watchLink("m-watch", "f-ann");

    expect(new URL(coop, "https://jackioh.test").pathname).toBe(new URL(plain, "https://jackioh.test").pathname);
    expect(watchCoopOf(searchOf(coop))).toBe(true);
    expect(watchFriendOf(searchOf(coop))).toBe("f-ann");
    expect(watchCoopOf(searchOf(plain))).toBe(false);
    expect(plain).not.toContain("coop");
  });
});

describe("R2990000 a watcher's emotes from the sidelines", () => {
  const HAND = ["wave", "clap", "heart"];

  function sentFrames(socket: FakeWatchSocket): unknown[] {
    return socket.sent.map((text) => JSON.parse(text) as unknown);
  }

  function shows(): { watcher: string | null; text: string | null }[] {
    return screen.queryAllByTestId(sidelineTestid.emote).map((show) => ({
      watcher: show.getAttribute("data-watcher"),
      text: show.querySelector(".sideline-emote__name")?.textContent ?? null,
    }));
  }

  it("R2990000 a 1v1 watcher's pick goes out as {type:'emote'} and shows as You; another watcher's relay shows by name", () => {
    watch();
    const socket = latest();
    socket.emit("open");
    socket.frame({ type: "spectatorHand", emotes: HAND });
    socket.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });

    fireEvent.click(screen.getByTestId(sidelineTestid.menu));
    expect(screen.getAllByRole("menuitem").map((item) => item.getAttribute("data-testid"))).toEqual(HAND.map((emote) => `emote-${emote}`));
    fireEvent.click(screen.getByTestId("emote-clap"));

    expect(sentFrames(socket)).toEqual([
      { type: "hello", matchId: "m-watch", friendId: "f-ann" },
      { type: "emote", emote: "clap" },
    ]);
    expect(shows()).toEqual([{ watcher: "", text: "You" }]);

    socket.frame({ type: "spectatorEmote", watcher: "Bo#7", emote: "sob" });
    expect(shows()).toEqual([
      { watcher: "", text: "You" },
      { watcher: "Bo#7", text: "Bo#7" },
    ]);
    expect(socket.sent).toHaveLength(2);
  });

  it("R2990001 the strip offers the hand the socket dealt only while it is open, and a hand with a voice line is no hand", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    watch();
    const socket = latest();
    socket.emit("open");
    socket.frame({ type: "spectatorHand", emotes: ["greetings", "wave"] });
    socket.frame({ type: "view", view: baseView({ viewer: "p1" }), legal: [] });
    expect(screen.queryByTestId(sidelineTestid.strip)).toBeNull();

    socket.frame({ type: "spectatorHand", emotes: HAND });
    fireEvent.click(screen.getByTestId(sidelineTestid.menu));
    expect(screen.getByTestId("emote-menu")).toBeInTheDocument();

    socket.emit("close");
    expect(connection("watch-status")).toBe("connecting");
    expect(screen.queryByTestId(sidelineTestid.menu)).toBeNull();
    expect(screen.queryByTestId("emote-menu")).toBeNull();

    await advance(WATCH_RECONNECT_MS);
    latest().emit("open");
    expect(screen.getByTestId(sidelineTestid.menu)).toBeInTheDocument();
    expect(screen.queryByTestId("emote-menu")).toBeNull();
  });

  it("R2990000 a co-op watch shows the strip: its pick goes out on the watch socket and the others' relays show by name", () => {
    render(<WatchRoute matchId="m-watch" friendId="f-ann" token="tok-watch" coop />);
    const socket = latest();
    socket.emit("open");
    socket.frame({ type: "spectatorHand", emotes: HAND });
    socket.frame({ type: "view", view: duosView(1), legal: [] });

    expect(screen.getAllByTestId(sidelineTestid.strip)).toHaveLength(1);
    socket.frame({ type: "spectatorEmote", watcher: "Bo#7", emote: "sob" });
    expect(shows()).toEqual([{ watcher: "Bo#7", text: "Bo#7" }]);

    fireEvent.click(screen.getByTestId(sidelineTestid.menu));
    fireEvent.click(screen.getByTestId("emote-heart"));
    expect(sentFrames(socket).at(-1)).toEqual({ type: "emote", emote: "heart" });
    expect(shows().map((show) => show.text)).toEqual(["Bo#7", "You"]);
  });
});
