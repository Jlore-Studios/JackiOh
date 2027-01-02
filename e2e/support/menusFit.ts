// Spec 46's tests: every menu fits one screen (#1581, part of #1576, R1581000). Each test opens a menu at a size of
// `MENU_SIZES` (support/config.ts, R3728000) and asserts the document scrolls neither way, but the tavern home
// (`LANDING_SCREENS`); long lists scroll inside the menu. A menu in the shell draws its navigation in the window
// (`expectShellNav`). Not asked: the boards and the legal pages (spec 38).
//
// Two spec files play them, each its own sizes (#10196): the seven sizes in one file took about 300 s, and on a slow
// runner more than the 420 s at which support/stallWatch.ts takes a spec for stalled. They are split by size, never
// into signed out and signed in: the signed-out screens between two sizes' signed-in ones keep each account under R109.

import {
  consentTestid,
  activateTestid,
  landingTestid,
  loginTestid,
  resetTestid,
  shellTestid,
} from "../../apps/web/src/auth/testids.ts";
import { assaultTestid } from "../../apps/web/src/assault/testids.ts";
import { dailyTestid } from "../../apps/web/src/daily/testids.ts";
import { dungeonTestid } from "../../apps/web/src/dungeon/testids.ts";
import { puzzlesTestid } from "../../apps/web/src/puzzles/testids.ts";
import { patchTestid } from "../../apps/web/src/patches/testids.ts";
import { practiceTestid } from "../../apps/web/src/practice/testids.ts";
import { menuShellTestid } from "../../apps/web/src/shell/testids.ts";
import { PLAYER_STATS_KEY, PLAYER_STATS_VERSION } from "../../apps/web/src/stats/config.ts";
import { statsTestid } from "../../apps/web/src/stats/testids.ts";
import { allCardIds } from "./cards.ts";
import { MENU_SIZES, accounts, constants, routes, timeouts, type E2EAccount, type MenuSize } from "./config.ts";
import { expectNoRefusal, watchRefusals } from "./refusals.ts";
import { asStatsDev, visitStatsFigures } from "./stats.ts";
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
} from "./testids.ts";
import { asPending, expectShellNav } from "./shell.ts";
import { expectBackLinkBarOrder, expectDestinationBarOrder, expectLandingCornerOrder } from "./topBar.ts";
import { SETTINGS_OPEN_NAV, SETTINGS_PANEL } from "./ux.ts";
import {
  CARD_POOL,
  DB_SIDEBAR,
  DECK_COMPARE_SELECT,
  DECK_DELETE,
  DECK_EDITOR,
  DECK_LIST,
  DECK_NAME_INPUT,
  WORKSHOP,
} from "../../apps/web/src/game/deckbuilder/testids.ts";
import { togetherTestid } from "../../apps/web/src/together/testids.ts";
import { seriesPicking } from "./online.ts";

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

/** How long a screen that boots the engine's WebAssembly may take to draw. */
const BOOT_TIMEOUT = 60_000;

/** R3728000's phone, where a list of ten daily games is taller than the window. */
const PHONE_LABEL = "phone-390x844";

/** A phone on its side: under 501 px tall the page scrolls, as before (R1581000). */
const PHONE_ON_ITS_SIDE = { width: 844, height: 390 } as const;

/** Ten finished daily games (`DAILY_RECENT_FINISHED`), in `GET /api/daily`'s shape. */
const FINISHED_DAILIES = {
  games: Array.from({ length: 10 }, (_, index) => ({
    matchId: `00000000-0000-4000-8000-0000000091${String(index).padStart(2, "0")}`,
    mode: "random",
    perMoveDays: 1,
    seat: "p1",
    opponent: { profileId: "00000000-0000-4000-8000-0000000091a1", username: "Rival#1" },
    portraits: { me: "vanilla", them: "gary" },
    turn: 9,
    life: { me: 12, them: 0 },
    hasMove: false,
    theirMove: false,
    deadline: null,
    over: true,
    result: { outcome: "win", reason: "lethal" },
    endedAt: index,
    createdAt: 0,
  })),
  challenges: { incoming: [], outgoing: [] },
  seeks: [],
  waiting: 0,
};

const HALL_PUZZLES = 20;

/** The Hall of Fame with twenty puzzles and its two card backs. The list draws only a title and a rating. */
const HALL = {
  puzzles: Array.from({ length: HALL_PUZZLES }, (_, index) => ({
    title: `Stand-in ${String(index + 1)}`,
    puzzle: { id: `hof-${String(index + 1)}`, rating: 1200 + 80 * index },
    solved: false,
  })),
  solved: 0,
  rewards: [
    { cosmeticId: "card-back-proof-by-construction", at: 10 },
    { cosmeticId: "card-back-qed", at: 20 },
  ],
  granted: [],
};

