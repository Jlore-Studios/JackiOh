// #8997: the rows of `/leaderboard` and `/arena` (rank/LadderRow.tsx) in a browser, where jsdom measures
// nothing. Both pages are mounted with their reads served from fixtures, at the narrowest phone, at a phone
// and at a desktop: one right-hand edge per list, the longest automated name cut rather than overflowing, no
// list markers, the viewer's row drawn apart, and the leaderboard still on one screen (R1581000).
//
// #9174: the two other lists a long name stands in, at both phones: the puzzle leaderboards, drawn with the
// same row, and the daily games list, whose time left the name must not push off the screen.

import ArenaPage from "../../../apps/web/src/bots/ArenaPage.tsx";
import { arenaTestid, automatedTestid } from "../../../apps/web/src/bots/testids.ts";
import DailyRoute from "../../../apps/web/src/daily/DailyRoute.tsx";
import { dailyTestid } from "../../../apps/web/src/daily/testids.ts";
import type { DailyGameSummary, DailyList } from "../../../apps/web/src/net/daily.ts";
import type { PuzzleBoard } from "../../../apps/web/src/net/puzzles.ts";
import { clearReadCache } from "../../../apps/web/src/net/readCache.ts";
import { E2E_SESSION_STORAGE_KEY } from "../../../apps/web/src/net/session.ts";
import { LeaderboardsScreen } from "../../../apps/web/src/puzzles/LeaderboardsScreen.tsx";
import { puzzlesTestid } from "../../../apps/web/src/puzzles/testids.ts";
import LeaderboardRoute, { leaderboardTestid } from "../../../apps/web/src/routes/leaderboard.tsx";
import { BOT_TOKEN_NAME_MAX_CHARS, USERNAME_MAX_LENGTH } from "../../../apps/web/src/wire/serverConfig.ts";
import { ts as byTestid } from "../../support/testids.ts";

// The app's own sheets the two screens draw under, which their routes import: the shell's clip among them.
import "../../../apps/web/src/auth/tavern.css";
import "../../../apps/web/src/puzzles/puzzles.css";

const NARROW = { label: "narrow-phone-320x640", width: 320, height: 640 };
const PHONE = { label: "phone-390x844", width: 390, height: 844 };
const DESKTOP = { label: "desktop-1280x720", width: 1280, height: 720 };
const SIZES = [NARROW, PHONE, DESKTOP];

/** The widest letters a username can hold, at its longest, with a tag. */
const LONG_NAME = `${"W".repeat(USERNAME_MAX_LENGTH)}#12`;
const LONG_BOT = "W".repeat(BOT_TOKEN_NAME_MAX_CHARS);
/** Enough tier rows that the list scrolls on every phone. */
const FILLER = 30;
/** What is left of a cut name is still read: about three of its letters. */
const NAME_MIN_PX = 40;

const BOARD = {
  season: "v0.9",
  ladder: "constructed",
  jlorious: [
    { position: 1, profileId: "j1", username: "Max", you: false },
    { position: 2, profileId: "j2", username: LONG_NAME, you: false, automated: true, ownerUsername: "Lena#7" },
    { position: 100, profileId: "j100", username: LONG_NAME, you: false, automated: true, ownerUsername: "Lena#7" },
  ],
  tiers: [
    {
      tier: "golden",
      count: FILLER + 3,
      players: [
        { profileId: "long", username: LONG_NAME, division: 3, pips: 2, you: false, automated: true, ownerUsername: "Lena#7" },
        { profileId: "me", username: "Grape#3", division: 3, pips: 1, you: true },
        { profileId: "other", username: "Ada", division: 1, pips: 3, you: false },
        ...Array.from({ length: FILLER }, (_, i) => ({ profileId: `f${String(i)}`, username: `Player#${String(i)}`, division: 2, pips: 0, you: false })),
      ],
    },
  ],
  raisins: 3,
  you: { tier: "golden", division: 3, pips: 1, pipsPerDivision: 3, floor: "rotten" },
};

