// Polish 1 (https://github.com/Jlore-Studios/JackiOh/blob/41a9e93012f74da140de19a0da2d1a7af53e49d4/docs/polish/1-animations.md, S8): effects director tests, B32–B35.
// Public seams only; 5 ms frames make every multiple-of-five delay land exactly on its due frame.

import { afterEach, describe, expect, it } from "vitest";

import {
  FX_ADAPT_DISPLAY_MAX_MS,
  FX_ADAPT_MOMENT_WINDOW,
  FX_ADAPT_RECOVER_WINDOWS,
  FX_ADAPT_SLOW_FACTOR,
  FX_ADAPT_SLOW_MS,
  FX_ADAPT_WINDOW,
  FX_MAX_DT_MS,
  FX_LOW_DEVICE_MEMORY_GB,
  FX_MAX_TAIL_MS,
  FX_MOBILE_WIDTH,
  FX_PARTICLE_CAP,
  FX_PARTICLE_CAP_MIN,
  FX_PARTICLE_CAP_MOBILE,
  FX_PHONE_FRAME_BUDGET_MS,
  FX_PHONE_STAGE_LAYERS,
  FX_SHAKE_MAX_DEG,
  FX_SHAKE_MAX_PX,
  FX_STEADY_INTERVAL_MS,
} from "./constants.ts";
import { capacityFor, createFxDirector, type FxDirector, type FxDirectorOptions } from "./director.ts";
import { cueScreens, layerBudgetScreens, takeoverForm, TAKEOVER_ARTLESS, TAKEOVER_BARE, TAKEOVER_DARK, type FxDevice } from "./layers.ts";
import { LANDING_CARD_TESTID } from "../game/drag/landing.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { PARTICLE_PRESETS } from "./presets.ts";
import { resetShedForTests, SHED_AURAS, SHED_FACES, SHED_FULL, SHED_LOOPS, SHED_MAX, SHED_MOTES, SHED_STILL } from "./shed.ts";
import type { FxSurface } from "./surface.ts";
import type {
  FxAnchor,
  FxBox,
  FxCue,
  FxFrameSource,
  FxShakeOffset,
  FxSetPieceCue,
  FxShakeSink,
  FxTakeoverCue,
  FxTakeoverStage,
  FxTimers,
  FxVisibility,
} from "./types.ts";

// Seams

const T0 = 10_000;
const STEP = 5;

function fakeClock(start = T0) {
  let t = start;
  return {
    now: (): number => t,
    set(value: number): void {
      t = value;
    },
    advance(ms: number): void {
      t += ms;
    },
  };
}

function fakeFrames() {
  let nextHandle = 1;
  let requests = 0;
  const pending = new Map<number, (timestampMs: number) => void>();
  const source: FxFrameSource = {
    request(callback) {
      const handle = nextHandle;
      nextHandle += 1;
      requests += 1;
      pending.set(handle, callback);
      return handle;
    },
    cancel(handle) {
      pending.delete(handle);
    },
  };
  return {
    source,
    pending: (): number => pending.size,
    /** Every frame ever requested, run or not. */
    requests: (): number => requests,
    run(timestampMs: number): void {
      const due = [...pending.values()];
      pending.clear();
      for (const callback of due) callback(timestampMs);
    },
  };
}

/** R5390000: the steady windows' timer: handles from 0 (a truthiness test would miss the first), each delay kept, `fire` by hand. */
function fakeTimers(options: { clears?: boolean } = {}) {
  let nextHandle = 0;
  const pending = new Map<number, () => void>();
  const delays: number[] = [];
  const source: FxTimers = {
    set(callback, ms) {
      const handle = nextHandle;
      nextHandle += 1;
      pending.set(handle, callback);
      delays.push(ms);
      return handle;
    },
    clear(handle) {
      if (options.clears !== false) pending.delete(handle);
    },
  };
  return {
    source,
    pending: (): number => pending.size,
    delays: (): readonly number[] => delays,
    /** Runs every armed timer, as the clock reaching them would. */
    fire(): void {
      const due = [...pending.values()];
      pending.clear();
      for (const callback of due) callback();
    },
  };
}

