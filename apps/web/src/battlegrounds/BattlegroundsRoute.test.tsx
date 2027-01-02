// `/battlegrounds/game/:id`: the screens over the socket, the ways out, and the end of a ranked and of a lobby's game.

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";

import { MATCH_OVER_CLOSE_CODE, SEAT_TAKEN_CLOSE_CODE } from "@jackioh/server-config";
import type { BgView } from "@jackioh/run";

import type { BgOwnGame } from "../net/battlegrounds.ts";
import { noteGuestPlay } from "../net/guestPlay.ts";
import { noteBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import { currentTitleFor } from "../net/head.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { forgetQueued, readWaiting } from "../net/liveGame.ts";
import { navigate, paths } from "../net/navigate.ts";
import { readBattlegroundsGames, unsaved } from "../stats/battlegroundsTally.ts";
import { FakeSocket } from "../test/fakeSocket.ts";
import { at, must, refusal, signIn, stubServer, type Reply, type StubServer } from "../test/stubServer.ts";
import BattlegroundsRoute from "./BattlegroundsRoute.tsx";
import { END_READ_ATTEMPTS, END_RETRY_MS } from "./config.ts";
import { bgContent } from "./content.ts";
import { card, fightWhere, heroView, playedLobby, seenBy, shopView } from "./test/fixtures.ts";
import { bgTestid } from "./testids.ts";

const GAME = "0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10";
const SLOW = { timeout: 4000 };

let sockets: FakeSocket[] = [];
class StubSocket extends FakeSocket {
  constructor(url: string, protocols?: string[]) {
    super(url, protocols);
    sockets.push(this);
  }
}
const socket = (): FakeSocket => must(sockets.at(-1), "a socket");

function serve(own: BgOwnGame | null, lobby: string | null = null): StubServer {
  return stubServer(({ method, path }) => {
    if (path === `/api/battlegrounds/games/${GAME}` && own !== null) return { status: 200, body: own };
    if (path === "/api/battlegrounds/lobbies") return { status: 200, body: { lobby } };
    if (path === "/api/battlegrounds/queue" && method === "POST") return { status: 200, body: { matched: false, gameId: null } };
    return undefined;
  });
}

function show(): void {
  render(<BattlegroundsRoute gameId={GAME} token="tok" />);
}

/** Up, with `view` as the server's. */
function play(view: BgView): void {
  show();
  deliver(view);
}

function deliver(view: BgView): void {
  act(() => {
    if (socket().readyState === 0) socket().open();
    socket().deliver({ type: "view", view });
  });
}

const RATED: BgOwnGame = { ranked: true, over: true, place: 3, seats: 8, rating: { before: 1000, after: 1013 } };

beforeEach(() => {
  sockets = [];
  vi.stubGlobal("WebSocket", StubSocket);
  signIn("tok");
  at(paths.battlegroundsGame(GAME));
  serve(null);
  // The mode is open in these tests, so the screen's own title names it (R9249050).
  noteBattlegroundsOpen(true);
});

afterEach(() => {
  cleanup();
  forgetQueued();
  vi.unstubAllGlobals();
  noteBattlegroundsOpen(null);
  window.localStorage.clear();
  window.sessionStorage.clear();
  unsaved.games = 0;
  noteGuestPlay(null);
  at("/");
});

describe("a live game", () => {
  it("draws the server's view and sends what a screen asks", () => {
    show();
    expect(screen.getByTestId(bgTestid.connecting)).toBeTruthy();
    deliver(shopView());
    fireEvent.click(screen.getByTestId(bgTestid.refresh));
    expect(socket().frames().at(-1)).toMatchObject({ type: "action", action: { type: "refresh", round: 1 } });
  });

  it.each(["hero", "shop", "combat"] as const)("a dropped socket leaves the %s screen up, and says so until it is back", (phase) => {
    const { view, fight } = fightWhere(() => true);
    const shown: BgView = phase === "combat" ? view : { ...shopView(), phase };
    const drawn = { hero: bgTestid.heroPick, shop: bgTestid.shop, combat: bgTestid.battle }[phase];
    play(shown);
    if (phase === "combat") act(() => socket().deliver({ type: "fight", fight }));
    expect(screen.getByTestId(drawn)).toBeTruthy();
    act(() => socket().drop());
    expect(screen.getByTestId(drawn)).toBeTruthy();
    expect(screen.getByTestId(bgTestid.connection)).toHaveAttribute("data-connection", "reconnecting");
    fireEvent.click(screen.getByTestId(bgTestid.reconnect));
    expect(sockets).toHaveLength(2);
    deliver(shown);
    expect(screen.queryByTestId(bgTestid.connection)).toBeNull();
    expect(screen.getByTestId(drawn)).toBeTruthy();
  });

  it("another tab takes the game, and Play here brings it back", () => {
    play(shopView());
    act(() => socket().drop(SEAT_TAKEN_CLOSE_CODE));
    expect(screen.getByTestId(bgTestid.elsewhere)).toHaveTextContent("another tab");
    fireEvent.click(screen.getByTestId(bgTestid.playHere));
    expect(sockets).toHaveLength(2);
    deliver(shopView());
    expect(screen.getByTestId(bgTestid.shop)).toBeTruthy();
  });

  it("R9262004 the way out asks first: stay, leave, or give up at once", () => {
    play(shopView());
    fireEvent.click(screen.getByTestId(bgTestid.wayOut));
    expect(screen.getByTestId(bgTestid.leaveDialog)).toHaveTextContent("a bot plays your seat until you come back");
    // A question, not a sheet to read: it stays as narrow as any confirm (#10879).
    expect(screen.getByTestId(bgTestid.leaveDialog)).toHaveAttribute("role", "alertdialog");
    expect(screen.getByTestId(bgTestid.leaveDialog)).not.toHaveClass("bg-dialog");
    fireEvent.click(screen.getByTestId(bgTestid.stay));
    expect(screen.queryByTestId(bgTestid.leaveDialog)).toBeNull();
    expect(window.location.pathname).toBe(paths.battlegroundsGame(GAME));

    fireEvent.click(screen.getByTestId(bgTestid.wayOut));
    fireEvent.click(screen.getByTestId(bgTestid.giveUp));
    expect(socket().frames().at(-1)).toMatchObject({ type: "action", action: { type: "concede" } });
    expect(window.location.pathname).toBe(paths.battlegroundsGame(GAME));

    act(() => {
      navigate(paths.landing);
    });
    fireEvent.click(screen.getByTestId(bgTestid.leaveNow));
    expect(window.location.pathname).toBe(paths.landing);
  });
});

describe("the end", () => {
  const over = (): BgView => seenBy(playedLobby().over, 0);

  it("R9262001 a ranked game ends with the rating and its change, and Play again queues", async () => {
    const server = serve(RATED);
    play(over());
    const change = await screen.findByTestId(bgTestid.ratingChange, undefined, SLOW);
    expect(change).toHaveTextContent("Rating 1,013 +13");
    const again = screen.getByTestId(bgTestid.again);
    expect(again).toHaveTextContent("Play again");
    fireEvent.click(again);
    await waitFor(() => {
      expect(window.location.pathname).toBe(paths.battlegrounds);
    }, SLOW);
    expect(server.to("POST", "/api/battlegrounds/queue")).toHaveLength(1);
    expect(readWaiting()).toBe("battlegrounds");
  });

  it("R10421004 Play again after an unranked game queues unranked, while there is such a queue", async () => {
    const own: BgOwnGame = { ranked: false, over: true, place: 1, seats: 8, rating: null };
    let server = serve(own);
    play(over());
    await waitFor(() => {
      expect(server.to("GET", "/api/battlegrounds/lobbies")).toHaveLength(1);
    }, SLOW);
    expect(screen.queryByTestId(bgTestid.again)).toBeNull();
    cleanup();

    noteGuestPlay(true);
    server = serve(own);
    play(over());
    const again = await screen.findByTestId(bgTestid.again, undefined, SLOW);
    expect(again).toHaveTextContent("Play again");
    expect(screen.queryByTestId(bgTestid.ratingChange)).toBeNull();
    fireEvent.click(again);
    await waitFor(() => {
      expect(server.to("POST", "/api/battlegrounds/queue").map((call) => call.body)).toEqual([{ ranked: false }]);
    }, SLOW);
    expect(readWaiting()).toBe("battlegrounds");
  });

  it("a custom lobby's game has no rating and leads back to the lobby", async () => {
    serve({ ranked: false, over: true, place: 1, seats: 8, rating: null }, "K7Q2XM");
    play(over());
    const again = await screen.findByTestId(bgTestid.again, undefined, SLOW);
    expect(again).toHaveTextContent("Back to your lobby K7Q2XM");
    expect(screen.queryByTestId(bgTestid.ratingChange)).toBeNull();
    fireEvent.click(again);
    expect(window.location.pathname).toBe(paths.battlegroundsLobby("K7Q2XM"));
  });

  it("R9262004 a player who is out may stay or leave with no question, their rating still to come", async () => {
    serve({ ranked: true, over: false, place: 7, seats: 8, rating: null });
    const view = shopView();
    play({ ...view, seats: view.seats.map((seat) => (seat.seat === view.seat ? { ...seat, health: 0, place: 7 } : seat)) });
    expect(screen.getByTestId(bgTestid.place)).toHaveTextContent("Place 7 of 8");
    expect(await screen.findByText("Your rating changes once the game is over.", undefined, SLOW)).toBeTruthy();
    fireEvent.click(screen.getByTestId(bgTestid.leave));
    expect(window.location.pathname).toBe(paths.battlegrounds);
  });

  it("R9262001 a game over before the page came back tells its place and rating, and one that is not yours says so", async () => {
    serve(RATED);
    show();
    act(() => socket().drop(MATCH_OVER_CLOSE_CODE));
    expect(await screen.findByTestId(bgTestid.ended, undefined, SLOW)).toHaveTextContent("Place 3 of 8");
    expect(screen.getByTestId(bgTestid.ratingChange)).toHaveTextContent("Rating 1,013 +13");
    cleanup();

    serve(null);
    show();
    act(() => socket().drop(4404));
    expect(screen.getByTestId(bgTestid.gone)).toHaveTextContent("This game isn't available.");
    cleanup();

    serve({ ranked: true, over: true, place: null, seats: 8, rating: null });
    show();
    act(() => socket().drop(MATCH_OVER_CLOSE_CODE));
    expect(await screen.findByText("This game was called off. It doesn't count.", undefined, SLOW)).toBeTruthy();
  });
});

describe("watching once out", () => {
  function watch(own: BgOwnGame, lobby: string | null = null): StubServer {
    const server = serve(own, lobby);
    const view = shopView();
    play({ ...view, seats: view.seats.map((seat) => (seat.seat === 0 ? { ...seat, health: 0, place: 7 } : seat)) });
    act(() => socket().deliver({ type: "watch", view: { ...view, seat: 3 } }));
    expect(screen.getByTestId(bgTestid.watchName)).toHaveTextContent("Watching Player 4");
    return server;
  }

  it("R9939000 Play again and Leave work while spectating a ranked game", async () => {
    const own: BgOwnGame = { ranked: true, over: false, place: 7, seats: 8, rating: null };
    const server = watch(own);
    fireEvent.click(screen.getByTestId(bgTestid.watchNext));
    expect(socket().frames().at(-1)).toEqual({ type: "watch", turn: "next" });
    fireEvent.click(await screen.findByTestId(bgTestid.again, undefined, SLOW));
    await waitFor(() => {
      expect(window.location.pathname).toBe(paths.battlegrounds);
    }, SLOW);
    expect(server.to("POST", "/api/battlegrounds/queue")).toHaveLength(1);
    cleanup();

    at(paths.battlegroundsGame(GAME));
    watch(own);
    fireEvent.click(screen.getByTestId(bgTestid.leave));
    expect(window.location.pathname).toBe(paths.battlegrounds);
    expect(screen.queryByTestId(bgTestid.leaveDialog)).toBeNull();
    expect(socket().frames().some((frame) => frame["type"] === "action")).toBe(false);
  });

  it("R9939000 Play again leads a custom lobby's player back to it while the game goes on", async () => {
    watch({ ranked: false, over: false, place: 7, seats: 8, rating: null }, "K7Q2XM");
    const again = await screen.findByTestId(bgTestid.again, undefined, SLOW);
    expect(again).toHaveTextContent("Back to your lobby K7Q2XM");
    fireEvent.click(again);
    expect(window.location.pathname).toBe(paths.battlegroundsLobby("K7Q2XM"));
  });

  it("R9939000 another tab takes the watch, and Play here brings it back", () => {
    watch({ ranked: true, over: false, place: 7, seats: 8, rating: null });
    act(() => socket().drop(SEAT_TAKEN_CLOSE_CODE));
    expect(screen.queryByTestId(bgTestid.spectator)).toBeNull();
    fireEvent.click(screen.getByTestId(bgTestid.playHere));
    expect(sockets).toHaveLength(2);
  });
});

describe("the end's read stops", () => {
  /** How often an open end screen has asked, long after every try was due. */
  async function asked(answer: Reply): Promise<number> {
    vi.useFakeTimers();
    try {
      const server = stubServer(({ path }) => (path === `/api/battlegrounds/games/${GAME}` ? answer : undefined));
      play(seenBy(playedLobby().over, 0));
      await act(() => vi.advanceTimersByTimeAsync(END_RETRY_MS * END_READ_ATTEMPTS * 3));
      expect(screen.getByTestId(bgTestid.places)).toBeTruthy();
      return server.to("GET", `/api/battlegrounds/games/${GAME}`).length;
    } finally {
      vi.useRealTimers();
    }
  }

  it.each([401, 403, 404])("R9262001 a %i is asked once: closing the mode over a live game answers so for good", async (status) => {
    expect(await asked(refusal(status, "refused", "No."))).toBe(1);
  });

  it("R9262001 a server that fails, or never rates the game, is asked a counted number of times", async () => {
    expect(await asked({ status: 503 })).toBe(END_READ_ATTEMPTS);
    cleanup();
    expect(await asked({ status: 200, body: { ranked: true, over: false, place: 3, seats: 8, rating: null } })).toBe(END_READ_ATTEMPTS);
  });
});

/** Every element's text and attributes, for a reader who opens the page's source. */
const source = (): string => {
  const clone = document.documentElement.cloneNode(true) as HTMLElement;
  clone.querySelectorAll("style").forEach((element) => element.remove());
  return clone.outerHTML;
};

describe("BG1 nothing in ranked says which seats are bots", () => {
  it("R9262003 no screen of a ranked game names a bot, in its words or its markup", async () => {
    serve(RATED);
    const fought = fightWhere(() => true);
    const out = shopView();
    const views: [string, BgView][] = [
      ["the hero pick", { ...shopView(), phase: "hero", round: 0 }],
      ["the shop", shopView()],
      ["the fight", fought.view],
      ["out", { ...out, seats: out.seats.map((seat) => (seat.seat === 0 ? { ...seat, place: 8 } : seat)) }],
      ["the end", seenBy(playedLobby().over, 0)],
    ];
    show();
    for (const [name, view] of views) {
      expect(view.seats.filter((seat) => "bot" in seat), name).toEqual([]);
      deliver(view);
      if (view.phase === "combat") act(() => socket().deliver({ type: "fight", fight: fought.fight }));
      if (view.phase === "over") await screen.findByTestId(bgTestid.ratingChange, undefined, SLOW);
      expect(source(), name).not.toMatch(/\b(bot|bots|computer|automated|strength)\b/i);
    }
  });

  it("R9258002 a custom lobby's bot says it is one in the standings and at the end", async () => {
    serve({ ranked: false, over: true, place: 1, seats: 8, rating: null });
    const marked = (view: BgView): BgView => ({ ...view, seats: view.seats.map((seat) => (seat.seat === 2 ? { ...seat, bot: true } : seat)) });
    play(marked(shopView()));
    expect(screen.getByTestId(bgTestid.standing(2))).toHaveTextContent("Bot");
    expect(screen.getByTestId(bgTestid.standing(3))).not.toHaveTextContent("Bot");
    deliver(marked(seenBy(playedLobby().over, 0)));
    expect(screen.getByTestId(bgTestid.placed(2))).toHaveTextContent("Bot");
    expect(screen.getByTestId(bgTestid.placed(3))).not.toHaveTextContent("Bot");
  });

  it("style text is stripped entirely", () => {
    const element = document.createElement("style");
    element.textContent = "x</style>zxqMarker<style>z";
    document.head.appendChild(element);
    try {
      expect(source()).not.toContain("zxqMarker");
      expect(source().toLowerCase()).not.toContain("<style");
    } finally {
      element.remove();
    }
  });
});

describe("R9961000 the device counts the games the viewer finishes", () => {
  /** `view` with the viewer's seat placed at `place`, as when they are out. */
  const placed = (view: BgView, place: number): BgView => ({
    ...view,
    seats: view.seats.map((seat) => (seat.seat === view.seat ? { ...seat, health: 0, place } : seat)),
  });
  const over = (): BgView => seenBy(playedLobby().over, 0);

  it("R9961000 a finished game counts once, a reload of its final screen included", () => {
    serve(RATED);
    play(shopView());
    expect(readBattlegroundsGames()).toBe(0);
    deliver(over());
    expect(readBattlegroundsGames()).toBe(1);
    deliver(over());
    cleanup();
    // The reload: a new mount whose first view is the final screen.
    play(over());
    expect(readBattlegroundsGames()).toBe(1);
  });

  it("R9961000 a final screen this device never saw live counts nothing", () => {
    serve(RATED);
    play(over());
    expect(readBattlegroundsGames()).toBe(0);
  });

  it("R9961000 a player who is out counts before the game is over, and not again when it ends", () => {
    serve({ ...RATED, over: false });
    play(shopView());
    deliver(placed(shopView(), 7));
    expect(readBattlegroundsGames()).toBe(1);
    deliver(over());
    expect(readBattlegroundsGames()).toBe(1);
  });

  it("R9961000 a game that ended while its board was closed counts when it is next opened, and one called off never does", async () => {
    play(shopView());
    cleanup();
    serve({ ranked: true, over: true, place: null, seats: 8, rating: null });
    show();
    act(() => socket().drop(MATCH_OVER_CLOSE_CODE));
    expect(await screen.findByText("This game was called off. It doesn't count.", undefined, SLOW)).toBeTruthy();
    expect(readBattlegroundsGames()).toBe(0);
    cleanup();

    serve(RATED);
    show();
    act(() => socket().drop(MATCH_OVER_CLOSE_CODE));
    expect(await screen.findByTestId(bgTestid.ended, undefined, SLOW)).toBeTruthy();
    expect(readBattlegroundsGames()).toBe(1);
  });
});

describe("#10688 the tab says Your turn while the game waits on the viewer", () => {
  const STEVEN = "bg-spikey-steven";
  /** A shop view with an open augment offer and an open find on top of it. */
  const offered = (): BgView => {
    const names = Object.keys(bgContent().augments).slice(0, 3);
    return shopView({
      offer: { options: names, swapped: [false, false, false], swappable: [true, true, true] },
      finds: [{ options: [card(STEVEN)] }],
    });
  };
  /** `view` with the viewer's seat placed, as when they are out. */
  const placed = (view: BgView): BgView => ({
    ...view,
    seats: view.seats.map((seat) => (seat.seat === view.seat ? { ...seat, health: 0, place: 7 } : seat)),
  });

  it("puts Your turn in the tab while the shop waits on the viewer, and the screen title again once Ready", () => {
    const shop = shopView();
    expect(shop.own.ready).toBe(false);
    play(shop);
    expect(screen.getByTestId(bgTestid.shop)).toBeTruthy();
    expect(document.title).toBe("Your turn · JackiOh");
    deliver({ ...shop, own: { ...shop.own, ready: true } });
    expect(document.title).toBe("Battlegrounds · JackiOh");
  });

  it("keeps no override in combat, while out or watching, or on the end screen", () => {
    const fought = fightWhere(() => true);
    expect(fought.view.own.ready).toBe(false);
    show();
    deliver(fought.view);
    act(() => socket().deliver({ type: "fight", fight: fought.fight }));
    expect(document.title).toBe("Battlegrounds · JackiOh");
    cleanup();

    serve({ ranked: true, over: false, place: 7, seats: 8, rating: null });
    play(placed(shopView()));
    expect(document.title).toBe("Battlegrounds · JackiOh");
    cleanup();

    serve({ ranked: true, over: false, place: 7, seats: 8, rating: null });
    const view = shopView();
    play(placed(view));
    act(() => socket().deliver({ type: "watch", view: { ...view, seat: 3 } }));
    expect(document.title).toBe("Battlegrounds · JackiOh");
    cleanup();

    serve(RATED);
    play(seenBy(playedLobby().over, 0));
    expect(document.title).toBe("Battlegrounds · JackiOh");
  });

  it("treats the hero pick and an open augment offer like the shop, and never fires for a viewer who is out", () => {
    const hero = heroView();
    expect(hero.phase).toBe("hero");
    expect(hero.seats[hero.seat]?.hero).toBeUndefined();
    expect(hero.own.ready).toBe(false);
    play(hero);
    expect(screen.getByTestId(bgTestid.heroPick)).toBeTruthy();
    expect(document.title).toBe("Your turn · JackiOh");
    cleanup();

    serve({ ranked: true, over: false, place: 7, seats: 8, rating: null });
    const offer = offered();
    play(offer);
    expect(document.title).toBe("Your turn · JackiOh");
    deliver(placed(offer));
    expect(document.title).toBe("Battlegrounds · JackiOh");
  });

  it("#6765 keeps Your turn in the tab, in the new language, across a language switch the shell rewrites the title on", async () => {
    onTestFinished(() => {
      resetLocaleForTests();
    });
    play(shopView());
    expect(document.title).toBe("Your turn · JackiOh");
    // The shell's `useDocumentHead` writes `currentTitleFor(path)` after the board's effects on a switch.
    await act(async () => {
      await setLocale("zh-CN");
    });
    act(() => {
      document.title = currentTitleFor(paths.battlegroundsGame(GAME));
    });
    expect(document.title).toBe("你的回合 · JackiOh");
    await act(async () => {
      await setLocale("en");
    });
    act(() => {
      document.title = currentTitleFor(paths.battlegroundsGame(GAME));
    });
    expect(document.title).toBe("Your turn · JackiOh");
  });
});
