// The Battlegrounds socket client: the frames it fills the store with, and what a dropped socket, another tab and each
// close code do in every phase. The connection's own rules are `duos/socket.test.ts`'s, on the same core.

import { describe, expect, it } from "vitest";

import { MATCH_OVER_CLOSE_CODE, SEAT_TAKEN_CLOSE_CODE } from "@jackioh/server-config";
import type { BgPhase, BgView } from "@jackioh/run";

import { DEFAULT_CARD_COSMETICS } from "../cards/cosmetics.ts";
import type { SeatLoadout } from "../cards/loadouts.ts";
import { ACTION_UNCONFIRMED_ERROR, NOT_CONNECTED_ERROR, RECONNECT_DELAYS_MS, type Timers } from "../game/net.ts";
import { fakeSockets, type FakeSocket } from "../test/fakeSocket.ts";
import { must } from "../test/stubServer.ts";
import { battlegroundsSocketUrl, createOnlineGame, parseBattlegroundsFrame, type OnlineGame } from "./online.ts";
import { fightWhere, shopView } from "./test/fixtures.ts";

const GAME = "0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10";
/** What the server closes a game nobody holds with (`crates/server/src/battlegrounds/ws.rs`). */
const NO_SUCH_GAME = 4404;
const NOW = 1_000_000;

type Harness = { game: OnlineGame; sockets: FakeSocket[]; socket: () => FakeSocket; runTimers: () => void };

function harness(): Harness {
  const { factory, sockets } = fakeSockets();
  let waiting: { id: number; run: () => void }[] = [];
  let ids = 0;
  const timers: Timers = {
    setTimeout: (run) => {
      ids += 1;
      waiting.push({ id: ids, run });
      return ids;
    },
    clearTimeout: (id) => {
      waiting = waiting.filter((timer) => timer.id !== id);
    },
  };
  const game = createOnlineGame({
    gameId: GAME,
    baseUrl: "ws://server/ws/battlegrounds",
    token: () => "tok",
    socketFactory: factory,
    timers,
    wake: () => () => undefined,
    random: () => 0,
    now: () => NOW,
  });
  return {
    game,
    sockets,
    socket: () => must(sockets.at(-1), "a socket"),
    runTimers: () => {
      const due = waiting;
      waiting = [];
      for (const timer of due) timer.run();
    },
  };
}

/** A game whose socket is up and has sent `view`. */
function inGame(view: BgView): Harness {
  const h = harness();
  h.game.connect();
  h.socket().open();
  h.socket().deliver({ type: "view", view });
  return h;
}

const actions = (socket: FakeSocket): unknown[] => socket.frames().flatMap((frame) => (frame["type"] === "action" ? [frame["action"]] : []));

const phased = (phase: BgPhase, round = 1): BgView => ({ ...shopView(), phase, round });