function fakeVisibility() {
  let hidden = false;
  const listeners = new Set<() => void>();
  const source: FxVisibility = {
    hidden: () => hidden,
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
  return {
    source,
    set(next: boolean): void {
      hidden = next;
      for (const listener of [...listeners]) listener();
    },
  };
}

/** Records canvas calls without assuming implementation details; `fills` and `stops` keep the colors painted (#1447). */
function recordingContext(canvas: HTMLCanvasElement): {
  ctx: CanvasRenderingContext2D;
  calls: string[];
  fills: unknown[];
  stops: string[];
} {
  const calls: string[] = [];
  const fills: unknown[] = [];
  const stops: string[] = [];
  const state: Record<string, unknown> = {
    canvas,
    globalAlpha: 1,
    globalCompositeOperation: "source-over",
    fillStyle: "#000000",
    strokeStyle: "#000000",
    lineWidth: 1,
    lineCap: "butt",
    lineJoin: "miter",
    lineDashOffset: 0,
    miterLimit: 10,
    filter: "none",
    font: "10px sans-serif",
    textAlign: "start",
    textBaseline: "alphabetic",
    shadowBlur: 0,
    shadowColor: "rgba(0, 0, 0, 0)",
    shadowOffsetX: 0,
    shadowOffsetY: 0,
    imageSmoothingEnabled: true,
  };
  const gradient = { addColorStop: (_offset: number, color: string): void => void stops.push(color) };
  const ctx = new Proxy(state, {
    get(target, key) {
      if (typeof key !== "string") return undefined;
      if (key in target) return target[key];
      return (): unknown => {
        calls.push(key);
        if (key.startsWith("create") && key.endsWith("Gradient")) return gradient;
        if (key === "createPattern") return null;
        if (key === "measureText") return { width: 0 };
        if (key === "getTransform") return { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 };
        if (key === "getLineDash") return [];
        if (key === "isPointInPath" || key === "isPointInStroke") return false;
        if (key === "getImageData" || key === "createImageData") {
          return { data: new Uint8ClampedArray(4), width: 1, height: 1 };
        }
        return undefined;
      };
    },
    set(target, key, value) {
      if (typeof key === "string") {
        target[key] = value;
        calls.push(`set ${key}`);
        if (key === "fillStyle") fills.push(value);
      }
      return true;
    },
  });
  return { ctx: ctx as unknown as CanvasRenderingContext2D, calls, fills, stops };
}

function stubSurface(width = 1280, height = 720) {
  const canvas = document.createElement("canvas");
  const { ctx, calls, fills, stops } = recordingContext(canvas);
  let clears = 0;
  const surface: FxSurface = {
    canvas,
    ctx,
    dpr: () => 1,
    width: () => width,
    height: () => height,
    resize: () => undefined,
    clear: () => {
      clears += 1;
    },
    dispose: () => undefined,
  };
  return { surface, calls, fills, stops, clears: (): number => clears };
}

type SinkEntry = { kind: "apply"; offset: FxShakeOffset } | { kind: "clear" };

function recordingSink() {
  const log: SinkEntry[] = [];
  const sink: FxShakeSink = {
    apply(offset) {
      log.push({ kind: "apply", offset: { x: offset.x, y: offset.y, angle: offset.angle } });
    },
    clear() {
      log.push({ kind: "clear" });
    },
  };
  return {
    sink,
    log,
    applies: (): FxShakeOffset[] => log.flatMap((entry) => (entry.kind === "apply" ? [entry.offset] : [])),
  };
}

const CARD: FxBox = { x: 400, y: 120, width: 90, height: 126 };
const MOVED: FxBox = { x: 700, y: 300, width: 90, height: 126 };
const HERO: FxBox = { x: 600, y: 20, width: 120, height: 120 };
const HAND: FxBox = { x: 500, y: 600, width: 300, height: 110 };

function fakeMeasure(clock: { now: () => number }) {
  const boxes = new Map<string, FxBox>([
    ["card-a", CARD],
    ["hero-opponent", HERO],
    ["hand-you", HAND],
  ]);
  const calls: { anchor: FxAnchor; at: number }[] = [];
  const measure = (anchor: FxAnchor): FxBox | null => {
    calls.push({ anchor, at: clock.now() });
    if (anchor.kind === "testid") return boxes.get(anchor.testid) ?? null;
    if (anchor.kind === "viewport") return { x: 1280 * anchor.at.x, y: 720 * anchor.at.y, width: 0, height: 0 };
    if (anchor.kind === "handCard") return { x: 400 + anchor.pick * 30, y: 640, width: 50, height: 70 };
    return { x: 40 + anchor.index * 20, y: 690, width: 16, height: 16 };
  };
  return { measure, boxes, calls };
}

const live: FxDirector[] = [];

afterEach(() => {
  for (const director of live.splice(0)) director.dispose();
  document.body.innerHTML = "";
  // B34's slow frames shed the shared level; every test starts full again.
  resetShedForTests();
});

function harness(over: Partial<FxDirectorOptions> = {}) {
  const clock = fakeClock();
  const frames = fakeFrames();
  const visibility = fakeVisibility();
  const surface = stubSurface();
  const sink = recordingSink();
  const measure = fakeMeasure(clock);
  const root = document.createElement("div");
  document.body.appendChild(root);
  const director = createFxDirector({
    surface: surface.surface,
    domRoot: root,
    now: clock.now,
    frames: frames.source,
    visibility: visibility.source,
    measure: measure.measure,
    shakeSink: sink.sink,
    seed: 42,
    capacity: FX_PARTICLE_CAP,
    ...over,
  });
  live.push(director);

  function frame(at: number): void {
    clock.set(at);
    frames.run(at);
  }
  function pumpTo(until: number, step = STEP): void {
    while (clock.now() + step <= until) frame(clock.now() + step);
    if (clock.now() < until) frame(until);
  }
  function frameEvery(ms: number, n: number): void {
    for (let i = 0; i < n; i += 1) frame(clock.now() + ms);
  }

  return { clock, frames, visibility, surface, sink, measure, root, director, frame, pumpTo, frameEvery };
}

const at = (testid: string): FxAnchor => ({ kind: "testid", testid });

/** S7 boundary cues: banner ends at D + tail and ember starts at D. */
const D = 300;
const HIT = 165;

function entryCues(): FxCue[] {
  return [
    { kind: "projectile", preset: "fire", from: at("hand-you"), to: at("card-a"), delayMs: 0, flightMs: HIT, density: 1 },
    { kind: "burst", preset: "spark", at: at("card-a"), delayMs: HIT, count: 24, spread: "point", power: 1 },
    { kind: "burst", preset: "ember", at: at("card-a"), delayMs: D, count: 18, spread: "area", power: 1 },
    { kind: "ring", preset: "gold", at: at("card-a"), delayMs: 0, durationMs: 500 },
    { kind: "crack", at: at("card-a"), delayMs: 0, durationMs: D + 400 },
    { kind: "shake", trauma: 0.8, delayMs: HIT },
    { kind: "splat", tone: "damage", amount: 8, at: at("card-a"), delayMs: HIT, durationMs: D - HIT + 650 },
    { kind: "rays", tone: "legendary", at: at("card-a"), delayMs: 0, durationMs: D + 600 },
    { kind: "sheen", at: at("card-a"), delayMs: 0, durationMs: D },
    { kind: "ghost", from: at("hand-you"), to: at("hero-opponent"), delayMs: 0, durationMs: D },
    { kind: "arrows", direction: "up", at: at("card-a"), delayMs: 0, durationMs: D + 300 },
    { kind: "banner", text: "Your turn", tone: "you", delayMs: 0, durationMs: D + FX_MAX_TAIL_MS },
  ];
}

function measuredTestids(calls: readonly { anchor: FxAnchor }[]): string[] {
  return calls.flatMap((call) => (call.anchor.kind === "testid" ? [call.anchor.testid] : []));
}

describe("B32 — the director fires each cue on time and leaves nothing behind", () => {
  it("freezes FX visual time during hit-stop and resumes from the remaining lifetime", () => {
    const h = harness();
    h.director.play([{ kind: "splat", tone: "damage", amount: 8, at: at("card-a"), delayMs: 0, durationMs: 100 }]);
    h.frame(T0);
    expect(h.root.childElementCount).toBe(1);

    h.director.pause();
    h.frame(T0 + 500);
    expect(h.root.childElementCount, "the elapsed wall time must not age a frozen visual").toBe(1);
    h.director.resume();
    h.frame(T0 + 599);
    expect(h.root.childElementCount).toBe(1);
    h.frame(T0 + 600);
    expect(h.root.childElementCount).toBe(0);
  });

  it("R200 every cue of an entry is gone D + FX_MAX_TAIL_MS after the entry started: no activity, no particle, an empty DOM root", () => {
    const h = harness();
    h.director.play(entryCues());
    h.frame(T0);

    h.pumpTo(T0 + 200);
    expect(h.director.active()).toBeGreaterThan(0);
    expect(h.director.particles()).toBeGreaterThan(0);
    expect(h.root.childElementCount).toBeGreaterThan(0);
    expect(h.sink.applies().length).toBeGreaterThan(0);

    h.pumpTo(T0 + D + FX_MAX_TAIL_MS);
    expect(h.director.active()).toBe(0);
    expect(h.director.particles()).toBe(0);
    expect(h.root.childElementCount).toBe(0);
    expect(h.sink.log.at(-1)).toEqual({ kind: "clear" });
  });

  it("B32 a cue that is not due yet measures nothing and shows nothing", () => {
    const h = harness();
    h.director.play([
      { kind: "splat", tone: "damage", amount: 3, at: at("card-a"), delayMs: 100, durationMs: 500 },
      { kind: "burst", preset: "spark", at: at("card-a"), delayMs: 100, count: 12, spread: "point", power: 1 },
      { kind: "shake", trauma: 0.4, delayMs: 100 },
    ]);
    expect(h.measure.calls).toHaveLength(0);

    h.frame(T0 + 50);
    h.frame(T0 + 99);
    expect(h.measure.calls).toHaveLength(0);
    expect(h.root.childElementCount).toBe(0);
    expect(h.director.particles()).toBe(0);
    expect(h.sink.applies()).toHaveLength(0);
    expect(h.director.active()).toBeGreaterThan(0);
  });

  it("B32 a cue fires on the first frame where now >= playTime + delayMs, and its anchor is measured on that frame", () => {
    const h = harness();
    h.director.play([
      { kind: "splat", tone: "damage", amount: 3, at: at("card-a"), delayMs: 100, durationMs: 500 },
      { kind: "burst", preset: "spark", at: at("card-a"), delayMs: 100, count: 12, spread: "point", power: 1 },
      { kind: "shake", trauma: 0.4, delayMs: 100 },
    ]);
    h.frame(T0 + 50);
    h.frame(T0 + 99);
    h.frame(T0 + 100);

    expect(h.root.querySelectorAll('[data-fx="splat"]')).toHaveLength(1);
    expect(h.director.particles()).toBeGreaterThan(0);
    expect(h.sink.applies().length).toBeGreaterThan(0);
    expect(measuredTestids(h.measure.calls)).toContain("card-a");
    expect(h.measure.calls.every((call) => call.at === T0 + 100)).toBe(true);
  });

  it("B32 an anchor is resolved when its cue fires, not when it was played: a box that moved in between is the one used", () => {
    const h = harness();
    h.director.play([{ kind: "splat", tone: "heal", amount: 2, at: at("card-a"), delayMs: 100, durationMs: 400 }]);
    h.frame(T0 + 50);
    h.measure.boxes.set("card-a", MOVED);
    h.frame(T0 + 100);

    const splat = h.root.querySelector<HTMLElement>('[data-fx="splat"]');
    expect(splat).not.toBeNull();
    expect(splat?.style.getPropertyValue("--fx-x").trim()).toBe(`${MOVED.x + MOVED.width / 2}px`);
    expect(splat?.style.getPropertyValue("--fx-y").trim()).toBe(`${MOVED.y + MOVED.height / 2}px`);
  });

  it("B32 a cue whose anchor measures null is skipped, and the cues around it still fire", () => {
    const h = harness();
    h.director.play([
      { kind: "splat", tone: "damage", amount: 5, at: at("card-gone"), delayMs: 0, durationMs: 600 },
      { kind: "burst", preset: "fire", at: at("card-gone"), delayMs: 0, count: 30, spread: "area", power: 1 },
      { kind: "ring", preset: "arcane", at: at("card-gone"), delayMs: 0, durationMs: 400 },
      { kind: "crack", at: at("card-gone"), delayMs: 0, durationMs: 400 },
      { kind: "rays", tone: "holy", at: at("card-gone"), delayMs: 0, durationMs: 600 },
      { kind: "sheen", at: at("card-gone"), delayMs: 0, durationMs: 300 },
      { kind: "arrows", direction: "down", at: at("card-gone"), delayMs: 0, durationMs: 400 },
      { kind: "splat", tone: "damage", amount: 5, at: at("card-a"), delayMs: 0, durationMs: 600 },
    ]);
    h.frame(T0);

    expect(h.root.childElementCount).toBe(1);
    expect(h.root.querySelector('[data-fx="splat"]')?.getAttribute("data-amount")).toBe("-5");
    expect(h.director.particles()).toBe(0);
    expect(h.director.active()).toBe(1);
  });

  it("B32 a projectile or a ghost with either end measuring null is skipped whole", () => {
    const h = harness();
    h.director.play([
      { kind: "projectile", preset: "fire", from: at("hand-you"), to: at("card-gone"), delayMs: 0, flightMs: 200, density: 1 },
      { kind: "projectile", preset: "arcane", from: at("card-gone"), to: at("card-a"), delayMs: 0, flightMs: 200, density: 1 },
      { kind: "ghost", from: at("card-gone"), to: at("hand-you"), delayMs: 0, durationMs: 300 },
      { kind: "ghost", from: at("hand-you"), to: at("card-gone"), delayMs: 0, durationMs: 300 },
    ]);
    h.frame(T0);
    h.pumpTo(T0 + 100);

    expect(h.root.childElementCount).toBe(0);
    expect(h.director.particles()).toBe(0);
    expect(h.director.active()).toBe(0);
  });

  it("B32 a projectile between two measured anchors flies, trails particles and ends", () => {
    const h = harness();
    h.director.play([
      { kind: "projectile", preset: "fire", from: at("hand-you"), to: at("card-a"), delayMs: 0, flightMs: 200, density: 1 },
      { kind: "ghost", from: at("hand-you"), to: at("hero-opponent"), delayMs: 0, durationMs: 300 },
    ]);
    h.frame(T0);
    h.pumpTo(T0 + 100);

    expect(h.director.active()).toBeGreaterThan(0);
    expect(h.director.particles()).toBeGreaterThan(0);
    expect(h.root.querySelectorAll('[data-fx="ghost"]')).toHaveLength(1);

    h.pumpTo(T0 + 200 + FX_MAX_TAIL_MS);
    expect(h.director.active()).toBe(0);
    expect(h.director.particles()).toBe(0);
    expect(h.root.childElementCount).toBe(0);
  });

  it("B32 with no surface, canvas cues (burst, projectile, crack, ring) are dropped while DOM cues still fire", () => {
    const h = harness({ surface: null });
    h.director.play([
      { kind: "burst", preset: "holy", at: at("card-a"), delayMs: 0, count: 40, spread: "area", power: 1 },
      { kind: "projectile", preset: "arcane", from: at("hand-you"), to: at("card-a"), delayMs: 0, flightMs: 200, density: 1 },
      { kind: "crack", at: at("card-a"), delayMs: 0, durationMs: 500 },
      { kind: "ring", preset: "void", at: at("card-a"), delayMs: 0, durationMs: 500 },
      { kind: "splat", tone: "loss", amount: 4, at: at("card-a"), delayMs: 0, durationMs: 600 },
    ]);
    h.frame(T0);
    h.pumpTo(T0 + 50);

    expect(h.director.particles()).toBe(0);
    expect(h.root.querySelectorAll('[data-fx="splat"]')).toHaveLength(1);
    expect(h.director.active()).toBe(1);
  });

  it("B32 a banner and a result need no anchor: they mount even when every testid measures null", () => {
    const h = harness();
    h.measure.boxes.clear();
    h.director.play([
      { kind: "banner", text: "Your turn", tone: "you", delayMs: 0, durationMs: 1400 },
      { kind: "result", outcome: "victory", text: "Victory", delayMs: 0, durationMs: 3200 },
    ]);
    h.frame(T0);

    expect(h.root.querySelectorAll('[data-fx="banner"]')).toHaveLength(1);
    expect(h.root.querySelectorAll('[data-fx="result"]')).toHaveLength(1);
  });

  it("B32 a DOM effect is removed on the first frame where firedAt + durationMs <= now, not before", () => {
    const h = harness();
    h.director.play([{ kind: "sheen", at: at("card-a"), delayMs: 0, durationMs: 400 }]);
    h.frame(T0);
    h.pumpTo(T0 + 395);
    expect(h.root.querySelectorAll('[data-fx="sheen"]')).toHaveLength(1);
    h.pumpTo(T0 + 400);
    expect(h.root.childElementCount).toBe(0);
    expect(h.director.active()).toBe(0);
  });
});

// B33: clear() and a hidden page.
describe("B32 — review fixes: one banner at a time, a quiet canvas, wall-clock ages", () => {
  it("B32 a banner replaces one still fading, so two never read over each other", () => {
    const h = harness();
    h.director.play([{ kind: "banner", text: "No moves left", tone: "muted", delayMs: 0, durationMs: 1_000 }]);
    h.frame(T0);
    h.director.play([{ kind: "banner", text: "Opponent's turn", tone: "opponent", delayMs: 0, durationMs: 1_000 }]);
    h.frame(T0 + 300);
    const banners = h.root.querySelectorAll('[data-fx="banner"]');
    expect(banners).toHaveLength(1);
    expect(banners[0]?.getAttribute("data-text")).toBe("Opponent's turn");
    h.director.play([{ kind: "splat", tone: "damage", amount: 2, at: at("card-a"), delayMs: 0, durationMs: 500 }]);
    h.director.play([{ kind: "banner", text: "Your turn", tone: "you", delayMs: 0, durationMs: 1_000 }]);
    h.frame(T0 + 320);
    expect(h.root.querySelectorAll('[data-fx="banner"]')).toHaveLength(1);
    expect(h.root.querySelectorAll('[data-fx="splat"]')).toHaveLength(1);
  });

  it("R2789000 a callout replaces one of the same keyword over the same unit, and keeps every other", () => {
    const h = harness();
    const callout = (keyword: "Cleave" | "Pierce", card: string, delayMs = 0): FxCue => ({ kind: "callout", keyword, at: at(card), delayMs, durationMs: 600 });
    h.director.play([callout("Cleave", "card-a"), callout("Pierce", "card-a"), callout("Cleave", "hero-opponent")]);
    h.frame(T0);
    expect(h.root.querySelectorAll('[data-fx="callout"]')).toHaveLength(3);
    // A second Cleave over card-a (a Cleave's next neighbour) takes the first's place; the others stay.
    h.director.play([callout("Cleave", "card-a")]);
    h.frame(T0 + 300);
    const shown = [...h.root.querySelectorAll('[data-fx="callout"]')].map((el) => el.getAttribute("data-callout"));
    expect(shown).toHaveLength(3);
    expect(shown.filter((keyword) => keyword === "Cleave")).toHaveLength(2);
    h.pumpTo(T0 + 300 + 600 + 50);
    expect(h.root.querySelectorAll('[data-fx="callout"]')).toHaveLength(0);
    expect(h.director.active()).toBe(0);
  });

  it("dismissBanner takes the turn banner and its rays at once, and leaves everything else", () => {
    const h = harness();
    h.director.play([
      { kind: "banner", text: "Your turn", tone: "you", delayMs: 0, durationMs: 1_400 },
      { kind: "rays", tone: "victory", at: at("card-a"), delayMs: 0, durationMs: 1_400 },
      { kind: "splat", tone: "damage", amount: 2, at: at("card-a"), delayMs: 0, durationMs: 500 },
    ]);
    h.frame(T0);
    expect(h.root.querySelectorAll('[data-fx="banner"]')).toHaveLength(1);
    h.director.dismissBanner();
    expect(h.root.querySelectorAll('[data-fx="banner"]')).toHaveLength(0);
    expect(h.root.querySelectorAll('[data-fx="rays"]')).toHaveLength(0);
    expect(h.root.querySelectorAll('[data-fx="splat"]')).toHaveLength(1);
  });

  it("dismissBanner leaves a result's rays alone: no banner is up during the result", () => {
    const h = harness();
    h.director.play([{ kind: "rays", tone: "victory", at: at("card-a"), delayMs: 0, durationMs: 1_400 }]);
    h.frame(T0);
    h.director.dismissBanner();
    expect(h.root.querySelectorAll('[data-fx="rays"]')).toHaveLength(1);
  });

  it("B32 the canvas is cleared while it shows anything and once after, then left alone", () => {
    const h = harness();
    // Keep the loop awake after drawing ends.
    h.director.play([
      { kind: "burst", preset: "spark", at: at("card-a"), delayMs: 0, count: 10, spread: "point", power: 1 },
      { kind: "banner", text: "Your turn", tone: "you", delayMs: 3_600_000, durationMs: 100 },
    ]);
    h.frame(T0);
    h.pumpTo(T0 + FX_MAX_TAIL_MS + 100);
    expect(h.director.particles()).toBe(0);
    const settled = h.surface.clears();
    expect(settled).toBeGreaterThan(0);
    h.pumpTo(T0 + FX_MAX_TAIL_MS + 1_000);
    expect(h.surface.clears()).toBe(settled);
  });

  it("R200 a stalled frame ages particles, shapes and the shake by the real time that passed", () => {
    const h = harness();
    h.director.play(entryCues());
    h.frame(T0);
    h.frame(T0 + 200);
    expect(h.director.particles()).toBeGreaterThan(0);
    // A late frame ages by wall time, not clamped dt.
    h.frame(T0 + 200 + D + FX_MAX_TAIL_MS);
    expect(h.director.particles()).toBe(0);
    expect(h.director.active()).toBe(0);
  });
});

describe("B33 — clear() and visibility", () => {
  it("B33 clear() removes every pending cue, DOM effect, particle and projectile at once and clears the shake sink", () => {
    const h = harness();
    h.director.play(entryCues());
    h.frame(T0);
    h.pumpTo(T0 + 200);
    expect(h.director.active()).toBeGreaterThan(0);
    expect(h.director.particles()).toBeGreaterThan(0);
    expect(h.root.childElementCount).toBeGreaterThan(0);

    h.director.clear();

    expect(h.director.active()).toBe(0);
    expect(h.director.particles()).toBe(0);
    expect(h.root.childElementCount).toBe(0);
    expect(h.sink.log.at(-1)).toEqual({ kind: "clear" });
  });

  it("B33 a cue still pending when clear() runs never fires afterwards, and the shake never resumes", () => {
    const h = harness();
    h.director.play(entryCues());
    h.frame(T0);
    h.pumpTo(T0 + 200);
    h.director.clear();
    const logged = h.sink.log.length;
    const measured = h.measure.calls.length;

    h.pumpTo(T0 + 3_000);
    expect(h.root.childElementCount).toBe(0);
    expect(h.director.particles()).toBe(0);
    expect(h.director.active()).toBe(0);
    expect(h.sink.log.slice(logged).some((entry) => entry.kind === "apply")).toBe(false);
    expect(h.measure.calls.length).toBe(measured);
  });

  it("B33 play() while the page is hidden drops its cues and requests no frame", () => {
    const h = harness();
    h.visibility.set(true);
    h.director.play(entryCues());

    expect(h.director.active()).toBe(0);
    expect(h.frames.pending()).toBe(0);

    h.pumpTo(T0 + 500);
    h.visibility.set(false);
    h.pumpTo(T0 + 3_000);
    expect(h.root.childElementCount).toBe(0);
    expect(h.director.particles()).toBe(0);
    expect(h.measure.calls).toHaveLength(0);
    expect(h.sink.applies()).toHaveLength(0);
  });

  it("B33 the page turning visible again clears everything that was running when it hid", () => {
    const h = harness();
    h.director.play(entryCues());
    h.frame(T0);
    h.pumpTo(T0 + 200);
    expect(h.root.childElementCount).toBeGreaterThan(0);
    expect(h.director.particles()).toBeGreaterThan(0);

    h.visibility.set(true);
    h.clock.advance(5_000);
    h.visibility.set(false);

    expect(h.director.active()).toBe(0);
    expect(h.director.particles()).toBe(0);
    expect(h.root.childElementCount).toBe(0);
    expect(h.sink.log.at(-1)).toEqual({ kind: "clear" });
  });

  it("B33 after clear() the director plays new cues normally", () => {
    const h = harness();
    h.director.play(entryCues());
    h.frame(T0);
    h.pumpTo(T0 + 100);
    h.director.clear();

    h.director.play([{ kind: "splat", tone: "heal", amount: 6, at: at("card-a"), delayMs: 0, durationMs: 500 }]);
    h.frame(h.clock.now() + STEP);
    expect(h.root.querySelectorAll('[data-fx="splat"]')).toHaveLength(1);
    expect(h.root.querySelector('[data-fx="splat"]')?.getAttribute("data-amount")).toBe("+6");
  });
});

describe("Issue #7051 — a mounted splat reads the reader's digits", () => {
  it("Issue #7051 a mounted damage splat reads the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const h = harness();
      h.director.play([{ kind: "splat", tone: "damage", amount: 5, at: at("card-a"), delayMs: 0, durationMs: 600 }]);
      h.frame(T0);
      expect(h.root.querySelector('[data-fx="splat"]')?.getAttribute("data-amount")).toBe(`-${arabicDigits(5)}`);
    } finally {
      restore();
    }
  });
});

