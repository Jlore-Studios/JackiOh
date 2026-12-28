// The practice game as the page drives it (§9.9): one host, one request in flight, and the pacing loop that
// plays the AI's turn one visible action at a time. It holds snapshots, never a state (rule 7).
//
// Nothing waits on the human: in the mulligan (R265) both seats owe an answer and neither changes the other
// (R266). The machine's clock (R1563006) states a question sequence's window (Meditative+ #20 KY's
// Competition) as a timer the controller only keeps and fires back.
//
// The gap starts once the board has caught up (BUILD M5-T4), else the AI's whole first turn ran while the
// board still drew the mulligan; the AI also waits while any `setHold` reason is held ("voice" from
// `data-speaking`).

import { opponentOf, type ActionBody, type CardDefs, type PlayerId, type PlayerView } from "@jackioh/shared";
import type { AssaultAction, RunAction } from "@jackioh/run";

import type { PracticePacing } from "./config.ts";
import type { PracticeHost } from "./host.ts";
import { readLastBoard, writeLastBoard } from "./lastBoard.ts";
import { clearPracticeResume, writePracticeResume } from "./resume.ts";
import { isModeFight } from "./protocol.ts";
import type {
  PracticeClaim,
  PracticeDebug,
  PracticeRequestBody,
  PracticeResponse,
  PracticeSnapshot,
  PracticeStartConfig,
  PracticeTimer,
  PuzzleReport,
} from "./protocol.ts";
import type { ReplaySource } from "../replay/source.ts";
import { practiceReplaySource, type PracticeReplayKept } from "../replay/sources.ts";
import { messageOf } from "../net/errors.ts";

type PracticePhase = "idle" | "starting" | "playing" | "over" | "failed";

export type PracticeControllerState = {
  phase: PracticePhase;
  config: PracticeStartConfig | null;
  aiSeat: PlayerId | null;
  defs: CardDefs | null;
  snapshot: PracticeSnapshot | null;
  thinking: boolean;
  failure: string | null;
  /** R8807000: a failed start or resume was refused, rather than failed to run. */
  refused: boolean;
  /** R9589000: a failed start or resume never reached a worker: it did not load. */
  unloaded: boolean;
};

export type PracticeTimers = {
  setTimeout: (fn: () => void, ms: number) => unknown;
  clearTimeout: (handle: unknown) => void;
};

export type PracticeController = {
  getState(): PracticeControllerState;
  subscribe(fn: () => void): () => void;
  /** R7047000: false when the game was remembered with a write the device refused; else true. */
  start(config: PracticeStartConfig): Promise<boolean>;
  /** R668, R8807000: a save that is refused is forgotten; one that only failed to open is left. Answers as `start`. */
  resume(config: PracticeStartConfig): Promise<boolean>;
  /** Queued behind any in-flight request. */
  act(action: ActionBody): void;
  /** While the board animates a view, the AI's next step waits. */
  setBoardBusy(busy: boolean): void;
  /** Holding a reason twice is holding it once. */
  setHold(reason: string, held: boolean): void;
  debug(): Promise<PracticeDebug>;
  /** R1303000: the finished game's claim, for the server to check; rejected while the game runs and for a game not on a server seed, as the worker refuses them. */
  claim(): Promise<PracticeClaim>;
  /** DR14, R2706000: a finished run fight's `FightOver`; rejected as the worker refuses it. */
  runReport(): Promise<RunAction>;
  /** R4582000: a finished Assault fight's `fightOver`; rejected as the worker refuses it. */
  assaultReport(): Promise<AssaultAction>;
  /** R8355001: a puzzle's last action taken back, or the puzzle back at its position, even once over; a refusal rejects and changes nothing. */
  undo(): Promise<void>;
  reset(): Promise<void>;
  /** R8355002: a finished puzzle's verdict and its log; rejected as the worker refuses it. */
  puzzleReport(): Promise<PuzzleReport>;
  /** R768000: a kept game's replay, its pages queued like every request; R3976000: with its board's portraits. */
  replaySource(kept: PracticeReplayKept): ReplaySource;
  dispose(): void;
};

type PracticeControllerOptions = { host: PracticeHost; pacing: PracticePacing; timers?: PracticeTimers };

export const PRACTICE_IDLE_STATE: PracticeControllerState = {
  phase: "idle",
  config: null,
  aiSeat: null,
  defs: null,
  snapshot: null,
  thinking: false,
  failure: null,
  refused: false,
  unloaded: false,
};

