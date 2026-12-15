// 62 — every screen by keyboard and screen reader (issue #7363), with no server. R7363000: each screen has one
// `main` landmark; R7363001: one `h1`, a board's hidden. axe's landmark and heading rules (`AXE_STRUCTURE_RULES`,
// support/a11y.ts) are moderate, so spec 38 passes them: this spec fails on any of them, and on the serious or
// critical violations spec 38 does where no exception names the screen. R7363003: the mulligan, and a play begun
// from the keyboard, take the focus as they open; R7363002: a card played, or End turn pressed, by keyboard leaves
// the focus on the board, never on the page. A key is Cypress's event on the focused element, as spec 38's keyboard
// play sends it; a press of a button is its keydown and the click it makes, with no pointer event between.

import { landingTestid, loginTestid } from "../../../apps/web/src/auth/testids.ts";
import { testid as gameTestid } from "../../../apps/web/src/game/contract.ts";
import { FOCUS_HOME } from "../../../apps/web/src/game/focusKeeper.ts";
import { patchTestid } from "../../../apps/web/src/patches/testids.ts";
import { practiceTestid } from "../../../apps/web/src/practice/testids.ts";
import { AXE_STRUCTURE_RULES, expectNoBlockingViolations, expectNoViolationsOf } from "../../support/a11y.ts";
import { routes, seedFor, timeouts } from "../../support/config.ts";
import { DEALING, GAME, cardId, handCardId, promptOf, ts } from "../../support/testids.ts";
import type { ActionBody } from "../../support/types.ts";

const SEED = seedFor("62-keyboard-and-landmarks");
const DECKS = { a: "01-aggro-a", b: "01-aggro-b" } as const;
/** BUILD M5-T1's desktop size, as spec 38's labels are named at. */
const DESKTOP = { width: 1280, height: 720 } as const;
/** A lit zone of the player's own Unit row, as a play's zone pick lights them. */
const OWN_UNIT_ZONE = /^zone-you-units-[1-5]$/;
/** Practice's setup is a lazy screen whose first load can outlast `timeouts.view` on a busy runner, as spec 38's board does. */
const LAZY_SCREEN_TIMEOUT = 60_000;

/** The opening deal flies the hand over the deck pile: the checks see the cards where they rest. */
function dealt(): void {
  cy.get(DEALING, { timeout: timeouts.animation, log: false }).should("not.exist");
}

/** R7363000, R7363001: one `main`, one `h1`, and axe's rules for both. */
function expectStructure(route: string): void {
  cy.get("main").should("have.length", 1);
  cy.get("h1").should("have.length", 1);
  expectNoViolationsOf(route, AXE_STRUCTURE_RULES);
}

/** The device follows the seat that answered the last mulligan: hand it to the seat to act. */
function toActiveSeat(): void {
  cy.gameState().then((state) => {
    cy.jackioh().then((handle) => {
      if (handle.seat !== state.active) cy.handOver();
    });
  });
  dealt();
  cy.settled();
}

/** What Tab stops on, as the browser takes it: a control, or anything with a tabindex of 0 or more. */
const TABBABLE =
  'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
/** The opening hand may hold no unit its mana pays for: end turns, at most this many, until it does. */
const TURNS_TO_A_UNIT = 6;

/** A unit in the acting seat's hand with two Unit lanes or more on offer, so its play asks for its zone. */
function unitToPlay(turnsLeft: number): Cypress.Chainable<string | undefined> {
  return cy.jackioh().then((handle) => {
    const plays = (handle.legal?.() ?? []).filter(
      (body): body is Extract<ActionBody, { type: "play" }> =>
        body.type === "play" &&
        body.zone?.row === "units" &&
        body.targets === undefined &&
        body.tributes === undefined &&
        body.modes === undefined,
    );
    const id = plays.map((play) => play.instanceId).find((candidate) => plays.filter((play) => play.instanceId === candidate).length > 1);
    if (id !== undefined || turnsLeft === 0) return cy.wrap(id, { log: false });
    cy.endTurn();
    return unitToPlay(turnsLeft - 1);
  });
}

function focusedTestid(): Cypress.Chainable<string> {
  return cy.focused().then(($el) => $el.attr("data-testid") ?? $el.prop("tagName"));
}

