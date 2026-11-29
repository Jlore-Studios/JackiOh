// The busy-board frame probe's numbers (issue #3605; SPEC §2.4's lane, backrow and hand caps,
// §4's combat), and nothing else. CLAUDE.md rule 9: every number the probe judges or times by is
// named here, so the budgets' headroom for CI's shared runners is one place to change. The
// engine's and the server's numbers stay in their crates; this file names only the client's own.

/** The frame rate a smooth board holds, in frames per second: a unit, not configuration. */
export const FRAME_EXPECTED_FPS = 60;

/**
 * A frame counts as dropped when it lasts longer than one expected frame times this factor
 * (issue #3605: the probe's dropped-frame share).
 */
export const FRAME_DROPPED_FACTOR = 1.5;

/** Issue #3605: seconds of requestAnimationFrame deltas the probe's idle phase samples. */
export const FRAME_PROBE_IDLE_SECONDS = 5;

/** Issue #3605: seconds the probe's combat phase samples while a scripted turn plays out. */
export const FRAME_PROBE_COMBAT_SECONDS = 8;

/** Issue #3605: seconds the probe samples with a deliberately expensive loop injected. */
export const FRAME_PROBE_LOOP_SECONDS = 3;

/**
 * Issue #3605: the idle board's 95th-percentile frame time, in milliseconds. Set by the
 * 5×-of-three-runs recipe (`crates/tools/src/perf.rs` header): five times the largest p95 the
 * probe measured on the bot's shared machine, rounded up to two significant figures, so CI's
 * shared runners hold it with headroom.
 *
 * Measured 2026-11-10 on the bot's shared machine (headless Chromium 156, software
 * rendering) via `pnpm --dir e2e probe:frames` (runs 1-2) and the same with `-- --json`
 * (run 3); medians/p95 in ms, long tasks per phase, idle running animations 54 every run:
 *   run 1: idle p95 250.1/350.0, tasks 1/1; combat p95 466.7/466.7, tasks 35/34
 *   run 2: idle p95 266.7/283.4, tasks 1/1; combat p95 400.0/566.7, tasks 37/39
 *   run 3: idle p95 233.4/300.1, tasks 1/1; combat p95 316.7/483.3, tasks 31/34
 * Largest p95: idle 350.0 -> budget 1800; combat 566.7 -> budget 2900. Largest task
 * counts: idle 1 -> 5; combat 39 -> 200. Dropped share stays 100% (every frame over the
 * 25 ms threshold under software rendering), so only p95 and long tasks gate.
 *
 * Re-measured 2026-11-29 for #5389 (R5389000's shared loop budget, `MOTION_LOOP_MAX` = 16) on
 * the bot's machine (headless Chrome for Testing 154) via `pnpm --dir e2e probe:frames` (the
 * before run and runs 1-2) and the same with `-- --json` (run 3); median/p95 in ms:
 *   before (base 0571c39): idle 16.7/33.3, dropped 7.3%, tasks 1, idle running animations 62;
 *                          combat 16.7/50.0, dropped 26.6%, tasks 6
 *   run 1: idle 16.7/33.3, dropped 5.4%, tasks 1, idle running animations 36; combat 16.7/50.1, tasks 9
 *   run 2: idle 16.7/16.8, dropped 3.5%, tasks 1, idle running animations 36; combat 16.7/50.0, tasks 8
 *   run 3: idle 16.7/16.8, dropped 1.7%, tasks 1, idle running animations 36; combat 16.7/50.0, tasks 8
 * The busy board's idle running animations fall from 62 to 36 and its idle p95 is no worse. Every
 * phase ran far under the 2026-11-10 numbers on this machine, so the budgets above are kept.
 *
 * Re-measured 2026-11-29 for #5391 (R5391000: a portrait's motes and a mark's motes drift in three animated
 * groups, not one animation each, and the loop budget charges the groups) on the bot's machine (headless Chrome
 * for Testing 154) via `pnpm --dir e2e probe:frames` (after, run 1) and the same unchanged spec against a
 * built, previewed tree for the rest: the branch merged with `main` (after) and `main` itself (before, d290cf836e),
 * two runs each; median/p95 in ms:
 *   before 1: idle 16.7/33.3, dropped 7.0%, tasks 1, idle running animations 36; combat 16.7/50.0, tasks 8
 *   before 2: idle 16.7/33.4, dropped 13.2%, tasks 1, idle running animations 36; combat 16.7/66.6, tasks 10
 *   after 1:  idle 16.7/33.4, dropped 11.9%, tasks 1, idle running animations 36; combat 16.7/66.6, tasks 8
 *   after 2:  idle 16.7/33.4, dropped 12.4%, tasks 1, idle running animations 36; combat 16.7/50.1, tasks 9
 * Idle running animations hold at 36, under #3605's 54, and the idle p95 is no worse. They do not fall from
 * `main`'s 36 because the shared loop budget (R5389000, `MOTION_LOOP_MAX` = 16) already capped the board's
 * decorations, and I take that cap to be full on this board (inferred, not counted): the groups make each
 * portrait claim 4 of it, not 7, so more decorations run inside the same cap. The dropped share and the combat
 * p95 vary as much between two runs of `main` (7.0% and 13.2%; 50.0 and 66.6) as between the trees.
 */
export const FRAME_P95_BUDGET_IDLE_MS = 1800;

/** Issue #3605: the combat phase's 95th-percentile frame time, in milliseconds. Same recipe. */
export const FRAME_P95_BUDGET_COMBAT_MS = 2900;

/** Issue #3605: long tasks (`PerformanceObserver "longtask"`) the idle phase may hold. Same recipe. */
export const FRAME_LONG_TASK_BUDGET_IDLE = 5;

/** Issue #3605: long tasks the combat phase may hold. Same recipe. */
export const FRAME_LONG_TASK_BUDGET_COMBAT = 200;

/**
 * R5390000: how long the busy-board probe's loop phase waits, in seconds, for the effects director to reach its loops
 * stage (SHED_LOOPS) under the injected load. A blocked page trips a steady window on its second frame, about 4 s in
 * (FX_STEADY_INTERVAL_MS is 3 s), so 20 s leaves several windows of slack on a slow runner.
 */
export const FRAME_PROBE_SHED_WAIT_SECONDS = 20;
