// #7552: the turn clock's fuse spark rides the standalone `translate`, never `left`/`top`.
// Every 200 ms tick rewrites the spark's position (Clock.tsx `TICK_MS`); on the compositor-only
// `translate` that write moves the layer without laying the page out, the way #7502 keeps the
// drag ghosts. Written in the #7502 style: inline-style assertions, one re-render past a tick,
// and a CSS-rule pin.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { MATCH_CEILING_MS, TURN_CLOCK_STEP_SECONDS } from "@jackioh/server-config";
import Clock, { type ClockFrame, type ClockProps } from "./Clock.tsx";
import { TURN_CLOCK_FINAL_MS } from "./clockConstants.ts";
import { finalFraction, fuseGeometry } from "./clockUrgency.ts";
import { __resetSettingsForTests } from "../settings/store.ts";
import { cssNumber } from "../test/cssNumber.ts";
import { setReducedMotion } from "../test/setup.ts";

afterEach(() => {
  cleanup();
  setReducedMotion(false);
  window.localStorage.clear();
  __resetSettingsForTests();
});

const NOW = 1_700_000_000_000;

/** A monotonic source the test drives by hand, so no timer is involved. */
function monotonicAt(value: { ms: number }): () => number {
  return () => value.ms;
}

function urgentProps(leftMs: number, at: { ms: number }): ClockProps {
  const frame: ClockFrame = {
    now: NOW,
    clocks: {
      turnDeadline: NOW + leftMs,
      promptDeadline: null,
      graceDeadline: { p1: null, p2: null },
      ceilingAt: NOW + MATCH_CEILING_MS,
    },
  };
  return { youMs: null, opponentMs: null, turn: 1, viewer: "p1", activePlayer: "p1", frame, monotonic: monotonicAt(at) };
}

/** `fuseGeometry`'s 0–100 numbers in the units the spark now rides: viewport units, since the fuse
 * box is the viewport (`.clock-fuse` is `position: fixed; inset: 0`). */
function viewportOf(leftMs: number): string {
  const { spark } = fuseGeometry(finalFraction(leftMs));
  return `${String(cssNumber(spark.x))}vw ${String(cssNumber(spark.y))}vh`;
}

function sparkEl(): HTMLElement {
  const spark = screen.getByTestId("turn-clock-fuse").querySelector<HTMLElement>(".clock-fuse-spark");
  expect(spark).not.toBeNull();
  return spark ?? document.createElement("span");
}

describe("#7552 — the fuse spark rides translate, never left/top", () => {
  it("#7552 during urgency the spark element positions with translate only", () => {
    const left = TURN_CLOCK_FINAL_MS - 8_000;
    expect(left).toBeLessThan((TURN_CLOCK_STEP_SECONDS[0] ?? 0) * 1000);
    render(<Clock {...urgentProps(left, { ms: 0 })} />);
    expect(screen.getByTestId("turn-clock-fuse")).toHaveAttribute("data-urgency", "final");

    const spark = sparkEl();
    expect(spark.style.translate).toBe(viewportOf(left));
    expect(spark.style.left).toBe("0px");
    expect(spark.style.top).toBe("0px");
    expect(getComputedStyle(spark).left).toBe("0px");
    expect(getComputedStyle(spark).top).toBe("0px");
  });

  it("#7552 the spark travels the same fuse path across a tick", () => {
    const at = { ms: 0 };
    const start = TURN_CLOCK_FINAL_MS - 8_000;
    const pinned = urgentProps(start, at);
    const view = render(<Clock {...pinned} />);
    expect(sparkEl().style.translate).toBe(viewportOf(start));

    // One tick past TICK_MS (Clock.tsx): the same frame repaints with less left on it.
    at.ms = 200;
    view.rerender(<Clock {...pinned} />);
    const spark = sparkEl();
    expect(spark.style.translate).toBe(viewportOf(start - 200));
    expect(spark.style.translate).not.toBe(viewportOf(start));
    expect(spark.style.left).toBe("0px");
    expect(spark.style.top).toBe("0px");
    expect(getComputedStyle(spark).left).toBe("0px");
    expect(getComputedStyle(spark).top).toBe("0px");
  });

  it("#7552 .clock-fuse-spark transitions translate from the origin, keeping its margins and flicker", () => {
    const css = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "clock.css"), "utf8");
    const rule = /\n\.clock-fuse-spark \{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(rule).toMatch(/left:\s*0;/);
    expect(rule).toMatch(/top:\s*0;/);
    expect(rule).toMatch(/transition:\s*translate 200ms linear;/);
    expect(rule).toMatch(/will-change:\s*translate;/);
    expect(rule).not.toMatch(/left 200ms/);
    expect(rule).not.toMatch(/top 200ms/);
    expect(rule).not.toMatch(/will-change:[^;]*(left|top)/);
    // Untouched: the margins centering the spark on the cord, and the flicker loop.
    expect(rule).toMatch(/margin:\s*calc\(var\(--space-2\) \* -1\) 0 0 calc\(var\(--space-2\) \* -1\);/);
    expect(rule).toMatch(/animation:\s*clock-spark-flicker/);
  });
});
