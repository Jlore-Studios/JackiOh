// R2787000: the motes of every aura that shows, drawn on the aura layer's one canvas. Each aura keeps
// at most its budget of motes inside its box: a begun aura's burst out of the box's centre, a standing
// one's at random places and ages, each drifting by its look, wrapping at the box's edges. An ended
// aura's motes fade over AURA_FADE_OUT_MS. Every random draw comes from the injected `FxRng`, so one
// seed gives the same motes.
//
// R7602000: no tint, no steady glow, no evenly busy box. A standing aura holds at most its budget, but
// no more than its box's area scaled by AURA_MOTE_DENSITY_PER_KPX2, clamped to AURA_MOTES_MIN_PER_AURA
// at the fewest and AURA_MOTES_MAX_PER_AURA at the most, so a board aura is not a smear and a zone aura
// is not empty. No two live motes stand closer than AURA_MOTE_MIN_SPACING_PX (a rejection sample of
// AURA_SPAWN_ATTEMPTS tries from the injected `FxRng`), so open air shows between them, and each mote
// fades in and out over its life rather than popping. Spawning is uneven over time: a dead mote leaves
// an empty slot, a trickle of one lands every AURA_TRICKLE_MIN_MS to AURA_TRICKLE_MAX_MS (shortened as the box's
// target grows, so the count keeps scaling with area), and now and
// then a burst of AURA_BURST_MOTES lands at once from one point or along an edge, with quiet between.
// Every so often the aura pulses: its next pulse fires AURA_PULSE_MIN_MS to AURA_PULSE_MAX_MS after the
// last, flaring the edge from AURA_EDGE_REST_OPACITY for AURA_PULSE_ACTIVE_MS while its ring, growing out
// from the box's centre, brightens the motes it passes. `pulseActive` and `nextPulseIn` expose that rhythm to the layer; `spawns` counts
// every mote landed, so a test can weigh one stretch against another.
//
// R9199000: a `boundary` aura (an `arena` one) also runs energy round its box, in the gap outside it, never
// more than AURA_BOUNDARY_LINE_PX from its edge: fixed arcs that travel by the elapsed time and crackle by
// jitter drawn in `step`, so `draw` takes no draw of its own. A begun one closes in first: two streaks run
// from the top's middle and meet at the bottom's over AURA_FADE_IN_MS, and its motes start on the edges.

import {
  AURA_BOUNDARY_ARC_SHARE,
  AURA_BOUNDARY_ARC_STEPS,
  AURA_BOUNDARY_ARC_WIDTH_PX,
  AURA_BOUNDARY_ARCS,
  AURA_BOUNDARY_CRACKLE_MS,
  AURA_BOUNDARY_LINE_PX,
  AURA_BOUNDARY_REST_OPACITY,
  AURA_BOUNDARY_SPEED,
  AURA_BURST_DECAY,
  AURA_BURST_POINT_CHANCE,
  AURA_BURST_MOTES,
  AURA_BURST_SPEED,
  AURA_EDGE_REST_OPACITY,
  AURA_FADE_IN_MS,
  AURA_FADE_OUT_MS,
  AURA_MOTE_DENSITY_PER_KPX2,
  AURA_MOTE_MIN_SPACING_PX,
  AURA_MOTES_MAX_PER_AURA,
  AURA_MOTES_MIN_PER_AURA,
  AURA_PULSE_ACTIVE_MS,
  AURA_PULSE_BOOST,
  AURA_PULSE_MAX_MS,
  AURA_PULSE_MIN_MS,
  AURA_PULSE_RING_WIDTH,
  AURA_SPAWN_ATTEMPTS,
  AURA_TRICKLE_MAX_MS,
  AURA_TRICKLE_MIN_MS,
} from "../constants.ts";
import type { FlavorColors } from "../flavors.ts";
import type { FxRng } from "../rng.ts";
import type { FxBox } from "../types.ts";
import { auraLookSpec, type AuraLook, type AuraScope } from "./looks.ts";
import type { AuraPhase } from "./plan.ts";

const MS_PER_SECOND = 1000;
const TAU = Math.PI * 2;

/** One aura as the drift draws it; `boundary` for one whose box is a marked line (R9199000). */
export type AuraDriftItem = { key: string; box: FxBox; look: AuraLook; colors: FlavorColors; budget: number; phase: AuraPhase; boundary?: boolean };

type Mote = { x: number; y: number; vx: number; vy: number; bx: number; by: number; size: number; age: number; life: number; color: string };

