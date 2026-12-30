// `@jackioh/ai` and `@jackioh/ai/config` for the web client (docs/v0.3.0/SURFACE.md §10.4): the
// practice opponent (SPEC §9.9) as the client reaches it, with the TypeScript signatures the
// practice core, the tutorial harness and their tests were written against.
//
// The AI is Rust (`crates/ai`), compiled into the WebAssembly module with the engine; `decide`,
// `aiToAct` and `buildAiDeck` below call it through `../wasm`. Its budgets and its shadow ban are the
// Rust AI's own values, read from the module once it is loaded (so the client never restates them,
// CLAUDE.md rule 9), and so are its deck builder's numbers (`AI_DECK`). The emote personas (R645) are
// `jackioh-shared`'s, which `practice/emotes.ts` calls through the module's `bots` (R5269000).
//
// STREAMS. TypeScript's AI drew from an `Rng` object the caller held. The Rust AI draws from the
// stream rebuilt from that object's `(seed, cursor)` and hands back the cursor it stopped at; each
// wrapper then draws the caller's object forward to it, so `rng.cursor` reads afterwards exactly as
// it did (the practice save keeps it, R668).
//
// THE CLOCK. TypeScript's `shouldStop` was a callback, and a callback cannot cross into WebAssembly.
// `decide` takes `deadlineMs` instead, a `Date.now()` time after which the search answers with its
// best so far; absent, there is no clock, and the decision depends only on the state, the stream and
// the budget. The module derives the search's wrap-up from it, past which the beam explores no further so
// that the reply and the other sampled worlds still run (R3498000).

import {
  aiConstants,
  aiToAct as wasmAiToAct,
  buildAiDeck as wasmBuildAiDeck,
  decide as wasmDecide,
  lethalHint as wasmLethalHint,
  whenWasmLoaded,
} from "../wasm/index.ts";
import { advanceTo, type Rng } from "./rng.ts";

import type { AiDeckConstants } from "../wasm/index.ts";
import type { Difficulty } from "./generated/Difficulty.ts";
import type { Format } from "./generated/Format.ts";
import type { GameState } from "./generated/GameState.ts";
import type { ActionBody, PlayerId, SetName } from "./index.ts";

// ---------------------------------------------------------------------------------------------
// the AI's types (the Rust AI's `SearchBudget`, `Decision` and friends, as JSON)
// ---------------------------------------------------------------------------------------------

/** A decision's budget. "Node" = one engine `reduce` call made by the AI, in any determinization. */
export type SearchBudget = {
  /** reduce() calls the whole decision may make, lethal solver and opponent auto-answers included. */
  nodes: number;
  /** Of `nodes`, the most the lethal solver may spend before the beam starts. */
  lethalNodes: number;
  /** Determinizations sampled per decision (K). */
  determinizations: number;
  /** Open lines kept per depth. */
  beamWidth: number;
  /** Children expanded at the root, after move ordering (endTurn always kept on top of this). */
  rootBranching: number;
  /** Children expanded per open line below the root (endTurn always kept on top of this). */
  branching: number;
  /** Actions in one planned line, endTurn included. */
  maxDepth: number;
  /** Best complete lines on determinization 0 that are re-scored on every other determinization. */
  finalists: number;
};

export type AiOptions = {
  /** The AI's own stream; determinize is its only consumer. Drawn forward to where the AI left it. */
  rng: Rng;
  /** Default AI_BUDGET. */
  budget?: SearchBudget;
  /** R10374003: in Jlore Jlards, the strength to play at, whose budget it is. */
  difficulty?: Difficulty;
  /** A `Date.now()` time: past it, the search stops and answers with the best so far. Absent, no clock. */
  deadlineMs?: number;
};

export type DecisionReason = "forced" | "mulligan" | "draw-offer" | "lethal" | "prompt" | "search" | "fallback";

export type SearchStats = {
  nodes: number;
  determinizations: number;
  /** Complete lines scored on determinization 0. */
  lines: number;
  /** Simulated reduce calls that threw or were refused; never escape `decide`. */
  simErrors: number;
  /**
   * Of `simErrors`, those that panicked (#1429): always 0 here, since in WebAssembly a panic is a trap
   * and no decision comes back. The native gates fail on any.
   */
  simPanics: number;
  stoppedBy: "exhausted" | "budget" | "clock";
  /**
   * R3498000: the shortlisted lines on determinization 0 scored after a simulated reply; 0 when the
   * decision never reached the reply.
   */
  replied: number;
  /**
   * R3498000: the determinizations the finalists were scored on, determinization 0 included; 0 when the
   * decision never reached its finalists.
   */
  worldsScored: number;
  /**
   * R4447000: the finalist replays on determinizations 1 and on, over the worlds every finalist was
   * scored on, that met a step their world does not offer; an answer to the seat's own prompt there
   * (#1636) is not one. 0 when the decision never reached its finalists.
   */
  replaysCut: number;
  /** Mean score of the chosen line across determinizations (0 for forced/mulligan/draw-offer). */
  score: number;
};

export type Decision = {
  action: ActionBody;
  reason: DecisionReason;
  /** The planned line this action starts. Only line[0] is ever played; the AI re-plans after it. */
  line: ActionBody[];
  stats: SearchStats;
};