const ARENA = {
  entries: Array.from({ length: 100 }, (_, i) => ({
    botName: i === 0 || i === 99 ? LONG_BOT : `Bot ${String(i + 1)}`,
    ownerUsername: i === 0 ? LONG_NAME : "Ada",
    rating: 2000 - i,
  })),
};

/** The same at a tag of four digits, on the puzzle leaderboards and the daily games list. */
const WIDE_NAME = `${"W".repeat(USERNAME_MAX_LENGTH)}#1234`;

/** Ranks of four digits, one of them yours, and a short name to line the long ones up against. */
const PUZZLES: PuzzleBoard = {
  board: "rating",
  tab: "all",
  rows: [
    { profileId: "p1", username: WIDE_NAME, rank: 1, value: 9_999, you: false },
    { profileId: "p2", username: "Ann#1", rank: 9_998, value: 1_220, you: false },
    { profileId: "p3", username: WIDE_NAME, rank: 9_999, value: 1_220, you: true },
  ],
  nextAfter: null,
  you: { username: WIDE_NAME, rank: 9_999, value: 1_220, needed: 0 },
};

const DAY_MS = 86_400_000;

function dailyGame(matchId: string, hasMove: boolean): DailyGameSummary {
  return {
    matchId,
    mode: "random",
    perMoveDays: 3,
    seat: "p1",
    opponent: { profileId: `${matchId}-them`, username: WIDE_NAME },
    portraits: { me: "vanilla", them: "gary" },
    turn: 4,
    life: { me: 30, them: 22 },
    hasMove,
    theirMove: !hasMove,
    deadline: Date.now() + 2 * DAY_MS,
    over: false,
    result: null,
    endedAt: null,
    createdAt: Date.now() - DAY_MS,
  };
}

const DAILY: DailyList = {
  games: [dailyGame("mine", true), dailyGame("theirs", false)],
  challenges: { incoming: [], outgoing: [] },
  seeks: [],
  waiting: 1,
};

const BODIES: Record<string, unknown> = {
  "/api/leaderboard": BOARD,
  "/api/arena/leaderboard": ARENA,
  "/api/puzzles/leaderboards": PUZZLES,
  "/api/daily": DAILY,
  "/api/daily/settings": { emailOn: true, hasEmail: true, vapidPublicKey: null, pushDevices: 0 },
  "/api/auth/me": {
    profile: { id: "p-me", status: "active" },
    needsInviteCode: false,
    emailVerified: true,
    currentMatchId: null,
    email: "me@example.test",
    username: { name: "Max#3", nextChangeAt: null, promptOwed: false },
  },
  "/api/social": { incoming: [], outgoing: [], unread: {} },
};

/** Answers each read a page makes; other requests go on to the network. */
function serveFixtures(): void {
  cy.window({ log: false }).then((win) => {
    const passThrough = win.fetch.bind(win);
    cy.stub(win, "fetch").callsFake((input: RequestInfo | URL, init?: RequestInit) => {
      const url = input instanceof win.Request ? input.url : String(input);
      const body = BODIES[new URL(url, win.location.href).pathname];
      if (body === undefined) return passThrough(input, init);
      return Promise.resolve(new win.Response(JSON.stringify(body), { status: 200, headers: { "content-type": "application/json" } }));
    });
  });
}

type Size = (typeof SIZES)[number];

function mountLeaderboard(size: Size): void {
  cy.viewport(size.width, size.height);
  cy.mount(<LeaderboardRoute token="token-1" />);
  cy.get(byTestid(leaderboardTestid.jlorious)).should("be.visible");
}

function mountArena(size: Size): void {
  cy.viewport(size.width, size.height);
  cy.mount(<ArenaPage live />);
  cy.get(byTestid(arenaTestid.row)).should("have.length", ARENA.entries.length);
}

function mountPuzzles(size: Size): void {
  cy.viewport(size.width, size.height);
  cy.mount(<LeaderboardsScreen who="guest" search="" />);
  cy.get(byTestid(puzzlesTestid.boardRow)).should("have.length", PUZZLES.rows.length);
}