type Drifting = {
  item: AuraDriftItem;
  motes: Mote[];
  endingMs: number;
  elapsedMs: number;
  nextPulseMs: number;
  pulseStartMs: number;
  nextBurstMs: number;
  nextTrickleMs: number;
  spawned: number;
  /** A boundary's jitter, one offset in [-1, 1] per point of its arcs, redrawn every AURA_BOUNDARY_CRACKLE_MS. */
  crackle: number[];
  nextCrackleMs: number;
  /** When a begun boundary started closing in, in `elapsedMs`; null for one that stood at once. */
  closingFromMs: number | null;
};

export type AuraMote = { x: number; y: number; age: number; life: number };

export type AuraDrift = {
  /** Takes the auras that show now: drops the gone, starts the new, and trims or tops each up to its target. */
  sync(items: readonly AuraDriftItem[]): void;
  /** Moves and ages every mote by `dtMs`. */
  step(dtMs: number): void;
  draw(ctx: CanvasRenderingContext2D): void;
  /** Live motes: of `key`, or of every aura. */
  count(key?: string): number;
  /** The motes of `key`, or of every aura, for tests. */
  motes(key?: string): AuraMote[];
  /** How many auras it draws. */
  size(): number;
  /** Whether `key`'s pulse is flaring now. */
  pulseActive(key: string): boolean;
  /** Ms until `key`'s next pulse fires, or null for no such aura. */
  nextPulseIn(key: string): number | null;
  /** Every mote `key` has landed, initial spawn included, for tests. */
  spawns(key: string): number;
  /** The standing target of `key`'s box: its area scaled and clamped, within its budget, for tests. */
  target(key: string): number;
  clear(): void;
};

/** The box's area in thousands of px², scaled to a mote count and clamped to a per-aura few. */
export function auraAreaTarget(box: FxBox, budget: number): number {
  if (budget <= 0) return 0;
  const raw = Math.floor(((box.width * box.height) / 1000) * AURA_MOTE_DENSITY_PER_KPX2);
  const clamped = Math.max(AURA_MOTES_MIN_PER_AURA, Math.min(AURA_MOTES_MAX_PER_AURA, raw));
  return Math.min(budget, clamped);
}

/** Toroidal distance inside `box`: the wrap the motes move by can only shorten it. */
function spaced(a: { x: number; y: number }, b: { x: number; y: number }, box: FxBox): boolean {
  if (box.width < AURA_MOTE_MIN_SPACING_PX && box.height < AURA_MOTE_MIN_SPACING_PX) return true;
  const dx = Math.abs(a.x - b.x);
  const dy = Math.abs(a.y - b.y);
  const wx = Math.min(dx, Math.max(0, box.width - dx));
  const wy = Math.min(dy, Math.max(0, box.height - dy));
  return Math.hypot(wx, wy) >= AURA_MOTE_MIN_SPACING_PX;
}

/** The point `along` px round `rim`, clockwise from its top-left corner, and the outward direction of its edge. */
function rimPoint(rim: FxBox, along: number): { x: number; y: number; nx: number; ny: number } {
  const { x, y, width, height } = rim;
  const round = 2 * (width + height);
  const at = ((along % round) + round) % round;
  if (at < width) return { x: x + at, y, nx: 0, ny: -1 };
  if (at < width + height) return { x: x + width, y: y + at - width, nx: 1, ny: 0 };
  if (at < 2 * width + height) return { x: x + width - (at - width - height), y: y + height, nx: 0, ny: 1 };
  return { x, y: y + height - (at - 2 * width - height), nx: -1, ny: 0 };
}

/**
 * Strokes `rim` from `from` to `to` px round it in AURA_BOUNDARY_ARC_STEPS steps, each point off the rim
 * by its `jitter`, turning at every corner it passes so no step cuts across the box.
 */
function strokeRim(ctx: CanvasRenderingContext2D, rim: FxBox, from: number, to: number, jitter: (step: number) => number): void {
  const round = 2 * (rim.width + rim.height);
  const corners = [0, rim.width, rim.width + rim.height, 2 * rim.width + rim.height];
  const step = (to - from) / AURA_BOUNDARY_ARC_STEPS;
  ctx.beginPath();
  let last = from;
  for (let i = 0; i <= AURA_BOUNDARY_ARC_STEPS; i += 1) {
    const along = from + i * step;
    // The corners between the last point and this one, in order, whichever turn round the rim they fall in.
    const passed = corners.map((corner) => corner + Math.ceil((last - corner) / round) * round).filter((corner) => corner < along);
    for (const corner of passed.sort((a, b) => a - b)) {
      const turn = rimPoint(rim, corner);
      ctx.lineTo(turn.x, turn.y);
    }
    const point = rimPoint(rim, along);
    const off = jitter(i);
    if (i === 0) ctx.moveTo(point.x + point.nx * off, point.y + point.ny * off);
    else ctx.lineTo(point.x + point.nx * off, point.y + point.ny * off);
    last = along;
  }
  ctx.stroke();
}

