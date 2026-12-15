// 47 — every control under a finger takes a tap across 44x44 px (issue #2122, part of #2036, R2122000).
// Each test opens one screen and runs `expectHitAreas`: the practice board at BUILD M5-T1's phone (390x844),
// and every menu at each of issue #3728's sizes (`MENU_SIZES`, support/config.ts, R3728000), the menus'
// shell's navigation among the controls measured. R2122000's bands are drawn on a phone or under a coarse
// pointer (`(pointer: coarse), (max-width: 600px)`), so over 600 px the browser emulates touch, as an iPad
// is held (CDP's `Emulation.setTouchEmulationEnabled`, Chrome only). Three tests check the measure itself
// (index.css's `--hit-min` is `HIT_MIN_PX`, a probe narrower than the minimum fails, and a band clipped by its
// scrolling region covers nothing past the region's edge, R7439000).
// Daily only (issue #4092): SMOKE in scripts/shard-specs.mjs does not hold 47, which took a smoke shard to
// itself (6 minutes); super.yml plays it. Networked as 46.

import {
  consentTestid,
  inviteTestid,
  landingTestid,
  loginTestid,
  resetTestid,
  shellTestid,
} from "../../../apps/web/src/auth/testids.ts";
import { BREAKPOINT_PX } from "../../../apps/web/src/breakpoints.ts";
import { inboxTestid } from "../../../apps/web/src/inbox/testids.ts";
import { patchTestid } from "../../../apps/web/src/patches/testids.ts";
import { practiceTestid } from "../../../apps/web/src/practice/testids.ts";
import { SERIES_MAX_GAMES, SERIES_PICK_SECONDS, SERIES_WINS_NEEDED } from "../../../apps/web/src/wire/serverConfig.ts";
import { allCardIds, cardId } from "../../support/cards.ts";
import { MENU_SIZES, accounts, constants, routes, seedFor, timeouts, viewports, type MenuSize } from "../../support/config.ts";
import { HIT_MIN_PX, PX_DIGITS, emulateTouch, expectHitAreas, hitAreaProblems } from "../../support/hitAreas.ts";
import { expectNoRefusal, watchRefusals } from "../../support/refusals.ts";
import { visitStatsFigures } from "../../support/stats.ts";
import {
  COLLECTION_DECKS,
  COLLECTION_GRID,
  COLLECTION_JLORE,
  COLLECTION_SCREEN,
  PLAY_HUB,
  PLAY_SIGN_IN,
  PROMPT_SUBMIT,
  REPLAYS_ROOT,
  SERIES_SCORE,
  SHOP_CATEGORY_FEATURED,
  SHOP_CATEGORY_PACKS,
  SHOP_PANEL,
  SHOP_STOREFRONT,
  deckRowId,
  promptOf,
  ts,
} from "../../support/testids.ts";
import { SETTINGS_OPEN_NAV, SETTINGS_PANEL } from "../../support/ux.ts";
import { CARD_POOL, WORKSHOP } from "../../../apps/web/src/game/deckbuilder/testids.ts";
import { togetherTestid } from "../../../apps/web/src/together/testids.ts";
import { testid as gameTestid } from "../../../apps/web/src/game/contract.ts";
import { asPending } from "../../support/shell.ts";

/** The practice worker loads the engine, the card scripts and the AI before its first answer. */
const BOOT_TIMEOUT = 60_000;
/** The card pool of a big list takes a while to draw its first cards on a cold browser. */
const CARD_POOL_TIMEOUT = 30_000;
const MS_PER_SECOND = 1000;
const SEED = seedFor("47-tap-areas");
/** The series the intercept answers, as spec 46's: a v4 UUID's shape, nothing the server holds. */
const SERIES_ID = "00000000-0000-4000-8000-000000002122";
/**
 * R109 refuses an account past 300 requests a minute, and every signed-in screen also makes the shell's and the
 * inbox's reads (#3902) and opens the social socket (R2478000), so a size's signed-in screens are spread over the
 * four players (each owns every card, A6), at most five each, as 46's are (#7306). Fifteen screens a size as p2 spent
 * its minute (#3902), and ten as p2 with nine as p4 still did: at 1180x820 `/account`'s rank never drew, and at
 * 744x1133 freeing p2 met a 429 (#7376). p1 and p2 open none of a size's last five screens, since the
 * spec after 47 on a shard may spend them at once (49 frees p2 and p1, installs a loadout and plays a match).
 *
 * p2 opens `/play`, the news' bookmark, `/decks`, `/decks` with a deck open, and the Collection's Decks tab, whose
 * tiles are the deck that test saved; no other account here writes decks.
 */
