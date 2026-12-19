// Issue #3605: the frame probe's statistics fail a slow board and pass a smooth one.
// #8397: every budget is the recipe's for its recorded runs.

import { describe, expect, it } from "vitest";

import {
  FRAME_LONG_TASK_BUDGET_COMBAT,
  FRAME_LONG_TASK_BUDGET_IDLE,
  FRAME_LONG_TASK_BUDGET_INPUT,
  FRAME_P95_BUDGET_COMBAT_MS,
  FRAME_P95_BUDGET_IDLE_MS,
  FRAME_P95_BUDGET_INPUT_MS,
  FRAME_PROBE_RUNS,
} from "./frameBudgets.ts";
import { budgetByRecipe, judgePhase, summarizeFrameSamples } from "./frameStats.ts";

describe("summarizeFrameSamples", () => {
  it("summarizes median, p95 and dropped share", () => {
    const stats = summarizeFrameSamples([8, 8, 16.7, 16.7, 50]);
    expect(stats.median).toBeCloseTo(16.7, 5);
    expect(stats.p95).toBeCloseTo(50, 5);
    expect(stats.droppedShare).toBeCloseTo(1 / 5, 5);
    expect(stats.count).toBe(5);
  });

  it("summarizes an empty sample as zeros", () => {
    expect(summarizeFrameSamples([])).toEqual({ median: 0, p95: 0, droppedShare: 0, count: 0 });
  });
});

describe("judgePhase", () => {
  it("judges p95 over its budget as failed, naming the constant", () => {
    const stats = summarizeFrameSamples([8, 8, 16.7, 16.7, 50]);
    const verdict = judgePhase(stats, 0, {
      p95BudgetMs: 25,
      p95BudgetName: "FRAME_P95_BUDGET_IDLE_MS",
      longTaskBudget: 1,
      longTaskBudgetName: "FRAME_LONG_TASK_BUDGET_IDLE",
    });
    expect(verdict.ok).toBe(false);
    expect(verdict.failedBy ?? "").toContain("FRAME_P95_BUDGET_IDLE_MS");
    expect(verdict.failedBy ?? "").toContain("25");
  });

  it("judges long tasks over their budget as failed, naming the constant", () => {
    const stats = summarizeFrameSamples([8, 8, 16.7, 16.7, 16.7]);
    const verdict = judgePhase(stats, 3, {
      p95BudgetMs: 25,
      p95BudgetName: "FRAME_P95_BUDGET_IDLE_MS",
      longTaskBudget: 1,
      longTaskBudgetName: "FRAME_LONG_TASK_BUDGET_IDLE",
    });
    expect(verdict.ok).toBe(false);
    expect(verdict.failedBy ?? "").toContain("FRAME_LONG_TASK_BUDGET_IDLE");
  });

  it("passes a smooth board", () => {
    const stats = summarizeFrameSamples(Array.from({ length: 300 }, () => 16.7));
    const verdict = judgePhase(stats, 0, {
      p95BudgetMs: 25,
      p95BudgetName: "FRAME_P95_BUDGET_IDLE_MS",
      longTaskBudget: 1,
      longTaskBudgetName: "FRAME_LONG_TASK_BUDGET_IDLE",
    });
    expect(verdict).toEqual({ ok: true, failedBy: null });
  });

  it("fails a board with a deliberately expensive loop", () => {
    const smooth = Array.from({ length: 300 }, () => 16.7);
    const looped = smooth.map((sample, at) => (at % 3 === 2 ? sample + 40 : sample));
    const verdict = judgePhase(summarizeFrameSamples(looped), 0, {
      p95BudgetMs: 25,
      p95BudgetName: "FRAME_P95_BUDGET_IDLE_MS",
      longTaskBudget: 1,
      longTaskBudgetName: "FRAME_LONG_TASK_BUDGET_IDLE",
    });
    expect(verdict.ok).toBe(false);
    expect(verdict.failedBy ?? "").toContain("FRAME_P95_BUDGET_IDLE_MS");
  });
});

describe("#8397 the budgets follow the recipe", () => {
  it("#8397 budgetByRecipe gives the 2026-11-10 budgets from their runs", () => {
    expect(budgetByRecipe([350.0, 283.4, 300.1])).toBe(1800);
    expect(budgetByRecipe([466.7, 566.7, 483.3])).toBe(2900);
    expect(budgetByRecipe([1, 1, 1])).toBe(5);
    expect(budgetByRecipe([35, 39, 34])).toBe(200);
  });

  it("#8397 rounds up, never down, and keeps an exact two-figure product", () => {
    expect(budgetByRecipe([33.4])).toBe(170);
    expect(budgetByRecipe([14])).toBe(70);
    expect(budgetByRecipe([183.1])).toBe(920);
    expect(budgetByRecipe([2.01])).toBe(11);
  });

  it.each([
    ["idle", FRAME_PROBE_RUNS.idle, FRAME_P95_BUDGET_IDLE_MS, FRAME_LONG_TASK_BUDGET_IDLE],
    ["combat", FRAME_PROBE_RUNS.combat, FRAME_P95_BUDGET_COMBAT_MS, FRAME_LONG_TASK_BUDGET_COMBAT],
    ["input", FRAME_PROBE_RUNS.input, FRAME_P95_BUDGET_INPUT_MS, FRAME_LONG_TASK_BUDGET_INPUT],
  ])("#8397 the %s phase's budgets are the recipe's for its three recorded runs", (_phase, runs, p95Budget, taskBudget) => {
    expect(runs.p95Ms).toHaveLength(3);
    expect(runs.longTasks).toHaveLength(3);
    expect(p95Budget).toBe(budgetByRecipe(runs.p95Ms));
    expect(taskBudget).toBe(budgetByRecipe(runs.longTasks));
  });

  it("#8397 an input phase over FRAME_P95_BUDGET_INPUT_MS fails naming it", () => {
    const slow = Array.from({ length: 24 }, () => FRAME_P95_BUDGET_INPUT_MS + 1);
    const verdict = judgePhase(summarizeFrameSamples(slow), 0, {
      p95BudgetMs: FRAME_P95_BUDGET_INPUT_MS,
      p95BudgetName: "FRAME_P95_BUDGET_INPUT_MS",
      longTaskBudget: FRAME_LONG_TASK_BUDGET_INPUT,
      longTaskBudgetName: "FRAME_LONG_TASK_BUDGET_INPUT",
    });
    expect(verdict.ok).toBe(false);
    expect(verdict.failedBy ?? "").toContain("FRAME_P95_BUDGET_INPUT_MS");
  });
});
