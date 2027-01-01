// Premoves at the table (docs/jlore-jlards.md JJ9): a real game seen from one seat, as online. What the player does on
// the other's turn is queued and says nothing to anyone, and runs move by move as their own starts.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { useState, useSyncExternalStore, type ReactElement } from "react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import type { ActionBody, GameEvent, PlayerView } from "@jackioh/shared";

import { withCatalog } from "../test/board.tsx";
import { card, fullBoardView, jlardsPile, jlardsSide, jlardsView, pendingFor, resetIds, unit } from "../test/fixtures.ts";
import { ANIMATIONS } from "../game/animations.ts";
import { testid } from "../game/contract.ts";
import { dockedShopChunk, handDealChunk, premoveMarksChunk, premoveStripChunk, purseChunk, shopSheetChunk } from "./jlardsChunks.ts";
import { loadEnginePort, type EnginePort } from "../game/engine.ts";
import Game from "../game/Game.tsx";
import type { HotseatSession } from "../game/hotseat.ts";
import { sessionAt } from "../routes/dev/jlards.tsx";
import { setReducedMotion } from "../test/setup.ts";
import { jlardsTestid } from "./testids.ts";

const COPPER = "jlorejlards-001";
const TIX = "jlorejlards-005";
const LANE_1 = testid.zone("you", "units", 1);
const LANE_3 = testid.zone("you", "units", 3);

// The shop stands beside the board, as on a desktop.
vi.mock("./useShopDocked.ts", () => ({ useShopDocked: () => true }));

let port: EnginePort;

beforeAll(async () => {
  port = await loadEnginePort();
  // #10510: the entries' chunks arrive over a real import, which no sync `act` under fake timers
  // flushes. Warmed once here (routeChunk keeps the arrived components), every render below draws
  // synchronously, exactly as if the imports were static; Board.jlardsLazy.test.tsx pins the cold
  // boundary itself.
  await Promise.all([
    dockedShopChunk.load(),
    shopSheetChunk.load(),
    purseChunk.load(),
    premoveStripChunk.load(),
    premoveMarksChunk.load(),
    handDealChunk.load(),
  ]);
}, 30_000);

beforeEach(() => {
  vi.useFakeTimers();
  setReducedMotion(true);
  resetIds();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  setReducedMotion(false);
});

const at = (id: string): HTMLElement => screen.getByTestId(id);
const press = (id: string): void => {
  fireEvent.click(at(id));
  letRun();
};
const strip = (): HTMLElement | null => screen.queryByTestId(jlardsTestid.premoves);
const note = (): HTMLElement => at(jlardsTestid.premoveNote);
/** Every hold of the board run out, the ones a queued move starts as the last ends among them. */
const letRun = (): void => {
  for (let hold = 0; hold < 6; hold += 1) {
    act(() => {
      vi.advanceTimersByTime(3000);
    });
  }
};
const handCards = (): string[] => [...document.querySelectorAll(".hand-you [data-testid^='hand-card-']")].map((node) => node.getAttribute("data-testid") ?? "");

type Seat = { session: HotseatSession; sent: ActionBody[]; emit: ReturnType<typeof vi.fn>; theirs: (body?: ActionBody) => void };

/** The engine's own state, as far as a test edits it. */
type Card = { id: string; defId: string; zone: unknown };
type State = { players: Record<"p1" | "p2", { hand: Card[]; backrow: (Card | null)[]; mana: { current: number } }> };

/** p1's seat of a real game, on p2's turn; `replay` for a watcher's board, `edit` to set the table first. */
function seated(replay = false, edit?: (state: State) => void): Seat {
  const session = sessionAt(port, { seed: "42", turn: 9 });
  session.dispatch({ type: "endTurn" });
  edit?.(session.state() as unknown as State);
  const sent: ActionBody[] = [];
  const emit = vi.fn();
  function Table(): ReactElement {
    const state = useSyncExternalStore(session.subscribe, session.state);
    const [error, setError] = useState<string | null>(null);
    const [seen, setSeen] = useState(() => ({ state, view: port.viewFor(state, "p1"), legal: port.legalActions(state, "p1") }));
    if (seen.state !== state) setSeen({ state, view: port.viewFor(state, "p1"), legal: port.legalActions(state, "p1") });
    const play = (body: ActionBody): void => {
      sent.push(body);
      session.setSeat("p1");
      setError(session.dispatch(body).error ?? null);
    };
    return withCatalog(<Game view={seen.view} legal={replay ? [] : seen.legal} onAction={play} error={error} replay={replay} aim={{ emit, opponent: null }} />);
  }
  render(<Table />);
  letRun();
  const theirs = (body: ActionBody = { type: "endTurn" }): void => {
    act(() => {
      session.setSeat("p2");
      const { error } = session.dispatch(body);
      if (error !== undefined) throw new Error(error);
    });
    letRun();
  };
  return { session, sent, emit, theirs };
}

