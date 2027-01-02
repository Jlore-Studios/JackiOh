// 73: Jlore Jlards with no server (issue #10380; SPEC §19, docs/jlore-jlards.md JJ9): a whole game against the Easy AI,
// and a turn queued by touch.
//
// The game: the human's first turn by hand, a card bought from the shop on it, and every later one queued on the AI's
// turn. It asserts that at least two whole turns ran from the queue, each as the two moves queued and nothing else; that
// both sides bought; that the game reached its own result; and that the engine folds its log to the same state.
// By touch: 390x844 under a coarse pointer, on `/dev/jlards`, every press a finger's over DevTools. A purchase from the
// shop's sheet and End turn are queued, the last is taken back from the strip and queued again, and both run.
//
// The AI answers at its own pace (no `pace=fast`), which is what a person has to queue in. A step reads the page and
// acts in one go, so a turn that ends under it costs that turn its queue and never the game.

import { jlardsTestid } from "../../../apps/web/src/jlards/testids.ts";
import { testid as gameTestid } from "../../../apps/web/src/game/contract.ts";
import { preferReducedMotion, seedFor, timeouts } from "../../support/config.ts";
import { COPPER, COPPER_PILE, END_TURN, QUEUE_STRIP, expectQueuing } from "../../support/jlards.ts";
import { ACTION_ERROR, PROMPT, ts } from "../../support/testids.ts";
import { emulateTouch, tapFinger } from "../../support/touch.ts";
import type { Action } from "../../support/types.ts";

const SEED = seedFor("73-jlards-practice");
const HUMAN = "p1";
const AI = "p2";
const BOOT_TIMEOUT = 60_000;
/** Steps of the whole game, each one queue or one press: a bound on the loop, not a rule. */
const STEPS = 200;
/** Whole turns the queue must have played. */
const QUEUED_TURNS = 2;
const PHONE = { width: 390, height: 844 } as const;
const DEV_TABLE = "/dev/jlards?seed=42&turn=9";

type Debug = { seed: string; decks: [string[], string[]]; log: Action[]; state: unknown; hash: string; dealt?: ("p1" | "p2")[]; jlards?: unknown };
type PracticeWindow = { __jackiohPractice?: { snapshot(): Promise<Debug> } };

/** The turns the spec made each press on, by the board's turn number: each is made once, whatever the page still shows. */
type Played = { copperOn: Set<number>; queuedOn: Set<number>; byHand: Set<number>; confirmed: Set<number>; boughtWith: string | null };

/** One thing to do on the page as it stands, or null while there is none. */
type Step = { say: string; act: () => void } | "over" | null;

function stepOn($body: JQuery<HTMLElement>, played: Played): Step {
  if ($body.find(ts(gameTestid.result)).length > 0) return "over";
  const board = $body.find(ts(gameTestid.board));
  const turn = Number(board.attr("data-turn"));
  const endTurn = $body.find(END_TURN);
  const copper = $body.find(COPPER_PILE);
  const strip = $body.find(QUEUE_STRIP);
  if (board.attr("data-active") !== "you") {
    // Asked again as the press is made: the AI's turn may have ended since the page was read.
    const queues = (): boolean => strip[0]?.isConnected === true && strip.attr("data-state") === "queuing" && Number(board.attr("data-turn")) === turn;
    if (played.byHand.size === 0 || strip.attr("data-state") !== "queuing") return null;
    if (strip.attr("data-count") === "0" && copper.attr("data-legal") === "true" && !played.copperOn.has(turn)) {
      return {
        say: `turn ${String(turn)}: queue a Copper`,
        act: () => {
          if (!queues()) return;
          copper.trigger("click");
          played.copperOn.add(turn);
        },
      };
    }
    if (strip.attr("data-count") !== "1" || played.queuedOn.has(turn)) return null;
    return {
      say: `turn ${String(turn)}: queue End turn`,
      act: () => {
        if (!queues()) return;
        endTurn.trigger("click");
        played.queuedOn.add(turn);
      },
    };
  }
  // Its own turn: the queue's, until it is done.
  if (played.queuedOn.has(turn - 1) || strip.attr("data-state") === "running") return null;
  const prompt = $body.find(PROMPT);
  if (prompt.length > 0) throw new Error(`turn ${String(turn)}: a question (${prompt.attr("data-prompt-kind") ?? ""}) this seed never asks`);
  if (endTurn.attr("data-turn-state") !== "ready" && endTurn.attr("data-turn-state") !== "waiting") return null;
  // Pressed already: the AI's worker has yet to answer it, or End turn asks to be pressed again.
  if (played.byHand.has(turn) && (played.confirmed.has(turn) || endTurn.attr("data-confirm") !== "armed")) return null;
  const buys = $body.find(ts(jlardsTestid.buys("you"))).text();
  const offered = $body.find(`[data-testid^="${jlardsTestid.pile("")}"][data-legal="true"]`).not(COPPER_PILE);
  if (played.boughtWith === null && offered.length > 0) {
    return {
      say: `turn ${String(turn)}: buy ${offered.attr("data-testid") ?? ""}`,
      act: () => {
        offered.first().trigger("click");
        played.boughtWith = buys;
      },
    };
  }
  // The worker has yet to answer the purchase, which spends the Buy.
  if (played.byHand.size === 0 && played.boughtWith === buys) return null;
  return {
    say: `turn ${String(turn)}: End turn`,
    act: () => {
      endTurn.trigger("click");
      (played.byHand.has(turn) ? played.confirmed : played.byHand).add(turn);
    },
  };
}

