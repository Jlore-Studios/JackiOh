// 46: every menu fits one screen (#1581, part of #1576, R1581000). Each test opens a menu at each of `MENU_SIZES`
// (support/config.ts, R3728000) and asserts the document scrolls neither way, but the tavern home
// (`LANDING_SCREENS`); long lists scroll inside the menu. A menu in the shell draws its navigation in the window
// (`expectShellNav`). Not asked: the boards and the legal pages (spec 38). Daily only (#4092): it is not in SMOKE
// in scripts/shard-specs.mjs. Networked: needs `E2E=1 cargo run --release -p jackioh-server`.

import {
  consentTestid,
  inviteTestid,
  landingTestid,
  loginTestid,
  resetTestid,
  shellTestid,
} from "../../../apps/web/src/auth/testids.ts";
import { patchTestid } from "../../../apps/web/src/patches/testids.ts";
import { practiceTestid } from "../../../apps/web/src/practice/testids.ts";
import { menuShellTestid } from "../../../apps/web/src/shell/testids.ts";
import { statsTestid } from "../../../apps/web/src/stats/testids.ts";
import { SERIES_MAX_GAMES, SERIES_PICK_SECONDS, SERIES_WINS_NEEDED } from "../../../apps/web/src/wire/serverConfig.ts";
import { allCardIds, cardId } from "../../support/cards.ts";
import { MENU_SIZES, accounts, apiUrl, constants, routes, timeouts, type E2EAccount, type MenuSize } from "../../support/config.ts";
import { asStatsDev, visitStatsFigures } from "../../support/stats.ts";
import {
  COLLECTION_DECKS,
  COLLECTION_GRID,
  COLLECTION_JLORE,
  COLLECTION_SCREEN,
  NAV_BACK,
  PLAY_HUB,
  PLAY_SIGN_IN,
  REPLAYS_ROOT,
  SERIES_SCORE,
  SHOP_CATEGORY_FEATURED,
  SHOP_CATEGORY_PACKS,
  SHOP_PANEL,
  SHOP_STOREFRONT,
  deckRowId,
  ts,
} from "../../support/testids.ts";
import { asPending, expectShellNav } from "../../support/shell.ts";
import { expectBackLinkBarOrder, expectDestinationBarOrder, expectLandingCornerOrder } from "../../support/topBar.ts";
import { SETTINGS_OPEN_NAV, SETTINGS_PANEL } from "../../support/ux.ts";
import {
  CARD_POOL,
  DB_SIDEBAR,
  DECK_COMPARE_SELECT,
  DECK_DELETE,
  DECK_EDITOR,
  DECK_LIST,
  DECK_NAME_INPUT,
  WORKSHOP,
} from "../../../apps/web/src/game/deckbuilder/testids.ts";
import { togetherTestid } from "../../../apps/web/src/together/testids.ts";

/** #1576's tavern home: its main screen and one more below the floor. */
const LANDING_SCREENS = 2;

const ONE_SCREEN = 1;

/** A box's edge may sit this far past the window's (a sub-pixel border) and still be inside it. */
const EDGE_SLACK_PX = 1;
/** How many of the boxes an overflow starts in its message names (#4375). */
const PAST_EDGE_NAMED = 5;
/** How far past the editor's edge a box must reach for that message to name it: more than rounding. */
const PAST_EDGE_MIN_PX = 0.5;

/** #4349: Chrome's select arrow and the gap before it, measured (Inter at 16 px: whole at a 218 px select with 8 px of padding, cut at 214, so 18 to 19.6); 20 rounds up. */
const SELECT_ARROW_PX = 20;

const MS_PER_SECOND = 1000;

/** R109's refusal (R192's `rate_limited`). */
const HTTP_TOO_MANY_REQUESTS = 429;

/** R3218000: at this width and under the bar's title sits under Back, and the editor is one column (R3956000). */
const PHONE_MAX_WIDTH_PX = 600;

/** R3956000: the names the deck builder's rail must show whole (each at most 14 characters). */
const DECK_NAMES = ["Pyre Control", "Tide Pool", "Quick Draw"] as const;

/** The series the intercept answers: a v4 UUID's shape, nothing the server holds. */
const SERIES_ID = "00000000-0000-4000-8000-000000001581";

