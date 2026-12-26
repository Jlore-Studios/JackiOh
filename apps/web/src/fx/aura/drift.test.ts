// R2787000: the auras' motes: each aura keeps exactly its budget inside its box, a begun aura's burst
// leaves the box's centre, an ended aura's fade leaves nothing drawn, and one seed gives the same motes.

import { describe, expect, it } from "vitest";

import {
  AURA_BOUNDARY_ARC_WIDTH_PX,
  AURA_BOUNDARY_ARCS,
  AURA_BOUNDARY_LINE_PX,
  AURA_BURST_MOTES,
  AURA_EDGE_REST_OPACITY,
  AURA_FADE_IN_MS,
  AURA_FADE_OUT_MS,
  AURA_MOTE_DENSITY_PER_KPX2,
  AURA_MOTE_MIN_SPACING_PX,
  AURA_MOTES_MAX_PER_AURA,
  AURA_MOTES_MIN_PER_AURA,
  AURA_PULSE_MAX_MS,
  AURA_PULSE_MIN_MS,
  AURA_SPAWN_ATTEMPTS,
  AURA_TRICKLE_MAX_MS,
  AURA_TRICKLE_MIN_MS,
  FX_MAX_DT_MS,
} from "../constants.ts";
import { FLAVOR_LOOKS } from "../flavors.ts";
import { createRng } from "../rng.ts";
import type { FxBox } from "../types.ts";
import { auraAreaTarget, auraEdgeOpacity, createAuraDrift, type AuraDriftItem } from "./drift.ts";
import { AURA_LOOK_NAMES, AURA_SIGNATURE_LOOK_NAMES, auraLookSpec } from "./looks.ts";
import type { AuraPhase } from "./plan.ts";

const BOX: FxBox = { x: 100, y: 50, width: 240, height: 120 };

function item(key: string, budget: number, phase: AuraPhase = "standing", box: FxBox = BOX): AuraDriftItem {
  return { key, box, look: "ember", colors: FLAVOR_LOOKS.Fire.colors, budget, phase };
}

/** A 2D context that counts the arcs it is asked to draw and keeps the state it is left in. */
function countingContext() {
  const calls = { arc: 0, fill: 0 };
  const ctx = {
    globalAlpha: 1,
    globalCompositeOperation: "source-over",
    fillStyle: "#000000",
    beginPath: (): void => undefined,
    arc: (): void => {
      calls.arc += 1;
    },
    fill: (): void => {
      calls.fill += 1;
    },
  };
  return { ctx: ctx as unknown as CanvasRenderingContext2D, calls, state: ctx };
}

function stepFor(drift: ReturnType<typeof createAuraDrift>, ms: number): void {
  for (let t = 0; t < ms; t += FX_MAX_DT_MS) drift.step(Math.min(FX_MAX_DT_MS, ms - t));
}

