// Issue #5480: /stats' header row, where a dev account's Fetch live (R5274000) sits beside Show card text
// (R3324003). The two are one size on one line: the same height and top, font size, padding and radius, with
// Fetch live's lacquer border kept. Measured in a real browser (jsdom has no layout; FetchLive.test.tsx reads
// the stylesheet's text instead) at a phone and a desktop width, and with the longest label it can show.
//
// The mount is the header's own DOM (routes/nav.tsx's `BackLink` line and its extras) under the route's root
// classes, so the tavern's bare-button rule applies to both buttons as it does on the page. Every measurement
// is taken inside a `should` callback so it is retried until the layout has settled after `cy.viewport()`.

import { CardTextButton, cardTextTestid } from "../../../apps/web/src/routes/cardText.tsx";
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
    <div className="app-shell app-shell--wide tavern stats-page">
      <header>
        <nav className="row screen-nav">
          <div className="screen-nav__line">
            <div className="screen-nav__extra">
              <CardTextButton shown={false} onToggle={() => undefined} />
              <FetchLive reload={() => undefined} />
            </div>
          </div>
        </nav>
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
