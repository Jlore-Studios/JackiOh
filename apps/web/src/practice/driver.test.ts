// The practice core, for real: B34, B35, B38 and B39 of https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md, and R187 / R188.
//
// A frozen clock makes every decision a pure function of the node budget; the gates' smaller budget fits a
// whole game in a test. Comparing a response with its `viewFor` / `legalActions` is rule 7 stated as a test.

import { describe, expect, it } from "vitest";

import {
  AI_DIFFICULTY,
  DECK_SIZE,
  combatForecast,
  createRng,
  fold,
  hashState,
  lastBoardFor,
  legalActions,
  reduce,
  registeredCatalog,
  subsystems,
  viewFor,
} from "@jackioh/engine";
import type { GameState, Rng } from "@jackioh/engine";
import { AI_TUTORIAL, KY_COMPETITION_SECONDS, TUTORIAL_HUMAN, type Difficulty } from "@jackioh/engine/config";
import { AI_DECK, AI_GATE_BUDGET, FIXTURE_BANNED_IDS, FIXTURE_GATED_SETS, SHADOW_BAN_IDS, aiToAct, buildAiDeck, lethalHint } from "@jackioh/ai";
import { formatSets, newestShippedSet, opponentOf } from "@jackioh/shared";
import type { Action, ActionBody, PlayerId } from "@jackioh/shared";

import { CATALOG_VERSION } from "@jackioh/cards";
import type { RunFightSetup } from "@jackioh/run";

import { createPracticeDriver } from "./driver.ts";
import { memorySaveStore, type PracticeSaveStore } from "./saveStore.ts";
import { PRACTICE_PRESETS } from "./decks.ts";
import { TUTORIAL_LESSONS } from "../tutorial/lessons.ts";
import { lessonStartConfig } from "../tutorial/start.ts";
import { seedWhere } from "../test/seedSearch.ts";
import type { PracticeDriver, PracticeDriverEnv } from "./driver.ts";
import type {
  PracticeDebug,
  PracticeRequest,
  PracticeRequestBody,
  PracticeResponse,
  PracticeSnapshot,
  PracticeStartConfig,
} from "./protocol.ts";
import { snapshotOf } from "../test/fixtures.ts";

const ENV: PracticeDriverEnv = { now: () => 0, dev: true, budget: AI_GATE_BUDGET };

const RUN_SETUP: RunFightSetup = {
  seed: "R8807000",
  humanDeck: ["classic-090"],
  humanHandicap: { deckSize: 1, manaBonus: 0, manaCap: 4, extraOpeningCards: 0, extraDrawsPerTurn: 0, heroHealth: 17 },
  humanMarks: [],
  enemyDeck: ["classic-090"],
  enemyHandicap: { deckSize: 1, manaBonus: 0, manaCap: 4, extraOpeningCards: 0, extraDrawsPerTurn: 0, heroHealth: 20 },
  enemy: { id: "cave-troll", name: "Cave Troll", tier: 1, deck: ["classic-090"], artifacts: [] },
};

/** Most requests one walk sends before it gives up on the game ending. */
const WALK_CAP = 200;

type Exchange = { request: PracticeRequest; response: PracticeResponse };

type Driver = {
  core: PracticeDriver;
  send(body: PracticeRequestBody): PracticeResponse;
  exchanges: Exchange[];
};

function driver(env: PracticeDriverEnv = ENV): Driver {
  const core = createPracticeDriver(env);
  const exchanges: Exchange[] = [];
  let id = 0;
  return {
    core,
    exchanges,
    send(body) {
      id += 1;
      const request = { id, ...body } as PracticeRequest;
      const response = core.handle(request);
      expect(response.id, `the answer to request ${String(id)} (${body.type}) carries its id`).toBe(id);
      exchanges.push({ request, response });
      return response;
    },
  };
}

function config(over: Partial<PracticeStartConfig> = {}): PracticeStartConfig {
  return { seed: "core-test", difficulty: "easy", humanSeat: "p2", deck: { kind: "random" }, ...over };
}

function debugOf(d: Driver): PracticeDebug {
  const response = d.send({ type: "debug" });
  if (response.type !== "debug") throw new Error(`expected debug, got ${JSON.stringify(response).slice(0, 400)}`);
  return response.debug;
}

function stateOf(debug: PracticeDebug): GameState {
  return debug.state as GameState;
}

function seatIndex(seat: PlayerId): 0 | 1 {
  return seat === "p1" ? 0 : 1;
}

/** Keeps every card (R9: `keep` names the cards kept). */
function keepAll(snapshot: PracticeSnapshot): ActionBody | null {
  const pending = snapshot.view.pending;
  if (pending === null || !pending.forYou || pending.kind !== "mulligan") return null;
  return { type: "mulligan", keep: pending.options.map((option) => option.key) };
}

function engineRefusal(state: GameState, body: ActionBody, seat: PlayerId): string | undefined {
  return reduce(state, { ...body, playerId: seat, nonce: "test:probe" } as Action).error;
}

/** The AI's step when it owes one, else the human by §10.7's random policy. */
function step(d: Driver, human: PlayerId, rng: Rng, last: PracticeSnapshot): PracticeResponse | null {
  if (last.view.result !== null) return null;
  if (last.aiToAct) return d.send({ type: "aiStep" });
  const body = subsystems.chooseAction(stateOf(debugOf(d)), human, rng);
  if (body === null) return null;
  return d.send({ type: "act", action: body });
}

/** Until the human stands in its own main phase with no prompt open. */
function untilHumanMain(d: Driver, human: PlayerId, from: PracticeSnapshot): PracticeSnapshot {
  let last = from;
  for (let n = 0; n < WALK_CAP; n += 1) {
    const { view } = last;
    if (view.result !== null) throw new Error("the game ended before the human reached its main phase");
    if (last.aiToAct) {
      last = snapshotOf(d.send({ type: "aiStep" }));
      continue;
    }
    if (view.pending !== null && view.pending.forYou) {
      const answer = keepAll(last) ?? last.legal[0];
      if (answer === undefined) throw new Error("the human has a prompt and no legal answer");
      last = snapshotOf(d.send({ type: "act", action: answer }));
      expect(last.error, "answering the human's own prompt is accepted").toBeNull();
      continue;
    }
    if (view.active === human && view.phase === "main" && view.pending === null) return last;
    throw new Error(
      `nobody owes an action: ${JSON.stringify({ active: view.active, phase: view.phase, pending: view.pending })}`,
    );
  }
  throw new Error(`the human never reached its main phase in ${String(WALK_CAP)} requests`);
}

/**
 * B34: the snapshot holds exactly its five keys (`lastBoard` once over, `lethal` while R2102000's hint is lit,
 * R3477000's `forecast`), each the true state's, and no AI hand or library id the human's view does not name.
 */
function expectRule7(d: Driver, response: PracticeResponse, human: PlayerId, ai: PlayerId): void {
  const snapshot = snapshotOf(response);
  const state = stateOf(debugOf(d));
  // R508: a finished free game adds the human's last board (R417).
  const over = state.result !== null;
  // R2291000: the lethal hint, only while the human's own check says yes.
  const lethal = snapshot.lethal === true;
  expect(Object.keys(snapshot).sort()).toEqual([
    "aiToAct",
    "error",
    "forecast",
    ...(over ? ["lastBoard"] : []),
    "legal",
    ...(lethal ? ["lethal"] : []),
    "view",
  ]);
  expect(snapshot.forecast).toEqual(combatForecast(state, human));
  if (over) expect(snapshot.lastBoard).toEqual(lastBoardFor(state, human));
  if (lethal) expect(lethalHint(state, human)).toBe(true);

  expect(snapshot.view).toEqual(viewFor(state, human));
  expect(snapshot.legal).toEqual(legalActions(state, human));
  expect(snapshot.aiToAct).toBe(aiToAct(state, ai));

  // A card the human watched played and bounced back to the AI's hand is public history; no other hidden id travels.
  const shown = JSON.stringify(viewFor(state, human));
  const sent = JSON.stringify(response);
  const hidden = [...state.players[ai].hand, ...state.players[ai].library].map((card) => JSON.stringify(card.id));
  expect(hidden.length, "the AI holds hidden cards to leak").toBeGreaterThan(0);
  for (const id of hidden) {
    if (shown.includes(id)) continue;
    expect(sent.includes(id), `the AI's hidden card ${id} is in a ${response.type} response`).toBe(false);
  }
}

// B34: what the main thread receives (rule 7)

