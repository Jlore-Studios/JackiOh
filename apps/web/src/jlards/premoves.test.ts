// The queue of premoves on its own (docs/jlore-jlards.md JJ9): what may still be queued, what it leaves to spend, and
// how it runs, stops and says why.

import { beforeEach, describe, expect, it } from "vitest";

import type { ActionBody, GameEvent, PlayerView } from "@jackioh/shared";

import { testid } from "../game/contract.ts";
import { ACTION_UNCONFIRMED_ERROR } from "../game/net.ts";
import { card, fullBoardView, jlardsPile, jlardsSide, jlardsView, pendingFor, resetIds, unit } from "../test/fixtures.ts";
import {
  NO_PREMOVES,
  isShort,
  leftOf,
  marksOf,
  narrow,
  queueMove,
  stepQueue,
  takeBack,
  withLeft,
  withoutShortGlow,
  type Premove,
  type PremoveQueue,
} from "./premoves.ts";
import { premoveLabel } from "./premoveWords.ts";
import { jlardsTestid } from "./testids.ts";

beforeEach(resetIds);

const TIX = "jlorejlards-005";
const COPPER = "jlorejlards-001";
const TURN = 10;

const play = (instanceId: string, lane: 1 | 2 | 3 = 1): Extract<Premove, { type: "play" }> => ({ type: "play", instanceId, zone: { row: "units", lane } });
const attack = (attackerId: string, targetId = "e1"): Premove => ({ type: "attack", attackerId, targetId });
const buy = (pile: string): Premove => ({ type: "buy", pile });
const END: Premove = { type: "endTurn" };

/** The other player's turn, with two cards in hand, two units out, 3 mana and 1 Buy for the turn after it. */
function theirTurn(over: Partial<PlayerView> = {}): PlayerView {
  const view = fullBoardView({
    turn: TURN,
    active: "p2",
    jlards: jlardsView({
      you: jlardsSide({ buys: 1, prophet: 4 }),
      piles: [jlardsPile(COPPER, "resource", 0), jlardsPile(TIX, "valor", 1, { left: 1 }), jlardsPile("jlorejlards-012", "prophet", 4)],
    }),
    ...over,
  });
  return {
    ...view,
    you: {
      ...view.you,
      hand: [card({ instanceId: "h1", cost: 2 }), card({ instanceId: "h2", cost: 3 })],
      units: [unit("p1", { instanceId: "u1" }), unit("p1", { instanceId: "u2", attacks: { left: 2, of: 2 } }), null, null, null],
      mana: { current: 3, max: 3 },
    },
  };
}

/** The view after one more event, `over` it. */
let seq = 0;
function after(view: PlayerView, over: Partial<PlayerView> = {}): PlayerView {
  seq += 1;
  const event: GameEvent = { type: "manaChanged", player: "p1", current: seq, max: 0 };
  return { ...view, ...over, events: [...view.events, event] };
}

const mine = (over: Partial<PlayerView> = {}): PlayerView => theirTurn({ turn: TURN + 1, active: "p1", phase: "main", pending: null, ...over });

function queued(...bodies: Premove[]): PremoveQueue {
  return bodies.reduce((queue, body, at) => queueMove(queue, { body, label: `move ${String(at + 1)}` }, TURN), NO_PREMOVES);
}

const step = (queue: PremoveQueue, view: PlayerView, over: { ready?: boolean; error?: string | null } = {}) => stepQueue(queue, { view, ready: true, error: null, ...over });

describe("JJ9 what may still be queued", () => {
  const view = theirTurn();
  const left = (offered: readonly ActionBody[], ...moves: Premove[]): readonly ActionBody[] => narrow(view, offered, moves);

  it("JJ9 is the engine's list while nothing is queued", () => {
    const offered = [play("h1"), END];
    expect(narrow(view, offered, [])).toBe(offered);
  });

  it("JJ9 loses the card played and the lane it takes", () => {
    const offered = [play("h1", 1), play("h1", 2), play("h2", 1), play("h2", 2), END];
    expect(left(offered, play("h1", 1))).toEqual([play("h2", 2), END]);
  });

  it("JJ9 loses the units a play Tributes, and what they would do", () => {
    const tribute: Premove = { ...play("h1", 3), tributes: ["u1"] };
    expect(left([attack("u1"), attack("u2"), { ...play("h2", 2), tributes: ["u1"] }], tribute)).toEqual([attack("u2")]);
  });

  it("JJ9 loses an attacker once its attacks for the turn are queued, and its switch with the first", () => {
    const flip: Premove = { type: "switchPosition", instanceId: "u2" };
    const offered = [attack("u1"), attack("u2"), flip];
    expect(left(offered, attack("u1"))).toEqual([attack("u2"), flip]);
    expect(left(offered, attack("u2"))).toEqual([attack("u1"), attack("u2")]);
    expect(left(offered, attack("u2"), attack("u2"))).toEqual([attack("u1")]);
    expect(left(offered, flip)).toEqual([attack("u1")]);
  });

  it("JJ9 loses an activation once it is queued, and a pile whose last copy is", () => {
    const use: Premove = { type: "activate", instanceId: "u1" };
    expect(left([use, END], use)).toEqual([END]);
    expect(left([buy(TIX), buy(COPPER)], play("h1"), buy(TIX))).toEqual([buy(COPPER)]);
  });

  it("JJ9 is nothing after End turn", () => {
    expect(left([play("h1"), attack("u1"), END], END)).toEqual([]);
  });

  it("JJ9 loses a buy the queue leaves nothing for, unless a queued move may give the rest", () => {
    expect(left([buy(TIX), attack("u1")], buy(COPPER))).toEqual([attack("u1")]);
    expect(left([buy(TIX), attack("u1")], play("h1"), buy(COPPER))).toEqual([buy(TIX), attack("u1")]);
  });
});

