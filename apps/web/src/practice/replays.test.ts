// R768, #509: no response holds the log, the seed, a deck or a card the human's view lacked at that step
// (rule 7), and every game the worker cannot vouch for is listed unavailable and refused.

import { afterEach, describe, expect, it } from "vitest";

import patchesJson from "../../../../crates/cards/patches/patches.json";
import { REPLAY_PAGE_STEPS, carriedVersions, createRng, fold, hashState, subsystems, viewFor } from "@jackioh/engine";
import type { GameState, ReplayStep } from "@jackioh/engine";
import { AI_GATE_BUDGET } from "@jackioh/ai";
import type { PlayerId } from "@jackioh/shared";

import type { PracticeDriverEnv } from "./driver.ts";
import { PRACTICE_REPLAYS_CACHED } from "./config.ts";
import { practiceConstants } from "../wasm/index.ts";
import { createPracticeHost } from "./host.ts";
import type { PracticeHost } from "./host.ts";
import type {
  PracticeDebug,
  PracticeReplayListing,
  PracticeRequestBody,
  PracticeResponse,
  PracticeSnapshot,
  PracticeStartConfig,
} from "./protocol.ts";
import { indexedDbSaveStore, memorySaveStore, type PracticeReplay, type PracticeSaveStore } from "./saveStore.ts";
import { TUTORIAL_LESSONS } from "../tutorial/lessons.ts";
import { fakeIndexedDb } from "../test/fakeIndexedDb.ts";
import { snapshotOf, withoutTrail } from "../test/fixtures.ts";

const ENV: PracticeDriverEnv = { now: () => 0, dev: true, budget: AI_GATE_BUDGET };
const HUMAN: PlayerId = "p2";
const AI: PlayerId = "p1";

const hosts: PracticeHost[] = [];

afterEach(() => {
  for (const host of hosts.splice(0)) host.dispose();
});

function hostOn(saves: PracticeSaveStore, env: Partial<PracticeDriverEnv> = {}): PracticeHost {
  const host = createPracticeHost({ forceInThread: true, env: { ...ENV, ...env, saves } });
  hosts.push(host);
  return host;
}

function config(seed: string, over: Partial<PracticeStartConfig> = {}): PracticeStartConfig {
  return { seed, difficulty: "easy", humanSeat: HUMAN, deck: { kind: "random" }, ...over };
}

async function debug(host: PracticeHost): Promise<PracticeDebug> {
  const response = await host.request({ type: "debug" });
  if (response.type !== "debug") throw new Error(`expected debug, got ${JSON.stringify(response).slice(0, 400)}`);
  return response.debug;
}

async function listed(host: PracticeHost): Promise<PracticeReplayListing[]> {
  const response = await host.request({ type: "replays" });
  if (response.type !== "replays") throw new Error(`expected replays, got ${JSON.stringify(response).slice(0, 400)}`);
  return response.replays;
}

type Page = Extract<PracticeResponse, { type: "replay" }>;

async function page(host: PracticeHost, game: number, from: number, count: number): Promise<Page> {
  const response = await host.request({ type: "replay", game, from, count });
  if (response.type !== "replay") throw new Error(`expected replay, got ${JSON.stringify(response).slice(0, 400)}`);
  return response;
}

async function allSteps(host: PracticeHost, game: number): Promise<{ steps: ReplayStep[]; total: number; wire: string[] }> {
  const steps: ReplayStep[] = [];
  const wire: string[] = [];
  let total = Infinity;
  while (steps.length < total) {
    const next = await page(host, game, steps.length, REPLAY_PAGE_STEPS);
    expect(Object.keys(next).sort()).toEqual(["from", "game", "id", "steps", "total", "type"]);
    expect(next.from).toBe(steps.length);
    expect(next.steps.length, "a page is never empty").toBeGreaterThan(0);
    steps.push(...next.steps);
    total = next.total;
    wire.push(JSON.stringify(next));
  }
  return { steps, total, wire };
}

async function failed(host: PracticeHost, body: PracticeRequestBody): Promise<string> {
  const response = await host.request(body);
  if (response.type !== "failed") throw new Error(`expected a refusal, got ${JSON.stringify(response).slice(0, 400)}`);
  return response.message;
}

async function concededGame(host: PracticeHost, seed: string, over: Partial<PracticeStartConfig> = {}): Promise<void> {
  await host.request({ type: "start", config: config(seed, over) });
  const done = snapshotOf(await host.request({ type: "act", action: { type: "concede" } }));
  expect(done.view.result).not.toBeNull();
}

