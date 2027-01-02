// Each game's puzzles as the Puzzles screens read and play them (R9974001): the card game's (§17.12) and Battlegrounds'
// (§18.15), which keep their ratings, streaks and Dailies apart.

import type { ComponentType, ReactNode } from "react";

import { t } from "../i18n/i18n.ts";
import { getDailyBgPuzzles, getBgPuzzleHall, getNextBgPuzzle, getOwnBgPuzzles, type BgAttemptAnswer, type BgPuzzleShown } from "../net/battlegroundsPuzzles.ts";
import { GAME_PARAM } from "../net/navigate.ts";
import {
  getDailyPuzzles,
  getNextPuzzle,
  getOwnPuzzles,
  getPuzzleHall,
  type AttemptAnswer,
  type AttemptMode,
  type DailyPuzzleState,
  type PuzzleHall,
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
  mode: AttemptMode;
  ratedMode: boolean;
  heading: string;
  /** Shown beside the puzzle's, for an account. */
  ownRating: number | null;
  next: { label: string; onClick: () => void; busy?: boolean };
  onLeave: () => void;
  onAnswered?: (answer: A) => void;
  hostFactory?: () => PracticeHost;
  /** R8366002: a Hall of Fame puzzle solved before, whose solution is shown again. */
  solvedBefore?: boolean;
  /** What an answered try earned, under its result. */
  earned?: (answer: A) => ReactNode;
  /** Shown once asked for (R9975002). */
  hint?: string;
};

export type OwnNumbers = { rating: number; streak: number; dailies: TierCounts; hallSolved: number };

/** A Hall of Fame as its screen lists it. `hint` is Battlegrounds' puzzles'; only the card game's earns card backs. */
export type ListedHall<P> = {
  puzzles: { title: string; hint?: string; puzzle: P; solved: boolean }[];
  solved: number;
} & Pick<PuzzleHall, "rewards" | "granted">;

export type PuzzleSource<P extends PlayedPuzzle, A extends { rating: RatingMove | null }> = {
  game: PuzzleGame;
  next: (who: Puzzler, tier: PickedTier) => Promise<{ puzzle: P; rating: number | null }>;
  daily: (who: Puzzler, day: string | null) => Promise<{ day: string; puzzles: { tier: PickedTier; puzzle: P | null; state: DailyPuzzleState }[] }>;
  own: () => Promise<OwnNumbers>;
  hall: (who: Puzzler) => Promise<ListedHall<P>>;
  /** The card backs an answer granted. */
  granted: (answer: A) => readonly string[];
  Screen: ComponentType<PuzzlePlayProps<P, A>>;
  /** A screen's name, saying whose puzzles it has where that is not the card game. */
  titled: (name: string) => string;
};

export const cardSource: PuzzleSource<Puzzle, AttemptAnswer> = {
  game: "cards",
  next: getNextPuzzle,
  daily: getDailyPuzzles,
  own: getOwnPuzzles,
  hall: getPuzzleHall,
  granted: (answer) => answer.granted,
  Screen: PuzzleScreen,
  titled: (name) => name,
};

export const bgSource: PuzzleSource<BgPuzzleShown, BgAttemptAnswer> = {
  game: "battlegrounds",
  next: getNextBgPuzzle,
  daily: getDailyBgPuzzles,
  own: getOwnBgPuzzles,
  hall: async (who) => ({ ...(await getBgPuzzleHall(who)), rewards: [], granted: [] }),
  granted: () => [],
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
