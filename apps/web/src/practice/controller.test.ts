// B36: a scripted host and fake clock prove serial AI requests and exact pacing gaps. The human is p1 throughout.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ActionBody, DistributiveOmit, PlayerView } from "@jackioh/shared";
import type { AssaultAction, AssaultFightSetup, AssaultLevel, RunAction, RunFightSetup } from "@jackioh/run";

import { baseView, pendingFor, waitingPending } from "../test/fixtures.ts";
import type { PracticePacing } from "./config.ts";
import { createPracticeController } from "./controller.ts";
import { readLastBoard, writeLastBoard } from "./lastBoard.ts";
import { readPracticeResumeState, writePracticeResume } from "./resume.ts";
import type { PracticeController, PracticeTimers } from "./controller.ts";
import type { PracticeHost } from "./host.ts";
import type {
  PracticeDebug,
  PracticeRequestBody,
  PracticeResponse,
  PracticeSnapshot,
  PracticeStartConfig,
} from "./protocol.ts";

/** Three distinct gaps, none a multiple of another, so a wrong one cannot pass for the right one. */
const PACING: PracticePacing = { firstActionMs: 700, actionGapMs: 250, promptAnswerMs: 120 };
const LONGEST_GAP = 700;

const CONFIG: PracticeStartConfig = { seed: "ctl-seed", difficulty: "medium", humanSeat: "p1", deck: { kind: "random" } };

/** Looked up at call time so they are vitest's fake ones. */
const TIMERS: PracticeTimers = {
  setTimeout: (fn, ms) => globalThis.setTimeout(fn, ms),
  clearTimeout: (handle) => {
    globalThis.clearTimeout(handle as ReturnType<typeof setTimeout>);
  },
};

type Held = {
  id: number;
  body: PracticeRequestBody;
  answered: boolean;
  resolve(response: PracticeResponse): void;
  reject(error: unknown): void;
};

type Answer = DistributiveOmit<PracticeResponse, "id">;

type FakeHost = {
  host: PracticeHost;
  requests: Held[];
  maxInFlight(): number;
  open(): Held[];
  respond(answer: Answer): void;
  fail(error: unknown): void;
  disposed(): number;
};

function fakeHost(): FakeHost {
  const requests: Held[] = [];
  let inFlight = 0;
  let most = 0;
  let disposals = 0;

  const oldestOpen = (): Held => {
    const held = requests.find((request) => !request.answered);
    if (held === undefined) throw new Error("no request is open to answer");
    return held;
  };

  return {
    requests,
    host: {
      request(body) {
        inFlight += 1;
        most = Math.max(most, inFlight);
        return new Promise<PracticeResponse>((resolve, reject) => {
          requests.push({
            id: requests.length + 1,
            body,
            answered: false,
            resolve: (response) => {
              inFlight -= 1;
              resolve(response);
            },
            reject: (error) => {
              inFlight -= 1;
              reject(error);
            },
          });
        });
      },
      dispose() {
        disposals += 1;
      },
    },
    maxInFlight: () => most,
    open: () => requests.filter((request) => !request.answered),
    respond(answer) {
      const held = oldestOpen();
      held.answered = true;
      held.resolve({ id: held.id, ...answer } as PracticeResponse);
    },
    fail(error) {
      const held = oldestOpen();
      held.answered = true;
      held.reject(error);
    },
    disposed: () => disposals,
  };
}

function snap(view: Partial<PlayerView>, aiToAct: boolean, legal: ActionBody[] = []): PracticeSnapshot {
  return { view: baseView({ viewer: "p1", ...view }), legal, aiToAct, error: null };
}

function aiTurn(turn: number, aiToAct = true): PracticeSnapshot {
  return snap({ turn, active: "p2", phase: "main", pending: null }, aiToAct);
}

function humanTurn(turn: number): PracticeSnapshot {
  return snap({ turn, active: "p1", phase: "main", pending: null }, false, [{ type: "endTurn" }]);
}

/** Runs every promise callback the controller chained, without moving the fake clock. */
async function flush(): Promise<void> {
  for (let i = 0; i < 20; i += 1) await Promise.resolve();
}

function bodies(fake: FakeHost): PracticeRequestBody[] {
  return fake.requests.map((request) => request.body);
}

async function startWith(fake: FakeHost, controller: PracticeController, snapshot: PracticeSnapshot): Promise<void> {
  const started = controller.start(CONFIG);
  await flush();
  expect(fake.requests.at(-1)?.body).toEqual({ type: "start", config: CONFIG });
  fake.respond({ type: "started", snapshot, defs: {}, aiSeat: "p2" });
  await started;
  await flush();
}

async function expectAiStepAfter(fake: FakeHost, ms: number): Promise<void> {
  const before = fake.requests.length;
  expect(fake.open(), "no request is in flight while the gap runs").toHaveLength(0);
  await vi.advanceTimersByTimeAsync(ms - 1);
  expect(fake.requests.length, `nothing is sent ${String(ms - 1)} ms into a ${String(ms)} ms gap`).toBe(before);
  await vi.advanceTimersByTimeAsync(1);
  expect(fake.requests.length, `one request is sent at ${String(ms)} ms`).toBe(before + 1);
  expect(fake.requests.at(-1)?.body).toEqual({ type: "aiStep" });
}

