// 66 — Battlegrounds' screens (issue #9260; SPEC §18), with no server: `/dev/battlegrounds` on the e2e build, a game of
// one person against seven bots, the same each time from its seed. The hero pick, the first shop, a find, an augment
// pick and a late shop each fit one screen at every one of `MENU_SIZES`, their controls taking a tap across 44x44 px
// (R2122000) and axe finding nothing serious at the two `viewports`. On the way a card is bought by a drag, played by
// taps, and a refusal read. With `--expose shots=1` the five are pictured, desktop and phone.

import { bgTestid } from "../../../apps/web/src/battlegrounds/testids.ts";
import { expectNoBlockingViolations } from "../../support/a11y.ts";
import { MENU_SIZES, viewports } from "../../support/config.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { emulateTouch, expectHitAreas } from "../../support/hitAreas.ts";
import { ts } from "../../support/testids.ts";
import { dragTo } from "../../support/ux.ts";

/** Mirrors `paths.battlegroundsDev` in apps/web/src/net/navigate.ts. */
const ROUTE = "/dev/battlegrounds";

/** The page loads the engine, then plays the bots' turns on its main thread. */
const BOOT_TIMEOUT = 60_000;

/** This seed's hero offer holds Zephrys, whose power gives a find on round 1. */
const SEED = "bg-10";
const ZEPHRYS = "bg-hero-zephrys";

/** An augment round, by when the bot that played the seat has filled its board. */
const LATE_ROUND = 9;

/** A rounded pixel. */
const SLACK_PX = 1;

/** The screen, and a window over it, show all they hold: no page scroll, nothing cut off, nothing past the edge. */
function expectFits(): void {
  cy.window().should((win) => {
    const { document: doc } = win;
    expect(doc.documentElement.scrollHeight, "the page's height").to.be.at.most(win.innerHeight);
    expect(doc.documentElement.scrollWidth, "the page's width").to.be.at.most(win.innerWidth);
    for (const selector of [ts(bgTestid.screen), ".bg-hero", ".dialog"]) {
      for (const box of doc.querySelectorAll(selector)) {
        expect(box.scrollHeight, `${selector}'s height`).to.be.at.most(box.clientHeight + SLACK_PX);
        expect(box.scrollWidth, `${selector}'s width`).to.be.at.most(box.clientWidth + SLACK_PX);
      }
    }
    // The hand alone scrolls, sideways, inside itself.
    for (const control of doc.querySelectorAll(`${ts(bgTestid.screen)} :is(button, .zone, .bg-tavern .bg-card)`)) {
      const box = control.getBoundingClientRect();
      const name = control.getAttribute("data-testid") ?? control.className;
      expect(box.width * box.height, `${name} is drawn`).to.be.greaterThan(0);
      expect(Math.min(box.left, box.top), `${name} starts inside the window`).to.be.at.least(-SLACK_PX);
      expect(box.right, `${name} ends inside the window`).to.be.at.most(win.innerWidth + SLACK_PX);
      expect(box.bottom, `${name} ends inside the window`).to.be.at.most(win.innerHeight + SLACK_PX);
    }
  });
}

/** One screen at every size: it fits, its controls take a finger, and axe passes it at the two `viewports`. */
function checkScreen(name: string): void {
  for (const size of MENU_SIZES) {
    cy.viewport(size.width, size.height);
    expectFits();
    expectHitAreas(size);
    const shown = Object.values(viewports).find((viewport) => viewport.width === size.width && viewport.height === size.height);
    if (shown === undefined) continue;
    expectNoBlockingViolations(ROUTE);
    evidenceShot(`battlegrounds-${name}-${shown.label}`, { capture: "viewport", overwrite: true });
  }
}

describe("66 Battlegrounds", () => {
  before(() => {
    emulateTouch(true);
  });
  after(() => {
    emulateTouch(false);
  });

  it("the hero pick, the first shop and a find fit every screen", () => {
    cy.visit(`${ROUTE}?seed=${SEED}`);
    cy.get(ts(bgTestid.heroPick), { timeout: BOOT_TIMEOUT }).should("be.visible");
    checkScreen("hero-pick");

    cy.get(ts(bgTestid.hero(ZEPHRYS))).click();
    cy.get(ts(bgTestid.shop), { timeout: BOOT_TIMEOUT }).should("be.visible");
    checkScreen("early-shop");

    // Too little gold, in words.
    cy.get(ts(bgTestid.tierUp)).click();
    cy.get(ts(bgTestid.refusal)).should("contain.text", "Not enough gold");

    // Bought by a drag, played by two taps.
    cy.get(`${ts(bgTestid.tavern)} .bg-card`)
      .first()
      .invoke("attr", "data-testid")
      .then((card = "") => {
        dragTo(ts(card), ts(bgTestid.hand));
        cy.get(`${ts(bgTestid.hand)} ${ts(card)}`).click();
        cy.get(ts(bgTestid.zone("units", 3))).should("have.attr", "data-legal", "true").click();
        cy.get(`${ts(bgTestid.zone("units", 3))} ${ts(card)}`).should("exist");
      });

    cy.get(ts(bgTestid.power)).click();
    cy.get(ts(bgTestid.find)).should("be.visible");
    checkScreen("find");
    cy.get(ts(bgTestid.findClose)).click();
    cy.get(ts(bgTestid.find)).should("not.exist");
    cy.get(ts(bgTestid.findOpen)).click();
    cy.get(`${ts(bgTestid.find)} .bg-card`).first().click();
    cy.get(ts(bgTestid.find)).should("not.exist");

    // Ready, the fight's result, and the next shop.
    cy.get(ts(bgTestid.ready)).click();
    cy.get(ts(bgTestid.next), { timeout: BOOT_TIMEOUT }).click();
    cy.get(`${ts(bgTestid.shop)} h1`, { timeout: BOOT_TIMEOUT }).should("have.text", "Round 2");
  });

  it("the augment pick and a late shop fit every screen", () => {
    cy.visit(`${ROUTE}?seed=${SEED}&skip=${String(LATE_ROUND)}`);
    cy.get(ts(bgTestid.augments), { timeout: BOOT_TIMEOUT }).should("be.visible");
    checkScreen("augment-pick");

    cy.get(`${ts(bgTestid.augments)} .button-primary`).first().click();
    cy.get(ts(bgTestid.augments)).should("not.exist");
    cy.get(`${ts(bgTestid.shop)} .bg-row[data-area="units"] .bg-card`).should("have.length", 5);
    checkScreen("late-shop");
  });
});
