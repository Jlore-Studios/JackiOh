// #8546: the daily e2e run's spec 12 found the page 412px wide at 390x844. A card had just left the middle of the
// viewer's hand at 1280x720, where the fan has room to spare, so the cards after it closed up leftwards and
// handSpring.ts set them back 44px (half a desktop step) on their `translate` transition. CI's headless Chrome drew no
// frame, so the transition never moved: the last card stayed 44px right of its place through the resize to a phone,
// where the fan fills the row, and through the whole 8s retry. A transition moves only on a frame, but a
// timer runs without one. This spec stops every animation's clock with the DevTools protocol, which stands for a
// browser that draws no frame, springs the hand, resizes to a phone and holds the page to the phone's width.
// #8662: the same failure came back with #8546's timer in place, so its second case stops the timer too (`cy.clock`): the
// hand wears `data-springing` while a card springs, and board.css cuts what passes its sides, so the page stays a phone's
// width even with the last card still out.

import type { ReactElement } from "react";

import { CATALOG } from "@jackioh/cards";
import { resetCosmeticsForTests } from "../../../apps/web/src/cards/cosmetics.ts";
import { CatalogContext, lookupFromDefs } from "../../../apps/web/src/game/catalog.ts";
import Game from "../../../apps/web/src/game/Game.tsx";
import { HAND_SPRINGING_MARK } from "../../../apps/web/src/game/handSpring.ts";
import { __resetSettingsForTests } from "../../../apps/web/src/settings/index.ts";
import { baseView, card, emptySide, resetIds } from "../../../apps/web/src/test/fixtures.ts";
import type { PlayerView } from "@jackioh/shared";
import { must } from "../../support/layout.ts";

const DESKTOP = { width: 1280, height: 720 } as const;
const PHONE = { width: 390, height: 844 } as const;

/** Eight cards: room to spare at 1280x720, and the seven left after one goes fill a phone's row. */
const HAND = ["core-002", "core-003", "core-004", "core-005", "core-006", "core-007", "core-008", "core-009"] as const;

/** The card that leaves: one from the middle, so the cards after it close up leftwards by half a step. */
const LEAVING = 4;

/** A view whose hand is the cards of `HAND` that `keep` keeps, each with an instance id of its own. */
function handView(keep: (index: number) => boolean): PlayerView {
  resetIds();
  return baseView({
    you: emptySide("p1", {
      hand: HAND.flatMap((defId, i) => (keep(i) ? [card({ instanceId: `hand-${String(i)}`, defId })] : [])),
    }),
    opponent: emptySide("p2", { hand: { count: 5 } }),
  });
}

function game(view: PlayerView): ReactElement {
  return (
    <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
      <div className="app-shell app-shell--wide">
        <Game view={view} legal={[]} onAction={() => undefined} />
      </div>
    </CatalogContext.Provider>
  );
}

/** Every animation's clock in the page runs at `rate` (0 stops it, 1 is real time). */
function animationClock(rate: number): void {
  cy.then(() =>
    Cypress.automation("remote:debugger:protocol", {
      command: "Animation.setPlaybackRate",
      params: { playbackRate: rate },
    }),
  );
}

function clean(): void {
  localStorage.clear();
  __resetSettingsForTests();
  resetCosmeticsForTests();
}

/**
 * Mounts the hand at 1280x720, lets one spring play out, stops every animation's clock (and with `stopTimers`, the page's
 * timers, so #8546's timer cannot end the spring either), takes a card from the middle and resizes to a phone.
 */
function springAndStop(stopTimers: boolean): void {
  cy.mount(game(handView((i) => i < HAND.length - 1))).then(({ rerender }) => {
    // The hook reads the places it springs from when the hand changes, and the mount's first layout is not the
    // fan's last, so the hand changes once (a card drawn) and that spring plays out before the clock stops.
    cy.get(".hand-you .hand-slot").should("have.length", HAND.length - 1);
    cy.then(() => rerender(game(handView(() => true))));
    cy.get(".hand-you .hand-slot").should("have.length", HAND.length);
    cy.get(".hand-you .hand-slot").should(($slots) => {
      for (const slot of $slots.toArray()) expect(getComputedStyle(slot).translate, "no spring in flight").to.eq("none");
    });
    animationClock(0);
    if (stopTimers) cy.clock();
    cy.then(() => rerender(game(handView((i) => i !== LEAVING))));
  });
  cy.get(".hand-you .hand-slot").should("have.length", HAND.length - 1);

  cy.viewport(PHONE.width, PHONE.height);
}

describe("#8546 the viewer's hand fan after a resize", () => {
  beforeEach(() => {
    clean();
    cy.viewport(DESKTOP.width, DESKTOP.height);
  });

  // The clock runs again for the next spec: the browser is the same one for the whole run.
  afterEach(() => {
    animationClock(1);
  });

  after(clean);

  it("#8546 hand fan stays inside a phone viewport after a resize, though the browser draws no frame while a card springs", () => {
    springAndStop(false);
    cy.document().should((doc) => {
      expect(doc.defaultView?.innerWidth, "the viewport is a phone's").to.eq(PHONE.width);
      const slots = Array.from(doc.querySelectorAll(".hand-you .hand-slot"));
      const last = must(slots.at(-1), "the hand's last card");
      expect(Math.ceil(last.getBoundingClientRect().right), "the hand's last card is on the screen").to.be.at.most(
        PHONE.width,
      );
      expect(doc.documentElement.scrollWidth, "the document fits the phone").to.be.at.most(PHONE.width);
      expect(doc.body.scrollWidth, "the body fits the phone").to.be.at.most(PHONE.width);
    });
  });

  it("#8662 hand fan stays inside a phone viewport after a resize, though neither a frame nor the spring's timer ends a card's spring", () => {
    springAndStop(true);
    cy.document().should((doc) => {
      expect(doc.defaultView?.innerWidth, "the viewport is a phone's").to.eq(PHONE.width);
      const hand = must(doc.querySelector(".hand-you"), "the viewer's hand");
      const slots = Array.from(hand.querySelectorAll(".hand-slot"));
      const last = must(slots.at(-1), "the hand's last card");
      // The spring is still in flight: the last card stands out of its place, past the hand's side.
      expect(getComputedStyle(last).translate, "the last card's spring is still in flight").to.not.eq("none");
      expect(last.getBoundingClientRect().right, "the last card stands past the hand's side").to.be.greaterThan(
        hand.getBoundingClientRect().right,
      );
      expect(hand.hasAttribute(HAND_SPRINGING_MARK), "the hand is marked while its card springs").to.eq(true);
      expect(doc.documentElement.scrollWidth, "the document fits the phone").to.be.at.most(PHONE.width);
      expect(doc.body.scrollWidth, "the body fits the phone").to.be.at.most(PHONE.width);
    });
  });
});
