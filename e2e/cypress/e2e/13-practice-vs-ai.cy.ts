// Spec 13 (V19): practice against the AI without a server (SPEC §9.9, R187; B40).
// It observes R265 mulligan thinking, R745 log retention, R181/R180 handicaps, R668 reload, and R765 save/leave.
// BUILD M8 uses deterministic seeds, retried testids, and no `cy.wait(ms)`; recorder history and reduced motion make BUILD M5-T4 AI turns observable.

import { AI_DIFFICULTY } from "../../../apps/web/src/wire/engineConfig.ts";
import { preferReducedMotion, seedFor, timeouts } from "../../support/config.ts";
import {
  ACTION_ERROR,
  GAME,
  PRACTICE_RESUME,
  PRACTICE_RESUME_BANNER,
  PROMPT,
  REPLAY_BACK,
  cardId,
  handCountId,
  manaId,
  practiceDifficultyId,
  promptOf,
  ts,
  zoneId,
} from "../../support/testids.ts";
import { expectLastTurnGif, spyOnDownloads, stepForwardAndBack } from "../../support/replays.ts";
import type { Action, Lane, PlayerId } from "../../support/types.ts";
import { keepWholeHand, reachHumanTurn, settledThroughAiTurn } from "../../support/practice.ts";
import { expectReplayBackIsBarPill } from "../../support/topBar.ts";
import { practiceTestid } from "../../../apps/web/src/practice/testids.ts";
import { testid as gameTestid } from "../../../apps/web/src/game/contract.ts";
import { LOG_ROW_ESTIMATE_PX } from "../../../apps/web/src/game/config.ts";
import { COUNTRY_PATH } from "../../../apps/web/src/net/countryPath.ts";

/** The seed the replay, reload and save games below derive theirs from (`${SEED}:replay`, …). */
const SEED = seedFor("13-practice-t");

/** `SEED`'s Easy deal (R635's cost buckets) kills the passive human on turn 7, so this game has its own. */
const EASY_SEED = seedFor("13-practice-z");

/** The Hard seed yields an observable first AI turn. */
const HARD_SEED = `${seedFor("13-practice")}:hard`;

/** Few human turns: the passive human must outlive any AI a training lane promotes (R745: `Log.test.tsx`). */
const HUMAN_TURNS = 1;

/** All a visitor's Play page asks: their country (R9600000), whether guest play is on (R10420004) and which modes are open. */
const MENU_PATHS = [COUNTRY_PATH, "/api/device-accounts", "/api/battlegrounds/constants", "/api/jlards/constants"];

/** The worker loads engine, card scripts, and AI before its first answer. */
const BOOT_TIMEOUT = 60_000;

type Difficulty = "easy" | "medium" | "hard";

// Page dev handle.

/** Structural subset of `PracticeDebug`. */
type PracticeDebugLike = {
  seed: string;
  decks: [string[], string[]];
  handicaps: Partial<Record<PlayerId, unknown>>;
  log: Action[];
  state: unknown;
  hash: string;
  difficulty: Difficulty;
  humanSeat: PlayerId;
  /** R433: dealt seats for the random deck. */
  dealt?: PlayerId[];
};

type PracticeHandleLike = {
  snapshot(): Promise<PracticeDebugLike>;
  readonly aiSeat: PlayerId | null;
  readonly thinking: boolean;
};

// Recorder.

type Sample = {
  thinking: boolean;
  turn: string | null;
  active: string | null;
  phase: string | null;
  opponentMax: string | null;
  opponentHand: string | null;
  opponentUnits: number;
  prompt: string | null;
  /** R265: the human picker reports the AI mulligan with `data-ready`. */
  opponentReady: string | null;
};

type Recorder = { samples: Sample[]; sockets: number };

type PracticeWindow = { __jackiohPractice?: PracticeHandleLike; __practiceRecorder?: Recorder };

const ANY_CARD = `[data-testid^="${cardId("")}"]`;

const LANES: readonly Lane[] = [1, 2, 3, 4, 5];

/**
 * #4614: the log mounts only the rows near its view, so this reads it a screen at a time from the top,
 * each mounted row once (by `data-log-key`), until `done` holds of the lines met or the log's end is
 * reached; it yields `lines`, each `data-event`'s lines joined. A game whose first turns fill more than a screen
 * and the overscan still has them read.
 */
