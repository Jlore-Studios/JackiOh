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
  settledThroughAiTurn();
}

/** A greyed Confirm carries `aria-disabled`, never `disabled` (Prompt.tsx), as tutorial.ts's `submitIfStillOpen` reads it. */
function confirmEnabled($prompt: JQuery<HTMLElement>): JQuery<HTMLElement> | null {
  const submit = $prompt.find(ts(PROMPT_SUBMIT));
  return submit.length > 0 && submit.attr("aria-disabled") !== "true" ? submit.first() : null;
}

/** Confirm the open prompt, picking its next unpicked option while Confirm stays greyed (one with no Confirm was answered). */
function confirmOpenPrompt(picks: number): void {
  cy.get("body").then(($body) => {
    const $prompt = $body.find(PROMPT).first();
    if ($prompt.find(ts(PROMPT_SUBMIT)).length === 0) return;
    const submit = confirmEnabled($prompt);
    if (submit !== null) {
      cy.wrap(submit).click();
      return;
    }
    const next = $prompt
      .find(ANY_PROMPT_OPTION)
      .toArray()
      .map((option) => Cypress.$(option))
      .find(($option) => !isPicked($option));
    if (next === undefined || picks <= 0) return;
    cy.wrap(next).click();
    confirmOpenPrompt(picks - 1);
  });
}

function answerFirstOption(): void {
  cy.get(PROMPT)
    .first()
    .then(($prompt) => {
      const options = $prompt.find(ANY_PROMPT_OPTION);
      cy.wrap(options.first()).click();
      confirmOpenPrompt(options.length);
    });
  settledThroughAiTurn();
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