describe("B34 the core answers with the human's view and nothing else", () => {
  it("B34 `started` is { id, type, snapshot, defs, aiSeat } with the AI on the other seat", () => {
    for (const humanSeat of ["p1", "p2"] as const) {
      const d = driver();
      const started = d.send({ type: "start", config: config({ seed: `b34-started-${humanSeat}`, humanSeat }) });
      expect(started.type).toBe("started");
      if (started.type !== "started") return;
      expect(Object.keys(started).sort()).toEqual(["aiSeat", "defs", "id", "snapshot", "type"]);
      expect(started.aiSeat).toBe(opponentOf(humanSeat));
      expect(started.snapshot.view.viewer).toBe(humanSeat);
      expectRule7(d, started, humanSeat, started.aiSeat);

      // The page renders the human's hand from `defs`.
      const hand = started.snapshot.view.you.hand;
      expect(Array.isArray(hand)).toBe(true);
      for (const card of Array.isArray(hand) ? hand : []) {
        expect(started.defs[card.defId], `${card.defId} is in defs`).toBeDefined();
      }
    }
  });

  it("B34 every snapshot of a played-out opening is viewFor/legalActions of the true state and leaks no hidden AI card", { timeout: 120_000 }, () => {
    const human: PlayerId = "p2";
    const d = driver();
    const started = d.send({
      type: "start",
      config: config({ seed: "b34-walk", humanSeat: human, aiBanned: [...FIXTURE_BANNED_IDS] }),
    });
    expectRule7(d, started, human, "p1");

    const rng = createRng("b34-walk:human");
    let last = snapshotOf(started);
    for (let n = 0; n < 60 && last.view.result === null; n += 1) {
      const response = step(d, human, rng, last);
      if (response === null) break;
      expect(response.type).toBe("snapshot");
      expect(Object.keys(response).sort()).toEqual(["id", "snapshot", "type"]);
      expectRule7(d, response, human, "p1");
      last = snapshotOf(response);
    }

    const log = debugOf(d).log;
    expect(log.some((action) => action.playerId === "p1")).toBe(true);
    expect(log.some((action) => action.playerId === "p2")).toBe(true);
  });

  it("B34 an aiStep the AI does not owe changes nothing and still answers with a snapshot", () => {
    const human: PlayerId = "p1";
    const d = driver();
    const started = snapshotOf(d.send({ type: "start", config: config({ seed: "b34-idle-step", humanSeat: human }) }));
    // R265: both mulligans open at once; once the AI has answered its own, it owes nothing more.
    expect(started.aiToAct).toBe(true);
    const answered = snapshotOf(d.send({ type: "aiStep" }));
    expect(answered.aiToAct).toBe(false);
    expect(answered.view.mulligan).toEqual({ youReady: false, opponentReady: true });
    const before = debugOf(d);

    const response = d.send({ type: "aiStep" });
    expect(response.type).toBe("snapshot");
    expectRule7(d, response, human, "p2");
    const after = debugOf(d);
    expect(after.hash).toBe(before.hash);
    expect(after.log).toEqual(before.log);
  });

  it("B34 the core never throws: act and aiStep before any start answer `failed`", () => {
    const d = driver();
    const bodies: PracticeRequestBody[] = [{ type: "act", action: { type: "endTurn" } }, { type: "aiStep" }];
    for (const body of bodies) {
      // The answer must be a `failed` response, not a throw.
      const response = d.send(body);
      expect(response.type, `${body.type} before start`).toBe("failed");
      if (response.type === "failed") expect(response.message.length).toBeGreaterThan(0);
    }
  });

  it("B34 a start with a saved deck of the wrong size answers `failed` with the engine's reason, and no game exists", () => {
    const d = driver();
    const response = d.send({
      type: "start",
      config: config({ deck: { kind: "saved", index: 1, cards: ["core-001", "core-002", "core-003"] } }),
    });
    expect(response.type).toBe("failed");
    if (response.type === "failed") expect(response.message.length).toBeGreaterThan(0);
    expect(d.send({ type: "aiStep" }).type).toBe("failed");
  });

  it("B34 a start with a saved deck holding a duplicate answers `failed`", () => {
    // A legal DECK_SIZE-card deck from a random start, with its last card replaced by its first.
    const probe = driver();
    probe.send({ type: "start", config: config({ seed: "b34-dup-source", humanSeat: "p1" }) });
    const legal = debugOf(probe).decks[0];
    const first = legal[0];
    expect(first).toBeDefined();
    const duplicated = [...legal.slice(0, -1), first ?? ""];

    const d = driver();
    const response = d.send({
      type: "start",
      config: config({ humanSeat: "p1", deck: { kind: "saved", index: 1, cards: duplicated } }),
    });
    expect(response.type).toBe("failed");
    if (response.type === "failed") expect(response.message).toMatch(/appears twice/);
  });

  it("B34 a start with a saved deck naming a card the catalog does not have answers `failed`", () => {
    const probe = driver();
    probe.send({ type: "start", config: config({ seed: "b34-unknown-source", humanSeat: "p1" }) });
    const unknown = [...debugOf(probe).decks[0].slice(0, -1), "core-999"];

    const d = driver();
    const response = d.send({
      type: "start",
      config: config({ humanSeat: "p1", deck: { kind: "saved", index: 1, cards: unknown } }),
    });
    expect(response.type).toBe("failed");
    if (response.type === "failed") expect(response.message).toMatch(/"core-999" is not in the catalog/);
  });

  it("B34 a start naming no real difficulty answers `failed` instead of throwing", () => {
    const d = driver();
    const response = d.send({ type: "start", config: config({ difficulty: "nightmare" as Difficulty }) });
    expect(response.type).toBe("failed");
  });

  it("B34 an act the engine has never heard of is answered, not thrown, and changes nothing", () => {
    const d = driver();
    d.send({ type: "start", config: config({ seed: "b34-nonsense", humanSeat: "p1" }) });
    const before = debugOf(d);

    const response = d.send({ type: "act", action: { type: "nonsense" } as unknown as ActionBody });
    expect(["snapshot", "failed"]).toContain(response.type);
    if (response.type === "snapshot") expect(response.snapshot.error).toEqual(expect.any(String));
    const after = debugOf(d);
    expect(after.hash).toBe(before.hash);
    expect(after.log).toEqual(before.log);
  });

  it("B34 a saved deck is played exactly as given, and a random or preset human deck is DECK_SIZE distinct cards", () => {
    const source = driver();
    source.send({ type: "start", config: config({ seed: "b34-saved-source", humanSeat: "p1" }) });
    const cards = debugOf(source).decks[0];
    expect(cards).toHaveLength(DECK_SIZE);

    const saved = driver();
    const started = saved.send({
      type: "start",
      config: config({ seed: "b34-saved", humanSeat: "p2", deck: { kind: "saved", index: 1, cards } }),
    });
    expect(started.type).toBe("started");
    expect(debugOf(saved).decks[seatIndex("p2")]).toEqual(cards);

    const preset = driver();
    expect(preset.send({ type: "start", config: config({ seed: "b34-preset", deck: { kind: "preset", id: "humans" } }) }).type).toBe(
      "started",
    );
    const presetDeck = debugOf(preset).decks[seatIndex("p2")];
    expect(presetDeck).toHaveLength(DECK_SIZE);
    expect(new Set(presetDeck).size).toBe(DECK_SIZE);
  });
});

describe("the named practice decks are real decks, and the setup can preview them", () => {
  it("every preset is DECK_SIZE distinct non-token Core cards, none of them on the AI's shadow ban", () => {
    const catalog = registeredCatalog();
    const banned = new Set(SHADOW_BAN_IDS);
    for (const preset of PRACTICE_PRESETS) {
      expect(preset.cards, preset.id).toHaveLength(DECK_SIZE);
      expect(new Set(preset.cards).size, `${preset.id} has no duplicate`).toBe(DECK_SIZE);
      for (const id of preset.cards) {
        const def = catalog[id];
        expect(def, `${preset.id}: ${id} is a catalog card`).toBeDefined();
        expect(def?.set, `${preset.id}: ${id}`).toBe("Core");
        expect(def?.token, `${preset.id}: ${id} is no token`).not.toBe(true);
        expect(banned.has(id), `${preset.id}: ${id} is on the shadow ban (R186)`).toBe(false);
      }
    }
  });

  it("a preset game deals the human exactly that preset's list, and the engine accepts it", () => {
    for (const preset of PRACTICE_PRESETS) {
      const d = driver();
      const started = d.send({ type: "start", config: config({ seed: `preset-${preset.id}`, deck: { kind: "preset", id: preset.id } }) });
      expect(started.type, preset.id).toBe("started");
      expect(debugOf(d).decks[seatIndex("p2")]).toEqual([...preset.cards]);
    }
  });

  it("an unknown preset is refused, and no game starts", () => {
    const d = driver();
    const response = d.send({ type: "start", config: config({ deck: { kind: "preset", id: "starter-a" } }) });
    expect(response.type).toBe("failed");
  });

  it("catalog answers the public card data, the same map a started game carries, and needs no game", () => {
    const d = driver();
    const answered = d.send({ type: "catalog" });
    expect(answered.type).toBe("catalog");
    if (answered.type !== "catalog") return;
    expect(answered.defs).toEqual(registeredCatalog());
    for (const preset of PRACTICE_PRESETS) {
      for (const id of preset.cards) expect(answered.defs[id]?.name, id).toEqual(expect.any(String));
    }
    const started = d.send({ type: "start", config: config({ seed: "catalog-then-game" }) });
    expect(started.type === "started" ? started.defs : null).toEqual(answered.defs);
  });
});

// B35: refusals and the log

