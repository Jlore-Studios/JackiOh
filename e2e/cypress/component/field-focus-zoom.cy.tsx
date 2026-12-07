// #5759: iOS Safari zooms the page into a focused input or select whose text is under 16 px, and it stays zoomed after
// the keyboard closes. #5748 held the card, player and patch searches (search-focus-zoom.cy.tsx); this holds the other
// fields a phone player meets: the chat's compose box and report menu (inline and in the friends drawer), the friends
// panel's add box, the challenge dialog's deck and trio menus, the new daily dialog's menus (also opened from a daily
// board's Rematch), Join by code, a room link's join card, the practice sandbox's search, menus and number boxes, and
// the dungeon's seed box. Measured in a real browser, at a phone's 390x844 (16 px or more) and at a desktop's 1280x720
// with a fine pointer (the size each has on `main`, so no desktop layout moves). The Join by code row and the sandbox's
// rows are also held inside a 360 px screen, where 16 px text is wider than the 13 to 14 px it replaces.

import { CATALOG } from "@jackioh/cards";

import { ChallengeDialog } from "../../../apps/web/src/together/ChallengeDialog.tsx";
import { ChatPanel } from "../../../apps/web/src/together/ChatPanel.tsx";
import { AddFriend } from "../../../apps/web/src/together/FriendRows.tsx";
import { NewDailyDialog } from "../../../apps/web/src/daily/NewDailyDialog.tsx";
import { dailyTestid } from "../../../apps/web/src/daily/testids.ts";
import DungeonPage from "../../../apps/web/src/dungeon/DungeonPage.tsx";
import { dungeonTestid } from "../../../apps/web/src/dungeon/testids.ts";
import { decksResponse, savedDeck, savedTrio } from "../../../apps/web/src/game/deckbuilder/testkit.ts";
import { LobbyPanel } from "../../../apps/web/src/lobby/LobbyPanel.tsx";
import { LobbyScreen } from "../../../apps/web/src/lobby/LobbyScreen.tsx";
import { lobbyTestid } from "../../../apps/web/src/lobby/testids.ts";
import { E2E_SESSION_STORAGE_KEY } from "../../../apps/web/src/net/session.ts";
import { clearReadCache } from "../../../apps/web/src/net/readCache.ts";
import { SandboxPanel } from "../../../apps/web/src/practice/SandboxPanel.tsx";
import { practiceTestid } from "../../../apps/web/src/practice/testids.ts";
import { baseView } from "../../../apps/web/src/test/fixtures.ts";
import { challengeKindTestid, challengeModeTestid, chatTestid, togetherTestid } from "../../../apps/web/src/together/testids.ts";
import { DESKTOP_FIELD_FONT_PX, UA_FIELD_FONT_PX, expectFontPx, expectNoFocusZoom } from "../../support/focusZoom.ts";
import { ts } from "../../support/testids.ts";

/** What a phone and a desktop with a fine pointer each hold a field to; `desktopPx` is the size the field has on `main`. */
function sizes(desktopPx: number) {
  return [
    { width: 390, height: 844, says: "are 16 px or larger", expectFont: expectNoFocusZoom },
    {
      width: 1280,
      height: 720,
      says: `keep their ${desktopPx.toFixed(2)} px`,
      expectFont: (selector: string): void => {
        expectFontPx(selector, desktopPx);
      },
    },
  ] as const;
}

/** The narrowest phone a row must fit in. */
const NARROW = { width: 360, height: 740 } as const;

/** Subpixel rounding. */
const EDGE_SLACK_PX = 1;

const FRIEND = { profileId: "p-ana", username: "Ana#1234" } as const;

/** Signed in as the e2e session, so a read that wants a token has one. */
function signIn(): void {
  cy.window({ log: false }).then((win) => {
    win.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify({ accessToken: "token-1" }));
  });
}

