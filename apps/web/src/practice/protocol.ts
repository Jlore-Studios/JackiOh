// The practice worker's wire protocol (§9.9, R187). The worker stands where §9.1 puts the server: these shapes
// are all the main thread learns of a practice game (rule 7), bar the e2e-only `PracticeDebug`. A kept game
// crosses as its summary and the human's `viewFor` at each step (R768), never its log, seed or decks; the one
// log that crosses is a finished server-seed game's claim (R1303000), once the game it could help with is over.
// Run fights (R2706000) and Assault fights (R4582000) answer their result once over, never their log.

import { LEAN_NEWEST } from "@jackioh/shared";
import type { Action, ActionBody, CardDefs, DistributiveOmit, EmoteId, FormatPick, LeanPick, PlayerId, PortraitId } from "@jackioh/shared";
import type { ReplayStep } from "@jackioh/engine";
import type { Difficulty } from "@jackioh/engine/config";
import type { AssaultAction, AssaultFightSetup, RunAction, RunFightSetup } from "@jackioh/run";

import type { DeckCosmetics } from "../cards/cosmetics.ts";
import type { LastBoardEntry } from "../wire/generated/LastBoardEntry.ts";
import type { TimerKey } from "../wire/generated/TimerKey.ts";
import type { PracticeClaim } from "../wire/generated/PracticeClaim.ts";
import type { PracticeDebug } from "../wire/generated/PracticeDebug.ts";
import type { PracticeReplayListing } from "../wire/generated/PracticeReplayListing.ts";
import type { PracticeReplaySummary } from "../wire/generated/PracticeReplaySummary.ts";
import type { PracticeSnapshot } from "../wire/generated/PracticeSnapshot.ts";
import type { Puzzle } from "../wire/generated/Puzzle.ts";
import type { PuzzleVerdict } from "../wire/generated/PuzzleVerdict.ts";

export type PracticeDeckChoice =
  /**
   * R1373, R924000: `leanSet`, "More cards from" ("newest" when it deals, R1370, R1371). A game kept before
   * the picker (R668, R768) carries R1373's `leanNewest` instead, so it deals the deck it always dealt.
   */
  | { kind: "random"; leanSet?: LeanPick; leanNewest?: boolean }
  | { kind: "preset"; id: string }
  /** `index` is the 1-based deck number the setup's `saved:<n>` value names. */
  | { kind: "saved"; index: number; cards: string[]; portrait?: string | null; cosmetics?: DeckCosmetics }
  /**
   * R10376000: none: the game is Jlore Jlards, which deals both decks and its shop from the seed, at its complexity
   * level (R10807001); absent is the whole mode.
   */
  | { kind: "jlards"; complexity?: number };

/** R924000: R1373's `leanNewest` read as "newest". */
export function randomDeckLean(choice: PracticeDeckChoice & { kind: "random" }): LeanPick | null {
  return choice.leanSet ?? (choice.leanNewest === true ? LEAN_NEWEST : null);
}

export type PracticeStartConfig = {
  seed: string;
  difficulty: Difficulty;
  humanSeat: PlayerId;
  deck: PracticeDeckChoice;
  /** R6372000: only a free game's Random deck's Format (both decks and the random pools); absent is All sets. */
  format?: FormatPick;
  /**
   * §9.10, R291: a tutorial lesson (`tutorial/lessons.ts`), whose decks and handicaps (R290, R1705005)
   * replace `deck` and `difficulty`'s; the seed and the seat are still this config's.
   */
  lesson?: string;
  /** R417, R508: a lesson ignores it. */
  lastBoard?: LastBoardCard[];
  /** R768: as dealt (R642), for the replay summary. */
  portraits?: { p1: PortraitId; p2: PortraitId };
  /** R10041000: the hand of emotes the human's seat picked, fixed as the game was dealt; absent, it is dealt one (R1341). */
  emoteHand?: readonly EmoteId[];
  /** R923000: the only game that accepts `sandbox` actions; no last board in or out (R508). Never a lesson. */
  sandbox?: true;
  /** #1113, tests only: the AI deck's `banned` ids (the R265/B34/R677 seeds' frozen pool); absent, the live ban. */
  aiBanned?: readonly string[];
  /** R1303000: on a server-issued seed, so its end may be claimed and paid; never a lesson's, a sandbox's or a URL seed. */
  earning?: true;
  /**
   * R2882000: today's deal, the UTC day (`YYYY-MM-DD`) whose seed and seat it plays (`todaysDeal.ts`). It brings
   * no last board and asks the server for no seed, so every device deals it alike; it earns nothing.
   */
  dailyDeal?: string;
  /**
   * DR14, R2706000, R3476000: a dungeon run's fight (`docs/dungeon-run.md` DR5). When set, its
   * decks, handicaps, deck marks and seed replace `deck`, `difficulty`'s handicap and the dealt AI
   * deck: the run deck, its handicap and marks at `humanSeat`, the enemy's deck and handicap at the
   * AI's seat. It brings no last board and leaves none, is kept in its own save slot while in
   * progress but never kept for replay, and earns nothing.
   */
  run?: RunFightSetup;
  /**
   * R4582000, R4582001: an Infinite Assault level's fight (issue #4582). When set, it is the setup
   * `assaultFightSetup` names: the seed, the player's deck and handicap at `humanSeat`, the
   * enemy's deck, handicap and deck marks at the AI's seat. Like `run` it brings no last board
   * and leaves none, leaves the free game's memory alone, earns nothing, and is kept in its own
   * save slot while in progress but never kept for replay.
   */
  assault?: AssaultFightSetup;
  /**
   * R8355000: a puzzle (§17.7), built from its position under its catalog version instead of dealt. The solver
   * is the position's active player; there is no AI seat, no save, no kept game and no lethal hint.
   */
  puzzle?: Puzzle;
};

