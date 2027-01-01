// A custom lobby's screen against a stubbed server: every action a host has and a guest has, and a visitor's.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { DEVICE_KEY_PREFIX } from "@jackioh/server-config";
import { forgetInvites, noteInvite, useInvites } from "../inbox/invites.ts";
import { LOBBY_POLL_MS } from "../lobby/config.ts";
import { lobbyTestid } from "../lobby/testids.ts";
import type { BgLobbySeatView, BgLobbyView } from "../net/battlegrounds.ts";
import { paths } from "../net/navigate.ts";
import { fakeSockets } from "../test/fakeSocket.ts";
import { settle } from "../test/settle.ts";
import { at, refusal, signIn, stubServer, type Reply, type StubServer } from "../test/stubServer.ts";
import { setSocialSocketFactory } from "../together/socialSocket.ts";
import CustomLobby from "./CustomLobby.tsx";
import { bgConstants } from "./content.ts";
import { bgTestid } from "./testids.ts";

const CODE = "K7Q2XM";
const GAME = "0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10";
const SLOW = { timeout: 4000 };
const BASE = `/api/battlegrounds/lobbies/${CODE}`;

const EMPTY: BgLobbySeatView = { ready: false };
const ana = (ready = false): BgLobbySeatView => ({ profileId: "p-ana", username: "Ana", ready });
const bo = (ready = false): BgLobbySeatView => ({ profileId: "p-bo", username: "Bo", ready });
const bot = (strength: number): BgLobbySeatView => ({ bot: strength, ready: false });

function lobby(over: Partial<BgLobbyView> = {}): BgLobbyView {
  return {
    code: CODE,
    link: `/battlegrounds/lobby/${CODE}`,
    seats: [ana(), bo(), bot(3), EMPTY],
    pace: "normal",
    host: 0,
    you: 0,
    started: false,
    gameId: null,
    expiresAt: Date.now() + 900_000,
    ...over,
  };
}

/** Its reads answer `reads` in turn, the last one again; every write is taken, but for what `write` answers. */
function serve(reads: readonly (BgLobbyView | Reply)[], write: (path: string) => Reply | undefined = () => undefined): StubServer {
  let read = 0;
  return stubServer(({ method, path }) => {
    if (method === "GET" && path === BASE) {
      const next = reads[Math.min(read, reads.length - 1)];
      read += 1;
      return next !== undefined && "status" in next ? next : { status: 200, body: next };
    }
    if (method === "POST" && path.startsWith(BASE)) return write(path) ?? { status: 204 };
    if (path === "/api/friends") {
      return {
        status: 200,
        body: { friends: [{ profileId: "p-cy", username: "Cy", status: "online" }], incoming: [], outgoing: [], blocked: [] },
      };
    }
    if (path === "/api/social") return { status: 200, body: { incoming: [], outgoing: [], unread: {} } };
    return undefined;
  });
}

async function show(): Promise<void> {
  render(<CustomLobby code={CODE} token="tok" />);
  await screen.findByTestId(lobbyTestid.code, undefined, SLOW);
}

const bodies = (server: StubServer, verb: string): unknown[] => server.to("POST", `${BASE}/${verb}`).map((call) => call.body);