/** Every read the screens make answers "not found" unless a test serves it, so none reaches a server that is not there. */
beforeEach(() => {
  clearReadCache();
  signIn();
  cy.intercept({ pathname: /^\/api\// }, { statusCode: 404, body: { error: "not found" } });
});

/** A friend's message, to report: it holds the chat's report menu. */
const FRIEND_MESSAGE = {
  id: "m-1",
  from: FRIEND.profileId,
  to: "p-me",
  body: "hello",
  createdAt: "2026-11-01T00:00:00.000Z",
  read: true,
};

function serveChat(): void {
  cy.intercept({ method: "GET", pathname: "/api/chat/p-ana" }, { body: { messages: [FRIEND_MESSAGE], nextCursor: null } });
}

function serveDecks(): void {
  cy.intercept(
    { method: "GET", pathname: "/api/decks" },
    { body: decksResponse([savedDeck("d-1", "Deck One", [], 1)], [savedTrio("t-1", "Trio One", ["d-1", "d-1", "d-1"], 1)]) },
  );
}

/** Nothing sticks out of the right edge of `container`, and the container itself fits its screen. */
function expectRowFits(container: string): void {
  cy.get(container).should(($rows) => {
    for (const row of Array.from($rows)) {
      const box = row.getBoundingClientRect();
      expect(row.scrollWidth, `${container} scroll width`).to.be.at.most(row.clientWidth + EDGE_SLACK_PX);
      expect(box.right, `${container} right edge`).to.be.at.most(window.innerWidth + EDGE_SLACK_PX);
      for (const child of Array.from(row.children)) {
        expect(child.getBoundingClientRect().right, `${container} child right edge`).to.be.at.most(box.right + EDGE_SLACK_PX);
      }
    }
  });
}

describe("#5759 the chat's compose box and report menu do not make iOS zoom the page", () => {
  for (const drawer of [false, true]) {
    for (const { width, height, says, expectFont } of sizes(UA_FIELD_FONT_PX)) {
      it(`#5759 at ${String(width)}x${String(height)} the compose box and the report menu ${says}${drawer ? ", in the drawer" : ""}`, () => {
        serveChat();
        cy.viewport(width, height);
        cy.mount(<ChatPanel friend={FRIEND} onClose={() => undefined} drawer={drawer} />);
        cy.get(ts(chatTestid.input)).should("be.visible");
        expectFont(ts(chatTestid.input));
        // The report menu opens from a friend's message.
        cy.get(ts(chatTestid.report)).click();
        cy.get(ts(chatTestid.reportReason)).should("be.visible");
        expectFont(ts(chatTestid.reportReason));
      });
    }
  }
});

describe("#5759 the friends panel's add-a-friend box does not make iOS zoom the page", () => {
  for (const { width, height, says, expectFont } of sizes(DESKTOP_FIELD_FONT_PX)) {
    it(`#5759 at ${String(width)}x${String(height)} the add box ${says}`, () => {
      cy.viewport(width, height);
      // The box is `font: inherit` of the friends panel's own size.
      cy.mount(
        <div className="dialog friends-panel">
          <AddFriend onAdded={() => undefined} />
        </div>,
      );
      cy.get(ts(togetherTestid.addInput)).should("be.visible");
      expectFont(ts(togetherTestid.addInput));
    });
  }
});

describe("#5759 the challenge dialog's menus do not make iOS zoom the page", () => {
  for (const { width, height, says, expectFont } of sizes(UA_FIELD_FONT_PX)) {
    const where = `${String(width)}x${String(height)}`;

    it(`#5759 at ${where} the deck menu ${says}`, () => {
      serveDecks();
      cy.viewport(width, height);
      cy.mount(<ChallengeDialog friend={FRIEND} onClose={() => undefined} onSent={() => undefined} />);
      cy.get(ts(togetherTestid.challengeDeck)).should("be.visible");
      expectFont(ts(togetherTestid.challengeDeck));
    });

    it(`#5759 at ${where} the trio menu ${says}`, () => {
      serveDecks();
      cy.viewport(width, height);
      cy.mount(<ChallengeDialog friend={FRIEND} onClose={() => undefined} onSent={() => undefined} />);
      cy.get(ts(challengeModeTestid("bo3"))).check({ force: true });
      cy.get(ts(togetherTestid.challengeTrio)).should("be.visible");
      expectFont(ts(togetherTestid.challengeTrio));
    });

    it(`#5759 at ${where} the Daily kind's deck menu ${says}`, () => {
      serveDecks();
      cy.viewport(width, height);
      cy.mount(<ChallengeDialog friend={FRIEND} onClose={() => undefined} onSent={() => undefined} />);
      cy.get(ts(challengeKindTestid("daily"))).click();
      cy.get(ts(dailyTestid.deck)).should("be.visible");
      expectFont(ts(dailyTestid.deck));
    });
  }
});

describe("#5759 the new daily dialog's menus do not make iOS zoom the page", () => {
  for (const { width, height, says, expectFont } of sizes(UA_FIELD_FONT_PX)) {
    const where = `${String(width)}x${String(height)}`;

    it(`#5759 at ${where} a Rematch's deck menu ${says}`, () => {
      serveDecks();
      cy.viewport(width, height);
      // A daily board's Rematch opens the dialog inside the board's wide shell.
      cy.mount(
        <div className="app-shell app-shell--wide daily-board">
          <NewDailyDialog rematch={{ opponent: FRIEND, mode: "bo1", perMoveDays: 3 }} onClose={() => undefined} onDone={() => undefined} />
        </div>,
      );
      cy.get(ts(dailyTestid.deck)).should("be.visible");
      expectFont(ts(dailyTestid.deck));
    });

    it(`#5759 at ${where} the friend menu and the deck menu ${says}`, () => {
      serveDecks();
      cy.intercept(
        { method: "GET", pathname: "/api/friends" },
        {
          body: {
            friends: [{ ...FRIEND, status: "online", matchId: null, watchable: false, since: "2026-11-01T00:00:00.000Z" }],
            incoming: [],
            outgoing: [],
            blocked: [],
          },
        },
      );
      cy.viewport(width, height);
      cy.mount(<NewDailyDialog onClose={() => undefined} onDone={() => undefined} />);
      cy.get(ts(dailyTestid.friend)).should("be.visible");
      cy.get(ts(dailyTestid.deck)).should("be.visible");
      expectFont(ts(dailyTestid.friend));
      expectFont(ts(dailyTestid.deck));
    });
  }
});

describe("#5759 the Join by code box does not make iOS zoom the page", () => {
  beforeEach(() => {
    cy.intercept({ method: "GET", pathname: "/api/lobbies" }, { body: { lobbies: [] } });
  });

  for (const { width, height, says, expectFont } of sizes(UA_FIELD_FONT_PX)) {
    it(`#5759 at ${String(width)}x${String(height)} the code box ${says}`, () => {
      cy.viewport(width, height);
      cy.mount(<LobbyPanel format="duel" mode="bo1" />);
      cy.get(ts(lobbyTestid.joinInput)).should("be.visible");
      expectFont(ts(lobbyTestid.joinInput));
    });
  }

  it(`#5759 at ${String(NARROW.width)}x${String(NARROW.height)} the Join row fits its screen`, () => {
    cy.viewport(NARROW.width, NARROW.height);
    cy.mount(<LobbyPanel format="duel" mode="bo1" />);
    cy.get(ts(lobbyTestid.joinInput)).should("be.visible");
    expectRowFits(".lobby-panel__row");
  });
});

describe("#5759 the menus of a room link's join card do not make iOS zoom the page", () => {
  /** The join card is the screen's own card, outside `.lobby`, which is where `.lobby-select` is sized. */
  const ROOM_CODE = "K7Q2XM";

  for (const mode of ["bo1", "bo3"] as const) {
    const field = mode === "bo3" ? lobbyTestid.trioSelect : lobbyTestid.deckSelect;

    for (const { width, height, says, expectFont } of sizes(UA_FIELD_FONT_PX)) {
      it(`#5759 at ${String(width)}x${String(height)} a ${mode} room's ${mode === "bo3" ? "trio" : "deck"} menu ${says}`, () => {
        serveDecks();
        cy.intercept({ method: "GET", pathname: `/api/lobbies/${ROOM_CODE}` }, { body: { kind: "room", code: ROOM_CODE, mode, host: FRIEND } });
        cy.viewport(width, height);
        cy.mount(<LobbyScreen token="token-1" code={ROOM_CODE} />);
        cy.get(ts(lobbyTestid.joinCard)).should("be.visible");
        cy.get(ts(field)).should("be.visible");
        expectFont(ts(field));
      });
    }
  }
});

describe("#5759 the practice sandbox's fields do not make iOS zoom the page", () => {
  /** The panel's search, its first menu and its first number box; each is on the panel as it opens. */
  const FIELDS = [ts(practiceTestid.sandboxSearch), ".sandbox-panel__select", ".sandbox-panel__number"] as const;

  function mountSandbox(): void {
    cy.mount(<SandboxPanel view={baseView()} defs={CATALOG} held={false} onHold={() => undefined} onTool={() => undefined} />);
  }

  for (const { width, height, says, expectFont } of sizes(DESKTOP_FIELD_FONT_PX)) {
    it(`#5759 at ${String(width)}x${String(height)} the search, the menus and the number boxes ${says}`, () => {
      cy.viewport(width, height);
      mountSandbox();
      for (const field of FIELDS) cy.get(field).first().should("be.visible");
      for (const field of FIELDS) expectFont(field);
    });
  }

  it(`#5759 at ${String(NARROW.width)}x${String(NARROW.height)} the sheet and its rows fit the screen`, () => {
    cy.viewport(NARROW.width, NARROW.height);
    mountSandbox();
    for (const field of FIELDS) cy.get(field).first().should("be.visible");
    expectRowFits(".sandbox-panel");
    expectRowFits(".sandbox-panel__row");
  });
});

describe("#5759 the dungeon's seed box does not make iOS zoom the page", () => {
  for (const { width, height, says, expectFont } of sizes(UA_FIELD_FONT_PX)) {
    it(`#5759 at ${String(width)}x${String(height)} the seed box ${says}`, () => {
      cy.viewport(width, height);
      cy.mount(<DungeonPage />);
      // The seed section always draws; its box shows once the player chooses to type one.
      cy.get(ts(dungeonTestid.seedTyped)).click({ force: true });
      cy.get(ts(dungeonTestid.seedInput)).should("be.visible");
      expectFont(ts(dungeonTestid.seedInput));
    });
  }
});