/** The card pool of a big list takes a while to draw its first cards on a cold browser. */
const CARD_POOL_TIMEOUT = 30_000;

/** The screens whose testids live in their route's component file, which this project does not type-check. */
const SCREEN = {
  accountRank: "account-rank",
  leaderboardSeason: "leaderboard-season",
  almanac: "almanac",
} as const;

/**
 * R1581000: the page is no taller than `screens` windows and no wider than one. R4335000: and each tab row shows its
 * tabs whole, since `/stats` once passed on height by crushing its tab row to a 14 px sliver.
 */
function expectOnScreen(viewport: MenuSize, screens: number): void {
  cy.window().should((win) => {
    const where = `${String(viewport.width)}x${String(viewport.height)}`;
    expect(win.innerWidth, "the viewport asked for").to.eq(viewport.width);
    expect(win.innerHeight, "the viewport asked for").to.eq(viewport.height);
    const page = win.document.documentElement;
    expect(page.scrollHeight, `the page's height at ${where}`).to.be.at.most(win.innerHeight * screens);
    expect(page.scrollWidth, `the page's width at ${where}`).to.be.at.most(win.innerWidth);
    for (const row of win.document.querySelectorAll<HTMLElement>('[role="tablist"]')) {
      const name = row.getAttribute("aria-label") ?? row.className;
      // A pixel's give for rounding: a squeezed row is short by most of a tab's height.
      expect(row.clientHeight, `the tab row "${name}" shows its tabs whole at ${where}`).to.be.at.least(row.scrollHeight - 1);
    }
  });
  expectNoRefusal();
}

/** The box of the first element `selector` matches, which must be drawn. */
function boxOf(doc: Document, selector: string): DOMRect {
  const found = doc.querySelector(selector);
  expect(found, selector).to.not.eq(null);
  const box = found?.getBoundingClientRect();
  expect(box?.width, `${selector} is drawn`).to.be.greaterThan(0);
  return box ?? new DOMRect();
}

/** R4349000: the Compare with picker's label and the option it shows are whole. A native select's scrollWidth never says its text is cut, so the text is measured in the select's own font. */
function expectComparePickerWhole(select: HTMLSelectElement, where: string): void {
  const doc = select.ownerDocument;
  const style = getComputedStyle(select);
  const shown = select.selectedOptions[0]?.textContent ?? "";
  expect(shown, "the option the picker shows").to.not.eq("");
  const probe = doc.createElement("span");
  probe.textContent = shown;
  probe.style.cssText = "position: absolute; visibility: hidden; white-space: nowrap;";
  probe.style.fontFamily = style.fontFamily;
  probe.style.fontSize = style.fontSize;
  probe.style.fontWeight = style.fontWeight;
  probe.style.letterSpacing = style.letterSpacing;
  doc.body.append(probe);
  const textPx = probe.getBoundingClientRect().width;
  probe.remove();
  const room = select.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight) - SELECT_ARROW_PX;
  expect(textPx, `"${shown}" is whole in the picker at ${where}`).to.be.at.most(room);

  const pick = select.closest<HTMLElement>(".ws-compare-pick");
  const label = pick?.querySelector<HTMLElement>(".ws-field-label");
  expect(pick, "the picker's row").to.not.eq(null);
  expect(label, "the picker's label").to.not.eq(null);
  if (pick === null || pick === undefined || label === null || label === undefined) return;
  const labelBox = label.getBoundingClientRect();
  const selectBox = select.getBoundingClientRect();
  expect(Math.ceil(labelBox.right), `the label ends inside the picker at ${where}`).to.be.at.most(Math.ceil(pick.getBoundingClientRect().right));
  expect(
    labelBox.bottom <= selectBox.top + EDGE_SLACK_PX || labelBox.right <= selectBox.left + EDGE_SLACK_PX,
    `the label clears the select at ${where}`,
  ).to.eq(true);
  const sidebar = doc.querySelector<HTMLElement>(ts(DB_SIDEBAR));
  expect(sidebar, "the sidebar").to.not.eq(null);
  if (sidebar === null) return;
  expect(sidebar.scrollWidth, `the sidebar does not scroll sideways at ${where}`).to.be.at.most(sidebar.clientWidth + EDGE_SLACK_PX);
  expect(Math.ceil(selectBox.right), `the select ends inside the sidebar at ${where}`).to.be.at.most(Math.ceil(sidebar.getBoundingClientRect().right));
  const editor = doc.querySelector<HTMLElement>(ts(DECK_EDITOR));
  const past = editor === null ? "" : pastRightEdge(editor);
  expect(editor?.scrollWidth, `the editor does not overflow sideways at ${where}${past}`).to.be.at.most((editor?.clientWidth ?? 0) + EDGE_SLACK_PX);
}