/** Steps until the game is over. */
function playOut(played: Played, left: number): void {
  expect(left, "the game ends within its steps").to.be.greaterThan(0);
  let step: Step = null;
  cy.get("body", { timeout: timeouts.game, log: false })
    .should(($body) => {
      step = stepOn($body, played);
      expect(step, "something to do, or a result").to.not.eq(null);
    })
    .then(() => {
      if (step === null || step === "over") return;
      cy.log(step.say);
      step.act();
      playOut(played, left - 1);
    });
}

/** The log cut wherever the other seat's actions begin: a player's turn each, and nothing of the other's in it. */
function turnsOf(log: readonly Action[]): Action[][] {
  const turns: Action[][] = [];
  for (const action of log) {
    if (turns.at(-1)?.at(-1)?.playerId === action.playerId) turns.at(-1)?.push(action);
    else turns.push([action]);
  }
  return turns;
}

describe("73 Jlore Jlards against the AI", () => {
  it("JJ9 a whole game: both sides buy, the queue plays whole turns, and the log folds to the same state", () => {
    const params = new URLSearchParams({ seed: SEED, difficulty: "easy", seat: HUMAN });
    cy.visit(`/jlards/practice?${params.toString()}`, { onBeforeLoad: preferReducedMotion });
    cy.get(ts(gameTestid.board), { timeout: BOOT_TIMEOUT }).should("be.visible");
    cy.get(ts(jlardsTestid.shop), { timeout: timeouts.view }).should("be.visible");

    const played: Played = { copperOn: new Set(), queuedOn: new Set(), byHand: new Set(), confirmed: new Set(), boughtWith: null };
    playOut(played, STEPS);
    cy.get(ts(gameTestid.result)).should("be.visible");
    cy.get(ts(ACTION_ERROR)).should("not.exist");

    cy.window()
      .then((win) => {
        const handle = (win as unknown as PracticeWindow).__jackiohPractice;
        if (handle === undefined) throw new Error("no window.__jackiohPractice: this is not an e2e build");
        return cy.wrap<Promise<Debug>, Debug>(handle.snapshot());
      })
      .then((debug) => {
        const buys = (player: string): Action[] => debug.log.filter((action) => action.type === "buy" && action.playerId === player);
        expect(debug.log.some(({ type }) => type === "concede"), "the game ended by itself").to.eq(false);
        expect(buys(HUMAN), "the human's purchases").to.have.length.greaterThan(QUEUED_TURNS);
        expect(buys(AI), "the AI's purchases").to.not.have.length(0);

        expect(played.queuedOn.size, "turns the spec queued to their end").to.be.at.least(QUEUED_TURNS);
        // The spec buys a Copper by queuing it and no other way, so a turn that bought one is the queue's.
        const isCopper = (action: Action): boolean => action.type === "buy" && action.pile === COPPER;
        const queued = turnsOf(debug.log).filter((turn) => turn[0]?.playerId === HUMAN && turn.some(isCopper) && turn.at(-1)?.type === "endTurn");
        expect(queued.length, "whole turns the queue played").to.be.at.least(QUEUED_TURNS);
        for (const turn of queued) {
          expect(turn.map(({ type }) => type), "the two moves queued and nothing else").to.deep.eq(["buy", "endTurn"]);
        }

        const { seed, decks, log, state, dealt, jlards } = debug;
        cy.task<{ replayHash: string; browserHash: string; errors: unknown[] }>(
          "replayHash",
          { label: "73-jlards-practice", seed, decks, log, state, dealt, jlards },
          { timeout: timeouts.task },
        ).then((folded) => {
          expect(folded.errors, "the fold refuses nothing").to.deep.eq([]);
          expect(folded.replayHash, "the log folds to the page's own state").to.eq(folded.browserHash);
        });
      });
  });

  describe("by touch", () => {
    afterEach(() => {
      emulateTouch(false);
    });

    it("JJ9 a finger queues a purchase and End turn on a phone, takes one back, and both run", () => {
      cy.viewport(PHONE.width, PHONE.height);
      emulateTouch(true);
      cy.visit(DEV_TABLE, { onBeforeLoad: preferReducedMotion });
      const handOver = (): void => tap(ts(gameTestid.seatSwitch));
      const tap = (selector: string): void => {
        cy.get(selector, { timeout: BOOT_TIMEOUT }).should("be.visible").and("not.be.disabled");
        cy.settled();
        tapFinger(selector);
      };

      cy.get(ts(gameTestid.board), { timeout: BOOT_TIMEOUT }).should("have.attr", "data-active", "you");
      // Seat two's turn, seen from seat one.
      handOver();
      cy.get(ts(gameTestid.board)).should("have.attr", "data-active", "opponent");
      expectQueuing(0);

      tap(ts(jlardsTestid.toggle));
      tap(COPPER_PILE);
      tap(ts(jlardsTestid.close));
      expectQueuing(1);
      tap(END_TURN);
      expectQueuing(2);
      tap(ts(jlardsTestid.premove(2)));
      expectQueuing(1);
      tap(END_TURN);
      expectQueuing(2);
      cy.get(ts(gameTestid.board)).invoke("attr", "data-turn").then((turn) => {
        // The other seat ends its turn, and the phone comes back.
        handOver();
        cy.get(ts(gameTestid.board)).should("have.attr", "data-active", "you");
        endTurnHere();
        handOver();
        cy.get(ts(gameTestid.board), { timeout: timeouts.settle }).should("have.attr", "data-turn", String(Number(turn) + 2));
        cy.get(ts(gameTestid.board)).should("have.attr", "data-active", "opponent");
        expectQueuing(0);
      });

      /** End turn, and once more where it asks. */
      function endTurnHere(): void {
        tap(END_TURN);
        cy.get("body").then(($body) => {
          if ($body.find(ts(gameTestid.board)).attr("data-active") === "you") tap(END_TURN);
        });
        cy.get(ts(gameTestid.board)).should("have.attr", "data-active", "opponent");
      }
    });
  });
});