function readLogUntil(
  done: (lines: (event: string) => string) => boolean,
): Cypress.Chainable<{ lines: (event: string) => string }> {
  const met = new Map<string, { event: string; text: string }>();
  const lines = (event: string): string =>
    [...met.values()]
      .filter((line) => line.event === event)
      .map((line) => line.text)
      .join("\n");
  const visit = (top: number): void => {
    cy.get(ts(gameTestid.log)).then(($log) => {
      $log.scrollTop(top);
    });
    cy.get(ts(gameTestid.log)).should(($log) => {
      const list = $log[0] as HTMLElement;
      // #10362: a line that lands before the page hears of the scroll puts the log back on its end, and the
      // read would start there. Scroll again, and let the next try look.
      const past = list.scrollTop - top;
      if (past > LOG_ROW_ESTIMATE_PX) list.scrollTop = top;
      expect(past, `how far past ${String(top)} px the log stands`).to.be.at.most(LOG_ROW_ESTIMATE_PX);
      const view = list.getBoundingClientRect();
      // The list's padding and a turn's divider may meet the view's top, but no unmounted head may: a
      // row must reach to within one estimated row of it, or a window not yet moved there is read
      // (#7619: a deal whose first turns the stale window left out).
      const rows = $log
        .find("li[data-log-key]")
        .toArray()
        .map((row) => row.getBoundingClientRect());
      expect(
        rows.some((row) => row.bottom > view.top && row.top <= view.top + LOG_ROW_ESTIMATE_PX),
        `the rows at ${String(top)} px are mounted`,
      ).to.eq(true);
    });
    cy.get(ts(gameTestid.log)).then(($log) => {
      $log.find(".log-line").each((_index, row) => {
        met.set(row.dataset.logKey ?? row.textContent ?? "", {
          event: row.dataset.event ?? "",
          text: row.textContent ?? "",
        });
      });
      const element = $log[0] as HTMLElement;
      // From where the list stands, which a window's spacers may have moved off `top`.
      const next = element.scrollTop + element.clientHeight;
      if (!done(lines) && next < element.scrollHeight) visit(next);
    });
  };
  visit(0);
  return cy.then(() => ({ lines }));
}

function opponentUnitCount(doc: Document): number {
  return LANES.reduce(
    (count, lane) => count + (doc.querySelector(ts(zoneId("opponent", "units", lane)))?.querySelectorAll(ANY_CARD).length ?? 0),
    0,
  );
}

function sampleOf(doc: Document): Sample {
  const board = doc.querySelector(ts(gameTestid.board));
  return {
    thinking: doc.querySelector(ts(practiceTestid.thinking)) !== null,
    turn: board?.getAttribute("data-turn") ?? null,
    active: board?.getAttribute("data-active") ?? null,
    phase: board?.getAttribute("data-phase") ?? null,
    opponentMax: doc.querySelector(ts(manaId("opponent")))?.getAttribute("data-max") ?? null,
    opponentHand: doc.querySelector(ts(handCountId("opponent")))?.textContent?.trim() ?? null,
    opponentUnits: opponentUnitCount(doc),
    prompt: doc.querySelector(PROMPT)?.getAttribute("data-prompt-kind") ?? null,
    opponentReady: doc.querySelector(ts(gameTestid.mulliganOpponentStatus))?.getAttribute("data-ready") ?? null,
  };
}

/** Record page states and WebSockets from `onBeforeLoad`. */
function installRecorder(win: Cypress.AUTWindow): void {
  const recorder: Recorder = { samples: [], sockets: 0 };
  (win as unknown as PracticeWindow).__practiceRecorder = recorder;

  const RealSocket = win.WebSocket;
  win.WebSocket = new Proxy(RealSocket, {
    construct(target, args: unknown[]) {
      recorder.sockets += 1;
      return Reflect.construct(target, args) as object;
    },
  });

  const record = (): void => {
    const next = sampleOf(win.document);
    const last = recorder.samples.at(-1);
    if (last === undefined || JSON.stringify(last) !== JSON.stringify(next)) recorder.samples.push(next);
  };
  new win.MutationObserver(record).observe(win.document, {
    subtree: true,
    childList: true,
    attributes: true,
    characterData: true,
  });
}

function recorder(): Cypress.Chainable<Recorder> {
  return cy.window({ log: false }).then((win) => {
    const found = (win as unknown as PracticeWindow).__practiceRecorder;
    expect(found, "the recorder installed in onBeforeLoad").to.not.eq(undefined);
    return found as Recorder;
  });
}