function controllerFor(fake: FakeHost): PracticeController {
  return createPracticeController({ host: fake.host, pacing: PACING, timers: TIMERS });
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("B36 the controller's lifecycle", () => {
  it("B36 starts idle with nothing known", () => {
    const controller = controllerFor(fakeHost());
    expect(controller.getState()).toEqual({
      phase: "idle",
      config: null,
      aiSeat: null,
      defs: null,
      snapshot: null,
      thinking: false,
      failure: null,
      refused: false,
      unloaded: false,
    });
  });

  it("R9589000 a start whose worker never loaded says so in the state, and the next start clears it", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    void controller.start(CONFIG);
    await flush();
    fake.respond({ type: "failed", message: "the practice worker couldn't start", unloaded: true });
    await flush();
    expect(controller.getState()).toMatchObject({ phase: "failed", unloaded: true, refused: false });

    void controller.start(CONFIG);
    expect(controller.getState()).toMatchObject({ phase: "starting", unloaded: false });
    await flush();
    fake.respond({ type: "failed", message: "the deck was refused" });
    await flush();
    expect(controller.getState()).toMatchObject({ phase: "failed", unloaded: false });
    controller.dispose();
  });

  it("R8807000 a free resume clears the record only when refused", async () => {
    for (const refused of [false, true]) {
      window.localStorage.clear();
      writePracticeResume(CONFIG);
      const fake = fakeHost();
      const controller = controllerFor(fake);
      const resumed = controller.resume(CONFIG);
      await flush();
      fake.respond({ type: "failed", message: "no game came back", ...(refused ? { refused: true as const } : {}) });
      await resumed;
      expect(controller.getState().phase).toBe("failed");
      expect(controller.getState().refused).toBe(refused);
      expect(readPracticeResumeState()?.config ?? null).toEqual(refused ? null : CONFIG);
    }
    // A request that never got an answer is no refusal either.
    writePracticeResume(CONFIG);
    const fake = fakeHost();
    const controller = controllerFor(fake);
    const resumed = controller.resume(CONFIG);
    await flush();
    fake.fail(new Error("the worker went away"));
    await resumed;
    expect(controller.getState().refused).toBe(false);
    expect(readPracticeResumeState()?.config ?? null).toEqual(CONFIG);
    window.localStorage.clear();
  });

  it("B36 is `starting` while `start` is in flight, then `playing` with the config, the AI's seat, defs and the snapshot", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    const snapshot = humanTurn(1);

    const started = controller.start(CONFIG);
    await flush();
    expect(controller.getState().phase).toBe("starting");
    expect(bodies(fake)).toEqual([{ type: "start", config: CONFIG }]);

    fake.respond({ type: "started", snapshot, defs: {}, aiSeat: "p2" });
    await started;
    await flush();
    const state = controller.getState();
    expect(state.phase).toBe("playing");
    expect(state.config).toEqual(CONFIG);
    expect(state.aiSeat).toBe("p2");
    expect(state.defs).toEqual({});
    expect(state.snapshot).toEqual(snapshot);
    expect(state.thinking).toBe(false);
    expect(state.failure).toBeNull();
  });

  it("R7047000 a start the device could not keep reports unkept while the game plays", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    const started = controller.start(CONFIG);
    await flush();
    fake.respond({ type: "started", snapshot: humanTurn(1), defs: {}, aiSeat: "p2" });
    expect(await started).toBe(false);
    expect(controller.getState().phase).toBe("playing");
    expect(readPracticeResumeState()).toBeNull();
    vi.restoreAllMocks();

    const next = controllerFor(fake);
    const kept = next.start(CONFIG);
    await flush();
    fake.respond({ type: "started", snapshot: humanTurn(1), defs: {}, aiSeat: "p2" });
    expect(await kept).toBe(true);
    expect(readPracticeResumeState()?.config).toEqual(CONFIG);
  });

  it("B36 a start the core refuses leaves the controller `failed` with the core's message", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);

    const started = Promise.resolve(controller.start(CONFIG)).catch(() => undefined);
    await flush();
    fake.respond({ type: "failed", message: "deck 1 holds 3 cards" });
    await started;
    await flush();

    const state = controller.getState();
    expect(state.phase).toBe("failed");
    expect(state.failure).toContain("deck 1 holds 3 cards");
    expect(state.thinking).toBe(false);

    await vi.advanceTimersByTimeAsync(LONGEST_GAP * 4);
    expect(fake.requests).toHaveLength(1);
  });

  it("B36 subscribers hear every change until they unsubscribe", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    const heard = vi.fn();
    const stop = controller.subscribe(heard);

    await startWith(fake, controller, humanTurn(1));
    expect(heard).toHaveBeenCalled();

    stop();
    const calls = heard.mock.calls.length;
    controller.act({ type: "endTurn" });
    await flush();
    fake.respond({ type: "snapshot", snapshot: humanTurn(1) });
    await flush();
    expect(heard).toHaveBeenCalledTimes(calls);
  });

  it("B36 a snapshot with a result puts the controller `over`, not thinking, and stops the loop", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, humanTurn(1));

    controller.act({ type: "concede" });
    await flush();
    fake.respond({
      type: "snapshot",
      snapshot: snap({ turn: 1, active: "p1", phase: "over", result: { winner: "p2", reason: "concede" } }, false),
    });
    await flush();

    const state = controller.getState();
    expect(state.phase).toBe("over");
    expect(state.thinking).toBe(false);
    const sent = fake.requests.length;
    await vi.advanceTimersByTimeAsync(LONGEST_GAP * 4);
    expect(fake.requests).toHaveLength(sent);
  });

  it("B36 dispose cancels the AI step a gap was waiting to send", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, aiTurn(2));
    expect(controller.getState().thinking).toBe(true);

    controller.dispose();
    await vi.advanceTimersByTimeAsync(LONGEST_GAP * 4);
    expect(bodies(fake)).toEqual([{ type: "start", config: CONFIG }]);
  });
});

