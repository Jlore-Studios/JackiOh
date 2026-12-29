// The Play hub's cards (#3729, R3729000, R9987000): an Online card opens the panel that holds the deck or trio and
// Find a match, so a spec that queues opens it from the card first, where it used to check the mode's radio.

import { timeouts } from "./config.ts";
import { PLAY_DETAIL, PLAY_DETAIL_GO, PLAY_QUEUE_PANEL, playModeId, ts, type QueueMode } from "./testids.ts";

/**
 * R9987000: does what the hub's card `testid` does. A window with room for the details picks the card, unless it is the
 * one picked already, and presses their button; one without (its cards say they open a dialog) presses the card, whose
 * own dialog opens.
 */
export function openPlayCard(testid: string): void {
  cy.get(ts(testid), { timeout: timeouts.view })
    .should("not.be.disabled")
    .then(($card) => {
      const opensAtOnce = $card.attr("aria-haspopup") !== undefined || $card.attr("aria-current") === "true";
      cy.get(ts(testid)).click();
      if (!opensAtOnce) cy.get(ts(PLAY_DETAIL_GO)).click();
    });
}

/** R9987000: follows a card that is a link: its details name it, and their button leaves the hub. */
export function followPlayCard(testid: string): void {
  cy.get(ts(testid), { timeout: timeouts.view }).click();
  cy.get(ts(PLAY_DETAIL)).find(ts(PLAY_DETAIL_GO)).click();
}

/** Opens `mode`'s panel from its card, its `data-mode` the mode asked for. */
export function openQueuePanel(mode: QueueMode): void {
  openPlayCard(playModeId(mode));
  cy.get(ts(PLAY_QUEUE_PANEL), { timeout: timeouts.view }).should("have.attr", "data-mode", mode);
}

/** Waits up to `timeout` for the pathname to match `pattern`, and yields its first group. */
export function landedOn(pattern: RegExp, timeout: number): Cypress.Chainable<string> {
  return cy
    .location("pathname", { timeout })
    .should("match", pattern)
    .then((pathname) => pattern.exec(pathname)?.[1] ?? "");
}