function practiceHandle(): Cypress.Chainable<PracticeHandleLike> {
  return cy
    .window({ timeout: timeouts.view })
    .should((win) => {
      expect((win as unknown as PracticeWindow).__jackiohPractice, "window.__jackiohPractice (dev builds)").to.not.eq(
        undefined,
      );
    })
    .then((win) => (win as unknown as PracticeWindow).__jackiohPractice as PracticeHandleLike);
}

// Drive the page.

function practiceUrl(seed: string, difficulty: Difficulty, seat: PlayerId): string {
  // Issue #1113: seeded games deal the AI from the frozen fixture pool, so a shadow-ban change re-deals none.
  const params = new URLSearchParams({ seed, difficulty, deck: "random", seat, pace: "fast", aipool: "fixture" });
  return `/practice?${params.toString()}`;
}

type VisitOptions = { reducedMotion?: boolean; downloads?: boolean; onLeave?: () => void };

/** `onLeave` runs once the page before is gone and can ask nothing more. */
function visitPractice(url: string, options: VisitOptions = {}): void {
  cy.visit(url, {
    onBeforeLoad(win) {
      options.onLeave?.();
      installRecorder(win);
      if (options.reducedMotion === true) preferReducedMotion(win);
      if (options.downloads === true) spyOnDownloads(win);
    },
  });
}

function opponentSide(): Cypress.Chainable<string> {
  return cy.document({ log: false }).then((doc) => {
    const sample = sampleOf(doc);
    return JSON.stringify({ max: sample.opponentMax, hand: sample.opponentHand, units: sample.opponentUnits });
  });
}

function endHumanTurns(remaining: number): void {
  if (remaining === 0) return;
  reachHumanTurn();
  cy.get(ts(ACTION_ERROR)).should("not.exist");
  cy.get(ts(gameTestid.endTurn)).should("not.be.disabled").click();
  settledThroughAiTurn();
  cy.get(ts(ACTION_ERROR)).should("not.exist");
  endHumanTurns(remaining - 1);
}

// No server.

let apiRequests: string[] = [];

beforeEach(() => {
  apiRequests = [];
  cy.intercept({ url: "**/api/**" }, (request) => {
    apiRequests.push(new URL(request.url).pathname);
  });
});

function expectNoServer(): void {
  cy.then(() => {
    expect(apiRequests, "requests to /api").to.deep.eq([]);
  });
  recorder().then((recorded) => {
    expect(recorded.sockets, "WebSockets opened").to.eq(0);
  });
}

// Spec.

