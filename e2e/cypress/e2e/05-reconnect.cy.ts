// BUILD M8 05 (V14): reload during #65 Anguish Amulet's active-player `PendingChoice` (SPEC §8, §6.2).
// Prompts are state (§9.3), so reconnect gets a full view rather than replay (§9.5).
// On turn 7 #77 Professor Curvature's price rule stands unspent (R8566007); fingerprint also covers R169 badges.
// R79 owns the clock limits (BUILD §2). CLAUDE.md rule 7: assert against the DOM `viewFor` renders.
// Needs M6/M7-T1; see e2e/README.md.

import {
  DISCONNECT_GRACE_SECONDS,
  PROMPT_CLOCK_SECONDS,
  TURN_CLOCK_STEP_SECONDS,
} from "../../../apps/web/src/wire/serverConfig.ts";
import { LOG_OVERSCAN_ROWS } from "../../../apps/web/src/game/config.ts";
import { nameOf } from "../../support/cards.ts";
import { accounts, apiUrl, bearerHeaders, routes, seedFor, server, timeouts } from "../../support/config.ts";
import {
  GRACE_OPPONENT,
  MANA_CRYSTAL,
  MODIFIER_BADGE,
  PROMPT,
  exileCountId,
  graveyardCountId,
  handCountId,
  heroId,
  libraryCountId,
  manaId,
  modifiersId,
  promptOptionId,
  ts,
  zoneId,
} from "../../support/testids.ts";
import type { ActionInput, Lane, PlayerId, Side } from "../../support/types.ts";
import { SEAT_TWO } from "../../support/online.ts";
import { waitForMyTurn } from "../../support/online.ts";

// Local scaffolding; ASK items belong in `e2e/support/**`.

const SEAT_TWO_ID: PlayerId = "p2";

const LANES: readonly Lane[] = [1, 2, 3, 4, 5];
const SIDES: readonly Side[] = ["you", "opponent"];

/** `promptOptionId("")` is the prefix, so no spec spells a testid format. */
const OPTION_PREFIX = promptOptionId("");

/** SPEC §8 #65: the Quickdraw Field Spell whose start-of-turn choice this spec reloads on. */
const ANGUISH_AMULET = nameOf(65);

/** SPEC §8 #77 installs the modifier the reload must rebuild. */
const PROFESSOR_CURVATURE = nameOf(77);

/** R8566007: Professor Curvature's price rule, as its badge words it. */
const CURVATURE_LIVE_LABEL = "Your next (4)+ Cost card costs (1) less";

// Reading seat 2's socket.

/** `crates/server/src/db/store.rs` `MatchClocks`, restated structurally (see support/types.ts). */
type Clocks = {
  turnDeadline: number | null;
  promptDeadline: number | null;
  graceDeadline: { p1: number | null; p2: number | null };
  ceilingAt: number;
};

type ClockFrame = { now: number; clocks: Clocks };

type SideLike = { hand?: { instanceId: string }[] | { count: number } };

function handIdsOf(view: Record<string, unknown> | null | undefined): string[] {
  const you = (view?.you ?? {}) as SideLike;
  const hand = you.hand;
  // §10.8: the viewer's own hand is full cards; only the opponent's is a count.
  expect(Array.isArray(hand), "the viewer's own hand arrives as cards, not a count (§10.8)").to.eq(
    true,
  );
  return (Array.isArray(hand) ? hand : []).map((card) => card.instanceId);
}

function clockFrames(name: string): Cypress.Chainable<ClockFrame[]> {
  return cy
    .wsPlayer({ action: "messages", name })
    .then((result) => (result.messages ?? []).filter((message) => message.type === "clock"))
    .then((frames) => frames as unknown as ClockFrame[]);
}

function lastClockFrame(name: string): Cypress.Chainable<ClockFrame> {
  return clockFrames(name).then((frames) => {
    const last = frames.at(-1);
    expect(last, `a clock frame on ${name}'s socket (R79, M7-T1)`).to.not.eq(undefined);
    return last as ClockFrame;
  });
}

/** Keep everything: R9's mulligan answer names the cards kept, so that is the whole hand. */
function seatTwoKeepsMulligan(): void {
  cy.wsPlayer({ action: "awaitView", name: SEAT_TWO, where: { promptKind: "mulligan" } }).then(
    (result) => {
      const body: ActionInput = {
        type: "mulligan",
        keep: handIdsOf(result.view),
        // Discarded by `parseClientMessage`; the actor stamps the authenticated seat itself.
        playerId: SEAT_TWO_ID,
      };
      cy.wsPlayer({ action: "send", name: SEAT_TWO, body });
    },
  );
}