it("R10421004 a guest reads no friends list, and sends the link themselves", async () => {
  const server = serve([lobby()]);
  render(<CustomLobby code={CODE} token={`${DEVICE_KEY_PREFIX}first`} />);
  await screen.findByTestId(lobbyTestid.code, undefined, SLOW);
  expect(screen.getByText("Send a friend the link or the code to play them here.")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Invite a friend" }));
  expect(screen.getByRole("heading", { name: "Invite" })).toHaveFocus();
  expect(server.to("GET", "/api/friends")).toEqual([]);
});

async function press(testId: string): Promise<void> {
  const button = await screen.findByTestId(testId, undefined, SLOW);
  await waitFor(() => {
    expect(button).toBeEnabled();
  }, SLOW);
  fireEvent.click(button);
}

async function choose(testId: string, value: string): Promise<void> {
  const select = await screen.findByTestId(testId, undefined, SLOW);
  await waitFor(() => {
    expect(select).toBeEnabled();
  }, SLOW);
  fireEvent.change(select, { target: { value } });
}

beforeEach(() => {
  signIn("tok");
  at(paths.battlegroundsLobby(CODE));
  setSocialSocketFactory(fakeSockets().factory);
});

afterEach(() => {
  cleanup();
  setSocialSocketFactory(null);
  vi.useRealTimers();
  vi.unstubAllGlobals();
  window.localStorage.clear();
  window.sessionStorage.clear();
  at("/");
});

describe("a host", () => {
  it("sets the seats and the shop time, and seats, tunes and removes bots", async () => {
    const server = serve([lobby()]);
    await show();
    const { seatsMin, seatsMax, botStrengths } = bgConstants();
    const seats = screen.getByTestId(bgTestid.lobbySeats);
    expect(within(seats).getAllByRole("option").map((option) => option.textContent)).toEqual(
      Array.from({ length: seatsMax - seatsMin + 1 }, (_, index) => String(seatsMin + index)),
    );
    await choose(bgTestid.lobbySeats, "8");
    await choose(bgTestid.lobbyPace, "slow");
    await waitFor(() => {
      expect(bodies(server, "settings")).toEqual([{ seats: 8 }, { pace: "slow" }]);
    }, SLOW);

    const strength = screen.getByTestId(bgTestid.lobbyBot(2));
    expect(within(strength).getAllByRole("option")).toHaveLength(botStrengths);
    await choose(bgTestid.lobbyBot(2), "5");
    await press(bgTestid.lobbyRemove(2));
    await press(bgTestid.lobbyAddBot(3));
    await waitFor(() => {
      expect(bodies(server, "bot")).toEqual([
        { seat: 2, strength: 5 },
        { seat: 2, strength: null },
        { seat: 3, strength: 3 },
      ]);
    }, SLOW);
  });

  it("moves and removes a person, invites a friend, and fills what is empty with bots", async () => {
    const server = serve([lobby({ seats: [ana(), bo(), EMPTY, EMPTY] })]);
    await show();
    await choose(bgTestid.lobbyMove(1), "3");
    await press(bgTestid.lobbyRemove(1));
    await press(lobbyTestid.inviteFriend);
    await press(bgTestid.lobbyFill);
    await waitFor(() => {
      expect(bodies(server, "bot")).toHaveLength(2);
    }, SLOW);
    expect(bodies(server, "move")).toEqual([{ profileId: "p-bo", seat: 3 }]);
    expect(bodies(server, "remove")).toEqual([{ profileId: "p-bo" }]);
    expect(bodies(server, "invite")).toEqual([{ profileId: "p-cy" }]);
    expect(bodies(server, "bot")).toEqual([
      { seat: 2, strength: 3 },
      { seat: 3, strength: 3 },
    ]);
    expect(screen.queryByTestId(bgTestid.lobbyRemove(0)), "nobody removes themselves").toBeNull();
  });

  it("starts once every seat is filled and everyone is ready, and goes to the game", async () => {
    let started = false;
    const waiting = lobby({ seats: [ana(true), bo(), bot(3)] });
    serve([waiting]);
    await show();
    expect(screen.getByTestId(bgTestid.lobbyStart)).toBeDisabled();
    cleanup();

    const ready = lobby({ seats: [ana(true), bo(true), bot(3)] });
    const server = stubServer(({ method, path }) => {
      if (method === "GET" && path === BASE) return { status: 200, body: started ? { ...ready, started: true, gameId: GAME } : ready };
      if (path === `${BASE}/start`) {
        started = true;
        return { status: 200, body: { gameId: GAME } };
      }
      return undefined;
    });
    await show();
    await press(bgTestid.lobbyStart);
    await waitFor(() => {
      expect(window.location.pathname).toBe(paths.battlegroundsGame(GAME));
    }, SLOW);
    expect(server.to("POST", `${BASE}/start`)).toHaveLength(1);
  });

  it("reads why the server refused, in its words", async () => {
    serve([lobby({ seats: [ana(true), bot(1)] })], (path) =>
      path.endsWith("/start") ? refusal(409, "conflict", "Bo is playing another game right now.") : undefined,
    );
    await show();
    await press(bgTestid.lobbyStart);
    expect(await screen.findByTestId(bgTestid.lobbyError, undefined, SLOW)).toHaveTextContent("Bo is playing another game right now.");
  });
});

describe("a guest", () => {
  it("reads the settings and the bots as text, and has none of the host's actions", async () => {
    serve([lobby({ you: 1 })]);
    await show();
    expect(screen.getByTestId(bgTestid.lobbySeats)).toHaveTextContent("4");
    expect(screen.getByTestId(bgTestid.lobbyPace)).toHaveTextContent("Normal");
    const seat = screen.getByTestId(bgTestid.lobbySeat(2));
    expect(seat).toHaveTextContent("Bot");
    expect(seat).toHaveTextContent("Strength 3");
    expect(document.querySelectorAll("select")).toHaveLength(0);
    for (const testId of [bgTestid.lobbyRemove(0), bgTestid.lobbyRemove(2), bgTestid.lobbyAddBot(3), bgTestid.lobbyFill, bgTestid.lobbyStart]) {
      expect(screen.queryByTestId(testId), testId).toBeNull();
    }
  });

  it("gets ready, takes it back, invites and leaves", async () => {
    const guest = lobby({ you: 1 });
    const server = serve([guest, lobby({ you: 1, seats: [ana(), bo(true), bot(3), EMPTY] })]);
    await show();
    expect(screen.getByTestId(bgTestid.lobbyReady)).toHaveAttribute("aria-pressed", "false");
    await press(bgTestid.lobbyReady);
    await waitFor(() => {
      expect(screen.getByTestId(bgTestid.lobbyReady)).toHaveAttribute("aria-pressed", "true");
    }, SLOW);
    await press(bgTestid.lobbyReady);
    await press(lobbyTestid.inviteFriend);
    await waitFor(() => {
      expect(bodies(server, "invite")).toEqual([{ profileId: "p-cy" }]);
    }, SLOW);
    expect(bodies(server, "ready")).toEqual([{ ready: true }, { ready: false }]);
    await press(bgTestid.lobbyLeave);
    await waitFor(() => {
      expect(window.location.pathname).toBe(paths.battlegrounds);
    }, SLOW);
    expect(bodies(server, "leave")).toHaveLength(1);
  });

  it("goes to the game the host starts, and is told of being removed or of the lobby closing", async () => {
    vi.useFakeTimers();
    const guest = lobby({ you: 1 });
    const next = async (reads: (BgLobbyView | Reply)[]): Promise<void> => {
      serve(reads);
      render(<CustomLobby code={CODE} token="tok" />);
      await act(() => vi.advanceTimersByTimeAsync(0));
      expect(screen.getByTestId(bgTestid.lobbyReady)).toBeTruthy();
      await act(() => vi.advanceTimersByTimeAsync(LOBBY_POLL_MS + 1));
      await act(settle);
    };
    await next([guest, { ...guest, you: null }]);
    expect(screen.getByTestId(bgTestid.lobbyRemoved)).toBeTruthy();
    cleanup();
    await next([guest, refusal(404, "not_found", "no such lobby")]);
    expect(screen.getByTestId(bgTestid.lobbyClosed)).toBeTruthy();
    cleanup();
    await next([guest, { ...guest, started: true, gameId: GAME }]);
    expect(window.location.pathname).toBe(paths.battlegroundsGame(GAME));
  });
});

describe("anyone with the code", () => {
  function Held(): React.ReactElement {
    return <output data-testid="held">{useInvites().length}</output>;
  }

  it("sees who is in it, joins, and drops the invite that brought them", async () => {
    const visitor = lobby({ you: null });
    let joined = false;
    const server = stubServer(({ method, path }) => {
      if (method === "GET" && path === BASE) return { status: 200, body: joined ? lobby({ seats: [ana(), bo(), bot(3), { profileId: "me", username: "Me", ready: false }], you: 3 }) : visitor };
      if (path === `${BASE}/join`) {
        joined = true;
        return { status: 204 };
      }
      return undefined;
    });
    act(() => {
      noteInvite({ from: { profileId: "p-ana", username: "Ana" }, code: CODE, format: "battlegrounds" });
    });
    render(<Held />);
    await show();
    expect(screen.getByTestId("held")).toHaveTextContent("1");
    expect(screen.queryByTestId(bgTestid.lobbyReady)).toBeNull();
    await press(bgTestid.lobbyJoin);
    expect(await screen.findByTestId(bgTestid.lobbyReady, undefined, SLOW)).toBeTruthy();
    expect(server.to("POST", `${BASE}/join`)).toHaveLength(1);
    await waitFor(() => {
      expect(screen.getByTestId("held")).toHaveTextContent("0");
    }, SLOW);
    act(forgetInvites);
  });

  it("a lobby whose game is on is open to look at, and a player who left it can go back", async () => {
    serve([lobby({ started: true, gameId: GAME, you: 1 })]);
    await show();
    expect(screen.getByTestId(bgTestid.lobbyGame)).toHaveAttribute("href", paths.battlegroundsGame(GAME));
    expect(window.location.pathname, "a player who is out may stay").toBe(paths.battlegroundsLobby(CODE));
    expect(screen.getByTestId(bgTestid.lobbyLeave)).toBeDisabled();
  });
});