describe("the frames", () => {
  it("says the game's id first and nothing in the address", () => {
    const h = harness();
    h.game.connect();
    expect(h.socket().url).toBe("ws://server/ws/battlegrounds");
    expect(battlegroundsSocketUrl("ws://server/ws/match")).toBe("ws://server/ws/battlegrounds");
    h.socket().open();
    expect(h.socket().frames()).toEqual([{ type: "hello", gameId: GAME }]);
    expect(h.game.snapshot()).toMatchObject({ connection: "open", table: null });
  });

  it("R9962001 keeps what each seat wears from before the first view, and adds each card's picks to it", () => {
    const h = harness();
    h.game.connect();
    h.socket().open();
    const plain = { ...DEFAULT_CARD_COSMETICS };
    const seats = [{ ...plain, table: "table-felt" }, plain];
    h.socket().deliver({ type: "loadouts", seats });
    expect(h.game.snapshot().table).toBeNull();
    h.socket().deliver({ type: "view", view: shopView() });
    const told = (): readonly SeatLoadout[] => must(h.game.snapshot().table?.loadouts, "loadouts");
    expect(told()).toEqual([{ seat: seats[0], cards: {} }, { seat: plain, cards: {} }]);

    const [mine, theirs] = told();
    h.socket().deliver({ type: "cardLoadouts", seat: 1, cards: [{ cardId: "core-001", border: "border-bone", foil: "no-such-foil", augments: [] }] });
    expect(told()[1]?.cards).toEqual({ "core-001": { border: "border-bone", foil: DEFAULT_CARD_COSMETICS.foil } });
    expect(told()[0]).toBe(mine);
    expect(told()[1]).not.toBe(theirs);
    h.socket().deliver({ type: "cardLoadouts", seat: 1, cards: [{ cardId: "core-002", border: "border-bone", augments: [] }] });
    expect(Object.keys(must(told()[1], "a seat").cards)).toEqual(["core-001", "core-002"]);
    // A seat the lobby has not, and a view, change nothing.
    const held = told();
    h.socket().deliver({ type: "cardLoadouts", seat: 9, cards: [] });
    h.socket().deliver({ type: "view", view: phased("shop", 2) });
    expect(told()).toBe(held);
    // The next socket says it all again, and no face is drawn anew for it.
    h.socket().deliver({ type: "loadouts", seats });
    told().forEach((seat, index) => {
      expect(seat).toBe(held[index]);
    });
    // A seat that reads as nothing wears the defaults.
    h.socket().deliver({ type: "loadouts", seats: [null, plain] });
    expect(told()[0]?.seat).toEqual(plain);
  });

  it("knows the server's seven and drops any other", () => {
    for (const frame of [{ type: "view", view: {} }, { type: "fight", fight: {} }, { type: "clock", now: 1, deadline: null }, { type: "ack", nonce: "n" }, { type: "error", code: "illegal_action", message: "no" }, { type: "loadouts", seats: [] }, { type: "cardLoadouts", seat: 0, cards: [] }]) {
      expect(parseBattlegroundsFrame(JSON.stringify(frame)), frame.type).toEqual(frame);
    }
    for (const text of ["", "[]", "{", '{"type":"view"}', '{"type":"clock","now":"1","deadline":2}', '{"type":"new"}', '{"type":"loadouts","seats":{}}', '{"type":"cardLoadouts","seat":"p1","cards":[]}']) {
      expect(parseBattlegroundsFrame(text), text).toBeNull();
    }
  });

  it("fills the store: the view, the fight, and a deadline on this device's clock", () => {
    const { view, fight } = fightWhere(() => true);
    const h = inGame(view);
    h.socket().deliver({ type: "fight", fight });
    h.socket().deliver({ type: "clock", now: 500, deadline: 20_500 });
    expect(h.game.snapshot().table).toEqual({ view, fight, deadline: NOW + 20_000, refusal: null, loadouts: null });

    // Another round's fight is not this one's, and a new phase starts with neither.
    h.socket().deliver({ type: "fight", fight: { ...fight, round: fight.round + 1 } });
    expect(h.game.snapshot().table?.fight).toEqual(fight);
    h.socket().deliver({ type: "view", view: { ...view, phase: "shop", round: view.round + 1 } });
    expect(h.game.snapshot().table).toMatchObject({ fight: null, deadline: null });
  });

  it("sends each action with a nonce of its own, and tells a refusal once each time", () => {
    const h = inGame(phased("shop"));
    h.game.act({ type: "refresh", round: 1 });
    h.game.act({ type: "refresh", round: 1 });
    const sent = h.socket().frames().filter((frame) => frame["type"] === "action");
    expect(sent.map((frame) => frame["action"])).toEqual([{ type: "refresh", round: 1 }, { type: "refresh", round: 1 }]);
    expect(new Set(sent.map((frame) => frame["nonce"])).size).toBe(2);

    h.socket().deliver({ type: "error", code: "illegal_action", message: "Not enough gold.", nonce: sent[0]?.["nonce"] });
    const first = h.game.snapshot().table?.refusal;
    expect(first?.text).toBe("Not enough gold.");
    h.socket().deliver({ type: "error", code: "illegal_action", message: "Not enough gold.", nonce: sent[1]?.["nonce"] });
    expect(h.game.snapshot().table?.refusal?.count).toBe((first?.count ?? 0) + 1);
    h.socket().deliver({ type: "ack", nonce: "later" });
    expect(h.game.snapshot().table?.refusal).toBeNull();
  });
});

describe("a seen fight the server refused", () => {
  const { view } = fightWhere(() => true);
  const waiting: BgView = { ...view, own: { ...view.own, ready: false } };
  const seen = { type: "ready", round: view.round, phase: "combat" };
  const refusedWith = (code: string): Harness => {
    const h = inGame(waiting);
    h.game.next();
    h.socket().deliver({ type: "error", code, message: "too many actions; slow down", nonce: h.socket().frames().at(-1)?.["nonce"] });
    expect(actions(h.socket()), "not at once").toEqual([seen]);
    return h;
  };

  it("R9265002 is told again a moment later when it was refused for the rate", () => {
    const h = refusedWith("rate_limited");
    h.runTimers();
    expect(actions(h.socket())).toEqual([seen, seen]);
  });

  it.each([
    ["the server has heard it", "rate_limited", { ...waiting, own: { ...waiting.own, ready: true } }],
    ["the round is over", "rate_limited", { ...waiting, phase: "shop" as const, round: view.round + 1 }],
    ["it was refused for another reason", "illegal_action", waiting],
  ])("is not told again when %s", (_why, code, then) => {
    const h = refusedWith(code);
    h.socket().deliver({ type: "view", view: then });
    h.runTimers();
    expect(actions(h.socket())).toEqual([seen]);
  });
});