/** The puzzle leaderboard's first page, long enough to scroll. */
const PUZZLE_BOARD = {
  board: "rating",
  tab: "all",
  rows: Array.from({ length: 25 }, (_, index) => ({
    profileId: `p-${String(index)}`,
    username: `Solver#${String(index + 1)}`,
    rank: index + 1,
    value: 2000 - 10 * index,
    you: false,
  })),
  nextAfter: "25",
  you: null,
};

const DAILY_PUZZLES = {
  day: "2026-12-01",
  puzzles: ["easy", "medium", "hard"].map((tier) => ({ tier, puzzle: { id: tier, tier, rating: 800 }, state: "unattempted" })),
};

/** The element's box is inside the window. */
function expectInWindow(selector: string, what: string): void {
  cy.get(selector)
    .first()
    .should(($element) => {
      const element = $element[0];
      const win = element?.ownerDocument.defaultView;
      if (element === undefined || win === null || win === undefined) throw new Error(`${what} is in no window`);
      const box = element.getBoundingClientRect();
      expect(box.height, `${what} is drawn`).to.be.greaterThan(0);
      expect(box.top, `${what}'s top edge`).to.be.at.least(-EDGE_SLACK_PX);
      expect(box.bottom, `${what}'s bottom edge`).to.be.at.most(win.innerHeight + EDGE_SLACK_PX);
    });
}

/**
 * R1581000: a menu on one screen with Back and the title in view still, once its region is scrolled to its end: the
 * page is the window's still, and did not scroll with it. The region clips sideways, so nothing in it may be wider
 * than it is: what is past its edge can be neither seen nor tapped.
 */
function expectBarStays(viewport: MenuSize): void {
  expectBackLinkBarOrder();
  expectOnScreen(viewport, ONE_SCREEN);
  cy.get(".one-screen__body").should(($body) => {
    expect($body[0]!.scrollWidth, "nothing is clipped at the region's side").to.be.at.most($body[0]!.clientWidth + EDGE_SLACK_PX);
  });
  cy.get(".one-screen__body").scrollTo("bottom", { ensureScrollable: false });
  expectInWindow(ts(NAV_BACK), "Back");
  expectInWindow("nav.screen-nav h1", "the title");
  cy.window().its("scrollY").should("eq", 0);
  expectOnScreen(viewport, ONE_SCREEN);
}

/**
 * R109 refuses an account past 300 requests a minute, and every signed-in screen also makes the shell's and the
 * inbox's reads and opens the social socket, so a size's signed-in screens are spread over the four players
 * (each owns every card, A6). Fifteen screens a size as p1 met a 429 (#3902), and twelve still did: p1 reached
 * 300 in a minute and the Decks tab drew its error instead of the tiles at 1366x1024 and 744x1133 (#7306). A size's
 * signed-in block comes about every half minute, so one account's minute holds up to three sizes of its screens.
 * p1 opens the deck builder with a deck open and the Decks tab, whose tiles are the decks its tests just saved;
 * `MENUS` (p2) the first menus of each size, so its last screen at the last size is eleven screens before this
 * spec ends; `SIGNED_IN` (p4) the Collection's other tabs, Daily games and the Puzzle Rush screens (#9177: two
 * more loads a size); `SPARE` (p3) the rest. Measured over two runs, no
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

/** Which of the two spec files plays: 0 is 46-menus-fit-one-screen.cy.ts, 1 is 46-menus-fit-one-screen-1.cy.ts. */
export type MenusFitPart = 0 | 1;
const PARTS = 2;

