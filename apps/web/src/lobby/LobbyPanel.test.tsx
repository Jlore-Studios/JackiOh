// The lobby panel on /play and /together (R3730000, R3730004): Create, Join by code and the player's own lobbies.

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { ROOM_CODE_LENGTH } from "@jackioh/server-config";

import { loadFailedTestid } from "../failed/LoadFailed.tsx";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { expectLoadFailed } from "../test/failed.ts";
import { at, refusal, signIn, stubServer, type Call, type Reply, type StubServer } from "../test/stubServer.ts";
import { LobbyPanel } from "./LobbyPanel.tsx";
import { lobbyTestid } from "./testids.ts";

const SLOW = { timeout: 4000 };

function serve(lobbies: unknown[] = [], special?: (call: Call) => Reply | undefined): StubServer {
  return stubServer((call) => {
    const answer = special?.(call);
    if (answer !== undefined) return answer;
    if (call.method === "GET" && call.path === "/api/lobbies") return { status: 200, body: { lobbies } };
    if (call.method === "POST" && call.path === "/api/lobbies") return { status: 201, body: { code: "K7Q2XM" } };
    if (call.method === "GET" && call.path === "/api/duos/live") return { status: 200, body: { matchId: null } };
    return undefined;
  });
}

beforeEach(() => {
  signIn("tok-panel");
  at("/play");
});

afterEach(() => {
  cleanup();
  resetLocaleForTests();
  vi.unstubAllGlobals();
});

describe("the lobby panel", () => {
  it("R3730000 Create makes a lobby in the screen's format and mode, and opens it", async () => {
    const server = serve();
    render(<LobbyPanel format="duel" mode="bo3" />);
    fireEvent.click(screen.getByTestId(lobbyTestid.create));
    await waitFor(() => {
      expect(window.location.pathname).toBe("/lobby/K7Q2XM");
    }, SLOW);
    expect(server.to("POST", "/api/lobbies")[0]?.body).toEqual({ format: "duel", mode: "bo3" });
  });

  it("R3730000 Join by code opens the code's lobby, and a code that is none is refused here", async () => {
    serve();
    render(<LobbyPanel format="coop" />);
    fireEvent.change(screen.getByTestId(lobbyTestid.joinInput), { target: { value: "abc123" } });
    fireEvent.click(screen.getByTestId(lobbyTestid.joinSubmit));
    expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toBeInTheDocument();
    expect(window.location.pathname).toBe("/play");
    fireEvent.change(screen.getByTestId(lobbyTestid.joinInput), { target: { value: "k7q2xm" } });
    fireEvent.click(screen.getByTestId(lobbyTestid.joinSubmit));
    expect(window.location.pathname).toBe("/lobby/K7Q2XM");
  });

  it("R1075000 R3730004 the player's own lobbies of this format are listed, so a reload finds its lobby", async () => {
    serve([
      { code: "DUELAB", settings: { format: "duel", mode: "bo1" }, you: "host", expiresAt: 0 },
      { code: "COOPCD", settings: { format: "coop", difficulty: "easy" }, you: "guest", expiresAt: 0 },
    ]);
    render(<LobbyPanel format="duel" />);
    const mine = await screen.findByTestId(lobbyTestid.mine, undefined, SLOW);
    expect(mine).toHaveTextContent("DUELAB");
    expect(mine).not.toHaveTextContent("COOPCD");
  });

  it("R3731000 the co-op panel makes a 2v2 lobby", async () => {
    const lobbies = [
      { code: "DUELAB", settings: { format: "duel", mode: "bo1" }, you: "host", expiresAt: 0 },
      { code: "TWOVTW", settings: { format: "2v2" }, you: "guest2", expiresAt: 0 },
    ];
    const server = serve(lobbies);
    render(<LobbyPanel format="coop" />);
    // The player's own 2v2 lobbies are listed beside their co-op ones, a 1v1 lobby not.
    const mine = await screen.findByTestId(lobbyTestid.mine, undefined, SLOW);
    expect(mine).toHaveTextContent("Your lobby TWOVTW · 2v2");
    expect(mine).not.toHaveTextContent("DUELAB");
    fireEvent.click(screen.getByTestId(lobbyTestid.create2v2));
    await waitFor(() => {
      expect(window.location.pathname).toBe("/lobby/K7Q2XM");
    }, SLOW);
    expect(server.to("POST", "/api/lobbies").map((call) => call.body)).toEqual([{ format: "2v2" }]);
    cleanup();

    // Play's 1v1 panel makes no 2v2 and lists none.
    serve(lobbies);
    render(<LobbyPanel format="duel" />);
    expect(await screen.findByTestId(lobbyTestid.mine, undefined, SLOW)).not.toHaveTextContent("TWOVTW");
    expect(screen.queryByTestId(lobbyTestid.create2v2)).toBeNull();
  });
});

