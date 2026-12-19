// Board geometry marks (SPEC §3, R3554000–R3554007). The engine tells which lane the Black Hole
// holds and which the slash voided, and which damage chain a Unit is in, so this module reads the
// marks off the view like the yellow glow: `laneMarkOf` names what a lane column wears — the hole
// or the slash — `blackHoleCount` what its badge counts, and `chainMarkOf` which chain a zone's
// Unit is in. `Board.tsx` stamps the lane, `Zone.tsx` the chain, for `board.css` to paint
// (CLAUDE.md rule 7).

import type { PlayerView, Row } from "@jackioh/shared";

import { formatNumber } from "../i18n/i18n.ts";
import { laneIndex, sideView, type Side } from "./contract.ts";

export type LaneMark = "blackHole" | "slashed";

/** What the lane column wears: the hole, the slash, or nothing. */
export function laneMarkOf(view: PlayerView, lane: number): LaneMark | null {
  if (view.blackHole?.lane === lane) return "blackHole";
  if (view.slashedLane === lane) return "slashed";
  return null;
}

/** What the hole lane's badge counts (`"n/capacity"` in the reader's digits), or nothing while no hole is open. */
export function blackHoleCount(view: PlayerView): string | null {
  const hole = view.blackHole;
  if (hole === undefined || hole === null) return null;
  return `${formatNumber(hole.swallowed)}/${formatNumber(hole.capacity)}`;
}

export type ChainMark = "shared" | "split" | "both";

type ChainEntry = { sharedChain?: number; splitChain?: number; auraChain?: "shared" | "split" | "spread" };

function chainEntry(view: PlayerView, side: Side, row: Row, lane: number): ChainEntry | null {
  if (lane < 1) return null;
  const seat = sideView(view, side);
  const entry = row === "units" ? seat.units[laneIndex(lane)] : seat.backrow[laneIndex(lane)];
  return (entry as ChainEntry | null | undefined) ?? null;
}

/** R3554007, R8389010: whether the entry is in a chain that shares a hit (stamped, or an enemy aura's). */
function inShared(entry: ChainEntry): boolean {
  return entry.sharedChain !== undefined || entry.auraChain === "shared" || entry.auraChain === "spread";
}

/** R3554007, R8389010: whether the entry is in a chain that splits a hit (stamped, or its own side's aura). */
function inSplit(entry: ChainEntry): boolean {
  return entry.splitChain !== undefined || entry.auraChain === "split";
}

/** Which damage chain the zone's Unit is in: shared, split, both, or none; an aura's (R8389010) included. */
export function chainMarkOf(view: PlayerView, side: Side, row: Row, lane: number): ChainMark | null {
  const entry = chainEntry(view, side, row, lane);
  if (entry === null) return null;
  const shared = inShared(entry);
  const split = inSplit(entry);
  if (shared && split) return "both";
  if (shared) return "shared";
  if (split) return "split";
  return null;
}

/**
 * R8389010: whether the zone's Unit is chained to the one in the zone before it (lane - 1, same side and
 * row): both in the same stamped chain, or both held by the same aura. `Zone.tsx` draws the link between.
 */
export function chainLinkOf(view: PlayerView, side: Side, row: Row, lane: number): boolean {
  const here = chainEntry(view, side, row, lane);
  const before = chainEntry(view, side, row, lane - 1);
  if (here === null || before === null) return false;
  if (here.sharedChain !== undefined && here.sharedChain === before.sharedChain) return true;
  if (here.splitChain !== undefined && here.splitChain === before.splitChain) return true;
  return here.auraChain !== undefined && here.auraChain === before.auraChain;
}
