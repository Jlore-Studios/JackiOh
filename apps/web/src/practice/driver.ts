// The practice worker's driver (§9.9, R187): `crates/shared`'s `host/practice` machine (#3099, behind
// `practiceCall`) decides everything; this is its I/O: the save store, the AI's search and the lethal check under
// wall-clock caps (the pure crates read no clock, rule 4), the card data, and the web content a config names.
//
// Rule 7: the ONLY practice file that holds the game and imports `decide` and `lethalHint`, never loaded by the
// page; only a `PracticeSnapshot` crosses `handle`, the worker standing where §9.1 puts the server. The sure-win
// check (R2102000, R2291000) is asked of the human's own redaction, so the AI's hidden cards never steer it.
//
// The worker dies with the page, so a free game is saved after every answer (R668) and folded again after a
// reload; the newest PRACTICE_REPLAYS_KEPT that ended (not a lesson, nor one Glitch voided, R679) are kept for
// replay (R768), each step the human's seat's `viewFor` (R677). None crosses to the page: their logs name the
// AI's hidden cards. `replays` folds none of them, which would stall the worker.
//
// Claims (R1303000) and run fights (DR14, R2706000) are relayed as they are; an Assault fight's report
// (R4582000) is asked here, over the machine's setup and log.

import { CATALOG_VERSION } from "@jackioh/cards";
import { createRng, registeredCatalog, type GameState, type ReplayOpen, type ReplayRefusal } from "@jackioh/engine";
import { AI_BUDGET, decide, lethalHint, type SearchBudget } from "@jackioh/ai";
import type { ActionBody, CardDefs, PlayerId } from "@jackioh/shared";

import { PRACTICE_REPLAYS_CACHED } from "./config.ts";
import { lessonById } from "../tutorial/lessons.ts";
import { assaultFightReport, catalogAt, practiceCall, seatPlayedBy } from "../wasm/index.ts";
import { presetById } from "./decks.ts";
import type { PracticeSave, PracticeSaveStore } from "./saveStore.ts";
import type { AiAsk } from "../wire/generated/AiAsk.ts";
import type { PracticeConfig } from "../wire/generated/PracticeConfig.ts";
import type { PracticeEvent } from "../wire/generated/PracticeEvent.ts";
import type { PracticeHost as PracticeMachine } from "../wire/generated/PracticeHost.ts";
import type { PracticeOutput } from "../wire/generated/PracticeOutput.ts";
import type { PracticeReplay } from "../wire/generated/PracticeReplay.ts";
import type { PuzzleVerdict } from "../wire/generated/PuzzleVerdict.ts";
import type { ReplayVerdict } from "../wire/generated/ReplayVerdict.ts";
import type { RunReport } from "../wire/generated/RunReport.ts";
import type {
  PracticeClaim,
  PracticeDebug,
  PracticeRequest,
  PracticeResponse,
  PracticeSnapshot,
  PracticeStartConfig,
  PracticeTimer,
} from "./protocol.ts";
import { messageOf } from "../net/errors.ts";

export type PracticeDriverEnv = {
  /**
   * The AI's and the lethal hint's (R2102000) wall clock, in `Date.now()` terms: the clock the WebAssembly
   * side reads against the deadline; 0 is no clock. Also the time a finished game is kept at (R768).
   */
  now: () => number;
  /** answer `debug` only when true */
  dev: boolean;
  /** default AI_BUDGET */
  budget?: SearchBudget;
  /** R668, R768: where games are kept; absent, nothing is kept. */
  saves?: PracticeSaveStore;
};

/** `handle` never throws: anything that goes wrong comes back as `"failed"`. */
export type PracticeDriver = {
  handle(request: PracticeRequest): PracticeResponse;
};

/** R4582001: an Assault fight is kept in its own slot; R8355000: a puzzle in none. */
type SaveSlot = "free" | "run" | "assault" | "none";

type Carried = {
  aiSeat?: PlayerId;
  snapshot?: PracticeSnapshot;
  decide?: AiAsk;
  claim?: PracticeClaim;
  debug?: PracticeDebug;
  report?: RunReport;
  verdict?: PuzzleVerdict;
  timers: PracticeTimer[];
};

/** R8807000: the game asked for is refused, so the page may forget it; any other failure says nothing of the save. */
class Refusal extends Error {}

/** The boundary's wrapping of a WebAssembly trap (`wasm/index.ts`). */
function isEnginePanic(cause: unknown): boolean {
  return cause instanceof Error && cause.cause instanceof WebAssembly.RuntimeError;
}