describe("R2787000 the auras' motes", () => {
  it("R2787000 each aura keeps at most its budget, trimmed and topped up, and a gone aura's motes go with it", () => {
    const drift = createAuraDrift({ rng: createRng(3) });
    drift.sync([item("a", 5), item("b", 3)]);
    expect(drift.count()).toBe(8);
    expect(drift.count("a")).toBe(5);
    expect(drift.size()).toBe(2);
    drift.sync([item("a", 2), item("b", 6)]);
    expect([drift.count("a"), drift.count("b")]).toEqual([2, 6]);
    drift.sync([item("b", 6)]);
    expect(drift.size()).toBe(1);
    expect(drift.count("a")).toBe(0);
    expect(drift.count()).toBe(6);
    // R7602000: spawning is uneven, so a standing aura ebbs under its budget and refills in flurries.
    stepFor(drift, 10_000);
    expect(drift.count()).toBeLessThanOrEqual(6);
    expect(drift.count()).toBeGreaterThan(0);
    drift.sync([item("b", 0)]);
    expect(drift.count()).toBe(0);
    drift.clear();
    expect(drift.size()).toBe(0);
  });

  it("R2787000 a begun aura's motes burst from its box's centre, a standing one's are spread through it", () => {
    const drift = createAuraDrift({ rng: createRng(5) });
    drift.sync([item("begun", 12, "begin"), item("standing", 12)]);
    const centre = { x: BOX.x + BOX.width / 2, y: BOX.y + BOX.height / 2 };
    for (const mote of drift.motes("begun")) {
      expect(mote).toMatchObject({ x: centre.x, y: centre.y, age: 0 });
    }
    expect(drift.motes("standing").some((mote) => mote.x !== centre.x || mote.y !== centre.y)).toBe(true);
    drift.step(FX_MAX_DT_MS);
    const moved = drift.motes("begun").map((mote) => Math.hypot(mote.x - centre.x, mote.y - centre.y));
    expect(Math.min(...moved)).toBeGreaterThan(0);
  });

  it("R2787000 an ended aura's motes fade to nothing after AURA_FADE_OUT_MS, and the context is left as it was", () => {
    const drift = createAuraDrift({ rng: createRng(7) });
    drift.sync([item("a", 16)]);
    stepFor(drift, 400);
    const before = countingContext();
    drift.draw(before.ctx);
    expect(before.calls.arc).toBeGreaterThan(0);
    expect(before.state.globalAlpha).toBe(1);
    expect(before.state.globalCompositeOperation).toBe("source-over");
    drift.sync([item("a", 16, "end")]);
    stepFor(drift, AURA_FADE_OUT_MS / 2);
    const fading = countingContext();
    drift.draw(fading.ctx);
    expect(fading.calls.arc).toBeGreaterThan(0);
    stepFor(drift, AURA_FADE_OUT_MS / 2);
    const after = countingContext();
    drift.draw(after.ctx);
    expect(after.calls.arc).toBe(0);
  });

  it("R2787000 every look's motes stay inside their box, and one seed gives the same motes", () => {
    for (const look of AURA_LOOK_NAMES) {
      const drift = createAuraDrift({ rng: createRng(11) });
      drift.sync([{ ...item("a", 24, "begin"), look }]);
      stepFor(drift, 5_000);
      for (const mote of drift.motes()) {
        expect(mote.x, look).toBeGreaterThanOrEqual(BOX.x);
        expect(mote.x, look).toBeLessThan(BOX.x + BOX.width);
        expect(mote.y, look).toBeGreaterThanOrEqual(BOX.y);
        expect(mote.y, look).toBeLessThan(BOX.y + BOX.height);
        expect(mote.age, look).toBeLessThan(mote.life);
      }
    }
    const run = (): unknown => {
      const drift = createAuraDrift({ rng: createRng(13) });
      drift.sync([item("a", 10, "begin"), item("b", 10)]);
      stepFor(drift, 1_234);
      return drift.motes();
    };
    expect(run()).toEqual(run());
  });

  it("R2787000 a moved box takes its motes with it", () => {
    const drift = createAuraDrift({ rng: createRng(17) });
    drift.sync([item("a", 10)]);
    const moved: FxBox = { x: 600, y: 400, width: 80, height: 40 };
    drift.sync([item("a", 10, "standing", moved)]);
    drift.step(FX_MAX_DT_MS);
    for (const mote of drift.motes()) {
      expect(mote.x).toBeGreaterThanOrEqual(moved.x);
      expect(mote.x).toBeLessThan(moved.x + moved.width);
      expect(mote.y).toBeGreaterThanOrEqual(moved.y);
      expect(mote.y).toBeLessThan(moved.y + moved.height);
    }
  });
});

