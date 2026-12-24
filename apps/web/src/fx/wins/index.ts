// R7053000: every game-winning card's own win piece. A `gameOver` whose `wonBy` (R7053001) names a card in
// `winCards.json` holds its entry for that card's piece (`winClaim`), drawn before the result overlay; with
// Big moments off, Reduce motion or the effects off it holds nothing. acceptance.rs fails a winning card with none.

import type { GameEvent, PlayerView } from "@jackioh/shared";

import { HIDDEN_ID, type AnimationEntry, type SetPieceClaim } from "../../game/animations.ts";
import type { SetPiecePlan } from "../setPieces.ts";
import type { FxPlanEnv, WinShape } from "../types.ts";
import { alnilam } from "./alnilam.ts";
import { boxOpening } from "./boxOpening.ts";
import { WIN_HOLD_MS, WIN_LAND_MS, WIN_TRAUMA, winMomentOf, type WinPieceSpec, type WinPlanner } from "./build.ts";
import { coda } from "./coda.ts";
import { edge } from "./edge.ts";
import { expanse } from "./expanse.ts";
import { lastMeow } from "./lastMeow.ts";
import { lastWordWin } from "./lastWordWin.ts";
import { plagiarized } from "./plagiarized.ts";
import { seal } from "./seal.ts";
import { singularity } from "./singularity.ts";
import { summit } from "./summit.ts";
import { tide } from "./tide.ts";
import { vainInfusion } from "./vainInfusion.ts";
import WIN_CARDS_JSON from "./winCards.json";

export { WIN_HOLD_MS, WIN_LAND_MS, WIN_TAIL_MS, WIN_TUNING } from "./build.ts";

/** R7053000: every win piece's key, one per winning card. */
export const WIN_KEYS = [
  "summitStar",
  "brushSeal",
  "expanseSwallow",
  "frozenShatter",
  "edgeTear",
  "endlessTide",
  "supernova",
  "lastMeow",
  "photocopyHorizon",
  "finalChord",
  "eventCollapse",
  "vainInfusion",
  "boxOpening",
] as const;

export type WinKey = (typeof WIN_KEYS)[number];

export function isWinKey(key: string): key is WinKey {
  return (WIN_KEYS as readonly string[]).includes(key);
}

/** R7053000: each win piece's shape and colors (each piece's file says what it draws); a missing one fails `typecheck`. */
export const WIN_PIECES: { readonly [K in WinKey]: WinPieceSpec } = {
  summitStar: { shape: "summit", palette: "Holy" },
  brushSeal: { shape: "seal", palette: "Fire" },
  expanseSwallow: { shape: "expanse", palette: "Nerd" },
  frozenShatter: { shape: "shatter", palette: "Spirit" },
  edgeTear: { shape: "tearOpen", palette: "Chaos" },
  endlessTide: { shape: "tide", palette: "Tech" },
  supernova: { shape: "nova", palette: "Beast" },
  lastMeow: { shape: "spirit", palette: "Clout" },
  photocopyHorizon: { shape: "photocopy", palette: "Brute" },
  finalChord: { shape: "coda", palette: "Hustle" },
  eventCollapse: { shape: "horizon", palette: "Dark" },
  vainInfusion: { shape: "infusion", palette: "Spirit" },
  boxOpening: { shape: "unboxing", palette: "Nerd" },
};

/** R7053000: one planner per win piece; a missing one fails `typecheck`. */
export const WIN_PLANNERS: { readonly [K in WinKey]: WinPlanner } = {
  summitStar: summit,
  brushSeal: seal,
  expanseSwallow: expanse,
  frozenShatter: lastWordWin,
  edgeTear: edge,
  endlessTide: tide,
  supernova: alnilam,
  lastMeow,
  photocopyHorizon: plagiarized,
  finalChord: coda,
  eventCollapse: singularity,
  vainInfusion,
  boxOpening,
};

/** R7053000: the manifest, catalog id to win key (an entry of no known key is none). */
export const WIN_CARDS: ReadonlyMap<string, WinKey> = new Map(
  Object.entries(WIN_CARDS_JSON as Readonly<Record<string, string>>).flatMap(([id, key]) => (isWinKey(key) ? [[id, key] as const] : [])),
);

/** The win piece of the card a readable `wonBy` names; none for R97's sentinel or a card with none. */
export function winKeyOf(defId: string | undefined): WinKey | undefined {
  return defId === undefined || defId === HIDDEN_ID ? undefined : WIN_CARDS.get(defId);
}

/** The shape of a held win piece, for the board's `data-set-piece-shape`; none for another key. */
export function winShapeOf(key: string): WinShape | undefined {
  return isWinKey(key) ? WIN_PIECES[key].shape : undefined;
}

function gameOverOf(entry: Pick<AnimationEntry, "events">): Extract<GameEvent, { type: "gameOver" }> | undefined {
  return entry.events.find((event): event is Extract<GameEvent, { type: "gameOver" }> => event.type === "gameOver");
}

/**
 * R7053000: a `gameOver` naming a card with a win piece claims its entry for that piece, as a beat of its
 * own (`ownBeat`) landing WIN_LAND_MS after the hold. Any other entry, and a `gameOver` naming none (a
 * hero's death, a concession, the turn cap, a vote, a draw between two holders), claims nothing.
 */
export function winClaim(entry: AnimationEntry): SetPieceClaim | null {
  const key = winKeyOf(gameOverOf(entry)?.wonBy);
  return key === undefined ? null : { key, holdMs: WIN_HOLD_MS[key], ownBeat: true, tailMs: WIN_LAND_MS };
}

/**
 * R7053000: the win piece of a held `gameOver` entry, or null: no win claim held (Big moments "off", Reduce
 * motion, a silent board), the effects off. It draws the `gameOver` in place of its own row.
 */
export function planWin(entry: AnimationEntry, view: PlayerView, env: FxPlanEnv): SetPiecePlan | null {
  const key = entry.setPiece?.key;
  if (key === undefined || !isWinKey(key) || winKeyOf(gameOverOf(entry)?.wonBy) !== key) return null;
  const moment = winMomentOf(entry, view, env, WIN_PIECES[key], WIN_TRAUMA[key]);
  return moment === null ? null : WIN_PLANNERS[key](moment);
}