describe("#1900 the way back to a live co-op game", () => {
  const LIVE_FAILED = /^Your live co-op game didn't load\. Something went wrong on our side\. Try again in a moment\. Error 500 · The co-op games are out of reach\.$/;
  const WHAT = "Your live co-op game didn't load.";

  it("B42 a co-op panel offers the way back to the live co-op game, and a 1v1 panel does not ask", async () => {
    const server = serve([], (call) =>
      call.method === "GET" && call.path === "/api/duos/live" ? { status: 200, body: { matchId: "dm-5" } } : undefined,
    );
    render(<LobbyPanel format="coop" />);
    expect(await screen.findByTestId(lobbyTestid.rejoin, undefined, SLOW)).toHaveAttribute("href", "/duos/dm-5");
    cleanup();

    const duel = serve();
    render(<LobbyPanel format="duel" />);
    await waitFor(() => {
      expect(duel.to("GET", "/api/lobbies")).toHaveLength(1);
    }, SLOW);
    expect(duel.to("GET", "/api/duos/live")).toHaveLength(0);
    expect(server.to("GET", "/api/duos/live")).toHaveLength(1);
  });

  it("R7364000 a live co-op game that didn't load draws the failed state", async () => {
    serve([], (call) =>
      call.method === "GET" && call.path === "/api/duos/live" ? refusal(500, "internal", "The co-op games are out of reach.") : undefined,
    );
    render(<LobbyPanel format="coop" />);
    const root = expectLoadFailed(await screen.findByTestId(lobbyTestid.liveRetry, undefined, SLOW), WHAT);
    expect(root).toHaveAttribute("role", "status");
    expect(root).toHaveClass("failed-state--compact");
    expect(within(root).getByTestId(loadFailedTestid.detail)).toHaveTextContent("The co-op games are out of reach.");
  });

  it("#1900 a live co-op game that could not be read is named with Try again, and no way back is drawn", async () => {
    serve([], (call) =>
      call.method === "GET" && call.path === "/api/duos/live" ? refusal(500, "internal", "The co-op games are out of reach.") : undefined,
    );
    render(<LobbyPanel format="coop" />);
    expect(await screen.findByTestId(lobbyTestid.liveRetry, undefined, SLOW)).toHaveTextContent("Try again");
    expect(screen.getByTestId(lobbyTestid.liveRetry)).toHaveAccessibleDescription(LIVE_FAILED);
    expect(screen.queryByTestId(lobbyTestid.rejoin)).toBeNull();
  });

  it("#1900 Try again reads the live co-op game again and offers the way back to it", async () => {
    let reads = 0;
    serve([], (call) => {
      if (call.method === "GET" && call.path === "/api/duos/live") {
        reads += 1;
        return reads === 1 ? refusal(500, "internal", "The co-op games are out of reach.") : { status: 200, body: { matchId: "dm-5" } };
      }
      return undefined;
    });
    render(<LobbyPanel format="coop" />);
    expect(await screen.findByText(WHAT, undefined, SLOW)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(lobbyTestid.liveRetry));
    expect(await screen.findByTestId(lobbyTestid.rejoin, undefined, SLOW)).toHaveAttribute("href", "/duos/dm-5");
    expect(reads).toBe(2);
    expect(screen.queryByText(WHAT)).toBeNull();
    expect(screen.queryByTestId(lobbyTestid.liveRetry)).toBeNull();
  });
});