/** Puts in a preset's cards and a lesson's decks; the machine refuses one this build does not know. */
function machineConfig(config: PracticeStartConfig): PracticeConfig {
  const { aiBanned, deck, ...rest } = config;
  const lesson = config.lesson === undefined ? undefined : lessonById(config.lesson);
  return {
    ...rest,
    deck: withPresetCards(deck),
    ...(aiBanned === undefined ? {} : { aiBanned: [...aiBanned] }),
    ...(lesson === undefined
      ? {}
      : { lessonDeal: { humanDeck: [...lesson.humanDeck], aiDeck: [...lesson.aiDeck], poolHold: lesson.poolHold } }),
  };
}

/** A save or a kept game written before this build has not the preset's list. */
function withPresetCards(deck: PracticeConfig["deck"]): PracticeConfig["deck"] {
  if (deck.kind !== "preset" || deck.cards !== undefined) return deck;
  const preset = presetById(deck.id);
  return preset === undefined ? deck : { ...deck, cards: [...preset.cards] };
}

function withCards<T extends { config: PracticeConfig }>(kept: T): T {
  return { ...kept, config: { ...kept.config, deck: withPresetCards(kept.config.deck) } };
}

export function createPracticeDriver(env: PracticeDriverEnv): PracticeDriver {
  const budget = env.budget ?? AI_BUDGET;
  /** null before a start. */
  let machine: PracticeMachine | null = null;
  /** R4582001: the running game is an Infinite Assault fight. */
  let assault = false;

  /** From the page's config, never the machine. */
  function saveSlot(): SaveSlot {
    if (assault) return "assault";
    if (machine?.config.puzzle !== undefined) return "none";
    return machine?.config.run !== undefined ? "run" : "free";
  }
  /** R768: each kept game's verdict: null when it folds, else part 1's refusal. */
  const verdicts = new Map<number, ReplayRefusal | null>();
  /** The last PRACTICE_REPLAYS_CACHED kept games opened, the oldest first. */
  const opened = new Map<number, ReplayOpen>();

  function current(): PracticeMachine {
    if (machine === null) throw new Error("no practice game is running: send start first");
    return machine;
  }

  /** R768: none when nothing is kept. */
  function keptNumbers(): number[] | undefined {
    return env.saves?.readReplays().map((replay) => replay.summary.game);
  }

  /** R2102000: a lethal check that runs past its cap, or throws, gives no hint. */
  function lethalFor(game: GameState, seat: PlayerId, clockMs: number): boolean {
    const now = env.now();
    try {
      return lethalHint(game, seat, now > 0 ? now + clockMs : undefined);
    } catch {
      return false;
    }
  }

  function carryOut(outputs: readonly PracticeOutput[], game: GameState, now: number, slot: SaveSlot): Carried {
    const carried: Carried = { timers: [] };
    for (const output of outputs) {
      switch (output.output) {
        case "began":
          carried.aiSeat = output.aiSeat;
          break;
        case "save":
          // R668, R3476000, R4582001: the free game, a run fight and an Assault fight each in its own slot.
          if (slot === "none") break;
          if (slot === "assault") env.saves?.writeAssaultFight(output.save);
          else if (slot === "run") env.saves?.writeRunFight(output.save);
          else env.saves?.write(output.save);
          break;
        case "keep": {
          const saves = env.saves;
          if (saves !== undefined) saves.writeReplays([...saves.readReplays(), output.replay].slice(-output.keep));
          break;
        }
        case "timer":
          // R1563006: the delay is from this answer's clock.
          carried.timers.push(
            output.command.command === "set"
              ? { command: "set", key: output.command.key, timer: output.command.id, inMs: Math.max(0, output.command.at - now) }
              : { command: "cancel", key: output.command.key, timer: output.command.id },
          );
          break;
        case "snapshot":
          carried.snapshot = output.snapshot;
          break;
        case "lethal":
          if (carried.snapshot !== undefined && lethalFor(game, output.ask.seat, output.ask.clockMs)) {
            carried.snapshot = { ...carried.snapshot, lethal: true };
          }
          break;
        case "decide":
          carried.decide = output.ask;
          break;
        case "claim":
          carried.claim = output.claim;
          break;
        case "debug":
          carried.debug = output.debug;
          break;
        case "runReport":
          carried.report = output.report;
          break;
        case "puzzleReport":
          carried.verdict = output.verdict;
          break;
        case "failed":
          throw new Error(output.message);
        case "finished":
        case "voided":
          // A practice game on a device records no end (§9.9).
          break;
      }
    }
    return carried;
  }

  function step(event: PracticeEvent): Carried {
    const now = env.now();
    const answer = practiceCall({ op: "step", host: current(), event, now });
    if (answer.reply !== "stepped") throw new Error(`the practice engine answered "${answer.reply}" unexpectedly`);
    machine = answer.host;
    return carryOut(answer.outputs, answer.host.game, now, saveSlot());
  }

  /** The machine's refusal is the failure, and no game exists. */
  function begin(answer: ReturnType<typeof practiceCall>, now: number): Carried {
    if (answer.reply === "refused") throw new Refusal(answer.message);
    if (answer.reply !== "stepped") throw new Error(`the practice engine answered "${answer.reply}" unexpectedly`);
    machine = answer.host;
    return carryOut(answer.outputs, answer.host.game, now, saveSlot());
  }

  /** R8807000: a save this build cannot parse throws instead of being refused, and is a refusal too. */
  function resumeCall(config: PracticeStartConfig, saved: PracticeSave | null, now: number): ReturnType<typeof practiceCall> {
    try {
      return practiceCall({
        op: "resume",
        config: machineConfig(config),
        save: saved === null ? null : withCards(saved),
        catalog: CATALOG_VERSION,
        ...(keptNumbers() === undefined ? {} : { kept: keptNumbers() }),
        now,
      });
    } catch (cause) {
      if (isEnginePanic(cause)) throw cause;
      throw new Refusal(messageOf(cause));
    }
  }

  function timersOf(carried: Carried): { timers?: PracticeTimer[] } {
    return carried.timers.length === 0 ? {} : { timers: carried.timers };
  }

  function snapshotOf(carried: Carried): PracticeSnapshot {
    if (carried.snapshot === undefined) throw new Error("the practice engine answered with no snapshot");
    return carried.snapshot;
  }

  /** R8355000: a puzzle shows the cards of the version it plays under. */
  function defsOf(host: PracticeMachine): CardDefs {
    if (host.config.puzzle === undefined) return registeredCatalog();
    const defs = catalogAt(host.catalog);
    if (defs === null) throw new Error(`this build carries no catalog ${host.catalog}`);
    return defs;
  }

  function started(id: number, carried: Carried): PracticeResponse {
    if (carried.aiSeat === undefined) throw new Error("the practice engine began no game");
    return {
      id,
      type: "started",
      snapshot: snapshotOf(carried),
      defs: defsOf(current()),
      aiSeat: carried.aiSeat,
      ...timersOf(carried),
    };
  }

  function actAnswer(id: number, carried: Carried): PracticeResponse {
    return { id, type: "snapshot", snapshot: snapshotOf(carried), ...timersOf(carried) };
  }

  /** R188: a decision that gives nothing usable falls back, in the machine. */
  function aiStep(id: number): PracticeResponse {
    let carried = step({ event: "aiTurn" });
    const ask = carried.decide;
    if (ask !== undefined) {
      const rng = createRng(ask.rngSeed, ask.rngCursor);
      let body: ActionBody | null = null;
      try {
        const t0 = env.now();
        const decision = decide(current().game, ask.seat, {
          rng,
          budget,
          ...(t0 > 0 ? { deadlineMs: t0 + ask.clockMs } : {}),
        });
        body = decision?.action ?? null;
      } catch {
        // `decide` promises never to throw; if it does, the machine's fallback still moves the game.
      }
      carried = step({ event: "decided", moved: { body, rngCursor: rng.cursor } });
    }
    return { id, type: "snapshot", snapshot: snapshotOf(carried), ...timersOf(carried) };
  }

  /** R768: going back to an opened game folds it no second time. */
  function replayAnswer(id: number, game: number, from: number, count: number): PracticeResponse {
    const replay = env.saves?.readReplays().find((kept) => kept.summary.game === game);
    if (replay === undefined) throw new Error(`no finished practice game ${String(game)} is kept on this device`);
    const held = opened.get(game);
    const answer = practiceCall({
      op: "replay",
      replay: withCards(replay),
      ...(held === undefined ? {} : { open: held }),
      from,
      count,
      build: CATALOG_VERSION,
    });
    if (answer.reply !== "replayed") throw new Error(`the practice engine answered "${answer.reply}" unexpectedly`);
    const { open, page } = answer.answer;
    // Opened again, it moves to the newest end, so it is the last to be dropped.
    opened.delete(game);
    opened.set(game, open);
    verdicts.set(game, open.kind === "ready" ? null : open.reason);
    if (opened.size > PRACTICE_REPLAYS_CACHED) {
      // A Map keeps insertion order, so its first key is the game opened longest ago.
      const oldest = opened.keys().next().value;
      if (oldest !== undefined) opened.delete(oldest);
    }
    if (page.page === "refused") throw new Error(page.message);
    return { id, type: "replay", game, from: page.from, steps: page.steps, total: page.total };
  }

  /** R768: replays wait for the game to be over: the machine says whether it is. */
  function refuseWhilePlaying(): void {
    if (machine !== null) step({ event: "replays" });
  }

  function listReplays(id: number): PracticeResponse {
    const kept: readonly PracticeReplay[] = env.saves?.readReplays() ?? [];
    const known: ReplayVerdict[] = [...verdicts].map(([game, refusal]) => ({ game, refusal }));
    const answer = practiceCall({ op: "replays", replays: kept.map(withCards), verdicts: known, build: CATALOG_VERSION });
    if (answer.reply !== "listed") throw new Error(`the practice engine answered "${answer.reply}" unexpectedly`);
    return { id, type: "replays", replays: answer.replays };
  }

  /**
   * R4582000: the finished Assault fight as the attempt reads it: `assaultFightReport` over the
   * machine's setup and log, for the seat the human ended in (R677). Only the action crosses
   * (rule 7).
   */
  function assaultReport(id: number): PracticeResponse {
    const host = current();
    if (!assault) throw new Error("this practice game is not an Infinite Assault fight");
    if (host.game.result === null) throw new Error("a fight is reported only once it is over");
    const report = assaultFightReport({ ...host.options, log: host.log }, seatPlayedBy(host.game, host.config.humanSeat));
    return "action" in report
      ? { id, type: "assaultReport", action: report.action }
      : { id, type: "assaultReport", error: report.error };
  }

  function handleUnsafe(request: PracticeRequest): PracticeResponse {
    switch (request.type) {
      case "start": {
        // Even a failed start replaces the running game, so no request lands on the previous one.
        machine = null;
        assault = request.config.assault !== undefined;
        const now = env.now();
        const carried = begin(
          practiceCall({
            op: "start",
            config: machineConfig(request.config),
            catalog: CATALOG_VERSION,
            ...(keptNumbers() === undefined ? {} : { kept: keptNumbers() }),
            now,
          }),
          now,
        );
        return started(request.id, carried);
      }
      case "resume": {
        // Even a failed resume replaces the running game.
        machine = null;
        assault = request.config.assault !== undefined;
        // R668, R3476000, R4582001: each from its own slot.
        const saved = assault
          ? (env.saves?.readAssaultFight() ?? null)
          : request.config.run !== undefined
            ? (env.saves?.readRunFight() ?? null)
            : (env.saves?.read() ?? null);
        // R8807000: a free game's slot a store could not read may hold it, so the machine is not asked.
        if (!assault && request.config.run === undefined && saved === null && env.saves?.unread() === true) {
          throw new Error("the saved practice game could not be read on this device");
        }
        const now = env.now();
        return started(request.id, begin(resumeCall(request.config, saved, now), now));
      }
      case "act":
        current();
        return actAnswer(request.id, step({ event: "act", body: request.action }));
      case "timerFired":
        // R1563006: the machine decides what a due timer means.
        current();
        return actAnswer(request.id, step({ event: "timerFired", key: request.key, id: request.timer }));
      case "aiStep":
        current();
        return aiStep(request.id);
      case "catalog":
        // §5.1: the catalog is public, so the setup previews decks before any game exists.
        return { id: request.id, type: "catalog", defs: registeredCatalog() };
      case "replays":
        refuseWhilePlaying();
        return listReplays(request.id);
      case "replay":
        refuseWhilePlaying();
        return replayAnswer(request.id, request.game, request.from, request.count);
      case "debug": {
        if (!env.dev) return { id: request.id, type: "failed", message: "debug is available only in a development build" };
        current();
        const { debug } = step({ event: "debug" });
        if (debug === undefined) throw new Error("the practice engine answered with no debug");
        return { id: request.id, type: "debug", debug };
      }
      case "claim": {
        current();
        const { claim } = step({ event: "claim" });
        if (claim === undefined) throw new Error("the practice engine answered with no claim");
        return { id: request.id, type: "claim", claim };
      }
      case "runReport": {
        current();
        const { report } = step({ event: "runReport" });
        if (report === undefined) throw new Error("the practice engine answered with no report");
        return "action" in report
          ? { id: request.id, type: "runReport", action: report.action }
          : { id: request.id, type: "runReport", error: report.error };
      }
      case "assaultReport":
        return assaultReport(request.id);
      case "undo":
      case "reset":
        current();
        return actAnswer(request.id, step({ event: request.type }));
      case "puzzleReport": {
        current();
        const { verdict } = step({ event: "puzzleReport" });
        if (verdict === undefined) throw new Error("the practice engine answered with no verdict");
        return { id: request.id, type: "puzzleReport", verdict };
      }
    }
  }

  return {
    handle(request: PracticeRequest): PracticeResponse {
      try {
        return handleUnsafe(request);
      } catch (cause) {
        const refused = cause instanceof Refusal ? { refused: true as const } : {};
        return { id: request.id, type: "failed", message: messageOf(cause), ...refused };
      }
    },
  };
}
