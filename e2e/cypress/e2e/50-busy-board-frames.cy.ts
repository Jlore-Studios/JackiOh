// Spec 50, the busy-board frame probe (#3605; SPEC §2.4's caps, §3–§4's combat, §6's keywords; BUILD M5-T3, M5-T4)
// over `support/busyBoard.ts`'s shared worst case. Idle samples the untouched board with the pointer over a minion;
// combat samples a scripted turn of two attacks and a spell through FxLayer; input (#8397) times each of a run of the
// board's legal moves from its dispatch to the frame after it, the wait a click is answered in. The last `it` proves the gate bites:
// an injected busy loop must fail the p95 budget, and (R5390000) the effects director must have shed to its first
// stage, as the page root's `data-fx-shed` shows.
//
// Headless approximations: the hover is dispatched mouse events, and `document.getAnimations()` is reported, never
// judged. Only each phase's p95 and long-task count are, with 5× headroom for shared runners. Daily super run only.
// #8397: the input phase dispatches through `window.__jackioh` rather than clicks, so Cypress's own command time is not
// counted: it measures the engine's reduce, React's commit and the frame after, not the browser's event delivery.

import { SHED_LOOPS } from "../../../apps/web/src/fx/shed.ts";
import {
  FRAME_P95_BUDGET_IDLE_MS,
  FRAME_PROBE_COMBAT_SECONDS,
  FRAME_PROBE_IDLE_SECONDS,
  FRAME_PROBE_LOOP_SECONDS,
  FRAME_PROBE_SHED_WAIT_SECONDS,
} from "../../../apps/web/src/perf/frameBudgets.ts";
import type { PhaseReport, ProbeReport } from "../../../apps/web/src/perf/frameStats.ts";
import {
  BUSY_BOARD_COMBAT_SPELL_DEF_IDS,
  BUSY_BOARD_SEED,
  BUSY_BOARD_TARGETED_SPELLS,
  busyBoardNameOf,
  setupBusyBoard,
} from "../../support/busyBoard.ts";
import {
  COMBAT_BUDGET,
  IDLE_BUDGET,
  INPUT_BUDGET,
  formatProbeReport,
  hideCommandLog,
  hoverBoardMinion,
  probeInputs,
  reportPhase,
  startProbe,
  waitForShedStage,
  type FrameSample,
} from "../../support/frameProbe.ts";
import { PROMPT, cardId, ts } from "../../support/testids.ts";

const PROBE_JSON = ["1", "true"].includes(String(Cypress.expose("probeJson") ?? ""));

/** The sampling promises outlast `defaultCommandTimeout` (idle 5 s, combat 8 s). */
const PROBE_TIMEOUT_MS = 120_000;

/**
 * #3712: the client's audio requests (the voice prefetch's above all, audio/engine.ts `schedulePrefetch`) are kept
 * out of the Command Log, whose re-renders the idle window counted as the board's long tasks. They still reach the
 * server.
 */
const AUDIO_REQUESTS = "**/audio/**";

function logReport(report: ProbeReport): void {
  cy.task("log", PROBE_JSON ? JSON.stringify(report) : formatProbeReport(report));
}

function expectPass(report: PhaseReport): void {
  expect(report.verdict.ok, report.verdict.failedBy ?? `${report.name} over budget`).to.eq(true);
}

