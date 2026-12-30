// The busy-board frame probe's sampler (issue #3605; SPEC §2.4, §4). It runs against the
// application's window (`Cypress.AUTWindow`): requestAnimationFrame deltas for a fixed number of
// seconds, a `PerformanceObserver("longtask")` count over the same window, and the count of
// running `document.getAnimations()`. Judgement stays in `apps/web/src/perf/frameStats.ts`, so the
// spec and the unit tests share it (CLAUDE.md rule 9). #8397: the input phase times each of a run of
// the board's legal moves from its dispatch to the frame after it, the wait a click is answered in.

import { SHED_MARK } from "../../apps/web/src/fx/shed.ts";
import {
  FRAME_LONG_TASK_BUDGET_COMBAT,
  FRAME_LONG_TASK_BUDGET_IDLE,
  FRAME_LONG_TASK_BUDGET_INPUT,
  FRAME_P95_BUDGET_COMBAT_MS,
  FRAME_P95_BUDGET_IDLE_MS,
  FRAME_P95_BUDGET_INPUT_MS,
  FRAME_PROBE_INPUT_ACTIONS,
  FRAME_PROBE_INPUT_GAP_MS,
} from "../../apps/web/src/perf/frameBudgets.ts";
import type { ActionBody, JackiOhDevHandle } from "./types.ts";
import {
  judgePhase,
  summarizeFrameSamples,
  type PhaseBudget,
  type PhaseReport,
  type PhaseStats,
  type PhaseVerdict,
  type ProbeReport,
} from "../../apps/web/src/perf/frameStats.ts";

/** Issue #3605: the idle phase's budgets, naming the constants the verdict cites. */
export const IDLE_BUDGET: PhaseBudget = {
  p95BudgetMs: FRAME_P95_BUDGET_IDLE_MS,
  p95BudgetName: "FRAME_P95_BUDGET_IDLE_MS",
  longTaskBudget: FRAME_LONG_TASK_BUDGET_IDLE,
  longTaskBudgetName: "FRAME_LONG_TASK_BUDGET_IDLE",
};

/** Issue #3605: the combat phase's budgets. */
export const COMBAT_BUDGET: PhaseBudget = {
  p95BudgetMs: FRAME_P95_BUDGET_COMBAT_MS,
  p95BudgetName: "FRAME_P95_BUDGET_COMBAT_MS",
  longTaskBudget: FRAME_LONG_TASK_BUDGET_COMBAT,
  longTaskBudgetName: "FRAME_LONG_TASK_BUDGET_COMBAT",
};

/** #8397: the input phase's budgets: its samples are each action's dispatch-to-next-frame wait, not frame deltas. */
export const INPUT_BUDGET: PhaseBudget = {
  p95BudgetMs: FRAME_P95_BUDGET_INPUT_MS,
  p95BudgetName: "FRAME_P95_BUDGET_INPUT_MS",
  longTaskBudget: FRAME_LONG_TASK_BUDGET_INPUT,
  longTaskBudgetName: "FRAME_LONG_TASK_BUDGET_INPUT",
};

/**
 * #8397: the moves the input phase plays: position switches alone, never a card, an attack or a turn's end. The busy
 * board's p1 is low enough that any of those ended the game within nine moves on every try (a card's own effect, p2's
 * attacks, the start of a turn), while a switch changes only the unit switched.
 */
const INPUT_MOVES: readonly string[] = ["switchPosition"];

/** R5390000: how often `waitForShedStage` reads the page, in milliseconds. */
const SHED_POLL_MS = 250;

/** Cypress's own panel beside the page it tests: the Command Log. */
const COMMAND_LOG_PANEL = '[data-cy="reporter-panel"]';

/**
 * #10368: hide Cypress's Command Log for the rest of the spec. It draws on the page's own main thread, so the probe
 * timed it with the board; and a failed attempt's log stays open, so one idle window a task over its budget made its
 * retry ten times worse and stalled the phases after it. Throws when the panel is not found, as a Cypress that
 * renamed it would otherwise bring that back unseen.
 */
export function hideCommandLog(): void {
  const panel = window.top?.document.querySelector<HTMLElement>(COMMAND_LOG_PANEL);
  if (panel === null || panel === undefined) throw new Error(`hideCommandLog: no ${COMMAND_LOG_PANEL} in Cypress's page`);
  panel.style.display = "none";
}

/** One sampling window's raw findings. */
export type FrameSample = {
  samplesMs: number[];
  longTasks: number;
  runningAnimations: number;
};

/**
 * Start one sampling window on the application's window. The probe is passive listeners in the
 * page: `done` resolves once `seconds` elapse, so the combat phase can act through the UI while
 * the window runs (Cypress commands stay serial; the page keeps sampling underneath them).
 */
export function startProbe(win: Cypress.AUTWindow, seconds: number): { done: () => Promise<FrameSample> } {
  let longTasks = 0;
  const observer = new win.PerformanceObserver((entries) => {
    longTasks += entries.getEntries().length;
  });
  observer.observe({ entryTypes: ["longtask"] });
  const samplesMs: number[] = [];
  const deadline = win.performance.now() + seconds * 1000;
  let previous: number | null = null;
  let stopped = false;
  const tick = (now: number): void => {
    if (stopped) return;
    if (previous !== null) samplesMs.push(now - previous);
    previous = now;
    if (now < deadline) win.requestAnimationFrame(tick);
  };
  win.requestAnimationFrame(tick);
  return {
    done: () =>
      new Promise<FrameSample>((resolve) => {
        const wait = Math.max(0, deadline - win.performance.now());
        win.setTimeout(() => {
          stopped = true;
          observer.disconnect();
          const runningAnimations = win.document
            .getAnimations()
            .filter((animation) => animation.playState === "running").length;
          resolve({ samplesMs, longTasks, runningAnimations });
        }, wait);
      }),
  };
}