describe("R768 practice replays", () => {
  it(
    "R768 a finished free game is listed, and each step of its replay is viewFor of a fresh fold of that many accepted actions",
    { timeout: 120_000 },
    async () => {
      const seed = "r768-practice-walk";
      const portraits = { p1: "gary", p2: "timmy" } as const;
      const host = hostOn(memorySaveStore());
      let last = snapshotOf(await host.request({ type: "start", config: config(seed, { portraits }) }));
      const live = [last];
      const rng = createRng(`${seed}:human`);
      for (let n = 0; n < 40 && last.view.result === null; n += 1) {
        const { state } = await debug(host);
        let response: PracticeResponse;
        if (last.aiToAct) response = await host.request({ type: "aiStep" });
        else {
          const body = subsystems.chooseAction(state as GameState, HUMAN, rng);
          if (body === null) break;
          response = await host.request({ type: "act", action: body });
        }
        last = snapshotOf(response);
        if ((await debug(host)).log.length === live.length) live.push(last);
      }
      // The shipping AI may win inside the walk, so the human concedes only a game still in progress.
      if (last.view.result === null) {
        last = snapshotOf(await host.request({ type: "act", action: { type: "concede" } }));
        live.push(last);
      }
      const winner = last.view.result?.winner;
      const result = winner === "draw" ? "draw" : winner === HUMAN ? "win" : "loss";

      const setup = await debug(host);
      const log = setup.log;
      expect(log.length).toBe(live.length - 1);
      expect(log.length).toBeGreaterThan(REPLAY_PAGE_STEPS);

      const replays = await listed(host);
      expect(replays).toEqual([{ game: 1, endedAt: 0, result, turns: last.view.turn, steps: live.length, portraits }]);
      expect(Object.keys(replays[0] ?? {}).sort()).toEqual(["endedAt", "game", "portraits", "result", "steps", "turns"]);

      const { steps, total, wire } = await allSteps(host, 1);
      expect(total).toBe(live.length);
      expect(steps).toHaveLength(live.length);
      steps.forEach((step, k) => {
        expect(step.step).toBe(k);
        const folded = fold({
          seed: setup.seed,
          decks: setup.decks,
          handicaps: setup.handicaps,
          ...(setup.dealt === undefined ? {} : { dealt: setup.dealt }),
          ...(setup.lastBoards === undefined ? {} : { lastBoards: setup.lastBoards }),
          log: log.slice(0, k),
        });
        expect(folded.errors).toEqual([]);
        expect(withoutTrail(step.view), `step ${String(k)} is viewFor of a fresh fold`).toEqual(viewFor(folded.state, HUMAN));
        expect(step.view, `step ${String(k)} is what the human was shown`).toEqual((live[k] as PracticeSnapshot).view);
        expect(step.turn).toBe(step.view.turn);

        const shown = JSON.stringify(live[k]);
        const sent = JSON.stringify(step);
        const side = folded.state.players[AI];
        for (const card of [...side.hand, ...side.library]) {
          const id = JSON.stringify(card.id);
          if (shown.includes(id)) continue;
          expect(sent.includes(id), `the AI's hidden card ${id} is in step ${String(k)}`).toBe(false);
        }
      });

      const sent = [JSON.stringify(replays), ...wire, JSON.stringify(await host.request({ type: "replays" }))];
      for (const text of sent) {
        for (const forbidden of [seed, '"nonce"', '"log"', '"decks"', '"handicaps"']) {
          expect(text.includes(forbidden), `${forbidden} is in a replay response`).toBe(false);
        }
      }
    },
  );

  it("R768 both requests are refused while a game is in progress, and a lesson leaves nothing to replay", async () => {
    const saves = memorySaveStore();
    const host = hostOn(saves);
    expect(await listed(host), "no game yet, nothing kept").toEqual([]);

    await host.request({ type: "start", config: config("r768-refuse") });
    expect(await failed(host, { type: "replays" })).toContain("in progress");
    expect(await failed(host, { type: "replay", game: 1, from: 0, count: 16 })).toContain("in progress");

    const lesson = TUTORIAL_LESSONS[0];
    if (lesson === undefined) throw new Error("no tutorial lesson");
    await host.request({ type: "start", config: config("r768-lesson", { lesson: lesson.id }) });
    const done = snapshotOf(await host.request({ type: "act", action: { type: "concede" } }));
    expect(done.view.result).not.toBeNull();
    expect(await listed(host)).toEqual([]);
    expect(saves.readReplays()).toEqual([]);
    expect(await failed(host, { type: "replay", game: 1, from: 0, count: 16 })).toContain("no finished practice game 1");
  });

  it(
    "R768 only the last PRACTICE_REPLAYS_KEPT finished games are kept, and a fresh worker on the same store lists and replays them",
    { timeout: 120_000 },
    async () => {
      const saves = memorySaveStore();
      const host = hostOn(saves, { now: () => 5_000 });
      for (let n = 1; n <= practiceConstants().PRACTICE_REPLAYS_KEPT + 1; n += 1) await concededGame(host, `r768-keep-${String(n)}`);

      const expected = Array.from({ length: practiceConstants().PRACTICE_REPLAYS_KEPT }, (_, k) => practiceConstants().PRACTICE_REPLAYS_KEPT + 1 - k);
      const replays = await listed(host);
      expect(replays.map((replay) => replay.game)).toEqual(expected);
      for (const replay of replays) {
        expect(replay.endedAt).toBe(5_000);
        expect(replay.result).toBe("loss");
        expect(replay.unavailable).toBeUndefined();
        expect(replay.portraits).toEqual({ p1: "vanilla", p2: "vanilla" });
      }
      expect(await failed(host, { type: "replay", game: 1, from: 0, count: 16 })).toContain("no finished practice game 1");

      const reloaded = hostOn(saves, { now: () => 5_000 });
      expect(await listed(reloaded)).toEqual(replays);
      const newest = replays[0] as PracticeReplayListing;
      const { steps, total } = await allSteps(reloaded, newest.game);
      expect(total).toBe(newest.steps);
      expect(steps.map((step) => step.step)).toEqual(Array.from({ length: newest.steps }, (_, k) => k));
    },
  );

  it("R768 a kept game from another catalog version is listed unavailable without a fold, one that no longer folds to its hash once it has been opened, and both are refused", async () => {
    const source = memorySaveStore();
    await concededGame(hostOn(source), "r768-unavailable");
    const [kept] = source.readReplays();
    if (kept === undefined) throw new Error("the conceded game was not kept");

    const copy = (game: number, over: Partial<PracticeReplay>): PracticeReplay => ({
      ...structuredClone(kept),
      ...over,
      summary: { ...kept.summary, game },
    });
    const saves = memorySaveStore(null, [copy(1, { catalog: "v0.0.0-earlier" }), copy(2, { hash: "00000000" }), copy(3, {})]);
    const host = hostOn(saves);

    // The list folds nothing (#650): game 2's hash is checked only when opened.
    expect((await listed(host)).map((replay) => [replay.game, replay.unavailable])).toEqual([
      [3, undefined],
      [2, undefined],
      [1, "earlier_patch"],
    ]);
    expect(await failed(host, { type: "replay", game: 1, from: 0, count: 16 })).toContain("earlier_patch");
    expect(await failed(host, { type: "replay", game: 2, from: 0, count: 16 })).toContain("rules_changed");
    expect((await listed(host)).map((replay) => [replay.game, replay.unavailable])).toEqual([
      [3, undefined],
      [2, "rules_changed"],
      [1, "earlier_patch"],
    ]);
    expect((await page(host, 3, 0, REPLAY_PAGE_STEPS)).steps.length).toBeGreaterThan(0);
  });

  it("R768 going back to a game opened recently reuses its fold, and only the last PRACTICE_REPLAYS_CACHED opened are held", async () => {
    const source = memorySaveStore();
    await concededGame(hostOn(source), "r768-cached");
    const [kept] = source.readReplays();
    if (kept === undefined) throw new Error("the conceded game was not kept");

    const games = Array.from({ length: PRACTICE_REPLAYS_CACHED + 1 }, (_, k) => k + 1);
    const saves = memorySaveStore(
      null,
      games.map((game): PracticeReplay => ({ ...structuredClone(kept), summary: { ...kept.summary, game } })),
    );
    const host = hostOn(saves);
    // A wrong hash refuses any fresh fold, so a page can come only from a held fold.
    const tamper = (game: number): void => {
      const stored = saves.readReplays().find((replay) => replay.summary.game === game);
      if (stored === undefined) throw new Error(`game ${String(game)} is not kept`);
      stored.hash = "00000000";
    };

    await page(host, 1, 0, 1);
    await page(host, 2, 0, 1);
    tamper(1);
    expect((await page(host, 1, 0, 1)).game, "game 1's fold outlives opening game 2").toBe(1);
    // Game 2 is opened longest ago, so opening the rest drops it.
    for (const game of games.slice(2)) await page(host, game, 0, 1);
    expect((await page(host, 1, 0, 1)).game, "game 1, opened again since game 2, is held").toBe(1);
    tamper(2);
    expect(await failed(host, { type: "replay", game: 2, from: 0, count: 1 }), "game 2 was dropped and is folded again").toContain("rules_changed");
  });

  it("R767000 a kept game keeps its setup; on a carried version it folds under it, and with no setup or an uncarried version it is earlier_patch", async () => {
    const source = memorySaveStore();
    await concededGame(hostOn(source), "r767000-carried");
    const [kept] = source.readReplays();
    if (kept === undefined) throw new Error("the conceded game was not kept");
    const setup = kept.setup;
    if (setup === undefined) throw new Error("the kept game kept no setup");
    expect(hashState(fold({ seed: kept.config.seed, ...setup, log: kept.log }).state)).toBe(kept.hash);

    // The module carries older versions up to the one before its own (crates/cards/build.rs's BROWSER_CARRIED_FROM).
    const shipped = (patchesJson as { version: string }[]).map((patch) => patch.version);
    const carriedAll = carriedVersions();
    expect(shipped.slice(shipped.length - 1 - carriedAll.length, -1)).toEqual(carriedAll);
    const carried = carriedAll.at(-1);
    if (carried === undefined) throw new Error("this build carries no older version");
    const copy = (game: number, over: Partial<PracticeReplay>): PracticeReplay => ({
      ...structuredClone(kept),
      ...over,
      summary: { ...kept.summary, game },
    });
    const { setup: _setup, ...setupless } = structuredClone(kept);
    const saves = memorySaveStore(null, [
      copy(1, { catalog: carried }),
      { ...setupless, catalog: carried, summary: { ...kept.summary, game: 2 } },
      copy(3, { catalog: "v0.0.0-earlier" }),
    ]);
    const host = hostOn(saves);
    expect((await listed(host)).map((replay) => [replay.game, replay.unavailable])).toEqual([
      [3, "earlier_patch"],
      [2, "earlier_patch"],
      [1, undefined],
    ]);
    expect(await failed(host, { type: "replay", game: 2, from: 0, count: 16 })).toContain("earlier_patch");
    // Under the carried version's cards: the same game, else refused by its hash, never as a version this build lacks.
    const answer = await host.request({ type: "replay", game: 1, from: 0, count: REPLAY_PAGE_STEPS });
    if (answer.type === "failed") {
      expect(answer.message).toContain("rules_changed");
    } else {
      expect(answer.type).toBe("replay");
    }
  });

  it("R768000 a kept game's final snapshot names the number and steps it was kept under; a game in progress or a lesson names none", async () => {
    const saves = memorySaveStore();
    const host = hostOn(saves);
    const started = snapshotOf(await host.request({ type: "start", config: config("r768000-named") }));
    expect(started.replay).toBeUndefined();
    const done = snapshotOf(await host.request({ type: "act", action: { type: "concede" } }));
    const [kept] = saves.readReplays();
    if (kept === undefined) throw new Error("the conceded game was not kept");
    expect(done.replay).toEqual({ game: kept.summary.game, steps: kept.summary.steps });
    const { steps } = await allSteps(host, kept.summary.game);
    expect(steps.length).toBe(done.replay?.steps);

    const lesson = TUTORIAL_LESSONS[0];
    if (lesson === undefined) throw new Error("no tutorial lesson");
    await host.request({ type: "start", config: config("r768000-lesson", { lesson: lesson.id }) });
    const lessonDone = snapshotOf(await host.request({ type: "act", action: { type: "concede" } }));
    expect(lessonDone.view.result).not.toBeNull();
    expect(lessonDone.replay).toBeUndefined();
  });
});