// B34: capacity and adaptive quality on slow frames.

/** Keeps the frame loop awake without drawing. */
function keepBusy(director: FxDirector): void {
  director.play([{ kind: "banner", text: "Your turn", tone: "you", delayMs: 3_600_000, durationMs: 100 }]);
}

const halved = (capacity: number): number => Math.max(FX_PARTICLE_CAP_MIN, Math.floor(capacity / 2));

describe("B34 — particle capacity", () => {
  it("B34 capacityFor gives a phone the mobile cap and a desktop the full cap", () => {
    expect(capacityFor(390)).toBe(FX_PARTICLE_CAP_MOBILE);
    expect(capacityFor(1280)).toBe(FX_PARTICLE_CAP);
  });

  it("B34 capacityFor switches exactly at FX_MOBILE_WIDTH: one pixel narrower is a phone", () => {
    expect(capacityFor(FX_MOBILE_WIDTH - 1)).toBe(FX_PARTICLE_CAP_MOBILE);
    expect(capacityFor(FX_MOBILE_WIDTH)).toBe(FX_PARTICLE_CAP);
  });

  it("B34 a director starts at the capacity it was given", () => {
    expect(harness().director.capacity()).toBe(FX_PARTICLE_CAP);
    expect(harness({ capacity: capacityFor(390) }).director.capacity()).toBe(FX_PARTICLE_CAP_MOBILE);
  });

  /** Learns 60 Hz through an ignored wake frame plus one steady window. */
  function settleOn60Hz(h: ReturnType<typeof harness>): void {
    h.frameEvery(16, FX_ADAPT_WINDOW + 1);
    expect(h.director.capacity()).toBe(FX_PARTICLE_CAP);
  }

  const framesToTrip = (ms: number, slowMs: number): number => Math.floor((FX_ADAPT_WINDOW * slowMs) / ms) + 1;

  it("B34 on a 60 Hz display, 40 ms frames halve the capacity once a window's worth of time runs slow, down to FX_PARTICLE_CAP_MIN", () => {
    const h = harness();
    keepBusy(h.director);
    settleOn60Hz(h);

    const trip = framesToTrip(40, FX_ADAPT_SLOW_MS);
    h.frameEvery(40, trip - 1);
    expect(h.director.capacity()).toBe(FX_PARTICLE_CAP);
    h.frameEvery(40, 1);
    const once = halved(FX_PARTICLE_CAP);
    expect(h.director.capacity()).toBe(once);

    h.frameEvery(40, trip);
    expect(h.director.capacity()).toBe(halved(once));

    h.frameEvery(40, FX_ADAPT_WINDOW * 6);
    expect(h.director.capacity()).toBe(FX_PARTICLE_CAP_MIN);
  });

  it("B34 fast frames never lower the capacity", () => {
    const h = harness();
    keepBusy(h.director);
    h.frameEvery(16, FX_ADAPT_WINDOW * 5);
    expect(h.director.capacity()).toBe(FX_PARTICLE_CAP);
  });

  it("B34 a steady 30 Hz display is not load: 33.4 ms frames never lower the capacity, 15 fps on it does", () => {
    const steady = harness({ capacity: capacityFor(390) });
    keepBusy(steady.director);
    steady.frameEvery(33.4, FX_ADAPT_WINDOW * 10);
    expect(steady.director.capacity()).toBe(FX_PARTICLE_CAP_MOBILE);

    const struggling = harness({ capacity: capacityFor(390) });
    keepBusy(struggling.director);
    struggling.frameEvery(33.4, FX_ADAPT_WINDOW + 1);
    struggling.frameEvery(66.8, FX_ADAPT_WINDOW);
    expect(struggling.director.capacity()).toBe(halved(FX_PARTICLE_CAP_MOBILE));
  });

  it("B34 a window at exactly FX_ADAPT_SLOW_MS a frame does not count as slow; one millisecond more does", () => {
    const steady = harness();
    keepBusy(steady.director);
    settleOn60Hz(steady);
    steady.frameEvery(FX_ADAPT_SLOW_MS, FX_ADAPT_WINDOW * 3);
    expect(steady.director.capacity()).toBe(FX_PARTICLE_CAP);

    const slow = harness();
    keepBusy(slow.director);
    settleOn60Hz(slow);
    slow.frameEvery(FX_ADAPT_SLOW_MS + 1, FX_ADAPT_WINDOW);
    expect(slow.director.capacity()).toBe(halved(FX_PARTICLE_CAP));
  });

  it("B34 the slow-frame test reads the raw frame time, not the clamped dt, and a stall trips it at once", () => {
    const h = harness();
    keepBusy(h.director);
    settleOn60Hz(h);
    h.frameEvery(FX_MAX_DT_MS * 6, 3);
    expect(h.director.capacity()).toBe(halved(FX_PARTICLE_CAP));
  });

  it("B34 the first frame after a wake is timed from the wake and counts for nothing", () => {
    const h = harness();
    keepBusy(h.director);
    h.frame(T0 + 5_000);
    h.frameEvery(16, 3);
    expect(h.director.capacity()).toBe(FX_PARTICLE_CAP);
  });

  it("B34 a lowered capacity doubles back after healthy windows, and never past the one it started at", () => {
    const h = harness();
    keepBusy(h.director);
    settleOn60Hz(h);
    h.frameEvery(40, framesToTrip(40, FX_ADAPT_SLOW_MS));
    expect(h.director.capacity()).toBe(halved(FX_PARTICLE_CAP));

    h.frameEvery(16, FX_ADAPT_WINDOW * FX_ADAPT_RECOVER_WINDOWS - 1);
    expect(h.director.capacity()).toBe(halved(FX_PARTICLE_CAP));
    h.frameEvery(16, 1);
    expect(h.director.capacity()).toBe(FX_PARTICLE_CAP);

    h.frameEvery(16, FX_ADAPT_WINDOW * FX_ADAPT_RECOVER_WINDOWS * 4);
    expect(h.director.capacity()).toBe(FX_PARTICLE_CAP);
  });

  it("B34 once the capacity is lowered, a huge burst never holds more live particles than it", () => {
    const h = harness();
    keepBusy(h.director);
    settleOn60Hz(h);
    h.frameEvery(40, FX_ADAPT_WINDOW * 8);
    expect(h.director.capacity()).toBe(FX_PARTICLE_CAP_MIN);

    h.director.play([
      { kind: "burst", preset: "confetti", at: at("card-a"), delayMs: 0, count: FX_PARTICLE_CAP * 3, spread: "area", power: 1 },
    ]);
    h.frame(h.clock.now() + 16);
    expect(h.director.particles()).toBeGreaterThan(0);
    expect(h.director.particles()).toBeLessThanOrEqual(h.director.capacity());
  });
});

