// The draw that ends a turn of Jlore Jlards, as the board's queue plays it (#10376): one short entry however many cards
// cast themselves, its chips in the order the cards were drawn.

import { describe, expect, it } from "vitest";

import type { GameEvent, PlayerView } from "@jackioh/shared";

import { animTestid, newEventsSince, planEntries } from "../game/animations.ts";
import { loadEnginePort } from "../game/engine.ts";
import { otherSeat } from "../game/hotseat.ts";
import { scriptedMove, sessionAt } from "../routes/dev/jlards.tsx";
import { fullBoardView, jlardsView } from "../test/fixtures.ts";
import { CHIP_BUDGET_MS } from "./config.ts";
import { flightsOf } from "./HandDeal.tsx";
import { chipStaggerMs, handDealAt, handDealMs, isChipCast } from "./handDeal.ts";
import { jlardsTestid } from "./testids.ts";

const VIEW: PlayerView = fullBoardView({ jlards: jlardsView() });
const COPPER = "jlorejlards-001";
const TIX = "jlorejlards-005";

function castOnDraw(instanceId: string, defId: string, given: readonly GameEvent[]): GameEvent[] {
  return [
    { type: "drawn", player: "p1", instanceId, defId },
    { type: "cardAnnounced", player: "p1", instanceId, defId, cardType: "Spell", costPaid: 0, targets: [] },
    { type: "cardPlayed", player: "p1", instanceId, defId, costPaid: 0, onDraw: true },
    { type: "hookResolving", sourceId: instanceId, defId, controller: "p1", hook: "onPlayHook" },
    ...given,
    { type: "enteredGraveyard", instanceId, defId, owner: "p1" },
    { type: "cardResolved", player: "p1", instanceId, defId, permanent: false, costPaid: 0 },
  ];
}

const mana = (current: number): GameEvent => ({ type: "manaChanged", player: "p1", current, max: 0 });
const kept = (instanceId: string): GameEvent[] => [
  { type: "drawn", player: "p1", instanceId, defId: "jlorejlards-008" },
  { type: "addedToHand", player: "p1", instanceId, defId: "jlorejlards-008" },
];

const TURN_END: readonly GameEvent[] = [
  { type: "turnEnded", player: "p1", turn: 9, unspentMana: 1 },
  mana(0),
  { type: "buysChanged", player: "p1", buys: 1 },
  { type: "handCleared", player: "p1", instanceIds: ["h1"] },
  ...castOnDraw("c1", COPPER, [mana(1)]),
  ...kept("c2"),
  { type: "libraryRecycled", player: "p1", count: 9 },
  ...castOnDraw("c3", TIX, [
    { type: "valorChanged", player: "p1", amount: 1, total: 10 },
    { type: "gloryReached", player: "p1", threshold: 10 },
  ]),
  ...castOnDraw("c4", COPPER, [mana(2)]),
  { type: "turnStarted", player: "p2", turn: 10 },
];

