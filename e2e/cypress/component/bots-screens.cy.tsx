// #7863: the bots page and the Automated badge in a browser, where jsdom measures nothing. The page's reads are
// served from fixtures; at every menu size (`MENU_SIZES`, R3728000) the page is no wider than the viewport, a
// minted token shows once and in full, the standing's figures show, and the badge sits on its row's line with
// its owner in the title. bots.test.tsx holds the behaviour; this holds the drawing.

import { AutomatedBadge } from "../../../apps/web/src/bots/AutomatedBadge.tsx";
import BotsPage from "../../../apps/web/src/bots/BotsPage.tsx";
import { automatedTestid, botsTestid } from "../../../apps/web/src/bots/testids.ts";
import { MENU_SIZES } from "../../support/config.ts";

type Size = (typeof MENU_SIZES)[number];

const MINTED = `jkb_${"cd".repeat(32)}`;

const BOT = {
  id: "t1",
  name: "Arena runner with a long name",
  scopes: ["account:read", "play:arena"],
  standing: "throttled",
  createdAt: Date.UTC(2026, 10, 1),
  expiresAt: Date.UTC(2027, 1, 1),
  revokedAt: null,
  lastUsedAt: Date.UTC(2026, 11, 1),
};

const READING = { signal: "refused", value: 125, of: 40, watch: 75, limit: 100, judged: true, level: "breach" };

const HEALTH = {
  standing: { tokenId: "t1", standing: "throttled", strikes: 0, suspendedUntil: null, reasons: [READING], signals: [READING] },
  qualifier: { games: 4, wins: 2, breached: 0, winsNeeded: 3, window: 10, qualified: false },
  arena: { tokenId: "t1", rating: 1042, deviation: 120, games: 7, wins: 4, losses: 3, draws: 0 },
};

function byTestid(testid: string): string {
  return `[data-testid="${testid}"]`;
}

/** Answers the page's reads and its mint; other requests go on to the network. */
function serveFixtures(): void {
  cy.window({ log: false }).then((win) => {
    const passThrough = win.fetch.bind(win);
    cy.stub(win, "fetch").callsFake((input: RequestInfo | URL, init?: RequestInit) => {
      const url = input instanceof win.Request ? input.url : String(input);
      const path = new URL(url, win.location.href).pathname;
      const method = (init?.method ?? "GET").toUpperCase();
      const body =
        path === "/api/account/bots" && method === "POST"
          ? { token: MINTED, bot: { ...BOT, id: "t2", name: "New", standing: "probation" } }
          : path === "/api/account/bots"
            ? { bots: [BOT] }
            : path === "/api/account/bots/t1/standing"
              ? HEALTH
              : undefined;
      if (body === undefined) return passThrough(input, init);
      return Promise.resolve(new win.Response(JSON.stringify(body), { status: 200, headers: { "content-type": "application/json" } }));
    });
  });
}

function expectNoWiderThan(size: Size): void {
  cy.window({ log: false }).should((win) => {
    const where = `${size.label} (${String(size.width)}x${String(size.height)})`;
    expect(win.document.documentElement.scrollWidth, `the document fits ${where}`).to.be.at.most(win.innerWidth);
  });
}

describe("#7863 the bots page and the Automated badge", () => {
  for (const size of MENU_SIZES) {
    it(`draws the token list, its standing and a minted token within ${size.label}`, () => {
      cy.viewport(size.width, size.height);
      serveFixtures();
      cy.mount(<BotsPage token="session-1" live />);
      cy.get(byTestid(botsTestid.row)).should("have.length", 1);
      cy.get(byTestid(botsTestid.reasons)).should("be.visible").and("contain.text", "Refused actions");
      expectNoWiderThan(size);

      cy.get(byTestid(botsTestid.mintName)).type("New");
      cy.get(byTestid(botsTestid.mintSubmit)).click();
      cy.get(byTestid(botsTestid.mintedToken)).should("have.text", MINTED);
      cy.get(byTestid(botsTestid.mintedToken)).then(($token) => {
        // The whole token is on screen to copy: it wraps rather than overflowing its panel.
        const token = $token[0] as HTMLElement;
        expect(token.scrollWidth, "the token wraps inside its box").to.be.at.most(token.clientWidth + 1);
      });
      expectNoWiderThan(size);
    });
  }

  it("puts the badge on its line, with its owner in the title, and draws nothing for an unmarked seat", () => {
    cy.mount(
      <p>
        Rival <AutomatedBadge automated owner="Ada" live /> <span data-testid="unmarked"><AutomatedBadge automated={false} owner="Ada" live /></span>
      </p>,
    );
    cy.get(byTestid(automatedTestid.badge))
      .should("have.length", 1)
      .and("be.visible")
      .and("have.attr", "title", "This player is a bot run by Ada through the Bot API");
    cy.get('[data-testid="unmarked"]').should("be.empty");
    cy.get(byTestid(automatedTestid.badge)).then(($badge) => {
      const line = ($badge[0] as HTMLElement).parentElement?.getBoundingClientRect();
      const badge = ($badge[0] as HTMLElement).getBoundingClientRect();
      expect(badge.height, "the badge is no taller than its line").to.be.at.most((line?.height ?? 0) + 1);
    });
  });
});