/**
 * Where `box`'s sideways overflow comes from (#4375): its deepest descendants reaching past its right padding edge,
 * pseudo-elements included, furthest first, each with its parent's name and how far past it reaches.
 */
function pastRightEdge(box: HTMLElement): string {
  const boxRect = box.getBoundingClientRect();
  const edge = boxRect.left + box.clientLeft + box.clientWidth;
  const reachOf = (element: HTMLElement): number => {
    const rect = element.getBoundingClientRect();
    const laidOut = getComputedStyle(element).overflowX === "visible" ? rect.left + element.clientLeft + element.scrollWidth : -Infinity;
    return Math.max(rect.right, laidOut);
  };
  const past = [...box.querySelectorAll<HTMLElement>("*")].filter((element) => reachOf(element) > edge + PAST_EDGE_MIN_PX);
  const deepest = past.filter((element) => !past.some((other) => other !== element && element.contains(other)));
  deepest.sort((a, b) => reachOf(b) - reachOf(a));
  const named = (element: Element | null): string =>
    element === null ? "none" : `${element.tagName.toLowerCase()}${[...element.classList].map((name) => `.${name}`).join("")}`;
  const parts = deepest.slice(0, PAST_EDGE_NAMED).map((element) => {
    const rect = element.getBoundingClientRect();
    return `${named(element)} in ${named(element.parentElement)}: box ${(rect.right - edge).toFixed(1)}px, laid out ${(reachOf(element) - edge).toFixed(1)}px past (scroll ${element.scrollWidth}, client ${element.clientWidth})`;
  });
  const style = getComputedStyle(box);
  return ` (the editor's overflow-x ${style.overflowX}, padding-right ${style.paddingRight}; ${deepest.length} box(es) past its edge${parts.length === 0 ? "" : `: ${parts.join("; ")}`})`;
}

/**
 * R109 refuses an account past 300 requests a minute, and every signed-in screen also makes the shell's and the
 * inbox's reads and opens the social socket, so a size's signed-in screens are spread over the four players
 * (each owns every card, A6). Fifteen screens a size as p1 met a 429 (#3902), and twelve still did: p1 reached
 * 300 in a minute and the Decks tab drew its error instead of the tiles at 1366x1024 and 744x1133 (#7306). A size's
 * signed-in block comes about every half minute, so one account's minute holds up to three sizes of its screens.
 * p1 opens the deck builder with a deck open and the Decks tab, whose tiles are the decks its tests just saved;
 * `MENUS` (p2) the first menus of each size, so its last screen at the last size is eleven screens before this
 * spec ends; `SIGNED_IN` (p4) the Collection's other tabs; `SPARE` (p3) the rest. Measured over two runs, no
 * account took over 193 requests in any 60 s (at most 65 a size), against 235 for three accounts and 300, with 86
 * of p1's refused, for two.
 */
const MENUS = accounts.p2;
const SIGNED_IN = accounts.p4;
const SPARE = accounts.p3;

/**
 * Replace `account`'s saved decks with one full deck under each of `names`, saved against the catalog version
 * `clearDecks` read (R253), not one more read per save (R109); yields the first one's id.
 */
function saveOnlyDecks(account: E2EAccount, names: readonly [string, ...string[]]): Cypress.Chainable<string> {
  const cards = allCardIds().slice(0, constants.DECK_SIZE);
  const [first, ...rest] = names;
  return cy.clearDecks(account).then((catalogVersion) =>
    cy.saveDeck(account, { name: first, cards, catalogVersion }).then((firstId) => {
      for (const name of rest) cy.saveDeck(account, { name, cards, catalogVersion });
      return cy.wrap(firstId, { log: false });
    }),
  );
}