function seatTwoEndsTurn(): void {
  cy.wsPlayer({ action: "awaitView", name: SEAT_TWO, where: { active: SEAT_TWO_ID } });
  cy.wsPlayer({ action: "send", name: SEAT_TWO, body: { type: "endTurn", playerId: SEAT_TWO_ID } });
}

// The view fingerprint.

type ViewFingerprint = {
  testids: string[];
  /** BUILD M5-T4 `data-prompt-kind`. */
  promptKind: string | null;
  counters: Record<string, string>;
  /** R169 badges include captions: R48's suffix is computed when the view is read. */
  modifiers: Record<string, string[]>;
};

/** Reads the testid vocabulary (BUILD M5-T1), not presentation selectors. */
function readView($body: JQuery<HTMLElement>): ViewFingerprint {
  const testids = $body
    .find("[data-testid]")
    .map((_index, element) => element.getAttribute("data-testid") ?? "")
    .get()
    .sort();

  const prompt = $body.find(PROMPT);

  const counters: Record<string, string> = {};
  for (const side of SIDES) {
    for (const id of [
      handCountId(side),
      libraryCountId(side),
      graveyardCountId(side),
      exileCountId(side),
    ]) {
      counters[id] = $body.find(ts(id)).text().trim();
    }
    counters[manaId(side)] = String($body.find(`${ts(manaId(side))} ${MANA_CRYSTAL}`).length);
  }

  const modifiers: Record<string, string[]> = {};
  for (const side of SIDES) {
    modifiers[modifiersId(side)] = $body
      .find(`${ts(modifiersId(side))} ${MODIFIER_BADGE}`)
      .map(
        (_index, element) =>
          `${element.getAttribute("data-modifier-id") ?? ""}=${(element.textContent ?? "").trim()}`,
      )
      .get();
  }

  return {
    testids,
    promptKind: prompt.length === 0 ? null : (prompt.attr("data-prompt-kind") ?? null),
    counters,
    modifiers,
  };
}

/**
 * The log mounts only the rows near its box (#4614), and for a frame or two after a view lands it still holds the
 * rows of the view before, so a reading taken then counts lines the settled log does not mount. It has settled once
 * the prompt's own line is its newest and only the overscan is mounted above its box.
 */
function logSettled(): void {
  cy.get(ts("log")).should(($log) => {
    const top = $log[0]?.getBoundingClientRect().top ?? 0;
    const rows = $log.find("li[data-log-key]").get();
    expect(rows.at(-1)?.getAttribute("data-event"), "the log's newest line is the prompt's").to.eq("promptOpened");
    expect(
      rows.filter((row) => row.getBoundingClientRect().bottom <= top).length,
      "the log's rows mounted above its box",
    ).to.be.at.most(LOG_OVERSCAN_ROWS);
  });
}

function fingerprint(): Cypress.Chainable<ViewFingerprint> {
  cy.settled();
  logSettled();
  return cy.get("body", { log: false }).then(($body) => readView($body));
}

function optionKeysOf(print: ViewFingerprint): string[] {
  return print.testids
    .filter((testid) => testid.startsWith(OPTION_PREFIX))
    .map((testid) => testid.slice(OPTION_PREFIX.length));
}

