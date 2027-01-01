// 76: Jlore Jlards at its first complexity level, with no server (issue #10807; SPEC §19.9, R10807001): picked on the
// setup of a game against the AI, the game's shop sells no Radiant copy and has no Prophet pile, on a desktop and on a
// phone, where the shop is a sheet. A Copper bought shows that the shop that stands there is the one in play.

import { testid as gameTestid } from "../../../apps/web/src/game/contract.ts";
import { jlardsTestid } from "../../../apps/web/src/jlards/testids.ts";
import { practiceTestid } from "../../../apps/web/src/practice/testids.ts";
import { preferReducedMotion, timeouts } from "../../support/config.ts";
import { COPPER_PILE } from "../../support/jlards.ts";
import { ts } from "../../support/testids.ts";

const BOOT_TIMEOUT = 60_000;
const LEVEL = 1;
const SCREENS = [
  { name: "a desktop", width: 1280, height: 720, sheet: false },
  { name: "a phone", width: 390, height: 844, sheet: true },
] as const;
/** Four Resource, three Valor and ten draft piles: what a shop with no Prophet pile holds (§19.3). */
const PILES = 17;

describe("76 Jlore Jlards at level 1", () => {
  for (const screen of SCREENS) {
    it(`R10807001 on ${screen.name}, a level 1 game against the AI has no Radiant switch and no Prophet pile`, () => {
      cy.viewport(screen.width, screen.height);
      cy.visit("/jlards/practice?seat=p1", { onBeforeLoad: preferReducedMotion });
      cy.get(ts(jlardsTestid.complexityLevel(LEVEL)), { timeout: BOOT_TIMEOUT }).check();
      cy.get(ts(jlardsTestid.complexity)).should("have.attr", "data-value", String(LEVEL));
      cy.get(ts(practiceTestid.start)).click();

      cy.get(ts(gameTestid.board), { timeout: BOOT_TIMEOUT }).should("have.attr", "data-active", "you");
      if (screen.sheet) cy.get(ts(jlardsTestid.toggle)).click();
      cy.get(ts(jlardsTestid.shop), { timeout: timeouts.view }).should("be.visible").within(() => {
        cy.get(`[data-testid^="${jlardsTestid.pile("")}"]`).should("have.length", PILES);
        cy.get('[data-kind="prophet"]').should("not.exist");
        cy.get(ts(jlardsTestid.radiant)).should("not.exist");
      });
      for (const side of ["you", "opponent"] as const) {
        cy.get(ts(jlardsTestid.valor(side))).should("exist");
        cy.get(ts(jlardsTestid.prophet(side))).should("not.exist");
      }

      cy.get(COPPER_PILE).should("have.attr", "data-legal", "true").click();
      cy.get(ts(jlardsTestid.buys("you"))).should("contain.text", "0");
    });
  }
});
