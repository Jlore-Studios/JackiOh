// 57 — the inbox (issue #3729, R3729002): what waits on a player is in the bell's panel, so nothing depends on
// catching a toast. Seat two challenges seat one, who sends its toast away with Later on Collection and then
// accepts the challenge from the bell, landing on the board; and a friend request from seat two is accepted
// from the bell at every one of `MENU_SIZES`, each shooting the open inbox for the pull request
// (`3729-inbox-<size>.png`; a whole shot wants a window larger than the size, `E2E_WINDOW_SIZE` in e2e/README.md).
// R109 (#7457): every size reloads a menu as its seat one, about 20 requests each, so the sizes take turns between
// two pairs, and each test names any refusal (support/refusals.ts). The browser is seat one; p1 is the pair's seat
// two, which only calls the API, and p2 and p4 are the browsers. Measured before R7887000 (#7887), when a spec still
// met the minute the specs ahead of it in its shard had spent (42 and 53 as p1 and p2, 275 of 300 spent); since
// then every spec file starts with each account's whole minute, and the pairs keep this spec's own sizes inside it.
// Networked: it needs `E2E=1 cargo run --release -p jackioh-server`. Daily only, as every spec outside
// scripts/shard-specs.mjs's SMOKE.

import { inboxTestid } from "../../../apps/web/src/inbox/testids.ts";
import { PRESENCE_HEARTBEAT_MS, SOCIAL_POLL_MS } from "../../../apps/web/src/wire/serverConfig.ts";
import { MENU_SIZES, accounts, apiUrl, bearerHeaders, routes, timeouts, type E2EAccount } from "../../support/config.ts";
import { expectNoRefusal, watchRefusals } from "../../support/refusals.ts";
import { heroId, ts } from "../../support/testids.ts";
import { challengeToastTestid, friendsTestid } from "../../../apps/web/src/together/testids.ts";

const MATCH_PATH = /^\/match\/([^/]+)$/;

/** A challenge or a request lands within the social poll and a render. */
const SOCIAL_TIMEOUT_MS = SOCIAL_POLL_MS + timeouts.view;
const FRIENDS_TIMEOUT_MS = PRESENCE_HEARTBEAT_MS + timeouts.view;

type PlayerRef = { profileId: string; username: string };
type RequestBody = { requestId: string; from: PlayerRef; to: PlayerRef };
type FriendsBody = { friends: PlayerRef[]; incoming: RequestBody[]; outgoing: RequestBody[] };
type ChallengeBody = { challengeId: string; from: PlayerRef; to: PlayerRef; roomCode: string };
type ChallengesBody = { incoming: ChallengeBody[]; outgoing: ChallengeBody[] };
type MeBody = { profile: { id: string }; username?: { name: string } };
/** Two seats: seat two sends, seat one's browser answers. The ids and seat one's name are read in `before`. */
type Pair = { one: () => E2EAccount; two: () => E2EAccount; oneId: string; oneName: string; twoId: string };

function me(account: E2EAccount): Cypress.Chainable<MeBody> {
  return cy.request<MeBody>({ method: "GET", url: apiUrl("/api/auth/me"), headers: bearerHeaders(account.token) }).its("body");
}

function friendsOf(account: E2EAccount): Cypress.Chainable<FriendsBody> {
  return cy.request<FriendsBody>({ method: "GET", url: apiUrl("/api/friends"), headers: bearerHeaders(account.token) }).its("body");
}

function challengesOf(account: E2EAccount): Cypress.Chainable<ChallengesBody> {
  return cy.request<ChallengesBody>({ method: "GET", url: apiUrl("/api/social"), headers: bearerHeaders(account.token) }).its("body");
}

/** Leave nothing between the two accounts that an earlier run left: the E2E server keeps its state for its life. */
function separate(one: E2EAccount, twoId: string, two: E2EAccount, oneId: string): void {
  for (const [self, otherId] of [
    [one, twoId],
    [two, oneId],
  ] as const) {
    cy.request({ method: "DELETE", url: apiUrl(`/api/blocks/${otherId}`), headers: bearerHeaders(self.token), failOnStatusCode: false });
    friendsOf(self).then((body) => {
      if (body.friends.some((friend) => friend.profileId === otherId)) {
        cy.request({ method: "DELETE", url: apiUrl(`/api/friends/${otherId}`), headers: bearerHeaders(self.token), failOnStatusCode: false });
      }
      for (const request of body.outgoing.filter((sent) => sent.to.profileId === otherId)) {
        cy.request({ method: "DELETE", url: apiUrl(`/api/friends/requests/${request.requestId}`), headers: bearerHeaders(self.token), failOnStatusCode: false });
      }
      for (const request of body.incoming.filter((got) => got.from.profileId === otherId)) {
        cy.request({ method: "POST", url: apiUrl(`/api/friends/requests/${request.requestId}/decline`), headers: bearerHeaders(self.token), failOnStatusCode: false });
      }
    });
    challengesOf(self).then((body) => {
      for (const challenge of body.outgoing) {
        cy.request({ method: "DELETE", url: apiUrl(`/api/challenges/${challenge.challengeId}`), headers: bearerHeaders(self.token), failOnStatusCode: false });
      }
      for (const challenge of body.incoming) {
        cy.request({ method: "POST", url: apiUrl(`/api/challenges/${challenge.challengeId}/decline`), headers: bearerHeaders(self.token), failOnStatusCode: false });
      }
    });
  }
}

/** The inbox's rows of one kind. */
function rows(kind: string): string {
  return `${ts(inboxTestid.item)}[data-kind="${kind}"]`;
}