describe("B36 the pacing loop", () => {
  it("B36 sends no aiStep while the snapshot says the AI owes nothing", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, humanTurn(1));

    expect(controller.getState().thinking).toBe(false);
    await vi.advanceTimersByTimeAsync(LONGEST_GAP * 10);
    expect(bodies(fake)).toEqual([{ type: "start", config: CONFIG }]);
  });

  it("B36 thinking goes on with an aiToAct snapshot, stays on across steps, and goes off with the first aiToAct false", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, aiTurn(2));
    expect(controller.getState().thinking).toBe(true);

    await vi.advanceTimersByTimeAsync(LONGEST_GAP);
    expect(fake.requests.at(-1)?.body).toEqual({ type: "aiStep" });
    expect(controller.getState().thinking).toBe(true);

    fake.respond({ type: "snapshot", snapshot: aiTurn(2) });
    await flush();
    expect(controller.getState().thinking).toBe(true);

    await vi.advanceTimersByTimeAsync(LONGEST_GAP);
    fake.respond({ type: "snapshot", snapshot: humanTurn(3) });
    await flush();
    expect(controller.getState().thinking).toBe(false);
    expect(controller.getState().snapshot).toEqual(humanTurn(3));
  });

  it("B36 waits actionGapMs between two AI steps of the same turn", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, aiTurn(2));
    await vi.advanceTimersByTimeAsync(LONGEST_GAP);
    expect(fake.requests.at(-1)?.body).toEqual({ type: "aiStep" });

    fake.respond({ type: "snapshot", snapshot: aiTurn(2) });
    await flush();
    await expectAiStepAfter(fake, PACING.actionGapMs);
  });

  it("B36 waits firstActionMs before the AI's first step of a new turn, then actionGapMs", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, aiTurn(2));
    await vi.advanceTimersByTimeAsync(LONGEST_GAP);
    fake.respond({ type: "snapshot", snapshot: humanTurn(3) });
    await flush();

    controller.act({ type: "endTurn" });
    await flush();
    expect(fake.requests.at(-1)?.body).toEqual({ type: "act", action: { type: "endTurn" } });
    fake.respond({ type: "snapshot", snapshot: aiTurn(4) });
    await flush();
    expect(controller.getState().thinking).toBe(true);
    await expectAiStepAfter(fake, PACING.firstActionMs);

    fake.respond({ type: "snapshot", snapshot: aiTurn(4) });
    await flush();
    await expectAiStepAfter(fake, PACING.actionGapMs);
  });

  it("B36 waits promptAnswerMs when the view shows a prompt pending for the AI", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, aiTurn(2));
    await vi.advanceTimersByTimeAsync(LONGEST_GAP);
    fake.respond({ type: "snapshot", snapshot: aiTurn(2) });
    await flush();
    await vi.advanceTimersByTimeAsync(PACING.actionGapMs);

    expect(waitingPending).toEqual({ forYou: false, pendingFor: "p2" });
    fake.respond({ type: "snapshot", snapshot: snap({ turn: 2, active: "p2", phase: "main", pending: waitingPending }, true) });
    await flush();
    await expectAiStepAfter(fake, PACING.promptAnswerMs);
  });

  it("B36 keeps one request in flight: a human act waits behind the AI's step and goes out when it is answered", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, aiTurn(2));
    await vi.advanceTimersByTimeAsync(LONGEST_GAP);
    expect(fake.open().map((held) => held.body)).toEqual([{ type: "aiStep" }]);

    controller.act({ type: "concede" });
    await flush();
    await vi.advanceTimersByTimeAsync(LONGEST_GAP);
    expect(fake.open().map((held) => held.body), "the act is queued, not sent").toEqual([{ type: "aiStep" }]);

    fake.respond({ type: "snapshot", snapshot: humanTurn(3) });
    await flush();
    expect(fake.open().map((held) => held.body)).toEqual([{ type: "act", action: { type: "concede" } }]);
    expect(fake.maxInFlight()).toBe(1);
  });

  it("B36 two human acts go out one at a time, in order", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, humanTurn(1));

    controller.act({ type: "switchPosition", instanceId: "u1" });
    controller.act({ type: "endTurn" });
    await flush();
    expect(fake.open().map((held) => held.body)).toEqual([
      { type: "act", action: { type: "switchPosition", instanceId: "u1" } },
    ]);

    fake.respond({ type: "snapshot", snapshot: humanTurn(1) });
    await flush();
    expect(fake.open().map((held) => held.body)).toEqual([{ type: "act", action: { type: "endTurn" } }]);
    expect(fake.maxInFlight()).toBe(1);
  });

  it("B36 a refused act's snapshot, error and all, is what the controller holds", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, humanTurn(1));

    controller.act({ type: "play", instanceId: "c9" });
    await flush();
    const refused: PracticeSnapshot = { ...humanTurn(1), error: "that card is not in your hand" };
    fake.respond({ type: "snapshot", snapshot: refused });
    await flush();

    expect(controller.getState().snapshot).toEqual(refused);
    expect(controller.getState().phase).toBe("playing");
  });
});

// R265: the opening mulligans are simultaneous.