/**
 * R109: the API's refusals (429) in the running test, as "METHOD path", which the spy only watches. A test that met
 * one fails naming it (#7306): through `expectNoRefusal` when its screen drew anyway, and in front of the timeout
 * when the refused read drew an error in the screen's place, which once read only as a selector never found. A
 * socket upgrade or a `cy.request` counts against the minute too, but `cy.intercept` sees neither, nor a request a
 * test's own handler answers first (`asPending`, the series).
 */
let refused: string[] = [];

/** How every refusal message starts, so the `fail` handler does not name the refusals twice. */
const REFUSED = "R109 refused";

/** Start watching the API's answers for the test about to run. */
function watchRefusals(): void {
  refused = [];
  cy.intercept({ url: apiUrl("/api/**") }, (req) => {
    req.on("response", (res) => {
      if (res.statusCode === HTTP_TOO_MANY_REQUESTS) refused.push(`${req.method} ${new URL(req.url).pathname}`);
    });
  });
  cy.on("fail", (error) => {
    if (refused.length > 0 && !error.message.startsWith(REFUSED)) error.message = `${refusalMessage()}\n\n${error.message}`;
    throw error;
  });
}

function refusalMessage(): string {
  return `${REFUSED} ${refused.join(", ")} with 429: the account's 300 requests a minute were spent, so spread this spec's screens over more accounts`;
}

/** Fail the test if the API refused any of its requests. */
function expectNoRefusal(): void {
  cy.then(() => {
    expect(refused, refusalMessage()).to.deep.equal([]);
  });
}

/**
 * A series between its games choosing among three decks, the clock running: the screen at its tallest
 * (`SeriesView`'s shape, apps/web/src/net/api.ts). `now` is the server's clock (R333), here this browser's.
 */
function seriesPicking(now: number): Record<string, unknown> {
  return {
    id: SERIES_ID,
    status: "picking",
    gameNo: 1,
    winsNeeded: SERIES_WINS_NEEDED,
    maxGames: SERIES_MAX_GAMES,
    pickDeadline: now + SERIES_PICK_SECONDS * MS_PER_SECOND,
    now,
    currentMatchId: null,
    ranked: true,
    you: {
      seat: "p1",
      wins: 0,
      trioName: "Main trio",
      decks: ["Aggro", "Control", "Ramp"].map((name, slot) => ({
        slot,
        name,
        cards: [cardId(slot + 1)],
        won: false,
        games: 0,
      })),
      pick: null,
      autoPick: false,
    },
    opponent: {
      wins: 0,
      decks: [0, 1, 2].map((slot) => ({ slot, won: false })),
      picked: false,
    },
    games: [],
    result: null,
  };
}