describe("62 — one main landmark and one h1 on every screen (R7363000, R7363001)", () => {
  beforeEach(() => {
    cy.viewport(DESKTOP.width, DESKTOP.height);
  });

  it("R7363000 R7363001 the landing page", () => {
    cy.visit("/");
    cy.get(ts(landingTestid.root), { timeout: timeouts.view }).should("be.visible");
    expectStructure("/");
  });

  it("R7363000 R7363001 sign-in", () => {
    cy.visit(routes.login());
    cy.get(ts(loginTestid.form), { timeout: timeouts.view }).should("be.visible");
    expectStructure("/login");
    expectNoBlockingViolations("/login");
  });

  it("R7363000 R7363001 the almanac and the patch notes, whose bodies the title names", () => {
    cy.visit("/almanac");
    cy.get(ts("almanac"), { timeout: timeouts.view }).should("be.visible");
    expectStructure("/almanac");
    cy.get("section[aria-labelledby]").should("have.length.at.least", 1);

    cy.visit("/patch-notes");
    cy.get(ts(patchTestid.screen), { timeout: timeouts.view }).should("be.visible");
    expectStructure("/patch-notes");
  });

  it("R7363000 R7363001 practice's setup", () => {
    cy.visit("/practice");
    cy.get(ts(practiceTestid.setup), { timeout: LAZY_SCREEN_TIMEOUT }).should("be.visible");
    expectStructure("/practice");
    expectNoBlockingViolations("/practice");
  });

  it("R7363000 R7363001 the hotseat board, whose h1 is hidden", () => {
    cy.seedGame({ seed: SEED, ...DECKS });
    cy.get(ts(GAME), { timeout: timeouts.view }).should("be.visible");
    dealt();
    cy.settled();
    expectStructure("hotseat board");
    cy.get("h1.game-heading").should("have.length", 1);
    expectNoBlockingViolations("hotseat board");
  });
});

describe("62 — the board by keyboard (R7363002, R7363003)", () => {
  beforeEach(() => {
    cy.viewport(DESKTOP.width, DESKTOP.height);
  });

  it("R7363003 the mulligan opens with its first card focused", () => {
    cy.seedGame({ seed: SEED, ...DECKS, mulligan: "manual" });
    cy.get(promptOf("mulligan"), { timeout: timeouts.view }).should("be.visible");
    cy.focused().should("match", '[data-testid^="prompt-option-"]');
    cy.focused().closest(promptOf("mulligan")).should("exist");
    cy.keepMulligans();
  });

  it("R7363003 R7363002 a card played by keyboard: its zones take the focus, Tab walks them, and the focus comes back to the hand", () => {
    cy.seedGame({ seed: SEED, ...DECKS });
    toActiveSeat();
    unitToPlay(TURNS_TO_A_UNIT).then((id) => {
      expect(id, `a unit with two legal lanes within ${String(TURNS_TO_A_UNIT)} turns`).to.not.eq(undefined);
      if (id === undefined) return;
      cy.get(ts(handCardId(id))).focus().type("{enter}");
      focusedTestid().should("match", OWN_UNIT_ZONE);
      // Tab walks the other lit zones: the next stop in the page's Tab order is one of them.
      cy.document().then((doc) => {
        const stops = [...doc.querySelectorAll<HTMLElement>(TABBABLE)].filter((el) => el.offsetParent !== null);
        const next = stops[stops.indexOf(doc.activeElement as HTMLElement) + 1];
        expect(next?.dataset.testid ?? "", "the next Tab stop").to.match(OWN_UNIT_ZONE);
      });
      focusedTestid().then((zone) => {
        cy.focused().type("{enter}");
        cy.settled();
        cy.get(ts(zone)).find(ts(cardId(id)), { timeout: timeouts.view }).should("exist");
        cy.get(ts(handCardId(id))).should("not.exist");
        focusedTestid().should("match", /^hand-card-/);
      });
    });
  });

  it("R7363002 End turn pressed by keyboard leaves the focus on the turn's place, named by whose turn it is", () => {
    cy.seedGame({ seed: SEED, ...DECKS });
    toActiveSeat();
    // A key's press of a button: its keydown, then the click it makes, with no pointer between.
    cy.get(ts(gameTestid.endTurn), { timeout: timeouts.view })
      .should("not.be.disabled")
      .focus()
      .trigger("keydown", { key: "Enter" })
      .trigger("click", { eventConstructor: "MouseEvent" });
    cy.settled();
    cy.focused().should("have.attr", FOCUS_HOME, "turn").and("have.attr", "role", "group").and("have.attr", "aria-label");
    cy.get("body").should(($body) => {
      expect($body[0]?.ownerDocument.activeElement, "the focus is not on the page").to.not.eq($body[0]);
    });
  });
});
