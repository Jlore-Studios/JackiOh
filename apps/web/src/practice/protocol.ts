// The practice worker's wire protocol (§9.9, R187). The worker stands where §9.1 puts the server: these shapes
// are all the main thread learns of a practice game (rule 7), bar the e2e-only `PracticeDebug`. A kept game
// crosses as its summary and the human's `viewFor` at each step (R768), never its log, seed or decks; the one
// log that crosses is a finished server-seed game's claim (R1303000). Run fights (R2706000) and Assault fights
// (R4582000) answer their result once over, never their log.

import { LEAN_NEWEST } from "@jackioh/shared";
import type { ActionBody, CardDefs, DistributiveOmit, LeanPick, PlayerId, PortraitId } from "@jackioh/shared";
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

export type PracticeDeckChoice =
  /** R1373, R924000: `leanSet` (R1370, R1371); a game kept before it (R668, R768) has `leanNewest`. */
  | { kind: "random"; leanSet?: LeanPick; leanNewest?: boolean }
  | { kind: "preset"; id: string }
  | { kind: "saved"; index: number; cards: string[]; portrait?: string | null; cosmetics?: DeckCosmetics };

/** R924000: R1373's `leanNewest` read as "newest". */
export function randomDeckLean(choice: PracticeDeckChoice & { kind: "random" }): LeanPick | null {
  return choice.leanSet ?? (choice.leanNewest === true ? LEAN_NEWEST : null);
}

export type PracticeStartConfig = {
  seed: string;
  difficulty: Difficulty;
  humanSeat: PlayerId;
  deck: PracticeDeckChoice;
  /** §9.10, R291: its decks and handicaps (R290, R1705005) replace `deck` and `difficulty`'s. */
  lesson?: string;
  /** R417, R508: a lesson ignores it. */
  lastBoard?: LastBoardCard[];
  /** R768: as dealt (R642), for the replay summary. */
  portraits?: { p1: PortraitId; p2: PortraitId };
  /** R923000: the only game that accepts `sandbox` actions; no last board in or out (R508). */
  sandbox?: true;
  /** #1113, tests only: the AI deck's `banned` ids (the R265/B34/R677 seeds' frozen pool); absent, the live ban. */
  aiBanned?: readonly string[];
  /** R1303000: on a server-issued seed, so its end may be claimed and paid. */
  earning?: true;
  /** R2882000: the UTC day (`YYYY-MM-DD`); no last board, no server seed, earns nothing. */
  dailyDeal?: string;
  /** DR14, R2706000, R3476000: its decks, handicaps, marks and seed replace the config's (DR5); never kept for replay. */
  run?: RunFightSetup;
  /** R4582000, R4582001: `assaultFightSetup`'s (#4582); otherwise like `run`. */
  assault?: AssaultFightSetup;
};

/** R2706000, R4582000: no last board, and the free game's memory stays as it was. */
export function isModeFight(config: PracticeStartConfig): boolean {
  return config.run !== undefined || config.assault !== undefined;
}

/** As `crates/shared`'s practice session writes them (#3099); the snapshot is all the page learns (rule 7, R1303000). */
export type { PracticeClaim, PracticeDebug, PracticeReplayListing, PracticeReplaySummary, PracticeSnapshot };

/** R417: its card and face only. */
export type LastBoardCard = LastBoardEntry;

/** R1563006: set (`inMs` from the answer) or taken back; the page fires it back as `timerFired`. */
export type PracticeTimer =
  | { command: "set"; key: TimerKey; timer: number; inMs: number }
  | { command: "cancel"; key: TimerKey; timer: number };

export type PracticeRequest =
  | { id: number; type: "start"; config: PracticeStartConfig }
  /** R668: resume the game saved on this device; R3476000: a run fight from its own slot. */
  | { id: number; type: "resume"; config: PracticeStartConfig }
  | { id: number; type: "act"; action: ActionBody }
  | { id: number; type: "aiStep" }
  | { id: number; type: "catalog" }
  /** R768: newest first; refused while a game is in progress. */
  | { id: number; type: "replays" }
  /** R768: as the human saw them (R677); a page may hold fewer steps than asked. */
  | { id: number; type: "replay"; game: number; from: number; count: number }
  | { id: number; type: "debug" }
  /** R1303000: refused before the end (rule 7: the log names the AI's hidden cards) and off a server seed. */
  | { id: number; type: "claim" }
  /** DR14, R2706000: `run_fight_report` for the human's final seat (R677); refused before the end. */
  | { id: number; type: "runReport" }
  /** R4582000: `assaultFightReport` for the human's final seat; refused before the end. */
  | { id: number; type: "assaultReport" }
  /** R1563006. */
  | { id: number; type: "timerFired"; key: TimerKey; timer: number };

export type PracticeResponse =
  | { id: number; type: "started"; snapshot: PracticeSnapshot; defs: CardDefs; aiSeat: PlayerId; timers?: PracticeTimer[] }
  | { id: number; type: "snapshot"; snapshot: PracticeSnapshot; timers?: PracticeTimer[] }
  | { id: number; type: "catalog"; defs: CardDefs }
  | { id: number; type: "replays"; replays: PracticeReplayListing[] }
  | { id: number; type: "replay"; game: number; from: number; steps: ReplayStep[]; total: number }
  | { id: number; type: "debug"; debug: PracticeDebug }
  | { id: number; type: "claim"; claim: PracticeClaim }
  /** DR14, R2706000: or the run's refusal. */
  | { id: number; type: "runReport"; action: RunAction }
  | { id: number; type: "runReport"; error: string }
  /** R4582000: or the Assault's refusal. */
  | { id: number; type: "assaultReport"; action: AssaultAction }
  | { id: number; type: "assaultReport"; error: string }
  | { id: number; type: "failed"; message: string };

export type PracticeRequestBody = DistributiveOmit<PracticeRequest, "id">;

/** #6128: the page's first message; null when the worker loads its own module. */
export type PracticeEngineHandoff = { type: "engine"; module: WebAssembly.Module | null };

/** #6128: a handoff carries no id. */
export function isEngineHandoff(message: PracticeRequest | PracticeEngineHandoff): message is PracticeEngineHandoff {
  return message.type === "engine" && !("id" in message);
}
