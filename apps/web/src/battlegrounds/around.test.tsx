// What the rest of the app shows of Battlegrounds: the live game's bar, a lobby's invites and links, and a queue that a
// tab with no storage still follows (R9262002).

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { DEVICE_KEY_PREFIX } from "@jackioh/server-config";
import { invitePath } from "../inbox/invites.ts";
import { LobbyInviteToast } from "../lobby/LobbyInviteToast.tsx";
import { lobbyTestid } from "../lobby/testids.ts";
import type { MeResponse } from "../net/api.ts";
import { noteBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import { CASUAL_GAMES_KEY } from "../net/casualGame.ts";
import { keepGuest } from "../net/guest.ts";
import { bannerGameOf, forgetQueued, queueEnded, readQueued, readWaiting, rememberQueued, useQueueFollow } from "../net/liveGame.ts";
import { paths } from "../net/navigate.ts";
import { findRoomLinkInText, keepBattlegroundsLink } from "../net/roomLinkShare.ts";
import { gameBannerTestid } from "../routes/GameBanner.tsx";
import { at, meBody, signIn, stubServer } from "../test/stubServer.ts";
import { parseSocialPush } from "../together/socialSocket.ts";

const { App } = await import("../main.tsx");

const GAME = "0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10";
const CODE = "K7Q2XM";
const SLOW = { timeout: 5000 };

beforeEach(() => {
  noteBattlegroundsOpen(null);
  window.localStorage.clear();
  window.sessionStorage.clear();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  forgetQueued();
  noteBattlegroundsOpen(null);
  window.localStorage.clear();
  window.sessionStorage.clear();
  at("/");
});

describe("the live game bar", () => {
  it("leads back to a game that is still on, and is silent without one", async () => {
    expect(bannerGameOf(meBody())).toBeNull();
    stubServer(({ path }) =>
      path === "/api/auth/me" ? { status: 200, body: meBody({ battlegroundsOpen: true, currentBattlegroundsGameId: GAME }) } : undefined,
    );
    signIn();
    at(paths.shop);
    render(<App />);
    const bar = await screen.findByTestId(gameBannerTestid.live, undefined, SLOW);
    expect(bar).toHaveAttribute("data-kind", "battlegrounds");
    expect(bar).toHaveTextContent("You're in a Battlegrounds game");
    expect(screen.getByTestId(gameBannerTestid.rejoin)).toHaveAttribute("href", paths.battlegroundsGame(GAME));
  });
});

describe("an invite", () => {
  it("says it is to a Battlegrounds lobby and opens that lobby", async () => {
    const push = parseSocialPush(JSON.stringify({ type: "battlegroundsInvite", code: CODE, from: { profileId: "p-ana", username: "Ana" } }));
    expect(push).toEqual({ kind: "lobbyInvite", code: CODE, format: "battlegrounds", from: { profileId: "p-ana", username: "Ana" } });
    expect(parseSocialPush(JSON.stringify({ type: "battlegroundsLobby", code: CODE }))).toEqual({ kind: "battlegroundsLobby", code: CODE });
    if (push?.kind !== "lobbyInvite") throw new Error("no invite");
    const { noteInvite, forgetInvites } = await import("../inbox/invites.ts");
    render(<LobbyInviteToast />);
    act(() => {
      noteInvite(push);
    });
    expect(screen.getByTestId(lobbyTestid.inviteToast)).toHaveTextContent("Ana invites you to a Battlegrounds lobby");
    fireEvent.click(screen.getByTestId(lobbyTestid.inviteOpen));
    expect(window.location.pathname).toBe(paths.battlegroundsLobby(CODE));
    expect(invitePath({ ...push, format: "duel" })).toBe(paths.lobby(CODE));
    act(forgetInvites);
  });
});

describe("a lobby's link", () => {
  it("R9262000 is a link in chat only where the mode is on", () => {
    const text = `join me at ${window.location.origin}${paths.battlegroundsLobby(CODE)} please`;
    for (const open of [null, false]) {
      noteBattlegroundsOpen(open);
      expect(findRoomLinkInText(text, window.location.origin), String(open)).toBeNull();
    }
    noteBattlegroundsOpen(true);
    expect(findRoomLinkInText(text, window.location.origin)).toEqual({ path: paths.battlegroundsLobby(CODE) });
  });

  it("waits through sign-in, then opens the lobby", async () => {
    stubServer(({ path }) => (path === "/api/auth/me" ? { status: 200, body: meBody({ battlegroundsOpen: true }) } : undefined));
    keepBattlegroundsLink(CODE.toLowerCase());
    signIn();
    at(paths.landing);
    render(<App />);
    await waitFor(() => {
      expect(window.location.pathname).toBe(paths.battlegroundsLobby(CODE));
    }, SLOW);
  });
});

function Follow({ read }: { read: () => Promise<MeResponse> }): ReactElement | null {
  useQueueFollow(paths.battlegrounds, read);
  return null;
}

describe("the wait", () => {
  it("goes to the game from the door itself", async () => {
    signIn();
    act(() => {
      rememberQueued("battlegrounds");
    });
    expect(readQueued(), "no queue of the card game's").toBeNull();
    render(<Follow read={() => Promise.resolve(meBody({ battlegroundsQueued: false, currentBattlegroundsGameId: GAME }))} />);
    await waitFor(() => {
      expect(window.location.pathname).toBe(paths.battlegroundsGame(GAME));
    }, SLOW);
    expect(readWaiting()).toBeNull();
    expect(queueEnded()).toBe(false);
  });

  it("R10421004 a guest's Battlegrounds game is not counted as Casual, and a duel is", async () => {
    keepGuest(`${DEVICE_KEY_PREFIX}first`);
    const me = { now: meBody({ currentBattlegroundsGameId: GAME }) };
    stubServer(({ path }) => (path === "/api/auth/me" ? { status: 200, body: me.now } : undefined));
    function Follow(): ReactElement {
      useQueueFollow(paths.shop);
      return <p />;
    }
    for (const [mode, body, counted] of [
      ["battlegrounds", me.now, null],
      ["random", meBody({ currentMatchId: "m-1" }), "m-1"],
    ] as const) {
      me.now = body;
      rememberQueued(mode);
      render(<Follow />);
      await waitFor(() => {
        expect(readWaiting()).toBeNull();
      }, SLOW);
      const kept = window.localStorage.getItem(CASUAL_GAMES_KEY);
      if (counted === null) expect(kept).toBeNull();
      else expect(kept).toContain(counted);
      cleanup();
    }
  });

  it("R9262002 a tab whose storage is blocked still knows that it waits", () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    rememberQueued("battlegrounds");
    expect(readWaiting()).toBe("battlegrounds");
    forgetQueued(true);
    expect(readWaiting()).toBeNull();
    expect(queueEnded()).toBe(true);
  });
});