/** R2706000, R4582000, R8355000: no last board, and the free game's memory stays as it was. */
export function isModeFight(config: PracticeStartConfig): boolean {
  return config.run !== undefined || config.assault !== undefined || config.puzzle !== undefined;
}

/**
 * What the machine tells the page, as `crates/shared`'s practice session writes it (#3099,
 * `wire/generated/`): the snapshot (rule 7, everything the main thread ever gets about the game), a kept
 * game's summary, the claim the server folds (R1303000) and the dev-only debug answer.
 */
export type { PracticeClaim, PracticeDebug, PracticeReplayListing, PracticeReplaySummary, PracticeSnapshot };

/** R417: its card and face only. */
export type LastBoardCard = LastBoardEntry;

/** R1563006: set (`inMs` from the answer) or taken back; the page fires it back as `timerFired`. */
export type PracticeTimer =
  | { command: "set"; key: TimerKey; timer: number; inMs: number }
  | { command: "cancel"; key: TimerKey; timer: number };

/** R8355002: a finished puzzle's verdict and the log judged, which the page sends to the server (R8360001). */
export type PuzzleReport = { verdict: PuzzleVerdict; log: Action[] };

export type PracticeRequest =
  | { id: number; type: "start"; config: PracticeStartConfig }
  /** R668: resume the game saved on this device; R3476000: a run fight from its own slot. */
  | { id: number; type: "resume"; config: PracticeStartConfig }
  | { id: number; type: "act"; action: ActionBody }
  | { id: number; type: "aiStep" }
  | { id: number; type: "catalog" }
  /** R768: newest first; refused while a game is in progress. */
  | { id: number; type: "replays" }
  /**
   * R768: steps `from`, … of a kept game, as the human saw them (R677). A page may hold fewer steps than
   * asked (part 1's reduce budget, or a Glitch swap): the next page starts at `from + steps.length`.
   */
  | { id: number; type: "replay"; game: number; from: number; count: number }
  | { id: number; type: "debug" }
  /** R1303000: refused before the end (rule 7: the log names the AI's hidden cards) and off a server seed. */
  | { id: number; type: "claim" }
  /**
   * DR14, R2706000: a finished dungeon run's fight as the run reads it: the run crate's `run_fight_report` (behind `host`) over the
   * game's setup and log, for the seat the human ended in (R677). Refused before the end and for a
   * game that is no fight. Only the run's action crosses, never the log (rule 7).
   */
  | { id: number; type: "runReport" }
  /**
   * R4582000: a finished Infinite Assault fight as the attempt reads it: `assaultFightReport` over
   * the game's setup and log, for the seat the human ended in. Refused before the end and for a
   * game that is no Assault fight. Only the attempt's action crosses, never the log.
   */
  | { id: number; type: "assaultReport" }
  /** R8355001: a puzzle's last accepted action taken back, or the puzzle back at its position; a finished one reopens. */
  | { id: number; type: "undo" }
  | { id: number; type: "reset" }
  /** R8355002: a finished puzzle's verdict, the judge's on its log. */
  | { id: number; type: "puzzleReport" }
  /** R1563006: a timer the machine set came due (`timers` of an earlier answer); `timer` is its id. */
  | { id: number; type: "timerFired"; key: TimerKey; timer: number };

export type PracticeResponse =
  | { id: number; type: "started"; snapshot: PracticeSnapshot; defs: CardDefs; aiSeat: PlayerId; timers?: PracticeTimer[] }
  | { id: number; type: "snapshot"; snapshot: PracticeSnapshot; timers?: PracticeTimer[] }
  | { id: number; type: "catalog"; defs: CardDefs }
  | { id: number; type: "replays"; replays: PracticeReplayListing[] }
  | { id: number; type: "replay"; game: number; from: number; steps: ReplayStep[]; total: number }
  | { id: number; type: "debug"; debug: PracticeDebug }
  | { id: number; type: "claim"; claim: PracticeClaim }
  /** DR14, R2706000: the run's `FightOver`, or the run's refusal to read the fight. */
  | { id: number; type: "runReport"; action: RunAction }
  | { id: number; type: "runReport"; error: string }
  /** R4582000: the attempt's `fightOver`, or the Assault's refusal to read the fight. */
  | { id: number; type: "assaultReport"; action: AssaultAction }
  | { id: number; type: "assaultReport"; error: string }
  | ({ id: number; type: "puzzleReport" } & PuzzleReport)
  /**
   * R8807000: `refused` when the save asked for is no game; a failure without it says nothing of the save.
   * R9589000: `unloaded` when the worker never loaded, so it received nothing.
   */
  | { id: number; type: "failed"; message: string; refused?: true; unloaded?: true };

export type PracticeRequestBody = DistributiveOmit<PracticeRequest, "id">;

/** #6128: the page's first message; null when the worker loads its own module. */
export type PracticeEngineHandoff = { type: "engine"; module: WebAssembly.Module | null };

/** #6128: a handoff carries no id. */
export function isEngineHandoff(message: PracticeRequest | PracticeEngineHandoff): message is PracticeEngineHandoff {
  return message.type === "engine" && !("id" in message);
}