const CLOSED_MESSAGE = "the practice game was closed";

/** Looked up on every call, so `vi.useFakeTimers()` installed after creation still applies. */
const globalTimers: PracticeTimers = {
  setTimeout: (fn, ms) => globalThis.setTimeout(fn, ms),
  clearTimeout: (handle) => {
    globalThis.clearTimeout(handle as ReturnType<typeof globalThis.setTimeout>);
  },
};

type Job = { body: PracticeRequestBody; done: (response: PracticeResponse) => void };

function unexpected(response: PracticeResponse): string {
  return response.type === "failed" ? response.message : `the practice worker answered "${response.type}" unexpectedly`;
}

export function createPracticeController(options: PracticeControllerOptions): PracticeController {
  const { host, pacing } = options;
  const timers = options.timers ?? globalTimers;

  let state: PracticeControllerState = PRACTICE_IDLE_STATE;
  const listeners = new Set<() => void>();
  const jobs: Job[] = [];
  let inFlight = false;
  let disposed = false;
  /** Bumped by every `start`, so an earlier game's answer is dropped. */
  let generation = 0;

  let timer: unknown = null;
  let timerPending = false;
  /** `view.turn` at the last `aiStep`. */
  let lastStepTurn: number | null = null;
  /** No AI step while any is held. */
  const holds = new Set<string>();
  /** R1563006: by key, this page's handle for each and the id it fires back. */
  const machineTimers = new Map<string, { timer: number; handle: unknown }>();

  function set(patch: Partial<PracticeControllerState>): void {
    if (disposed) return;
    state = { ...state, ...patch };
    for (const fn of [...listeners]) fn();
  }

  function clearTimer(): void {
    if (!timerPending) return;
    timers.clearTimeout(timer);
    timer = null;
    timerPending = false;
  }

  function send(body: PracticeRequestBody, done: (response: PracticeResponse) => void): void {
    jobs.push({ body, done });
    pump();
  }

  function pump(): void {
    if (disposed || inFlight) return;
    const job = jobs.shift();
    if (job === undefined) {
      scheduleAiStep();
      return;
    }
    inFlight = true;
    let request: Promise<PracticeResponse>;
    try {
      request = host.request(job.body);
    } catch (cause) {
      request = Promise.resolve({ id: -1, type: "failed", message: messageOf(cause) });
    }
    // `pump` runs even when a handler throws, so the queue never stalls.
    const finish = (response: PracticeResponse): void => {
      inFlight = false;
      try {
        job.done(response);
      } finally {
        pump();
      }
    };
    request.then(finish, (cause: unknown) => {
      finish({ id: -1, type: "failed", message: messageOf(cause) });
    });
  }

  function clearMachineTimers(): void {
    for (const { handle } of machineTimers.values()) timers.clearTimeout(handle);
    machineTimers.clear();
  }

  /** R1563006: kept as timeouts and sent back when due; the machine decides what that means. */
  function applyTimers(commands: readonly PracticeTimer[] | undefined, gen: number): void {
    for (const command of commands ?? []) {
      const key = JSON.stringify(command.key);
      const held = machineTimers.get(key);
      if (command.command === "cancel") {
        if (held?.timer !== command.timer) continue;
        timers.clearTimeout(held.handle);
        machineTimers.delete(key);
        continue;
      }
      if (held !== undefined) timers.clearTimeout(held.handle);
      machineTimers.set(key, {
        timer: command.timer,
        handle: timers.setTimeout(() => {
          machineTimers.delete(key);
          if (disposed || gen !== generation) return;
          clearTimer();
          send({ type: "timerFired", key: command.key, timer: command.timer }, (response) =>
            onSnapshotResponse(gen, response),
          );
        }, command.inMs),
      });
    }
  }

  function applySnapshot(snapshot: PracticeSnapshot, extra: Partial<PracticeControllerState> = {}): void {
    if (snapshot.view.result !== null) {
      // R668: a finished game is not resumed. R2706000, R3476000, R4582000: a fight leaves the free game alone.
      if (state.config === null || !isModeFight(state.config)) clearPracticeResume();
      // R508: the human's last practice board.
      if (snapshot.lastBoard !== undefined) writeLastBoard(snapshot.lastBoard);
      clearTimer();
      set({ ...extra, snapshot, phase: "over", thinking: false });
      return;
    }
    if (!snapshot.aiToAct) {
      clearTimer();
      set({ ...extra, snapshot, phase: "playing", thinking: false });
      return;
    }
    set({ ...extra, snapshot, phase: "playing", thinking: true });
    // `pump` schedules the step once the queue is empty, so a queued human action goes first.
  }

  function gapFor(view: PlayerView): number {
    const pending = view.pending;
    // R677: the AI sits across from the human's view now, even after a Glitch swap.
    if (pending !== null && !pending.forYou && pending.pendingFor === opponentOf(view.viewer)) return pacing.promptAnswerMs;
    // R265: the AI's mulligan is still open while the human looks at its own.
    if (view.mulligan !== undefined && !view.mulligan.opponentReady) return pacing.promptAnswerMs;
    if (lastStepTurn !== view.turn) return pacing.firstActionMs;
    return pacing.actionGapMs;
  }

  function scheduleAiStep(): void {
    if (disposed || holds.size > 0 || timerPending || inFlight || jobs.length > 0) return;
    const snapshot = state.snapshot;
    if (state.phase !== "playing" || snapshot === null || !snapshot.aiToAct) return;

    const gen = generation;
    const ms = gapFor(snapshot.view);
    timerPending = true;
    timer = timers.setTimeout(() => {
      timer = null;
      timerPending = false;
      if (disposed || gen !== generation) return;
      const latest = state.snapshot;
      if (state.phase !== "playing" || latest === null || !latest.aiToAct) return;
      lastStepTurn = latest.view.turn;
      send({ type: "aiStep" }, (response) => onSnapshotResponse(gen, response));
    }, ms);
  }

  function setHold(reason: string, held: boolean): void {
    if (disposed || held === holds.has(reason)) return;
    if (held) holds.add(reason);
    else holds.delete(reason);
    // Re-planned from the full gap once nothing is held.
    if (held) clearTimer();
    else scheduleAiStep();
  }

  function onSnapshotResponse(gen: number, response: PracticeResponse): void {
    if (disposed || gen !== generation) return;
    if (response.type === "snapshot") {
      applyTimers(response.timers, gen);
      applySnapshot(response.snapshot);
      return;
    }
    clearTimer();
    set({ phase: "failed", thinking: false, failure: unexpected(response) });
  }

  /** R8355001: sent in the `over` phase too; the snapshot it answers reopens the game. */
  function rewind(type: "undo" | "reset"): Promise<void> {
    return new Promise<void>((resolve, reject) => {
      if (disposed || (state.phase !== "playing" && state.phase !== "over")) {
        reject(new Error(`no practice game to ${type}`));
        return;
      }
      clearTimer();
      const gen = generation;
      send({ type }, (response) => {
        if (disposed || gen !== generation) {
          reject(new Error(CLOSED_MESSAGE));
          return;
        }
        if (response.type !== "snapshot") {
          reject(new Error(unexpected(response)));
          return;
        }
        applyTimers(response.timers, gen);
        applySnapshot(response.snapshot);
        resolve();
      });
    });
  }

  function begin(config: PracticeStartConfig, body: PracticeRequestBody): Promise<boolean> {
    if (disposed) return Promise.resolve(true);
    generation += 1;
    const gen = generation;
    clearTimer();
    clearMachineTimers();
    lastStepTurn = null;
    // Anything still queued belongs to the previous game.
    const dropped = jobs.splice(0);
    for (const job of dropped) job.done({ id: -1, type: "failed", message: CLOSED_MESSAGE });
    set({ ...PRACTICE_IDLE_STATE, phase: "starting", config });

    return new Promise<boolean>((resolve) => {
      let kept = true;
      send(body, (response) => {
        if (!disposed && gen === generation) {
          if (response.type === "started") {
            // R668: a free game is remembered from its deal on; a lesson forgets any. R2706000, R3476000,
            // R4582000: a fight leaves it as it was. R7047000: the caller says when it was not kept.
            if (!isModeFight(config)) kept = writePracticeResume(config);
            applyTimers(response.timers, gen);
            applySnapshot(response.snapshot, { aiSeat: response.aiSeat, defs: response.defs, failure: null });
          } else {
            // A save that does not fold is no game, but R8807000: one that only failed to open is left.
            // R3476000, R4582001: a missed fight resume keeps the free game's marker.
            const refused = response.type === "failed" && response.refused === true;
            if (refused && body.type === "resume" && !isModeFight(config)) clearPracticeResume();
            const unloaded = response.type === "failed" && response.unloaded === true;
            set({ phase: "failed", thinking: false, failure: unexpected(response), refused, unloaded });
          }
        }
        resolve(kept);
      });
    });
  }

  return {
    getState(): PracticeControllerState {
      return state;
    },

    subscribe(fn: () => void): () => void {
      listeners.add(fn);
      return () => {
        listeners.delete(fn);
      };
    },

    start(config: PracticeStartConfig): Promise<boolean> {
      // R508: the human's last practice board (ignored for a lesson); R1303003: a server seed's game has the
      // server's, in its config. R2706000, R4582000: a fight brings none; R2882000: nor does today's deal, so
      // every device deals it alike.
      const board = readLastBoard();
      const keep = config.earning === true || isModeFight(config) || config.dailyDeal !== undefined || board.length === 0;
      return begin(config, { type: "start", config: keep ? config : { ...config, lastBoard: board } });
    },

    resume(config: PracticeStartConfig): Promise<boolean> {
      // The worker's save holds the last board the game began with.
      return begin(config, { type: "resume", config });
    },

    act(action: ActionBody): void {
      if (disposed) return;
      if (state.phase !== "playing" && state.phase !== "starting") return;
      // A pending AI step is re-planned from this action's snapshot.
      clearTimer();
      const gen = generation;
      send({ type: "act", action }, (response) => onSnapshotResponse(gen, response));
    },

    setBoardBusy(busy: boolean): void {
      setHold("board", busy);
    },

    setHold,

    debug(): Promise<PracticeDebug> {
      return new Promise<PracticeDebug>((resolve, reject) => {
        if (disposed) {
          reject(new Error(CLOSED_MESSAGE));
          return;
        }
        send({ type: "debug" }, (response) => {
          if (response.type === "debug") resolve(response.debug);
          else reject(new Error(unexpected(response)));
        });
      });
    },

    claim(): Promise<PracticeClaim> {
      return new Promise<PracticeClaim>((resolve, reject) => {
        if (disposed) {
          reject(new Error(CLOSED_MESSAGE));
          return;
        }
        send({ type: "claim" }, (response) => {
          if (response.type === "claim") resolve(response.claim);
          else reject(new Error(unexpected(response)));
        });
      });
    },

    runReport(): Promise<RunAction> {
      return new Promise<RunAction>((resolve, reject) => {
        if (disposed) {
          reject(new Error(CLOSED_MESSAGE));
          return;
        }
        send({ type: "runReport" }, (response) => {
          if (response.type !== "runReport") reject(new Error(unexpected(response)));
          else if ("action" in response) resolve(response.action);
          else reject(new Error(response.error));
        });
      });
    },

    assaultReport(): Promise<AssaultAction> {
      return new Promise<AssaultAction>((resolve, reject) => {
        if (disposed) {
          reject(new Error(CLOSED_MESSAGE));
          return;
        }
        send({ type: "assaultReport" }, (response) => {
          if (response.type !== "assaultReport") reject(new Error(unexpected(response)));
          else if ("action" in response) resolve(response.action);
          else reject(new Error(response.error));
        });
      });
    },

    undo(): Promise<void> {
      return rewind("undo");
    },

    reset(): Promise<void> {
      return rewind("reset");
    },

    puzzleReport(): Promise<PuzzleReport> {
      return new Promise<PuzzleReport>((resolve, reject) => {
        if (disposed) {
          reject(new Error(CLOSED_MESSAGE));
          return;
        }
        send({ type: "puzzleReport" }, (response) => {
          if (response.type === "puzzleReport") resolve({ verdict: response.verdict, log: response.log });
          else reject(new Error(unexpected(response)));
        });
      });
    },

    replaySource(kept: PracticeReplayKept): ReplaySource {
      const queued = {
        request: (body: PracticeRequestBody): Promise<PracticeResponse> =>
          new Promise<PracticeResponse>((resolve) => {
            if (disposed) {
              resolve({ id: -1, type: "failed", message: CLOSED_MESSAGE });
              return;
            }
            send(body, resolve);
          }),
      };
      return practiceReplaySource(queued, kept);
    },

    dispose(): void {
      if (disposed) return;
      clearTimer();
      clearMachineTimers();
      disposed = true;
      const dropped = jobs.splice(0);
      for (const job of dropped) job.done({ id: -1, type: "failed", message: CLOSED_MESSAGE });
      listeners.clear();
      host.dispose();
    },
  };
}