describe("a dropped socket", () => {
  it.each(["hero", "shop", "combat", "over"] as const)("comes back to the %s phase with the server's view", (phase) => {
    const view = phased(phase);
    const h = inGame(view);
    h.socket().drop();
    expect(h.game.snapshot()).toMatchObject({ connection: "reconnecting", table: { view } });
    h.runTimers();
    expect(h.sockets).toHaveLength(2);
    h.socket().open();
    expect(h.socket().frames()).toEqual([{ type: "hello", gameId: GAME }]);
    const next = phased(phase === "over" ? "over" : "shop", 4);
    h.socket().deliver({ type: "view", view: next });
    expect(h.game.snapshot()).toMatchObject({ connection: "open", table: { view: next } });
  });

  it("keeps the fight on screen when it comes back in the same combat, and says it was seen on the new socket", () => {
    const { view, fight } = fightWhere(() => true);
    const waiting: BgView = { ...view, own: { ...view.own, ready: false } };
    const seen = { type: "ready", round: view.round, phase: "combat" };
    const h = inGame(waiting);
    h.socket().deliver({ type: "fight", fight });
    h.game.next();
    expect(actions(h.socket())).toEqual([seen]);
    h.socket().deliver({ type: "view", view: waiting });
    expect(actions(h.socket()), "once a socket").toEqual([seen]);

    h.socket().drop();
    h.runTimers();
    h.socket().open();
    h.socket().deliver({ type: "view", view: waiting });
    expect(h.game.snapshot().table?.fight).toEqual(fight);
    expect(actions(h.socket())).toEqual([seen]);
  });

  it("says a fight seen while down on the next socket", () => {
    const { view } = fightWhere(() => true);
    const waiting: BgView = { ...view, own: { ...view.own, ready: false } };
    const h = inGame(waiting);
    h.socket().drop();
    h.game.next();
    expect(h.game.snapshot().table?.refusal, "nothing was asked of a player").toBeNull();
    h.runTimers();
    h.socket().open();
    h.socket().deliver({ type: "view", view: waiting });
    expect(actions(h.socket())).toEqual([{ type: "ready", round: view.round, phase: "combat" }]);
  });

  it("says that an unanswered action may be lost, and that one pressed while down was not sent", () => {
    const h = inGame(phased("shop"));
    h.game.act({ type: "refresh", round: 1 });
    h.socket().drop();
    expect(h.game.snapshot().table?.refusal?.text).toBe(ACTION_UNCONFIRMED_ERROR);

    const other = inGame(phased("shop"));
    other.socket().drop();
    other.game.act({ type: "refresh", round: 1 });
    expect(other.game.snapshot().table?.refusal?.text).toBe(NOT_CONNECTED_ERROR);
    expect(RECONNECT_DELAYS_MS.length).toBeGreaterThan(1);
  });

  it("R9862000 a move pressed while down after a refused one is a new refusal, since the shop may have put the first away", () => {
    const h = inGame(phased("shop"));
    h.game.act({ type: "refresh", round: 1 });
    h.socket().deliver({ type: "error", code: "illegal_action", message: "Not enough gold.", nonce: h.socket().frames().at(-1)?.["nonce"] });
    const first = must(h.game.snapshot().table?.refusal, "the refused move");
    h.socket().drop();
    expect(h.game.snapshot().table?.refusal, "a drop says nothing new").toBe(first);
    h.game.act({ type: "refresh", round: 1 });
    expect(h.game.snapshot().table?.refusal).toEqual({ text: NOT_CONNECTED_ERROR, count: first.count + 1 });
  });
});

describe("a socket the server closes for good", () => {
  it("another tab takes the seat, and Play here takes it back", () => {
    const h = inGame(phased("shop"));
    h.socket().drop(SEAT_TAKEN_CLOSE_CODE);
    h.runTimers();
    expect(h.sockets, "it does not fight for the seat").toHaveLength(1);
    expect(h.game.snapshot().connection).toBe("elsewhere");
    h.game.connect();
    h.socket().open();
    h.socket().deliver({ type: "view", view: phased("shop", 2) });
    expect(h.game.snapshot()).toMatchObject({ connection: "open", table: { view: { round: 2 } } });
  });

  it.each([
    [NO_SUCH_GAME, "refused"],
    [MATCH_OVER_CLOSE_CODE, "closed"],
  ] as const)("%s is final", (code, connection) => {
    const h = inGame(phased("over"));
    h.socket().drop(code);
    h.runTimers();
    expect(h.sockets).toHaveLength(1);
    expect(h.game.snapshot().connection).toBe(connection);
  });
});