describe("B35 a human action is either refused with the engine's reason or logged as h<n>", () => {
  it("B35 an action other than a mulligan while the mulligans are open is refused with the engine's reason; hash and log are unchanged", () => {
    const d = driver();
    const started = snapshotOf(d.send({ type: "start", config: config({ seed: "b35-refused", humanSeat: "p2" }) }));
    expect(started.error).toBeNull();
    const before = debugOf(d);

    const action: ActionBody = { type: "endTurn" };
    const reason = engineRefusal(stateOf(before), action, "p2");
    expect(reason, "the engine refuses an endTurn while the mulligans are open").toEqual(expect.any(String));

    const refused = snapshotOf(d.send({ type: "act", action }));
    expect(refused.error).toBe(reason);
    const after = debugOf(d);
    expect(after.hash).toBe(before.hash);
    expect(after.log).toEqual(before.log);
  });

  it("B35 a second mulligan answer is refused with the engine's reason: the human answers its own seat once, never the AI's", () => {
    const d = driver();
    const started = snapshotOf(d.send({ type: "start", config: config({ seed: "b35-not-yours", humanSeat: "p2" }) }));
    // R265: the human's own mulligan is open at once, whichever seat.
    const keep = keepAll(started);
    expect(keep, "the human sees its own mulligan from the start").not.toBeNull();
    if (keep === null) return;
    const sealed = snapshotOf(d.send({ type: "act", action: keep }));
    expect(sealed.error).toBeNull();
    // R266: the answer is sealed, and the AI's mulligan is still pending elsewhere.
    expect(sealed.view.pending).toEqual({ forYou: false, pendingFor: "p1" });
    expect(sealed.view.mulligan).toEqual(expect.objectContaining({ youReady: true, opponentReady: false }));
    expect(sealed.legal).toEqual([{ type: "concede" }]);
    const before = debugOf(d);

    const action: ActionBody = { type: "mulligan", keep: [] };
    const reason = engineRefusal(stateOf(before), action, "p2");
    expect(reason).toEqual(expect.any(String));

    expect(snapshotOf(d.send({ type: "act", action })).error).toBe(reason);
    const after = debugOf(d);
    expect(after.hash).toBe(before.hash);
    expect(after.log).toEqual(before.log);
  });

  it("B35 after two refusals in a row the error is the second one's reason, and the log never moved", () => {
    const d = driver();
    d.send({ type: "start", config: config({ seed: "b35-twice", humanSeat: "p2" }) });
    const before = debugOf(d);

    const first: ActionBody = { type: "endTurn" };
    const second: ActionBody = { type: "mulligan", keep: ["no-such-card"] };
    const firstReason = engineRefusal(stateOf(before), first, "p2");
    const secondReason = engineRefusal(stateOf(before), second, "p2");
    expect(firstReason).toEqual(expect.any(String));
    expect(secondReason).toEqual(expect.any(String));
    expect(secondReason, "two different refusals, so the test can tell them apart").not.toBe(firstReason);

    expect(snapshotOf(d.send({ type: "act", action: first })).error).toBe(firstReason);
    expect(snapshotOf(d.send({ type: "act", action: second })).error).toBe(secondReason);
    const after = debugOf(d);
    expect(after.log).toEqual(before.log);
    expect(after.hash).toBe(before.hash);
  });

  it("B35 an answer with no prompt open is refused with the engine's reason", { timeout: 60_000 }, () => {
    const human: PlayerId = "p1";
    const d = driver();
    untilHumanMain(d, human, snapshotOf(d.send({ type: "start", config: config({ seed: "b35-no-prompt", humanSeat: human }) })));
    const before = debugOf(d);

    const action: ActionBody = { type: "answer", choiceId: "stale-choice", selection: [{ pick: "none" }] };
    const reason = engineRefusal(stateOf(before), action, human);
    expect(reason).toEqual(expect.any(String));

    expect(snapshotOf(d.send({ type: "act", action })).error).toBe(reason);
    expect(debugOf(d).hash).toBe(before.hash);
  });

  it("B35 a play of a card the human does not hold is refused with the engine's reason in its main phase", { timeout: 60_000 }, () => {
    const human: PlayerId = "p1";
    const d = driver();
    const main = untilHumanMain(d, human, snapshotOf(d.send({ type: "start", config: config({ seed: "b35-no-card", humanSeat: human }) })));
    expect(main.error).toBeNull();
    const before = debugOf(d);

    const action: ActionBody = { type: "play", instanceId: "no-such-card" };
    const reason = engineRefusal(stateOf(before), action, human);
    expect(reason).toEqual(expect.any(String));

    expect(snapshotOf(d.send({ type: "act", action })).error).toBe(reason);
    const after = debugOf(d);
    expect(after.hash).toBe(before.hash);
    expect(after.log).toEqual(before.log);
  });

  it("B35 once the human has conceded, a further action is refused with the engine's reason", () => {
    const human: PlayerId = "p2";
    const d = driver();
    d.send({ type: "start", config: config({ seed: "b35-over", humanSeat: human }) });

    const conceded = snapshotOf(d.send({ type: "act", action: { type: "concede" } }));
    expect(conceded.error).toBeNull();
    expect(conceded.view.result).toEqual(expect.objectContaining({ winner: "p1" }));
    const before = debugOf(d);
    expect(before.log.at(-1)).toEqual(expect.objectContaining({ type: "concede", playerId: human }));

    const action: ActionBody = { type: "endTurn" };
    const reason = engineRefusal(stateOf(before), action, human);
    expect(reason).toEqual(expect.any(String));
    const refused = snapshotOf(d.send({ type: "act", action }));
    expect(refused.error).toBe(reason);
    expect(debugOf(d).hash).toBe(before.hash);
  });

  it("B35 an accepted action appends exactly one h<n> action for the human's seat and clears the error", () => {
    const human: PlayerId = "p1";
    const d = driver();
    const started = snapshotOf(d.send({ type: "start", config: config({ seed: "b35-accepted", humanSeat: human }) }));

    // First a refusal, so there is an error to clear (R265).
    expect(snapshotOf(d.send({ type: "act", action: { type: "endTurn" } })).error).toEqual(expect.any(String));
    const before = debugOf(d);

    const keep = keepAll(started);
    expect(keep, "the human's own mulligan is open from the start (R265)").not.toBeNull();
    if (keep === null) return;
    const accepted = snapshotOf(d.send({ type: "act", action: keep }));
    expect(accepted.error).toBeNull();

    const after = debugOf(d);
    expect(after.log).toHaveLength(before.log.length + 1);
    const logged = after.log.at(-1);
    expect(logged).toEqual({ ...keep, playerId: human, nonce: expect.stringMatching(/^h\d+$/) });
    expect(after.hash).not.toBe(before.hash);
  });

  it("B35 a refusal spends no nonce: refused-then-accepted logs exactly what accepted alone logs", () => {
    const run = (withRefusal: boolean): PracticeDebug => {
      const d = driver();
      const started = snapshotOf(d.send({ type: "start", config: config({ seed: "b35-counter", humanSeat: "p1" }) }));
      if (withRefusal) {
        expect(snapshotOf(d.send({ type: "act", action: { type: "attack", attackerId: "x", targetId: "y" } })).error).toEqual(
          expect.any(String),
        );
      }
      const keep = keepAll(started);
      if (keep === null) throw new Error("the human's own mulligan is open from the start (R265)");
      expect(snapshotOf(d.send({ type: "act", action: keep })).error).toBeNull();
      return debugOf(d);
    };

    const plain = run(false);
    const refusedFirst = run(true);
    expect(refusedFirst.log).toEqual(plain.log);
    expect(refusedFirst.hash).toBe(plain.hash);
  });
});

// R265: both mulligans are open at once, and either seat answers first

function handOf(snapshot: PracticeSnapshot): string[] {
  const hand = snapshot.view.you.hand;
  return Array.isArray(hand) ? hand.map((card) => card.instanceId) : [];
}

/** R345: the human turns R82's automatic turn end off; the core logs it at once. */
function holdTurns(d: Driver): void {
  expect(snapshotOf(d.send({ type: "act", action: { type: "setAutoEndTurn", enabled: false } })).error).toBeNull();
}

/** The AI's step, then the human keeps its whole hand. */
function aiAnswersFirst(d: Driver, started: PracticeSnapshot): PracticeSnapshot {
  d.send({ type: "aiStep" });
  const keep = keepAll(started);
  if (keep === null) throw new Error("the human's own mulligan is open from the start (R265)");
  return snapshotOf(d.send({ type: "act", action: keep }));
}

/** The human returns its first card, then the AI's step. */
function humanAnswersFirst(d: Driver, started: PracticeSnapshot): PracticeSnapshot {
  d.send({ type: "act", action: { type: "mulligan", keep: handOf(started).slice(1) } });
  return snapshotOf(d.send({ type: "aiStep" }));
}

/**
 * R265's seed. R82 ends turn 1 at once when p1 has nothing to play: seated p1, the human turns that off
 * (`holdTurns`, R345) and the run plays `prefix`; seated p2, the first seed under `prefix` on which `begin`
 * reaches turn 1 (#2569).
 */
function r265Seed(prefix: string, human: PlayerId, begin: (d: Driver, started: PracticeSnapshot) => PracticeSnapshot): string {
  if (human === "p1") return prefix;
  return seedWhere(prefix, (seed) => {
    const d = driver();
    const started = snapshotOf(d.send({ type: "start", config: config({ seed, humanSeat: human, aiBanned: [...FIXTURE_BANNED_IDS] }) }));
    return begin(d, started).view.turn === 1;
  });
}