function mulliganOpen(aiReady: boolean): PracticeSnapshot {
  return snap(
    {
      turn: 0,
      active: "p1",
      phase: "mulligan",
      pending: pendingFor("mulligan", [{ key: "c1", label: "core-001" }], { min: 0 }),
      mulligan: { youReady: false, opponentReady: aiReady },
    },
    !aiReady,
    [{ type: "mulligan", keep: ["c1"] }, { type: "mulligan", keep: [] }, { type: "concede" }],
  );
}

function humanReady(): PracticeSnapshot {
  return snap(
    {
      turn: 0,
      active: "p1",
      phase: "mulligan",
      pending: waitingPending,
      mulligan: { youReady: true, opponentReady: false, kept: ["c1"] },
    },
    true,
    [{ type: "concede" }],
  );
}

describe("R265 the mulligans: the AI answers its own at once and never waits on the human's", () => {
  it("R265 the AI's mulligan goes out after promptAnswerMs while the human's own picker is still open", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, mulliganOpen(false));
    expect(controller.getState().thinking).toBe(true);
    await expectAiStepAfter(fake, PACING.promptAnswerMs);

    fake.respond({ type: "snapshot", snapshot: mulliganOpen(true) });
    await flush();
    expect(controller.getState().thinking).toBe(false);
    await vi.advanceTimersByTimeAsync(LONGEST_GAP * 4);
    expect(fake.open()).toHaveLength(0);

    controller.act({ type: "mulligan", keep: ["c1"] });
    await flush();
    expect(fake.open().map((held) => held.body)).toEqual([{ type: "act", action: { type: "mulligan", keep: ["c1"] } }]);
  });

  it("R265 a Ready pressed before the AI's step goes out at once, and the AI answers promptAnswerMs later", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, mulliganOpen(false));

    await vi.advanceTimersByTimeAsync(PACING.promptAnswerMs - 1);
    controller.act({ type: "mulligan", keep: ["c1"] });
    await flush();
    expect(bodies(fake).slice(1)).toEqual([{ type: "act", action: { type: "mulligan", keep: ["c1"] } }]);

    fake.respond({ type: "snapshot", snapshot: humanReady() });
    await flush();
    expect(controller.getState().thinking).toBe(true);
    await expectAiStepAfter(fake, PACING.promptAnswerMs);
    expect(fake.maxInFlight()).toBe(1);
  });

  it("R265 a Ready pressed while the AI's step is in flight is queued behind it and sent when it answers", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, mulliganOpen(false));
    await vi.advanceTimersByTimeAsync(PACING.promptAnswerMs);
    expect(fake.open().map((held) => held.body)).toEqual([{ type: "aiStep" }]);

    controller.act({ type: "mulligan", keep: [] });
    await flush();
    fake.respond({ type: "snapshot", snapshot: mulliganOpen(true) });
    await flush();
    expect(fake.open().map((held) => held.body)).toEqual([{ type: "act", action: { type: "mulligan", keep: [] } }]);
    expect(fake.maxInFlight()).toBe(1);
  });
});

describe("the AI's next step waits for the board to catch up", () => {
  it("no step is sent while the board is busy, and the gap is timed from the moment it idles", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, aiTurn(2));
    await vi.advanceTimersByTimeAsync(LONGEST_GAP);
    expect(fake.requests.at(-1)?.body).toEqual({ type: "aiStep" });

    controller.setBoardBusy(true);
    fake.respond({ type: "snapshot", snapshot: aiTurn(2) });
    await flush();
    const sent = fake.requests.length;
    await vi.advanceTimersByTimeAsync(LONGEST_GAP * 10);
    expect(fake.requests, "nothing is sent while the board animates").toHaveLength(sent);
    expect(controller.getState().thinking, "the AI still owes a step").toBe(true);

    controller.setBoardBusy(false);
    await expectAiStepAfter(fake, PACING.actionGapMs);
  });

  it("a board that starts animating mid-gap cancels the waiting step and re-plans it from the full gap", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, aiTurn(2));
    await vi.advanceTimersByTimeAsync(LONGEST_GAP);
    fake.respond({ type: "snapshot", snapshot: aiTurn(2) });
    await flush();

    const sent = fake.requests.length;
    await vi.advanceTimersByTimeAsync(PACING.actionGapMs - 10);
    controller.setBoardBusy(true);
    await vi.advanceTimersByTimeAsync(LONGEST_GAP * 4);
    expect(fake.requests).toHaveLength(sent);

    controller.setBoardBusy(false);
    await expectAiStepAfter(fake, PACING.actionGapMs);
  });

  it("the gate holds no human action back, and a repeated report changes nothing", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, humanTurn(1));

    controller.setBoardBusy(true);
    controller.setBoardBusy(true);
    controller.act({ type: "endTurn" });
    await flush();
    expect(fake.open().map((held) => held.body)).toEqual([{ type: "act", action: { type: "endTurn" } }]);

    fake.respond({ type: "snapshot", snapshot: aiTurn(2) });
    await flush();
    await vi.advanceTimersByTimeAsync(LONGEST_GAP * 4);
    expect(fake.open(), "the AI waits for the board").toHaveLength(0);

    controller.setBoardBusy(false);
    controller.setBoardBusy(false);
    await expectAiStepAfter(fake, PACING.firstActionMs);
    expect(fake.maxInFlight()).toBe(1);
  });
});