describe("R3351000 the living game's shared shed order", () => {
  /** Slow 40 ms frames that trip one window, B34's shape. */
  const trip = Math.floor((FX_ADAPT_WINDOW * FX_ADAPT_SLOW_MS) / 40) + 1;

  function settled(h: ReturnType<typeof harness>): void {
    keepBusy(h.director);
    h.frameEvery(16, FX_ADAPT_WINDOW + 1);
    expect(h.director.shedLevel()).toBe(SHED_FULL);
  }

  /** One slow window per stage, until the director stands at `stage` (R5390000's order). */
  function shedTo(h: ReturnType<typeof harness>, stage: number): void {
    while (h.director.shedLevel() < stage) h.frameEvery(40, trip);
    expect(h.director.shedLevel()).toBe(stage);
  }

  /** Healthy frames, one stage's recovery: FX_ADAPT_RECOVER_WINDOWS windows. */
  function recoverOne(h: ReturnType<typeof harness>): void {
    h.frameEvery(16, FX_ADAPT_WINDOW * FX_ADAPT_RECOVER_WINDOWS);
  }

  const TINT = { rim: "#ffffff", core: "#000000", glow: "#ff0000" };

  it("R3351000 R5390000 a forced slow frame sheds the looping decorations first, then motes, while the beats still play", () => {
    const h = harness();
    settled(h);
    const bursts: FxCue[] = [
      { kind: "burst", preset: "spark", at: at("card-a"), delayMs: 0, count: 24, spread: "point", power: 1 },
      { kind: "burst", preset: "dust", at: at("card-a"), delayMs: 0, count: 1, spread: "point", power: 1 },
    ];
    // The decoration stages leave every mote whole.
    for (const stage of [SHED_LOOPS, SHED_STILL]) {
      shedTo(h, stage);
      h.director.play(bursts);
      h.frame(h.clock.now() + STEP);
      expect(h.director.particles()).toBe(24 + 1);
      h.director.clear();
    }
    shedTo(h, SHED_MOTES);
    // Mote emission halves, but every burst still throws at least one mote.
    h.director.play(bursts);
    h.frame(h.clock.now() + STEP);
    expect(h.director.particles()).toBe(12 + 1);
  });

  it("R3351000 R5390000 further slow windows shed the stills, motes, far auras, then faces, and healthy windows recover one stage at a time", () => {
    const h = harness();
    settled(h);
    for (const stage of [SHED_LOOPS, SHED_STILL, SHED_MOTES, SHED_AURAS, SHED_FACES]) shedTo(h, stage);
    // Past the last stage nothing more sheds.
    h.frameEvery(40, trip);
    expect(h.director.shedLevel()).toBe(SHED_FACES);

    for (const stage of [SHED_AURAS, SHED_MOTES, SHED_STILL, SHED_LOOPS, SHED_FULL]) {
      recoverOne(h);
      expect(h.director.shedLevel()).toBe(stage);
    }
    // Full again, healthy frames change nothing.
    recoverOne(h);
    expect(h.director.shedLevel()).toBe(SHED_FULL);
    expect(h.director.capacity()).toBe(FX_PARTICLE_CAP);
  });

  it("R3351000 a set piece's main beats never shed, at any stage", () => {
    const h = harness();
    settled(h);
    shedTo(h, SHED_MAX);
    // Every set piece's beats: a takeover, a fold, a launch, a rift and a title card. They are DOM
    // cues with no particle counts, so emission scaling cannot touch them.
    h.director.play([
      { kind: "takeover", stage: null, look: "prismatic", tint: TINT, at: at("card-a"), landMs: 100, delayMs: 0, durationMs: 1000 },
      { kind: "setPiece", shape: "fold", tint: TINT, spin: 1, side: null, at: at("card-a"), holdMs: 200, delayMs: 0, durationMs: 1000 },
      { kind: "launch", at: at("card-a"), tint: TINT, size: "large", countsMs: [0, 600, 1200], igniteMs: 100, delayMs: 0, durationMs: 1000 },
      { kind: "rift", at: at("card-a"), side: "you", tint: TINT, tearMs: 50, flareMs: 150, delayMs: 0, durationMs: 1000 },
      { kind: "anomalyTitle", at: at("card-a"), text: "Found", picture: "<svg></svg>", tint: TINT, delayMs: 0, durationMs: 1000 },
    ]);
    h.frame(h.clock.now() + STEP);
    for (const kind of ["takeover", "setPiece", "launch", "rift", "anomalyTitle"]) {
      expect(h.root.querySelectorAll(`[data-fx="${kind}"]`)).toHaveLength(1);
    }
  });

  it("R3351000 disposing a director resets the shared shed level to full", () => {
    const h = harness();
    settled(h);
    shedTo(h, SHED_MAX);
    h.director.dispose();
    expect(h.director.shedLevel()).toBe(SHED_FULL);
    // A director mounted after it starts full too: no cross-route leak.
    expect(harness().director.shedLevel()).toBe(SHED_FULL);
  });

  it("R3351000 an idle shed board recovers to full on healthy frames with no effect work", () => {
    const h = harness();
    settled(h);
    shedTo(h, SHED_MAX);
    h.director.clear();
    expect(h.director.active()).toBe(0);
    // No effect work left, yet the stranded level keeps the loop alive (a director with no steady
    // timers, R5390000) and drains one stage per healthy run, then the loop sleeps again.
    for (const stage of [SHED_AURAS, SHED_MOTES, SHED_STILL, SHED_LOOPS, SHED_FULL]) {
      recoverOne(h);
      expect(h.director.shedLevel()).toBe(stage);
    }
    expect(h.frames.pending()).toBe(0);
  });

  it("R3606000 R5390000 a desktop director sheds loops, stills, motes, far auras, then faces, and recovers one stage per healthy run", () => {
    const h = harness();
    settled(h);
    for (const stage of [SHED_LOOPS, SHED_STILL, SHED_MOTES, SHED_AURAS, SHED_FACES]) shedTo(h, stage);
    // Past the last stage nothing more sheds.
    h.frameEvery(40, trip);
    expect(h.director.shedLevel()).toBe(SHED_FACES);

    for (const stage of [SHED_AURAS, SHED_MOTES, SHED_STILL, SHED_LOOPS, SHED_FULL]) {
      recoverOne(h);
      expect(h.director.shedLevel()).toBe(stage);
    }
    expect(h.director.capacity()).toBe(FX_PARTICLE_CAP);
  });

  it("R3606000 healthy desktop frames at the display's refresh never leave full", () => {
    const h = harness();
    settled(h);
    h.frameEvery(16, FX_ADAPT_WINDOW * 5);
    expect(h.director.shedLevel()).toBe(SHED_FULL);
    expect(h.director.capacity()).toBe(FX_PARTICLE_CAP);
  });

  it("R3606000 a desktop shed still plays a set piece's main beats", () => {
    const h = harness();
    settled(h);
    shedTo(h, SHED_MAX);
    // Every set piece's beats: a takeover, a fold, a launch, a rift and a title card. They are DOM
    // cues with no particle counts, so emission scaling cannot touch them.
    h.director.play([
      { kind: "takeover", stage: null, look: "prismatic", tint: TINT, at: at("card-a"), landMs: 100, delayMs: 0, durationMs: 1000 },
      { kind: "setPiece", shape: "fold", tint: TINT, spin: 1, side: null, at: at("card-a"), holdMs: 200, delayMs: 0, durationMs: 1000 },
      { kind: "launch", at: at("card-a"), tint: TINT, size: "large", countsMs: [0, 600, 1200], igniteMs: 100, delayMs: 0, durationMs: 1000 },
      { kind: "rift", at: at("card-a"), side: "you", tint: TINT, tearMs: 50, flareMs: 150, delayMs: 0, durationMs: 1000 },
      { kind: "anomalyTitle", at: at("card-a"), text: "Found", picture: "<svg></svg>", tint: TINT, delayMs: 0, durationMs: 1000 },
    ]);
    h.frame(h.clock.now() + STEP);
    for (const kind of ["takeover", "setPiece", "launch", "rift", "anomalyTitle"]) {
      expect(h.root.querySelectorAll(`[data-fx="${kind}"]`)).toHaveLength(1);
    }
  });
});