describe("46 — every menu fits one screen (issue #1581)", () => {
  for (const viewport of MENU_SIZES) {
    describe(`R3728000 ${viewport.label}`, () => {
      beforeEach(() => {
        cy.viewport(viewport.width, viewport.height);
        watchRefusals();
      });

      describe("signed out", () => {
        beforeEach(() => {
          cy.signOut();
        });

        it("R1581000 R3218000 /", () => {
          cy.visit("/");
          cy.get(ts(landingTestid.root), { timeout: timeouts.view }).should("be.visible");
          // The fan's cards are dealt in (R704): measured once every one is drawn.
          cy.get(`${ts(landingTestid.fan)} .landing-fan-card--face`, { timeout: timeouts.view }).should(($cards) => {
            expect($cards.length, "the fan holds its cards").to.be.greaterThan(0);
            for (const card of $cards.toArray()) expect(getComputedStyle(card).opacity, "a dealt card").to.eq("1");
          });
          expectLandingCornerOrder();
          expectShellNav(false);
          expectOnScreen(viewport, LANDING_SCREENS);
        });

        it("R1581000 /, the settings open", () => {
          cy.visit("/");
          cy.get(ts(landingTestid.root), { timeout: timeouts.view }).should("be.visible");
          cy.get(ts(SETTINGS_OPEN_NAV)).click();
          cy.get(ts(SETTINGS_PANEL), { timeout: timeouts.view }).should("be.visible");
          // The dialog is inside the window, whatever its tab holds: a tab's body scrolls inside it.
          cy.get(ts(SETTINGS_PANEL)).should(($panel) => {
            const box = $panel[0]?.getBoundingClientRect();
            expect(box?.top, "the settings' top edge").to.be.at.least(0);
            expect(box?.bottom, "the settings' bottom edge").to.be.at.most(viewport.height + EDGE_SLACK_PX);
          });
          expectOnScreen(viewport, LANDING_SCREENS);
        });

        it("R1581000 R3218000 /login", () => {
          cy.visit(routes.login());
          cy.get(ts(loginTestid.form), { timeout: timeouts.view }).should("be.visible");
          expectBackLinkBarOrder();
          expectShellNav(false);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 /login, creating an account", () => {
          cy.visit(routes.login());
          cy.get(ts(loginTestid.mode), { timeout: timeouts.view }).click();
          cy.get(ts(loginTestid.form)).should("have.attr", "data-mode", "signUp");
          cy.get(ts(consentTestid.birthYear)).should("be.visible");
          expectBackLinkBarOrder();
          expectShellNav(false);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 /reset-password", () => {
          cy.visit("/reset-password");
          cy.get(ts(resetTestid.screen), { timeout: timeouts.view }).should("be.visible");
          expectBackLinkBarOrder();
          expectShellNav(false);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 /almanac", () => {
          cy.visit("/almanac");
          cy.get(ts(SCREEN.almanac), { timeout: timeouts.view }).should("be.visible");
          cy.get(ts(CARD_POOL), { timeout: CARD_POOL_TIMEOUT }).should("be.visible");
          expectBackLinkBarOrder();
          expectShellNav(false);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 /patch-notes", () => {
          cy.visit("/patch-notes");
          cy.get(ts(patchTestid.screen), { timeout: timeouts.view }).should("be.visible");
          expectBackLinkBarOrder();
          expectShellNav(false);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 R3324000 R4335000 /stats", () => {
          visitStatsFigures();
          expectBackLinkBarOrder();
          expectShellNav(false);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        // R4678000: the fifth tab is reachable in its row, which scrolls sideways where the tabs are wider than the
        // window and never wraps or shrinks, and its page, Running and the line above the tabs, is one screen.
        // R7324000: the tab is a dev account's, so this visit is one's (the next test's beforeEach signs out).
        it("R1581000 R4335000 R4678000 R7324000 /stats, the Experimental tab, as a dev account", () => {
          asStatsDev(SPARE());
          cy.visit("/stats");
          cy.get(ts(statsTestid.screen), { timeout: timeouts.view }).should("be.visible");
          cy.get(ts(statsTestid.tabExperimental)).scrollIntoView().should("be.visible").click();
          cy.get(ts(statsTestid.runningTable), { timeout: timeouts.view }).should("be.visible");
          cy.get(ts(statsTestid.experimentalLine)).should("be.visible");
          cy.get(ts(statsTestid.tabExperimental)).should(($tab) => {
            const tab = $tab[0];
            expect(tab, "the Experimental tab").to.not.eq(undefined);
            const box = tab?.getBoundingClientRect() ?? new DOMRect();
            const width = tab?.ownerDocument.defaultView?.innerWidth ?? 0;
            expect(box.left, "the Experimental tab's left edge").to.be.at.least(-EDGE_SLACK_PX);
            expect(box.right, "the Experimental tab's right edge").to.be.at.most(width + EDGE_SLACK_PX);
          });
          expectBackLinkBarOrder();
          expectShellNav(false);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        // R7326001: practice's setup is a menu inside the shell; its Start game stands in a dock under the setup.
        it("R1581000 R3218000 R7326001 /practice", () => {
          cy.visit(routes.practice());
          cy.get(ts(practiceTestid.setup), { timeout: timeouts.view }).should("be.visible");
          expectBackLinkBarOrder();
          expectShellNav(false);
          cy.get(ts(practiceTestid.start)).should("be.visible").closest(".practice-dock").should("exist");
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 R7326000 /play, signed out", () => {
          cy.visit(routes.play());
          cy.get(ts(PLAY_SIGN_IN), { timeout: timeouts.view }).should("be.visible");
          expectDestinationBarOrder();
          expectShellNav(false);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 /replays, signed out", () => {
          cy.visit(routes.replays());
          cy.get(ts(REPLAYS_ROOT), { timeout: timeouts.view }).should("be.visible");
          expectBackLinkBarOrder();
          expectShellNav(false);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 a path nothing is at", () => {
          cy.visit("/no-such-menu");
          cy.get(ts(shellTestid.notFound), { timeout: timeouts.view }).should("be.visible");
          expectShellNav(false);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        // R3127000: the page Cloudflare serves for it, as a visitor sees it when the client's script never starts.
        it("R1581000 R3127000 the static 404 page, its script blocked", () => {
          cy.intercept({ method: "GET", url: "**/assets/*.js" }, { forceNetworkError: true });
          cy.visit("/404.html");
          cy.get(ts(shellTestid.notFoundStatic), { timeout: timeouts.view }).should("be.visible");
          cy.get(ts(shellTestid.notFound)).should("not.exist");
          expectOnScreen(viewport, ONE_SCREEN);
        });
      });

      describe("signed in", () => {
        before(() => {
          cy.freeAccount(accounts.p1());
          cy.freeAccount(MENUS());
          cy.freeAccount(SIGNED_IN());
          cy.freeAccount(SPARE());
        });

        it("R1581000 R3218000 R7326000 /play", () => {
          cy.visitAs(MENUS(), routes.play());
          cy.get(ts(PLAY_HUB), { timeout: timeouts.view }).should("be.visible");
          expectDestinationBarOrder();
          expectShellNav(true);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 /decks", () => {
          cy.visitAs(MENUS(), routes.deckbuilder());
          cy.get(ts(WORKSHOP), { timeout: timeouts.view }).should("be.visible");
          expectBackLinkBarOrder();
          expectShellNav(true);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 /decks, a deck open", () => {
          // One full deck, whatever specs ran before this one saved: the open deck's pool is the big
          // list this menu holds.
          saveOnlyDecks(accounts.p1(), ["Fits"]).then((deckId) => {
            cy.visitAs(accounts.p1(), routes.deckbuilder());
            cy.get(ts(WORKSHOP), { timeout: timeouts.view }).should("be.visible");
            // A window of 600 px or less shows the list alone until a deck is opened (a wider one, the split
            // from 601 px, R3734001, opens it already).
            cy.get(ts(deckRowId(deckId))).click();
            cy.get(ts(CARD_POOL), { timeout: CARD_POOL_TIMEOUT }).should("be.visible");
            expectBackLinkBarOrder();
            expectShellNav(true);
            expectOnScreen(viewport, ONE_SCREEN);
          });
        });

        // R3956000: from 601 px the pool and the deck sit side by side (an iPad mini's 744 px too), a deck's name is
        // whole in the rail, the title is beside Back, and the editor's last action is in view at 1280x720.
        it("R3956000 /decks, a deck open: the pool beside the deck, names whole, the title beside Back, the actions in view", () => {
          saveOnlyDecks(accounts.p1(), DECK_NAMES).then((firstId) => {
            cy.visitAs(accounts.p1(), routes.deckbuilder());
            cy.get(ts(WORKSHOP), { timeout: timeouts.view }).should("be.visible");
            cy.get(ts(deckRowId(firstId))).click();
            cy.get(ts(CARD_POOL), { timeout: CARD_POOL_TIMEOUT }).should("be.visible");
            expectOnScreen(viewport, ONE_SCREEN);
            cy.document().should((doc) => {
              if (viewport.width <= PHONE_MAX_WIDTH_PX) {
                // The editor's Back shows its arrow alone, so the name field has the room for the whole name.
                const input = doc.querySelector<HTMLInputElement>(ts(DECK_NAME_INPUT));
                expect(input, "the name field").to.not.eq(null);
                expect(input?.scrollWidth, "the name field shows the name whole").to.be.at.most(input?.clientWidth ?? 0);
                return;
              }
              const pool = boxOf(doc, ts(CARD_POOL));
              const sidebar = boxOf(doc, ts(DB_SIDEBAR));
              expect(pool.right, "the pool ends where the deck's sidebar begins").to.be.at.most(sidebar.left + EDGE_SLACK_PX);
              expect(Math.min(pool.bottom, sidebar.bottom), "the pool and the deck share the screen's rows").to.be.greaterThan(
                Math.max(pool.top, sidebar.top),
              );

              const names = Array.from(doc.querySelectorAll<HTMLElement>(`${ts(DECK_LIST)} .ws-row-name`));
              expect(names.map((name) => name.textContent).sort(), "the rail's deck names").to.deep.equal([...DECK_NAMES].sort());
              for (const name of names) {
                expect(name.scrollWidth, `${name.textContent ?? ""} is not cut across`).to.be.at.most(name.clientWidth + EDGE_SLACK_PX);
                expect(name.scrollHeight, `${name.textContent ?? ""} is not cut down`).to.be.at.most(name.clientHeight + EDGE_SLACK_PX);
              }

              const back = boxOf(doc, `nav.screen-nav ${ts(NAV_BACK)}`);
              const title = boxOf(doc, "nav.screen-nav .page-title");
              expect(Math.min(back.bottom, title.bottom), "the title is on Back's row").to.be.greaterThan(Math.max(back.top, title.top));
              expect(title.left, "the title starts after Back's right edge").to.be.at.least(back.right - EDGE_SLACK_PX);

              expect(boxOf(doc, ts(DECK_DELETE)).bottom, "the editor's last action is in view").to.be.at.most(viewport.height);
              const side = doc.querySelector(ts(DB_SIDEBAR));
              expect(side?.scrollHeight, "the sidebar does not scroll").to.be.at.most((side?.clientHeight ?? 0) + EDGE_SLACK_PX);
            });
            expectNoRefusal();
          });
        });

        // R4349000: the Compare with picker reads in full at every size (it was cut to "Another (" at 744x1133).
        it("R4349000 /decks, a deck open: the Compare with picker reads in full", () => {
          saveOnlyDecks(accounts.p1(), [DECK_NAMES[0], DECK_NAMES[1]]).then((firstId) => {
            cy.visitAs(accounts.p1(), routes.deckbuilder());
            cy.get(ts(WORKSHOP), { timeout: timeouts.view }).should("be.visible");
            cy.get(ts(deckRowId(firstId))).click();
            cy.get(ts(CARD_POOL), { timeout: CARD_POOL_TIMEOUT }).should("be.visible");
            expectOnScreen(viewport, ONE_SCREEN);
            cy.get(ts(DECK_COMPARE_SELECT)).should(($select) => {
              expectComparePickerWhole($select[0] as HTMLSelectElement, `${String(viewport.width)}x${String(viewport.height)}`);
            });
            expectNoRefusal();
          });
        });

        it("R1581000 R3218000 /account", () => {
          cy.visitAs(MENUS(), "/account");
          cy.get(ts(SCREEN.accountRank), { timeout: timeouts.view }).should("be.visible");
          expectBackLinkBarOrder();
          expectShellNav(true);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 /leaderboard", () => {
          cy.visitAs(MENUS(), "/leaderboard");
          cy.get(ts(SCREEN.leaderboardSeason), { timeout: timeouts.view }).should("be.visible");
          expectBackLinkBarOrder();
          expectShellNav(true);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 /replays", () => {
          cy.visitAs(MENUS(), routes.replays());
          cy.get(ts(REPLAYS_ROOT), { timeout: timeouts.view }).find('[role="status"]').should("not.exist");
          expectBackLinkBarOrder();
          expectShellNav(true);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 R7326000 /together", () => {
          cy.visitAs(SPARE(), "/together");
          cy.get(ts(togetherTestid.root), { timeout: timeouts.view }).should("be.visible");
          expectDestinationBarOrder();
          expectShellNav(true);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        // R3734000: the Collection is four tabs, each one screen tall at every size: the grid, the deck tiles, the
        // equipped looks and the wallet and quests scroll inside the screen, never the page.
        it("R1581000 R3218000 R7326000 R3734000 /collection, Cards", () => {
          cy.visitAs(SIGNED_IN(), routes.collection());
          cy.get(ts(COLLECTION_GRID), { timeout: timeouts.view }).should("be.visible");
          expectDestinationBarOrder();
          expectShellNav(true);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        // R3956000: every set's name is whole in the progress row, whose right edge fades where it scrolls.
        it("R3956000 /collection, Cards: every set name is whole and the row fades where it scrolls", () => {
          cy.visitAs(SIGNED_IN(), routes.collection());
          cy.get(ts(COLLECTION_GRID), { timeout: timeouts.view }).should("be.visible");
          cy.get(".collection-set__name").should(($names) => {
            expect($names.length, "the set names drawn").to.be.greaterThan(0);
            for (const name of $names.toArray()) {
              expect(name.scrollWidth, `${name.textContent ?? ""} is not cut`).to.be.at.most(name.clientWidth + EDGE_SLACK_PX);
              const next = name.closest(".collection-set")?.nextElementSibling;
              if (next === null || next === undefined) continue;
              expect(name.getBoundingClientRect().right, `${name.textContent ?? ""} ends before the next set begins`).to.be.at.most(
                next.getBoundingClientRect().left + EDGE_SLACK_PX,
              );
            }
          });
          cy.get(".collection-set-list").should(($list) => {
            const style = getComputedStyle($list[0] as HTMLElement);
            const mask = style.getPropertyValue("mask-image") || style.getPropertyValue("-webkit-mask-image");
            expect(mask, "the row's fade").to.not.eq("none");
            expect(mask, "the row's fade").to.not.eq("");
          });
          expectNoRefusal();
        });

        it("R1581000 R3218000 R7326000 R3734000 /collection, Decks", () => {
          cy.visitAs(accounts.p1(), routes.collectionTab("decks"));
          cy.get(ts(COLLECTION_DECKS), { timeout: timeouts.view }).should("be.visible");
          expectDestinationBarOrder();
          expectShellNav(true);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 R7326000 R3734000 /collection, Cosmetics", () => {
          cy.visitAs(SIGNED_IN(), routes.collectionTab("cosmetics"));
          cy.get(ts(COLLECTION_SCREEN), { timeout: timeouts.view }).should("be.visible");
          expectDestinationBarOrder();
          expectShellNav(true);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 R7326000 R3734000 /collection, Progress", () => {
          cy.visitAs(SIGNED_IN(), routes.collectionProgress());
          cy.get(ts(COLLECTION_JLORE), { timeout: timeouts.view }).should("be.visible");
          expectDestinationBarOrder();
          expectShellNav(true);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 R7326000 /shop", () => {
          cy.visitAs(SPARE(), routes.shop());
          cy.get(ts(SHOP_STOREFRONT), { timeout: timeouts.view }).should("be.visible");
          cy.get(ts(SHOP_CATEGORY_FEATURED)).should("be.visible");
          expectDestinationBarOrder();
          expectShellNav(true);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 R7326000 /shop, Card Packs", () => {
          cy.visitAs(SPARE(), routes.shopCategory("packs"));
          cy.get(ts(SHOP_PANEL), { timeout: timeouts.view }).should("be.visible");
          cy.get(ts(SHOP_CATEGORY_PACKS)).should("be.visible");
          expectDestinationBarOrder();
          expectShellNav(true);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 /series, choosing a deck", () => {
          cy.intercept("GET", `**/api/series/${SERIES_ID}`, { statusCode: 200, body: seriesPicking(Date.now()) });
          cy.visitAs(SPARE(), routes.series(SERIES_ID));
          cy.get(ts(SERIES_SCORE), { timeout: timeouts.view }).should("be.visible");
          expectBackLinkBarOrder();
          cy.get(ts(menuShellTestid.root)).should("not.exist");
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 R3218000 /invite, the code screen", () => {
          asPending();
          cy.visitAs(SPARE(), routes.invite());
          cy.get(ts(inviteTestid.input), { timeout: timeouts.view }).should("be.visible");
          expectBackLinkBarOrder();
          expectShellNav(true);
          expectOnScreen(viewport, ONE_SCREEN);
        });

        it("R1581000 /invite, the consent screen", () => {
          asPending({ ageCheckOwed: true, termsOwed: true });
          cy.visitAs(SPARE(), routes.invite());
          cy.get(ts(consentTestid.birthMonth), { timeout: timeouts.view }).should("be.visible");
          expectOnScreen(viewport, ONE_SCREEN);
        });
      });
    });
  }
});