describe("any named hold keeps the AI's next step back (a voice line as well as the board)", () => {
  it("a voice hold alone blocks the step, and releasing it plans the step from the full gap", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, aiTurn(2));
    await vi.advanceTimersByTimeAsync(LONGEST_GAP);
    controller.setHold("voice", true);
    fake.respond({ type: "snapshot", snapshot: aiTurn(2) });
    await flush();
    const sent = fake.requests.length;
    await vi.advanceTimersByTimeAsync(LONGEST_GAP * 10);
    expect(fake.requests, "nothing is sent while a line plays").toHaveLength(sent);

    controller.setHold("voice", false);
    await expectAiStepAfter(fake, PACING.actionGapMs);
  });

  it("the step waits until every reason is released, and setBoardBusy is the board's hold", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, aiTurn(2));
    await vi.advanceTimersByTimeAsync(LONGEST_GAP);
    controller.setBoardBusy(true);
    controller.setHold("voice", true);
    fake.respond({ type: "snapshot", snapshot: aiTurn(2) });
    await flush();
    const sent = fake.requests.length;

    controller.setHold("board", false);
    await vi.advanceTimersByTimeAsync(LONGEST_GAP * 4);
    expect(fake.requests, "the voice line still holds it").toHaveLength(sent);

    controller.setBoardBusy(true);
    controller.setHold("voice", false);
    await vi.advanceTimersByTimeAsync(LONGEST_GAP * 4);
    expect(fake.requests, "setBoardBusy(true) is the board's hold").toHaveLength(sent);

    controller.setBoardBusy(false);
    await expectAiStepAfter(fake, PACING.actionGapMs);
  });
});

describe("B36 debug() rides the same queue", () => {
  const DEBUG: PracticeDebug = {
    seed: "ctl-seed",
    decks: [[], []],
    handicaps: {},
    log: [],
    state: { turn: 1 },
    hash: "abcd1234",
    difficulty: "medium",
    humanSeat: "p1",
  };

  it("B36 debug() waits behind an in-flight request, then resolves with the core's debug", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, humanTurn(1));

    controller.act({ type: "endTurn" });
    const debugged = controller.debug();
    await flush();
    expect(fake.open().map((held) => held.body)).toEqual([{ type: "act", action: { type: "endTurn" } }]);

    fake.respond({ type: "snapshot", snapshot: humanTurn(1) });
    await flush();
    expect(fake.open().map((held) => held.body)).toEqual([{ type: "debug" }]);
    fake.respond({ type: "debug", debug: DEBUG });
    await expect(debugged).resolves.toEqual(DEBUG);
    expect(fake.maxInFlight()).toBe(1);
  });

  it("B36 debug() rejects when the core answers `failed`", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, humanTurn(1));

    const debugged = controller.debug();
    const settled = debugged.then(
      () => "resolved",
      () => "rejected",
    );
    await flush();
    fake.respond({ type: "failed", message: "debug is a dev-build channel" });
    await expect(settled).resolves.toBe("rejected");
  });
});

describe("R508 the controller carries the human's last practice board", () => {
  afterEach(() => {
    window.localStorage.clear();
  });

  it("R508 a start brings the stored board, and a finished game's board replaces it", async () => {
    const before = [{ defId: "core-008", radiant: false }];
    const after = [{ defId: "classic-090", radiant: true }];
    writeLastBoard(before);
    const fake = fakeHost();
    const controller = controllerFor(fake);
    const started = controller.start(CONFIG);
    await flush();
    expect(fake.requests.at(-1)?.body).toEqual({ type: "start", config: { ...CONFIG, lastBoard: before } });
    fake.respond({ type: "started", snapshot: humanTurn(1), defs: {}, aiSeat: "p2" });
    await started;

    controller.act({ type: "concede" });
    await flush();
    const over = snap({ turn: 1, active: "p1", phase: "over", pending: null, result: { winner: "p2", reason: "concede" } }, false);
    fake.respond({ type: "snapshot", snapshot: { ...over, lastBoard: after } });
    await flush();
    expect(controller.getState().phase).toBe("over");
    expect(readLastBoard()).toEqual(after);
  });

  it("R508 with no stored board the start config goes as given, and a game over without a board keeps the stored one", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    await startWith(fake, controller, humanTurn(1));
    writeLastBoard([{ defId: "core-008", radiant: false }]);
    controller.act({ type: "concede" });
    await flush();
    fake.respond({ type: "snapshot", snapshot: snap({ turn: 1, active: "p1", phase: "over", pending: null, result: { winner: "p2", reason: "concede" } }, false) });
    await flush();
    expect(readLastBoard()).toEqual([{ defId: "core-008", radiant: false }]);
  });

  it("R1303003 a game on a server seed starts with the server's board, or none, never the device's", async () => {
    writeLastBoard([{ defId: "core-008", radiant: false }]);
    const server = [{ defId: "classic-090", radiant: true }];
    for (const config of [
      { ...CONFIG, earning: true as const, lastBoard: server },
      { ...CONFIG, earning: true as const },
    ]) {
      const fake = fakeHost();
      const controller = controllerFor(fake);
      void controller.start(config);
      await flush();
      expect(fake.requests.at(-1)?.body).toEqual({ type: "start", config });
    }
  });

  it("R2882000 today's deal starts with no last board, so every device deals it alike", async () => {
    writeLastBoard([{ defId: "core-008", radiant: false }]);
    const config = { ...CONFIG, dailyDeal: "2026-11-03" };
    const fake = fakeHost();
    const controller = controllerFor(fake);
    void controller.start(config);
    await flush();
    expect(fake.requests.at(-1)?.body).toEqual({ type: "start", config });
  });
});

// B25 (DR14 part E, #2706)

