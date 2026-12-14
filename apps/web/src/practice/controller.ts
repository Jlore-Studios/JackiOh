// The practice game as the page drives it: one host, one request in flight, and the pacing loop
// that plays the AI's turn one visible action at a time (SPEC §9.9). Framework-free, so it tests with
// fake timers and a scripted host. It holds snapshots and never a state (CLAUDE.md rule 7).
//
// Nothing here waits on the human: during the mulligan (R265) both seats owe an answer, and neither
// changes the other (R266). One clock acts for the human, the practice machine's (R1563006): when a question
// sequence (Meditative+ #20 KY's Competition) opens it states the window as a timer, which the controller
// only keeps and fires back (`timers` in a response, `timerFired` in a request); the machine answers Stop.
//
// The gap starts when the board has caught up: the board holds each new view back while its events animate
// (BUILD M5-T4), and a timer alone ran the AI's whole first turn while the board still drew the mulligan.
// The AI's next step waits while any `setHold` reason is held ("voice" from the route's `data-speaking`, so
// the audio layer needs no handle on this controller), and is timed from the idle.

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
};

export type PracticeTimers = {
  setTimeout: (fn: () => void, ms: number) => unknown;
  clearTimeout: (handle: unknown) => void;
};

export type PracticeController = {
  getState(): PracticeControllerState;
  subscribe(fn: () => void): () => void;
  /**
   * Resolves once the start is answered. R7047000: false when the game was remembered with a write the
   * device refused, so a reload would lose it; true for every other outcome (a game never asked to be kept
   * included), and for a start that was superseded or disposed.
   */
  start(config: PracticeStartConfig): Promise<boolean>;
  /** R668: pick up the game this device left in progress; one that does not fold is forgotten. */
  resume(config: PracticeStartConfig): Promise<void>;
  /** Queued behind any in-flight request. */
  act(action: ActionBody): void;
  /** Whether the board is still animating a view; the AI's next step waits until it is not. */
  setBoardBusy(busy: boolean): void;
  /** Hold the AI's next step for a named reason until it is released; holding it twice is holding it once. */
  setHold(reason: string, held: boolean): void;
  debug(): Promise<PracticeDebug>;
  /**
   * R1303000: the finished game's claim, for the server to check; rejected while the game runs and
   * for a game not on a server seed, as the worker refuses them.
   */
  claim(): Promise<PracticeClaim>;
  /**
   * DR14, R2706000: a finished run fight's `FightOver`, for the run; rejected with the run's refusal,
   * while the game runs and for a game that is no fight, as the worker refuses them.
   */
  runReport(): Promise<RunAction>;
  /**
   * R4582000: a finished Assault fight's `fightOver`, for the attempt; rejected with the Assault's
   * refusal, while the game runs and for a game that is no Assault fight, as the worker refuses them.
   */
  assaultReport(): Promise<AssaultAction>;
  /**
   * R768000: the replay of a game the worker kept (the finished game's snapshot names it, `replay`),
   * its pages asked behind any request already queued, as every request to the worker is; R3976000: with
   * the portraits its board drew, where the page knows them.
   */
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
  /** Bumped by every `start`, so an answer that belongs to an earlier game is dropped. */
  let generation = 0;

  let timer: unknown = null;
  let timerPending = false;
  /** `view.turn` when the last `aiStep` was sent; null before the first one. */
  let lastStepTurn: number | null = null;
  /** What the page is still showing (the board animating, a voice line): no AI step until it is done. */
  const holds = new Set<string>();
  /** R1563006: the machine's timers as it set them, by key: this page's handle for each and the id it fires back. */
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

  // the queue: one request in flight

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
    // `pump` runs even when a handler throws (a listener that throws must not stall the queue).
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

  // snapshots and the pacing loop

  function clearMachineTimers(): void {
    for (const { handle } of machineTimers.values()) timers.clearTimeout(handle);
    machineTimers.clear();
  }

  /**
   * R1563006: the timers the machine set or took back with this answer. The page keeps each as a timeout and,
   * when it comes due, sends it back (`timerFired`); the machine decides what that means, the Stop of a
   * question sequence that ran out among it.
   */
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
      // R668: a finished game is not resumed. R2706000, R3476000, R4582000: a run or Assault fight
      // was never remembered, and the free game the page remembers is still there to resume.
      if (state.config === null || !isModeFight(state.config)) clearPracticeResume();
      // R508: a finished free game's board becomes the human's last practice board.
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
    // The step itself is scheduled by `pump` once the queue is empty, so a human action already
    // queued behind this answer goes first and the gap is measured from the newest snapshot.
  }

  function gapFor(view: PlayerView): number {
    const pending = view.pending;
    // R677: the AI is whoever sits across from the human's view now, its starting seat or, after a
    // Glitch swap, the human's.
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
    // A step waiting on its gap is re-planned once nothing is held, from the full gap.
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
            // R668: a free game is remembered from its deal on; a lesson's start forgets any.
            // R2706000, R3476000, R4582000: a run or Assault fight leaves the page's memory of the
            // free game as it was.
            // R7047000: the answer goes to the caller, which says so while the game plays on.
            if (!isModeFight(config)) kept = writePracticeResume(config);
            applyTimers(response.timers, gen);
            applySnapshot(response.snapshot, { aiSeat: response.aiSeat, defs: response.defs, failure: null });
          } else {
            // A save that does not fold is no game to come back to.
            // R3476000, R4582001: a missed run or Assault resume never clears the free game's marker.
            if (body.type === "resume" && !isModeFight(config)) clearPracticeResume();
            set({ phase: "failed", thinking: false, failure: unexpected(response) });
          }
        }
        resolve(kept);
      });
    });
  }

  // the public surface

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
      // R508: the human brings their last practice board (the worker ignores it for a lesson).
      // R1303003: a game on a server seed brings the one the server kept, already in its config.
      // R2706000, R4582000: a run or Assault fight brings none.
      // R2882000: today's deal brings none, so every device deals it alike.
      const board = readLastBoard();
      const keep = config.earning === true || isModeFight(config) || config.dailyDeal !== undefined || board.length === 0;
      return begin(config, { type: "start", config: keep ? config : { ...config, lastBoard: board } });
    },

    resume(config: PracticeStartConfig): Promise<void> {
      // The worker's save holds the last board the game began with.
      return begin(config, { type: "resume", config }).then(() => undefined);
    },

    act(action: ActionBody): void {
      if (disposed) return;
      if (state.phase !== "playing" && state.phase !== "starting") return;
      // A pending AI step is re-planned after this action's snapshot, from the newest view.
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
