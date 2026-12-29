// #1578, R1578000, #3729, R3729000: the Play hub is one screen, three groups of cards. jsdom cannot measure
// layout, so this mounts the route in a browser at a desktop and a phone size, with the reads it makes served
// from fixtures. The page never scrolls: the hub's own region does, and an Online card opens one panel in view.
// #9499: under All random the Format and "More cards from" pickers lie inside their dialog's padding, in that
// panel and in the dialogs that challenge a friend and start a daily game.

import { CATALOG, CATALOG_VERSION } from "@jackioh/cards";
import { DECK_SIZE } from "@jackioh/engine/config";
import { DECK_NAME_MAX_LENGTH, MAX_SAVED_DECKS, MAX_SAVED_TRIOS } from "@jackioh/server-config";

import { NewDailyDialog } from "../../../apps/web/src/daily/NewDailyDialog.tsx";
import { dailyModeTestid, dailyTestid } from "../../../apps/web/src/daily/testids.ts";
import type { DecksResponse } from "../../../apps/web/src/net/api.ts";
import { clearReadCache } from "../../../apps/web/src/net/readCache.ts";
import { E2E_SESSION_STORAGE_KEY } from "../../../apps/web/src/net/session.ts";
import PlayRoute, { playTestid } from "../../../apps/web/src/routes/play.tsx";
import { playGroupTestid } from "../../../apps/web/src/routes/playTestids.ts";
import { poolFrom } from "../../../apps/web/src/game/deckbuilder/loadout.ts";
import { ChallengeDialog } from "../../../apps/web/src/together/ChallengeDialog.tsx";
import { challengeKindTestid, challengeModeTestid, togetherTestid } from "../../../apps/web/src/together/testids.ts";
import { loadWasm } from "../../../apps/web/src/wasm/index.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { openPlayCard } from "../../support/play.ts";
import { ts as byTestid } from "../../support/testids.ts";

const VIEWPORTS = [
  { label: "desktop", width: 1280, height: 800 },
  { label: "phone", width: 390, height: 844 },
] as const;

/** The shortest desktop window the menus are held to (spec 46). */
const SHORT_DESKTOP = { width: 1280, height: 720 } as const;

type Viewport = { readonly width: number; readonly height: number };

/** Subpixel rounding between two boxes that start on the same line. */
const EDGE_SLACK_PX = 1;

/** Validator L3's deckable cards, read from the pool's own `poolFrom` (no Token, R251; no card only a rule makes,
    R5497000; none of a set not shipped yet, R1420), kept in catalog order so the `DECKABLE.slice(0, DECK_SIZE)`
    fixture deck stays the same cards. #5543: a copy of that rule here missed R5497000's Dormant Starship. */
const POOL_IDS: ReadonlySet<string> = new Set(poolFrom({ version: CATALOG_VERSION, cards: CATALOG }, null));
const DECKABLE = Object.values(CATALOG).filter((def) => POOL_IDS.has(def.id));

const DECK_ID = "00000000-0000-4000-8000-000000000001";
const SAVED_AT = 0;

const DECKS: DecksResponse = {
  catalogVersion: CATALOG_VERSION,
  decks: [
    {
      id: DECK_ID,
      name: "Deck 1",
      cards: DECKABLE.slice(0, DECK_SIZE).map((def) => def.id),
      portrait: null,
      catalogVersion: CATALOG_VERSION,
      createdAt: SAVED_AT,
      updatedAt: SAVED_AT,
    },
  ],
  trios: [],
  limits: { decks: MAX_SAVED_DECKS, trios: MAX_SAVED_TRIOS, nameLength: DECK_NAME_MAX_LENGTH },
};

