// The portraits' colors and their motes' places (R1332): a pure function of the id, no clock, no
// random, so a portrait draws the same wherever it is. Motes drift in `PORTRAIT_MOTE_PHASES` groups (R5391000).

import type { PortraitId } from "@jackioh/shared";
import { PORTRAIT_IDS } from "@jackioh/shared";

import { hashId, round2, seededRandom } from "../cards/art/hash.ts";
import {
  PORTRAIT_MOTE_COUNT,
  PORTRAIT_MOTE_DRIFT_MS,
  PORTRAIT_MOTE_EDGE_PCT,
  PORTRAIT_MOTE_MAX_PCT,
  PORTRAIT_MOTE_MIN_PCT,
  PORTRAIT_MOTE_PHASES,
} from "./config.ts";

export type PortraitLook = {
  /** The oval's gradient, light at the upper left to dark at the foot. */
  ground: readonly [string, string];
  /** The light that washes over the picture and breathes. */
  light: string;
  /** The rim light along the oval's lit edge. */
  rim: string;
  mote: string;
};

/** A saturated look for each portrait, so the four Human portraits differ as well as the others. */
export const PORTRAIT_LOOKS: Readonly<Record<PortraitId, PortraitLook>> = {
  vanilla: { ground: ["#ffe3a3", "#7a4a12"], light: "#fff4d6", rim: "#ffd98a", mote: "#fffbe8" },
  gary: { ground: ["#3ddc84", "#06331b"], light: "#ffe27a", rim: "#ffd447", mote: "#fff1a8" },
  timmy: { ground: ["#ff8a3d", "#5a0f2a"], light: "#fff36b", rim: "#ffe14d", mote: "#fffbc2" },
  dfender: { ground: ["#5aa8ff", "#0b1f4d"], light: "#d6ecff", rim: "#9fd4ff", mote: "#e8f5ff" },
  felinors: { ground: ["#ff6fcf", "#3a0a3f"], light: "#ffd1f0", rim: "#ff9be0", mote: "#ffe6f7" },
  shredder: { ground: ["#ff4d4d", "#1f0a0a"], light: "#ffb08a", rim: "#ff7a59", mote: "#ffd0bd" },
  silas: { ground: ["#c6f24d", "#2c3a08"], light: "#f5ffd0", rim: "#dcff7a", mote: "#faffe6" },
  zoomerbin: { ground: ["#ff7ab0", "#241552"], light: "#9ff3ff", rim: "#ff9fc6", mote: "#d3faff" },
  drakebreeder: { ground: ["#ff6a3d", "#133a1c"], light: "#ffd9a8", rim: "#ff9a5e", mote: "#ffe8cc" },
  jazakus: { ground: ["#b34dff", "#220840"], light: "#b6ffd2", rim: "#d08bff", mote: "#ccffdf" },
  jlease: { ground: ["#d9a066", "#3a1f0c"], light: "#ffe9cf", rim: "#f0c08c", mote: "#fff5e8" },
  pancake: { ground: ["#ff9fb0", "#5c1a2b"], light: "#fff1d6", rim: "#ffc2cb", mote: "#fff3e0" },
  zephrys: { ground: ["#4d8dff", "#3d2203"], light: "#ffe9a0", rim: "#ffd24d", mote: "#fff3c4" },
  freshjack: { ground: ["#38c6ff", "#07172e"], light: "#ffe0b8", rim: "#6fd8ff", mote: "#e0f7ff" },
  yates: { ground: ["#c9ccd6", "#2a2433"], light: "#ffffff", rim: "#e6d9b0", mote: "#f7f2e2" },
  wagtoggle: { ground: ["#ffb347", "#2b1740"], light: "#ffe7a8", rim: "#ffc56b", mote: "#fff0b8" },
  ky: { ground: ["#8c7bff", "#170f45"], light: "#dcd6ff", rim: "#b3a6ff", mote: "#f0edff" },
  yile: { ground: ["#4df0e0", "#06343f"], light: "#d5fffa", rim: "#7ff7ea", mote: "#e9fffc" },
};

/** One mote: start and size in percent of the oval, its drift group and how far into its drift. */
export type PortraitMote = { x: number; y: number; size: number; phase: number; delayMs: number };

/** Each group a share of the drift behind the last (R5391000). */
export function portraitPhaseDelayMs(phase: number): number {
  return Math.round((phase * PORTRAIT_MOTE_DRIFT_MS) / PORTRAIT_MOTE_PHASES);
}

/** The oval's width and height are each this many percent of themselves. */
const OVAL_PCT = 100;

/** The motes of any portrait's id, one of the roster's or a Battlegrounds hero's. */
export function portraitMotes(portrait: string): readonly PortraitMote[] {
  const next = seededRandom(hashId(`portrait-motes:${portrait}`));
  const span = OVAL_PCT - PORTRAIT_MOTE_EDGE_PCT - PORTRAIT_MOTE_EDGE_PCT;
  return Array.from({ length: PORTRAIT_MOTE_COUNT }, (_unused, index) => {
    const phase = index % PORTRAIT_MOTE_PHASES;
    return {
      x: round2(PORTRAIT_MOTE_EDGE_PCT + next() * span),
      y: round2(PORTRAIT_MOTE_EDGE_PCT + next() * span),
      size: round2(PORTRAIT_MOTE_MIN_PCT + next() * (PORTRAIT_MOTE_MAX_PCT - PORTRAIT_MOTE_MIN_PCT)),
      phase,
      delayMs: portraitPhaseDelayMs(phase),
    };
  });
}

export const PORTRAIT_MOTES: Readonly<Record<PortraitId, readonly PortraitMote[]>> =
  Object.fromEntries(PORTRAIT_IDS.map((id) => [id, portraitMotes(id)])) as Record<
    PortraitId,
    readonly PortraitMote[]
  >;