function mountDaily(size: Size): void {
  cy.viewport(size.width, size.height);
  cy.window({ log: false }).then((win) => {
    win.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify({ accessToken: "token-1" }));
  });
  cy.mount(<DailyRoute />);
  cy.get(byTestid(dailyTestid.gameRow)).should("have.length", DAILY.games.length);
}

const rect = (el: Element): DOMRect => el.getBoundingClientRect();

/** A wide name's base is cut with its dots, and its `#n` is drawn whole inside `within`. */
function expectCutWithTag(name: Element, within: Element): void {
  const base = name.querySelector(".username__base") as HTMLElement;
  const tag = name.querySelector(".username__tag") as HTMLElement;
  expect(rect(base).width, "the name keeps a visible width").to.be.at.least(NAME_MIN_PX);
  expect(base.scrollWidth, "the name is cut, not spilled").to.be.greaterThan(base.clientWidth);
  expect(tag.textContent, "its tag").to.eq("#1234");
  expect(rect(tag).width, "the tag is drawn").to.be.greaterThan(0);
  expect(rect(tag).right, "the tag ends inside").to.be.at.most(rect(within).right + 0.5);
}

/** Every row of every list on the page that has a figure ends it at the same edge. */
function expectOneRightEdge(list: string): void {
  cy.get(`${list} .ladder-row__figure`).should(($figures) => {
    const edges = [...$figures].map((figure) => rect(figure).right);
    expect(Math.max(...edges) - Math.min(...edges), `${list}'s figures end at one edge`).to.be.at.most(0.5);
  });
}

/** Every name a row draws, the player's and the owner's on the quiet line, is still there to read. */
function expectNamesRead(): void {
  cy.get(".ladder-row .username__base, .ladder-row__label").should(($names) => {
    for (const name of $names) {
      expect(name.clientWidth, `${name.textContent} is not squeezed away`).to.be.at.least(Math.min(name.scrollWidth, NAME_MIN_PX));
    }
  });
}

/** Nothing a row draws reaches past it. */
function expectInsideRows(): void {
  cy.get(".ladder-row").should(($rows) => {
    for (const row of $rows) {
      const bounds = rect(row);
      for (const part of row.querySelectorAll(".ladder-row__place, .ladder-row__name, .ladder-row__badge, .ladder-row__note, .ladder-row__figure")) {
        const box = rect(part);
        // A badge's cell with no badge in it is not drawn at all.
        if (box.width === 0 && box.height === 0) continue;
        expect(box.right, `${part.className} stays inside its row: ${row.textContent}`).to.be.at.most(bounds.right + 0.5);
        expect(box.left, `${part.className} starts inside its row`).to.be.at.least(bounds.left - 0.5);
      }
      expect(row.scrollWidth, `the row does not scroll sideways: ${row.textContent}`).to.be.at.most(row.clientWidth + 1);
    }
  });
}

function expectOneLine(el: Element, what: string): void {
  const lineHeight = parseFloat(getComputedStyle(el).lineHeight) || parseFloat(getComputedStyle(el).fontSize) * 1.5;
  expect(rect(el).height, `${what} is one line tall`).to.be.lessThan(lineHeight * 1.5);
}