/** Answers each read the lobby makes; other requests go on to the network. */
function serveFixtures(): void {
  const bodies: Record<string, unknown> = {
    "/api/decks": DECKS,
    "/api/collection": {
      catalogVersion: CATALOG_VERSION,
      entries: DECKABLE.map((def) => ({ cardId: def.id, quantity: 1 })),
    },
    "/api/auth/me": {
      profile: { id: "profile-1", status: "active" },
      needsInviteCode: false,
      emailVerified: true,
      currentMatchId: null,
      currentSeriesId: null,
      email: "player@example.test",
    },
    "/api/queue/population": { gamesLastHour: 12, expectedWaitSeconds: { bo1: 30, bo3: null, random: 90 } },
    "/api/ranked": {
      season: "v0.2",
      ladder: "constructed",
      profileId: "5d0c7a1e-0b9f-4c55-9a3e-6f2d8b1c4e70",
      username: "Max#3",
      rank: { tier: "normal", division: 3, pips: 1, pipsPerDivision: 3, floor: "rotten" },
      streak: 2,
      record: { games: 10, wins: 7, losses: 2, draws: 1 },
      badges: [],
    },
    "/api/lobbies": { lobbies: [] },
  };
  cy.window({ log: false }).then((win) => {
    const passThrough = win.fetch.bind(win);
    cy.stub(win, "fetch").callsFake((input: RequestInfo | URL, init?: RequestInit) => {
      const url = input instanceof win.Request ? input.url : String(input);
      const body = bodies[new URL(url, win.location.href).pathname];
      if (body === undefined) return passThrough(input, init);
      return Promise.resolve(
        new win.Response(JSON.stringify(body), { status: 200, headers: { "content-type": "application/json" } }),
      );
    });
  });
}

function expectNoPageScroll(viewport: Viewport): void {
  cy.window({ log: false }).should((win) => {
    const where = `${String(viewport.width)}x${String(viewport.height)}`;
    expect(win.innerWidth, "the viewport is the one asked for").to.eq(viewport.width);
    expect(win.innerHeight, "the viewport is the one asked for").to.eq(viewport.height);
    const { documentElement, body } = win.document;
    expect(documentElement.scrollHeight, `the document is no taller than ${where}`).to.be.at.most(win.innerHeight);
    expect(body.scrollHeight, `the body is no taller than ${where}`).to.be.at.most(win.innerHeight);
    expect(documentElement.scrollWidth, `the document is no wider than ${where}`).to.be.at.most(win.innerWidth);
  });
}

/** Each testid's first match lies whole in the viewport: seen, not scrolled to. */
function expectInView(viewport: Viewport, testids: readonly string[]): void {
  cy.window({ log: false }).should((win) => {
    for (const testid of testids) {
      const element = win.document.querySelector(byTestid(testid));
      expect(element, `${testid} is on the page`).not.to.eq(null);
      const box = (element as HTMLElement).getBoundingClientRect();
      expect(box.top, `${testid} starts inside ${String(viewport.height)} px`).to.be.at.least(0);
      expect(box.bottom, `${testid} ends inside ${String(viewport.height)} px`).to.be.at.most(viewport.height + EDGE_SLACK_PX);
      expect(box.right, `${testid} ends inside ${String(viewport.width)} px`).to.be.at.most(viewport.width + EDGE_SLACK_PX);
    }
  });
}

/** The hub's one scroller is its own region, never the page (R1581000). */
function expectHubRegionScrolls(): void {
  cy.get(".play-body").should(($region) => {
    expect(getComputedStyle($region[0] as HTMLElement).overflowY, "the hub's region is the one scroller").to.eq("auto");
  });
}

const ONLINE = [playTestid.modeBo1, playTestid.modeBo3, playTestid.modeRandom] as const;

/** Every other card, reached by scrolling the hub's region. */
const OTHER_CARDS = [
  playTestid.daily,
  playTestid.lobby,
  playTestid.challenge,
  playTestid.practice,
  playTestid.dungeon,
  playTestid.tutorial,
  playTestid.replays,
  playTestid.together,
] as const;

