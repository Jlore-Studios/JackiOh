// R7053000: every game-winning card's own win piece. When the engine names the card whose held win ended
// the game (`gameOver`'s `wonBy`, R7053001), the queue holds the `gameOver` entry for that card's piece
// (`winClaim`: a beat of its own, outside SET_PIECES_PER_ACTION, landing WIN_LAND_MS after the hold) and
// its planner here draws it inside the entry, before the result overlay shows (the queue's `onSettled`).
// Big moments "short" holds it shorter; "off", Reduce motion and the effects off hold nothing, so the
// overlay shows at once, as before. Each card has its own key, shape and planner (`winCards.json`, read
// by crates/tools/tests/acceptance.rs's scan too, which fails on a card that can win and has none).

import type { GameEvent, PlayerView } from "@jackioh/shared";

import { HIDDEN_ID, type AnimationEntry, type SetPieceClaim } from "../../game/animations.ts";
import type { SetPiecePlan } from "../setPieces.ts";
import type { FxPlanEnv, WinShape } from "../types.ts";
import { alnilam } from "./alnilam.ts";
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
] as const;

export type WinKey = (typeof WIN_KEYS)[number];

export function isWinKey(key: string): key is WinKey {
  return (WIN_KEYS as readonly string[]).includes(key);
}

/** R7053000: each win piece's shape and colors; a missing one fails `typecheck`. */
export const WIN_PIECES: { readonly [K in WinKey]: WinPieceSpec } = {
  // M #8 Reach the Summit: a peak rises out of the dark and the summit star climbs it and flares at the top.
  summitStar: { shape: "summit", palette: "Holy" },
  // M #20 Aestheticize the Game: brush strokes paint the board shut and a seal stamps it finished.
  brushSeal: { shape: "seal", palette: "Fire" },
  // S #4 Olivian Expanse: the rift widens into a starry expanse that swallows the whole board.
  expanseSwallow: { shape: "expanse", palette: "Nerd" },
  // S #4.4 Last Word: the frozen strike rimes over, cracks across its controller's hero, and shatters.
  frozenShatter: { shape: "shatter", palette: "Spirit" },
  // S #148.1 Edge of the Universe: the frame tears open, light pours through, and the hero escapes upward.
  edgeTear: { shape: "tearOpen", palette: "Chaos" },
  // S+ #79 A Glimpse into the Endless Sea: the tide rises from the bottom and swallows the field.
  endlessTide: { shape: "tide", palette: "Tech" },
  // S+ Alnilam: the star swells over its controller's side and goes supernova.
  supernova: { shape: "nova", palette: "Beast" },
  // FvH #82 The Last Meow: paw prints cross the board at dusk and the last Felinor's ghost rises.
  lastMeow: { shape: "spirit", palette: "Clout" },
  // FvH #196 Plagiarized: Singularity: a smudged photocopy of a black hole, the copier's light passing over it.
  photocopyHorizon: { shape: "photocopy", palette: "Brute" },
  // S++ #39 Coda Aeterna: the staff sweeps over the emptied field, the final chord sounds, and the fermata holds.
  finalChord: { shape: "coda", palette: "Hustle" },
  // IA #216.1 Singularity: the board collapses into its event horizon, every card drawn in.
  eventCollapse: { shape: "horizon", palette: "Dark" },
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