describe("#10376 the draw that ends a turn", () => {
  it("#10376 is one entry between the turn's end and the next one's start, inside its budget", () => {
    const entries = planEntries(TURN_END, VIEW, false);
    expect(entries.map((entry) => entry.type)).toEqual(["turnEnded", "drawn", "turnStarted"]);
    expect(entries[1]?.durationMs).toBeLessThanOrEqual(CHIP_BUDGET_MS);
    expect(entries.flatMap((entry) => entry.events)).toEqual(TURN_END);
  });

  it("#10376 its chips leave in the order the cards were drawn, each with what it gave", () => {
    const entry = planEntries(TURN_END, VIEW, false)[1];
    expect(entry?.deal?.chips).toEqual([
      { kind: "mana", defId: COPPER, radiant: false, amount: 1 },
      { kind: "card" },
      { kind: "recycle", count: 9 },
      { kind: "valor", defId: TIX, radiant: false, amount: 1 },
      { kind: "mana", defId: COPPER, radiant: false, amount: 1 },
    ]);
    if (entry === undefined) throw new Error("no entry");
    const flights = flightsOf(entry);
    expect(flights.map((flight) => flight.to)).toEqual([
      animTestid.mana("you"),
      animTestid.hand("you"),
      animTestid.library("you"),
      jlardsTestid.valor("you"),
      animTestid.mana("you"),
    ]);
    const leaves = flights.map((flight) => flight.delayMs);
    expect(leaves).toEqual([...leaves].sort((a, b) => a - b));
    expect(entry.frames.get(jlardsTestid.valor("you"))).toBe("gloryReached");
  });

  it("#10376 however many cards cast themselves, the whole draw keeps to the budget", () => {
    const chips = Array.from({ length: 30 }, () => ({ kind: "card" }) as const);
    expect(handDealMs({ side: "you", chips })).toBeLessThanOrEqual(CHIP_BUDGET_MS);
    expect(chipStaggerMs(1)).toBe(0);
  });

  it("#10376 a card that does more than give mana or Valor is played in full", () => {
    const events: GameEvent[] = castOnDraw("c1", COPPER, [mana(1), { type: "damage", sourceId: "c1", targetId: "hero-p2", amount: 1, combat: false }]);
    expect(handDealAt(events, 0, VIEW)).toBeNull();
    expect(isChipCast(events, 2, VIEW)).toBe(false);
    expect(isChipCast(castOnDraw("c1", COPPER, [mana(1)]), 2, VIEW)).toBe(true);
  });

  it("#10376 no other mode's draw is one", () => {
    const duel = fullBoardView();
    expect(TURN_END.map((_, at) => handDealAt(TURN_END, at, duel)).filter((run) => run !== null)).toEqual([]);
  });

  it("#10376 in the middle of a turn an ordinary draw stays the duel's", () => {
    expect(handDealAt(kept("c2"), 0, VIEW)).toBeNull();
  });
});

describe("#10376 a purchase", () => {
  const bought = (pile: string): GameEvent => ({ type: "bought", player: "p1", pile, instanceId: "m1", defId: pile, radiant: false, price: 1 });

  it("#10376 flies from its pile to the graveyard, or to the hand from the Prophet Shop", () => {
    const flightOf = (pile: string): { from: string; to: string }[] => planEntries([bought(pile)], VIEW, false).flatMap(flightsOf).map(({ from, to }) => ({ from, to }));
    expect(flightOf(TIX)).toEqual([{ from: jlardsTestid.pile(TIX), to: animTestid.graveyard("you") }]);
    expect(flightOf("jlorejlards-012")).toEqual([{ from: jlardsTestid.pile("jlorejlards-012"), to: animTestid.hand("you") }]);
  });
});

describe("#10376 real games, from the seat that plays and the seat that watches", () => {
  it("#10376 no Resource or Valor card cast as it is drawn is played in full, though the watcher's events hide what came round", async () => {
    const port = await loadEnginePort();
    let casts = 0;
    for (const seed of ["42", "44"]) {
      const session = sessionAt(port, { seed, turn: 2 });
      const before: Partial<Record<string, readonly GameEvent[]>> = {};
      for (let actions = 0; actions < 150 && session.view().result === null; actions += 1) {
        const view = session.view();
        if (view.pending === null && view.active !== session.seat) session.setSeat(view.active);
        const move = scriptedMove(session.view(), session.legal());
        if (move === undefined) break;
        session.dispatch(move);
        for (const seat of [session.seat, otherSeat(session.seat)]) {
          session.setSeat(seat);
          const shown = session.view();
          // As the board is fed: what this action did, which a view always holds whole (R168).
          const fresh = newEventsSince(before[seat] ?? shown.events, shown.events);
          before[seat] = shown.events;
          casts += fresh.filter((event) => event.type === "cardPlayed" && event.onDraw === true).length;
          const whole = planEntries(fresh, shown, false).filter((entry) => entry.deal === undefined && entry.events.some((event) => event.type === "cardPlayed" && event.onDraw === true));
          expect(whole.map((entry) => entry.events), `${seed}, turn ${String(shown.turn)}, as ${seat}`).toEqual([]);
        }
      }
    }
    expect(casts).toBeGreaterThan(50);
  }, 60_000);
});