describe("#1578 #3729 the Play hub is one screen", () => {
  // The validator and the catalog are Rust WebAssembly (docs/v0.3.0/SURFACE.md §10.3); load them first.
  before(() => {
    cy.wrap(loadWasm(), { timeout: 30_000 });
  });

  for (const viewport of VIEWPORTS) {
    const size = `${viewport.label} ${String(viewport.width)}x${String(viewport.height)}`;

    it(`R3729000 signed in at ${size}: no page scroll, three groups, the Online cards in view, and one panel from a card to Find a match`, () => {
      cy.viewport(viewport.width, viewport.height);
      serveFixtures();
      cy.mount(<PlayRoute token="token-1" />);

      cy.get(byTestid(playTestid.hub)).should("exist");
      for (const group of ["online", "friends", "solo"] as const) cy.get(byTestid(playGroupTestid(group))).should("exist");
      expectNoPageScroll(viewport);
      expectHubRegionScrolls();
      expectInView(viewport, ONLINE);
      for (const testid of OTHER_CARDS) cy.get(byTestid(testid)).scrollIntoView().should("be.visible");
      expectNoPageScroll(viewport);

      // R3729000: a card opens its panel, with the picker, the rank and Find a match in view.
      openPlayCard(playTestid.modeBo1);
      cy.get(byTestid(playTestid.queuePanel)).should("be.visible");
      cy.get(byTestid(playTestid.deckSelect)).should("exist");
      cy.get(byTestid(playTestid.rank)).should("exist");
      expectInView(viewport, [playTestid.queue, playTestid.deckSelect, playTestid.rank]);
      expectNoPageScroll(viewport);
    });

    it(`R3729000 signed out at ${size}: no page scroll, sign-in above the solo cards, and no Online card`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.mount(<PlayRoute token={null} />);

      cy.get(byTestid(playTestid.signIn)).should("be.visible");
      expectNoPageScroll(viewport);
      expectHubRegionScrolls();
      expectInView(viewport, [playTestid.signIn]);
      for (const testid of [playTestid.practice, playTestid.dungeon, playTestid.tutorial, playTestid.replays, playTestid.together]) {
        cy.get(byTestid(testid)).scrollIntoView().should("be.visible");
      }
      for (const group of ["online", "friends"] as const) cy.get(byTestid(playGroupTestid(group))).should("not.exist");
    });
  }

  // R10049000: a mode's picture gives a visitor's hub the height the sign-in box takes, so the panel's button needs no scroll.
  it("R10049000 signed out at 1280x720: the picked card's picture and its button are both in the window", () => {
    cy.viewport(SHORT_DESKTOP.width, SHORT_DESKTOP.height);
    cy.mount(<PlayRoute token={null} />);

    cy.get(byTestid(playTestid.dungeon)).click();
    cy.get(byTestid(playTestid.detail)).find(".mode-art__image").should("be.visible");
    expectInView(SHORT_DESKTOP, [playTestid.signIn, playTestid.detailGo]);
    cy.get(".play-body").should(($region) => {
      const region = $region[0] as HTMLElement;
      expect(region.scrollHeight, "the hub's region has nothing to scroll").to.be.at.most(region.clientHeight + EDGE_SLACK_PX);
    });
  });
});

/** #9499: the narrowest phone and the one the issue measured; both are under the 600 px of the touch sizes. */
const PHONES = [
  { width: 320, height: 740 },
  { width: 390, height: 844 },
] as const;

/** A picker's height and text on a phone (--hit-min, --type-lg: R2122000, #5759) and on a desktop. */
const TOUCH_SIZE = { height: 44, fontSize: "16px" } as const;
const DESKTOP_SIZE = { height: 32, fontSize: "14px" } as const;

/** The longest format, and a set it holds: a set outside it reads as none (R6371000) and shows no note. */
const LONGEST_FORMAT = "stinkyscape";
const LEAN_IN_FORMAT = "Stinkyscape++";

/**
 * #9499: both pickers, each label, select and note, lie inside the open dialog's padding (its content box, not
 * the screen: a picker may overrun the padding and still be on screen), at `size`. `notes` is how many are shown.
 */
function expectPickersInPadding(where: string, size: { height: number; fontSize: string }, notes: number): void {
  cy.get(".dialog").should(($dialog) => {
    const dialog = $dialog[0] as HTMLElement;
    const view = dialog.ownerDocument.defaultView as Window;
    const style = view.getComputedStyle(dialog);
    const inner = dialog.getBoundingClientRect().left + dialog.clientLeft;
    const left = inner + parseFloat(style.paddingLeft);
    const right = inner + dialog.clientWidth - parseFloat(style.paddingRight);

    const pickers = Array.from(dialog.querySelectorAll<HTMLElement>(".lean-newest"));
    expect(pickers.length, `${where}: Format and "More cards from"`).to.eq(2);
    expect(dialog.querySelectorAll(".lean-newest__note").length, `${where}: notes shown`).to.eq(notes);
    for (const picker of pickers) {
      const parts = [picker, ...picker.querySelectorAll<HTMLElement>(".lean-newest__label, .lean-newest__input, .lean-newest__note")];
      for (const part of parts) {
        const box = part.getBoundingClientRect();
        const name = `${where}: ${part.className}`;
        expect(box.left, `${name} starts inside the padding`).to.be.at.least(left - EDGE_SLACK_PX);
        expect(box.right, `${name} ends inside the padding`).to.be.at.most(right + EDGE_SLACK_PX);
      }
      const select = picker.querySelector("select") as HTMLSelectElement;
      expect(select.getBoundingClientRect().height, `${where}: select height`).to.be.closeTo(size.height, EDGE_SLACK_PX);
      expect(view.getComputedStyle(select).fontSize, `${where}: select text`).to.eq(size.fontSize);
    }
  });
}