describe("13 — practice against the AI, with no account and no server (§9.9, B40)", () => {
  it("B40 anonymous /practice shows setup", () => {
    visitPractice("/practice");

    cy.get(ts(practiceTestid.setup), { timeout: BOOT_TIMEOUT }).should("be.visible");
    for (const difficulty of ["easy", "medium", "hard"] as const) {
      cy.get(ts(practiceDifficultyId(difficulty))).should("have.attr", "type", "radio");
    }
    cy.get(ts(practiceDifficultyId("easy"))).should("be.checked");
    cy.get(ts(practiceTestid.deck)).should(($select) => {
      const values = Array.from(($select[0] as HTMLSelectElement).options).map((option) => option.value);
      expect(values, "a random deck is always offered").to.include("random");
      expect(values.filter((value) => value.startsWith("saved:")), "no saved decks without an account").to.deep.eq([]);
    });
    cy.get(ts(practiceTestid.start)).should("be.visible");
    cy.get(ts(practiceTestid.hud)).should("not.exist");
    cy.get(ts(practiceTestid.error)).should("not.exist");

    expectNoServer();
  });

  it("B40 an Easy game seated p2: the AI thinks and plays, human turns end cleanly, the log replays, and a concede is a Loss", () => {
    visitPractice(practiceUrl(EASY_SEED, "easy", "p2"));

    // No HUD above the board: the enemy hero's seat names the AI and the difficulty.
    cy.get(ts(GAME), { timeout: BOOT_TIMEOUT }).should("have.attr", "data-viewer", "p2");
    cy.get(ts("hero-opponent")).should("contain.text", "AI · Easy");
    cy.get(ts("hero-you")).should("contain.text", "You");
    cy.get(ts(practiceTestid.hud)).should("not.exist");
    cy.get(ts(practiceTestid.setup)).should("not.exist");

    cy.get(promptOf("mulligan"), { timeout: BOOT_TIMEOUT }).should("be.visible");
    cy.get(promptOf("mulligan"))
      .find(ts(gameTestid.mulliganOpponentReady), { timeout: timeouts.view })
      .should("be.visible");
    recorder().then((recorded) => {
      const firstPrompt = recorded.samples.findIndex((sample) => sample.prompt === "mulligan");
      expect(firstPrompt, "the human's mulligan was drawn").to.be.greaterThan(-1);
      const aiReady = recorded.samples.findIndex(
        (sample) => sample.prompt === "mulligan" && sample.opponentReady === "true",
      );
      expect(aiReady, "the AI answered its mulligan while the human's picker was open (R265)").to.be.greaterThan(-1);
      expect(
        recorded.samples.slice(0, aiReady).some((sample) => sample.thinking),
        "practice-thinking showed while the AI mulliganed",
      ).to.eq(true);
    });

    opponentSide().then((beforeTheAiTurn) => {
      keepWholeHand(BOOT_TIMEOUT);
      reachHumanTurn();
      cy.get(ts(ACTION_ERROR)).should("not.exist");
      opponentSide().then((afterTheAiTurn) => {
        expect(afterTheAiTurn, "the AI's first turn changed its mana, hand or board").to.not.eq(beforeTheAiTurn);
      });
    });

    let firstEnded = "";
    reachHumanTurn();
    cy.get(ts(gameTestid.board))
      .invoke("attr", "data-turn")
      .then((turn) => {
        firstEnded = String(turn);
      });

    endHumanTurns(HUMAN_TURNS);

    recorder().then((recorded) => {
      let lastMulligan = -1;
      recorded.samples.forEach((sample, index) => {
        if (sample.prompt === "mulligan") lastMulligan = index;
      });
      expect(
        recorded.samples.slice(lastMulligan + 1).some((sample) => sample.thinking),
        "practice-thinking showed while the AI played its turns",
      ).to.eq(true);
    });

    // R745: the log retains early turns. #4614: the log mounts only the rows near the
    // viewport, so `readLogUntil` reads it from the top a screen at a time (as the almanac's
    // pool scrolls through, spec 33); the assertions themselves are unchanged. #5491: each
    // screen's read waits for its rows, so a view the log draws a render late (#3633) cannot
    // leave the read on the log's end.
    reachHumanTurn();
    readLogUntil(
      (lines) =>
        lines("turnEnded").includes(`You ended turn ${firstEnded} with`) &&
        lines("turnStarted").includes("Turn 1: Opponent"),
    ).then(({ lines }) => {
      expect(lines("turnEnded"), "the log keeps the human's first turn end").to.contain(`You ended turn ${firstEnded} with`);
      expect(lines("turnStarted"), "the log keeps the AI's first turn").to.contain("Turn 1: Opponent");
    });

    // §10.8 makes the concede overlay viewer-relative.
    reachHumanTurn();
    cy.concede();
    cy.get(ts(gameTestid.result), { timeout: timeouts.view }).should("be.visible").and("contain.text", "Loss");
    cy.get(ts(practiceTestid.result), { timeout: timeouts.view })
      .should("be.visible")
      .and("have.attr", "data-outcome", "loss")
      .and("contain.text", "Defeat");
    cy.get(ts(ACTION_ERROR)).should("not.exist");

    // R187: fold the browser log and reported handicaps to its hash.
    practiceHandle()
      .then((handle) => handle.snapshot())
      .then((debug) => {
        expect(debug.seed, "the URL's seed reached the core").to.eq(EASY_SEED);
        expect(debug.difficulty).to.eq("easy");
        expect(debug.humanSeat).to.eq("p2");
        expect(debug.log.at(-1), "the game ended on the human's concede").to.include({ type: "concede", playerId: "p2" });
        expect(debug.log.some((action) => action.playerId === "p1"), "the AI acted").to.eq(true);

        cy.task<{ replayHash: string; browserHash: string; errors: unknown[] }>(
          "replayHash",
          {
            label: "13-practice",
            seed: debug.seed,
            decks: debug.decks,
            log: debug.log,
            state: debug.state,
            handicaps: debug.handicaps,
            ...(debug.dealt === undefined ? {} : { dealt: debug.dealt }),
          },
          { timeout: timeouts.task },
        ).then((result) => {
          expect(result.errors, "the recorded log replays with no rejected action").to.deep.eq([]);
          expect(result.browserHash, "hashState of the page's final state is the page's own hash").to.eq(debug.hash);
          expect(result.replayHash, "the Node fold reaches the browser's final state").to.eq(result.browserHash);
        });
      });

    expectNoServer();
  });

  it("R768000 R3218000 a conceded game opens its replay from the result dialog, steps forward and back, shares its last turn as a GIF, and leaves", () => {
    visitPractice(practiceUrl(`${SEED}:replay`, "easy", "p2"), { downloads: true });
    cy.get(ts(GAME), { timeout: BOOT_TIMEOUT }).should("be.visible");
    cy.get(ts("hero-opponent")).should("contain.text", "AI · Easy");
    reachHumanTurn();
    cy.concede();
    cy.get(ts(practiceTestid.result), { timeout: timeouts.view }).should("be.visible");

    cy.get(ts(practiceTestid.watchReplay)).click();
    // R3218000: the replay's Back is the top bar's pill, the one control of its bar.
    expectReplayBackIsBarPill(REPLAY_BACK);
    stepForwardAndBack();
    cy.get(ts(REPLAY_BACK)).click();
    cy.get(ts(practiceTestid.result)).should("be.visible");

    cy.get(ts(practiceTestid.shareLastTurn)).click();
    expectLastTurnGif();
    cy.get(ts(REPLAY_BACK)).click();
    cy.get(ts(practiceTestid.result)).should("be.visible");

    expectNoServer();
  });

  it("B40 a Hard game seated p2: the AI's first turn shows mana-opponent data-max=2", () => {
    visitPractice(practiceUrl(HARD_SEED, "hard", "p2"), { reducedMotion: true });

    cy.get(ts(GAME), { timeout: BOOT_TIMEOUT }).should("have.attr", "data-viewer", "p2");
    cy.get(ts("hero-opponent")).should("contain.text", "AI · Hard");
    keepWholeHand(BOOT_TIMEOUT);
    reachHumanTurn();

    recorder().then((recorded) => {
      const firstAiTurn = recorded.samples.find(
        (sample) => sample.turn === "1" && sample.active === "opponent" && sample.phase === "main",
      );
      expect(firstAiTurn, "the board showed the AI's first turn").to.not.eq(undefined);
      expect(firstAiTurn?.opponentMax, "Hard refreshes to min(turns + 1, 8) = 2 on its first turn (R181)").to.eq("2");
    });

    // R180 / R187: this Hard game carries its handicap through replay.
    practiceHandle()
      .then((handle) => handle.snapshot())
      .then((debug) => {
        expect(debug.difficulty).to.eq("hard");
        expect(debug.handicaps, "the AI seat's handicap reached the snapshot").to.have.property("p1");
        expect(debug.handicaps.p1, "Hard's handicap (R180)").to.deep.include({
          deckSize: AI_DIFFICULTY.hard.deckSize,
          manaBonus: 1,
          manaCap: 8,
          extraOpeningCards: 1,
          extraDrawsPerTurn: 1,
        });
        expect(debug.decks[0], `the Hard AI's ${String(AI_DIFFICULTY.hard.deckSize)}-card deck (R184)`).to.have.length(
          AI_DIFFICULTY.hard.deckSize,
        );
        expect(debug.log.some((action) => action.playerId === "p1"), "the AI acted").to.eq(true);

        cy.task<{ replayHash: string; browserHash: string; errors: unknown[] }>(
          "replayHash",
          {
            label: "13-practice-hard",
            seed: debug.seed,
            decks: debug.decks,
            log: debug.log,
            state: debug.state,
            handicaps: debug.handicaps,
            ...(debug.dealt === undefined ? {} : { dealt: debug.dealt }),
          },
          { timeout: timeouts.task },
        ).then((result) => {
          expect(result.errors, "the Hard game's log replays with no rejected action").to.deep.eq([]);
          expect(result.browserHash, "hashState of the page's state is the page's own hash").to.eq(debug.hash);
          expect(result.replayHash, "the Node fold, handicaps included, reaches the browser's state").to.eq(
            result.browserHash,
          );
        });
      });

    expectNoServer();
  });
  it("R668 a reload in the middle of a game picks it up on the same state", () => {
    visitPractice(practiceUrl(`${SEED}:reload`, "medium", "p2"), { reducedMotion: true });
    cy.get(ts(GAME), { timeout: BOOT_TIMEOUT }).should("be.visible");
    cy.get(ts("hero-opponent")).should("contain.text", "AI · Medium");
    keepWholeHand(BOOT_TIMEOUT);
    reachHumanTurn();

    practiceHandle()
      .then((handle) => handle.snapshot())
      .then((before) => {
        expect(before.log.some((action) => action.playerId === "p1"), "the AI acted").to.eq(true);

        // R668: without a new-game parameter, the worker restores its saved game.
        visitPractice("/practice?pace=fast");
        cy.get(ts(GAME), { timeout: BOOT_TIMEOUT }).should("have.attr", "data-viewer", "p2");
        cy.get(ts("hero-opponent")).should("contain.text", "AI · Medium");
        cy.get(ts(practiceTestid.setup)).should("not.exist");
        cy.get(ts(practiceTestid.error)).should("not.exist");
        reachHumanTurn();
        practiceHandle()
          .then((handle) => handle.snapshot())
          .then((after) => {
            expect(after.seed).to.eq(before.seed);
            expect(after.log, "the same log, folded back").to.deep.eq(before.log);
            expect(after.hash, "the same state").to.eq(before.hash);
          });
      });

    expectNoServer();
  });

  it("R765 Save and leave keeps the game for the menu's banner, Resume picks it up on the same state, and Leave without saving keeps nothing", () => {
    visitPractice(practiceUrl(`${SEED}:save`, "medium", "p2"), { reducedMotion: true });
    cy.get(ts(GAME), { timeout: BOOT_TIMEOUT }).should("be.visible");
    cy.get(ts("hero-opponent")).should("contain.text", "AI · Medium");
    keepWholeHand(BOOT_TIMEOUT);
    reachHumanTurn();

    practiceHandle()
      .then((handle) => handle.snapshot())
      .then((before) => {
        expect(before.log.some((action) => action.playerId === "p1"), "the AI acted").to.eq(true);

        // R7329000: New game and Menu are rows of ⋯'s menu.
        cy.openMatchMenu();
        cy.get(ts(practiceTestid.newGame)).click();
        cy.get(ts(practiceTestid.leave)).should("have.attr", "data-can-save", "true");
        cy.get(ts(practiceTestid.leaveSave)).click();
        cy.get(ts(practiceTestid.setup), { timeout: BOOT_TIMEOUT }).should("be.visible");
        cy.get(ts(PRACTICE_RESUME_BANNER)).should("have.attr", "data-difficulty", "medium");
        cy.get(ts(practiceTestid.hud)).should("not.exist");

        visitPractice("/practice?pace=fast");
        cy.get(ts(practiceTestid.setup), { timeout: BOOT_TIMEOUT }).should("be.visible");
        cy.get(ts(PRACTICE_RESUME_BANNER)).should("be.visible");
        cy.get(ts(practiceTestid.hud)).should("not.exist");

        cy.get(ts(PRACTICE_RESUME)).click();
        cy.get(ts(GAME), { timeout: BOOT_TIMEOUT }).should("have.attr", "data-viewer", "p2");
        cy.get(ts("hero-opponent")).should("contain.text", "AI · Medium");
        cy.get(ts(practiceTestid.error)).should("not.exist");
        reachHumanTurn();
        practiceHandle()
          .then((handle) => handle.snapshot())
          .then((after) => {
            expect(after.seed).to.eq(before.seed);
            expect(after.log, "the same log, folded back").to.deep.eq(before.log);
            expect(after.hash, "the same state").to.eq(before.hash);
          });
      });

    cy.openMatchMenu();
    cy.get(ts(practiceTestid.menu)).click();
    cy.get(ts(practiceTestid.leave)).should("be.visible");
    expectNoServer();
    cy.get(ts(practiceTestid.leaveConfirm)).click();
    // #4742: the main menu is the Play hub's Solo group.
    cy.location("pathname").should("eq", "/play");
    cy.location("hash").should("eq", "#solo");
    // A boot on /practice asks for the visitor's country at the first menu (R9600000).
    cy.wrap(null, { log: false }).should(() => {
      expect(apiRequests, "requests to /api from the menu").to.include(COUNTRY_PATH);
    });
    // Each of the menu's questions may wait for the answer before it, so they count until the menu is gone.
    let fromMenu: string[] = [];
    visitPractice("/practice?pace=fast", {
      onLeave() {
        fromMenu = apiRequests;
        apiRequests = [];
      },
    });
    cy.then(() => {
      expect(MENU_PATHS, "all a menu asks").to.include.members(fromMenu);
    });
    cy.get(ts(practiceTestid.setup), { timeout: BOOT_TIMEOUT }).should("be.visible");
    cy.get(ts(PRACTICE_RESUME_BANNER)).should("not.exist");
    cy.get(ts(practiceTestid.hud)).should("not.exist");

    expectNoServer();
  });
});