describe("Spec 50 — busy-board frame probe (issue #3605)", () => {
  // Before each: a failed attempt's screenshot may bring the log back.
  beforeEach(() => {
    hideCommandLog();
    cy.intercept({ url: AUDIO_REQUESTS }, { log: false });
  });

  it("idle: the untouched worst-case board holds its p95 and long-task budgets", () => {
    setupBusyBoard();
    cy.unitIds("p1").then((units) => {
      const first = units[0];
      if (first === undefined) throw new Error("idle: p1 holds no board minion to hover");
      cy.window({ log: false }).then((win) => {
        hoverBoardMinion(win, ts(cardId(first)));
      });
    });
    cy.window({ log: false })
      .then({ timeout: PROBE_TIMEOUT_MS }, (win) =>
        startProbe(win, FRAME_PROBE_IDLE_SECONDS).done(),
      )
      .then((sample: FrameSample) => {
        const report = reportPhase("idle", sample, IDLE_BUDGET);
        logReport({ seed: BUSY_BOARD_SEED, phases: [report], idleAnimations: sample.runningAnimations });
        // The verdict throw runs as its own command so the numbers above print first:
        // a throw inside this callback would skip the queued `log` task.
        cy.then(() => expectPass(report));
      });
  });

  it("combat: two attacks and a spell through the effects layer hold their budgets", () => {
    setupBusyBoard();
    let collect: (() => Promise<FrameSample>) | null = null;
    cy.window({ log: false }).then((win) => {
      collect = startProbe(win, FRAME_PROBE_COMBAT_SECONDS).done;
    });
    // The only legal attack target is the lane-5 Taunt wall: the lane-1 Megabase has Can't Defend and Immune to
    // Spells. Paragon mk2 pops the wall's Divine Shield, Coda Aeterna survives the strike back, and the wall dies and
    // Reborns while Pocket Peptides answers on its own, so no prompt opens mid-window and no other trap triggers.
    cy.unitIds("p1").then((attackers) => {
      const charger = attackers[2];
      const second = attackers[1];
      if (charger === undefined || second === undefined) throw new Error("combat: p1 lacks attackers");
      cy.unitIds("p2").then((defenders) => {
        const wall = defenders[4];
        if (wall === undefined) throw new Error("combat: p2 holds no wall to hit");
        cy.attack(charger, { card: wall });
        cy.unitIds("p2").then((rest) => {
          const still = rest[4];
          if (still === undefined) throw new Error("combat: p2 holds no wall to hit");
          cy.attack(second, { card: still });
        });
      });
    });
    // The first preference spell in hand, through the play picker as any player casts it;
    // a targeted one declares the opposing hero, which outlives the window while no set
    // trap answers a spell on the hero.
    cy.gameState().then((state) => {
      const hand = (state.players.p1 as { hand?: { id: string; defId: string }[] }).hand ?? [];
      const pick = BUSY_BOARD_COMBAT_SPELL_DEF_IDS.find((defId) =>
        hand.some((card) => card.defId === defId),
      );
      if (pick === undefined) throw new Error("combat: p1 holds no combat spell");
      return pick;
    }).then((defId: string) => {
      cy.handCardByName(busyBoardNameOf(defId)).then((instanceId) => {
        if (BUSY_BOARD_TARGETED_SPELLS.includes(defId)) {
          cy.playCard(instanceId, { answers: [{ kind: "target", hero: "opponent" }] });
        } else {
          cy.playCard(instanceId);
        }
      });
      cy.get(PROMPT).should("not.exist");
    });
    cy.then({ timeout: PROBE_TIMEOUT_MS }, () => {
      if (collect === null) throw new Error("combat: the probe never started");
      return collect();
    }).then((sample: FrameSample) => {
      const report = reportPhase("combat", sample, COMBAT_BUDGET);
      logReport({ seed: BUSY_BOARD_SEED, phases: [report], idleAnimations: null });
      // The verdict throw runs as its own command so the numbers above print first:
      // a throw inside this callback would skip the queued `log` task.
      cy.then(() => expectPass(report));
    });
  });

  it("input: the busy board answers each of a run of moves within its p95 and long-task budgets (#8397)", () => {
    setupBusyBoard();
    cy.jackioh().then((handle) => {
      cy.window({ log: false })
        .then({ timeout: PROBE_TIMEOUT_MS }, (win) => probeInputs(win, handle))
        .then((sample: FrameSample) => {
          const report = reportPhase("input", sample, INPUT_BUDGET);
          logReport({ seed: BUSY_BOARD_SEED, phases: [report], idleAnimations: null });
          // The verdict throw runs as its own command so the numbers above print first.
          cy.then(() => expectPass(report));
        });
    });
    cy.replayCheck("50-busy-board-frames");
  });

  it("expensive loop: a deliberately busy board fails the p95 budget, naming it", () => {
    setupBusyBoard();
    cy.window({ log: false })
      .then({ timeout: PROBE_TIMEOUT_MS }, (win) => {
        // Blocks longer than the idle p95 budget every tick: the p95 must land over budget and
        // say which constant it crossed. Long tasks trip too, but the p95 names the failure.
        const blockMs = FRAME_P95_BUDGET_IDLE_MS + 60;
        const interval = win.setInterval(() => {
          const start = win.performance.now();
          while (win.performance.now() - start < blockMs) {
            // Spin: the injected load is the busy-wait itself.
          }
        }, 120);
        // R5390000: the load stays on after the window, until the director's steady-state windows have shed it a stage.
        return startProbe(win, FRAME_PROBE_LOOP_SECONDS)
          .done()
          .then((sample) =>
            waitForShedStage(win, SHED_LOOPS, FRAME_PROBE_SHED_WAIT_SECONDS).then((stage) => ({ sample, stage })),
          )
          .finally(() => {
            win.clearInterval(interval);
          });
      })
      .then(({ sample, stage }: { sample: FrameSample; stage: number }) => {
        const report = reportPhase("idle+loop", sample, IDLE_BUDGET);
        expect(report.verdict.ok, "the injected loop trips the p95 budget").to.eq(false);
        expect(report.verdict.failedBy ?? "").to.contain("FRAME_P95_BUDGET_IDLE_MS");
        expect(stage, "the director shed the looping decorations under the load (SHED_LOOPS or deeper)").to.be.at.least(SHED_LOOPS);
      });
  });
});