/** #9499: the pickers as they open (All sets, no lean), then with the longest format and a set it holds. */
function expectPickersFit(where: string, formatTestid: string, leanTestid: string): void {
  // "More cards from" is lazy outside the Play screen: wait for its select, not its placeholder.
  cy.get(byTestid(leanTestid)).should("be.visible");
  expectPickersInPadding(`${where}, All sets`, TOUCH_SIZE, 0);
  cy.get(byTestid(formatTestid)).select(LONGEST_FORMAT);
  cy.get(byTestid(leanTestid)).select(LEAN_IN_FORMAT);
  expectPickersInPadding(`${where}, Stinkyscape`, TOUCH_SIZE, 1);
}

/** The Play screen with its All random sheet open. */
function openAllRandomSheet(): void {
  serveFixtures();
  cy.mount(<PlayRoute token="token-1" />);
  openPlayCard(playTestid.modeRandom);
  cy.get(byTestid(playTestid.queuePanel)).should("be.visible");
}

describe("#9499 the All random pickers fit their dialog on a phone", () => {
  before(() => {
    cy.wrap(loadWasm(), { timeout: 30_000 });
  });

  beforeEach(() => {
    clearReadCache();
  });

  /** The two dialogs read the decks and the friends under the signed-in session. */
  function serveDialogReads(): void {
    cy.window({ log: false }).then((win) => {
      win.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify({ accessToken: "token-1" }));
    });
    cy.intercept({ method: "GET", pathname: "/api/decks" }, { body: DECKS });
    cy.intercept({ method: "GET", pathname: "/api/friends" }, { body: { friends: [], incoming: [], outgoing: [], blocked: [] } });
  }

  const FRIEND = { profileId: "p-ana", username: "Ana#1234" } as const;

  for (const { width, height } of PHONES) {
    const where = `${String(width)}x${String(height)}`;

    it(`#9499 the All random sheet keeps both pickers inside its padding at ${where}`, () => {
      cy.viewport(width, height);
      openAllRandomSheet();
      cy.get(byTestid(playTestid.leanNewest)).should("be.visible");
      evidenceShot(`9499-all-random-sheet-${where}`, { capture: "viewport" });
      expectPickersFit(where, playTestid.format, playTestid.leanNewest);
    });

    it(`#9499 the new daily game dialog keeps both pickers inside its padding at ${where}`, () => {
      serveDialogReads();
      cy.viewport(width, height);
      cy.mount(<NewDailyDialog onClose={() => undefined} onDone={() => undefined} />);
      cy.get(byTestid(dailyModeTestid("random"))).click();
      expectPickersFit(where, dailyTestid.format, dailyTestid.lean);
    });

    it(`#9499 the challenge dialog keeps both pickers inside its padding at ${where}`, () => {
      serveDialogReads();
      cy.viewport(width, height);
      cy.mount(<ChallengeDialog friend={FRIEND} onClose={() => undefined} onSent={() => undefined} />);
      cy.get(byTestid(challengeModeTestid("random"))).check({ force: true });
      expectPickersFit(`Live ${where}`, togetherTestid.challengeFormat, togetherTestid.challengeLean);

      cy.get(byTestid(challengeKindTestid("daily"))).click();
      cy.get(byTestid(dailyModeTestid("random"))).click();
      expectPickersFit(`Daily ${where}`, dailyTestid.format, dailyTestid.lean);
    });
  }

  it("#9499 on a desktop the sheet's pickers keep their size", () => {
    cy.viewport(1280, 800);
    openAllRandomSheet();
    cy.get(byTestid(playTestid.leanNewest)).should("be.visible");
    expectPickersInPadding("1280x800", DESKTOP_SIZE, 0);
  });
});