describe("R265 the practice mulligan: the AI answers its own at once, and the human answers before or after it", () => {
  for (const human of ["p1", "p2"] as const) {
    it(`R265 seated ${human}: the AI answers first without waiting, the human's picker stays open, and the human's answer starts the game`, { timeout: 60_000 }, () => {
      const ai = opponentOf(human);
      const seed = r265Seed(`r265-ai-first-${human}`, human, aiAnswersFirst);
      const d = driver();
      const started = snapshotOf(
        d.send({
          type: "start",
          config: config({ seed, humanSeat: human, aiBanned: [...FIXTURE_BANNED_IDS] }),
        }),
      );
      expect(started.aiToAct, "the AI owes its mulligan from the start").toBe(true);
      expect(started.view.mulligan).toEqual({ youReady: false, opponentReady: false });
      const keep = keepAll(started);
      expect(keep, "and so does the human").not.toBeNull();
      if (keep === null) return;
      const choiceId = started.view.pending?.forYou === true ? started.view.pending.choiceId : null;
      if (human === "p1") holdTurns(d);

      const aiAnswered = snapshotOf(d.send({ type: "aiStep" }));
      expect(debugOf(d).log.at(-1)).toEqual(expect.objectContaining({ type: "mulligan", playerId: ai, nonce: "a0" }));
      expect(aiAnswered.aiToAct, "the AI owes nothing more until the human answers").toBe(false);
      expect(aiAnswered.view.mulligan).toEqual({ youReady: false, opponentReady: true });
      expect(aiAnswered.view.pending, "the human's own picker, unchanged").toEqual(
        expect.objectContaining({ forYou: true, kind: "mulligan", choiceId }),
      );
      // R266: nothing is dealt until both answers are in.
      expect(handOf(aiAnswered)).toEqual(handOf(started));
      expect(aiAnswered.view.opponent.hand).toEqual(started.view.opponent.hand);

      const begun = snapshotOf(d.send({ type: "act", action: keep }));
      expect(begun.error).toBeNull();
      expect(begun.view.mulligan).toBeUndefined();
      expect(begun.view.turn).toBe(1);
      expect(begun.view.phase).toBe("main");
      expect(begun.view.active).toBe("p1");
      expect(begun.aiToAct, "turn 1 is p1's").toBe(ai === "p1");
    });

    it(`R265 seated ${human}: the human answers first and waits with its answer sealed, and the AI's answer starts the game`, { timeout: 60_000 }, () => {
      const ai = opponentOf(human);
      const seed = r265Seed(`r265-human-first-${human}`, human, humanAnswersFirst);
      const d = driver();
      const started = snapshotOf(
        d.send({
          type: "start",
          config: config({ seed, humanSeat: human, aiBanned: [...FIXTURE_BANNED_IDS] }),
        }),
      );
      if (human === "p1") holdTurns(d);
      const hand = handOf(started);
      const kept = hand.slice(1);
      const sealed = snapshotOf(d.send({ type: "act", action: { type: "mulligan", keep: kept } }));
      expect(sealed.error).toBeNull();
      expect(sealed.view.mulligan).toEqual({ youReady: true, opponentReady: false, kept });
      expect(sealed.view.pending).toEqual({ forYou: false, pendingFor: ai });
      expect(sealed.legal, "a seat that has answered can only concede").toEqual([{ type: "concede" }]);
      expect(sealed.aiToAct, "the AI still owes its own").toBe(true);
      expect(handOf(sealed), "R266: the hand is dealt only once both are in").toEqual(hand);

      const begun = snapshotOf(d.send({ type: "aiStep" }));
      expect(debugOf(d).log.at(-1)).toEqual(expect.objectContaining({ type: "mulligan", playerId: ai }));
      expect(begun.view.mulligan).toBeUndefined();
      expect(begun.view.turn).toBe(1);
      expect(handOf(begun)).not.toContain(hand[0]);
      for (const id of kept) expect(handOf(begun)).toContain(id);
    });
  }

  it("R265 R187 either order deals the same game, and each order's log folds to its own hash", { timeout: 60_000 }, () => {
    const human: PlayerId = "p2";
    const seed = "r265-either-order";
    const run = (humanFirst: boolean): { begun: PracticeSnapshot; debug: PracticeDebug } => {
      const d = driver();
      const started = snapshotOf(d.send({ type: "start", config: config({ seed, humanSeat: human }) }));
      const keep = keepAll(started);
      if (keep === null) throw new Error("the human's mulligan is open from the start");
      let begun: PracticeSnapshot;
      if (humanFirst) {
        d.send({ type: "act", action: keep });
        begun = snapshotOf(d.send({ type: "aiStep" }));
      } else {
        d.send({ type: "aiStep" });
        begun = snapshotOf(d.send({ type: "act", action: keep }));
      }
      return { begun, debug: debugOf(d) };
    };

    const aiFirst = run(false);
    const humanFirst = run(true);
    expect(aiFirst.debug.log.map((action) => action.playerId)).toEqual(["p1", "p2"]);
    expect(humanFirst.debug.log.map((action) => action.playerId)).toEqual(["p2", "p1"]);
    // The AI chose the same answer, and the seats resolved in seat order either way.
    expect(humanFirst.debug.log.find((action) => action.playerId === "p1")).toEqual(
      aiFirst.debug.log.find((action) => action.playerId === "p1"),
    );
    expect(humanFirst.begun.view.you).toEqual(aiFirst.begun.view.you);
    expect(humanFirst.begun.view.opponent).toEqual(aiFirst.begun.view.opponent);

    for (const { debug } of [aiFirst, humanFirst]) {
      const replayed = fold({
        seed: debug.seed,
        decks: debug.decks,
        log: debug.log,
        handicaps: debug.handicaps,
        ...(debug.dealt === undefined ? {} : { dealt: debug.dealt }),
      });
      expect(replayed.errors).toEqual([]);
      expect(hashState(replayed.state)).toBe(debug.hash);
    }
  });
});

// #1113: the AI's test-only pool

describe("the AI deck is dealt with aiBanned when set, and the live shadow ban when absent", () => {
  it("R5678004 a game started with aiBanned deals the AI that deck, from the frozen fixture pool's sets alone", () => {
    const seed = "aipool-empty";
    const human: PlayerId = "p2";
    const ai = opponentOf(human);
    const d = driver();
    const started = d.send({ type: "start", config: config({ seed, humanSeat: human, aiBanned: [] }) });
    expect(started.type).toBe("started");
    const handicap = AI_DIFFICULTY.easy;
    expect(debugOf(d).decks[seatIndex(ai)]).toEqual(
      buildAiDeck(createRng(`${seed}:ai-deck`), handicap.deckSize, { manaCap: handicap.manaCap, banned: [], gatedSets: [...FIXTURE_GATED_SETS] }),
    );
  });

  it("a game started without aiBanned deals the AI the live table's deck", () => {
    const seed = "aipool-live";
    const human: PlayerId = "p2";
    const ai = opponentOf(human);
    const d = driver();
    const started = d.send({ type: "start", config: config({ seed, humanSeat: human }) });
    expect(started.type).toBe("started");
    const handicap = AI_DIFFICULTY.easy;
    expect(debugOf(d).decks[seatIndex(ai)]).toEqual(
      buildAiDeck(createRng(`${seed}:ai-deck`), handicap.deckSize, { manaCap: handicap.manaCap }),
    );
  });
});

// R6372000: practice in a format

describe("R6372000 practice in a format", () => {
  /** Whether every card of `deck` is of a set `format` holds. */
  function inFormat(deck: readonly string[], format: "core" | "classic" | "meditative" | "stinkyscape"): boolean {
    const defs = registeredCatalog();
    const sets = formatSets(format) ?? [];
    return deck.every((id) => sets.some((set) => set === defs[id]?.set));
  }

  it("R6372000 a game in a format resumes to the same format and decks", { timeout: 120_000 }, () => {
    const seed = "r6372000-resume";
    const asked = config({ seed, humanSeat: "p1", format: "classic" });
    const saves = memorySaveStore();
    const d = driver({ ...ENV, saves });
    let last = snapshotOf(d.send({ type: "start", config: asked }));
    const rng = createRng(`${seed}:human`);
    for (let n = 0; n < 12 && last.view.result === null; n += 1) {
      const response = step(d, "p1", rng, last);
      if (response === null) break;
      last = snapshotOf(response);
    }
    expect(last.view.result, "the walk leaves the game in progress").toBeNull();
    const before = debugOf(d);
    expect(before.decks.every((deck) => inFormat(deck, "classic")), "both decks are dealt in the format").toBe(true);
    expect(saves.read()?.config.format).toBe("classic");

    const again = driver({ ...ENV, saves });
    const resumed = again.send({ type: "resume", config: asked });
    expect(resumed.type).toBe("started");
    const after = debugOf(again);
    expect(after.decks).toEqual(before.decks);
    expect(after.hash).toBe(before.hash);
    expect(after.log).toEqual(before.log);

    // The page remembers another pick: it is not this game, and nothing runs.
    for (const format of [undefined, "core", "random"] as const) {
      const other = driver({ ...ENV, saves });
      const refused = other.send({
        type: "resume",
        config: config({ seed, humanSeat: "p1", ...(format === undefined ? {} : { format }) }),
      });
      expect(refused.type, String(format)).toBe("failed");
    }
  });

  it("R6372000 a Random format resumes to the format its seed drew", { timeout: 120_000 }, () => {
    const seed = "r6372000-random";
    const asked = config({ seed, humanSeat: "p2", format: "random" });
    const saves = memorySaveStore();
    const d = driver({ ...ENV, saves });
    const first = snapshotOf(d.send({ type: "start", config: asked }));
    const before = debugOf(d);
    const drawn = (["core", "classic", "meditative", "stinkyscape"] as const).filter((format) =>
      before.decks.every((deck) => inFormat(deck, format)),
    );
    expect(drawn.length, "both decks are one format's").toBeGreaterThan(0);
    const again = driver({ ...ENV, saves });
    expect(again.send({ type: "resume", config: asked }).type).toBe("started");
    expect(debugOf(again).decks).toEqual(before.decks);
    expect(first.view.result).toBeNull();
  });

  it("R6372000 a kept game replays its format's decks, and a game kept before it still replays", { timeout: 120_000 }, () => {
    const saves = memorySaveStore();
    const d = driver({ ...ENV, saves });
    d.send({ type: "start", config: config({ seed: "r6372000-kept", humanSeat: "p2", format: "meditative" }) });
    const decks = debugOf(d).decks;
    expect(decks.every((deck) => inFormat(deck, "meditative"))).toBe(true);
    expect(snapshotOf(d.send({ type: "act", action: { type: "concede" } })).view.result).not.toBeNull();
    const kept = saves.readReplays();
    expect(kept.length).toBe(1);
    expect(kept[0]?.config.format).toBe("meditative");
    expect(kept[0]?.setup?.format).toBe("meditative");

    const reader = driver({ ...ENV, saves });
    const listing = reader.send({ type: "replays" });
    if (listing.type !== "replays") throw new Error(`expected replays, got ${listing.type}`);
    expect(listing.replays.map((replay) => replay.unavailable ?? null)).toEqual([null]);
    const page = reader.send({ type: "replay", game: 1, from: 0, count: 4 });
    expect(page.type).toBe("replay");

    // A game kept before formats carries neither field, reads All sets and still folds to its hash.
    const oldSaves = memorySaveStore();
    const olds = driver({ ...ENV, saves: oldSaves });
    olds.send({ type: "start", config: config({ seed: "r6372000-old", humanSeat: "p2" }) });
    olds.send({ type: "act", action: { type: "concede" } });
    const [old] = oldSaves.readReplays();
    expect(old?.config).not.toHaveProperty("format");
    expect(old?.setup).not.toHaveProperty("format");
    const oldReader = driver({ ...ENV, saves: memorySaveStore(null, JSON.parse(JSON.stringify(oldSaves.readReplays())) as typeof kept) });
    const oldListing = oldReader.send({ type: "replays" });
    if (oldListing.type !== "replays") throw new Error(`expected replays, got ${oldListing.type}`);
    expect(oldListing.replays.map((replay) => replay.unavailable ?? null)).toEqual([null]);
    expect(oldReader.send({ type: "replay", game: 1, from: 0, count: 4 }).type).toBe("replay");
  });

  it("R6372000 a free game without a format deals the decks it dealt", () => {
    const plain = driver();
    plain.send({ type: "start", config: config({ seed: "r6372000-plain", humanSeat: "p1" }) });
    const all = driver();
    all.send({ type: "start", config: config({ seed: "r6372000-plain", humanSeat: "p1", format: "all" }) });
    expect(debugOf(all).decks).toEqual(debugOf(plain).decks);
    expect(debugOf(all).hash).toBe(debugOf(plain).hash);
  });
});