describe("05 reconnect — a networked game reloaded mid-prompt", () => {
  it("rebuilds the same view and the same open prompt, with the clock still running", () => {
    // This seed draws seat 1 #77 by player-turn 5 from #1705's 25-card decks.
    const seed = seedFor("05-reconnect-9");
    const seatOne = accounts.p1();
    const seatTwo = accounts.p2();
    let matchId = "";
    let before: ViewFingerprint = { testids: [], promptKind: null, counters: {}, modifiers: {} };
    let beforeClock: ClockFrame = {
      now: 0,
      clocks: { turnDeadline: null, promptDeadline: null, graceDeadline: { p1: null, p2: null }, ceilingAt: 0 },
    };
    let clockFramesBefore = 0;

    // Free persistent E2E accounts; fixture decks are saved by id (§9.4, R250, R257; SURFACE §11.3).
    cy.freeAccount(seatOne);
    cy.freeAccount(seatTwo);
    let seatOneDeck = "";
    let seatTwoDeck = "";
    cy.installLoadout(seatOne, "05-reconnect-a").then((installed) => {
      seatOneDeck = installed.deckIds[0];
    });
    cy.installLoadout(seatTwo, "05-reconnect-b").then((installed) => {
      seatTwoDeck = installed.deckIds[0];
    });

    // Seat 1 creates and seat 2 claims the seeded room (§9.5); R143 has the E2E server honor the §9.3
    // seed. R1989000 pins seat 1 to p1 beside the seed, so the spec keeps the seats it was written for.
    cy.then(() => {
      cy.request<{ code: string }>({
        method: "POST",
        url: apiUrl("/api/rooms"),
        headers: bearerHeaders(seatOne.token),
        body: { mode: "bo1", deckId: seatOneDeck, seed, seat: "p1" },
      }).then((created) => {
        cy.request<{ matchId: string; seat: string }>({
          method: "POST",
          url: apiUrl(`/api/rooms/${created.body.code}/join`),
          headers: bearerHeaders(seatTwo.token),
          body: { mode: "bo1", deckId: seatTwoDeck },
        }).then((joined) => {
          expect(joined.body.seat, "the joiner is seat 2 (§9.5)").to.eq(SEAT_TWO_ID);
          matchId = joined.body.matchId;
        });
      });
    });

    cy.then(() => {
      // `wsPlayer` defaults the omitted seat to the joining p2 (ASK: type its `seat` field).
      cy.wsPlayer({
        action: "connect",
        name: SEAT_TWO,
        url: server.ws(),
        token: seatTwo.token,
        matchId,
      });
      cy.visitAs(seatOne, routes.match(matchId));
    });

    // R9/R265 mulligans open together; answer browser first, then socket.
    cy.keepMulligans();
    seatTwoKeepsMulligan();
    waitForMyTurn();

    // Player-turn 1: #65 costs 2 (§2.3).
    cy.endTurn();
    seatTwoEndsTurn();
    waitForMyTurn();

    // Player-turn 3: #65 takes a backrow zone (R81).
    cy.playByName(ANGUISH_AMULET, { zone: { side: "you", row: "backrow", lane: 1 } });
    cy.endTurn();
    seatTwoEndsTurn();

    // Player-turn 5: `PendingChoice` permits only `answer`, so wait for its prompt, not end turn.
    cy.waitForPrompt("discover");
    // #65's first option leaves hero health unchanged.
    cy.answerPrompt("discover", { first: 1 });
    cy.noPrompt();
    // R8566007: this discount is live from its play, and still unspent on player-turn 7, when the reload occurs.
    cy.playByName(PROFESSOR_CURVATURE, { zone: { side: "you", row: "units", lane: 1 } });
    cy.get(ts(modifiersId("you"))).should("have.attr", "data-count", "1");
    cy.endTurn();
    seatTwoEndsTurn();

    cy.waitForPrompt("discover");

    // R169's badge must be present for this self-comparison.
    cy.get(ts(modifiersId("you"))).should("have.attr", "data-count", "1");
    cy.get(ts(modifiersId("you"))).find(MODIFIER_BADGE).should("have.text", CURVATURE_LIVE_LABEL);

    fingerprint().then((print) => {
      before = print;
      expect(
        print.promptKind,
        "the Amulet's start-of-turn `mode` choice (§10.6) of three is drawn as a Discover pop-up (#88)",
      ).to.eq("discover");
      expect(
        optionKeysOf(print).length,
        '#65 base offers three options: "exile the bottom card of your library, lose 3 health, or summon a Spikey Pillow"',
      ).to.eq(3);
      // The populated R169 badge list, not a fragile instance id.
      const badges = print.modifiers[modifiersId("you")] ?? [];
      expect(badges, "R169's badge list reached the fingerprint").to.have.length(1);
      expect(badges[0] ?? "", "…carrying its live caption, not just an id").to.have.string(
        `=${CURVATURE_LIVE_LABEL}`,
      );
      expect(
        print.modifiers[modifiersId("opponent")] ?? [],
        "seat 2 installed none of its own, so the badge above is seat 1's",
      ).to.have.length(0);
    });

    clockFrames(SEAT_TWO).then((frames) => {
      clockFramesBefore = frames.length;
    });
    lastClockFrame(SEAT_TWO).then((frame) => {
      beforeClock = frame;
      expect(frame.clocks.turnDeadline, "the active player's turn clock is armed (R79)").to.not.eq(
        null,
      );
      // Player-turn 7, the second step of the turn clock (R10197000).
      const turnSeconds = TURN_CLOCK_STEP_SECONDS[1] ?? 0;
      expect(
        (frame.clocks.turnDeadline ?? 0) - frame.now,
        `at most this turn's ${String(turnSeconds)} s remains on its clock (R79)`,
      ).to.be.at.most(turnSeconds * 1000);
      expect(
        frame.clocks.promptDeadline,
        `no ${String(PROMPT_CLOCK_SECONDS)} s prompt clock: R79 arms it only for a prompt held by the non-active player`,
      ).to.eq(null);
    });

    // Reload: attach receives a fresh §9.5 view and clears seat 1's grace.
    cy.reload();

    cy.waitForPrompt("discover");

    // Retry the DOM read: R612's asynchronous `match-ranks` banner can follow the socket view.
    cy.settled();
    cy.get("body", { log: false }).should(($body) => {
      const after = readView($body);
      expect(after.testids, "the same rendered view: every testid, before and after").to.deep.eq(
        before.testids,
      );
      expect(after.promptKind, "the same open prompt kind").to.eq(before.promptKind);
      expect(after.counters, "the same hand, library, graveyard, exile and mana readouts").to.deep.eq(
        before.counters,
      );
      // R169/R48 captions are derived on each fresh §9.5 view read.
      expect(after.modifiers, "the same player modifiers, side by side").to.deep.eq(
        before.modifiers,
      );
      expect(optionKeysOf(after), "the same PendingChoice options (§10.8)").to.deep.eq(
        optionKeysOf(before),
      );
    });

    cy.get(ts(heroId("you"))).should("be.visible");
    cy.get(ts(heroId("opponent"))).should("be.visible");
    for (const lane of LANES) {
      cy.get(ts(zoneId("you", "units", lane))).should("exist");
      cy.get(ts(zoneId("you", "backrow", lane))).should("exist");
    }

    cy.then(() => {
      cy.wsPlayer({ action: "messages", name: SEAT_TWO }).should((result) => {
        const seen = (result.messages ?? []).filter((message) => message.type === "clock").length;
        expect(
          seen,
          "seat 1's reconnect pushed a fresh clock to seat 2 as well (§9.5: both clients show it)",
        ).to.be.greaterThan(clockFramesBefore);
      });
    });

    cy.then(() => {
      lastClockFrame(SEAT_TWO).should((after) => {
        const beforeRemaining = (beforeClock.clocks.turnDeadline ?? 0) - beforeClock.now;
        const afterRemaining = (after.clocks.turnDeadline ?? 0) - after.now;

        expect(
          after.clocks.turnDeadline,
          "the turn clock was not restarted by the reconnect: the same absolute deadline",
        ).to.eq(beforeClock.clocks.turnDeadline);
        expect(after.now, "the server's clock advanced across the reload").to.be.greaterThan(
          beforeClock.now,
        );
        expect(
          afterRemaining,
          "§9.5: the clock keeps running while a player is disconnected",
        ).to.be.lessThan(beforeRemaining);
        expect(afterRemaining, "and it has not expired: the turn is still seat 1's").to.be.greaterThan(
          0,
        );
        expect(
          after.clocks.ceilingAt,
          "the ceiling is measured from the match's start, not from the reconnect (R79)",
        ).to.eq(beforeClock.clocks.ceilingAt);
        expect(
          after.clocks.graceDeadline.p1,
          `seat 1 returned inside DISCONNECT_GRACE_SECONDS (${String(DISCONNECT_GRACE_SECONDS)} s), so its grace is cleared (§9.5)`,
        ).to.eq(null);
      });
    });

    // Any grace countdown seat 2 did observe while seat 1 was away is bounded by R79's value.
    cy.then(() => {
      clockFrames(SEAT_TWO).should((frames) => {
        for (const frame of frames) {
          const grace = frame.clocks.graceDeadline.p1;
          if (grace === null) continue;
          expect(
            grace - frame.now,
            `a grace countdown never exceeds DISCONNECT_GRACE_SECONDS (${String(DISCONNECT_GRACE_SECONDS)} s, R79)`,
          ).to.be.at.most(DISCONNECT_GRACE_SECONDS * 1000);
        }
      });
    });

    // §9.3: answer the rebuilt `PendingChoice`, not a screenshot.
    cy.then(() => {
      const [first] = optionKeysOf(before);
      expect(first, "an option key to answer with").to.be.a("string");
      cy.answerPrompt("discover", { options: [first ?? ""] });
      cy.noPrompt();
      waitForMyTurn();
    });

    // §9.5: the grace countdown is stored on the match so both clients show it.
    cy.then(() => {
      cy.wsPlayer({ action: "disconnect", name: SEAT_TWO });
    });
    cy.get(ts(GRACE_OPPONENT), { timeout: timeouts.view }).should(($line) => {
      expect($line.text(), "the countdown says whose reconnect window it is").to.contain(
        "Opponent reconnecting",
      );
      expect($line.attr("role"), "a timer").to.eq("timer");
      expect($line.attr("aria-label") ?? "", "with a name a screen reader announces").to.match(
        /^Opponent reconnecting, \d+ seconds? left$/,
      );
      expect(
        Number($line.attr("data-remaining-ms")),
        `no more than DISCONNECT_GRACE_SECONDS (${String(DISCONNECT_GRACE_SECONDS)} s, R79)`,
      ).to.be.at.most(DISCONNECT_GRACE_SECONDS * 1000);
    });

    cy.then(() => {
      cy.wsPlayer({ action: "connect", name: SEAT_TWO, url: server.ws(), token: seatTwo.token, matchId });
    });
    cy.get(ts(GRACE_OPPONENT), { timeout: timeouts.view }).should("not.exist");
  });
});