describe("JJ9 what the queue leaves to spend", () => {
  it("JJ9 counts plays, buys and the Prophet Shop down, below zero too", () => {
    const view = theirTurn();
    expect(leftOf(view, [play("h1")])).toEqual({ mana: 1, buys: 1, prophet: 4 });
    expect(leftOf(view, [play("h1"), buy(TIX), buy(COPPER)])).toEqual({ mana: 0, buys: -1, prophet: 4 });
    expect(leftOf(view, [buy("jlorejlards-012")])).toEqual({ mana: 3, buys: 1, prophet: 0 });
    const counted = withLeft(view, leftOf(view, [play("h1"), buy(TIX)]));
    expect([counted.you.mana, counted.jlards?.you.buys]).toEqual([{ current: 0, max: 3 }, 0]);
  });

  it("JJ9 says which moves cost more than that, and leaves a card with only such plays unlit", () => {
    const view = theirTurn();
    const left = leftOf(view, [play("h1", 1)]);
    expect([isShort(view, left, play("h2", 2)), isShort(view, left, buy(TIX)), isShort(view, left, END)]).toEqual([true, false, false]);
    const glow = new Set([testid.handCard("h1"), testid.handCard("h2")]);
    const lit = withoutShortGlow({ legal: glow, selected: new Set(), glow }, view, left, [play("h2", 2)]);
    expect([[...(lit.glow ?? [])], lit.legal]).toEqual([[testid.handCard("h1")], glow]);
  });
});

describe("JJ9 taking moves back", () => {
  it("JJ9 takes a move and all after it, or all of them", () => {
    const queue = queued(play("h1"), attack("u1"), END);
    expect(takeBack(queue, 2).moves.map(({ body }) => body)).toEqual([play("h1")]);
    expect(takeBack(queue, 1)).toBe(NO_PREMOVES);
  });

  it("JJ9 keeps the one already sent", () => {
    const sent = step(queued(play("h1"), attack("u1")), mine()).queue;
    expect(takeBack(sent, 1).moves.map(({ body }) => body)).toEqual([play("h1")]);
  });
});