export type AiDeckOptions = {
  /** Default SHADOW_BAN_IDS; pass [] for a human's random deck. */
  banned?: readonly string[];
  /** Ids forced in (the sweep); must be non-token and not banned. */
  include?: readonly string[];
  /** A tag to lean on; undefined = roll one (AI_DECK.themeChance), null = none. */
  theme?: string | null;
  /** The seat's handicap manaCap; default MAX_MANA. Shifts the curve and the uncastable test. */
  manaCap?: number;
  /** R390: these ids' weights are multiplied by `by` (the sweep's pass 2, as `themeBoost` leans a theme). */
  boost?: { ids: readonly string[]; by: number };
  /**
   * R1370: a set at least AI_DECK.leanMinShare of the deck comes from (a hard floor); absent, none,
   * and the deck is the one the seed always dealt. "More cards from the newest set" passes
   * `newestShippedSet()` (R1371, R1373).
   */
  leanSet?: SetName;
  /**
   * R1390: the sets the draw never deals from. Default the AI's soft gate (`AI_DECK_GATED_SETS`, the
   * Stinkyscape++ set alone since its release, R5677000); pass [] beside `banned: []` for a human's random deck.
   */
  gatedSets?: readonly SetName[];
  /**
   * R6368000: the format whose sets alone are dealt, on top of `gatedSets`; absent, every shipped set, the
   * deck the seed always dealt. A `leanSet` or an `include` outside it is refused.
   */
  format?: Format;
  /** R9288000: a player's random deck, primed by its first cards; absent, the deal the AI's own decks keep. */
  primed?: boolean;
};

export type { AiDeckConstants };

// ---------------------------------------------------------------------------------------------
// the Rust AI's own numbers, once the module is loaded
// ---------------------------------------------------------------------------------------------

/**
 * The practice AI's budget (SPEC §9.9): the same at every difficulty (R180). Like the two below, a
 * live binding the module fills as soon as it is loaded: the practice worker imports this file
 * before its first message awaits `loadWasm`, and reads the value only after.
 */
export let AI_BUDGET: SearchBudget;

/** The quality gates' budget, and the shadow-ban sweep's: the browser's own. */
export let AI_GATE_BUDGET: SearchBudget;

/** R186: the ids the AI never deals itself, sorted. */
export let SHADOW_BAN_IDS: readonly string[];

/** Issue #1113: the frozen fixture pool the seeded fixtures deal from, sorted. Never updated. */
export let FIXTURE_BANNED_IDS: readonly string[];

/** R5678004: the sets the frozen fixture pool never deals from, whatever the live gate. */
export let FIXTURE_GATED_SETS: readonly SetName[];

/** SPEC §9.9, R1370: the deck builder's numbers, `leanMinShare` among them (CLAUDE.md rule 9). */
export let AI_DECK: AiDeckConstants;

whenWasmLoaded(() => {
  const constants = aiConstants();
  AI_BUDGET = constants.AI_BUDGET;
  AI_GATE_BUDGET = constants.AI_GATE_BUDGET;
  SHADOW_BAN_IDS = constants.SHADOW_BAN_IDS;
  FIXTURE_BANNED_IDS = constants.FIXTURE_BANNED_IDS;
  FIXTURE_GATED_SETS = constants.FIXTURE_GATED_SETS;
  AI_DECK = constants.AI_DECK;
});

// ---------------------------------------------------------------------------------------------
// the AI's entry points
// ---------------------------------------------------------------------------------------------

/** R187, R188: whether `seat` owes an action the AI should take now. */
export function aiToAct(state: GameState, seat: PlayerId): boolean {
  return wasmAiToAct(state, seat);
}

/**
 * R2102000: whether `seat` has a sure win this turn by what it can see, for the practice AI's
 * lethal hint. Like `decide` it reads the true state only through `redact` (R185), on the Rust side,
 * so the AI's hidden cards never change its answer. False outside `seat`'s own main phase, and when
 * the check is still running at `deadlineMs`, a `Date.now()` time as `decide`'s is; absent, no clock.
 */
export function lethalHint(state: GameState, seat: PlayerId, deadlineMs?: number): boolean {
  return wasmLethalHint(state, seat, deadlineMs ?? 0);
}

/**
 * One decision for `seat` (SPEC §9.9). Reads the true state only through `aiToAct` and `redact`
 * (R185), on the Rust side. Null when the AI owes nothing.
 */
export function decide(state: GameState, seat: PlayerId, options: AiOptions): Decision | null {
  const { rng } = options;
  const { decision, rngCursor } = wasmDecide(
    state,
    seat,
    {
      rngSeed: rng.seed,
      rngCursor: rng.cursor,
      ...(options.budget === undefined ? {} : { budget: options.budget }),
      ...(options.difficulty === undefined ? {} : { difficulty: options.difficulty }),
    },
    options.deadlineMs ?? 0,
  );
  advanceTo(rng, rngCursor);
  return decision;
}

/** A deck of `size` ids for a seat (R186's shadow ban unless `banned` says otherwise), drawn from `rng`. */
export function buildAiDeck(rng: Rng, size: number, options: AiDeckOptions = {}): string[] {
  const { deck, rngCursor } = wasmBuildAiDeck({ rngSeed: rng.seed, rngCursor: rng.cursor, size, ...options });
  advanceTo(rng, rngCursor);
  return deck;
}
