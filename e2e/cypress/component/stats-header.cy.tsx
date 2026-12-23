// Issue #5480: /stats' header row, where a dev account's Fetch live (R5274000) sat beside Show card text
// (R3324003). R7324000 moved Fetch live into the page's Advanced; the #5480 mount below still holds the button's
// own size and face beside Show card text. The two are one size on one line: the same height and top, font size, padding and radius, with
// Fetch live's lacquer border kept. Measured in a real browser (jsdom has no layout; FetchLive.test.tsx reads
// the stylesheet's text instead) at a phone and a desktop width, and with the longest label it can show.
//
// The mount is the header as routes/stats.tsx draws it: the real `BackLink` with the page's title, the
// current-patch pill, Show card text and Fetch live, under the route's root classes, so the tavern's
// bare-button rule applies to both buttons as it does on the page. Every measurement is taken inside a
// `should` callback so it is retried until the layout has settled after `cy.viewport()`.
//
// #8886: and the whole page's Grid views, which mount only the rows near the view and take one cell's height for every
// row's (stats/VirtualGrid.tsx): in a real layout every mounted cell is one height, whatever its figures say, and the
// last card is where a scroll to the end finds it.

import { currentCatalog } from "../../../apps/web/src/game/currentCatalog.ts";
import { CardTextButton, cardTextTestid } from "../../../apps/web/src/routes/cardText.tsx";
import { BackLink } from "../../../apps/web/src/routes/nav.tsx";
import { FetchLive } from "../../../apps/web/src/stats/FetchLive.tsx";
import { LastUpdated } from "../../../apps/web/src/stats/LastUpdated.tsx";
import { statsTestid } from "../../../apps/web/src/stats/testids.ts";
import type {
  MeResponse,
  PublicStatsCardsResponse,
  PublicStatsGamesResponse,
  PublicStatsVersionsResponse,
} from "../../../apps/web/src/net/api.ts";
import { clearReadCache, keepRead } from "../../../apps/web/src/net/readCache.ts";
import StatsRoute from "../../../apps/web/src/routes/stats.tsx";
import { writeSession } from "../../../apps/web/src/net/session.ts";
import "../../../apps/web/src/auth/tavern.css";
import "../../../apps/web/src/routes/top-bar.css";
import "../../../apps/web/src/routes/stats.css";
import "../../../apps/web/src/tabs/tabs.css";
import { ts } from "../../support/testids.ts";

const TOKEN = "token-1";
/** The touch-target floor (B29) both buttons keep. */
const TOUCH_PX = 44;
/** The top bar's phone breakpoint (routes/top-bar.css). */
const PHONE_MAX_PX = 600;
/** How far from the viewport's edge the row's end may sit (the page's side padding). */
const END_SLACK_PX = 40;
/** Subpixel slack for edges the browser rounds. */
const EPSILON = 0.5;
/** R5974000: the tallest a chip may be on a phone (`--type-xs` text with a little padding). */
const CHIP_PHONE_MAX_PX = 20;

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

