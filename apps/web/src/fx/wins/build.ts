// R7053000: what every win piece is built from: its moment, cue, holds and particle counts. Every cue ends
// within FX_MAX_TAIL_MS of its entry (R200), and a face-down card is only a card of its side (R202).

import type { Flavor, GameEvent, PlayerView } from "@jackioh/shared";

import type { AnimationEntry } from "../../game/animations.ts";
import { sideOf, testid, type Side } from "../../game/contract.ts";
import { tid } from "../build.ts";
import { FLAVOR_LOOKS, type FlavorLook } from "../flavors.ts";
import { tintOf, type SetPiecePlan } from "../setPieces.ts";
import type { FxAnchor, FxPlanEnv, FxSetPieceCue, WinShape } from "../types.ts";

/** R7053000: a win piece's cue lasts its entry and this much more, inside FX_MAX_TAIL_MS (R200). */
export const WIN_TAIL_MS = 600;
/** R7053000: the entry's own motion after the hold, the piece landing before the result overlay shows. */
export const WIN_LAND_MS = 500;

/**
 * R7053000: the beat each win piece asks for at speed 1 (`setPieceHoldMs` scales it, caps it at
 * SET_PIECE_HOLD_CAP_MS and shortens it under Big moments "short").
 */
export const WIN_HOLD_MS = {
  summitStar: 2_800,
  brushSeal: 2_600,
  expanseSwallow: 2_800,
  frozenShatter: 2_400,
  edgeTear: 2_800,
  endlessTide: 2_800,
  supernova: 2_600,
  lastMeow: 2_600,
  photocopyHorizon: 2_600,
  finalChord: 2_800,
  eventCollapse: 3_000,
  vainInfusion: 2_600,
  boxOpening: 2_800,
} as const;

/** R7053000: how hard each piece's landing shakes the board, at intensity "normal". */
export const WIN_TRAUMA = {
  summitStar: 0.6,
  brushSeal: 0.7,
  expanseSwallow: 0.8,
  frozenShatter: 0.9,
  edgeTear: 0.8,
  endlessTide: 0.7,
  supernova: 1,
  lastMeow: 0.4,
  photocopyHorizon: 0.6,
  finalChord: 0.6,
  eventCollapse: 1,
  vainInfusion: 0.7,
  boxOpening: 0.7,
} as const;

/**
 * Every particle count, share of a hold and mark count the win pieces throw and keep, at intensity
 * "normal" (rule 9). R2803000: each one burst at a time inside the phone frame budget.
 */
export const WIN_TUNING = {
  summitAt: 0.75,
  summitSparks: { count: 30, power: 1.2 },
  summitDust: { count: 14, power: 0.5 },
  strokes: 4,
  strokeInk: { count: 8, power: 0.5 },
  sealAt: 0.82,
  sealDust: { count: 24, power: 1 },
  expanseAt: 0.35,
  expanseStars: { count: 28, power: 1.1 },
  expanseFlash: { count: 30, power: 1.4 },
  rimeCrackAt: 0.45,
  shatterShards: { count: 34, power: 1.5 },
  tearAt: 0.3,
  tearLight: { count: 26, power: 1.2 },
  escapeTrail: { count: 12, power: 0.8 },
  tideLanes: 3,
  tideSpray: { count: 10, power: 0.9 },
  tideCrest: { count: 26, power: 1 },
  novaFlare: { count: 40, power: 1.7 },
  novaEmbers: { count: 18, power: 0.7 },
  paws: 5,
  pawDust: { count: 6, power: 0.4 },
  wispLight: { count: 18, power: 0.6 },
  scanAt: 0.2,
  toner: { count: 20, power: 0.6 },
  smudgeAt: 0.7,
  notes: 4,
  noteSpark: { count: 8, power: 0.6 },
  fermataAt: 0.85,
  chordFlash: { count: 28, power: 1.1 },
  horizonPullMax: 10,
  horizonFlash: { count: 36, power: 1.6 },
  horizonDust: { count: 6, power: 0.6 },
  motes: 6,
  moteSpark: { count: 6, power: 0.5 },
  crystalAt: 0.8,
  crystalFlare: { count: 30, power: 1.3 },
  latches: 4,
  latchSpark: { count: 6, power: 0.6 },
  lidAt: 0.75,
  boxLight: { count: 32, power: 1.3 },
} as const;

