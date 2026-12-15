// 51: the menus' shell (#3728, R3728000, R3728001). At each `MENU_SIZES` size, Home, Play, Collection and Shop are
// one press away in the shell's navigation (a labelled rail over 1024 px, an icon rail down to 601 px, a tab bar
// below), each on its own path, and Friends opens the friends drawer with the path unchanged. The drawer closes on
// Escape, a press outside (its ✕ at 600 px and under) and Back; Chrome's `CloseWatcher` makes Back no close request
// on a computer (R2127000), so Back is pressed on a page loaded without it. `--expose shots=1` also shoots Home, Play
// and Collection (`3728-<screen>-<size>.png`, `E2E_WINDOW_SIZE` in e2e/README.md); pull requests take none (#4485).
// In SMOKE. Networked: needs `E2E=1 cargo run --release -p jackioh-server`.

import { landingTestid } from "../../../apps/web/src/auth/testids.ts";
import { BREAKPOINT_PX } from "../../../apps/web/src/breakpoints.ts";
import { menuShellTestid } from "../../../apps/web/src/shell/testids.ts";
import { MENU_SIZES, accounts, routes, timeouts } from "../../support/config.ts";
import { expectShellNav } from "../../support/shell.ts";
import { COLLECTION_SCREEN, PLAY_HUB, SHOP_STOREFRONT, ts } from "../../support/testids.ts";
import { friendsTestid } from "../../../apps/web/src/together/testids.ts";

/**
 * R109 refuses an account past 300 requests a minute and each size opens about ten screens, so the sizes sign in
 * as the four players in turn, as 38's shell block does: seven sizes as p1 ran it out of its minute, even with 51
 * alone on its server (#3982), and failed spec 55 after it (#4079). Measured, no account takes over 78 requests in
 * any 60 s. 46 and 47 (each all four players, #7306, #7376) can each share 51's server.
 */
const SIGNED_IN = [accounts.p1, accounts.p2, accounts.p3, accounts.p4] as const;

/** The drawer's scrim (game/Dialog.tsx's `drawer`), which covers the window. */
const DRAWER_SCRIM = ".dialog-scrim[data-drawer]";

/** A press outside the drawer: this far in from the window's left edge, on the scrim over the rail. */
const OUTSIDE_X_PX = 8;

/** Marks the page Back is pressed on, so a Back that left it and loaded another is caught. */
const SAME_PAGE = "__jackioh51SamePage";

/** Each of the shell's links, from the landing in this order: where it goes and what that screen draws. */
const DESTINATIONS = [
  { item: menuShellTestid.play, path: routes.play, root: PLAY_HUB },
  { item: menuShellTestid.collection, path: routes.collection, root: COLLECTION_SCREEN },
  { item: menuShellTestid.shop, path: routes.shop, root: SHOP_STOREFRONT },
  { item: menuShellTestid.home, path: routes.landing, root: landingTestid.root },
] as const;

/** The screenshot pass runs only with `--expose shots=1`, as spec 25's does. */
const SHOTS = ["1", "true"].includes(String(Cypress.expose("shots") ?? ""));

/** The screens shot at every size. */
const SHOT_SCREENS = [
  { screen: "home", path: routes.landing, root: landingTestid.root },
  { screen: "play", path: routes.play, root: PLAY_HUB },
  { screen: "collection", path: routes.collection, root: COLLECTION_SCREEN },
] as const;

/** An item of the shell's navigation, never a control of the same testid elsewhere on the screen. */
function navItem(testid: string): Cypress.Chainable<JQuery> {
  return cy.get(ts(menuShellTestid.nav), { timeout: timeouts.view }).find(ts(testid), { timeout: timeouts.view });
}

/** The landing's fan is dealt in (R704): the first test and the Home shot both wait until every card is drawn. */
function fanDealt(): void {
  cy.get(`${ts(landingTestid.fan)} .landing-fan-card--face`, { timeout: timeouts.view }).should(($cards) => {
    expect($cards.length, "the fan holds its cards").to.be.greaterThan(0);
    for (const card of $cards.toArray()) expect(getComputedStyle(card).opacity, "a dealt card").to.eq("1");
  });
}

function openDrawer(): void {
  navItem(friendsTestid.button).click();
  cy.get(ts(friendsTestid.panel), { timeout: timeouts.view }).should("be.visible");
}

function expectDrawerClosed(path: string): void {
  cy.get(ts(friendsTestid.panel)).should("not.exist");
  cy.location("pathname").should("eq", path);
}

/** R2127000: the page as a browser without `CloseWatcher` has it, where an open dialog's history entry takes Back. */
function withoutCloseWatcher(win: Cypress.AUTWindow): void {
  Reflect.deleteProperty(win, "CloseWatcher");
}

describe("51 — the menus' shell (issue #3728)", () => {
  before(() => {
    for (const account of SIGNED_IN) cy.freeAccount(account());
  });

  for (const [index, size] of MENU_SIZES.entries()) {
    const signedIn = SIGNED_IN[index % SIGNED_IN.length] ?? accounts.p1;
    describe(size.label, () => {
      beforeEach(() => {
        cy.viewport(size.width, size.height);
      });

      it("R3728000 Home, Play, Collection, Shop are one tap away and Friends opens in place", () => {
        cy.visitAs(signedIn(), routes.landing());
        cy.get(ts(landingTestid.root), { timeout: timeouts.view }).should("be.visible");
        fanDealt();
        expectShellNav(true);
        for (const { item, path, root } of DESTINATIONS) {
          navItem(item).click();
          cy.location("pathname").should("eq", path());
          cy.get(ts(root), { timeout: timeouts.view }).should("be.visible");
          navItem(item).should("have.attr", "aria-current", "page");
        }
        openDrawer();
        cy.location("pathname").should("eq", routes.landing());
      });

      it("R3728001 the drawer closes on Escape, Back and a tap outside", () => {
        cy.visitAs(signedIn(), routes.collection());
        cy.get(ts(COLLECTION_SCREEN), { timeout: timeouts.view }).should("be.visible");

        openDrawer();
        cy.get("body").type("{esc}");
        expectDrawerClosed(routes.collection());

        openDrawer();
        if (size.width > BREAKPOINT_PX.phone) {
          cy.get(DRAWER_SCRIM).click(OUTSIDE_X_PX, Math.round(size.height / 2));
        } else {
          // At 600 px and under the drawer takes the whole width: its ✕ is the press that closes it.
          cy.get(ts(friendsTestid.close)).click();
        }
        expectDrawerClosed(routes.collection());

        cy.visitAs(signedIn(), routes.collection(), { onBeforeLoad: withoutCloseWatcher });
        cy.get(ts(COLLECTION_SCREEN), { timeout: timeouts.view }).should("be.visible");
        openDrawer();
        cy.window().then((win) => {
          Reflect.set(win, SAME_PAGE, true);
        });
        cy.go("back");
        expectDrawerClosed(routes.collection());
        cy.window().should((win) => {
          expect(Reflect.get(win, SAME_PAGE), "Back closed the drawer and stayed on the page").to.eq(true);
        });
      });

      if (SHOTS) {
        it("R3728000 screenshots", () => {
          for (const { screen, path, root } of SHOT_SCREENS) {
            cy.visitAs(signedIn(), path());
            cy.get(ts(root), { timeout: timeouts.view }).should("be.visible");
            if (screen === "home") fanDealt();
            expectShellNav(true);
            cy.screenshot(`3728-${screen}-${size.label}`, { capture: "viewport", overwrite: true });
          }
        });
      }
    });
  }
});