describe("R3674000 a slow moment sheds within it", () => {
  /** A display learned at `ms` a frame (B34) through an ignored wake frame and one healthy window, the stage still full. */
  function settledAt(h: ReturnType<typeof harness>, ms: number): void {
    keepBusy(h.director);
    h.frameEvery(ms, FX_ADAPT_WINDOW + 1);
    expect(h.director.shedLevel()).toBe(0);
  }

  it("R3674000 FX_ADAPT_MOMENT_WINDOW frames over FX_PHONE_FRAME_BUDGET_MS shed one stage, the capacity left to the slow window", () => {
    // On every viewport: a desktop's director and a phone's.
    for (const capacity of [FX_PARTICLE_CAP, capacityFor(390)]) {
      resetShedForTests();
      const h = harness({ capacity });
      settledAt(h, 16);
      const slow = FX_PHONE_FRAME_BUDGET_MS + 10;
      h.frameEvery(slow, FX_ADAPT_MOMENT_WINDOW - 1);
      expect(h.director.shedLevel()).toBe(0);
      h.frameEvery(slow, 1);
      expect(h.director.shedLevel()).toBe(1);
      expect(h.director.capacity()).toBe(capacity);
      h.director.dispose();
    }
  });

  it("R3674000 a run at exactly FX_PHONE_FRAME_BUDGET_MS sheds nothing; one millisecond more does", () => {
    const h = harness();
    // A 30 Hz display, whose slow window lets these frames by.
    settledAt(h, FX_ADAPT_DISPLAY_MAX_MS);
    h.frameEvery(FX_PHONE_FRAME_BUDGET_MS, FX_ADAPT_MOMENT_WINDOW);
    expect(h.director.shedLevel()).toBe(0);
    h.frameEvery(FX_PHONE_FRAME_BUDGET_MS, FX_ADAPT_MOMENT_WINDOW - 1);
    h.frameEvery(FX_PHONE_FRAME_BUDGET_MS + 1, 1);
    expect(h.director.shedLevel()).toBe(1);
    expect(h.director.capacity()).toBe(FX_PARTICLE_CAP);
  });

  it("R3674000 a slow moment sheds before its slow window would, and a run and a window that end on one frame shed one stage", () => {
    const h = harness();
    settledAt(h, FX_ADAPT_DISPLAY_MAX_MS);
    // Frames slow enough that the window trips on the second run's last frame.
    const slow = Math.floor((FX_ADAPT_WINDOW * FX_ADAPT_DISPLAY_MAX_MS * FX_ADAPT_SLOW_FACTOR) / (2 * FX_ADAPT_MOMENT_WINDOW)) + 1;
    h.frameEvery(slow, FX_ADAPT_MOMENT_WINDOW);
    expect(h.director.shedLevel()).toBe(1);
    expect(h.director.capacity()).toBe(FX_PARTICLE_CAP);
    h.frameEvery(slow, FX_ADAPT_MOMENT_WINDOW);
    expect(h.director.capacity()).toBe(halved(FX_PARTICLE_CAP));
    expect(h.director.shedLevel()).toBe(2);
    // Healthy windows still recover one stage at a time.
    h.frameEvery(FX_ADAPT_DISPLAY_MAX_MS, FX_ADAPT_WINDOW * FX_ADAPT_RECOVER_WINDOWS);
    expect(h.director.shedLevel()).toBe(1);
  });
});