const DECKS = accounts.p2;
/** p1 opens `/account`, `/replays` and the Collection's Cards, Cosmetics and Progress tabs, none of which it writes to. */
const COLLECTOR = accounts.p1;
/** p4 opens the inbox, `/account`'s Match history, `/shop`, its Card Packs and `/invite`'s code screen. */
const SHOPPER = accounts.p4;
/** p3 opens `/leaderboard`, `/together`, `/series` and `/invite`'s consent screen. */
const SOCIAL = accounts.p3;
/**
 * `GET /api/daily` as the inbox reads it (`DailyList`, apps/web/src/net/daily.ts): one game on the player's
 * move (a Play link) and one incoming challenge (an Open link), the two rows whose answers are links (#3958).
 */
const DAILY_LIST = {
  games: [
    {
      matchId: "00000000-0000-4000-8000-000000003958",
      mode: "random",
      perMoveDays: 1,
      seat: "p1",
      opponent: { profileId: "00000000-0000-4000-8000-0000000039a1", username: "Rival#1" },
      portraits: { me: "vanilla", them: "gary" },
      turn: 1,
      life: { me: 30, them: 30 },
      hasMove: true,
      theirMove: false,
      deadline: null,
      over: false,
      result: null,
      endedAt: null,
      createdAt: 0,
    },
  ],
  challenges: {
    incoming: [
      {
        id: "00000000-0000-4000-8000-0000000039b1",
        kind: "challenge",
        from: { profileId: "00000000-0000-4000-8000-0000000039a2", username: "Friend#2" },
        to: null,
        mode: "random",
        perMoveDays: 1,
        expiresAt: 32_503_680_000_000,
        createdAt: 0,
      },
    ],
    outgoing: [],
  },
  seeks: [],
  waiting: 1,
};
/**
 * `GET /api/news` as the Home's bookmark reads it (`NewsResponse`, apps/web/src/net/api.ts): one live, unclaimed
 * alert. The server's own list lapses with each entry's `NEWS_TTL_DAYS`, so a bookmark that waits for it vanishes (#3958).
 */
const NEWS_LIST = {
  news: [
    {
      id: "r3958-alert",
      kind: "alert",
      version: null,
      title: "A notice",
      summary: "One live entry, so the bookmark draws.",
      postedAt: 0,
      reward: null,
      claimed: false,
    },
  ],
};
/** The screens whose testids live in their route's component file, which this project does not type-check. */
const SCREEN = {
  accountRank: "account-rank",
  accountHistoryAll: "account-history-all",
  leaderboardSeason: "leaderboard-season",
  almanac: "almanac",
} as const;
/** When the faked match history's games ended, a fixed moment so each row's date is the same width on every run. */
const HISTORY_GAME_ENDED_AT = Date.UTC(2026, 10, 1, 18);
/** What `GET /api/replays` answers for `/account`'s Match history (R3957000): three games, so "All replays" sits under a last row with a "Watch replay". */
const HISTORY_REPLAYS = {
  replays: (
    [
      ["h1", "bo1", "win"],
      ["h2", "random", "loss"],
      ["h3", null, "draw"],
    ] as const
  ).map(([matchId, mode, result]) => ({
    matchId,
    mode,
    endedAt: HISTORY_GAME_ENDED_AT,
    seat: "p1",
    result,
    turns: 7,
    steps: 40,
    portraits: { p1: "gary", p2: "timmy" },
    opponent: { profileId: "p2", username: "Grape#12" },
  })),
  nextBefore: null,
};
/** The measure's own probe: this much narrower than the minimum and taller, its ::before no height and this far past each side. */
const PROBE_PX = 14;
const PROBE_TESTID = "tap-probe";
/**
 * R7439000's probe, in px: a scrolling region at `top`/`left`, `width` by `height`, holding a link `link` tall
 * and `width / 2` wide that straddles its bottom edge, whose ::before reaches `PROBE_PX` past it each way down
 * and `bandSide` across (site-footer.css's band), and a button `HIT_MIN_PX` square under the link, outside
 * the region and inside the band's reach.
 */