function openInbox(): void {
  cy.get(ts(inboxTestid.bell), { timeout: SOCIAL_TIMEOUT_MS }).should("be.visible").click();
  cy.get(ts(inboxTestid.panel), { timeout: timeouts.view }).should("be.visible");
}

describe("57 — the inbox (issue #3729)", () => {
  const pairs: Pair[] = [
    { one: accounts.p2, two: accounts.p1, oneId: "", oneName: "", twoId: "" },
    { one: accounts.p4, two: accounts.p3, oneId: "", oneName: "", twoId: "" },
  ];
  /** The pair test `index` uses: the challenge from the first, then the sizes in turn from the second and the first, four loads each. */
  const pairAt = (index: number): Pair => {
    const pair = pairs[index % pairs.length];
    if (pair === undefined) throw new Error(`no pair for test ${String(index)}`);
    return pair;
  };

  before(() => {
    for (const pair of pairs) {
      cy.freeAccount(pair.one());
      cy.freeAccount(pair.two());
      me(pair.one()).then((body) => {
        pair.oneId = body.profile.id;
        pair.oneName = body.username?.name ?? "";
      });
      me(pair.two()).then((body) => {
        pair.twoId = body.profile.id;
      });
    }
  });

  beforeEach(() => {
    watchRefusals();
  });

  /** Clears whatever an earlier run left between the pair's seats, then yields the pair. */
  function begin(pair: Pair): Cypress.Chainable<Pair> {
    return cy
      .then(() => {
        expect(pair.oneName, "R1435: seat one has a username to be found by").to.not.eq("");
        separate(pair.one(), pair.twoId, pair.two(), pair.oneId);
      })
      .then(() => pair);
  }

  it("R3729002 a challenge is accepted from the inbox after its toast has been sent away", () => {
    let roomCode = "";
    let matchId = "";
    begin(pairAt(0)).then(({ one, two, oneId, oneName, twoId }) => {
      // Friends first: a challenge is for a friend (B48), and seat one's browser sends the heartbeat.
      cy.request({ method: "POST", url: apiUrl("/api/friends/requests"), headers: bearerHeaders(two().token), body: { username: oneName } })
        .its("status")
        .should("eq", 201);
      friendsOf(one()).then((body) => {
        const request = body.incoming.find((got) => got.from.profileId === twoId);
        expect(request, "the request reached seat one").to.not.eq(undefined);
        cy.request({ method: "POST", url: apiUrl(`/api/friends/requests/${request?.requestId ?? ""}/accept`), headers: bearerHeaders(one().token) })
          .its("status")
          .should("eq", 200);
      });
      cy.visitAs(one(), routes.collection());
      cy.get(ts(friendsTestid.button), { timeout: FRIENDS_TIMEOUT_MS }).should("be.visible");
      cy.request({ method: "POST", url: apiUrl("/api/presence"), headers: bearerHeaders(one().token) }).its("status").should("eq", 204);

      cy.then(() => {
        cy.request<{ challengeId: string; roomCode: string }>({
          method: "POST",
          url: apiUrl("/api/challenges"),
          headers: bearerHeaders(two().token),
          body: { mode: "random", friendId: oneId },
        }).then((created) => {
          expect(created.status, "B48: a challenge to an online, idle friend").to.eq(201);
          roomCode = created.body.roomCode;
        });
      });

      // The toast pops on Collection; Later sends it away, and the challenge is still waiting in the inbox.
      cy.then(() => {
        cy.get(`${ts(challengeToastTestid.toast)}[data-room-code="${roomCode}"]`, { timeout: SOCIAL_TIMEOUT_MS }).within(() => {
          cy.get(ts(challengeToastTestid.later)).click();
        });
        cy.get(`${ts(challengeToastTestid.toast)}[data-room-code="${roomCode}"]`).should("not.exist");
      });
      cy.location("pathname").should("eq", routes.collection());
      openInbox();
      cy.get(rows("challenge"), { timeout: timeouts.view }).should("have.length", 1).within(() => {
        cy.get(ts(inboxTestid.left)).should("be.visible");
        cy.get(ts(inboxTestid.accept)).should("not.be.disabled").click();
      });
      cy.location("pathname", { timeout: timeouts.view })
        .should("match", MATCH_PATH)
        .then((pathname) => {
          matchId = MATCH_PATH.exec(pathname)?.[1] ?? "";
          expect(matchId, "the match the accepted challenge made").to.not.eq("");
        });
      cy.get(ts(heroId("you")), { timeout: timeouts.view }).should("be.visible");
      cy.then(() => {
        cy.concedeAs(one(), matchId);
      });
      expectNoRefusal();
    });
  });

  MENU_SIZES.forEach((size, index) => {
    it(`R3729002 a friend request is accepted from the inbox at ${size.label}`, () => {
      begin(pairAt(index + 1)).then(({ one, two, oneName, twoId }) => {
        cy.viewport(size.width, size.height);
        cy.request({ method: "POST", url: apiUrl("/api/friends/requests"), headers: bearerHeaders(two().token), body: { username: oneName } })
          .its("status")
          .should("eq", 201);
        cy.visitAs(one(), routes.collection());
        openInbox();
        cy.get(rows("request"), { timeout: SOCIAL_TIMEOUT_MS }).should("have.length", 1);
        cy.screenshot(`3729-inbox-${size.label}`, { capture: "viewport", overwrite: true });
        cy.get(rows("request")).within(() => {
          cy.get(ts(inboxTestid.accept)).click();
        });
        cy.get(rows("request"), { timeout: timeouts.view }).should("not.exist");
        friendsOf(one())
          .its("friends")
          .should((friends: PlayerRef[]) => {
            expect(friends.map((friend) => friend.profileId), "the accepted request made seat two a friend").to.include(twoId);
          });
        expectNoRefusal();
      });
    });
  });
});
