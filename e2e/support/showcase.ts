// What the specs that play a hotseat game through the browser by its legal actions (01, 15 and 17) share: which of the
// 01-aggro decks' cards are Units, the hand the state holds, the first legal action offered, and handing the device to
// the acting seat. Each was kept once per spec and is kept here instead (#8493).

import { LEGAL, ts } from "./testids.ts";
import type { GameStateLike, PlayerId } from "./types.ts";

/** Unit ids in the 01-aggro decks; spells use a cast line rather than a play line. */
export const UNIT_DEF_IDS: ReadonlySet<string> = new Set([
  "core-001", "core-003", "core-008", "core-011", "core-015", "core-019", "core-020", "core-025",
  "core-032", "core-045", "core-053", "core-056", "core-077", "core-081", "core-089", "core-091",
  "core-092",
]);

export type HandCard = { id: string; defId: string };

export function handOf(state: GameStateLike, player: PlayerId): HandCard[] {
  const side = state.players[player] as { hand?: HandCard[] };
  return side.hand ?? [];
}

/** `data-legal` mirrors engine `legalActions` (BUILD M5-T2). */
export function firstLegal(testids: readonly string[]): Cypress.Chainable<string | null> {
  return cy.get("body", { log: false }).then(($body) => {
    const found = testids.find((testid) => $body.find(`${ts(testid)}${LEGAL}`).length > 0);
    // Cypress treats bare `null` as the current subject, so wrap the answer.
    return cy.wrap(found ?? null, { log: false });
  });
}

/** BUILD M5-T3: hand the device to the acting seat, unless the handle names none (a game that is not the hotseat's). */
export function ensureSeatWhenNamed(player: PlayerId): void {
  cy.jackioh().then((handle) => {
    if (handle.seat !== undefined && handle.seat !== player) cy.handOver();
  });
}