describe("JJ9 the run", () => {
  it("JJ9 sends nothing before the player's own turn, while a question is open, or before the board has caught up", () => {
    const queue = queued(play("h1"), END);
    expect(step(queue, theirTurn())).toEqual({ queue });
    expect(step(queue, mine({ pending: pendingFor("target", []) }))).toEqual({ queue });
    expect(step(queue, mine(), { ready: false })).toEqual({ queue });
    expect(step(queue, mine()).send).toEqual(play("h1"));
  });

  it("JJ9 sends one move at a time, in order, each on the last one's answer", () => {
    let view = mine();
    let queue = queued(play("h1"), attack("u1"), END);
    const sent: (Premove | undefined)[] = [];
    for (let at = 0; at < 3; at += 1) {
      const first = step(queue, view);
      sent.push(first.send);
      expect(step(first.queue, view).send, "waits for the answer").toBeUndefined();
      // A reconnection's view brings no event.
      expect(step(first.queue, { ...view }).send).toBeUndefined();
      queue = first.queue;
      view = after(view);
    }
    expect(sent).toEqual([play("h1"), attack("u1"), END]);
    expect(step(queue, after(view, { active: "p2" }))).toEqual({ queue: NO_PREMOVES });
  });

  it("JJ9 stops at the first move refused, with its number and the reason", () => {
    const view = mine();
    const first = step(queued(play("h1"), attack("u1"), END), view).queue;
    const second = step(first, after(view)).queue;
    const { queue, send } = step(second, second.sent?.view ?? view, { error: "it has already attacked" });
    expect(send).toBeUndefined();
    expect(queue.moves).toEqual([]);
    expect(queue.stop).toEqual({ n: 2, label: "move 2", dropped: 1, why: { kind: "refused", reason: "it has already attacked" } });
  });

  it("JJ9 takes no refusal that already stood for its own, until it goes or a new view repeats it", () => {
    const view = mine();
    const sent = step(queued(play("h1"), END), view, { error: "old" }).queue;
    expect(step(sent, view, { error: "old" })).toEqual({ queue: sent });
    const cleared = step(sent, view).queue;
    expect(step(cleared, view, { error: "old" }).queue.stop?.why).toEqual({ kind: "refused", reason: "old" });
    expect(step(sent, { ...view }, { error: "old" }).queue.stop?.n).toBe(1);
  });

  it("JJ9 a move whose answer was lost to a drop stops the queue, and stays stopped once the board shows that it ran", () => {
    const view = mine();
    const sent = step(queued(play("h1"), attack("u1")), view).queue;
    const { queue } = step(sent, view, { error: ACTION_UNCONFIRMED_ERROR });
    expect(queue.stop).toEqual({ n: 1, label: "move 1", dropped: 1, why: { kind: "refused", reason: ACTION_UNCONFIRMED_ERROR } });
    expect(step(queue, after(view), { error: ACTION_UNCONFIRMED_ERROR })).toEqual({ queue });
  });

  it("JJ9 a queue whose own turn went by while the player was away runs on their next one", () => {
    const queue = queued(play("h1"));
    expect(step(queue, theirTurn({ turn: TURN + 2 }))).toEqual({ queue });
    expect(step(queue, mine({ turn: TURN + 3 })).send).toEqual(play("h1"));
  });

  it("JJ9 stops when a move it ran opens a question", () => {
    const view = mine();
    const sent = step(queued(play("h1"), attack("u1"), END), view).queue;
    const { queue, send } = step(sent, after(view, { pending: pendingFor("target", []) }));
    expect(send).toBeUndefined();
    expect(queue.stop).toEqual({ n: 1, label: "move 1", dropped: 2, why: { kind: "question" } });
  });

  it("JJ9 keeps the notice of a stop for that turn, and that of a turn cut short for the other player's", () => {
    const view = mine();
    const over = after(view, { active: "p2" });
    const asked = after(view, { pending: pendingFor("target", []) });
    const sent = step(queued(play("h1"), attack("u1")), view).queue;
    const question = step(sent, asked).queue;
    expect(step(question, asked)).toEqual({ queue: question });
    expect(step(question, over)).toEqual({ queue: NO_PREMOVES });
    const cut = step(sent, over).queue;
    expect(step(cut, over)).toEqual({ queue: cut });
    expect(step(cut, mine({ turn: TURN + 3 }))).toEqual({ queue: NO_PREMOVES });
  });

  it("JJ9 stops when the turn ends under it, silently where only End turn was left", () => {
    const view = mine();
    const over = after(view, { active: "p2" });
    expect(step(step(queued(play("h1"), attack("u1")), view).queue, over).queue.stop?.why).toEqual({ kind: "turnOver" });
    expect(step(step(queued(play("h1"), END), view).queue, over)).toEqual({ queue: NO_PREMOVES });
  });

  it("JJ9 is dropped by a result and by another game", () => {
    const queue = queued(play("h1"));
    expect(step(queue, mine({ result: { winner: "p1", reason: "heroDeath" } as unknown as PlayerView["result"] }))).toEqual({ queue: NO_PREMOVES });
    expect(step(queue, mine({ turn: 1 }))).toEqual({ queue: NO_PREMOVES });
  });
});

describe("JJ9 the marks", () => {
  it("JJ9 put each move's number on what it is on, and the card in its lane", () => {
    const view = theirTurn();
    const marks = marksOf(view, queued(play("h1", 3), attack("u1"), buy(TIX), END));
    expect([...marks].map(([at, on]) => [at, on.map(({ n, ghost }) => [n, ghost?.defId])])).toEqual([
      [testid.handCard("h1"), [[1, undefined]]],
      [testid.zone("you", "units", 3), [[1, "core-001"]]],
      [testid.card("u1"), [[2, undefined]]],
      [jlardsTestid.pile(TIX), [[3, undefined]]],
      [testid.endTurn, [[4, undefined]]],
    ]);
  });
});

describe("JJ9 a move in words", () => {
  it("JJ9 names the enemy hero as the board does, and every kind of move by what it does", () => {
    const view = theirTurn();
    const said = (body: Premove): string => premoveLabel(null, view, body);
    expect(said(attack("u1", "hero-p2"))).toMatch(/^Attack enemy hero with .+/u);
    expect([said(play("h1")), said({ type: "trade", instanceId: "h1" }), said(buy(TIX))].map((words) => words.split(" ")[0])).toEqual(["Play", "Trade", "Buy"]);
    expect(said(END)).toBe("End turn");
  });
});