// B38: a practice game replays exactly (R187)

const SEAT_BY_DIFFICULTY: Record<Difficulty, PlayerId> = { easy: "p2", medium: "p1", hard: "p2" };

describe("R187 B38 a practice game folds from (seed, decks, handicaps, log) to its own hash", () => {
  for (const difficulty of ["easy", "medium", "hard"] as const) {
    it(`R187 B38 a ${difficulty} game, human by the random policy and AI by decide, folds from debug() to debug().hash`, { timeout: 180_000 }, () => {
      const human = SEAT_BY_DIFFICULTY[difficulty];
      const ai = opponentOf(human);
      const seed = `r187-${difficulty}`;
      const d = driver();
      let last = snapshotOf(d.send({ type: "start", config: config({ seed, difficulty, humanSeat: human }) }));

      const rng = createRng(`${seed}:human`);
      for (let n = 0; n < WALK_CAP && last.view.result === null; n += 1) {
        const response = step(d, human, rng, last);
        if (response === null) break;
        last = snapshotOf(response);
        const request = d.exchanges.at(-1)?.request;
        if (request?.type === "act") expect(last.error, `the random policy's ${request.action.type} is legal`).toBeNull();
      }

      const debug = debugOf(d);
      expect(debug.seed).toBe(seed);
      expect(debug.difficulty).toBe(difficulty);
      expect(debug.humanSeat).toBe(human);
      expect(debug.handicaps[ai]).toEqual(AI_DIFFICULTY[difficulty]);
      expect(debug.decks[seatIndex(ai)]).toHaveLength(AI_DIFFICULTY[difficulty].deckSize);
      expect(debug.decks[seatIndex(human)]).toHaveLength(DECK_SIZE);

      // Every nonce says whose it was and is spent once.
      const aiActions = debug.log.filter((action) => action.playerId === ai);
      const humanActions = debug.log.filter((action) => action.playerId === human);
      expect(aiActions.length).toBeGreaterThan(0);
      expect(humanActions.length).toBeGreaterThan(0);
      for (const action of aiActions) expect(action.nonce).toMatch(/^a\d+$/);
      for (const action of humanActions) expect(action.nonce).toMatch(/^h\d+$/);
      expect(new Set(debug.log.map((action) => action.nonce)).size).toBe(debug.log.length);

      expect(hashState(stateOf(debug))).toBe(debug.hash);
      const replayed = fold({
        seed: debug.seed,
        decks: debug.decks,
        log: debug.log,
        handicaps: debug.handicaps,
        ...(debug.dealt === undefined ? {} : { dealt: debug.dealt }),
      });
      expect(replayed.errors).toEqual([]);
      expect(hashState(replayed.state)).toBe(debug.hash);
    });
  }

  it(`B38 the handicaps are part of the replay: a Hard game folded without them throws on its ${String(AI_DIFFICULTY.hard.deckSize)}-card deck`, { timeout: 60_000 }, () => {
    const human: PlayerId = "p1";
    const d = driver();
    const started = snapshotOf(
      d.send({ type: "start", config: config({ seed: "b38-no-handicaps", difficulty: "hard", humanSeat: human }) }),
    );
    const keep = keepAll(started);
    if (keep === null) throw new Error("the human's own mulligan is open from the start (R265)");
    let last = snapshotOf(d.send({ type: "act", action: keep }));
    for (let n = 0; n < 4 && last.aiToAct; n += 1) last = snapshotOf(d.send({ type: "aiStep" }));

    const debug = debugOf(d);
    expect(debug.decks[seatIndex("p2")]).toHaveLength(AI_DIFFICULTY.hard.deckSize);
    expect(() => fold({ seed: debug.seed, decks: debug.decks, log: debug.log })).toThrow();
    expect(
      hashState(
        fold({
          seed: debug.seed,
          decks: debug.decks,
          log: debug.log,
          handicaps: debug.handicaps,
          ...(debug.dealt === undefined ? {} : { dealt: debug.dealt }),
        }).state,
      ),
    ).toBe(debug.hash);
  });

  it("B38 two cores fed the same requests answer them identically", { timeout: 240_000 }, () => {
    const play = (): PracticeResponse[] => {
      const d = driver();
      let last = snapshotOf(d.send({ type: "start", config: config({ seed: "b38-twice", difficulty: "medium", humanSeat: "p1" }) }));
      const rng = createRng("b38-twice:human");
      for (let n = 0; n < 60 && last.view.result === null; n += 1) {
        const response = step(d, "p1", rng, last);
        if (response === null) break;
        last = snapshotOf(response);
      }
      return d.exchanges.map((exchange) => exchange.response);
    };

    const first = play();
    const second = play();
    expect(second).toEqual(first);
  });

  it("B38 `debug` answers `failed` when the core is not a dev core, and the game goes on", () => {
    const d = driver({ ...ENV, dev: false });
    expect(d.send({ type: "start", config: config({ seed: "b38-no-debug", humanSeat: "p1" }) }).type).toBe("started");

    const response = d.send({ type: "debug" });
    expect(response.type).toBe("failed");
    if (response.type === "failed") expect(response.message.length).toBeGreaterThan(0);
    expect(JSON.stringify(response)).not.toContain('"library"');

    // Refusing the dev channel is not refusing the game.
    expect(d.send({ type: "act", action: { type: "concede" } }).type).toBe("snapshot");
  });
});

// B39: the AI declines a draw at once (R188)

describe("B39 a draw offer is declined by the AI's next step", () => {
  it("R188 B39 the human's offerDraw makes aiToAct true, and the next aiStep answers answerDraw { accept: false }", { timeout: 120_000 }, () => {
    const human: PlayerId = "p1";
    const ai: PlayerId = "p2";
    const d = driver();
    let main = untilHumanMain(d, human, snapshotOf(d.send({ type: "start", config: config({ seed: "r188-offer", humanSeat: human }) })));

    // The first main phase that offers a draw (R36 blocks nothing yet).
    for (let turns = 0; !main.legal.some((action) => action.type === "offerDraw"); turns += 1) {
      if (turns > 10) throw new Error("offerDraw was never legal for the human");
      main = untilHumanMain(d, human, snapshotOf(d.send({ type: "act", action: { type: "endTurn" } })));
    }
    expect(main.aiToAct).toBe(false);

    const offered = snapshotOf(d.send({ type: "act", action: { type: "offerDraw" } }));
    expect(offered.error).toBeNull();
    expect(offered.aiToAct, "an unanswered offer is the AI's to answer").toBe(true);
    expect(offered.view.active).toBe(human);

    const answered = snapshotOf(d.send({ type: "aiStep" }));
    expect(answered.view.events.at(-1)).toEqual(expect.objectContaining({ type: "drawAnswered", accept: false }));
    expect(answered.view.result).toBeNull();
    expect(answered.aiToAct, "the AI answers once and does not loop").toBe(false);

    const logged = debugOf(d).log.at(-1);
    expect(logged).toEqual({ type: "answerDraw", accept: false, playerId: ai, nonce: expect.stringMatching(/^a\d+$/) });
  });

  it("R188 B39 with no offer on the table the AI owes nothing in the human's main phase, and an aiStep changes nothing", { timeout: 60_000 }, () => {
    const human: PlayerId = "p1";
    const d = driver();
    const main = untilHumanMain(d, human, snapshotOf(d.send({ type: "start", config: config({ seed: "r188-no-offer", humanSeat: human }) })));
    expect(main.aiToAct).toBe(false);
    const before = debugOf(d);

    const stepped = snapshotOf(d.send({ type: "aiStep" }));
    expect(stepped.aiToAct).toBe(false);
    const after = debugOf(d);
    expect(after.hash).toBe(before.hash);
    expect(after.log).toEqual(before.log);
    expect(after.log.some((action) => action.type === "answerDraw")).toBe(false);
  });
});

// R508: the human's last practice board (R417, Classic+ #29 Portal to the Past)

