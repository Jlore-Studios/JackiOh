// 73 — a Jlards game (issue #10776; SPEC §19): the dev harness's fixed point (`/dev/jlards`, seed 42,
// turn 9) plays a short tapped line with no server — a shop buy, a queued play, a queued buy and three
// turn ends across both seats — and pins the bought lists, the Valor and Buys readouts, the turn plate
// and the drained queue to their exact end state. A broken shop, premove queue or turn end moves them.

import { jlardsTestid } from "../../../apps/web/src/jlards/testids.ts";

/** Mirrors paths.jlardsDev in apps/web/src/net/navigate.ts. */
const ROUTE = "/dev/jlards";

/** Mirrors ts in e2e/support/testids.ts; local so the SPEC_MAP row stays on Jlards files. */
const ts = (testid: string): string => `[data-testid="${testid}"]`;

/** Mirrors LEGAL in e2e/support/testids.ts: data-legal names the engine's legalActions (BUILD M5-T2). */
const LEGAL = '[data-legal="true"]';

/** testid.endTurn in apps/web/src/game/contract.ts. */
const END_TURN = "end-turn";

/** ACTION_ERROR in e2e/support/testids.ts: a refused action's reason, relayed verbatim (§9.3). */
const ACTION_ERROR = "action-error";

/** The first legal pile of the fixed point: Copper, free, so the line's buys all name it. */
const COPPER = "jlorejlards-001";

/** The shop's piles the engine lists a buy for, in board order. */
function legalPiles(): Cypress.Chainable<JQuery<HTMLElement>> {
  return cy.get(`[data-testid^="jlards-pile-"]${LEGAL}`);
}

describe("73 Jlards game", () => {
  it("a fixed tapped line pins its bought lists, queue and turn", () => {
    cy.viewport(1280, 720);
    // The dev harness plays both seats to turn 9 by a fixed script, so one address is one board
    // (apps/web/src/routes/dev/jlards.tsx; its jlards.test.ts holds the address fixed).
    cy.visit(ROUTE);
    legalPiles().should("have.length.at.least", 1);

    // p1 buys: the first legal pile, Copper, which costs nothing.
    legalPiles().first().click();
    cy.settled();
    cy.get(ts(jlardsTestid.pile(COPPER))).should("have.attr", "aria-label", "Buy Copper for 0 mana, 29 left");
    cy.get(ts(jlardsTestid.deck)).should("have.text", "Your cards 15");
    cy.get(ts(jlardsTestid.deck)).should("have.attr", "data-count", "15");
    cy.get(ts(jlardsTestid.buys("you"))).should("have.text", "Buys 0");
    legalPiles().should("not.exist");

    // p1 ends the turn and keeps the device: on p2's turn p1's taps queue.
    cy.endTurn({ handOver: false });
    cy.get(".turn-plate").should("contain.text", "Turn 10");
    cy.get(".turn-plate").should("contain.text", "Opponent's turn");
    cy.get(ts(jlardsTestid.premoves)).should("have.attr", "data-state", "queuing");
    cy.get(ts(jlardsTestid.premoves)).should("have.attr", "data-count", "0");
    cy.get(ts(jlardsTestid.premoveNote)).should("have.text", "Opponent's turn: moves you make now are queued");
    cy.get(ts(END_TURN)).should("have.attr", "data-turn-state", "queue");
    cy.get(ts(END_TURN)).should("have.text", "Queue end turn");

    // p1 queues a play, a buy and the turn end, in order.
    cy.get(`[data-testid^="hand-card-"]${LEGAL}`).first().click();
    cy.settled();
    cy.get(`[data-testid^="zone-"]${LEGAL}`).first().click();
    cy.settled();
    legalPiles().first().click();
    cy.settled();
    cy.get(ts(END_TURN)).click();
    cy.settled();
    cy.get(ts(jlardsTestid.premoves)).should("have.attr", "data-count", "3");
    cy.get(ts(jlardsTestid.premoveNote)).should("have.text", "Queued for your turn");
    cy.get(ts(jlardsTestid.premove(1))).should("have.text", "1Play Novice Acolyte");
    cy.get(ts(jlardsTestid.premove(2))).should("have.text", "2Buy Copper");
    cy.get(ts(jlardsTestid.premove(3))).should("have.text", "3End turn");
    cy.get(ts(END_TURN)).should("have.text", "End turn queued");
    cy.get(ts(END_TURN)).should("be.disabled");
    legalPiles().should("not.exist");

    // p2 buys a Copper of their own and ends the turn; handing over starts p1's turn, which runs the queue.
    cy.handOver();
    cy.get(".turn-plate").should("contain.text", "Turn 10");
    cy.get(".turn-plate").should("contain.text", "Your turn");
    cy.get(ts(jlardsTestid.deck)).should("have.text", "Your cards 15");
    cy.get(ts(jlardsTestid.bought)).should("have.text", "Enemy bought 5");
    legalPiles().first().click();
    cy.settled();
    cy.get(ts(jlardsTestid.pile(COPPER))).should("have.attr", "aria-label", "Buy Copper for 0 mana, 28 left");
    cy.get(ts(jlardsTestid.deck)).should("have.text", "Your cards 16");
    cy.get(ts(jlardsTestid.buys("you"))).should("have.text", "Buys 0");
    cy.endTurn();

    // The queue drained into p1's turn and ended it: turn 12, on p2, the queue empty.
    cy.settled();
    cy.get(".turn-plate", { timeout: 30_000 }).should("contain.text", "Turn 12");
    cy.get(".turn-plate").should("contain.text", "Opponent's turn");
    cy.get(ts(END_TURN)).should("have.attr", "data-turn-state", "queue");
    cy.get(ts(END_TURN)).should("have.text", "Queue end turn");
    cy.get(ts(END_TURN)).should("not.be.disabled");
    cy.get(ts(jlardsTestid.premoves)).should("have.attr", "data-state", "queuing");
    cy.get(ts(jlardsTestid.premoves)).should("have.attr", "data-count", "0");
    cy.get(ts(jlardsTestid.premoveNote)).should("have.text", "Opponent's turn: moves you make now are queued");
    cy.get(ts(jlardsTestid.valor("you"))).should("have.attr", "data-valor", "3");
    cy.get(ts(jlardsTestid.valor("opponent"))).should("have.attr", "data-valor", "8");
    cy.get(ts(jlardsTestid.buys("you"))).should("have.text", "Buys 1");
    cy.get(ts(jlardsTestid.buys("opponent"))).should("have.text", "Buys 1");
    cy.get(ts(jlardsTestid.deck)).should("have.text", "Your cards 16");
    cy.get(ts(jlardsTestid.deck)).should("have.attr", "data-count", "16");
    cy.get(ts(jlardsTestid.bought)).should("have.text", "Enemy bought 5");
    cy.get(ts(jlardsTestid.bought)).should("have.attr", "data-count", "5");
    cy.get(ts(jlardsTestid.pile(COPPER))).should("have.attr", "aria-label", "Buy Copper for 0 mana, 27 left");
    cy.get(ts(jlardsTestid.note)).should("be.empty");
    cy.get(ts(ACTION_ERROR)).should("not.exist");
  });
});
