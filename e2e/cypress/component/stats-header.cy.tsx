// Issue #5480: /stats' header row, where a dev account's Fetch live (R5274000) sits beside Show card text
// (R3324003). The two are one size on one line: the same height and top, font size, padding and radius, with
// Fetch live's lacquer border kept. Measured in a real browser (jsdom has no layout; FetchLive.test.tsx reads
// the stylesheet's text instead) at a phone and a desktop width, and with the longest label it can show.
//
// The mount is the header as routes/stats.tsx draws it: the real `BackLink` with the page's title, the
// current-patch pill, Show card text and Fetch live, under the route's root classes, so the tavern's
// bare-button rule applies to both buttons as it does on the page. Every measurement is taken inside a
// `should` callback so it is retried until the layout has settled after `cy.viewport()`.

import { CardTextButton, cardTextTestid } from "../../../apps/web/src/routes/cardText.tsx";
import { BackLink } from "../../../apps/web/src/routes/nav.tsx";
import { FetchLive } from "../../../apps/web/src/stats/FetchLive.tsx";
import { statsTestid } from "../../../apps/web/src/stats/testids.ts";
import { type MeResponse } from "../../../apps/web/src/net/api.ts";
import { keepRead } from "../../../apps/web/src/net/readCache.ts";
import { writeSession } from "../../../apps/web/src/net/session.ts";
import "../../../apps/web/src/auth/tavern.css";
import "../../../apps/web/src/routes/top-bar.css";
import "../../../apps/web/src/routes/stats.css";
import "../../../apps/web/src/tabs/tabs.css";

const TOKEN = "token-1";
/** The touch-target floor (B29) both buttons keep. */
const TOUCH_PX = 44;
/** The top bar's phone breakpoint (routes/top-bar.css). */
const PHONE_MAX_PX = 600;
/** How far from the viewport's edge the row's end may sit (the page's side padding). */
const END_SLACK_PX = 40;
/** Subpixel slack for edges the browser rounds. */
const EPSILON = 0.5;

const VIEWPORTS = [
  { label: "phone", width: 390, height: 844, longLabelFits: false },
  { label: "desktop", width: 1280, height: 720, longLabelFits: true },
] as const;

const ME: MeResponse = {
  profile: { id: "p1", status: "active" },
  needsInviteCode: false,
  emailVerified: true,
  currentMatchId: null,
  email: null,
  isDev: true,
};

function ts(testid: string): string {
  return `[data-testid="${testid}"]`;
}

function Header(): React.ReactElement {
  return (
    <div className="app-shell app-shell--wide tavern stats-page one-screen">
      <header>
        <BackLink title="Statistics">
          <span className="stats-current-patch" data-testid={statsTestid.currentPatch}>
            Current patch v0.7.1
          </span>
          <CardTextButton shown={false} onToggle={() => undefined} />
          <FetchLive reload={() => undefined} />
        </BackLink>
      </header>
      <div data-testid="lacquer-probe" style={{ color: "var(--pal-lacquer-400)" }} />
    </div>
  );
}

function buttons(): { card: HTMLElement; fetch: HTMLElement } {
  return {
    card: Cypress.$(ts(cardTextTestid.toggle))[0] as HTMLElement,
    fetch: Cypress.$(ts(statsTestid.fetchLive))[0] as HTMLElement,
  };
}

/**
 * `sameTop` is false for the failure label on a phone: "Couldn't fetch live. Try again" is wider than the room
 * the row has left beside Show card text, so the row's `flex-wrap` puts it on the line below (it never wraps
 * its own text, so it is never taller).
 */
function expectSameRow(sameTop = true): void {
  const { card, fetch } = buttons();
  const a = card.getBoundingClientRect();
  const b = fetch.getBoundingClientRect();
  expect(b.height, "height").to.be.closeTo(a.height, EPSILON);
  if (sameTop) expect(b.top, "top").to.be.closeTo(a.top, EPSILON);
  expect(b.height, "touch target").to.be.at.least(TOUCH_PX);
  expect(getComputedStyle(fetch).marginTop, "margin-top").to.equal("0px");
}