describe("R508 a practice game's last board", () => {
  /** Walked by the random policy until the field holds a card, then conceded. */
  function finishWithBoard(d: Driver, human: PlayerId, seed: string): PracticeSnapshot {
    const rng = createRng(`${seed}:walk`);
    let last = snapshotOf(d.send({ type: "start", config: config({ seed, humanSeat: human }) }));
    for (let n = 0; n < WALK_CAP && lastBoardFor(stateOf(debugOf(d)), human).length === 0; n += 1) {
      const next = step(d, human, rng, last);
      if (next === null) break;
      last = snapshotOf(next);
    }
    if (last.view.result !== null) return last;
    expect(last.lastBoard, "a game still running gives no board").toBeUndefined();
    return snapshotOf(d.send({ type: "act", action: { type: "concede" } }));
  }

  it("R508 a free game that ends gives the human's board as the human saw it, and the next one starts with it on the human's seat alone and folds with it", { timeout: 240_000 }, () => {
    const d = driver();
    const over = finishWithBoard(d, "p2", "r508-first");
    expect(over.view.result).not.toBeNull();
    const board = lastBoardFor(stateOf(debugOf(d)), "p2");
    expect(board.length, "the walk put a card on the field").toBeGreaterThan(0);
    expect(over.lastBoard).toEqual(board);

    const next = driver();
    const opened = snapshotOf(next.send({ type: "start", config: config({ seed: "r508-next", humanSeat: "p1", lastBoard: board }) }));
    const started = debugOf(next);
    expect(started.lastBoards).toEqual([board, []]);
    const frozen = stateOf(started).lastBoards;
    expect(frozen?.p1?.length).toBeGreaterThan(0);
    expect(frozen?.p2, "the AI's seat has no last board").toBeUndefined();

    untilHumanMain(next, "p1", opened);
    const after = debugOf(next);
    const { seed, decks, handicaps, log, lastBoards, dealt } = after;
    expect(
      hashState(
        fold({ seed, decks, handicaps, log, ...(lastBoards === undefined ? {} : { lastBoards }), ...(dealt === undefined ? {} : { dealt }) }).state,
      ),
    ).toBe(after.hash);
  });

  it("R508 a tutorial lesson neither takes the last board nor gives one", () => {
    const lesson = TUTORIAL_LESSONS[0];
    if (lesson === undefined) throw new Error("the tutorial has no lesson");
    const d = driver();
    const board = [{ defId: "core-008", radiant: false }];
    d.send({ type: "start", config: config({ seed: "r508-lesson", humanSeat: "p1", lesson: lesson.id, lastBoard: board }) });
    const started = debugOf(d);
    expect(started.lastBoards).toBeUndefined();
    expect(stateOf(started).lastBoards).toBeUndefined();
    const over = snapshotOf(d.send({ type: "act", action: { type: "concede" } }));
    expect(over.view.result).not.toBeNull();
    expect(over.lastBoard).toBeUndefined();
  });
});

// R3100000: the forecast is for the lesson's coach
describe("R3100000 a lesson's snapshot adds the engine's combat forecast", () => {
  it("R3100000 a lesson's every snapshot holds combatForecast(state, human)", () => {
    const lesson = TUTORIAL_LESSONS[0];
    if (lesson === undefined) throw new Error("the tutorial has no lesson");
    const d = driver();
    const human = lesson.humanSeat;
    const started = d.send({ type: "start", config: lessonStartConfig(lesson) });
    let last = snapshotOf(started);
    for (let n = 0; n < 12 && last.view.result === null; n += 1) {
      expect(last.forecast, `request ${String(n)}`).toEqual(combatForecast(stateOf(debugOf(d)), human));
      expect(Object.keys(last.forecast ?? {}).sort()).toEqual(["attacks", "lethal"]);
      last = snapshotOf(d.send(last.aiToAct ? { type: "aiStep" } : { type: "act", action: last.legal.find((each) => each.type === "endTurn") ?? last.legal[0] ?? { type: "concede" } }));
    }
  });

  it("R3477000 a free game's snapshot holds combatForecast(state, human) too", () => {
    const free = driver();
    let last = snapshotOf(free.send({ type: "start", config: config({ seed: "r3477000-free", humanSeat: "p1" }) }));
    for (let n = 0; n < 12 && last.view.result === null; n += 1) {
      expect(last.forecast, `request ${String(n)}`).toEqual(combatForecast(stateOf(debugOf(free)), "p1"));
      last = snapshotOf(free.send(last.aiToAct ? { type: "aiStep" } : { type: "act", action: last.legal.find((each) => each.type === "endTurn") ?? last.legal[0] ?? { type: "concede" } }));
    }
  });
});

// R1705005: the fixed deck plays under TUTORIAL_HUMAN

describe("R1705005 a lesson's fixed human deck is smaller than DECK_SIZE", () => {
  it("R1705005 a lesson seats the human under TUTORIAL_HUMAN", () => {
    for (const lesson of TUTORIAL_LESSONS) {
      const human = lesson.humanSeat;
      const d = driver();
      expect(d.send({ type: "start", config: lessonStartConfig(lesson) }).type, lesson.id).toBe("started");
      const debug = debugOf(d);
      // R2201001, R2434001: lessons 1–4 add their pool hold to both seats' handicaps.
      const hold = lesson.poolHold ? { poolHold: true } : {};
      expect(debug.handicaps, lesson.id).toEqual({ [opponentOf(human)]: { ...AI_TUTORIAL, ...hold }, [human]: { ...TUTORIAL_HUMAN, ...hold } });
      // R2533000: the opponent plays the tutorial handicap whole, its bar on.
      expect(debug.handicaps[opponentOf(human)]?.tutorialCardsOnly, lesson.id).toBe(true);
      expect(debug.decks[seatIndex(human)], lesson.id).toHaveLength(TUTORIAL_HUMAN.deckSize);
      // The handicap folds back to the same hash with it.
      const replayed = fold({ seed: debug.seed, decks: debug.decks, handicaps: debug.handicaps, log: debug.log });
      expect(hashState(replayed.state), lesson.id).toBe(debug.hash);
    }

    // A free game handicaps only the AI's seat, by the difficulty.
    const free = driver();
    free.send({ type: "start", config: config({ seed: "r1705005-free", humanSeat: "p1" }) });
    expect(debugOf(free).handicaps).toEqual({ p2: AI_DIFFICULTY.easy });
  });
});

// R433: the random deck is dealt, not built

/** The cards the human's own library list names (R310), the unknown ones aside. */
function listedCount(snapshot: PracticeSnapshot): number {
  return (snapshot.view.you.ownLibrary?.cards ?? []).reduce((sum, entry) => sum + entry.count, 0);
}

describe("R433 practice's fresh random deck lists only the cards the human has been shown", () => {
  it("R433 a free game on the random deck starts with the human's whole library unknown, and the AI's seat is not dealt", () => {
    const d = driver();
    const started = snapshotOf(d.send({ type: "start", config: config({ seed: "r433-random", humanSeat: "p2" }) }));
    const debug = debugOf(d);

    expect(debug.dealt).toEqual(["p2"]);
    expect(started.view.you.libraryCount).toBeGreaterThan(0);
    expect(started.view.you.ownLibrary).toEqual({ cards: [], unknown: started.view.you.libraryCount });
    // The AI's dealt deck reads as built: no view lists its own library to it (R185).
    expect(stateOf(debug).players.p1.library.every((card) => card.knownAs !== undefined)).toBe(true);
  });

  it("R433 a preset deck was built: listed in full, and the game carries no dealt seat", () => {
    const preset = PRACTICE_PRESETS[0];
    if (preset === undefined) throw new Error("there is no practice preset");
    const d = driver();
    const started = snapshotOf(
      d.send({ type: "start", config: config({ seed: "r433-preset", deck: { kind: "preset", id: preset.id } }) }),
    );

    expect(debugOf(d).dealt).toBeUndefined();
    expect(started.view.you.ownLibrary?.unknown).toBe(0);
    expect(listedCount(started)).toBe(started.view.you.libraryCount);
  });

  it("R433 a tutorial lesson plays its fixed decks, so nothing is dealt even with the random deck chosen", () => {
    const lesson = TUTORIAL_LESSONS[0];
    if (lesson === undefined) throw new Error("the tutorial has no lesson");
    const d = driver();
    const started = snapshotOf(
      d.send({ type: "start", config: config({ seed: "r433-lesson", humanSeat: "p1", lesson: lesson.id }) }),
    );

    expect(debugOf(d).dealt).toBeUndefined();
    expect(started.view.you.ownLibrary?.unknown).toBe(0);
  });

  it("R433, R187 a random-deck game folds to its own hash only with the dealt seat", { timeout: 120_000 }, () => {
    const human: PlayerId = "p1";
    const d = driver();
    let last = snapshotOf(d.send({ type: "start", config: config({ seed: "r433-fold", humanSeat: human }) }));
    const rng = createRng("r433-fold:walk");
    for (let n = 0; n < 20 && last.view.result === null; n += 1) {
      const next = step(d, human, rng, last);
      if (next === null) break;
      last = snapshotOf(next);
    }

    const debug = debugOf(d);
    expect(debug.dealt).toEqual([human]);
    const base = { seed: debug.seed, decks: debug.decks, log: debug.log, handicaps: debug.handicaps };
    const replayed = fold({ ...base, ...(debug.dealt === undefined ? {} : { dealt: debug.dealt }) });
    expect(replayed.errors).toEqual([]);
    expect(hashState(replayed.state)).toBe(debug.hash);
    // Folded as built, the replay is a different game: the human's library reads as shown.
    expect(hashState(fold(base).state)).not.toBe(debug.hash);
  });
});