describe("R5390000 a quiet board is sampled too", () => {
  /** Slow 40 ms frames that trip one window of a learned 16 ms display (R3351000's shape). */
  const trip = Math.floor((FX_ADAPT_WINDOW * FX_ADAPT_SLOW_MS) / 40) + 1;
  type Rig = ReturnType<typeof harness>;

  /** One steady window of `ms` frames: the timer fires, then the wake frame and the window's FX_ADAPT_WINDOW frames, or `frames` of them. */
  function window(h: Rig, timers: ReturnType<typeof fakeTimers>, ms: number, frames = FX_ADAPT_WINDOW + 1): void {
    timers.fire();
    h.frameEvery(ms, frames);
  }

  /** A first healthy window learns the display's 16 ms and leaves the board at full. */
  function learned(): { h: Rig; timers: ReturnType<typeof fakeTimers> } {
    const timers = fakeTimers();
    const h = harness({ timers: timers.source });
    window(h, timers, 16);
    expect(h.director.shedLevel()).toBe(SHED_FULL);
    return { h, timers };
  }

  it("R5390000 one timer is armed at FX_STEADY_INTERVAL_MS and no frame is requested while the board is quiet", () => {
    const timers = fakeTimers();
    const h = harness({ timers: timers.source });
    expect(timers.pending()).toBe(1);
    expect(timers.delays()).toEqual([FX_STEADY_INTERVAL_MS]);
    expect(h.frames.requests()).toBe(0);
    h.clock.advance(60_000);
    expect(h.frames.requests()).toBe(0);
  });

  it("R5390000 a steady window ends with its FX_ADAPT_WINDOW frames: nothing is requested between windows, and the timer stays armed", () => {
    const timers = fakeTimers();
    const h = harness({ timers: timers.source });
    timers.fire();
    // The timer wakes the one frame loop, and re-arms itself at once.
    expect(h.frames.pending()).toBe(1);
    expect(timers.pending()).toBe(1);
    h.frameEvery(16, FX_ADAPT_WINDOW);
    expect(h.frames.pending(), "the window's last frame is still to come").toBe(1);
    h.frameEvery(16, 1);
    expect(h.frames.pending()).toBe(0);
    expect(timers.pending()).toBe(1);
    const requested = h.frames.requests();
    h.clock.advance(FX_STEADY_INTERVAL_MS * 4);
    expect(h.frames.pending()).toBe(0);
    expect(h.frames.requests()).toBe(requested);
    expect(h.root.childElementCount).toBe(0);
    expect(h.surface.clears()).toBe(0);
  });

  it("R5390000 a slow steady window sheds one stage deeper on its 20th frame, further slow windows walk the ladder and healthy windows recover it", () => {
    const { h, timers } = learned();
    // 19 frames of 40 ms: the wake frame (judged by nothing) and 18 that sum to the slow threshold, not past it.
    timers.fire();
    h.frameEvery(40, trip);
    expect(h.director.shedLevel()).toBe(SHED_FULL);
    h.frameEvery(40, 1);
    expect(h.director.shedLevel()).toBe(SHED_LOOPS);
    expect(h.frames.pending(), "a tripped window ends").toBe(0);
    expect(h.director.capacity()).toBe(halved(FX_PARTICLE_CAP));

    for (const stage of [SHED_STILL, SHED_MOTES, SHED_AURAS, SHED_FACES]) {
      window(h, timers, 40, trip + 1);
      expect(h.director.shedLevel()).toBe(stage);
      expect(h.frames.pending()).toBe(0);
    }
    // Past the last stage nothing more sheds.
    window(h, timers, 40, trip + 1);
    expect(h.director.shedLevel()).toBe(SHED_FACES);

    for (const stage of [SHED_AURAS, SHED_MOTES, SHED_STILL, SHED_LOOPS, SHED_FULL]) {
      for (let healthy = 1; healthy <= FX_ADAPT_RECOVER_WINDOWS; healthy += 1) {
        expect(h.director.shedLevel(), `window ${healthy} of the recovery to ${stage}`).toBe(stage + 1);
        window(h, timers, 16);
        expect(h.frames.pending(), "nothing is requested between windows").toBe(0);
      }
      expect(h.director.shedLevel()).toBe(stage);
    }
    expect(h.director.capacity()).toBe(FX_PARTICLE_CAP);
    // Full again, healthy windows change nothing.
    window(h, timers, 16);
    expect(h.director.shedLevel()).toBe(SHED_FULL);
  });

  it("R5390000 two frames a blocked page apart shed the first stage on a director that has learned no display yet", () => {
    const timers = fakeTimers();
    const h = harness({ timers: timers.source });
    timers.fire();
    h.frameEvery(16, 1);
    expect(h.director.shedLevel()).toBe(SHED_FULL);
    h.frameEvery(Math.floor(FX_ADAPT_WINDOW * FX_ADAPT_DISPLAY_MAX_MS * FX_ADAPT_SLOW_FACTOR) + 1, 1);
    expect(h.director.shedLevel()).toBe(SHED_LOOPS);
    expect(h.frames.pending()).toBe(0);
  });

  it("R5390000 a steady window adds no second frame request while the effects loop is running", () => {
    const timers = fakeTimers();
    const h = harness({ timers: timers.source });
    keepBusy(h.director);
    expect(h.frames.pending()).toBe(1);
    const requested = h.frames.requests();
    timers.fire();
    expect(h.frames.requests()).toBe(requested);
    expect(h.frames.pending()).toBe(1);
    expect(timers.pending()).toBe(1);
    // The loop samples on its own: a slow busy window sheds as it did before.
    h.frameEvery(16, FX_ADAPT_WINDOW + 1);
    h.frameEvery(40, trip);
    expect(h.director.shedLevel()).toBe(SHED_LOOPS);
  });

  it("R5390000 a shed stage no longer keeps a director's loop alive: its steady windows drain it", () => {
    const timers = fakeTimers();
    const h = harness({ timers: timers.source });
    keepBusy(h.director);
    h.frameEvery(16, FX_ADAPT_WINDOW + 1);
    h.frameEvery(40, trip);
    expect(h.director.shedLevel()).toBe(SHED_LOOPS);
    h.director.clear();
    h.frameEvery(16, 1);
    expect(h.frames.pending()).toBe(0);
  });

  it("R5390000 a timer that fires on a hidden page opens no window and arms nothing; turning visible arms it again", () => {
    const timers = fakeTimers();
    const h = harness({ timers: timers.source });
    h.visibility.set(true);
    timers.fire();
    expect(h.frames.requests()).toBe(0);
    expect(timers.pending()).toBe(0);
    h.visibility.set(false);
    expect(timers.pending()).toBe(1);
    expect(timers.delays()).toEqual([FX_STEADY_INTERVAL_MS, FX_STEADY_INTERVAL_MS]);
    // Back before the armed timer fired: the one timer stays, never a second.
    h.visibility.set(true);
    h.visibility.set(false);
    expect(timers.pending()).toBe(1);
    expect(timers.delays()).toHaveLength(2);
  });

  it("R5390000 a director created on a hidden page arms its timer when the page shows", () => {
    const timers = fakeTimers();
    const hidden = fakeVisibility();
    hidden.set(true);
    const h = harness({ timers: timers.source, visibility: hidden.source });
    expect(timers.pending()).toBe(0);
    hidden.set(false);
    expect(timers.pending()).toBe(1);
    timers.fire();
    expect(h.frames.pending()).toBe(1);
  });

  it("R5390000 a hidden page ends a window in flight, and the next window starts clean and runs whole", () => {
    const timers = fakeTimers();
    const h = harness({ timers: timers.source });
    timers.fire();
    h.frameEvery(16, 3);
    h.visibility.set(true);
    h.visibility.set(false);
    expect(h.frames.pending(), "turning visible requests nothing").toBe(0);
    window(h, timers, 16);
    expect(h.frames.pending()).toBe(0);
    expect(h.director.shedLevel()).toBe(SHED_FULL);
    // The 3 frames the hidden page cut off count for nothing: a slow window still sheds on its own 20th frame.
    window(h, timers, 40, trip);
    expect(h.director.shedLevel()).toBe(SHED_FULL);
    h.frameEvery(40, 1);
    expect(h.director.shedLevel()).toBe(SHED_LOOPS);
  });

  it("R5390000 a paused director opens no window, and a window open at the pause does not strand the next", () => {
    const timers = fakeTimers();
    const h = harness({ timers: timers.source });
    h.director.pause();
    timers.fire();
    expect(h.frames.requests()).toBe(0);
    expect(timers.pending()).toBe(1);
    h.director.resume();
    timers.fire();
    h.frameEvery(16, 2);
    h.director.pause();
    h.frameEvery(16, 1);
    expect(h.frames.pending(), "a paused frame judges nothing and ends the window").toBe(0);
    h.director.resume();
    timers.fire();
    expect(h.frames.pending()).toBe(1);
  });

  it("R5390000 disposing a director clears its timer and requests nothing", () => {
    const timers = fakeTimers();
    const h = harness({ timers: timers.source });
    timers.fire();
    h.director.dispose();
    expect(timers.pending()).toBe(0);
    expect(h.frames.pending()).toBe(0);
    h.visibility.set(true);
    h.visibility.set(false);
    expect(timers.pending(), "a disposed director's visibility listener is gone").toBe(0);
  });

  it("R5390000 a director with no timers samples no quiet board and requests nothing at creation", () => {
    const h = harness();
    expect(h.frames.requests()).toBe(0);
    h.clock.advance(60_000);
    expect(h.frames.requests()).toBe(0);
  });
});

