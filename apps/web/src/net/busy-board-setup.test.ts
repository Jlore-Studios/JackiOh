// Spec 50's busy board, folded on the real engine (#9403). The spec runs in the daily super run only, so a card's new
// cost could leave its setup short of a full hand and merge green. This plays the same decks, seed and planner
// (`e2e/support/busyBoard.ts`) without a browser, on every pull request.

import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";

import type { ActionBody, PlayerId } from "@jackioh/shared";
import type { Handicap } from "@jackioh/engine/config";

import deckA from "../../../../e2e/fixtures/decks/50-busy-a.json";
import deckB from "../../../../e2e/fixtures/decks/50-busy-b.json";
import { loadEnginePort } from "../game/engine.ts";
import { createHotseat, type HotseatSession } from "../game/hotseat.ts";
import { HAND_CAP } from "../wire/engineConfig.ts";

const BUSY_BOARD = join(dirname(fileURLToPath(import.meta.url)), "../../../../e2e/support/busyBoard.ts");

/** The player-turn `setupBusyBoard` advances to and measures at. */
const MEASURED_TURN = 7;

type Unit = { defId: string; lane: number };
type Card = { id: string; defId: string };
type Side = { hand: Card[]; units: (Card[] | null)[]; backrow: (Card | null)[] };
type State = { turn: number; active: PlayerId; result: unknown; players: Record<PlayerId, Side> };

/** What this file reads of `busyBoard.ts`, typed here because it is loaded by path. */
type BusyBoard = {
  BUSY_BOARD_SEED: string;
  BUSY_BOARD_UNITS_A: readonly Unit[];
  BUSY_BOARD_UNITS_B: readonly Unit[];
  busyBoardSetupDefIds: (units: readonly Unit[]) => readonly string[];
  plannedPlays: (player: PlayerId, units: readonly Unit[], state: State) => ActionBody[];
};

describe("#9403 spec 50's busy board is still built by its setup", () => {
  let session: HotseatSession;
  let unitsOf: Record<PlayerId, readonly Unit[]>;

  const state = (): State => session.state() as unknown as State;

  function act(player: PlayerId, body: ActionBody): void {
    session.setSeat(player);
    const { error } = session.dispatch(body);
    if (error !== undefined) throw new Error(`turn ${String(state().turn)}, ${player} ${JSON.stringify(body)}: ${error}`);
  }

  beforeAll(async () => {
    // `busyBoard.ts` reads its seed's override through `Cypress.expose` as it loads.
    vi.stubGlobal("Cypress", { expose: () => undefined });
    // Loaded by path: a static import brings e2e/support/types.ts's `Window` into the web's typecheck.
    const busy = (await import(/* @vite-ignore */ BUSY_BOARD)) as BusyBoard;
    unitsOf = { p1: busy.BUSY_BOARD_UNITS_A, p2: busy.BUSY_BOARD_UNITS_B };

    // The steps of `setupBusyBoard`: the mulligans, two planned turns a side, then turns that play nothing.
    session = createHotseat({
      seed: busy.BUSY_BOARD_SEED,
      decks: [deckA.cards, deckB.cards],
      engine: await loadEnginePort(),
      handicaps: { p1: deckA.handicap satisfies Handicap, p2: deckB.handicap satisfies Handicap },
    });
    for (const player of ["p1", "p2"] as const) {
      const wanted = busy.busyBoardSetupDefIds(unitsOf[player]);
      const keep = state().players[player].hand.filter((card) => wanted.includes(card.defId));
      act(player, { type: "mulligan", keep: keep.map((card) => card.id) });
    }
    for (const player of ["p1", "p2", "p1", "p2"] as const) {
      for (const play of busy.plannedPlays(player, unitsOf[player], state())) act(player, play);
      act(player, { type: "endTurn" });
    }
    while (state().turn < MEASURED_TURN) act(state().active, { type: "endTurn" });
  });

  afterAll(() => {
    vi.unstubAllGlobals();
  });

  it("#9403 the busy board's setup reaches player-turn 7 with both hands at HAND_CAP", () => {
    const { turn, active, result, players } = state();
    expect({ turn, active, result }).toEqual({ turn: MEASURED_TURN, active: "p1", result: null });
    expect({ p1: players.p1.hand.length, p2: players.p2.hand.length }).toEqual({ p1: HAND_CAP, p2: HAND_CAP });
    for (const player of ["p1", "p2"] as const) {
      const row = players[player].units.map((pile) => (pile ?? []).map((card) => card.defId));
      const named = [...unitsOf[player]].sort((a, b) => a.lane - b.lane).map((unit) => [unit.defId]);
      expect(row, `${player}'s unit row`).toEqual(named);
      expect(players[player].backrow.slice(0, 2), `${player}'s two set traps`).not.toContain(null);
    }
  });

  it("#9403 every card in the busy board's hand is playable", () => {
    session.setSeat("p1");
    const playable = new Set(session.legal().flatMap((body) => (body.type === "play" ? [body.instanceId] : [])));
    const stuck = state().players.p1.hand.filter((card) => !playable.has(card.id));
    expect(stuck.map((card) => card.defId)).toEqual([]);
  });
});
