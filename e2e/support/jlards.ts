// Jlore Jlards (SPEC §19) as specs 73-75 drive it: the server's switch (R10380000) and a turn queued on the other
// player's (docs/jlore-jlards.md JJ9). Copper costs nothing and its pile outlasts any game here, so "buy Copper, End
// turn" is a turn every seed can queue.

import { jlardsTestid } from "../../apps/web/src/jlards/testids.ts";
import { testid as gameTestid } from "../../apps/web/src/game/contract.ts";
import { apiUrl, timeouts } from "./config.ts";
import { ts } from "./testids.ts";

/** `E2E_JLARDS_PATH` of crates/server/src/jlards.rs. */
const E2E_JLARDS_PATH = "/api/e2e/jlards";

export const COPPER = "jlorejlards-001";
export const COPPER_PILE = ts(jlardsTestid.pile(COPPER));
export const QUEUE_STRIP = ts(jlardsTestid.premoves);
export const END_TURN = ts(gameTestid.endTurn);

/** R10380000: opens or closes the mode on the `E2E=1` server. */
export function setJlardsOpen(open: boolean): void {
  cy.request({ method: "POST", url: apiUrl(E2E_JLARDS_PATH), body: { open } }).its("status").should("eq", 200);
}

/** The strip taking moves, `count` of them queued. */
export function expectQueuing(count: number, timeout: number = timeouts.view): void {
  cy.get(`${QUEUE_STRIP}[data-state="queuing"][data-count="${String(count)}"]`, { timeout }).should("be.visible");
}

/** On the other player's turn: a Copper bought and the turn ended, both queued for the player's own. */
export function queueCopperTurn(): void {
  expectQueuing(0);
  cy.get(COPPER_PILE).should("have.attr", "data-legal", "true").click();
  expectQueuing(1);
  cy.get(END_TURN).click();
  expectQueuing(2);
}