describe("B35 — the shake goes through the sink", () => {
  it("B35 a shake cue drives the sink with offsets bounded by trauma², then clears it once when the trauma is spent", () => {
    const h = harness();
    const trauma = 0.5;
    h.director.play([{ kind: "shake", trauma, delayMs: 0 }]);
    h.frame(T0);
    h.pumpTo(T0 + 1_000);

    const applies = h.sink.applies();
    expect(applies.length).toBeGreaterThan(1);
    const maxPx = FX_SHAKE_MAX_PX * trauma * trauma + 1e-9;
    const maxDeg = FX_SHAKE_MAX_DEG * trauma * trauma + 1e-9;
    for (const offset of applies) {
      expect(Math.abs(offset.x)).toBeLessThanOrEqual(maxPx);
      expect(Math.abs(offset.y)).toBeLessThanOrEqual(maxPx);
      expect(Math.abs(offset.angle)).toBeLessThanOrEqual(maxDeg);
    }
    expect(applies.some((offset) => offset.x !== 0 || offset.y !== 0 || offset.angle !== 0)).toBe(true);

    let lastApply = -1;
    h.sink.log.forEach((entry, index) => {
      if (entry.kind === "apply") lastApply = index;
    });
    expect(h.sink.log.slice(lastApply + 1)).toContainEqual({ kind: "clear" });
    expect(h.director.active()).toBe(0);
  });

  it("B35 a running shake counts as one unit of activity until it decays", () => {
    const h = harness();
    h.director.play([{ kind: "shake", trauma: 0.5, delayMs: 0 }]);
    h.frame(T0);
    h.pumpTo(T0 + 50);
    expect(h.director.active()).toBe(1);
    h.pumpTo(T0 + 1_000);
    expect(h.director.active()).toBe(0);
  });

  it("B35 the director never writes the board element itself; only the sink hears about the shake", () => {
    const board = document.createElement("div");
    board.setAttribute("data-testid", "board");
    document.body.appendChild(board);

    const h = harness();
    h.director.play([{ kind: "shake", trauma: 1, delayMs: 0 }]);
    h.frame(T0);
    h.pumpTo(T0 + 200);

    expect(h.sink.applies().length).toBeGreaterThan(0);
    expect(board.getAttribute("style")).toBeNull();
  });

  it("B35 cues without a shake never apply an offset", () => {
    const h = harness();
    h.director.play(entryCues().filter((cue) => cue.kind !== "shake"));
    h.frame(T0);
    h.pumpTo(T0 + D + FX_MAX_TAIL_MS);
    expect(h.sink.applies()).toHaveLength(0);
  });
});

// B41: flash presets bloom at their origin.
describe("B41 — bursts of a flash preset bloom at their origin", () => {
  it("B41 a spark burst leaves a bloom running after its particles are counted, and it is gone within the preset's flash time", () => {
    const flashMs = PARTICLE_PRESETS.spark.flash?.ms ?? 0;
    expect(flashMs).toBeGreaterThan(0);
    const h = harness();
    h.director.play([{ kind: "burst", preset: "spark", at: at("card-a"), delayMs: 0, count: 24, spread: "point", power: 1 }]);
    h.frame(T0);
    expect(h.director.active()).toBe(1);
    expect(h.director.particles()).toBe(24);
    h.pumpTo(T0 + flashMs);
    expect(h.director.active()).toBe(0);
  });

  it("#1447 the director forwards a burst palette to its particles and bloom", () => {
    const palette = ["#102030", "#778899", "#ff00aa"];
    const spec = PARTICLE_PRESETS.spark;
    const flashMs = spec.flash?.ms ?? 0;
    const play = (colors?: readonly string[]) => {
      const h = harness();
      h.director.play([
        { kind: "burst", preset: "spark", at: at("card-a"), delayMs: 0, count: 24, spread: "point", power: 1, ...(colors === undefined ? {} : { colors }) },
      ]);
      h.frame(T0);
      h.frame(T0 + STEP);
      const emitted = h.director.particles();
      h.pumpTo(T0 + flashMs - STEP);
      const bloomRunning = h.director.active();
      h.pumpTo(T0 + flashMs);
      const bloomGone = h.director.active();
      return { h, emitted, bloomRunning, bloomGone };
    };

    const plain = play();
    const tinted = play(palette);

    // jsdom gives particles no sprites, so they draw as arcs, in the palette's colors only.
    const particleFills = tinted.h.surface.fills.filter((fill): fill is string => typeof fill === "string");
    expect(particleFills.length).toBeGreaterThan(0);
    for (const fill of particleFills) expect(palette).toContain(fill);
    expect(tinted.h.surface.stops.some((c) => c.startsWith("rgba(16, 32, 48"))).toBe(true);
    expect(tinted.h.surface.stops.some((c) => c.startsWith("rgba(255, 0, 170"))).toBe(true);
    expect(tinted.h.surface.stops.some((c) => c.startsWith("rgba(255, 163, 71"))).toBe(false);

    // The preset's own cue is untouched, and the palette changes neither how many nor how long.
    for (const fill of plain.h.surface.fills.filter((f): f is string => typeof f === "string")) expect(spec.colors).toContain(fill);
    expect(plain.h.surface.stops.some((c) => c.startsWith("rgba(255, 163, 71"))).toBe(true);
    expect(tinted.emitted).toBe(24);
    expect(tinted.emitted).toBe(plain.emitted);
    expect(tinted.bloomRunning).toBe(plain.bloomRunning);
    expect(tinted.bloomGone).toBe(plain.bloomGone);
    expect(tinted.bloomRunning).toBe(1);
    expect(tinted.bloomGone).toBe(0);
  });

  it("B41 a burst of a preset without a flash starts no bloom", () => {
    expect(PARTICLE_PRESETS.dust.flash).toBeUndefined();
    const h = harness();
    h.director.play([{ kind: "burst", preset: "dust", at: at("card-a"), delayMs: 0, count: 12, spread: "area", power: 1 }]);
    h.frame(T0);
    expect(h.director.particles()).toBe(12);
    expect(h.director.active()).toBe(0);
  });

  it("B41 the bloom is painted with lighter blending and a radial gradient", () => {
    const h = harness();
    h.director.play([{ kind: "burst", preset: "gold", at: at("card-a"), delayMs: 0, count: 30, spread: "area", power: 1 }]);
    h.frame(T0);
    h.frame(T0 + STEP);
    expect(h.surface.calls).toContain("createRadialGradient");
    expect(h.surface.calls).toContain("set globalCompositeOperation");
  });
});

describe("#3633 a frame reads every box before it writes", () => {
  /** A harness whose reads (`measure`) log `r` and whose mounts (`appendChild` on the root) log `w`. */
  function logged(over: Partial<FxDirectorOptions> = {}) {
    const log: string[] = [];
    const h = harness({
      measure: (anchor) => {
        log.push("r");
        return anchor.kind === "testid" && anchor.testid === "hero-opponent" ? HERO : CARD;
      },
      ...over,
    });
    const append = h.root.appendChild.bind(h.root);
    h.root.appendChild = <T extends Node>(node: T): T => {
      log.push("w");
      return append(node);
    };
    return { h, log };
  }

  it("#3633 a frame measures every due cue before it mounts any", () => {
    const { h, log } = logged();
    h.director.play([
      { kind: "rays", tone: "legendary", at: at("card-a"), delayMs: 100, durationMs: D },
      { kind: "sheen", at: at("card-a"), delayMs: 100, durationMs: D },
      { kind: "splat", tone: "damage", amount: 8, at: at("card-a"), delayMs: 100, durationMs: D },
      { kind: "burst", preset: "spark", at: at("hero-opponent"), delayMs: 100, count: 24, spread: "point", power: 1 },
    ]);
    h.frame(T0 + 50);
    expect(log).toEqual([]);
    h.frame(T0 + 100);
    expect(log.join("")).toMatch(/^r+w+$/);
    expect(log.join("")).toBe("rrrrwww");
    expect(h.root.childElementCount).toBe(3);
    expect(h.director.particles()).toBeGreaterThan(0);
  });

  it("#3633 a stage cue keeps its place: the cues before it mount first and the cues after it read the board it moved", () => {
    const card = document.createElement("div");
    const { h, log } = logged({ element: (testid) => (testid === "card-b" ? card : null) });
    const set = card.setAttribute.bind(card);
    card.setAttribute = (name: string, value: string): void => {
      if (name === "data-fx-pulled") log.push("s");
      set(name, value);
    };
    h.director.play([
      { kind: "splat", tone: "damage", amount: 8, at: at("card-a"), delayMs: 100, durationMs: D },
      { kind: "pull", testid: "card-b", to: at("card-a"), delayMs: 100, durationMs: D },
      { kind: "sheen", at: at("card-a"), delayMs: 100, durationMs: D },
    ]);
    h.frame(T0 + 100);
    // The splat reads and mounts, the pull reads its centre and moves its card, then the sheen reads and mounts.
    expect(log.join("")).toBe("rwrsrw");
    expect(card.getAttribute("data-fx-pulled")).toBe("true");
  });

  it("#3633 a cue whose life ran out in a stalled tab is neither measured nor mounted, and the cues beside it still are", () => {
    const { h, log } = logged();
    h.director.play([
      { kind: "sheen", at: at("card-a"), delayMs: 0, durationMs: 50 },
      { kind: "splat", tone: "damage", amount: 8, at: at("card-a"), delayMs: 0, durationMs: D },
    ]);
    // The first frame comes after the sheen's life is over.
    h.frame(T0 + 60);
    expect(log.join("")).toBe("rw");
    expect(h.root.querySelectorAll('[data-fx="sheen"]')).toHaveLength(0);
    expect(h.root.querySelectorAll('[data-fx="splat"]')).toHaveLength(1);
  });
});