function Header({ withUpdated = false }: { withUpdated?: boolean }): React.ReactElement {
  return (
    <div className="app-shell app-shell--wide tavern stats-page one-screen">
      <header>
        <BackLink title="Statistics">
          <span className="stats-current-patch" data-testid={statsTestid.currentPatch}>
            Current patch v0.7.1
          </span>
          {withUpdated ? <LastUpdated /> : null}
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
        cy.intercept(
          { method: "GET", pathname: "/api/stats/loading" },
          { body: { loading: false, step: 0, steps: 3, elapsedMs: 0, expectedMs: null, loadedAgoMs: 0 } },
        );
        cy.viewport(width, height);
        cy.mount(<Header withUpdated />);
        cy.get(ts(statsTestid.fetchLive)).should("be.visible");
        cy.get(ts(statsTestid.lastUpdated)).should("be.visible");
      });

      it("Fetch live is the height and top of Show card text", () => {
        cy.get(ts(statsTestid.fetchLive)).should(() => {
          expectSameRow();
        });
      });

      it("R5974000 the chips stay on screen, small and on one line above the buttons on a phone, and beside them on a desktop", () => {
        cy.get(ts(statsTestid.fetchLive)).should(() => {
          const pill = Cypress.$(ts(statsTestid.currentPatch))[0]?.getBoundingClientRect();
          const updated = Cypress.$(ts(statsTestid.lastUpdated))[0]?.getBoundingClientRect();
          const card = buttons().card.getBoundingClientRect();
          expect(pill, "pill").to.not.equal(undefined);
          expect(updated, "last updated").to.not.equal(undefined);
          if (pill === undefined || updated === undefined) return;
          for (const chip of [pill, updated]) {
            expect(chip.left, "chip left").to.be.at.least(0);
            expect(chip.right, "chip right").to.be.at.most(width);
          }
          if (width <= PHONE_MAX_PX) {
            expect(updated.top, "Last updated on the pill's line").to.be.closeTo(pill.top, EPSILON);
            expect(pill.bottom, "pill above the buttons").to.be.at.most(card.top);
            expect(updated.bottom, "Last updated above the buttons").to.be.at.most(card.top);
            expect(pill.height, "pill height").to.be.at.most(CHIP_PHONE_MAX_PX);
          } else {
            for (const chip of [pill, updated]) {
              expect(chip.top + chip.height / 2, "chip on the buttons' line").to.be.within(card.top, card.bottom);
            }
          }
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

// A player's row holds no Fetch live, so the phone rule that starts the row at the left must not touch it:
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

// R5974000: the real page, at a phone's visible area in Safari (390x664, bars on) and its full screen (390x844),
// and at a desktop. The fixture is a dev account with six patches, so its Advanced button shows and five tabs are
// offered (R7324000).
const PHONES = [
  { width: 390, height: 664 },
  { width: 390, height: 844 },
] as const;
/** A phone too narrow for the four view tabs (R8229000), so their row scrolls (#8334). */
const NARROW_PHONE = { width: 320, height: 568 } as const;
/** The most of the screen's height the view tablist's top may sit at on a phone (#5974). */
const TABS_TOP_MAX_RATIO = 0.4;
/** `--space-9`, the room the tab rows' fade takes at their end. */
const FADE_PX = 24;
/** How much narrower than its tabs the view row is made, so they scroll however many fit the phone. */
const TABS_SQUEEZE = 0.6;
/** The tallest the desktop header's row is (Back's line). */
const DESKTOP_NAV_MAX_PX = 44;

const PATCH_GAMES: readonly (readonly [string, number])[] = [
  ["0.7.5", 19000],
  ["0.7.4", 9750],
  ["0.7.3", 12269],
  ["0.7.2", 8120],
  ["0.7.1", 7001],
  ["0.7.0", 5500],
];

const STATS_CARDS: PublicStatsCardsResponse = {
  patch: "0.7.5",
  previousPatch: null,
  gate: { cleared: true, liveGames: 19000, minLiveGames: 1000 },
  source: "live",
  sourceLabel: "Live games",
  pilot: "merged",
  pilotLabel: "All players",
  mode: "all",
  modeLabel: "All modes",
  minSample: 20,
  totalGames: 19000,
  cards: [],
  patches: PATCH_GAMES.map(([version, games]) => ({ versions: [version], games, liveGames: games })),
  summary: {
    totalGames: 19000,
    liveGames: 19000,
    activePatch: "0.7.5",
    source: "live",
    pilot: "merged",
    mode: "all",
    bestCard: null,
    worstCard: null,
  },
};

const STATS_GAMES: PublicStatsGamesResponse = {
  patch: "0.7.5",
  source: "live",
  sourceLabel: "Live games",
  mode: "all",
  modeLabel: "All modes",
  minSample: 20,
  totalGames: 19000,
  figures: null,
  pairs: [],
};

function mountStats(width: number, height: number): void {
  clearReadCache();
  writeSession({ accessToken: TOKEN });
  keepRead(TOKEN, "/api/auth/me", ME);
  cy.intercept({ method: "GET", pathname: "/api/stats/cards" }, (req) => {
    const patch = new URL(req.url).searchParams.get("patch") ?? "0.7.5";
    req.reply({ body: { ...STATS_CARDS, patch } });
  });
  cy.intercept(
    { method: "GET", pathname: "/api/stats/loading" },
    { body: { loading: false, step: 0, steps: 3, elapsedMs: 0, expectedMs: null, loadedAgoMs: 0 } },
  );
  cy.intercept({ method: "GET", pathname: "/api/stats/games" }, { body: STATS_GAMES });
  cy.viewport(width, height);
  cy.window({ log: false }).then((win) => {
    const url = new URL(win.location.href);
    url.search = "?tab=cards";
    win.history.replaceState(null, "", url);
  });
  cy.mount(<StatsRoute />);
  cy.get(ts(statsTestid.patchBar)).should("be.visible");
}

const first = (selector: string): HTMLElement => Cypress.$(selector)[0] as HTMLElement;

/** The view tab row scrolls under its fade, and once scrolled to its end its last tab sits clear of the fade's room. */
function expectViewTabsFadeAndClear(): void {
  cy.get(".stats-tabs").should(() => {
    const tabs = first(".stats-tabs");
    expect(tabs.scrollWidth, "the tabs overflow").to.be.greaterThan(tabs.clientWidth);
    expect(getComputedStyle(tabs).maskImage, "mask").to.contain("gradient");
  });
  cy.get(".stats-tabs").then(($tabs) => {
    $tabs[0]!.scrollLeft = $tabs[0]!.scrollWidth;
  });
  cy.get(".stats-tabs").should(() => {
    const tabs = first(".stats-tabs");
    const last = Cypress.$(".stats-tabs button").last()[0] as HTMLElement;
    expect(last.getBoundingClientRect().right, "last tab's right edge").to.be.at.most(
      tabs.getBoundingClientRect().right - FADE_PX + EPSILON,
    );
  });
}

describe("R5974000 /stats' top on a phone", () => {
  for (const { width, height } of PHONES) {
    describe(`${String(width)}x${String(height)}`, () => {
      beforeEach(() => {
        mountStats(width, height);
        cy.get(ts(statsTestid.advancedToggle)).should("be.visible");
        cy.get(ts(statsTestid.patchTab)).should("have.length", 5);
      });

      it("R5974000 the view tablist's top is at most 40% of the screen's height", () => {
        cy.get(".stats-tabs").should(() => {
          expect(first(".stats-tabs").getBoundingClientRect().top, "tablist top").to.be.at.most(
            TABS_TOP_MAX_RATIO * height,
          );
        });
      });

      it("R5974000 every patch tab shows its whole name and games, unclipped", () => {
        cy.get(ts(statsTestid.patchTab)).should(($tabs) => {
          const scroller = first(".stats-patch-tabs").getBoundingClientRect();
          let inside = 0;
          $tabs.each((_, tab) => {
            const box = tab.getBoundingClientRect();
            expect(tab.scrollWidth, "tab scrollWidth").to.be.at.most(tab.clientWidth);
            for (const part of tab.querySelectorAll<HTMLElement>(".stats-patch-tab-name, .stats-patch-tab-games")) {
              expect(part.scrollWidth, "label scrollWidth").to.be.at.most(part.clientWidth);
              expect(part.getBoundingClientRect().right, "label right").to.be.at.most(box.right + EPSILON);
            }
            if (box.left >= scroller.left - EPSILON && box.right <= scroller.right + EPSILON) inside += 1;
          });
          expect(inside, "tabs fully inside the scroller").to.be.at.least(2);
        });
      });

      it("R5974000 every header, patch bar and view tab button keeps a 44 px touch target", () => {
        cy.get(ts(statsTestid.patchBar)).should(() => {
          const all = Cypress.$(`header button, ${ts(statsTestid.patchBar)} button, .stats-tabs button`);
          expect(all.length, "buttons").to.be.greaterThan(8);
          all.each((_, button) => {
            const box = button.getBoundingClientRect();
            expect(box.width, `${button.textContent ?? ""} width`).to.be.at.least(TOUCH_PX - EPSILON);
            expect(box.height, `${button.textContent ?? ""} height`).to.be.at.least(TOUCH_PX - EPSILON);
          });
        });
      });

      it("R7324000 no games tile takes a row: the patch tabs carry the games", () => {
        cy.get(ts(statsTestid.patchTab)).first().should("contain.text", "games");
        cy.get(".stats-page > .stats-summary-tiles").should("not.exist");
      });

      it("R5974000 the view tabs fade where they scroll on, and the last one clears the fade", () => {
        // #8265 took the Tokens tab away, so the four views now fit a 390 px phone exactly; a narrower row
        // keeps them scrolling, as a longer translation or a fifth view would, so the fade is still proved.
        // The 320 px case below proves it on a row no style narrows.
        cy.get(".stats-tabs").then(($tabs) => {
          $tabs[0]!.style.maxWidth = `${String(Math.floor($tabs[0]!.scrollWidth * TABS_SQUEEZE))}px`;
        });
        expectViewTabsFadeAndClear();
      });

      it("R5974000 stepping to an older patch brings its tab into view", () => {
        for (const version of ["0.7.4", "0.7.3", "0.7.2", "0.7.1"]) {
          cy.get(ts(statsTestid.patchPrevious)).click();
          cy.get(`${ts(statsTestid.patchTab)}[aria-pressed="true"]`).should("contain", version);
        }
        cy.get(`${ts(statsTestid.patchTab)}[aria-pressed="true"]`).should((pressed) => {
          const scroller = first(".stats-patch-tabs").getBoundingClientRect();
          const box = pressed[0]!.getBoundingClientRect();
          expect(box.left, "pressed tab left").to.be.at.least(scroller.left - EPSILON);
          expect(box.right, "pressed tab right").to.be.at.most(scroller.right - FADE_PX + EPSILON);
        });
      });
    });
  }
});

// R5974000 on the narrowest phone the other specs use (board-layout.cy.tsx, mobile-ux.cy.tsx): there the four view
// tabs no longer fit, so the row scrolls under its fade.
describe(`R5974000 /stats' view tabs on a ${String(NARROW_PHONE.width)}x${String(NARROW_PHONE.height)} phone`, () => {
  beforeEach(() => {
    mountStats(NARROW_PHONE.width, NARROW_PHONE.height);
    cy.get(ts(statsTestid.advancedToggle)).should("be.visible");
  });

  it("R5974000 the view tabs fade where they scroll on, and the last one clears the fade", () => {
    expectViewTabsFadeAndClear();
  });
});

describe("R5974000 /stats' header and patch bar at 1280x720 are laid out as before", () => {
  beforeEach(() => {
    mountStats(1280, 720);
    cy.get(ts(statsTestid.advancedToggle)).should("be.visible");
    cy.get(ts(statsTestid.patchTab)).should("have.length", 5);
  });

  it("R5974000 the header is one row of the title, chips and buttons, at the old sizes", () => {
    cy.get(ts(statsTestid.currentPatch)).should(() => {
      expect(first("header .screen-nav").getBoundingClientRect().height, "nav height").to.be.at.most(
        DESKTOP_NAV_MAX_PX,
      );
      const chip = getComputedStyle(first(ts(statsTestid.currentPatch)));
      expect(chip.fontSize, "chip font size").to.equal("12px");
      expect(chip.paddingLeft, "chip padding").to.equal("10px");
    });
  });

  it("R5974000 the arrows, tabs and search share a line, and the tabs fit with no fade", () => {
    cy.get(ts(statsTestid.patchBar)).should(() => {
      const centre = (selector: string): number => {
        const box = first(selector).getBoundingClientRect();
        return box.top + box.height / 2;
      };
      const row = centre(ts(statsTestid.patchPrevious));
      expect(centre(ts(statsTestid.patchTab)), "tab centre").to.be.closeTo(row, 1);
      expect(centre(ts(statsTestid.patchNext)), "next centre").to.be.closeTo(row, 1);
      expect(centre(ts(statsTestid.patchSearch)), "search centre").to.be.closeTo(row, 1);
      expect(getComputedStyle(first(ts(statsTestid.patchTab))).paddingLeft, "tab padding").to.equal("18px");
      const scroller = first(".stats-patch-tabs");
      expect(scroller.scrollWidth, "the tabs fit").to.be.at.most(scroller.clientWidth);
      expect(getComputedStyle(scroller).maskImage, "patch mask").to.equal("none");
      expect(getComputedStyle(first(".stats-tabs")).maskImage, "tabs mask").to.equal("none");
    });
  });

  it("R5974000 the page keeps its 14 px gap", () => {
    cy.get(".stats-page").should(() => {
      expect(getComputedStyle(first(".stats-page")).rowGap, "page gap").to.equal("14px");
    });
  });
});

/** #8886: enough cards that the grid has many rows the view does not reach. */
const GRID_CARDS = 200;
function gridCards(): PublicStatsCardsResponse["cards"] {
  return Object.values(currentCatalog().cards)
    .filter((def) => !def.token)
    .slice(0, GRID_CARDS)
    .map((def, at) => {
      // One in four is short of games, so a row holds rated and unrated cards side by side.
      const rated = at % 4 !== 3;
      return {
        id: def.id,
        name: def.name,
        cost: typeof def.cost === "number" ? def.cost : 0,
        rarity: def.rarity,
        set: def.set,
        // Falling with the place in the list, so a sort by games keeps the list's order.
        games: 123_456 - at,
        winRate: rated ? 0.512 : null,
        winRateLow: rated ? 0.478 : null,
        winRateHigh: rated ? 0.546 : null,
        adjustedWinRate: rated ? 0.512 : null,
        adjustedLow: rated ? 0.478 : null,
        adjustedHigh: rated ? 0.546 : null,
        decisiveness: rated ? 0.142 : null,
        tier: rated ? "B" : null,
        playRate: 0.5,
        hasEnoughGames: rated,
      };
    });
}

function gridVersions(cards: PublicStatsCardsResponse["cards"]): PublicStatsVersionsResponse {
  return {
    pilot: "merged",
    mode: "all",
    bandLow: 0.45,
    bandHigh: 0.55,
    minSample: 20,
    versions: cards.flatMap((card, at) => {
      const figures = {
        games: card.games,
        adjustedWinRate: card.adjustedWinRate ?? null,
        adjustedLow: card.adjustedLow ?? null,
        adjustedHigh: card.adjustedHigh ?? null,
        decisiveness: card.decisiveness ?? null,
        winRate: card.winRate,
        tier: card.tier ?? null,
        hasEnoughGames: card.hasEnoughGames,
        card: card.id,
        name: card.name,
        iteration: "v12b",
      };
      // The longest span a row prints, and the shortest.
      const live = { ...figures, id: `${card.id}~v0.6.10`, first: "v0.6.10", last: "v0.7.5", live: true, patches: at % 2 === 0 ? 12 : 1 };
      const old = { ...figures, id: `${card.id}~v0.5.1`, first: "v0.5.1", last: at % 2 === 0 ? "v0.5.1" : "v0.6.9", live: false, patches: 11 };
      return [old, live];
    }),
  };
}

function mountGrid(width: number, height: number, search: string): void {
  clearReadCache();
  writeSession({ accessToken: TOKEN });
  keepRead(TOKEN, "/api/auth/me", ME);
  const cards = gridCards();
  cy.intercept({ method: "GET", pathname: "/api/stats/cards" }, { body: { ...STATS_CARDS, cards } });
  cy.intercept({ method: "GET", pathname: "/api/stats/versions" }, { body: gridVersions(cards) });
  cy.intercept(
    { method: "GET", pathname: "/api/stats/loading" },
    { body: { loading: false, step: 0, steps: 3, elapsedMs: 0, expectedMs: null, loadedAgoMs: 0 } },
  );
  cy.intercept({ method: "GET", pathname: "/api/stats/games" }, { body: STATS_GAMES });
  cy.viewport(width, height);
  cy.window({ log: false }).then((win) => {
    const url = new URL(win.location.href);
    url.search = search;
    win.history.replaceState(null, "", url);
  });
  cy.mount(<StatsRoute />);
}

/** Every mounted cell is as tall as the grid's row tracks, and the grid mounts only some of its `total`. */
function expectOneHeight(testid: string, total: number): void {
  cy.get(ts(testid)).should(($grid) => {
    const grid = $grid[0] as HTMLElement;
    expect(grid.className, "virtual").to.contain("stats-grid--virtual");
    const track = Number.parseFloat(grid.style.gridTemplateRows.replace(/^repeat\(\d+, /u, ""));
    const cells = [...grid.querySelectorAll<HTMLElement>("li")];
    expect(cells.length, "mounted").to.be.within(2, total / 2);
    for (const cell of cells) {
      expect(cell.getBoundingClientRect().height, `height of ${cell.dataset.key ?? ""}`).to.be.closeTo(track, EPSILON);
      for (const part of cell.querySelectorAll<HTMLElement>("dt, dd")) {
        expect(part.scrollWidth, `width of ${part.textContent ?? ""}`).to.be.at.most(part.clientWidth + 1);
      }
    }
  });
}

/** Scrolls whatever holds the grid to its end. */
function scrollToEnd(testid: string): void {
  cy.get(ts(testid)).then(($grid) => {
    let box: HTMLElement | null = $grid[0] as HTMLElement;
    while (box !== null && !(box.scrollHeight > box.clientHeight && getComputedStyle(box).overflowY !== "visible")) {
      box = box.parentElement;
    }
    const scroller = box ?? (document.scrollingElement as HTMLElement);
    scroller.scrollTop = scroller.scrollHeight;
    scroller.dispatchEvent(new Event("scroll"));
  });
}

const GRIDS = [
  { view: "Cards", search: "?view=grid&sort=games&ranges=1", testid: statsTestid.cardsGrid, total: GRID_CARDS },
  { view: "Experimental Versions", search: "?tab=experimental&experimental=versions&view=grid&sort=games&ranges=1", testid: statsTestid.versionsGrid, total: GRID_CARDS * 2 },
] as const;

describe("#8886 /stats' grids in a real layout", () => {
  for (const { label, width, height } of VIEWPORTS) {
    for (const { view, search, testid, total } of GRIDS) {
      it(`#8886 every mounted grid cell is one height, and the last card is reached by scrolling: ${view}, ${label}`, () => {
        mountGrid(width, height, search);
        expectOneHeight(testid, total);
        scrollToEnd(testid);
        cy.get(`${ts(testid)} li[data-card-id="${gridCards()[GRID_CARDS - 1]?.id ?? ""}"]`)
          .last()
          .should("be.visible");
        expectOneHeight(testid, total);
      });
    }
  }
});
