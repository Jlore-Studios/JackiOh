// The hotseat device in a spec (BUILD M5-T3, #2160): the one copy of handing it to a seat, for the
// specs that check the dev handle names the seat holding it.

import type { GameStateLike, PlayerId } from "./types.ts";

/** Budgets: R2 caps the game at 30 player-turns, so `advanceUntil` may not loop forever. */
export const TURN_BUDGET = 34;

/** BUILD M5-T3: hand the hotseat device to the active seat. */
export function ensureSeat(player: PlayerId): void {
  cy.jackioh().then((handle) => {
    expect(handle.seat, "window.__jackioh.seat (the hotseat handle names the seat holding it)").to.not.eq(
      undefined,
    );
    if (handle.seat !== player) cy.handOver();
  });
}

/** R82 guarantees active players can end turn; a disabled control is a real failure. */
export function passTurn(): void {
  cy.gameState().then((state) => {
    if (state.result !== null) return;
    ensureSeat(state.active);
    cy.endTurn();
  });
}

export function advanceUntil(label: string, ready: (state: GameStateLike) => boolean): void {
  const step = (left: number): void => {
    cy.gameState().then((state) => {
      expect(state.result, `${label}: the game ended first`).to.eq(null);
      if (ready(state)) return;
      expect(left, `${label}: not reached inside ${TURN_BUDGET} player-turns`).to.be.greaterThan(0);
      passTurn();
      step(left - 1);
    });
  };
  step(TURN_BUDGET);
}