describe("#5480 Fetch live beside Show card text on /stats", () => {
  for (const { label, width, height, longLabelFits } of VIEWPORTS) {
    describe(`${label} (${String(width)}x${String(height)})`, () => {
      beforeEach(() => {
        // Cypress clears the tab's storage between tests, so the dev gate's session and kept account are set each time.
        writeSession({ accessToken: TOKEN });
        keepRead(TOKEN, "/api/auth/me", ME);
        cy.viewport(width, height);
        cy.mount(<Header />);
        cy.get(ts(statsTestid.fetchLive)).should("be.visible");
      });

      it("Fetch live is the height and top of Show card text", () => {
        cy.get(ts(statsTestid.fetchLive)).should(() => {
          expectSameRow();
        });
      });

      it("the current-patch pill stays on screen, above the buttons on a phone and beside them on a desktop", () => {
        cy.get(ts(statsTestid.fetchLive)).should(() => {
          const pill = Cypress.$(ts(statsTestid.currentPatch))[0]?.getBoundingClientRect();
          const card = buttons().card.getBoundingClientRect();
          expect(pill, "pill").to.not.equal(undefined);
          if (pill === undefined) return;
          expect(pill.left, "pill left").to.be.at.least(0);
          expect(pill.right, "pill right").to.be.at.most(width);
          if (width <= PHONE_MAX_PX) expect(pill.bottom, "pill above the buttons").to.be.at.most(card.top);
          else expect(pill.top + pill.height / 2, "pill on the buttons' line").to.be.within(card.top, card.bottom);
        });
      });

      it("Fetch live's font size, padding and border radius equal Show card text's, and its colours are the lacquer ones", () => {
        cy.get(ts(statsTestid.fetchLive)).should(() => {
          const { card, fetch } = buttons();
          const a = getComputedStyle(card);
          const b = getComputedStyle(fetch);
          for (const property of [
            "fontSize",
            "fontFamily",
            "paddingTop",
            "paddingRight",
            "paddingBottom",
            "paddingLeft",
            "borderTopLeftRadius",
          ] as const) {
            expect(b[property], property).to.equal(a[property]);
          }
          const probe = getComputedStyle(Cypress.$(ts("lacquer-probe"))[0] as HTMLElement).color;
          expect(b.borderTopColor, "border colour").to.equal(probe);
        });
      });

      it("Fetch live stays the height of Show card text with its longest label, and its top where the row has room", () => {
        cy.intercept("POST", "/api/dev/stats-refresh", { statusCode: 500, body: {} });
        cy.get(ts(statsTestid.fetchLive)).click();
        cy.get(ts(statsTestid.fetchLive)).should("have.text", "Couldn't fetch live. Try again");
        cy.get(ts(statsTestid.fetchLive)).should(() => {
          expectSameRow(longLabelFits);
        });
      });
    });
  }
});

// A player's row holds no Fetch live, so the phone rule that gives the pill its own line must not touch it:
// the pill and Show card text keep their one end-aligned line, as before #5480.
describe("#5480 a non-dev account's /stats header row is unchanged", () => {
  for (const { label, width, height } of VIEWPORTS) {
    it(`${label} (${String(width)}x${String(height)}): the pill and Show card text share one end-aligned line`, () => {
      writeSession({ accessToken: TOKEN });
      keepRead(TOKEN, "/api/auth/me", { ...ME, isDev: false });
      cy.viewport(width, height);
      cy.mount(<Header />);
      cy.get(ts(cardTextTestid.toggle)).should("be.visible");
      cy.get(ts(statsTestid.fetchLive)).should("not.exist");
      cy.get(ts(cardTextTestid.toggle)).should(() => {
        const pill = (Cypress.$(ts(statsTestid.currentPatch))[0] as HTMLElement).getBoundingClientRect();
        const card = buttons().card.getBoundingClientRect();
        expect(pill.top + pill.height / 2, "pill on the button's line").to.be.within(card.top, card.bottom);
        expect(pill.right, "pill before the button").to.be.at.most(card.left);
        // On a desktop the shell is narrower than the viewport, so only the phone's edge is the row's end.
        if (width <= PHONE_MAX_PX) expect(card.right, "button at the row's end").to.be.at.least(width - END_SLACK_PX);
      });
    });
  }
});
