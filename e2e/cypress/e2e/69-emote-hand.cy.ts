// 69: the hand of emotes an account picks (issue #10041; SPEC §9.9, R10041000, R10041001), networked: seat one picks
// one on the Settings panel's Emotes tab, the server saves it, a room's game offers exactly that hand, and an emote of it
// sent from the board reaches the other player. The other way, an emote outside the sender's hand reaches nobody.
//
// The picks are free emotes: the fixture accounts own no collected one. The account's pick is taken back at both ends,
// so a retry and the next spec start from a dealt hand. No wait depends on a clock.

import { DEALT_EMOJI_EMOTE_IDS, EMOTE_HAND_SIZE, EMOTE_HAND_VOICE, VOICE_EMOTE_IDS } from "../../../apps/web/src/wire/emotes.ts";
import { accounts, apiUrl, bearerHeaders, routes, seedFor, server, timeouts, type E2EAccount } from "../../support/config.ts";
import { SEAT_TWO } from "../../support/online.ts";
import {
  COLLECTION_EMOTE_HAND,
  EMOTE_BUBBLE,
  EMOTE_MENU,
  collectionEmoteOptionId,
  collectionEmoteSlotId,
  emoteItemId,
  heroId,
  ts,
} from "../../support/testids.ts";
import type { PlayerId } from "../../support/types.ts";
import { SETTINGS_CLOSE, SETTINGS_OPEN_NAV, settingsTabId } from "../../support/ux.ts";

type Frame = { type: string; [key: string]: unknown };

const ONE_SEAT: PlayerId = "p1";
const SEED = seedFor("69-emote-hand");

/** The hand the picker starts from with no pick (R1343), `DEFAULT_EMOTE_HAND` in apps/web/src/emotes/hand.ts. */
const DEFAULT_HAND: readonly string[] = [
  ...VOICE_EMOTE_IDS.slice(0, EMOTE_HAND_VOICE),
  ...DEALT_EMOJI_EMOTE_IDS.slice(0, EMOTE_HAND_SIZE - EMOTE_HAND_VOICE),
];

/** Picked over the default hand's first voice line and its last emoji, neither of them in it. */
const VOICE_PICK = "threaten";
const EMOJI_PICK = "party";

/** Seat two's hand, saved straight to the server, slot by slot. */
const TWO_HAND = {
  voice1: "greetings",
  voice2: "wellPlayed",
  voice3: "thanks",
  emoji1: "laugh",
  emoji2: "sob",
  emoji3: "angry",
  emoji4: "yawn",
  emoji5: "fire",
};
const TWO_SENDS = TWO_HAND.emoji5;
const NOT_IN_TWO_HAND = "threaten";

/** The host's own portrait, whose click opens the emote menu while nothing targets it. */
const OWN_PORTRAIT = `${ts(heroId("you"))} .hero-portrait`;

function putEmotes(account: E2EAccount, values: Record<string, string>): void {
  cy.request({
    method: "PUT",
    url: apiUrl("/api/settings"),
    headers: bearerHeaders(account.token),
    body: { groups: { emotes: { at: Date.now(), values } } },
  })
    .its("status")
    .should("eq", 200);
}

/** Retries until `name`'s socket has received a frame `matches` accepts. */
function untilReceived(name: string, matches: (frame: Frame) => boolean, what: string, deadline = Date.now() + timeouts.view): void {
  cy.wsPlayer({ action: "messages", name }).then((result) => {
    if ((result.messages ?? []).some((message) => matches(message as Frame))) return;
    expect(Date.now(), `${what} arrived in time`).to.be.lessThan(deadline);
    untilReceived(name, matches, what, deadline);
  });
}

/** Every emote of the hand the board's menu offers, in order. */
function menuEmotes(menu: JQuery): (string | null)[] {
  return [...menu.find('[role="menuitem"]')].map((item) => item.getAttribute("data-testid"));
}

