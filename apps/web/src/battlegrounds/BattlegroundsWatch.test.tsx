// R9939001: `/watch/:id?…&battlegrounds=1`, a friend's game: the board, the way round and out, and how it ends.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { SEAT_TAKEN_CLOSE_CODE, SPECTATE_DELAY_MS } from "@jackioh/server-config";
import type { BgView } from "@jackioh/run";

import { pickIdOf } from "../cards/lookOf.ts";
import { MS_PER_SECOND } from "../game/clockConstants.ts";
import { paths } from "../net/navigate.ts";
import { FakeSocket } from "../test/fakeSocket.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { at, must, signIn } from "../test/stubServer.ts";
import { watchTestid } from "../together/testids.ts";
import { watchBattlegroundsOf, watchCoopOf, watchFriendOf, watchLink } from "../together/watchLink.ts";
import BattlegroundsWatch from "./BattlegroundsWatch.tsx";
import { bgContent } from "./content.ts";
import { devLoadouts } from "./devLoadouts.ts";
import { card, playedLobby, seenBy, shopView } from "./test/fixtures.ts";
import { bgTestid } from "./testids.ts";

const GAME = "0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10";
const FRIEND = "7c1f0a52-93ab-4c0e-8d55-1b2e3f4a5b6c";
const REFUSED = 4403;

let sockets: FakeSocket[] = [];
class StubSocket extends FakeSocket {
  constructor(url: string, protocols?: string[]) {
    super(url, protocols);
    sockets.push(this);
  }
}
const socket = (): FakeSocket => must(sockets.at(-1), "a socket");

function watch(view: BgView | null): void {
  render(<BattlegroundsWatch gameId={GAME} friendId={FRIEND} token="tok" />);
  act(() => {
    socket().open();
    if (view !== null) socket().deliver({ type: "watch", view });
  });
}

const theirs = (seat: number): BgView => ({ ...shopView(), seat });

beforeEach(() => {
  sockets = [];
  vi.stubGlobal("WebSocket", StubSocket);
  signIn("tok");
  at(watchLink(GAME, FRIEND, { battlegrounds: true }));
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  window.localStorage.clear();
  window.sessionStorage.clear();
  at("/");
});

describe("R9939001 a friend's Battlegrounds game", () => {
  it("R9939001 its link says which game it is", () => {
    const { search } = window.location;
    expect([watchFriendOf(search), watchBattlegroundsOf(search), watchCoopOf(search)]).toEqual([FRIEND, true, false]);
    expect(watchBattlegroundsOf("?friend=f&coop=1")).toBe(false);
  });

  it("R9939001 opens on the friend's side with their name, asks for others, and leaves for Friends", () => {
    watch(theirs(2));
    expect(new URL(socket().url).pathname).toBe("/ws/watch");
    expect(screen.getByTestId(bgTestid.watchedShop)).toBeInTheDocument();
    expect(screen.getByTestId(bgTestid.watchName)).toHaveTextContent("Watching Player 3");
    const panel = screen.getByTestId(bgTestid.watchPanel);
    expect(panel).toHaveTextContent("5 s behind");
    expect(panel).not.toHaveTextContent(/Place/);
    expect(screen.getByTestId(bgTestid.standings)).not.toHaveTextContent("You");

    fireEvent.click(screen.getByTestId(bgTestid.watchNext));
    expect(socket().frames().at(-1)).toEqual({ type: "watch", turn: "next" });
    act(() => socket().deliver({ type: "watch", view: theirs(3) }));
    expect(screen.getByTestId(bgTestid.watchName)).toHaveTextContent("Watching Player 4");

    expect(screen.queryByTestId(bgTestid.again)).toBeNull();
    fireEvent.click(screen.getByTestId(bgTestid.leave));
    expect(window.location.pathname).toBe(paths.together);
    expect(socket().frames().some((frame) => frame["type"] === "action")).toBe(false);
  });

  it("#10475 the loading line and the badge read the shared delay, in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      watch(null);
      const seconds = arabicDigits(Math.round(SPECTATE_DELAY_MS / MS_PER_SECOND));
      expect(screen.getByTestId(watchTestid.waiting)).toHaveTextContent(
        `What you watch runs ${seconds} seconds behind the game.`,
      );
      act(() => {
        socket().deliver({ type: "watch", view: theirs(2) });
      });
      expect(screen.queryByTestId(watchTestid.waiting)).toBeNull();
      expect(screen.getByTestId(bgTestid.watchPanel)).toHaveTextContent(`${seconds} s behind`);
    } finally {
      restore();
    }
  });

  it("R9962002 wears what the watched player does, a whole card framed under its full art", () => {
    const held = card("bg-felinor-flagbearer");
    const loadouts = devLoadouts(8);
    const cardId = pickIdOf(must(bgContent().units["bg-felinor-flagbearer"], "the card").def);
    watch(null);
    act(() => {
      socket().deliver({ type: "loadouts", seats: loadouts.map(({ seat }) => seat) });
      socket().deliver({ type: "watch", view: { ...shopView({ hand: [held] }), seat: 0 } });
      socket().deliver({ type: "cardLoadouts", seat: 0, cards: [{ cardId, border: "border-filigree", fullArt: "version-full-art" }] });
    });
    const face = must(screen.getByTestId(bgTestid.card(held.uid)).querySelector<HTMLElement>(".cf"), "a face");
    expect([face.dataset["frame"], face.dataset["version"], face.dataset["fullArt"]]).toEqual(["border-filigree", "version-full-art", undefined]);
    expect(document.querySelector<HTMLElement>(".bg-mat")?.dataset["table"]).toBe(must(loadouts[0], "a seat").seat.table);
  });

  it("R9939001 the end shows everyone's places, none of them the viewer's", () => {
    watch(theirs(2));
    act(() => socket().deliver({ type: "watch", view: seenBy(playedLobby().over, 2) }));
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Final places");
    expect(screen.getByTestId(bgTestid.placed(2))).toHaveTextContent("Player 3");
    expect(screen.getByTestId(bgTestid.places)).not.toHaveTextContent(/\bYou\b/);
    fireEvent.click(screen.getByTestId(bgTestid.leave));
    expect(window.location.pathname).toBe(paths.together);
  });

  it("R9939001 a refusal says so, at the hello or once the friendship ends", () => {
    for (const view of [null, theirs(2)]) {
      watch(view);
      act(() => {
        socket().deliver({ type: "error", code: "forbidden", message: "you may not watch this match" });
        socket().drop(REFUSED);
      });
      expect(screen.getByTestId(watchTestid.refused)).toHaveTextContent("You can't watch this game.");
      expect(screen.queryByTestId(bgTestid.spectator)).toBeNull();
      cleanup();
    }
  });

  it("R9939001 another tab takes the watch, and Watch here brings it back", () => {
    watch(theirs(2));
    act(() => socket().drop(SEAT_TAKEN_CLOSE_CODE));
    expect(screen.getByTestId(watchTestid.elsewhere)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(watchTestid.reconnect));
    expect(sockets).toHaveLength(2);
  });
});