/** Plays the Unit in lane 3, attacks the Unit across from lane 1 and buys a Copper. */
function queueThree(): void {
  press(handCards()[0] ?? "");
  press(LANE_3);
  fireEvent.click(within(at(LANE_1)).getByTestId(/^card-/u));
  fireEvent.click(within(at(testid.zone("opponent", "units", 1))).getByTestId(/^card-/u));
  letRun();
  press(jlardsTestid.pile(COPPER));
}

describe("JJ9 a turn queued on the opponent's", () => {
  it("JJ9 sends nothing before the player's turn starts, then every move in order", () => {
    const { session, sent, emit, theirs } = seated();
    expect(strip()).toHaveAttribute("data-state", "queuing");
    queueThree();
    press(testid.endTurn);
    expect(strip()).toHaveAttribute("data-count", "4");
    theirs({ type: "buy", pile: COPPER });
    expect(sent).toEqual([]);
    expect(emit.mock.calls.filter(([aim]) => aim !== null), "an aim shown to the opponent").toEqual([]);

    theirs();
    expect(sent.map(({ type }) => type)).toEqual(["play", "attack", "buy", "endTurn"]);
    expect(session.log().slice(-4).map((action) => action.type)).toEqual(["play", "attack", "buy", "endTurn"]);
    expect(at(testid.endTurn)).toHaveAttribute("data-turn-state", "queue");
    expect(strip()).toHaveAttribute("data-count", "0");
  });

  it("JJ9 marks each move with its number, wears the card in its lane, and counts mana and Buys down", () => {
    seated();
    queueThree();
    expect(within(at(LANE_3)).getByTestId(jlardsTestid.premoveMark(1))).toHaveAttribute("data-ghost", "true");
    expect(within(at(LANE_1)).getByTestId(jlardsTestid.premoveMark(2))).toHaveAccessibleName("Take back move 2, Attack Novice Acolyte with Novice Acolyte, and all after it");
    expect(at("mana-you")).toHaveAttribute("data-current", "1");
    expect(at(jlardsTestid.buys("you"))).toHaveTextContent("0");
    expect(within(at(jlardsTestid.premoves)).getAllByRole("listitem")).toHaveLength(3);
  });

  it("JJ9 a queued move pressed goes, with all after it, and Clear takes the rest", () => {
    const { sent, theirs } = seated();
    queueThree();
    press(testid.endTurn);
    fireEvent.click(within(at(LANE_1)).getByTestId(jlardsTestid.premoveMark(2)));
    expect(strip()).toHaveAttribute("data-count", "1");
    press(jlardsTestid.pile(COPPER));
    press(jlardsTestid.premove(2));
    expect(strip()).toHaveAttribute("data-count", "1");
    press(jlardsTestid.premoveClear);
    expect(strip()).toHaveAttribute("data-count", "0");
    theirs();
    expect(sent).toEqual([]);
    expect(strip()).toBeNull();
  });

  it("JJ9 stops at the first move the engine refuses, and says which and why", () => {
    const { sent, theirs } = seated();
    queueThree();
    // Past the one Buy: the queued play may give another, so it may be queued.
    press(jlardsTestid.pile(TIX));
    press(testid.endTurn);
    theirs();
    expect(sent.map(({ type }) => type)).toEqual(["play", "attack", "buy", "buy"]);
    expect(note()).toHaveTextContent("Queue stopped at move 4, Buy Tix: you have no Buys left this turn. 1 later move was dropped.");
    expect(screen.queryByTestId("action-error")).toBeNull();
    // The turn is the player's again, and what they do next takes the notice away.
    press(testid.endTurn);
    expect(sent.at(-1)).toEqual({ type: "endTurn" });
  });

  it("JJ9 a watcher and a replay see no queue", () => {
    seated(true);
    expect(strip()).toBeNull();
    press(jlardsTestid.pile(COPPER));
    expect(strip()).toBeNull();
  });
});