describe("#6377 create and join refusals worded at draw time", () => {
  it("a failed create refusal follows a later language switch", async () => {
    serve([], (call) =>
      call.method === "POST" && call.path === "/api/lobbies" ? refusal(409, "full", "This lobby is full.") : undefined,
    );
    render(<LobbyPanel format="duel" mode="bo1" />);
    fireEvent.click(screen.getByTestId(lobbyTestid.create));
    expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent("This lobby is full.");
    await setLocale("zh-CN");
    expect(screen.getByTestId(lobbyTestid.error)).toHaveTextContent("这个大厅已满。");
  });

  it("a bad-code join refusal follows a later language switch, length intact", async () => {
    serve();
    render(<LobbyPanel format="coop" />);
    fireEvent.change(screen.getByTestId(lobbyTestid.joinInput), { target: { value: "abc123" } });
    fireEvent.click(screen.getByTestId(lobbyTestid.joinSubmit));
    expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent(
      `A code is ${ROOM_CODE_LENGTH} letters and digits.`,
    );
    await setLocale("zh-CN");
    expect(screen.getByTestId(lobbyTestid.error)).toHaveTextContent(`代码是 ${ROOM_CODE_LENGTH} 位字母和数字。`);
  });
});

describe("R3730006 the panel's alert describes the last thing sent", () => {
  const shapeAlert = `A code is ${ROOM_CODE_LENGTH} letters and digits.`;

  it("R3730000 R3730006 a refused create's alert goes when the join code is typed, with no new create sent", async () => {
    const server = serve([], (call) =>
      call.method === "POST" && call.path === "/api/lobbies" ? refusal(409, "full", "This lobby is full.") : undefined,
    );
    render(<LobbyPanel format="duel" mode="bo1" />);
    fireEvent.click(screen.getByTestId(lobbyTestid.create));
    expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent("This lobby is full.");
    fireEvent.change(screen.getByTestId(lobbyTestid.joinInput), { target: { value: "k" } });
    expect(screen.queryByTestId(lobbyTestid.error)).toBeNull();
    expect(server.to("POST", "/api/lobbies")).toHaveLength(1);
  });

  it("R3730000 R3730006 a bad-shape join message goes as the code is edited", async () => {
    serve();
    render(<LobbyPanel format="duel" mode="bo1" />);
    fireEvent.change(screen.getByTestId(lobbyTestid.joinInput), { target: { value: "k7q" } });
    fireEvent.click(screen.getByTestId(lobbyTestid.joinSubmit));
    expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent(shapeAlert);
    fireEvent.change(screen.getByTestId(lobbyTestid.joinInput), { target: { value: "k7q2" } });
    expect(screen.queryByTestId(lobbyTestid.error)).toBeNull();
    expect(window.location.pathname).toBe("/play");
  });

  it("R3730000 R3730006 submitting a bad code again shows the fresh message, once", async () => {
    serve();
    render(<LobbyPanel format="duel" mode="bo1" />);
    fireEvent.change(screen.getByTestId(lobbyTestid.joinInput), { target: { value: "k7q" } });
    fireEvent.click(screen.getByTestId(lobbyTestid.joinSubmit));
    expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent(shapeAlert);
    fireEvent.change(screen.getByTestId(lobbyTestid.joinInput), { target: { value: "k7q2" } });
    expect(screen.queryByTestId(lobbyTestid.error)).toBeNull();
    fireEvent.click(screen.getByTestId(lobbyTestid.joinSubmit));
    expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent(shapeAlert);
    fireEvent.click(screen.getByTestId(lobbyTestid.joinSubmit));
    expect(screen.getAllByTestId(lobbyTestid.error)).toHaveLength(1);
    expect(window.location.pathname).toBe("/play");
  });
});