const CLIP_PROBE = { top: 100, left: 40, width: 240, height: 120, link: 20, bandSide: 6 };
const CLIP_PROBE_TESTID = { region: "tap-probe-region", link: "tap-probe-link", button: "tap-probe-button" };

/** A menu's check: `expectHitAreas` at `size`, then that the API refused none of the test's requests (R109, support/refusals.ts). */
function expectMenuHitAreas(size: MenuSize): void {
  expectHitAreas(size);
  expectNoRefusal();
}

/** A series picking among three decks, the clock running: its tallest screen (`SeriesView`, apps/web/src/net/api.ts); `now` stands for the server's clock (R333). */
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

describe(`47 — every control under a finger takes a tap across ${String(HIT_MIN_PX)}x${String(HIT_MIN_PX)} px (issue #2122)`, () => {
  after(() => {
    emulateTouch(false);
  });

  describe(`the measure and the board, ${viewports.phone.label} ${String(viewports.phone.width)}x${String(viewports.phone.height)}`, () => {
    beforeEach(() => {
      emulateTouch(false);
      cy.viewport(viewports.phone.width, viewports.phone.height);
      cy.signOut();
    });

    it("R2122000 index.css's --hit-min is the spec's minimum", () => {
      cy.visit("/no-such-menu");
      cy.get(ts(shellTestid.notFound), { timeout: timeouts.view }).should("be.visible");
      cy.document().should((doc) => expect(getComputedStyle(doc.documentElement).getPropertyValue("--hit-min").trim(), "index.css's --hit-min").to.eq(`${String(HIT_MIN_PX)}px`));
    });

    it("R2122000 a band with no height widens nothing: a control narrower than the minimum fails, however tall", () => {
      cy.visit("/no-such-menu");
      cy.get(ts(shellTestid.notFound), { timeout: timeouts.view }).should("be.visible");
      cy.document().then((doc) => {
        const band = doc.createElement("style");
        band.textContent = `[data-testid="${PROBE_TESTID}"]::before { content: ""; position: absolute; top: 50%; bottom: 50%; left: -${String(PROBE_PX)}px; right: -${String(PROBE_PX)}px; }`;
        const probe = doc.createElement("button");
        probe.dataset.testid = PROBE_TESTID;
        Object.assign(probe.style, { position: "fixed", top: "50%", left: "50%", padding: "0", width: `${String(HIT_MIN_PX - PROBE_PX)}px`, height: `${String(HIT_MIN_PX + PROBE_PX)}px` });
        doc.head.append(band);
        doc.body.append(probe);
      });
      const size = `${(HIT_MIN_PX - PROBE_PX).toFixed(PX_DIGITS)}x${(HIT_MIN_PX + PROBE_PX).toFixed(PX_DIGITS)} px`;
      cy.window().should((win) => expect(hitAreaProblems(win), "what the measure says of the probe").to.include(`${PROBE_TESTID}: its hit area is ${size}, short of ${String(HIT_MIN_PX)} px across`));
    });

    // The scrolling region clips the link's band at its edge in the browser, so a tap on the button below reaches
    // the button: the measure clips the band there too, and fails it once the region clips nothing.
    it("R7439000 a band past its scrolling region's edge covers nothing outside it, and the same band unclipped does", () => {
      const px = (n: number) => `${String(n)}px`;
      cy.visit("/no-such-menu");
      cy.get(ts(shellTestid.notFound), { timeout: timeouts.view }).should("be.visible");
      cy.document().then((doc) => {
        const band = doc.createElement("style");
        band.textContent = `[data-testid="${CLIP_PROBE_TESTID.link}"]::before { content: ""; position: absolute; inset: -${px(PROBE_PX)} -${px(CLIP_PROBE.bandSide)}; }`;
        const region = doc.createElement("div");
        region.dataset.testid = CLIP_PROBE_TESTID.region;
        Object.assign(region.style, { position: "fixed", top: px(CLIP_PROBE.top), left: px(CLIP_PROBE.left), width: px(CLIP_PROBE.width), height: px(CLIP_PROBE.height), overflowY: "auto" });
        const link = doc.createElement("a");
        link.href = "#";
        link.dataset.testid = CLIP_PROBE_TESTID.link;
        Object.assign(link.style, { position: "absolute", left: "0", top: px(CLIP_PROBE.height - CLIP_PROBE.link / 2), width: px(CLIP_PROBE.width / 2), height: px(CLIP_PROBE.link) });
        const spacer = doc.createElement("div");
        spacer.style.height = px(CLIP_PROBE.height * 2);
        region.append(link, spacer);
        const button = doc.createElement("button");
        button.dataset.testid = CLIP_PROBE_TESTID.button;
        Object.assign(button.style, { position: "fixed", top: px(CLIP_PROBE.top + CLIP_PROBE.height + CLIP_PROBE.link / 2), left: px(CLIP_PROBE.left), padding: "0", width: px(HIT_MIN_PX), height: px(HIT_MIN_PX) });
        doc.head.append(band);
        doc.body.append(region, button);
      });
      const covers = `${CLIP_PROBE_TESTID.link}: its hit area covers ${CLIP_PROBE_TESTID.button}`;
      cy.window().should((win) => {
        const region = win.document.querySelector(ts(CLIP_PROBE_TESTID.region));
        expect(region?.scrollHeight ?? 0, "the region scrolls").to.be.above(CLIP_PROBE.height);
        expect(hitAreaProblems(win), "what the measure says of the clipped band").to.not.include(covers);
      });
      cy.get(ts(CLIP_PROBE_TESTID.region)).invoke("css", "overflow", "visible");
      cy.window().should((win) => expect(hitAreaProblems(win), "what the measure says of the band unclipped").to.include(covers));
    });

    it("R2122000 the board, a practice game: the mulligan, then the first turn", () => {
      cy.visit(`${routes.practice()}?${new URLSearchParams({ seed: SEED, difficulty: "easy", deck: "random", seat: "p1", pace: "fast" }).toString()}`);
      // No HUD above the board (#2878): the enemy hero's seat names the AI and the difficulty.
      cy.get(ts("hero-opponent"), { timeout: BOOT_TIMEOUT }).should("contain.text", "AI · Easy");
      cy.get(ts(practiceTestid.hud)).should("not.exist");
      cy.get(ts(gameTestid.board), { timeout: BOOT_TIMEOUT }).should("be.visible");
      cy.get(promptOf("mulligan"), { timeout: BOOT_TIMEOUT }).should("be.visible");
      cy.settled();
      expectHitAreas(viewports.phone);
      cy.get(ts(PROMPT_SUBMIT)).click();
      cy.get(promptOf("mulligan"), { timeout: BOOT_TIMEOUT }).should("not.exist");
      cy.settled();
      expectHitAreas(viewports.phone);
    });
  });

  for (const size of MENU_SIZES) {
    describe(`R3728000 ${size.label}`, () => {
      beforeEach(() => {
        emulateTouch(size.width > BREAKPOINT_PX.phone);
        cy.viewport(size.width, size.height);
        watchRefusals();
      });

      describe("signed out", () => {
        beforeEach(() => {
          cy.signOut();
        });

        it("R2122000 /", () => {
          cy.visit("/");
          cy.get(ts(landingTestid.root), { timeout: timeouts.view }).should("be.visible");
          // The fan's cards are dealt in (R704): measured once every one is drawn.
          cy.get(`${ts(landingTestid.fan)} .landing-fan-card--face`, { timeout: timeouts.view }).should(($cards) => {
            expect($cards.length, "the fan holds its cards").to.be.greaterThan(0);
            for (const card of $cards.toArray()) expect(getComputedStyle(card).opacity, "a dealt card").to.eq("1");
          });
          expectMenuHitAreas(size);
        });

        it("R2122000 /, the settings open", () => {
          cy.visit("/");
          cy.get(ts(landingTestid.root), { timeout: timeouts.view }).should("be.visible");
          cy.get(ts(SETTINGS_OPEN_NAV)).click();
          cy.get(ts(SETTINGS_PANEL), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 /login", () => {
          cy.visit(routes.login());
          cy.get(ts(loginTestid.form), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 /login, creating an account", () => {
          cy.visit(routes.login());
          cy.get(ts(loginTestid.mode), { timeout: timeouts.view }).click();
          cy.get(ts(loginTestid.form)).should("have.attr", "data-mode", "signUp");
          cy.get(ts(consentTestid.birthYear)).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 /reset-password", () => {
          cy.visit("/reset-password");
          cy.get(ts(resetTestid.screen), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 /almanac", () => {
          cy.visit("/almanac");
          cy.get(ts(SCREEN.almanac), { timeout: timeouts.view }).should("be.visible");
          cy.get(ts(CARD_POOL), { timeout: CARD_POOL_TIMEOUT }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 /patch-notes", () => {
          cy.visit("/patch-notes");
          cy.get(ts(patchTestid.screen), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 R3324000 /stats", () => {
          // A newest patch still collecting its data is checked too, then the patch before with its figures.
          visitStatsFigures(() => {
            expectHitAreas(size);
          });
          expectMenuHitAreas(size);
        });

        it("R2122000 /practice", () => {
          cy.visit(routes.practice());
          cy.get(ts(practiceTestid.setup), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 /play, signed out", () => {
          cy.visit(routes.play());
          cy.get(ts(PLAY_SIGN_IN), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 /replays, signed out", () => {
          cy.visit(routes.replays());
          cy.get(ts(REPLAYS_ROOT), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 a path nothing is at", () => {
          cy.visit("/no-such-menu");
          cy.get(ts(shellTestid.notFound), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 R3127000 the static 404 page's link, its script blocked", () => {
          cy.intercept({ method: "GET", url: "**/assets/*.js" }, { forceNetworkError: true });
          cy.visit("/404.html");
          cy.get(ts(shellTestid.notFoundStatic), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });
      });

      describe("signed in", () => {
        before(() => {
          for (const account of [DECKS, COLLECTOR, SHOPPER, SOCIAL]) cy.freeAccount(account());
        });

        it("R2122000 /play", () => {
          cy.visitAs(DECKS(), routes.play());
          cy.get(ts(PLAY_HUB), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 R2035000 R2875002 /, the news' bookmark", () => {
          cy.intercept("GET", "**/api/news", { body: NEWS_LIST });
          cy.visitAs(DECKS(), "/");
          cy.get(ts(landingTestid.newsBookmark), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 R3729002 the inbox, a daily move and a daily challenge", () => {
          cy.intercept("GET", "**/api/daily", { body: DAILY_LIST });
          cy.visitAs(SHOPPER(), routes.collection());
          cy.get(ts(inboxTestid.bell), { timeout: timeouts.view }).should("be.visible").click();
          cy.get(ts(inboxTestid.play), { timeout: timeouts.view }).should("be.visible");
          cy.get(ts(inboxTestid.open)).should("be.visible");
          // The hit area alone cannot tell: index.css's ::before band stretches a bare link's tap area to
          // --hit-min, so the link's own box is held to the button's size and shape as well (#3958).
          for (const id of [inboxTestid.play, inboxTestid.open]) {
            cy.get(ts(id)).should(($link) => {
              const style = $link[0]!.ownerDocument.defaultView!.getComputedStyle($link[0]!);
              expect($link[0]!.getBoundingClientRect().height, `${id}'s own height`).to.be.at.least(HIT_MIN_PX);
              // A flex item's display is blockified (`inline-flex` computes as `flex`), so the match is on the flex.
              expect(style.display, `${id}'s display`).to.match(/flex$/);
              expect(parseFloat(style.paddingLeft), `${id}'s padding`).to.be.greaterThan(0);
              expect(parseFloat(style.borderTopLeftRadius), `${id}'s radius`).to.be.greaterThan(0);
            });
          }
          expectMenuHitAreas(size);
        });

        it("R2122000 /decks", () => {
          cy.visitAs(DECKS(), routes.deckbuilder());
          cy.get(ts(WORKSHOP), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 /decks, a deck open", () => {
          // One full deck, whatever earlier specs saved: the open deck's pool is this menu's big list.
          cy.clearDecks(DECKS());
          cy.saveDeck(DECKS(), { name: "Taps", cards: allCardIds().slice(0, constants.DECK_SIZE) }).then((deckId) => {
            cy.visitAs(DECKS(), routes.deckbuilder());
            cy.get(ts(WORKSHOP), { timeout: timeouts.view }).should("be.visible");
            // A window narrower than the workshop's split shows the list alone until a deck is opened (a wider
            // one opens it already).
            cy.get(ts(deckRowId(deckId))).click();
            cy.get(ts(CARD_POOL), { timeout: CARD_POOL_TIMEOUT }).should("be.visible");
            expectMenuHitAreas(size);
          });
        });

        it("R2122000 /account", () => {
          cy.visitAs(COLLECTOR(), "/account");
          cy.get(ts(SCREEN.accountRank), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        // R3957000: "All replays" is a 44 px button under the last row's "Watch replay", so no band covers it. The history is
        // faked (`HISTORY_REPLAYS`), so a last row with its "Watch replay" is drawn whatever the account has played.
        it("R2122000 R3957000 /account, Match history", () => {
          cy.intercept({ method: "GET", pathname: "/api/replays" }, { statusCode: 200, body: HISTORY_REPLAYS });
          cy.visitAs(SHOPPER(), "/account?section=history");
          cy.get(ts(SCREEN.accountHistoryAll), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 /leaderboard", () => {
          cy.visitAs(SOCIAL(), "/leaderboard");
          cy.get(ts(SCREEN.leaderboardSeason), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 /replays", () => {
          cy.visitAs(COLLECTOR(), routes.replays());
          cy.get(ts(REPLAYS_ROOT), { timeout: timeouts.view }).find('[role="status"]').should("not.exist");
          expectMenuHitAreas(size);
        });

        it("R2122000 /together", () => {
          cy.visitAs(SOCIAL(), "/together");
          cy.get(ts(togetherTestid.root), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        // R3734000: each of the Collection's four tabs, the chips, the search, the sort and the tabs among the controls.
        it("R2122000 R3734000 /collection, Cards", () => {
          cy.visitAs(COLLECTOR(), routes.collection());
          cy.get(ts(COLLECTION_GRID), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 R3734000 /collection, Decks", () => {
          cy.visitAs(DECKS(), routes.collectionTab("decks"));
          cy.get(ts(COLLECTION_DECKS), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 R3734000 /collection, Cosmetics", () => {
          cy.visitAs(COLLECTOR(), routes.collectionTab("cosmetics"));
          cy.get(ts(COLLECTION_SCREEN), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 R3734000 /collection, Progress", () => {
          cy.visitAs(COLLECTOR(), routes.collectionProgress());
          cy.get(ts(COLLECTION_JLORE), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 /shop", () => {
          cy.visitAs(SHOPPER(), routes.shop());
          cy.get(ts(SHOP_STOREFRONT), { timeout: timeouts.view }).should("be.visible");
          cy.get(ts(SHOP_CATEGORY_FEATURED)).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 /shop, Card Packs", () => {
          cy.visitAs(SHOPPER(), routes.shopCategory("packs"));
          cy.get(ts(SHOP_PANEL), { timeout: timeouts.view }).should("be.visible");
          cy.get(ts(SHOP_CATEGORY_PACKS)).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 /series, choosing a deck", () => {
          cy.intercept("GET", `**/api/series/${SERIES_ID}`, { statusCode: 200, body: seriesPicking(Date.now()) });
          cy.visitAs(SOCIAL(), routes.series(SERIES_ID));
          cy.get(ts(SERIES_SCORE), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 /invite, the code screen", () => {
          asPending();
          cy.visitAs(SHOPPER(), routes.invite());
          cy.get(ts(inviteTestid.input), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });

        it("R2122000 /invite, the consent screen", () => {
          asPending({ ageCheckOwed: true, termsOwed: true });
          cy.visitAs(SOCIAL(), routes.invite());
          cy.get(ts(consentTestid.birthMonth), { timeout: timeouts.view }).should("be.visible");
          expectMenuHitAreas(size);
        });
      });
    });
  }
});