/** Resolves on the frame after the current task: the next animation frame's callbacks, then a task after its paint. */
function nextFrame(win: Cypress.AUTWindow): Promise<void> {
  return new Promise<void>((resolve) => {
    win.requestAnimationFrame(() => {
      win.setTimeout(resolve, 0);
    });
  });
}

/**
 * #8397: time FRAME_PROBE_INPUT_ACTIONS inputs on the hotseat, each from its start (the engine's reduce or the view of the
 * other seat, and the React commit it starts) to the frame after it, waiting FRAME_PROBE_INPUT_GAP_MS between them. An
 * input is the device seat's first listed INPUT_MOVES move, or, with none, handing the device to the other seat (the
 * hotseat's Hand over button, which redraws the whole board from the other seat's view). The fixed seed and fixture make
 * the run the same every time; the game never moves past its turn. The samples are the waits, so `reportPhase` judges
 * their p95; the long tasks are those of the whole phase.
 */
export function probeInputs(win: Cypress.AUTWindow, handle: JackiOhDevHandle): Promise<FrameSample> {
  const { legal, setSeat, view } = handle;
  if (legal === undefined || setSeat === undefined || view === undefined) {
    throw new Error("probeInputs: the hotseat handle lacks legal, setSeat or view");
  }
  let longTasks = 0;
  const observer = new win.PerformanceObserver((entries) => {
    longTasks += entries.getEntries().length;
  });
  observer.observe({ entryTypes: ["longtask"] });
  const samplesMs: number[] = [];
  const run = async (): Promise<FrameSample> => {
    while (samplesMs.length < FRAME_PROBE_INPUT_ACTIONS) {
      const result = view().result ?? null;
      if (result !== null) throw new Error(`probeInputs: the game ended after ${String(samplesMs.length)} inputs: ${JSON.stringify(result)}`);
      const seat = handle.seat;
      if (seat === undefined) throw new Error("probeInputs: the hotseat handle names no seat");
      const move = legal().find((body: ActionBody) => INPUT_MOVES.includes(body.type));
      const start = win.performance.now();
      if (move === undefined) setSeat(seat === "p1" ? "p2" : "p1");
      else handle.dispatch({ ...move, playerId: seat });
      await nextFrame(win);
      samplesMs.push(win.performance.now() - start);
      await new Promise<void>((resolve) => win.setTimeout(resolve, FRAME_PROBE_INPUT_GAP_MS));
    }
    return { samplesMs, longTasks, runningAnimations: 0 };
  };
  return run().finally(() => {
    observer.disconnect();
  });
}

/** R5390000: the effects director's shed stage, as the page root's `data-fx-shed` carries it (0 while none is set). */
export function readShedStage(win: Cypress.AUTWindow): number {
  return Number(win.document.documentElement.getAttribute(SHED_MARK) ?? 0);
}

/**
 * R5390000: resolves with the shed stage once it is at least `atLeast`, polling the page every 250 ms for up to `seconds`;
 * then with whatever stage it holds, for the spec's own expectation to judge.
 */
export function waitForShedStage(win: Cypress.AUTWindow, atLeast: number, seconds: number): Promise<number> {
  const deadline = win.performance.now() + seconds * 1000;
  return new Promise<number>((resolve) => {
    const poll = (): void => {
      const stage = readShedStage(win);
      if (stage >= atLeast || win.performance.now() >= deadline) resolve(stage);
      else win.setTimeout(poll, SHED_POLL_MS);
    };
    poll();
  });
}

/**
 * Hover the board minion matching `selector` with real mouse events. Headless Chromium has no
 * pointer, and `trigger("mouseover")` does not always engage CSS `:hover`, so the idle phase
 * approximates a hovering pointer this way rather than claiming pointer-exact costs.
 */
export function hoverBoardMinion(win: Cypress.AUTWindow, selector: string): void {
  const element = win.document.querySelector(selector);
  if (element === null) throw new Error(`hoverBoardMinion: nothing matches ${selector}`);
  const box = element.getBoundingClientRect();
  const init = {
    bubbles: true,
    composed: true,
    view: win,
    clientX: box.left + box.width / 2,
    clientY: box.top + box.height / 2,
  };
  element.dispatchEvent(new win.MouseEvent("mouseover", init));
  element.dispatchEvent(new win.MouseEvent("mousemove", init));
}

/** Wire one sampling window through the shared statistics and judgement. */
export function reportPhase(name: string, sample: FrameSample, budget: PhaseBudget): PhaseReport {
  const stats: PhaseStats = summarizeFrameSamples(sample.samplesMs);
  const verdict: PhaseVerdict = judgePhase(stats, sample.longTasks, budget);
  return { name, stats, longTasks: sample.longTasks, verdict };
}

/** One human-readable line per phase, for `cy.task("log", …)`. */
export function formatPhaseLine(report: PhaseReport): string {
  const { stats } = report;
  const verdict = report.verdict.ok ? "PASS" : `FAIL ${report.verdict.failedBy ?? ""}`;
  return (
    `[frame-probe] ${report.name}: median ${stats.median.toFixed(2)}ms, ` +
    `p95 ${stats.p95.toFixed(2)}ms, dropped ${(stats.droppedShare * 100).toFixed(1)}% ` +
    `(${stats.count} frames), long tasks ${report.longTasks} — ${verdict}`
  );
}

/** The whole probe as human-readable lines. */
export function formatProbeReport(report: ProbeReport): string {
  const lines = report.phases.map(formatPhaseLine);
  if (report.idleAnimations !== null) {
    lines.push(`[frame-probe] idle running animations: ${report.idleAnimations}`);
  }
  return lines.join("\n");
}