describe("R8808000 practice games finished in two tabs", () => {
  it("R8808000 two tabs that each finish a game keep both, and each tab still opens its own", { timeout: 120_000 }, async () => {
    const idb = fakeIndexedDb();
    const [first, second] = [indexedDbSaveStore(idb.factory), indexedDbSaveStore(idb.factory)];
    await Promise.all([first.ready, second.ready]);
    const [tabA, tabB] = [hostOn(first), hostOn(second)];

    // Tab A's game has one AI move before the concede and tab B's none, so their step counts differ.
    await tabA.request({ type: "start", config: config("r8808000-a") });
    snapshotOf(await tabA.request({ type: "aiStep" }));
    const doneA = snapshotOf(await tabA.request({ type: "act", action: { type: "concede" } }));
    await tabB.request({ type: "start", config: config("r8808000-b") });
    const doneB = snapshotOf(await tabB.request({ type: "act", action: { type: "concede" } }));
    const [a, b] = [doneA.replay, doneB.replay];
    if (a === undefined || b === undefined) throw new Error("a conceded game was not kept");
    expect(a.steps).not.toBe(b.steps);

    // R768000: each result dialog asks its own worker for the number its last snapshot named.
    expect((await allSteps(tabA, a.game)).total).toBe(a.steps);
    expect((await allSteps(tabB, b.game)).total).toBe(b.steps);

    const later = hostOn(indexedDbSaveStore(idb.factory));
    const replays = await listed(later);
    expect(replays.map((replay) => replay.steps), "newest first: B's was written after A's").toEqual([b.steps, a.steps]);
    const [newest, oldest] = replays.map((replay) => replay.game);
    if (newest === undefined || oldest === undefined) throw new Error("two games were not listed");
    expect(newest).toBeGreaterThan(oldest);
    expect((await allSteps(later, newest)).total).toBe(b.steps);
    expect((await allSteps(later, oldest)).total).toBe(a.steps);
  });
});