describe("R1373 practice's Random deck with more cards from the newest set", () => {
  /** How many of `deck`'s cards are of the newest set (R1371). */
  function ofNewest(deck: readonly string[]): number {
    const defs = registeredCatalog();
    return deck.filter((id) => defs[id]?.set === newestShippedSet()).length;
  }

  it("R1373 the worker leans the human's random deck on the newest set, and never the AI's", () => {
    for (const humanSeat of ["p1", "p2"] as const) {
      const seed = `r1373-lean:${humanSeat}`;
      const plain = driver();
      plain.send({ type: "start", config: config({ seed, humanSeat }) });
      const plainDecks = debugOf(plain).decks;

      const leaning = driver();
      leaning.send({ type: "start", config: config({ seed, humanSeat, deck: { kind: "random", leanNewest: true } }) });
      const debug = debugOf(leaning);
      const human = seatIndex(humanSeat);
      const ai = seatIndex(opponentOf(humanSeat));

      // The deck builder's own deal with the lean (R1370), from the same stream.
      expect(debug.decks[human]).toEqual(
        buildAiDeck(createRng(`${seed}:human-deck`), DECK_SIZE, {
          banned: [],
          gatedSets: [],
          primed: true,
          leanSet: newestShippedSet(),
        }),
      );
      expect(ofNewest(debug.decks[human])).toBeGreaterThanOrEqual(Math.ceil(DECK_SIZE * AI_DECK.leanMinShare));
      expect(debug.decks[human]).not.toEqual(plainDecks[human]);
      // The AI deals its own deck, and the dealt seat is still the human's (R433).
      expect(debug.decks[ai]).toEqual(plainDecks[ai]);
      expect(debug.dealt).toEqual([humanSeat]);
    }
  });

  it("R924000 the worker leans the human's random deck on the set picked, and newest is R1373's lean exactly", () => {
    const seed = "r924000-pick";
    const classic = driver();
    classic.send({ type: "start", config: config({ seed, humanSeat: "p1", deck: { kind: "random", leanSet: "Classic" } }) });
    const human = seatIndex("p1");
    const picked = debugOf(classic).decks[human];
    expect(picked).toEqual(
      buildAiDeck(createRng(`${seed}:human-deck`), DECK_SIZE, {
        banned: [],
        gatedSets: [],
        primed: true,
        leanSet: "Classic",
      }),
    );
    const defs = registeredCatalog();
    expect(picked.filter((id) => defs[id]?.set === "Classic").length).toBeGreaterThanOrEqual(
      Math.ceil(DECK_SIZE * AI_DECK.leanMinShare),
    );

    // A game kept before the picker (R668, R768) carries `leanNewest`, and deals what "newest" deals.
    const newest = driver();
    newest.send({ type: "start", config: config({ seed, deck: { kind: "random", leanSet: "newest" } }) });
    const kept = driver();
    kept.send({ type: "start", config: config({ seed, deck: { kind: "random", leanNewest: true } }) });
    expect(debugOf(newest).decks).toEqual(debugOf(kept).decks);
  });

  it("R1373 the switch off, or on a preset, changes nothing", () => {
    const preset = PRACTICE_PRESETS[0];
    if (preset === undefined) throw new Error("there is no practice preset");
    const off = driver();
    off.send({ type: "start", config: config({ seed: "r1373-off", deck: { kind: "random", leanNewest: false } }) });
    const plain = driver();
    plain.send({ type: "start", config: config({ seed: "r1373-off" }) });
    expect(debugOf(off).decks).toEqual(debugOf(plain).decks);

    const onPreset = driver();
    onPreset.send({ type: "start", config: config({ seed: "r1373-preset", deck: { kind: "preset", id: preset.id } }) });
    expect(debugOf(onPreset).decks[seatIndex("p2")]).toEqual([...preset.cards]);
  });
});

describe("R668 the practice save and resume", () => {
  /** A game walked `steps` requests in. */
  function walked(saves: PracticeSaveStore, seed: string, steps: number): { d: Driver; last: PracticeSnapshot } {
    const human: PlayerId = "p1";
    const d = driver({ ...ENV, saves });
    let last = snapshotOf(d.send({ type: "start", config: config({ seed, humanSeat: human }) }));
    const rng = createRng(`${seed}:human`);
    for (let n = 0; n < steps && last.view.result === null; n += 1) {
      const response = step(d, human, rng, last);
      if (response === null) break;
      last = snapshotOf(response);
    }
    return { d, last };
  }

  it("R668 a new core folds the saved log back to the same state, snapshot and AI stream", { timeout: 120_000 }, () => {
    const saves = memorySaveStore();
    const { d, last } = walked(saves, "r658-fold", 16);
    expect(last.view.result, "the walk leaves the game in progress").toBeNull();
    const before = debugOf(d);
    const save = saves.read();
    expect(save).not.toBeNull();
    expect(save?.catalog).toBe(CATALOG_VERSION);
    expect(save?.log).toEqual(before.log);
    expect(save?.hash).toBe(before.hash);

    // The reload: a fresh core on the same store.
    const again = driver({ ...ENV, saves });
    const resumed = again.send({ type: "resume", config: config({ seed: "r658-fold", humanSeat: "p1" }) });
    expect(resumed.type).toBe("started");
    if (resumed.type !== "started") return;
    expect(Object.keys(resumed).sort()).toEqual(["aiSeat", "defs", "id", "snapshot", "type"]);
    expectRule7(again, resumed, "p1", "p2");
    expect(resumed.snapshot).toEqual(last);
    const after = debugOf(again);
    expect(after.hash).toBe(before.hash);
    expect(after.log).toEqual(before.log);
    // The same game a replay folds (R187).
    expect(hashState(fold({ seed: after.seed, decks: after.decks, handicaps: after.handicaps, log: after.log, ...(after.dealt === undefined ? {} : { dealt: after.dealt }) }).state)).toBe(before.hash);

    // The AI's stream picks up at its cursor.
    const rngA = createRng("r658-next");
    const rngB = createRng("r658-next");
    let a = last;
    let b = resumed.snapshot;
    for (let n = 0; n < 20 && a.view.result === null; n += 1) {
      const ra = step(d, "p1", rngA, a);
      const rb = step(again, "p1", rngB, b);
      if (ra === null || rb === null) break;
      a = snapshotOf(ra);
      b = snapshotOf(rb);
      // R768000: each core keeps its ended game in the shared store, under its own number.
      const { replay: keptB, ...playedB } = b;
      const { replay: keptA, ...playedA } = a;
      expect(playedB).toEqual(playedA);
      expect(keptB?.steps).toBe(keptA?.steps);
    }
    expect(debugOf(again).hash).toBe(debugOf(d).hash);
  });

  it("R668 a resume of a game the store does not hold, of another game, or from another catalog fails and changes nothing", () => {
    const empty = driver({ ...ENV, saves: memorySaveStore() });
    expect(empty.send({ type: "resume", config: config() }).type).toBe("failed");
    expect(driver({ ...ENV }).send({ type: "resume", config: config() }).type, "no store at all").toBe("failed");

    const saves = memorySaveStore();
    walked(saves, "r658-other", 6);
    const kept = saves.read();
    expect(kept).not.toBeNull();
    if (kept === null) return;
    const other = driver({ ...ENV, saves });
    expect(other.send({ type: "resume", config: config({ seed: "not-this-one", humanSeat: "p1" }) }).type).toBe("failed");
    expect(other.send({ type: "resume", config: config({ seed: "r658-other", humanSeat: "p2" }) }).type).toBe("failed");
    // A resume that fails leaves no game running.
    expect(other.send({ type: "aiStep" }).type).toBe("failed");

    const stale = driver({ ...ENV, saves: memorySaveStore({ ...kept, catalog: "v0.0.0-not-this" }) });
    expect(stale.send({ type: "resume", config: config({ seed: "r658-other", humanSeat: "p1" }) }).type).toBe("failed");
    const tampered = driver({ ...ENV, saves: memorySaveStore({ ...kept, hash: "00000000" }) });
    expect(tampered.send({ type: "resume", config: config({ seed: "r658-other", humanSeat: "p1" }) }).type).toBe("failed");
    const forged = driver({ ...ENV, saves: memorySaveStore({ ...kept, log: [...kept.log, { type: "endTurn", playerId: "p2", nonce: "a999" } as Action] }) });
    expect(forged.send({ type: "resume", config: config({ seed: "r658-other", humanSeat: "p1" }) }).type).toBe("failed");
  });

  /** The page may forget the game only on a failure marked `refused`. */
  function expectFailed(response: PracticeResponse, refused: boolean, why: string): void {
    expect(response.type, why).toBe("failed");
    expect(response.type === "failed" && response.refused === true, why).toBe(refused);
  }

  it("R8807000 a save the machine refuses is marked refused", () => {
    const saves = memorySaveStore();
    walked(saves, "r8807000-refused", 6);
    const kept = saves.read();
    if (kept === null) throw new Error("the walk kept no game");
    const asked = config({ seed: "r8807000-refused", humanSeat: "p1" });
    const resume = (held?: PracticeSaveStore, over: PracticeStartConfig = asked): PracticeResponse =>
      driver(held === undefined ? { ...ENV } : { ...ENV, saves: held }).send({ type: "resume", config: over });

    expect(resume(saves).type, "the save itself is good").toBe("started");
    expectFailed(resume(memorySaveStore()), true, "no save");
    expectFailed(resume(), true, "no store at all");
    expectFailed(resume(saves, config({ seed: "not-this-one", humanSeat: "p1" })), true, "another game");
    expectFailed(resume(memorySaveStore({ ...kept, catalog: "v0.0.0-not-this" })), true, "another catalog");
    expectFailed(resume(memorySaveStore({ ...kept, hash: "00000000" })), true, "a hash it misses");
    const forged = [...kept.log, { type: "endTurn", playerId: "p2", nonce: "a999" } as Action];
    expectFailed(resume(memorySaveStore({ ...kept, log: forged })), true, "a log that does not fold");
  });

  it("R8807000 a save this build cannot parse is marked refused, and an engine panic is not", () => {
    const saves = memorySaveStore();
    walked(saves, "r8807000-parse", 4);
    const kept = saves.read();
    if (kept === null) throw new Error("the walk kept no game");
    const asked = config({ seed: "r8807000-parse", humanSeat: "p1" });

    const unknown = [{ type: "noSuchAction", playerId: "p1", nonce: "h0" } as unknown as Action];
    const unparsed = driver({ ...ENV, saves: memorySaveStore({ ...kept, log: unknown }) }).send({ type: "resume", config: asked });
    expectFailed(unparsed, true, "an action of no known shape");
    // The boundary's parse threw: this is not the machine's own refusal.
    expect(unparsed.type === "failed" ? unparsed.message : "").toContain("noSuchAction");

    // The boundary's wrapping of a WebAssembly trap, thrown while the call is built.
    const trapped = {
      ...kept,
      get config(): typeof kept.config {
        throw new Error("the engine panicked", { cause: new WebAssembly.RuntimeError("unreachable") });
      },
    };
    expectFailed(driver({ ...ENV, saves: memorySaveStore(trapped) }).send({ type: "resume", config: asked }), false, "a panic");
  });

  it("R8807000 a free resume on a store that could not be read fails unmarked", () => {
    const unreadable = (held: PracticeSaveStore): PracticeSaveStore => ({ ...held, unread: () => true });
    const asked = config({ seed: "r8807000-unread", humanSeat: "p1" });
    const empty = driver({ ...ENV, saves: unreadable(memorySaveStore()) });
    expectFailed(empty.send({ type: "resume", config: asked }), false, "the slot was never read");
    // No game is running after it.
    expectFailed(empty.send({ type: "aiStep" }), false, "no game");

    // What this worker itself wrote is still there to resume.
    const saves = memorySaveStore();
    walked(saves, "r8807000-unread", 4);
    expect(driver({ ...ENV, saves: unreadable(saves) }).send({ type: "resume", config: asked }).type).toBe("started");

    // A fight's resume still gets the machine's own answer.
    const fight = driver({ ...ENV, saves: unreadable(memorySaveStore()) }).send({
      type: "resume",
      config: { ...asked, run: RUN_SETUP },
    });
    expectFailed(fight, true, "a run fight");
    expect(fight.type === "failed" ? fight.message : "").toBe("no practice game is saved on this device");
  });

  it("R668 a lesson is never kept, and a finished game clears the save", () => {
    const saves = memorySaveStore();
    walked(saves, "r658-clear", 4);
    expect(saves.read()).not.toBeNull();

    const lesson = TUTORIAL_LESSONS[0];
    expect(lesson).toBeDefined();
    const d = driver({ ...ENV, saves });
    d.send({ type: "start", config: config({ seed: "r658-lesson", humanSeat: "p1", lesson: lesson?.id ?? "" }) });
    expect(saves.read(), "a lesson's deal forgets the free game").toBeNull();

    const free = driver({ ...ENV, saves });
    free.send({ type: "start", config: config({ seed: "r658-concede", humanSeat: "p1" }) });
    expect(saves.read()).not.toBeNull();
    const over = snapshotOf(free.send({ type: "act", action: { type: "concede" } }));
    expect(over.view.result).not.toBeNull();
    expect(saves.read()).toBeNull();
  });
});