/** Spec 46's tests at every second size of `MENU_SIZES` from the `part`th, so a new size lands in exactly one file. */
export function menusFitOneScreen(part: MenusFitPart): void {
  describe("46 — every menu fits one screen (issue #1581)", () => {
    // No size of `MENU_SIZES`, so one file plays it.
    if (part === 0) {
      it("R1581000 a phone on its side scrolls the Dungeon's page", () => {
        cy.viewport(PHONE_ON_ITS_SIDE.width, PHONE_ON_ITS_SIDE.height);
        cy.signOut();
        cy.visit("/dungeon");
        cy.get(ts(dungeonTestid.start), { timeout: BOOT_TIMEOUT }).should("be.visible");
        cy.window().should((win) => {
          expect(win.document.documentElement.scrollHeight, "the page is taller than the window").to.be.greaterThan(win.innerHeight);
        });
      });
    }

    for (const viewport of MENU_SIZES.filter((_, at) => at % PARTS === part)) {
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
            // R9367000: measured once the account is known to be nobody's, so anything drawn for a visitor is in.
            cy.get(ts(landingTestid.root)).should("have.attr", "data-account", "anonymous");
            expectLandingCornerOrder();
            expectShellNav(false);
            expectOnScreen(viewport, LANDING_SCREENS);
          });

          it("R9367000 /, with stats", () => {
            cy.visit("/", {
              onBeforeLoad(win) {
                win.localStorage.setItem(
                  PLAYER_STATS_KEY,
                  JSON.stringify({ v: PLAYER_STATS_VERSION, games: 12, wins: 7, losses: 5, draws: 0, cards: { "core-004": { seen: 12, played: 9 } } }),
                );
              },
            });
            cy.get(ts(landingTestid.root), { timeout: timeouts.view }).should("have.attr", "data-account", "anonymous");
            cy.get(ts(landingTestid.showcase), { timeout: timeouts.view }).should("exist");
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

          // #9177: the Tower's menus, one load: the rest is reached by clicks.
          it("R1581000 R8350000 /tower: the picker, the day, the briefing and a result", () => {
            cy.visit("/tower");
            cy.get(ts(assaultTestid.picker), { timeout: timeouts.view }).should("be.visible");
            expectShellNav(false);
            expectBarStays(viewport);

            cy.get(ts(assaultTestid.version("infinite-assault"))).click();
            cy.get(ts(assaultTestid.start), { timeout: BOOT_TIMEOUT }).should("exist");
            // #8812: the tower opens at the climber's floor inside its own box, moving neither the region nor the page.
            cy.get(ts(assaultTestid.level(1))).should(($floor) => {
              const floor = $floor[0]!.getBoundingClientRect();
              const tower = $floor[0]!.closest(ts(assaultTestid.tower))!.getBoundingClientRect();
              expect(floor.top, "level 1 is inside the tower's box").to.be.at.least(tower.top - EDGE_SLACK_PX);
              expect(floor.bottom, "level 1 is inside the tower's box").to.be.at.most(tower.bottom + EDGE_SLACK_PX);
            });
            cy.get(".one-screen__body").its("0.scrollTop").should("eq", 0);
            cy.window().its("scrollY").should("eq", 0);
            expectBarStays(viewport);

            cy.get(ts(assaultTestid.start)).click();
            cy.get(ts(assaultTestid.briefing), { timeout: BOOT_TIMEOUT }).should("be.visible");
            expectBarStays(viewport);

            cy.get(ts(assaultTestid.briefing)).contains("button", "Abandon attempt").click();
            cy.get(ts(assaultTestid.briefing)).find('[role="alertdialog"]').contains("button", "Abandon attempt").click();
            cy.get(ts(assaultTestid.result)).should("be.visible");
            expectBarStays(viewport);
          });

          it("R1581000 /dungeon", () => {
            cy.visit("/dungeon");
            cy.get(ts(dungeonTestid.start), { timeout: BOOT_TIMEOUT }).should("be.visible");
            // The pool is no scroller of its own, so the screen's region is what brings its cards near (near.ts).
            cy.get(`.dungeon-browser ${ts(CARD_POOL)}`, { timeout: CARD_POOL_TIMEOUT }).should("have.css", "overflow-y", "visible");
            expectShellNav(false);
            expectBarStays(viewport);
            cy.get(`.dungeon-browser ${ts(CARD_POOL)} .db-item`).last().scrollIntoView();
            cy.get(`.dungeon-browser ${ts(CARD_POOL)} .db-item`)
              .last()
              .find('[data-art-pending="true"]', { timeout: CARD_POOL_TIMEOUT })
              .should("not.exist");
            expectInWindow(ts(NAV_BACK), "Back");
            expectOnScreen(viewport, ONE_SCREEN);
          });

          // As a guest (R8356004), with the server's answers stubbed so each list has something to scroll.
          it("R1581000 R9974001 /puzzles: the hub of both games, Daily, the Hall of Fame, the leaderboards and Infinite", () => {
            cy.intercept("GET", "**/api/puzzles/daily*", { statusCode: 200, body: DAILY_PUZZLES });
            cy.intercept("GET", "**/api/puzzles/hall", { statusCode: 200, body: HALL });
            cy.intercept("GET", "**/api/puzzles/leaderboards*", { statusCode: 200, body: PUZZLE_BOARD });
            // R8356000: no puzzle ready, the one lasting state that draws Infinite's menu.
            cy.intercept("GET", "**/api/puzzles/next*", { statusCode: 503, body: { error: { code: "unavailable", message: "none ready" } } });
            cy.visit("/puzzles");
            cy.get(ts(puzzlesTestid.hub), { timeout: BOOT_TIMEOUT }).should("be.visible");
            expectShellNav(false);
            cy.get(ts(puzzlesTestid.side("battlegrounds"))).click().should("have.attr", "aria-pressed", "true");
            expectBarStays(viewport);
            cy.get(ts(puzzlesTestid.side("cards"))).click().should("have.attr", "aria-pressed", "true");
            expectBarStays(viewport);

            cy.get(ts(puzzlesTestid.daily)).click();
            cy.get(ts(puzzlesTestid.dailyTier("easy"))).should("exist");
            expectBarStays(viewport);
            cy.get(ts(NAV_BACK)).click();

            cy.get(ts(puzzlesTestid.hall)).click();
            cy.get(ts(puzzlesTestid.hallPuzzle(`hof-${String(HALL_PUZZLES)}`))).should("exist");
            expectBarStays(viewport);
            cy.get(ts(NAV_BACK)).click();

            cy.get(ts(puzzlesTestid.leaderboards)).click();
            cy.get(ts(puzzlesTestid.boardRows)).should("exist");
            expectBarStays(viewport);
            // The board switch stands above the region, so it is still there at the list's end.
            expectInWindow(ts(puzzlesTestid.boardSwitch), "the board switch");
            cy.get(ts(NAV_BACK)).click();

            cy.get(ts(puzzlesTestid.infinite)).click();
            cy.get(ts(puzzlesTestid.noPuzzle)).should("exist");
            expectBarStays(viewport);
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
            expectShellNav(true);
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

          it("R1581000 /daily", () => {
            cy.intercept("GET", "**/api/daily", { statusCode: 200, body: FINISHED_DAILIES });
            cy.visitAs(SIGNED_IN(), routes.daily());
            cy.get(ts(dailyTestid.gameRow), { timeout: timeouts.view }).should("have.length", FINISHED_DAILIES.games.length);
            expectShellNav(true);
            if (viewport.label === PHONE_LABEL) {
              // The list is taller than its room, so what follows scrolls something.
              cy.get(".one-screen__body").should(($body) => {
                expect($body[0]!.scrollHeight, "the list overflows its region").to.be.greaterThan($body[0]!.clientHeight);
              });
            }
            expectBarStays(viewport);
          });

          it("R1581000 /puzzles/rush, then the Rush battle", () => {
            cy.visitAs(SIGNED_IN(), "/puzzles/rush");
            cy.get(ts(puzzlesTestid.rushPicker), { timeout: BOOT_TIMEOUT }).should("be.visible");
            expectShellNav(true);
            expectBarStays(viewport);
            cy.get(ts(puzzlesTestid.battleOpen)).click();
            cy.get(ts(puzzlesTestid.battleLobby)).should("exist");
            expectBarStays(viewport);
          });

          it("R1581000 R3218000 /series, choosing a deck", () => {
            cy.intercept("GET", `**/api/series/${SERIES_ID}`, { statusCode: 200, body: seriesPicking(SERIES_ID, Date.now()) });
            cy.visitAs(SPARE(), routes.series(SERIES_ID));
            cy.get(ts(SERIES_SCORE), { timeout: timeouts.view }).should("be.visible");
            expectBackLinkBarOrder();
            cy.get(ts(menuShellTestid.root)).should("not.exist");
            expectOnScreen(viewport, ONE_SCREEN);
          });

          it("R1581000 R3218000 /activate, the check", () => {
            asPending();
            cy.visitAs(SPARE(), routes.activate());
            cy.get(ts(activateTestid.widget), { timeout: timeouts.view }).should("be.visible");
            expectBackLinkBarOrder();
            expectShellNav(true);
            expectOnScreen(viewport, ONE_SCREEN);
          });

          it("R1581000 /activate, the consent screen", () => {
            asPending({ ageCheckOwed: true, termsOwed: true });
            cy.visitAs(SPARE(), routes.activate());
            cy.get(ts(consentTestid.birthMonth), { timeout: timeouts.view }).should("be.visible");
            expectOnScreen(viewport, ONE_SCREEN);
          });
        });
      });
    }
  });
}
