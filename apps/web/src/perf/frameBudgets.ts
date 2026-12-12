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

/** Issue #3605: seconds sampled with a deliberately expensive loop injected. */
export const FRAME_PROBE_LOOP_SECONDS = 3;

/**
 * Issue #3605: the idle board's 95th-percentile frame time, in milliseconds. Set by the 5×-of-three-runs recipe (`crates/tools/src/perf.rs`
 * header): five times the largest p95 the probe measured on the bot's shared machine, rounded up to two significant figures.
 *
 * Measured 2026-11-10 (headless Chromium 156, software rendering) via `pnpm --dir e2e probe:frames`; p95 in ms, long tasks per phase:
 *   run 1: idle p95 350.0, tasks 1; combat p95 466.7, tasks 35
 *   run 2: idle p95 283.4, tasks 1; combat p95 566.7, tasks 39
 *   run 3: idle p95 300.1, tasks 1; combat p95 483.3, tasks 34
 * Largest p95: idle 350.0 -> budget 1800; combat 566.7 -> budget 2900. Largest task counts: idle 1 -> 5; combat 39 -> 200. Dropped share stays
 * 100% (every frame over the 25 ms threshold under software rendering), so only p95 and long tasks gate.
 *
 * Re-measured 2026-11-29 for #5389 (R5389000's shared loop budget, `MOTION_LOOP_MAX` = 16): the busy board's idle running animations fell from 62
 * to 36 and its idle p95 is no worse; every phase ran far under the 2026-11-10 numbers, so the budgets above are kept.
 *
 * Re-measured 2026-11-29 for #5391 (R5391000: motes drift in three animated groups, not one animation each, and the loop budget charges the groups),
 * two runs each of the branch and `main`: idle running animations hold at 36, under #3605's 54, and the idle p95 is no worse. They do not fall
 * from `main`'s 36 because the shared loop budget (R5389000) already capped the board's decorations, inferred full on this board, not counted:
 * each portrait now claims 4 of it, not 7, so more decorations run inside the same cap. The dropped share and the combat p95 vary as much
 * between two runs of `main` (7.0% and 13.2%; 50.0 and 66.6) as between the trees.
 */
export const FRAME_P95_BUDGET_IDLE_MS = 1800;

/** Issue #3605: the combat phase's 95th-percentile frame time, in milliseconds. Same recipe. */
export const FRAME_P95_BUDGET_COMBAT_MS = 2900;

/** Issue #3605: long tasks (`PerformanceObserver "longtask"`) the idle phase may hold. Same recipe. */
export const FRAME_LONG_TASK_BUDGET_IDLE = 5;

/** Issue #3605: long tasks the combat phase may hold. Same recipe. */
export const FRAME_LONG_TASK_BUDGET_COMBAT = 200;

/**
 * R5390000: how long the loop phase waits, in seconds, for the effects director to reach its loops stage (SHED_LOOPS) under the injected load.
 * A blocked page trips a steady window on its second frame, about 4 s in (FX_STEADY_INTERVAL_MS is 3 s), so 20 s leaves slack on a slow runner.
 */
export const FRAME_PROBE_SHED_WAIT_SECONDS = 20;