describe("R7602000 sparse motes, pulses and bursts", () => {
  const ALL_LOOKS = [...AURA_LOOK_NAMES, ...AURA_SIGNATURE_LOOK_NAMES];

  it("R7602000 no two live motes in a standing aura stand closer than the spacing constant", () => {
    for (const look of ALL_LOOKS) {
      const drift = createAuraDrift({ rng: createRng(101) });
      drift.sync([{ ...item("a", 40, "standing"), look }]);
      const motes = drift.motes("a");
      expect(motes.length, look).toBeGreaterThan(1);
      for (let i = 0; i < motes.length; i += 1) {
        for (let j = i + 1; j < motes.length; j += 1) {
          const a = motes[i]!;
          const b = motes[j]!;
          expect(Math.hypot(a.x - b.x, a.y - b.y), `${look} motes ${String(i)} and ${String(j)}`).toBeGreaterThanOrEqual(
            AURA_MOTE_MIN_SPACING_PX,
          );
        }
      }
    }
  });

  it("R7602000 the mote count scales with the box's area, within its cap", () => {
    const small: FxBox = { x: 0, y: 0, width: 60, height: 40 };
    const large: FxBox = { x: 0, y: 0, width: 1200, height: 800 };
    expect(auraAreaTarget(BOX, 40)).toBe(Math.min(40, Math.max(AURA_MOTES_MIN_PER_AURA, Math.min(AURA_MOTES_MAX_PER_AURA, Math.floor(((BOX.width * BOX.height) / 1000) * AURA_MOTE_DENSITY_PER_KPX2)))));
    const drift = createAuraDrift({ rng: createRng(103) });
    drift.sync([item("small", 40, "standing", small), item("large", 40, "standing", large)]);
    // A zone aura is not empty, and a board aura is not a smear: both within the per-aura clamp.
    expect(drift.target("small")).toBe(AURA_MOTES_MIN_PER_AURA);
    expect(drift.target("large")).toBe(AURA_MOTES_MAX_PER_AURA);
    expect(drift.count("small")).toBe(AURA_MOTES_MIN_PER_AURA);
    expect(drift.count("large")).toBe(AURA_MOTES_MAX_PER_AURA);
    expect(drift.count("small")).toBeLessThan(drift.count("large"));
    // The budget still caps it: a shed budget of 2 stays 2.
    drift.sync([item("small", 2, "standing", small), item("large", 2, "standing", large)]);
    expect([drift.count("small"), drift.count("large")]).toEqual([2, 2]);
  });

  it("R7602000 the standing count keeps scaling with the box's area after the first motes die", () => {
    const tiny: FxBox = { x: 0, y: 0, width: 60, height: 40 };
    const small: FxBox = { x: 0, y: 0, width: 110, height: 150 };
    const large: FxBox = { x: 0, y: 0, width: 1200, height: 800 };
    for (const look of ["ember", "storm", "glitch", "void"] as const) {
      const drift = createAuraDrift({ rng: createRng(7) });
      drift.sync([
        { ...item("tiny", 24, "standing", tiny), look },
        { ...item("small", 24, "standing", small), look },
        { ...item("large", 24, "standing", large), look },
      ]);
      let tinySum = 0;
      let smallSum = 0;
      let largeSum = 0;
      let samples = 0;
      for (let t = 0; t < 60_000; t += FX_MAX_DT_MS) {
        drift.step(FX_MAX_DT_MS);
        if (t >= 10_000) {
          tinySum += drift.count("tiny");
          smallSum += drift.count("small");
          largeSum += drift.count("large");
          samples += 1;
        }
      }
      // A larger box holds more motes on average over a long window, within its cap.
      expect(smallSum / samples, look).toBeGreaterThan(1.5 * (tinySum / samples));
      expect(largeSum / samples, look).toBeGreaterThan(1.1 * (smallSum / samples));
      expect(drift.count("large"), look).toBeLessThanOrEqual(drift.target("large"));
    }
  });

  it("R7602000 a pulse's ring brightens the motes it passes, not every mote at once", () => {
    const drift = createAuraDrift({ rng: createRng(11) });
    const box: FxBox = { x: 0, y: 0, width: 1000, height: 100 };
    drift.sync([{ ...item("a", 24, "standing", box), look: "void" }]);
    // Step to the instant a pulse fires.
    let guard = 0;
    while (!drift.pulseActive("a") && guard < 10_000) {
      drift.step(FX_MAX_DT_MS);
      guard += 1;
    }
    expect(drift.pulseActive("a")).toBe(true);
    const seen: number[] = [];
    const ctx = {
      globalAlpha: 1,
      globalCompositeOperation: "source-over",
      fillStyle: "#000",
      beginPath: (): void => undefined,
      arc: (): void => {
        seen.push(ctx.globalAlpha);
      },
      fill: (): void => undefined,
    };
    // Run into the pulse a little, so its ring has left the centre and not yet crossed the box.
    stepFor(drift, 300);
    expect(drift.pulseActive("a")).toBe(true);
    drift.draw(ctx as unknown as CanvasRenderingContext2D);
    const motes = drift.motes("a");
    const base = auraLookSpec("void").alpha;
    const boosts = motes.map((mote, i) => (seen[i] ?? 0) / (base * Math.sin((Math.PI * mote.age) / mote.life)));
    expect(boosts.length).toBe(seen.length);
    // The ring lights the motes it passes and leaves the others at their own brightness.
    expect(Math.max(...boosts)).toBeGreaterThan(1.3);
    expect(Math.min(...boosts)).toBeCloseTo(1, 5);
  });

  it("R7602000 spawning is uneven over time: the busiest stretch clearly out-spawns the quietest", () => {
    const drift = createAuraDrift({ rng: createRng(107) });
    drift.sync([item("a", 24)]);
    const WINDOW_MS = 2000;
    const windows: number[] = [];
    let before = drift.spawns("a");
    for (let t = 0; t < 60_000; t += WINDOW_MS) {
      stepFor(drift, WINDOW_MS);
      const after = drift.spawns("a");
      windows.push(after - before);
      before = after;
    }
    const busiest = Math.max(...windows);
    const quietest = Math.min(...windows);
    expect(busiest).toBeGreaterThanOrEqual(quietest + AURA_BURST_MOTES);
    expect(busiest).toBeGreaterThanOrEqual(1.5 * Math.max(1, quietest));
  });

  it("R7602000 pulses fire at jittered intervals between the two named constants, and the edge rests low", () => {
    const drift = createAuraDrift({ rng: createRng(109) });
    drift.sync([item("a", 10)]);
    // The first pulse is already scheduled inside the interval.
    expect(drift.nextPulseIn("a")).toBeGreaterThanOrEqual(AURA_PULSE_MIN_MS);
    expect(drift.nextPulseIn("a")).toBeLessThanOrEqual(AURA_PULSE_MAX_MS);
    const fires: number[] = [];
    let elapsed = 0;
    let was = false;
    for (let t = 0; t < 60_000; t += FX_MAX_DT_MS) {
      drift.step(FX_MAX_DT_MS);
      elapsed += FX_MAX_DT_MS;
      const active = drift.pulseActive("a");
      if (active && !was) fires.push(elapsed);
      was = active;
    }
    expect(fires.length).toBeGreaterThan(3);
    for (let i = 1; i < fires.length; i += 1) {
      const gap = (fires[i] ?? 0) - (fires[i - 1] ?? 0);
      expect(gap, `pulse ${String(i)}`).toBeGreaterThanOrEqual(AURA_PULSE_MIN_MS - FX_MAX_DT_MS);
      expect(gap, `pulse ${String(i)}`).toBeLessThanOrEqual(AURA_PULSE_MAX_MS + FX_MAX_DT_MS);
    }
    for (const look of ALL_LOOKS) {
      expect(auraEdgeOpacity(look, false, "side"), look).toBe(AURA_EDGE_REST_OPACITY);
      expect(auraEdgeOpacity(look, false, "side"), look).toBeLessThanOrEqual(AURA_EDGE_REST_OPACITY);
      expect(auraEdgeOpacity(look, true, "side"), look).toBe(auraLookSpec(look).edge);
      expect(auraEdgeOpacity(look, true, "side"), look).toBeGreaterThan(AURA_EDGE_REST_OPACITY);
    }
  });

  it("R7602000 one seed gives the same motes, pulses and spawn counts", () => {
    const run = (): unknown => {
      const drift = createAuraDrift({ rng: createRng(113) });
      drift.sync([item("a", 10, "begin"), item("b", 10)]);
      stepFor(drift, 12_345);
      return {
        motes: drift.motes(),
        pulses: [drift.pulseActive("a"), drift.pulseActive("b"), drift.nextPulseIn("a"), drift.nextPulseIn("b")],
        spawns: [drift.spawns("a"), drift.spawns("b")],
      };
    };
    expect(run()).toEqual(run());
  });

  it("R7602000 the new numbers are what the code reads", () => {
    expect(AURA_MOTE_MIN_SPACING_PX).toBeGreaterThan(0);
    expect(AURA_MOTE_DENSITY_PER_KPX2).toBeGreaterThan(0);
    expect(AURA_MOTES_MIN_PER_AURA).toBeGreaterThan(0);
    expect(AURA_MOTES_MAX_PER_AURA).toBeGreaterThan(AURA_MOTES_MIN_PER_AURA);
    expect(AURA_SPAWN_ATTEMPTS).toBeGreaterThan(0);
    expect(AURA_PULSE_MIN_MS).toBeLessThan(AURA_PULSE_MAX_MS);
    expect(AURA_TRICKLE_MIN_MS).toBeLessThan(AURA_TRICKLE_MAX_MS);
    expect(AURA_EDGE_REST_OPACITY).toBeGreaterThanOrEqual(0);
  });
});