describe("R10370006 a move queued at an enemy's face-down card", () => {
  const JAMMED = "core-036";
  const TRAP = "core-096";
  const BACK = testid.zone("opponent", "backrow", 2);

  it("R10370006 lights its back, queues on a click there, shows nothing of it, and runs as the turn starts", () => {
    let jammed = "";
    let trap = "";
    const { session, sent, theirs } = seated(false, ({ players: { p1, p2 } }) => {
      const spell = p1.hand[0];
      const set = p2.hand.pop();
      const other = p2.hand.pop();
      if (spell === undefined || set === undefined || other === undefined) throw new Error("premise: a card in hand, and two in the enemy's");
      Object.assign(spell, { defId: JAMMED });
      p2.backrow[1] = Object.assign(set, { defId: TRAP, zone: { z: "field", player: "p2", row: "backrow", lane: 2 } });
      // A second one, or the only target there is would be taken with no click on it.
      p2.backrow[3] = Object.assign(other, { defId: TRAP, zone: { z: "field", player: "p2", row: "backrow", lane: 4 } });
      p1.mana.current = 5;
      jammed = spell.id;
      trap = set.id;
    });
    const html = (): string => document.body.innerHTML;
    expect(html(), "nothing names the Trap").not.toContain(TRAP);

    press(testid.handCard(jammed));
    expect(at(BACK)).toHaveAttribute("data-legal", "true");
    expect(strip(), "a target is asked for first").toHaveAttribute("data-count", "0");
    press(BACK);
    expect(strip()).toHaveAttribute("data-state", "queuing");
    expect(strip()).toHaveAttribute("data-count", "1");
    expect(at(jlardsTestid.premove(1))).toHaveTextContent("Play Magic Jammed");
    expect(html()).not.toContain(TRAP);
    expect(sent).toEqual([]);

    theirs();
    expect(sent).toEqual([expect.objectContaining({ type: "play", instanceId: jammed, targets: [{ pick: "instance", instanceId: trap }] })]);
    expect((session.state() as unknown as State).players.p2.backrow[1], "the Trap is destroyed").toBeNull();
    expect(strip()).toBeNull();
  });
});