describe("R2706000 a dungeon run's fight through the controller", () => {
  const SETUP: RunFightSetup = {
    seed: "RUNSED-1-0",
    humanDeck: ["core-008"],
    humanHandicap: { deckSize: 1, manaBonus: 0, manaCap: 4, extraOpeningCards: 0, extraDrawsPerTurn: 0, heroHealth: 17 },
    humanMarks: [],
    enemyDeck: ["classic-090"],
    enemyHandicap: { deckSize: 1, manaBonus: 0, manaCap: 4, extraOpeningCards: 0, extraDrawsPerTurn: 0, heroHealth: 20 },
    enemy: { id: "cave-troll", name: "Cave Troll", tier: 1, deck: ["classic-090"], artifacts: [] },
  };
  const FIGHT: PracticeStartConfig = { ...CONFIG, seed: SETUP.seed, run: SETUP };
  const LOST: RunAction = { type: "fightOver", won: false, hp: 0, damageDealt: 3, healingDone: 0, cardsDrawn: 4, turns: 2 };
  const OVER = snap({ turn: 1, active: "p1", phase: "over", pending: null, result: { winner: "p2", reason: "concede" } }, false);

  afterEach(() => {
    window.localStorage.clear();
  });

  it("R2706000 a run fight's start goes as given and leaves practice's memory alone", async () => {
    const board = [{ defId: "core-008", radiant: false }];
    writeLastBoard(board);
    writePracticeResume(CONFIG);
    const fake = fakeHost();
    const controller = controllerFor(fake);
    const started = controller.start(FIGHT);
    await flush();
    // No last board rides along (R508's is the free game's).
    expect(fake.requests.at(-1)?.body).toEqual({ type: "start", config: FIGHT });
    fake.respond({ type: "started", snapshot: humanTurn(1), defs: {}, aiSeat: "p2" });
    await started;
    expect(readPracticeResumeState()?.config ?? null).toEqual(CONFIG);

    controller.act({ type: "concede" });
    await flush();
    fake.respond({ type: "snapshot", snapshot: OVER });
    await flush();
    expect(controller.getState().phase).toBe("over");
    // The free game the page remembers is still there, with the last board it had.
    expect(readPracticeResumeState()?.config ?? null).toEqual(CONFIG);
    expect(readLastBoard()).toEqual(board);
  });

  it("R3476000 a run fight's missed resume and start leave practice's memory alone", async () => {
    const board = [{ defId: "core-008", radiant: false }];
    writeLastBoard(board);
    writePracticeResume(CONFIG);
    const fake = fakeHost();
    const controller = controllerFor(fake);
    // The fight asks for its own kept game.
    const resumed = controller.resume(FIGHT);
    await flush();
    expect(fake.requests.at(-1)?.body).toEqual({ type: "resume", config: FIGHT });
    // R8807000: the driver marks a fight's missing save as a refusal, which would forget a free game.
    fake.respond({ type: "failed", message: "no practice game is saved on this device", refused: true });
    await resumed;
    await flush();
    expect(controller.getState().phase).toBe("failed");
    // The miss clears nothing.
    expect(readPracticeResumeState()?.config ?? null, "the free game is still remembered").toEqual(CONFIG);
    expect(readLastBoard(), "its last board is untouched").toEqual(board);

    const started = controller.start(FIGHT);
    await flush();
    expect(fake.requests.at(-1)?.body).toEqual({ type: "start", config: FIGHT });
    fake.respond({ type: "started", snapshot: humanTurn(1), defs: {}, aiSeat: "p2" });
    await started;
    await flush();
    expect(readPracticeResumeState()?.config ?? null, "starting the fight remembers nothing new").toEqual(CONFIG);
    expect(readLastBoard(), "its last board is untouched").toEqual(board);
  });

  it("B25 runReport resolves the action and rejects an error or a failure", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    const started = controller.start(FIGHT);
    await flush();
    fake.respond({ type: "started", snapshot: OVER, defs: {}, aiSeat: "p2" });
    await started;

    const reported = controller.runReport();
    await flush();
    expect(fake.open().map((held) => held.body)).toEqual([{ type: "runReport" }]);
    fake.respond({ type: "runReport", action: LOST });
    await expect(reported).resolves.toEqual(LOST);

    const refused = controller.runReport();
    await flush();
    fake.respond({ type: "runReport", error: "the fight does not fold" });
    await expect(refused).rejects.toThrow("the fight does not fold");

    const failed = controller.runReport();
    await flush();
    fake.respond({ type: "failed", message: "a fight is reported only once it is over" });
    await expect(failed).rejects.toThrow("a fight is reported only once it is over");
    expect(fake.maxInFlight()).toBe(1);
  });
});

