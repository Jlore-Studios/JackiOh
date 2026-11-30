// R5389000: one motion budget for every looping card decoration, in a real browser. The full fixture board, every unit
// and every own hand card glowing beside six face-down backs, holds more decorated cards than MOTION_LOOP_MAX looping
// animations; `document.getAnimations()` counts the running infinite ones the budget holds, which never pass it, and
// the cards past it keep theirs paused where they stand. The ranking and the holds are loopBudget.test.tsx's.

import { MOTION_LOOP_MAX } from "../../../apps/web/src/cards/constants.ts";
import { MOTION_LOOP_KEYFRAMES } from "../../../apps/web/src/cards/motionSlots.ts";
import Board from "../../../apps/web/src/game/Board.tsx";
import { testid } from "../../../apps/web/src/game/contract.ts";
import { fullBoardView } from "../../../apps/web/src/test/fixtures.ts";

/** The infinite CSS animations of `doc` running one of the budget's keyframes, in `state`. */
function budgetedLoops(doc: Document, state: AnimationPlayState): Animation[] {
  return doc.getAnimations().filter((animation) => {
    if (!(animation instanceof CSSAnimation)) return false;
    return (
      animation.playState === state &&
      animation.effect?.getTiming().iterations === Infinity &&
      MOTION_LOOP_KEYFRAMES.includes(animation.animationName)
    );
  });
}

describe("R5389000 the shared loop budget on a full board", () => {
  it("R5389000 a board with more decorated cards than MOTION_LOOP_MAX runs at most MOTION_LOOP_MAX looping decoration animations", () => {
    const view = fullBoardView();
    const units = [...view.you.units, ...view.opponent.units].filter((unit) => unit !== null);
    const hand = Array.isArray(view.you.hand) ? view.you.hand : [];
    const ids = new Set([...units.map((unit) => testid.card(unit.instanceId)), ...hand.map((entry) => testid.handCard(entry.instanceId))]);
    cy.viewport(1280, 720);
    cy.mount(
      <div className="app-shell app-shell--wide">
        <Board view={view} highlight={{ legal: ids, selected: new Set(), glow: ids }} />
      </div>,
    );
    cy.get("[data-loop-motion]").should("have.length.greaterThan", MOTION_LOOP_MAX);
    // Every host has settled into its slot or its hold before the count.
    cy.get('[data-loop-motion="on"]').should("have.length.greaterThan", 0);
    cy.get('[data-loop-motion="held"]').should("have.length.greaterThan", 0);
    cy.document().then((doc) => {
      const running = budgetedLoops(doc, "running");
      cy.log(`running looping decorations: ${String(running.length)}`);
      expect(running.length, "some looping decorations run").to.be.greaterThan(0);
      expect(running.length, "the running looping decorations stay within MOTION_LOOP_MAX").to.be.at.most(MOTION_LOOP_MAX);
      // The held cards' loops are paused where they stand, still drawn.
      expect(budgetedLoops(doc, "paused").length, "the held loops are paused").to.be.greaterThan(0);
      for (const host of doc.querySelectorAll('[data-loop-motion="held"]')) {
        for (const animation of host.getAnimations({ subtree: true })) {
          if (animation instanceof CSSAnimation && MOTION_LOOP_KEYFRAMES.includes(animation.animationName)) {
            expect(animation.playState, `${animation.animationName} on a held card`).to.eq("paused");
          }
        }
      }
    });
  });
});
