// The busy-board frame probe's numbers (issue #3605; §2.4's lane, backrow and hand caps, §4's combat), and nothing else. Rule 9: every number
// the probe judges or times by is named here, so the budgets' headroom for CI's shared runners is one place to change.

export const FRAME_EXPECTED_FPS = 60;

/**
 * A frame counts as dropped when it lasts longer than one expected frame times this factor
 * (issue #3605: the probe's dropped-frame share).
 */
export const FRAME_DROPPED_FACTOR = 1.5;

/** Issue #3605: seconds of requestAnimationFrame deltas the idle phase samples. */
export const FRAME_PROBE_IDLE_SECONDS = 5;

/** Issue #3605: seconds the combat phase samples while a scripted turn plays out. */
export const FRAME_PROBE_COMBAT_SECONDS = 8;

/** #8397: inputs the input phase times (`probeInputs` in e2e/support/frameProbe.ts). */
export const FRAME_PROBE_INPUT_ACTIONS = 24;

/** #8397: milliseconds between two timed inputs. */
export const FRAME_PROBE_INPUT_GAP_MS = 400;

/** Issue #3605: seconds sampled with a deliberately expensive loop injected. */
export const FRAME_PROBE_LOOP_SECONDS = 3;

/** The recipe's headroom (`crates/tools/src/perf.rs` header; `budgetByRecipe` in frameStats.ts, held by frameStats.test.ts). */
export const FRAME_BUDGET_HEADROOM = 5;

export type FrameProbeRuns = { readonly p95Ms: readonly number[]; readonly longTasks: readonly number[] };

/**
 * #8397: the runs the budgets below are set from: 2026-12-19, `pnpm --dir e2e probe:frames --json` three times on the bot's machine (4 cores,
 * as GitHub's standard runners have). `main` that day: idle p95 33.3 ms, combat 83.3, input 167.7 to 184.5; the old budgets (1800 and 2900
 * ms, 5 and 200 tasks) came from the 2026-11-10 runs (idle p95 to 350.0, combat to 566.7, 39 tasks) and hid a lag twenty times the board's.
 */
export const FRAME_PROBE_RUNS: Readonly<Record<"idle" | "combat" | "input", FrameProbeRuns>> = {
  idle: { p95Ms: [33.3, 33.3, 33.4], longTasks: [1, 1, 1] },
  combat: { p95Ms: [83.3, 66.7, 83.3], longTasks: [13, 14, 12] },
  input: { p95Ms: [183.1, 171.4, 166.8], longTasks: [26, 26, 28] },
};

/** Issue #3605: the idle board's 95th-percentile frame time, in milliseconds, by the recipe (#8397). */
export const FRAME_P95_BUDGET_IDLE_MS = 170;

/** Issue #3605: the combat phase's 95th-percentile frame time, in milliseconds. Same recipe. */
export const FRAME_P95_BUDGET_COMBAT_MS = 420;

/** Issue #3605: long tasks (`PerformanceObserver "longtask"`) the idle phase may hold. Same recipe. */
export const FRAME_LONG_TASK_BUDGET_IDLE = 5;

/** Issue #3605: long tasks the combat phase may hold. Same recipe. */
export const FRAME_LONG_TASK_BUDGET_COMBAT = 70;

/** #8397: the input phase's 95th-percentile dispatch-to-next-frame wait, in milliseconds. Same recipe. */
export const FRAME_P95_BUDGET_INPUT_MS = 920;

/** #8397: long tasks the input phase may hold. Same recipe. */
export const FRAME_LONG_TASK_BUDGET_INPUT = 140;

/**
 * R5390000: how long the loop phase waits, in seconds, for the effects director to reach its loops stage (SHED_LOOPS) under the injected load.
 * A blocked page trips a steady window on its second frame, about 4 s in (FX_STEADY_INTERVAL_MS is 3 s), so 20 s leaves slack on a slow runner.
 */
export const FRAME_PROBE_SHED_WAIT_SECONDS = 20;