describe("69 the hand of emotes an account brings", () => {
  it("R10041000, R10041001: a hand picked in Settings is the one a game offers, and its emote reaches the other player", () => {
    const one = accounts.p1();
    const two = accounts.p2();
    let matchId = "";

    expect(
      DEFAULT_HAND.filter((emote) => emote === VOICE_PICK || emote === EMOJI_PICK),
      "the picks change the default hand",
    ).to.deep.eq([]);
    cy.freeAccount(one);
    cy.freeAccount(two);
    putEmotes(one, {});
    putEmotes(two, TWO_HAND);

    // R10041001: seat one picks two emotes over the default hand's, and each change is saved.
    cy.intercept("PUT", "**/api/settings").as("save");
    cy.visitAs(one, routes.collection());
    cy.get(ts(SETTINGS_OPEN_NAV), { timeout: timeouts.view }).click();
    cy.get(ts(settingsTabId("emotes"))).click();
    cy.get(ts(COLLECTION_EMOTE_HAND), { timeout: timeouts.view }).should("have.attr", "data-picked", "false");
    cy.get(ts(collectionEmoteSlotId("voice1"))).click();
    cy.get(ts(collectionEmoteOptionId(VOICE_PICK))).click();
    cy.get(ts(collectionEmoteSlotId("emoji5"))).click();
    cy.get(`${ts(collectionEmoteOptionId(EMOJI_PICK))} button`).click();
    cy.get(ts(COLLECTION_EMOTE_HAND)).should("have.attr", "data-picked", "true");
    cy.get(ts(collectionEmoteSlotId("emoji5"))).should("have.attr", "data-emote", EMOJI_PICK);
    cy.get(ts(SETTINGS_CLOSE)).click();

    // The account holds both picks: the save is debounced, so the server is asked until it has them.
    const saved = (deadline: number): void => {
      cy.request<{ settings: { groups: Record<string, { values: Record<string, string> } | undefined> } }>({
        method: "GET",
        url: apiUrl("/api/settings"),
        headers: bearerHeaders(one.token),
      }).then((response) => {
        const values = response.body.settings.groups.emotes?.values ?? {};
        if (values.voice1 === VOICE_PICK && values.emoji5 === EMOJI_PICK) return;
        expect(Date.now(), "the pick reached the account in time").to.be.lessThan(deadline);
        saved(deadline);
      });
    };
    cy.wait("@save").its("response.statusCode").should("eq", 200);
    cy.then(() => {
      saved(Date.now() + timeouts.view);
    });

    // No deck to bring (R257); R1989000 pins the host to seat one beside the seed.
    cy.request<{ code: string }>({
      method: "POST",
      url: apiUrl("/api/rooms"),
      headers: bearerHeaders(one.token),
      body: { mode: "random", seed: SEED, seat: ONE_SEAT },
    }).then((created) => {
      cy.request<{ matchId?: string }>({
        method: "POST",
        url: apiUrl(`/api/rooms/${created.body.code}/join`),
        headers: bearerHeaders(two.token),
        body: { mode: "random" },
      }).then((joined) => {
        matchId = joined.body.matchId ?? "";
        expect(matchId, "the match the room made").to.not.eq("");
      });
    });
    cy.then(() => {
      cy.wsPlayer({ action: "connect", name: SEAT_TWO, url: server.ws(), token: two.token, matchId });
      cy.visitAs(one, routes.match(matchId));
    });
    cy.get(ts(heroId("you")), { timeout: timeouts.view }).should("be.visible");
    cy.keepMulligans();
    cy.settled();

    // The menu offers the picked hand and no other emote.
    const hand = DEFAULT_HAND.map((emote, slot) => (slot === 0 ? VOICE_PICK : slot === DEFAULT_HAND.length - 1 ? EMOJI_PICK : emote));
    cy.get(OWN_PORTRAIT).click();
    cy.get(ts(EMOTE_MENU)).should((menu) => {
      expect(menuEmotes(menu), "the picked hand").to.have.members(hand.map(emoteItemId));
    });
    cy.get(`${ts(EMOTE_MENU)} ${ts(emoteItemId(EMOJI_PICK))}`).click();
    cy.then(() => {
      untilReceived(
        SEAT_TWO,
        (frame) => frame.type === "emote" && frame.from === ONE_SEAT && frame.emote === EMOJI_PICK,
        "seat one's picked emote, at seat two",
      );
    });

    // R10041000: seat two's emote from outside its own hand is dropped. A socket's frames arrive in order, so the one it
    // may send, sent after, is the first the board draws.
    cy.wsPlayer({ action: "sendFrame", name: SEAT_TWO, frame: { type: "emote", emote: NOT_IN_TWO_HAND } });
    cy.wsPlayer({ action: "sendFrame", name: SEAT_TWO, frame: { type: "emote", emote: TWO_SENDS } });
    cy.get(`${ts(heroId("opponent"))} ${ts(EMOTE_BUBBLE)}`, { timeout: timeouts.view }).should("have.attr", "data-emoji", TWO_SENDS);

    cy.then(() => {
      cy.concedeAs(two, matchId);
      putEmotes(one, {});
      putEmotes(two, {});
    });
  });
});