describe("JJ9 the queue on views of its own", () => {
  const PREMOVES: ActionBody[] = [
    { type: "play", instanceId: "h1", zone: { row: "units", lane: 3 } },
    { type: "buy", pile: COPPER },
    { type: "endTurn" },
  ];

  function game(over: Partial<PlayerView>, premoves?: ActionBody[]): PlayerView {
    const view = fullBoardView({
      turn: 10,
      jlards: { ...jlardsView({ you: jlardsSide(), piles: [jlardsPile(COPPER, "resource", 0)] }), ...(premoves === undefined ? {} : { premoves }) },
      ...over,
    });
    return { ...view, you: { ...view.you, hand: [card({ instanceId: "h1" })], units: [unit("p1", { instanceId: "u1" }), null, null, null, null] } };
  }

  const table = (view: PlayerView, onAction: (body: ActionBody) => void): ReactElement => withCatalog(<Game view={view} legal={view.active === "p1" ? PREMOVES : []} onAction={onAction} />);

  it("JJ9 stops when a move it ran opens a question", () => {
    const onAction = vi.fn();
    const theirs = game({ active: "p2" }, PREMOVES);
    const { rerender } = render(table(theirs, onAction));
    letRun();
    press(testid.handCard("h1"));
    press(LANE_3);
    press(jlardsTestid.pile(COPPER));
    press(testid.endTurn);
    const mine = game({ active: "p1", turn: 11 });
    rerender(table(mine, onAction));
    letRun();
    expect(onAction.mock.calls).toEqual([[PREMOVES[0]]]);
    const asked: PlayerView = { ...mine, pending: pendingFor("mode", [{ key: "a", label: "One" }]), events: [...mine.events, { type: "manaChanged", player: "p1", current: 1, max: 0 }] };
    rerender(table(asked, onAction));
    letRun();
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(note()).toHaveTextContent(/^Queue stopped after move 1, Play .+: a question opened\. 2 later moves were dropped\.$/u);
  });

  /** p1's board once its turn has started with the play and the buy queued: the play is out, unanswered. */
  function playOut() {
    const onAction = vi.fn();
    const { rerender } = render(table(game({ active: "p2" }, PREMOVES), onAction));
    letRun();
    press(testid.handCard("h1"));
    press(LANE_3);
    press(jlardsTestid.pile(COPPER));
    const mine = game({ active: "p1", turn: 11 });
    rerender(table(mine, onAction));
    letRun();
    expect(onAction.mock.calls).toEqual([[PREMOVES[0]]]);
    const answered = (): void => {
      rerender(table({ ...mine, events: [...mine.events, { type: "manaChanged", player: "p1", current: 1, max: 0 }] }, onAction));
      letRun();
    };
    return { onAction, answered };
  }

  it("JJ9 taking back a move that is out takes what follows it, and its answer ends the queue", () => {
    const { onAction, answered } = playOut();
    press(jlardsTestid.premove(1));
    expect(strip()).toHaveAttribute("data-count", "1");
    answered();
    expect(strip()).toBeNull();
    expect(onAction).toHaveBeenCalledTimes(1);
  });

  it("JJ9 Clear with a move out gives the turn back at once, and its answer runs nothing more", () => {
    const { onAction, answered } = playOut();
    press(jlardsTestid.premoveClear);
    expect(strip()).toBeNull();
    press(jlardsTestid.pile(COPPER));
    expect(onAction).toHaveBeenLastCalledWith(PREMOVES[1]);
    answered();
    expect(onAction).toHaveBeenCalledTimes(2);
  });

  /** p1's board as p2 acts, with Copper queued: `views` arrive at once, and the first event's entry has ended. */
  function between(views: (theirs: PlayerView) => PlayerView[]) {
    setReducedMotion(false);
    const onAction = vi.fn();
    const emit = vi.fn();
    const played = (view: PlayerView): ReactElement => withCatalog(<Game view={view} legal={[]} onAction={onAction} aim={{ emit, opponent: null }} />);
    const base = game({ active: "p2" }, PREMOVES);
    const theirs: PlayerView = { ...base, jlards: { ...jlardsView({ piles: base.jlards?.piles ?? [] }), you: jlardsSide({ buys: 2 }), premoves: PREMOVES } };
    const { rerender } = render(played(theirs));
    press(jlardsTestid.pile(COPPER));
    expect(strip()).toHaveAttribute("data-count", "1");
    for (const view of views(theirs)) rerender(played(view));
    act(() => {
      vi.advanceTimersByTime(ANIMATIONS.healed.durationMs);
    });
    expect(at("animation-queue"), "the last event is still to play").toHaveAttribute("data-animating", "manaChanged");
    return { onAction, emit };
  }

  const HEALED: GameEvent = { type: "healed", targetId: "hero-p2", amount: 1 };
  const MANA: GameEvent = { type: "manaChanged", player: "p2", current: 1, max: 1 };

  function queuesNothing({ onAction, emit }: ReturnType<typeof between>): void {
    const stands = (): void => {
      expect(strip()).toHaveAttribute("data-state", "queuing");
      expect(strip()).toHaveAttribute("data-count", "1");
      expect(note()).toHaveTextContent("Queued for your turn");
      expect(at(jlardsTestid.buys("you")), "what the queue leaves").toHaveTextContent("1");
    };
    stands();
    for (const id of [testid.handCard("h1"), LANE_3, jlardsTestid.pile(COPPER), testid.endTurn]) {
      fireEvent.click(at(id));
      stands();
    }
    expect(emit.mock.calls.filter(([aim]) => aim !== null), "an aim shown to the opponent").toEqual([]);
    // The newest view offers again.
    letRun();
    press(jlardsTestid.pile(COPPER));
    expect(strip()).toHaveAttribute("data-count", "2");
    expect(onAction).not.toHaveBeenCalled();
  }

  it("R10440001 nothing can be queued on a step, and the queue stands", () => {
    queuesNothing(
      between((theirs) => [
        { ...theirs, events: [...theirs.events, HEALED, MANA], trail: [{ at: theirs.events.length + 1, undo: { within: { jlards: { gone: ["premoves"] } } } }] },
      ]),
    );
  });

  it("R10440001 nothing can be queued on the board between two queued views", () => {
    queuesNothing(
      between((theirs) => {
        const first: PlayerView = { ...theirs, events: [...theirs.events, HEALED] };
        return [first, { ...first, events: [...first.events, MANA] }];
      }),
    );
  });

  it("JJ9 is nowhere in a duel on the opponent's turn", () => {
    const { jlards: _, ...duel } = game({ active: "p2" });
    render(table(duel, vi.fn()));
    letRun();
    expect(strip()).toBeNull();
    expect(at(testid.endTurn)).toHaveAttribute("data-turn-state", "enemy");
  });
});