describe("#8997 the rows of the leaderboard and the Bot Arena", () => {
  // Once a test: a test mounts both pages, and a second stub cannot wrap the first.
  beforeEach(() => {
    serveFixtures();
  });

  for (const size of SIZES) {
    it(`#8997 every row of a list ends its right-hand column at the same edge (${size.label})`, () => {
      mountLeaderboard(size);
      expectOneRightEdge(".ladder--tier");
      expectInsideRows();
      expectNamesRead();
      mountArena(size);
      expectOneRightEdge(".ladder--arena");
      expectInsideRows();
      expectNamesRead();
    });
  }

  it("#8997 at 320 px the longest automated name neither overflows nor splits Division III", () => {
    mountLeaderboard(NARROW);
    cy.get(".ladder--tier .ladder-row")
      .first()
      .should(($row) => {
        const row = $row[0] as HTMLElement;
        const name = row.querySelector(".ladder-row__name .username") as HTMLElement;
        const base = name.querySelector(".username__base") as HTMLElement;
        expect(rect(base).width, "the name keeps a visible width").to.be.at.least(NAME_MIN_PX);
        expect(base.scrollWidth, "the name is cut, not spilled").to.be.greaterThan(base.clientWidth);
        expect(rect(name.querySelector(".username__tag") as Element).width, "its tag stays").to.be.greaterThan(0);
        const division = row.querySelector(".ladder-row__part") as HTMLElement;
        expect(division.textContent).to.eq("Division III");
        expectOneLine(division, "Division III");
        expect(rect(row.querySelector(byTestid(automatedTestid.badge)) as Element).width, "the badge is drawn").to.be.greaterThan(0);
      });
    expectInsideRows();
    cy.window().should((win) => {
      expect(win.document.documentElement.scrollWidth).to.be.at.most(win.innerWidth);
    });

    mountArena(NARROW);
    cy.get(byTestid(arenaTestid.row))
      .first()
      .should(($row) => {
        const label = ($row[0] as HTMLElement).querySelector(".ladder-row__label") as HTMLElement;
        expect(rect(label).width, "the bot's name keeps a visible width").to.be.at.least(NAME_MIN_PX);
        expect(label.scrollWidth, "it is cut, not spilled").to.be.greaterThan(label.clientWidth);
      });
    cy.window().should((win) => {
      expect(win.document.documentElement.scrollWidth).to.be.at.most(win.innerWidth);
    });
  });

  it("#8997 no list shows a marker", () => {
    const expectNoMarkers = ($rows: JQuery<HTMLElement>): void => {
      for (const row of $rows) expect(getComputedStyle(row).listStyleType).to.eq("none");
    };
    mountLeaderboard(DESKTOP);
    cy.get(".ladder-row").should(expectNoMarkers);
    mountArena(DESKTOP);
    cy.get(".ladder-row").should(expectNoMarkers);
  });

  it("#8997 your row differs by ground and edge", () => {
    for (const size of [NARROW, DESKTOP]) {
      mountLeaderboard(size);
      cy.get('.ladder-row[data-you="you"]').should(($mine) => {
        const mine = getComputedStyle($mine[0] as HTMLElement);
        const theirs = getComputedStyle($mine[0]?.nextElementSibling as HTMLElement);
        expect(mine.backgroundColor, "its ground").to.not.eq(theirs.backgroundColor);
        expect(mine.borderInlineStartColor, "its edge").to.not.eq(theirs.borderInlineStartColor);
        expect(mine.borderInlineStartWidth, "every row keeps the edge's width").to.eq(theirs.borderInlineStartWidth);
      });
      // "(you)" makes way for a short name rather than cutting it.
      cy.get('.ladder-row[data-you="you"] .username__base').should(($name) => {
        const name = $name[0] as HTMLElement;
        expect(name.scrollWidth, "the viewer's name is whole").to.be.at.most(name.clientWidth);
      });
    }
  });

  it("#8997 a tap on a shortened row's badge opens its bubble whole", () => {
    mountLeaderboard(NARROW);
    cy.get(".ladder--tier .ladder-row").first().find(byTestid(automatedTestid.badge)).click();
    cy.get(byTestid("badge-bubble"))
      .should("be.visible")
      .and("have.text", "This player is a bot run by Lena#7 through the Bot API")
      .should(($bubble) => {
        const box = rect($bubble[0] as HTMLElement);
        expect(box.left, "the bubble starts on screen").to.be.at.least(0);
        expect(box.right, "the bubble ends on screen").to.be.at.most(NARROW.width);
      });
  });

  it("R1581000 the page does not scroll, the list does", () => {
    mountLeaderboard(PHONE);
    cy.get(".one-screen__body").should(($body) => {
      const body = $body[0] as HTMLElement;
      expect(body.scrollHeight, "the ladder scrolls inside").to.be.greaterThan(body.clientHeight);
    });
    cy.window().should((win) => {
      expect(win.document.documentElement.scrollHeight, "the page does not scroll").to.be.at.most(win.innerHeight);
    });
  });
});