describe("R4582000 an Infinite Assault fight through the controller", () => {
  const LEVEL: AssaultLevel = {
    level: 1,
    enemy: "Rogue Model",
    doctrine: null,
    commander: null,
    escalations: [],
    upgrades: [{ kind: "heroArmor", stacks: 2 }],
    rarities: [20, 0, 0, 0, 0],
    deck: ["core-001"],
    marks: [],
    handicap: { deckSize: 1, manaBonus: 0, manaCap: 4, extraOpeningCards: 0, extraDrawsPerTurn: 0, heroHealth: 20 },
  };
  const SETUP: AssaultFightSetup = {
    seed: "ASSAULTSED-1-0",
    humanDeck: ["core-008"],
    humanHandicap: { deckSize: 1, manaBonus: 0, manaCap: 4, extraOpeningCards: 0, extraDrawsPerTurn: 0, heroHealth: 17 },
    enemyDeck: ["classic-090"],
    enemyHandicap: { deckSize: 1, manaBonus: 0, manaCap: 4, extraOpeningCards: 0, extraDrawsPerTurn: 0, heroHealth: 20 },
    enemyMarks: [],
    enemySets: [],
    level: LEVEL,
  };
  const FIGHT: PracticeStartConfig = { ...CONFIG, seed: SETUP.seed, assault: SETUP };
  const WON: AssaultAction = { kind: "fightOver", won: true, turns: 7 };
  const OVER = snap({ turn: 1, active: "p1", phase: "over", pending: null, result: { winner: "p1", reason: "hero-death" } }, false);

  afterEach(() => {
    window.localStorage.clear();
  });

  it("R4582000 an Assault fight's start goes as given and leaves practice's memory alone", async () => {
    const board = [{ defId: "core-008", radiant: false }];
    writeLastBoard(board);
    writePracticeResume(CONFIG);
    const fake = fakeHost();
    const controller = controllerFor(fake);
    const started = controller.start(FIGHT);
    await flush();
    // No last board rides along (R508's is the free game's).
    expect(fake.requests.at(-1)?.body).toEqual({ type: "start", config: FIGHT });
    fake.respond({ type: "started", snapshot: humanTurn(1), defs: {}, aiSeat: "p2" });
    await started;
    expect(readPracticeResumeState()?.config ?? null).toEqual(CONFIG);

    controller.act({ type: "concede" });
    await flush();
    fake.respond({ type: "snapshot", snapshot: OVER });
    await flush();
    expect(controller.getState().phase).toBe("over");
    // The free game the page remembers is still there, with the last board it had.
    expect(readPracticeResumeState()?.config ?? null).toEqual(CONFIG);
    expect(readLastBoard()).toEqual(board);
  });

  it("R4582001 an Assault fight's missed resume and start leave practice's memory alone", async () => {
    const board = [{ defId: "core-008", radiant: false }];
    writeLastBoard(board);
    writePracticeResume(CONFIG);
    const fake = fakeHost();
    const controller = controllerFor(fake);
    // The fight asks for its own kept game.
    const resumed = controller.resume(FIGHT);
    await flush();
    expect(fake.requests.at(-1)?.body).toEqual({ type: "resume", config: FIGHT });
    // R8807000: the driver marks a fight's missing save as a refusal, which would forget a free game.
    fake.respond({ type: "failed", message: "no practice game is saved on this device", refused: true });
    await resumed;
    await flush();
    expect(controller.getState().phase).toBe("failed");
    // The miss clears nothing.
    expect(readPracticeResumeState()?.config ?? null, "the free game is still remembered").toEqual(CONFIG);
    expect(readLastBoard(), "its last board is untouched").toEqual(board);

    const started = controller.start(FIGHT);
    await flush();
    expect(fake.requests.at(-1)?.body).toEqual({ type: "start", config: FIGHT });
    fake.respond({ type: "started", snapshot: humanTurn(1), defs: {}, aiSeat: "p2" });
    await started;
    await flush();
    expect(readPracticeResumeState()?.config ?? null, "starting the fight remembers nothing new").toEqual(CONFIG);
    expect(readLastBoard(), "its last board is untouched").toEqual(board);
  });

  it("R4582000 assaultReport resolves the action and rejects an error or a failure", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    const started = controller.start(FIGHT);
    await flush();
    fake.respond({ type: "started", snapshot: OVER, defs: {}, aiSeat: "p2" });
    await started;

    const reported = controller.assaultReport();
    await flush();
    expect(fake.open().map((held) => held.body)).toEqual([{ type: "assaultReport" }]);
    fake.respond({ type: "assaultReport", action: WON });
    await expect(reported).resolves.toEqual(WON);

    const refused = controller.assaultReport();
    await flush();
    fake.respond({ type: "assaultReport", error: "the fight does not fold" });
    await expect(refused).rejects.toThrow("the fight does not fold");

    const failed = controller.assaultReport();
    await flush();
    fake.respond({ type: "failed", message: "a fight is reported only once it is over" });
    await expect(failed).rejects.toThrow("a fight is reported only once it is over");
    expect(fake.maxInFlight()).toBe(1);
  });
});

