// #5748: iOS Safari zooms the page into a focused input or select whose text is under 16 px, and it stays zoomed
// after the keyboard closes. The Collection's and the deck builder's searches are held in collection-screen.cy.tsx
// and deckbuilder-layout.cy.tsx; this holds the Card Almanac's search and sort menu and the three search boxes of
// the public Statistics page (cards, players, patches). Measured in a real browser, at a phone's 390x844 (16 px or
// more) and at a desktop's 1280x720 with a fine pointer (the 14 px they always had, so its layout does not move).

import { DB_SEARCH, DB_SORT } from "../../../apps/web/src/game/deckbuilder/testids.ts";
import type { PublicPlayersResponse, PublicStatsCardsResponse } from "../../../apps/web/src/net/api.ts";
import { clearReadCache } from "../../../apps/web/src/net/readCache.ts";
import AlmanacRoute from "../../../apps/web/src/routes/almanac.tsx";
import StatsRoute from "../../../apps/web/src/routes/stats.tsx";
import { statsTestid } from "../../../apps/web/src/stats/testids.ts";
import { DESKTOP_FIELD_FONT_PX, expectFontPx, expectNoFocusZoom } from "../../support/focusZoom.ts";
import { ts } from "../../support/testids.ts";

const SIZES = [
  { width: 390, height: 844, says: "are 16 px or larger", expectFont: expectNoFocusZoom },
  {
    width: 1280,
    height: 720,
    says: `keep their ${String(DESKTOP_FIELD_FONT_PX)} px`,
    expectFont: (selector: string): void => {
      expectFontPx(selector, DESKTOP_FIELD_FONT_PX);
    },
  },
] as const;

/** Games a patch holds, over the 1,000 under which its Cards tab says it is still collecting its data (R3324000). */
const PATCH_GAMES = 3000;

/** The one read the Cards tab makes, with no cards: the filters (and so the search) draw all the same. */
const STATS_CARDS: PublicStatsCardsResponse = {
  patch: "0.6.2",
  previousPatch: null,
  gate: { cleared: true, liveGames: PATCH_GAMES, minLiveGames: 1000 },
  source: "live",
  sourceLabel: "Live games",
  pilot: "merged",
  pilotLabel: "All players",
  mode: "all",
  modeLabel: "All modes",
  minSample: 20,
  totalGames: PATCH_GAMES,
  cards: [],
  patches: [
    { versions: ["0.6.2"], games: PATCH_GAMES, liveGames: PATCH_GAMES },
    { versions: ["0.6.1"], games: PATCH_GAMES, liveGames: PATCH_GAMES },
  ],
  summary: {
    totalGames: PATCH_GAMES,
    liveGames: PATCH_GAMES,
    activePatch: "0.6.2",
    source: "live",
    pilot: "merged",
    mode: "all",
    bestCard: null,
    worstCard: null,
  },
};

/** The Players tab's read, with no players. */
const STATS_PLAYERS: PublicPlayersResponse = { players: [], page: 1, limit: 50 };

/** The Players tab's box has no test id. */
const PLAYER_SEARCH = ".stats-player-head .stats-search-input";

/** The page reads its tab from the address as it mounts, and the address outlives a test, so each test sets its own. */
function openStatsAt(tab: "cards" | "players"): void {
  cy.window({ log: false }).then((win) => {
    const url = new URL(win.location.href);
    url.searchParams.set("tab", tab);
    win.history.replaceState(null, "", url);
  });
}

describe("#5748 the Almanac's search and sort menu do not make iOS zoom the page", () => {
  for (const { width, height, says, expectFont } of SIZES) {
    it(`#5748 at ${String(width)}x${String(height)} the search and the sort menu ${says}`, () => {
      cy.viewport(width, height);
      cy.mount(<AlmanacRoute />);
      cy.get(ts(DB_SEARCH)).should("be.visible");
      cy.get(ts(DB_SORT)).should("be.visible");
      expectFont(ts(DB_SEARCH));
      expectFont(ts(DB_SORT));
    });
  }
});

describe("#5748 the Statistics page's three search boxes do not make iOS zoom the page", () => {
  beforeEach(() => {
    clearReadCache();
    cy.intercept({ method: "GET", pathname: "/api/stats/cards" }, { body: STATS_CARDS });
    cy.intercept({ method: "GET", pathname: "/api/stats/players" }, { body: STATS_PLAYERS });
  });

  for (const { width, height, says, expectFont } of SIZES) {
    const where = `${String(width)}x${String(height)}`;

    it(`#5748 at ${where} the card search and the patch search ${says}`, () => {
      cy.viewport(width, height);
      openStatsAt("cards");
      cy.mount(<StatsRoute />);
      cy.get(ts(statsTestid.searchInput)).should("be.visible");
      expectFont(ts(statsTestid.searchInput));
      // The patch search is a dialog, opened from the patch bar's end.
      cy.get(ts(statsTestid.patchSearch)).click();
      cy.get(ts(statsTestid.patchSearchInput)).should("be.visible");
      expectFont(ts(statsTestid.patchSearchInput));
    });

    it(`#5748 at ${where} the player search ${says}`, () => {
      cy.viewport(width, height);
      openStatsAt("players");
      cy.mount(<StatsRoute />);
      cy.get(PLAYER_SEARCH).should("be.visible");
      expectFont(PLAYER_SEARCH);
    });
  }
});