describe("#9174 a long name on the puzzle leaderboards and the daily games list", () => {
  beforeEach(() => {
    clearReadCache();
    serveFixtures();
  });

  for (const size of [NARROW, PHONE]) {
    it(`#9174 a long name keeps every puzzle score inside the panel (${size.label})`, () => {
      mountPuzzles(size);
      cy.get(".ladder--puzzles .ladder-row").should(($rows) => {
        const rows = [...$rows];
        const panel = rows[0]?.closest(".puzzles-panel") as HTMLElement;
        for (const row of rows) {
          const figure = row.querySelector(".ladder-row__figure") as HTMLElement;
          expect(rect(figure).width, "the score is drawn").to.be.greaterThan(0);
          expect(rect(figure).right, "the score ends inside the panel").to.be.at.most(rect(panel).right);
          expect(rect(figure).right, "the score ends on the screen").to.be.at.most(size.width);
          const place = row.querySelector(".ladder-row__place") as HTMLElement;
          expect(place.scrollWidth, `the place ${String(place.textContent)} fits its column`).to.be.at.most(place.clientWidth);
          const name = row.querySelector(".ladder-row__name") as HTMLElement;
          if (name.textContent === WIDE_NAME) expectCutWithTag(name, row);
        }
        const starts = rows.map((row) => rect(row.querySelector(".ladder-row__name") as Element).left);
        expect(Math.max(...starts) - Math.min(...starts), "every name starts at the same edge, yours too").to.be.at.most(0.5);
      });
      expectOneRightEdge(".ladder--puzzles");
      expectInsideRows();
    });

    it(`#9174 a long name keeps a daily game's time left on the screen (${size.label})`, () => {
      mountDaily(size);
      cy.get(byTestid(dailyTestid.gameRow)).should(($rows) => {
        for (const row of $rows) {
          const card = row.closest(".lobby-card") as HTMLElement;
          // The row too: one that grows with the name holds the time while both are off the screen, where the
          // shell clips them.
          expect(rect(row).right, "the row ends inside its card").to.be.at.most(rect(card).right + 0.5);
          expect(rect(row).right, "the row ends on the screen").to.be.at.most(size.width);
          const time = row.querySelector(byTestid(dailyTestid.timeLeft)) as HTMLElement;
          expect(time.textContent, "the time left").to.contain("left");
          expect(rect(time).width, "the time left is drawn").to.be.greaterThan(0);
          expect(rect(time).right, "the time left ends inside its row").to.be.at.most(rect(row).right + 0.5);
          expectCutWithTag(row.querySelector(".daily-row__name") as Element, row);
        }
      });
    });
  }

  it("#9174 a tap on a shortened puzzle name shows it in full", () => {
    mountPuzzles(NARROW);
    cy.get(".ladder--puzzles .username").first().click();
    cy.get(byTestid("badge-bubble")).should("be.visible").and("have.text", WIDE_NAME);
  });

  it("#9174 your puzzle row is marked as on /leaderboard", () => {
    const markOf = (row: HTMLElement): string[] => {
      const style = getComputedStyle(row);
      return [style.backgroundColor, style.borderInlineStartColor, style.borderInlineStartWidth, style.fontWeight];
    };
    let ladder: string[] = [];
    mountLeaderboard(NARROW);
    cy.get('.ladder-row[data-you="you"]').then(($mine) => {
      ladder = markOf($mine[0] as HTMLElement);
    });
    mountPuzzles(NARROW);
    cy.get('.ladder--puzzles .ladder-row[data-you="you"]').should(($mine) => {
      expect(markOf($mine[0] as HTMLElement)).to.deep.eq(ladder);
    });
  });
});