describe("R8355001 a puzzle through the controller", () => {
  const PUZZLE: PracticeStartConfig = {
    ...CONFIG,
    puzzle: {
      id: "ctl-puzzle",
      catalogVersion: "test",
      generatorVersion: 1,
      policyVersion: "v1",
      tier: "easy",
      goal: { kind: "lethal" },
      rating: 1000,
      position: { seed: "ctl-puzzle", turn: 9, active: "p1", p1: {}, p2: {} },
    },
  };
  const OVER = snap({ turn: 9, active: "p1", phase: "over", pending: null, result: { winner: "p1", reason: "hero-death" } }, false);

  it("R8355001 undo and reset are sent from over and reopen the game; a refusal changes nothing", async () => {
    writeLastBoard([{ defId: "core-001", radiant: false }]);
    writePracticeResume(CONFIG);
    const fake = fakeHost();
    const controller = controllerFor(fake);
    const started = controller.start(PUZZLE);
    await flush();
    expect(fake.requests.at(-1)?.body, "a puzzle brings no last board").toEqual({ type: "start", config: PUZZLE });
    fake.respond({ type: "started", snapshot: OVER, defs: {}, aiSeat: "p2" });
    await started;
    await flush();
    expect(controller.getState().phase).toBe("over");
    expect(readPracticeResumeState()?.config ?? null, "the free game is still remembered").toEqual(CONFIG);

    const undone = controller.undo();
    await flush();
    expect(fake.open().map((held) => held.body)).toEqual([{ type: "undo" }]);
    fake.respond({ type: "snapshot", snapshot: humanTurn(9) });
    await undone;
    expect(controller.getState().phase).toBe("playing");

    const refused = controller.undo();
    await flush();
    fake.respond({ type: "failed", message: "there is no action to undo" });
    await expect(refused).rejects.toThrow("there is no action to undo");
    expect(controller.getState().phase, "a refused undo leaves the game as it was").toBe("playing");

    controller.act({ type: "endTurn" });
    await flush();
    fake.respond({ type: "snapshot", snapshot: OVER });
    await flush();
    expect(controller.getState().phase).toBe("over");
    const reset = controller.reset();
    await flush();
    expect(fake.open().map((held) => held.body)).toEqual([{ type: "reset" }]);
    fake.respond({ type: "snapshot", snapshot: humanTurn(9) });
    await reset;
    expect(controller.getState().phase).toBe("playing");
    expect(readPracticeResumeState()?.config ?? null, "nor does it touch the free game").toEqual(CONFIG);
    expect(fake.maxInFlight()).toBe(1);
  });

  it("R8355002 puzzleReport resolves the verdict and rejects a refusal", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    const started = controller.start(PUZZLE);
    await flush();
    fake.respond({ type: "started", snapshot: OVER, defs: {}, aiSeat: "p2" });
    await started;
    const verdict = { solved: true, reason: "the enemy hero fell on the solver's turn", finalHash: "h" };
    const reported = controller.puzzleReport();
    await flush();
    expect(fake.open().map((held) => held.body)).toEqual([{ type: "puzzleReport" }]);
    fake.respond({ type: "puzzleReport", verdict, log: [] });
    await expect(reported).resolves.toEqual({ verdict, log: [] });
    const refused = controller.puzzleReport();
    await flush();
    fake.respond({ type: "failed", message: "a puzzle is judged only once its game is over" });
    await expect(refused).rejects.toThrow("a puzzle is judged only once its game is over");
  });
});

// R1563006: the practice machine states KY's Competition's window as a timer and answers Stop when it lapses;
// the controller only keeps the timer and fires it back.

describe("R1563006 the controller keeps the practice machine's sequence timer and decides nothing", () => {
  const SEQUENCE = { kind: "sequence" } as const;
  const WINDOW_MS = 60_000;
  const ANSWERS = [
    { key: "mode:A", label: "10" },
    { key: "none", label: "Stop" },
  ];

  function question(choiceId: string, streak: number): PracticeSnapshot {
    return snap(
      { turn: 3, active: "p1", phase: "main", pending: pendingFor("answer", ANSWERS, { choiceId, streak }) },
      false,
    );
  }

  it("R1563006 a timer the machine sets is fired back once it is due, and the controller sends no answer of its own", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    const started = controller.start(CONFIG);
    await flush();
    fake.respond({
      type: "started",
      snapshot: question("q1", 0),
      defs: {},
      aiSeat: "p2",
      timers: [{ command: "set", key: SEQUENCE, timer: 4, inMs: WINDOW_MS }],
    });
    await started;
    await vi.advanceTimersByTimeAsync(30_000);
    // A right answer asks the next question and sets nothing more.
    controller.act({ type: "answer", choiceId: "q1", selection: [{ pick: "mode", option: "A" }] });
    await flush();
    fake.respond({ type: "snapshot", snapshot: question("q2", 1) });
    await flush();
    const before = fake.requests.length;

    await vi.advanceTimersByTimeAsync(WINDOW_MS - 30_000 - 1);
    expect(fake.requests.length).toBe(before);
    await vi.advanceTimersByTimeAsync(1);
    expect(fake.requests.at(-1)?.body).toEqual({ type: "timerFired", key: SEQUENCE, timer: 4 });
    expect(bodies(fake).some((body) => body.type === "act" && body.action.type === "answer" && JSON.stringify(body.action.selection).includes("none"))).toBe(false);
    controller.dispose();
  });

  it("R1563006 a timer the machine takes back is never fired, and a new game drops the old game's timers", async () => {
    const fake = fakeHost();
    const controller = controllerFor(fake);
    const started = controller.start(CONFIG);
    await flush();
    fake.respond({
      type: "started",
      snapshot: question("q1", 0),
      defs: {},
      aiSeat: "p2",
      timers: [{ command: "set", key: SEQUENCE, timer: 4, inMs: WINDOW_MS }],
    });
    await started;
    controller.act({ type: "answer", choiceId: "q1", selection: [{ pick: "none" }] });
    await flush();
    fake.respond({ type: "snapshot", snapshot: humanTurn(3), timers: [{ command: "cancel", key: SEQUENCE, timer: 4 }] });
    await flush();
    const before = fake.requests.length;
    await vi.advanceTimersByTimeAsync(120_000);
    expect(fake.requests.length).toBe(before);

    // A second sequence sets its own; a new game drops it before it is due.
    controller.act({ type: "endTurn" });
    await flush();
    fake.respond({ type: "snapshot", snapshot: question("q9", 0), timers: [{ command: "set", key: SEQUENCE, timer: 7, inMs: WINDOW_MS }] });
    await flush();
    const restarted = controller.start(CONFIG);
    await flush();
    const afterStart = fake.requests.length;
    fake.respond({ type: "started", snapshot: humanTurn(1), defs: {}, aiSeat: "p2" });
    await restarted;
    await vi.advanceTimersByTimeAsync(WINDOW_MS * 2);
    expect(fake.requests.length).toBe(afterStart);
    controller.dispose();
  });
});
