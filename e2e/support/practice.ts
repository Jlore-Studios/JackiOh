// The practice screen as specs 13 and 40 drive it (#2160): the opening hand kept whole, a prompt's
// first option taken, and the wait through the AI's turns for the human's main phase, all through the
// UI and the DOM.

import { timeouts } from "./config.ts";
import { ANIMATING, PROMPT, PROMPT_SUBMIT, promptOf, promptOptionId, ts } from "./testids.ts";
import { isPicked } from "./ux.ts";
import { testid as gameTestid } from "../../apps/web/src/game/contract.ts";

/** Prompts the human may meet on the way to its main phase: a rare cast-on-draw card's (R58), a card's own question, a Discover. */
const PROMPT_BUDGET = 10;

const ANY_PROMPT_OPTION = `[data-testid^="${promptOptionId("")}"]`;

/** The AI can take whole turns between board settlements. */
export function settledThroughAiTurn(): void {
  cy.get(ANIMATING, { timeout: timeouts.game, log: false }).should("not.exist");
}

/**
 * R9: select every mulligan card, then confirm. `bootTimeout` is how long the spec gives the practice
 * worker to boot before the mulligan shows.
 */
export function keepWholeHand(bootTimeout: number): void {
  cy.get(promptOf("mulligan"), { timeout: bootTimeout }).should("be.visible");
  cy.get(promptOf("mulligan")).within(() => {
    cy.get(ANY_PROMPT_OPTION).each(($option) => {
      if (isPicked($option)) return;
      cy.wrap($option, { log: false }).click();
    });
    cy.get(ts(PROMPT_SUBMIT)).click();
  });
  cy.get(promptOf("mulligan"), { timeout: timeouts.game }).should("not.exist");
  settledThroughAiTurn();
}

function answerFirstOption(): void {
  cy.get(PROMPT).first().within(() => {
    cy.get(ANY_PROMPT_OPTION).first().click();
  });
  cy.get(PROMPT)
    .first()
    .then(($prompt) => {
      submitWhenEnabled($prompt.find(ANY_PROMPT_OPTION).length);
      // An answered mulligan stays up, nothing animating, until the worker's next view swaps it for R265's
      // waiting panel; one per seat (§2.1), so wait it out rather than answer it again as it closes (#8092).
      if ($prompt.attr("data-prompt-kind") === "mulligan") {
        cy.get(promptOf("mulligan"), { timeout: timeouts.game }).should("not.exist");
      }
    });
  settledThroughAiTurn();
}

/**
 * Confirm stays disabled until the prompt's minimum picks land, and the client greys it out with
 * `aria-disabled` alone (never native `disabled`). Keep picking the prompt's further unpicked
 * options until Confirm enables, then click it once; never click while it reads `"true"`.
 */
function submitWhenEnabled(remaining: number): void {
  cy.get(PROMPT)
    .first()
    .then(($prompt) => {
      const submit = $prompt.find(ts(PROMPT_SUBMIT));
      if (submit.length === 0 || submit.attr("aria-disabled") !== "true") {
        if (submit.length > 0) cy.wrap(submit.first()).click();
        return;
      }
      expect(remaining, "the prompt enables Confirm within its option count").to.be.greaterThan(0);
      const next = $prompt
        .find(ANY_PROMPT_OPTION)
        .toArray()
        .find((element) => !isPicked(Cypress.$(element)));
      expect(next, "the prompt has an unpicked option while Confirm stays disabled").to.not.eq(undefined);
      if (next === undefined) return;
      cy.wrap(next).click();
      submitWhenEnabled(remaining - 1);
    });
}

type Waited = "turn" | "prompt" | "over";

function waitForHuman(): Cypress.Chainable<Waited> {
  return cy
    .get("body", { timeout: timeouts.game })
    .should(($body) => {
      const board = $body.find(ts(gameTestid.board));
      const endTurn = $body.find(ts(gameTestid.endTurn));
      const myTurn =
        board.attr("data-active") === "you" &&
        board.attr("data-phase") === "main" &&
        endTurn.length > 0 &&
        !endTurn.is(":disabled");
      const prompt = $body.find(PROMPT).length > 0;
      const over = $body.find(ts(gameTestid.result)).length > 0;
      expect(myTurn || prompt || over, "the human's main phase, a prompt for the human, or a result").to.eq(true);
    })
    .then(($body): Waited => {
      if ($body.find(ts(gameTestid.result)).length > 0) return "over";
      if ($body.find(PROMPT).length > 0) return "prompt";
      return "turn";
    });
}

/** Reach the human main phase, resolving at most PROMPT_BUDGET prompts. */
export function reachHumanTurn(prompts = PROMPT_BUDGET): void {
  waitForHuman().then((waited) => {
    expect(waited, "the game is still on when the human is due to act").to.not.eq("over");
    if (waited === "prompt") {
      expect(prompts, "the human's prompts run out").to.be.greaterThan(0);
      answerFirstOption();
      reachHumanTurn(prompts - 1);
      return;
    }
    cy.settled();
  });
}