/** A 2D context that records every path stroked, point by point. */
function pathContext() {
  const paths: { x: number; y: number }[][] = [];
  let path: { x: number; y: number }[] = [];
  const add = (x: number, y: number): void => {
    path.push({ x, y });
  };
  const ctx = {
    globalAlpha: 1,
    globalCompositeOperation: "source-over",
    fillStyle: "#000000",
    strokeStyle: "#000000",
    lineWidth: 1,
    lineJoin: "miter",
    beginPath: (): void => {
      path = [];
    },
    moveTo: add,
    lineTo: add,
    stroke: (): void => {
      paths.push(path);
    },
    arc: (): void => undefined,
    fill: (): void => undefined,
  };
  return { ctx: ctx as unknown as CanvasRenderingContext2D, paths };
}

describe("R9199000 a boundary's energy", () => {
  const boundary = (phase: AuraPhase): AuraDriftItem => ({ key: "arena", box: BOX, look: "storm", colors: FLAVOR_LOOKS.Nerd.colors, budget: 8, phase, boundary: true });
  /** How far outside `BOX` a point lies; negative inside it. */
  const outside = (p: { x: number; y: number }): number => Math.max(BOX.x - p.x, p.x - (BOX.x + BOX.width), BOX.y - p.y, p.y - (BOX.y + BOX.height));

  /** Every path drawn over `ms`, one draw a frame. */
  function run(seed: number, phase: AuraPhase, ms: number): { x: number; y: number }[][] {
    const drift = createAuraDrift({ rng: createRng(seed) });
    const { ctx, paths } = pathContext();
    drift.sync([boundary(phase)]);
    for (let t = 0; t < ms; t += FX_MAX_DT_MS) {
      drift.step(FX_MAX_DT_MS);
      drift.draw(ctx);
    }
    return paths;
  }

  it("R9199000 the boundary's energy stays within its gap of the box's edge, and one seed draws it the same", () => {
    const paths = run(7, "begin", 6_000);
    expect(paths.length).toBeGreaterThan(AURA_BOUNDARY_ARCS);
    const half = AURA_BOUNDARY_ARC_WIDTH_PX / 2;
    for (const path of paths) {
      for (const [i, point] of path.entries()) {
        // The stroke's own width stays in the band, its points and the steps between them: no corner is cut.
        const next = path[i + 1] ?? point;
        for (const at of [point, { x: (point.x + next.x) / 2, y: (point.y + next.y) / 2 }]) {
          expect(outside(at)).toBeGreaterThanOrEqual(half - 1e-9);
          expect(outside(at)).toBeLessThanOrEqual(AURA_BOUNDARY_LINE_PX - half + 1e-9);
        }
      }
    }
    expect(run(7, "begin", 6_000)).toEqual(paths);
    expect(run(8, "begin", 6_000)).not.toEqual(paths);
  });

  it("R9199000 a begun boundary closes in from the top's middle to the bottom's, and a standing one runs all round at once", () => {
    const early = run(7, "begin", AURA_FADE_IN_MS / 10);
    expect(early.every((path) => path.every((p) => p.y < BOX.y))).toBe(true);
    const late = run(7, "begin", AURA_FADE_IN_MS - FX_MAX_DT_MS).slice(-2);
    expect(late.flat().some((p) => p.y > BOX.y + BOX.height)).toBe(true);
    const standing = run(7, "standing", FX_MAX_DT_MS);
    expect(standing).toHaveLength(AURA_BOUNDARY_ARCS);
  });

  it("R9199000 a begun boundary's motes start on its edges, not in the burst from its centre", () => {
    const drift = createAuraDrift({ rng: createRng(7) });
    drift.sync([boundary("begin")]);
    const motes = drift.motes("arena");
    expect(motes.length).toBeGreaterThan(0);
    for (const mote of motes) expect(Math.abs(outside(mote))).toBeLessThan(1e-9);
  });
});
