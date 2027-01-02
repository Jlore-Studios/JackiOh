// Each game's puzzles as the Puzzles screens read and play them (R9974001): the card game's (§17.12) and Battlegrounds'
// (§18.15), which keep their ratings, streaks and Dailies apart.

import type { ComponentType } from "react";

import { t } from "../i18n/i18n.ts";
import { getDailyBgPuzzles, getNextBgPuzzle, getOwnBgPuzzles, type BgAttemptAnswer, type BgPuzzleShown } from "../net/battlegroundsPuzzles.ts";
import { GAME_PARAM } from "../net/navigate.ts";
import {
  getDailyPuzzles,
  getNextPuzzle,
  getOwnPuzzles,
  type AttemptAnswer,
  type DailyPuzzleState,
  type Puzzler,
  type RatingMove,
  type TierCounts,
} from "../net/puzzles.ts";
import type { PracticeHost } from "../practice/host.ts";
import type { Puzzle } from "../wire/generated/Puzzle.ts";
import type { PuzzleTier } from "../wire/generated/PuzzleTier.ts";
import { BgPuzzleScreen } from "./BgPuzzleScreen.tsx";
import type { PickedTier, PuzzleGame } from "./config.ts";
import { PuzzleScreen } from "./PuzzleScreen.tsx";

/** What the menus read of a puzzle; the rest is its board's. */
export type PlayedPuzzle = { id: string; tier: PuzzleTier; rating: number };

export type PuzzlePlayProps<P, A> = {
  puzzle: P;
  round?: number;
  who: Puzzler;
  mode: "infinite" | "daily";
  ratedMode: boolean;
  heading: string;
  /** Shown beside the puzzle's, for an account. */
  ownRating: number | null;
  next: { label: string; onClick: () => void; busy?: boolean };
  onLeave: () => void;
  onAnswered?: (answer: A) => void;
  hostFactory?: () => PracticeHost;
};

export type OwnNumbers = { rating: number; streak: number; dailies: TierCounts };

export type PuzzleSource<P extends PlayedPuzzle, A extends { rating: RatingMove | null }> = {
  game: PuzzleGame;
  next: (who: Puzzler, tier: PickedTier) => Promise<{ puzzle: P; rating: number | null }>;
  daily: (who: Puzzler, day: string | null) => Promise<{ day: string; puzzles: { tier: PickedTier; puzzle: P | null; state: DailyPuzzleState }[] }>;
  own: () => Promise<OwnNumbers>;
  Screen: ComponentType<PuzzlePlayProps<P, A>>;
  /** A screen's name, saying whose puzzles it has where that is not the card game. */
  titled: (name: string) => string;
};

export const cardSource: PuzzleSource<Puzzle, AttemptAnswer> = {
  game: "cards",
  next: getNextPuzzle,
  daily: getDailyPuzzles,
  own: getOwnPuzzles,
  Screen: PuzzleScreen,
  titled: (name) => name,
};

export const bgSource: PuzzleSource<BgPuzzleShown, BgAttemptAnswer> = {
  game: "battlegrounds",
  next: getNextBgPuzzle,
  daily: getDailyBgPuzzles,
  own: getOwnBgPuzzles,
  Screen: BgPuzzleScreen,
  titled: (name) => t("Battlegrounds: {name}", { name }),
};

/** `path` for `game`'s puzzles; an address that names no game is the card game's. */
export function puzzlePath(path: string, game: PuzzleGame, query: Readonly<Record<string, string | null>>): string {
  const named = new URLSearchParams(game === "cards" ? {} : { [GAME_PARAM]: game });
  for (const [key, value] of Object.entries(query)) if (value !== null) named.set(key, value);
  const search = named.toString();
  return search === "" ? path : `${path}?${search}`;
}