describe("R4493001 the director's layer budget", () => {
  const PHONE: FxDevice = { width: 390, height: 844, dpr: 3, memoryGb: null };
  const DESKTOP: FxDevice = { width: 1280, height: 800, dpr: 2, memoryGb: 8 };
  const LOW: FxDevice = { width: 1280, height: 800, dpr: 1, memoryGb: FX_LOW_DEVICE_MEMORY_GB };
  const TINT = { rim: "#7c3aed", core: "#1e1b4b", glow: "#c4b5fd" };
  const SLICES = 7;
  const stage: FxTakeoverStage = {
    planes: [],
    name: "Ceaseless Void",
    face: "ink",
    slices: Array.from({ length: SLICES }, (_, i) => ({ image: `url(s${String(i)})`, plane: "far" as const, depth: i / (SLICES - 1) })),
  };
  const TAKEOVER_MS = 1800;
  const takeover = (): FxTakeoverCue => ({ kind: "takeover", stage, look: "void", tint: TINT, at: at("card-a"), landMs: 600, delayMs: 0, durationMs: TAKEOVER_MS });
  const crunch = (delayMs: number): FxSetPieceCue => ({
    kind: "setPiece",
    shape: "crunch",
    tint: TINT,
    spin: 1,
    side: null,
    at: at("card-a"),
    holdMs: 1200,
    delayMs,
    durationMs: 3000,
  });
  const slicesOf = (h: ReturnType<typeof harness>): number => h.root.querySelectorAll(".fx-takeover-plane").length;
  /** As many Big Crunches as leave the phone's budget no room for the takeover with its merged stage, by the director's tables. */
  const crowd = (): number => {
    const budget = layerBudgetScreens(PHONE);
    const merged = cueScreens(takeoverForm(takeover(), TAKEOVER_ARTLESS));
    return Math.floor((budget - merged) / cueScreens(crunch(0))) + 1;
  };

  it("R4493001 a phone mounts at most FX_PHONE_STAGE_LAYERS planes", () => {
    for (const device of [PHONE, { ...PHONE, width: 844, height: 390 }]) {
      const h = harness({ device: () => device });
      h.director.play([takeover()]);
      h.pumpTo(T0 + 20);
      expect(slicesOf(h)).toBe(FX_PHONE_STAGE_LAYERS);
      expect(h.root.querySelectorAll(".fx-takeover-stage")).toHaveLength(1);
    }
  });

  it("R4493001 desktop, and a director with no device, keep every slice", () => {
    for (const over of [{ device: () => DESKTOP }, {}]) {
      const h = harness(over);
      h.director.play([takeover()]);
      h.pumpTo(T0 + 20);
      expect(slicesOf(h)).toBe(SLICES);
    }
  });

  it("R4493001 mounted set pieces that fill the budget make the takeover drop its stage, and every set piece still mounts", () => {
    const n = crowd();
    expect(n).toBeGreaterThanOrEqual(1);
    const h = harness({ device: () => PHONE });
    h.director.play(Array.from({ length: n }, () => crunch(0)));
    h.pumpTo(T0 + 20);
    expect(h.root.querySelectorAll('[data-fx="setPiece"]')).toHaveLength(n);
    h.director.play([takeover()]);
    h.pumpTo(T0 + 40);
    // The takeover still mounts, its dark, sweep, rays and wave: a main beat; only its stage went.
    const mounted = h.root.querySelector('[data-fx="takeover"]');
    expect(mounted).not.toBeNull();
    expect([...(mounted?.children ?? [])].map((child) => child.className)).toEqual(["fx-takeover-dark", "fx-takeover-sweep", "fx-takeover-rays", "fx-takeover-wave"]);
    expect(h.root.querySelectorAll('[data-fx="setPiece"]')).toHaveLength(n);
    // One fewer leaves it room for its merged stage.
    const roomy = harness({ device: () => PHONE });
    roomy.director.play(Array.from({ length: n - 1 }, () => crunch(0)));
    roomy.pumpTo(T0 + 20);
    roomy.director.play([takeover()]);
    roomy.pumpTo(T0 + 40);
    expect(slicesOf(roomy)).toBe(FX_PHONE_STAGE_LAYERS);
  });

  it("R4493001 a pending set piece due before the takeover ends counts; one due after it does not", () => {
    const n = crowd();
    const h = harness({ device: () => PHONE });
    h.director.play([takeover(), ...Array.from({ length: n }, () => crunch(100))]);
    h.pumpTo(T0 + 20);
    expect(h.root.querySelector(".fx-takeover-stage")).toBeNull();
    expect(h.root.querySelector('[data-fx="takeover"]')).not.toBeNull();
    h.pumpTo(T0 + 120);
    expect(h.root.querySelectorAll('[data-fx="setPiece"]')).toHaveLength(n);
    const later = harness({ device: () => PHONE });
    later.director.play([takeover(), ...Array.from({ length: n }, () => crunch(TAKEOVER_MS + 100))]);
    later.pumpTo(T0 + 20);
    expect(slicesOf(later)).toBe(FX_PHONE_STAGE_LAYERS);
  });

  it("R4493001 a budget too full even for the stageless takeover leaves it its dark and its sweep, and the set pieces all mount", () => {
    const budget = layerBudgetScreens(PHONE);
    const n = Math.floor((budget - cueScreens(takeoverForm(takeover(), TAKEOVER_BARE))) / cueScreens(crunch(0))) + 1;
    const h = harness({ device: () => PHONE });
    h.director.play(Array.from({ length: n }, () => crunch(0)));
    h.pumpTo(T0 + 20);
    h.director.play([takeover()]);
    h.pumpTo(T0 + 40);
    const mounted = h.root.querySelector('[data-fx="takeover"]');
    expect([...(mounted?.children ?? [])].map((child) => child.className)).toEqual(["fx-takeover-dark", "fx-takeover-sweep"]);
    expect(h.root.querySelectorAll('[data-fx="setPiece"]')).toHaveLength(n);
  });

  it("R4493001 a takeover still to come counts at its dark and its sweep, and takes its own form when it fires", () => {
    const h = harness({ device: () => PHONE });
    const second = { ...takeover(), delayMs: 100 };
    h.director.play([takeover(), second]);
    h.pumpTo(T0 + 20);
    // The first keeps its rays and wave beside the least the second will hold, though not its stage.
    const [first] = h.root.querySelectorAll('[data-fx="takeover"]');
    const own = (el: Element | undefined): string[] => [...(el?.children ?? [])].map((child) => child.className);
    expect(own(first)).toEqual(["fx-takeover-dark", "fx-takeover-sweep", "fx-takeover-rays", "fx-takeover-wave"]);
    expect(cueScreens(takeoverForm(takeover(), TAKEOVER_BARE)) + cueScreens(takeoverForm(second, TAKEOVER_DARK))).toBeLessThanOrEqual(layerBudgetScreens(PHONE));
    h.pumpTo(T0 + 120);
    // The second, beside the first as it mounted, has room for its dark and its sweep alone.
    const both = h.root.querySelectorAll('[data-fx="takeover"]');
    expect(both).toHaveLength(2);
    expect(own(both[1])).toEqual(["fx-takeover-dark", "fx-takeover-sweep"]);
  });

  it("R4493001 a low-memory 1280x800 device keeps every slice", () => {
    const h = harness({ device: () => LOW });
    h.director.play([takeover()]);
    h.pumpTo(T0 + 20);
    expect(slicesOf(h)).toBe(SLICES);
  });
});

describe("R10184000 a dropped card's effects play where it was let go", () => {
  /** The page's landing ghost, holding the hand card `instanceId` a drag let go. */
  function landed(instanceId: string): HTMLElement {
    const ghost = document.createElement("div");
    ghost.setAttribute("data-testid", LANDING_CARD_TESTID);
    ghost.setAttribute("data-instance-id", instanceId);
    ghost.getBoundingClientRect = () => new DOMRect(600, 400, 88, 120);
    document.body.appendChild(ghost);
    return ghost;
  }
  const at: FxAnchor = { kind: "testid", testid: "hand-card-c11" };
  const cues: FxCue[] = [
    { kind: "burst", preset: "spark", at, delayMs: 0, count: 3, spread: "area", power: 1 },
    { kind: "ring", preset: "spark", at, delayMs: 0, durationMs: 100 },
  ];

  it.each([
    ["c11", 0],
    ["c12", cues.length],
  ])("R10184000 with the ghost of %s up, the burst and ring of c11 measure its hand slot %i times", (ghostOf, slotReads) => {
    const ghost = landed(ghostOf);
    try {
      const reads: FxAnchor[] = [];
      const h = harness({
        measure: (anchor) => {
          reads.push(anchor);
          return { x: 100, y: 600, width: 60, height: 82 };
        },
      });
      h.director.play(cues);
      h.frame(T0);
      expect(h.director.particles()).toBeGreaterThan(0);
      expect(reads).toHaveLength(slotReads);
    } finally {
      ghost.remove();
    }
  });
});