describe("R923000 a practice sandbox game", () => {
  const sandboxConfig = (seed: string, over: Partial<PracticeStartConfig> = {}): PracticeStartConfig =>
    config({ seed, humanSeat: "p1", sandbox: true, ...over });

  /** A card a spawn may name: Speciesist, a Core Unit. */
  function speciesistId(): string {
    const speciesist = Object.values(registeredCatalog()).find((def) => def.name === "Speciesist");
    if (speciesist === undefined) throw new Error("the catalog has no Speciesist");
    return speciesist.id;
  }

  it("R923000 R923001 R923002 the human's tools wait on the mulligan, then are logged as h<n>, never listed, and the game folds only with the flag", { timeout: 120_000 }, () => {
    const d = driver();
    const opened = snapshotOf(d.send({ type: "start", config: sandboxConfig("r923-tools") }));
    expect(debugOf(d).sandbox).toBe(true);

    const early: ActionBody = { type: "sandbox", op: { kind: "setHero", player: "p2", health: 7 } };
    const waiting = snapshotOf(d.send({ type: "act", action: early }));
    expect(waiting.error, "a tool waits on the mulligan").toBe(engineRefusal(stateOf(debugOf(d)), early, "p1"));
    expect(debugOf(d).log.some((action) => action.type === "sandbox")).toBe(false);

    const main = untilHumanMain(d, "p1", opened);
    const before = debugOf(d).log.length;
    const set = snapshotOf(d.send({ type: "act", action: early }));
    expect(set.error).toBeNull();
    expect(set.view.opponent.hero.health).toBe(7);

    const lane = main.view.opponent.units.findIndex((slot) => slot === null) + 1;
    expect(lane, "the AI's unit row has an open lane").toBeGreaterThan(0);
    const spawned = snapshotOf(
      d.send({ type: "act", action: { type: "sandbox", op: { kind: "spawn", player: "p2", defId: speciesistId(), to: { zone: "field", row: "units", lane } } } }),
    );
    expect(spawned.error).toBeNull();
    expect(spawned.view.opponent.units[lane - 1]?.defId).toBe(speciesistId());
    expect(spawned.legal.some((action) => action.type === "sandbox"), "legalActions never lists a tool").toBe(false);

    const after = debugOf(d);
    const tools = after.log.slice(before);
    expect(tools.map((action) => [action.type, action.playerId])).toEqual([
      ["sandbox", "p1"],
      ["sandbox", "p1"],
    ]);
    expect(tools.every((action) => action.nonce.startsWith("h"))).toBe(true);

    const { seed, decks, handicaps, log, dealt } = after;
    const setup = { seed, decks, handicaps, log, ...(dealt === undefined ? {} : { dealt }) };
    expect(hashState(fold({ ...setup, sandbox: true }).state)).toBe(after.hash);
    expect(fold(setup).errors.length, "folded as no sandbox, the log's tools are refused").toBeGreaterThan(0);
  });

  it("R1563006 the machine sets KY's Competition's window as a timer the driver relays in ms, and its firing answers Stop for the human", { timeout: 120_000 }, () => {
    const d = driver();
    const opened = snapshotOf(d.send({ type: "start", config: sandboxConfig("r1563006-ky") }));
    untilHumanMain(d, "p1", opened);
    expect(snapshotOf(d.send({ type: "act", action: { type: "sandbox", op: { kind: "setMana", player: "p1", current: 10, max: 10 } } })).error).toBeNull();
    const last = snapshotOf(d.send({ type: "act", action: { type: "sandbox", op: { kind: "spawn", player: "p1", defId: "meditativeplus-020", to: { zone: "hand" } } } }));
    expect(last.error).toBeNull();
    const card = stateOf(debugOf(d)).players.p1.hand.find((held) => held.defId === "meditativeplus-020");
    const play = last.legal.find((action) => action.type === "play" && action.instanceId === card?.id);
    if (play === undefined) throw new Error("the human cannot cast KY's Competition");

    const cast = d.send({ type: "act", action: play });
    if (cast.type !== "snapshot") throw new Error(`expected a snapshot, got ${JSON.stringify(cast).slice(0, 300)}`);
    // The machine's window, relayed as a delay (the frozen clock reads 0).
    expect(cast.timers).toEqual([{ command: "set", key: { kind: "sequence" }, timer: expect.any(Number) as number, inMs: KY_COMPETITION_SECONDS * 1000 }]);
    expect(cast.snapshot.view.pending?.forYou && cast.snapshot.view.pending.streak).toBe(0);

    const timer = cast.timers?.[0];
    if (timer === undefined) throw new Error("no timer");
    const fired = d.send({ type: "timerFired", key: timer.key, timer: timer.timer });
    if (fired.type !== "snapshot") throw new Error(`expected a snapshot, got ${JSON.stringify(fired).slice(0, 300)}`);
    expect(fired.snapshot.view.pending, "the sequence ended").toBeNull();
    const logged = debugOf(d).log.at(-1);
    expect([logged?.type, logged?.playerId, logged?.nonce.startsWith("h")]).toEqual(["answer", "p1", true]);
    expect(JSON.stringify(logged)).toContain("none");
    // A timer that is not the machine's current one does nothing.
    const answered = debugOf(d).log.length;
    expect(d.send({ type: "timerFired", key: timer.key, timer: timer.timer }).type).toBe("snapshot");
    expect(debugOf(d).log.length).toBe(answered);
  });

  it("R923000 the AI never takes a tool: its steps in a sandbox game log none", { timeout: 120_000 }, () => {
    const d = driver();
    let last = snapshotOf(d.send({ type: "start", config: sandboxConfig("r923-ai") }));
    const rng = createRng("r923-ai:human");
    for (let n = 0; n < 60 && last.view.result === null; n += 1) {
      const response = step(d, "p1", rng, last);
      if (response === null) break;
      last = snapshotOf(response);
    }
    const log = debugOf(d).log;
    expect(log.some((action) => action.playerId === "p2"), "the AI acted").toBe(true);
    expect(log.some((action) => action.type === "sandbox")).toBe(false);
  });

  it("R923000 a game that is not a sandbox refuses every tool with the engine's reason, and the log never moves", { timeout: 60_000 }, () => {
    const d = driver();
    untilHumanMain(d, "p1", snapshotOf(d.send({ type: "start", config: config({ seed: "r923-plain", humanSeat: "p1" }) })));
    const before = debugOf(d);
    expect(before.sandbox).toBeUndefined();
    const tool: ActionBody = { type: "sandbox", op: { kind: "draw", player: "p1", count: 1 } };
    const refused = snapshotOf(d.send({ type: "act", action: tool }));
    expect(refused.error).toBe(engineRefusal(stateOf(before), tool, "p1"));
    expect(refused.error).not.toBeNull();
    expect(debugOf(d).log).toEqual(before.log);
  });

  it("R923000 R668 a sandbox game resumes as a sandbox, and only for a page that remembers a sandbox", { timeout: 120_000 }, () => {
    const saves = memorySaveStore();
    const d = driver({ ...ENV, saves });
    untilHumanMain(d, "p1", snapshotOf(d.send({ type: "start", config: sandboxConfig("r923-resume") })));
    d.send({ type: "act", action: { type: "sandbox", op: { kind: "setMana", player: "p1", current: 9, max: 9 } } });
    const before = debugOf(d);

    const plain = driver({ ...ENV, saves });
    expect(plain.send({ type: "resume", config: config({ seed: "r923-resume", humanSeat: "p1" }) }).type, "the page remembers no sandbox").toBe("failed");
    const again = driver({ ...ENV, saves });
    const resumed = again.send({ type: "resume", config: sandboxConfig("r923-resume") });
    expect(resumed.type).toBe("started");
    expect(debugOf(again).hash).toBe(before.hash);
    expect(debugOf(again).sandbox).toBe(true);
  });

  it("R923000 R508 a sandbox game brings no last board and leaves none", { timeout: 60_000 }, () => {
    const d = driver();
    d.send({ type: "start", config: sandboxConfig("r923-board", { lastBoard: [{ defId: speciesistId(), radiant: false }] }) });
    expect(debugOf(d).lastBoards).toBeUndefined();
    const over = snapshotOf(d.send({ type: "act", action: { type: "concede" } }));
    expect(over.view.result).not.toBeNull();
    expect(over.lastBoard).toBeUndefined();
  });
});