/** Where on the board (shares of its box) the pieces' parts land (rule 9). */
export const WIN_POINTS = {
  summitPeak: { x: 0.5, y: 0.22 },
  summitFoot: { x: 0.5, y: 0.9 },
  strokeEnds: [0.85, 0.15],
  edgeOut: { x: 0.5, y: 0 },
  pawRows: [0.55, 0.45],
  staffRow: 0.5,
  latchRow: 0.5,
  latchSpan: [0.41, 0.59],
} as const;

/** One win piece's spec: its shape and the flavor whose colors it wears. */
export type WinPieceSpec = { shape: WinShape; palette: Flavor };

/** One win piece's moment as its planner reads it. */
export type WinMoment = {
  entry: AnimationEntry;
  view: PlayerView;
  env: FxPlanEnv;
  event: Extract<GameEvent, { type: "gameOver" }>;
  shape: WinShape;
  /** The entry's duration: the hold and the landing after it. */
  D: number;
  /** The hold. */
  H: number;
  /** The intensity. */
  i: number;
  trauma: number;
  look: FlavorLook;
  /** The side that won, and the other; null on neither (a win piece always has a winner). */
  winner: Side | null;
  loser: Side | null;
};

export type WinPlanner = (moment: WinMoment) => SetPiecePlan;

/** The moment of a held win piece, or null: the effects off, no hold or no `gameOver`. */
export function winMomentOf(entry: AnimationEntry, view: PlayerView, env: FxPlanEnv, spec: WinPieceSpec, trauma: number): WinMoment | null {
  const event = entry.events.find((e): e is Extract<GameEvent, { type: "gameOver" }> => e.type === "gameOver");
  const H = entry.setPiece?.holdMs ?? 0;
  const i = env.intensity;
  if (event === undefined || !(i > 0) || !(H > 0) || !(entry.durationMs > 0)) return null;
  const winner = event.winner === "draw" ? null : sideOf(view, event.winner);
  const loser = winner === null ? null : winner === "you" ? "opponent" : "you";
  return { entry, view, env, event, shape: spec.shape, D: entry.durationMs, H, i, trauma, look: FLAVOR_LOOKS[spec.palette], winner, loser };
}

/** The board's centre. */
export const WIN_BOARD: FxAnchor = tid(testid.board);

/** A point of the board, as shares of its box. */
export function boardAt(x: number, y: number): FxAnchor {
  return tid(testid.board, { x, y });
}

/** A side's hero, or the board's centre for none. */
export function heroOf(side: Side | null): FxAnchor {
  return side === null ? WIN_BOARD : tid(testid.hero(side));
}

/** The piece's own cue over the whole layer, its parts timed off the hold and marked at each beat; it lasts the entry and WIN_TAIL_MS more. */
export function winPiece(m: WinMoment, at: FxAnchor, marks: readonly number[] = []): FxSetPieceCue {
  return {
    kind: "setPiece",
    shape: m.shape,
    tint: tintOf(m.look),
    spin: 1,
    side: m.winner,
    at,
    holdMs: m.H,
    delayMs: 0,
    durationMs: m.D + WIN_TAIL_MS,
    ...(marks.length > 0 ? { beats: [...marks] } : {}),
  };
}

/** `n` marks evenly over the hold, the first at its start's share `from` and the last at `to`. */
export function marksOver(n: number, H: number, from: number, to: number): number[] {
  const step = n > 1 ? (to - from) / (n - 1) : 0;
  return Array.from({ length: n }, (_, k) => Math.round((from + k * step) * H));
}

/** The testids of the Units and face-up backrow cards the board shows, both sides; a face-down card is never one (R202). */
export function boardCards(view: PlayerView): string[] {
  return (["you", "opponent"] as const).flatMap((side) => [
    ...view[side].units.flatMap((unit) => (unit === null ? [] : [testid.card(unit.instanceId)])),
    ...view[side].backrow.flatMap((slot) => (slot === null || slot.faceDown ? [] : [testid.card(slot.instanceId)])),
  ]);
}

/** The backrow zones a face-down card stands in, as a card of its side (R202). */
export function faceDownZones(view: PlayerView): string[] {
  return (["you", "opponent"] as const).flatMap((side) =>
    view[side].backrow.flatMap((slot, k) => (slot !== null && slot.faceDown ? [testid.zone(side, "backrow", k + 1)] : [])),
  );
}