export function createAuraDrift(options: { rng: FxRng }): AuraDrift {
  const { rng } = options;
  const auras = new Map<string, Drifting>();

  const between = (range: readonly [number, number]): number => range[0] + (range[1] - range[0]) * rng();

  /**
   * A jittered grid over `item`'s box: one cell per mote, each holding its mote near its middle, so
   * neighbours stand at least AURA_MOTE_MIN_SPACING_PX apart and open air shows between them. Cells
   * are taken in a shuffled order, so the same seed shuffles the same way.
   */
  const gridSpots = (item: AuraDriftItem, count: number): { x: number; y: number }[] => {
    const { box } = item;
    if (count <= 0 || box.width <= 0 || box.height <= 0) return [];
    const cols = Math.max(1, Math.ceil(Math.sqrt((count * box.width) / box.height)));
    const rows = Math.max(1, Math.ceil(count / cols));
    const cells = Array.from({ length: cols * rows }, (_, i) => i);
    for (let i = cells.length - 1; i > 0; i -= 1) {
      const j = Math.floor(rng() * (i + 1));
      const a = cells[i]!;
      cells[i] = cells[j]!;
      cells[j] = a;
    }
    const cellW = box.width / cols;
    const cellH = box.height / rows;
    const jx = Math.max(0, (cellW - AURA_MOTE_MIN_SPACING_PX) / 2);
    const jy = Math.max(0, (cellH - AURA_MOTE_MIN_SPACING_PX) / 2);
    return cells.slice(0, count).map((cell) => {
      const c = cell % cols;
      const r = Math.floor(cell / cols);
      return {
        x: box.x + c * cellW + cellW / 2 + (rng() * 2 - 1) * jx,
        y: box.y + r * cellH + cellH / 2 + (rng() * 2 - 1) * jy,
      };
    });
  };

  /** A mote of `item`, at `at` or at a place of its own with open air around it, at `age`. */
  const spawn = (item: AuraDriftItem, placed: readonly Mote[], burst: boolean, age: number | null, at: { x: number; y: number } | null): Mote => {
    const look = auraLookSpec(item.look);
    const { box } = item;
    const life = between(look.life);
    const angle = rng() * TAU;
    let x = box.x + box.width / 2;
    let y = box.y + box.height / 2;
    if (at !== null) {
      x = at.x;
      y = at.y;
    } else if (!burst) {
      let px = box.x + rng() * box.width;
      let py = box.y + rng() * box.height;
      for (let attempt = 1; attempt < AURA_SPAWN_ATTEMPTS; attempt += 1) {
        const candidate = { x: px, y: py };
        if (placed.every((mote) => spaced(candidate, mote, box))) break;
        px = box.x + rng() * box.width;
        py = box.y + rng() * box.height;
      }
      x = px;
      y = py;
    }
    return {
      x,
      y,
      vx: between(look.vx),
      vy: between(look.vy),
      bx: burst ? Math.cos(angle) * AURA_BURST_SPEED : 0,
      by: burst ? Math.sin(angle) * AURA_BURST_SPEED : 0,
      size: between(look.size),
      age: age ?? rng() * life,
      life,
      color: item.colors[Math.floor(rng() * item.colors.length)] ?? item.colors[0],
    };
  };

  /** One burst origin: a point of the box, or one of its edges. */
  const burstAt = (box: FxBox): { point: { x: number; y: number }; edge: number | null } => {
    if (rng() < AURA_BURST_POINT_CHANCE || box.width <= 0 || box.height <= 0) {
      return { point: { x: box.x + rng() * box.width, y: box.y + rng() * box.height }, edge: null };
    }
    const edge = Math.floor(rng() * 4);
    const along = rng();
    if (edge === 0) return { point: { x: box.x + along * box.width, y: box.y }, edge };
    if (edge === 1) return { point: { x: box.x + along * box.width, y: box.y + box.height }, edge };
    if (edge === 2) return { point: { x: box.x, y: box.y + along * box.height }, edge };
    return { point: { x: box.x + box.width, y: box.y + along * box.height }, edge };
  };

  /** Back inside [start, start + extent). */
  const wrap = (value: number, start: number, extent: number): number => {
    if (extent <= 0) return start;
    const offset = (value - start) % extent;
    const inside = offset < 0 ? offset + extent : offset;
    // A tiny negative offset plus the extent can round up to the extent itself.
    return inside >= extent ? start : start + inside;
  };

  const fadeOf = (aura: Drifting): number => (aura.item.phase === "end" ? Math.max(0, 1 - aura.endingMs / AURA_FADE_OUT_MS) : 1);

  /** The pulse's envelope at `elapsedMs`: 1 as it fires, 0 once AURA_PULSE_ACTIVE_MS has passed. */
  const pulseOf = (aura: Drifting): number => {
    const since = aura.elapsedMs - aura.pulseStartMs;
    if (since < 0 || since >= AURA_PULSE_ACTIVE_MS) return 0;
    return 1 - since / AURA_PULSE_ACTIVE_MS;
  };

  /** How brightly the pulse's ring lights a mote at (x, y): 1 on the ring, 0 beyond its width, 0 when no pulse is on. */
  const ringAt = (aura: Drifting, x: number, y: number): number => {
    const since = aura.elapsedMs - aura.pulseStartMs;
    if (since < 0 || since >= AURA_PULSE_ACTIVE_MS) return 0;
    const { box } = aura.item;
    const reach = Math.hypot(box.width, box.height) / 2;
    const width = Math.max(1, reach * AURA_PULSE_RING_WIDTH);
    const radius = (since / AURA_PULSE_ACTIVE_MS) * (reach + width);
    const dist = Math.hypot(x - (box.x + box.width / 2), y - (box.y + box.height / 2));
    return Math.max(0, 1 - Math.abs(dist - radius) / width);
  };

  const all = (key?: string): Drifting[] => {
    if (key === undefined) return [...auras.values()];
    const one = auras.get(key);
    return one === undefined ? [] : [one];
  };

  /** A boundary's fresh jitter. */
  const crackle = (): number[] => Array.from({ length: AURA_BOUNDARY_ARCS * (AURA_BOUNDARY_ARC_STEPS + 1) }, () => rng() * 2 - 1);

  /** R9199000: the energy round a boundary's box: the closing streaks of a begun one, then its travelling arcs. */
  const drawBoundary = (ctx: CanvasRenderingContext2D, aura: Drifting, fade: number): void => {
    const { box, colors } = aura.item;
    const out = AURA_BOUNDARY_LINE_PX / 2;
    const rim = { x: box.x - out, y: box.y - out, width: box.width + 2 * out, height: box.height + 2 * out };
    const round = 2 * (rim.width + rim.height);
    const length = round * AURA_BOUNDARY_ARC_SHARE;
    // The stroke's own half width keeps it inside the band either side of the rim.
    const sway = (AURA_BOUNDARY_LINE_PX - AURA_BOUNDARY_ARC_WIDTH_PX) / 2;
    const look = auraLookSpec(aura.item.look);
    ctx.globalCompositeOperation = look.blend;
    ctx.globalAlpha = Math.min(1, look.alpha * fade * (1 + AURA_PULSE_BOOST * pulseOf(aura)));
    ctx.lineWidth = AURA_BOUNDARY_ARC_WIDTH_PX;
    ctx.lineJoin = "bevel";
    const arc = (n: number, from: number): void => {
      ctx.strokeStyle = (n % 2 === 0 ? (colors[2] ?? colors[1]) : colors[0]);
      strokeRim(ctx, rim, from, from + length, (step) => (aura.crackle[n * (AURA_BOUNDARY_ARC_STEPS + 1) + step] ?? 0) * sway);
    };
    const closed = aura.closingFromMs === null ? 1 : (aura.elapsedMs - aura.closingFromMs) / AURA_FADE_IN_MS;
    if (closed < 1) {
      const top = rim.width / 2;
      const reach = (Math.max(0, closed) * round) / 2;
      arc(0, top + reach - length);
      arc(1, top - reach);
      return;
    }
    const travel = (aura.elapsedMs / MS_PER_SECOND) * AURA_BOUNDARY_SPEED;
    for (let n = 0; n < AURA_BOUNDARY_ARCS; n += 1) arc(n, travel + (n * round) / AURA_BOUNDARY_ARCS);
  };

  /** Ms to the next trickle mote: the range at AURA_MOTES_MIN_PER_AURA motes, shorter as the target grows. */
  const trickleIn = (target: number): number =>
    (between([AURA_TRICKLE_MIN_MS, AURA_TRICKLE_MAX_MS]) * AURA_MOTES_MIN_PER_AURA) / Math.max(AURA_MOTES_MIN_PER_AURA, target);

  const startTimers = (aura: Drifting, target: number): void => {
    aura.nextPulseMs = between([AURA_PULSE_MIN_MS, AURA_PULSE_MAX_MS]);
    aura.nextBurstMs = between([AURA_PULSE_MIN_MS, AURA_PULSE_MAX_MS]);
    aura.nextTrickleMs = trickleIn(target);
  };

  return {
    sync(items) {
      const keys = new Set(items.map((item) => item.key));
      for (const key of [...auras.keys()]) if (!keys.has(key)) auras.delete(key);
      for (const item of items) {
        const target = auraAreaTarget(item.box, Math.max(0, Math.floor(item.budget)));
        let aura = auras.get(item.key);
        if (aura === undefined) {
          const begun = item.phase === "begin";
          // R9199000: a boundary's first motes start on its edges, not in a burst from the centre, which lands on the Units.
          const onEdges = begun && item.boundary === true;
          const burst = begun && !onEdges;
          const spots = begun ? [] : gridSpots(item, target);
          const motes: Mote[] = [];
          for (let i = 0; i < target; i += 1) {
            const at = onEdges ? rimPoint(item.box, rng() * 2 * (item.box.width + item.box.height)) : (spots[i] ?? null);
            motes.push(spawn(item, motes, burst, begun ? 0 : null, at));
          }
          aura = { item, motes, endingMs: 0, elapsedMs: 0, nextPulseMs: 0, pulseStartMs: -AURA_PULSE_ACTIVE_MS, nextBurstMs: 0, nextTrickleMs: 0, spawned: motes.length, crackle: [], nextCrackleMs: 0, closingFromMs: onEdges ? 0 : null };
          if (item.boundary === true) aura.crackle = crackle();
          startTimers(aura, target);
          auras.set(item.key, aura);
          continue;
        }
        // An aura's fade-out runs from the sync that first sees it end.
        if (item.phase !== "end" || aura.item.phase !== "end") aura.endingMs = 0;
        // R9199000: a boundary that comes back while it fades closes in again.
        if (item.boundary === true && item.phase === "begin" && aura.item.phase !== "begin") aura.closingFromMs = aura.elapsedMs;
        aura.item = item;
        if (aura.motes.length > target) aura.motes.length = target;
        while (aura.motes.length < target) {
          aura.motes.push(spawn(item, aura.motes, false, null, null));
          aura.spawned += 1;
        }
      }
    },
    step(dtMs) {
      const tick = Math.max(0, dtMs);
      const dts = tick / MS_PER_SECOND;
      const decay = Math.exp(-AURA_BURST_DECAY * dts);
      for (const aura of auras.values()) {
        const { item } = aura;
        const { box } = item;
        aura.elapsedMs += tick;
        if (item.boundary === true && aura.elapsedMs >= aura.nextCrackleMs) {
          aura.nextCrackleMs = aura.elapsedMs + AURA_BOUNDARY_CRACKLE_MS;
          aura.crackle = crackle();
        }
        if (item.phase === "end") {
          aura.endingMs += tick;
        } else {
          if (aura.elapsedMs >= aura.nextPulseMs) {
            aura.pulseStartMs = aura.elapsedMs;
            aura.nextPulseMs = aura.elapsedMs + between([AURA_PULSE_MIN_MS, AURA_PULSE_MAX_MS]);
          }
          if (aura.elapsedMs >= aura.nextTrickleMs) {
            const target = auraAreaTarget(box, Math.max(0, Math.floor(item.budget)));
            aura.nextTrickleMs = aura.elapsedMs + trickleIn(target);
            if (aura.motes.length < target) {
              aura.motes.push(spawn(item, aura.motes, false, 0, null));
              aura.spawned += 1;
            }
          }
          if (aura.elapsedMs >= aura.nextBurstMs) {
            aura.nextBurstMs = aura.elapsedMs + between([AURA_PULSE_MIN_MS, AURA_PULSE_MAX_MS]);
            const target = auraAreaTarget(box, Math.max(0, Math.floor(item.budget)));
            const room = Math.min(AURA_BURST_MOTES, target - aura.motes.length);
            const { point, edge } = burstAt(box);
            // One origin per flurry: the same point, or each mote somewhere along the same edge.
            const spot = (): { x: number; y: number } => {
              if (edge === null) return point;
              if (edge < 2) return { x: box.x + rng() * box.width, y: point.y };
              return { x: point.x, y: box.y + rng() * box.height };
            };
            if (room > 0) {
              for (let i = 0; i < room; i += 1) {
                aura.motes.push(spawn(item, aura.motes, false, 0, spot()));
                aura.spawned += 1;
              }
            } else if (aura.motes.length > 0) {
              // No room: a full box still flurries, gathering a few of its motes at the origin.
              const count = Math.min(AURA_BURST_MOTES, aura.motes.length);
              const from = Math.floor(rng() * aura.motes.length);
              for (let i = 0; i < count; i += 1) {
                const mote = aura.motes[(from + i) % aura.motes.length];
                if (mote === undefined) continue;
                const at = spot();
                mote.x = at.x;
                mote.y = at.y;
                mote.age = 0;
                aura.spawned += 1;
              }
            }
          }
        }
        if (aura.motes.length > 0) {
          const kept: Mote[] = [];
          for (const mote of aura.motes) {
            mote.x = wrap(mote.x + (mote.vx + mote.bx) * dts, box.x, box.width);
            mote.y = wrap(mote.y + (mote.vy + mote.by) * dts, box.y, box.height);
            mote.bx *= decay;
            mote.by *= decay;
            mote.age += tick;
            // A dead mote leaves an empty slot: the trickle and the bursts fill it back, unevenly.
            if (mote.age < mote.life) kept.push(mote);
          }
          aura.motes = kept;
        }
      }
    },
    draw(ctx) {
      const alpha = ctx.globalAlpha;
      const blend = ctx.globalCompositeOperation;
      for (const aura of auras.values()) {
        const look = auraLookSpec(aura.item.look);
        const fade = fadeOf(aura);
        if (fade <= 0) continue;
        // R7602000: the pulse's ring brightens the motes it passes, then lets them go.
        ctx.globalCompositeOperation = look.blend;
        for (const mote of aura.motes) {
          const a = look.alpha * Math.sin((Math.PI * mote.age) / mote.life) * fade * (1 + AURA_PULSE_BOOST * ringAt(aura, mote.x, mote.y));
          if (!(a > 0)) continue;
          ctx.globalAlpha = Math.min(1, a);
          ctx.fillStyle = mote.color;
          ctx.beginPath();
          ctx.arc(mote.x, mote.y, mote.size / 2, 0, TAU);
          ctx.fill();
        }
        if (aura.item.boundary === true) drawBoundary(ctx, aura, fade);
      }
      ctx.globalAlpha = alpha;
      ctx.globalCompositeOperation = blend;
    },
    count(key) {
      return all(key).reduce((sum, aura) => sum + aura.motes.length, 0);
    },
    motes(key) {
      return all(key).flatMap((aura) => aura.motes.map((mote) => ({ x: mote.x, y: mote.y, age: mote.age, life: mote.life })));
    },
    size: () => auras.size,
    pulseActive(key) {
      const aura = auras.get(key);
      return aura === undefined ? false : pulseOf(aura) > 0;
    },
    nextPulseIn(key) {
      const aura = auras.get(key);
      return aura === undefined ? null : Math.max(0, aura.nextPulseMs - aura.elapsedMs);
    },
    spawns(key) {
      return all(key).reduce((sum, aura) => sum + aura.spawned, 0);
    },
    target(key) {
      const aura = auras.get(key);
      return aura === undefined ? 0 : auraAreaTarget(aura.item.box, Math.max(0, Math.floor(aura.item.budget)));
    },
    clear() {
      auras.clear();
    },
  };
}

/** The edge's opacity between pulses: a hairline, or an `arena` aura's line, which stays in sight (R9199000). */
export function auraRestOpacity(scope: AuraScope): number {
  return scope === "arena" ? AURA_BOUNDARY_REST_OPACITY : AURA_EDGE_REST_OPACITY;
}

/** The edge glow's opacity: at rest its scope's, the look's own only while its pulse flares. */
export function auraEdgeOpacity(look: AuraLook, pulsing: boolean, scope: AuraScope): number {
  return pulsing ? auraLookSpec(look).edge : auraRestOpacity(scope);
}
