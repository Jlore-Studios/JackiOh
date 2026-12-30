// R5269000: the persona is `jackioh-shared`'s, through the module's `bots`; the client keeps no table or roll (rule 9, #5269).

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { EMOTE_IDS, type EmoteId, type GameEvent, type PlayerId } from "@jackioh/shared";

import { dealEmoteHands } from "../emotes/deal.ts";
import { bots, practiceConstants } from "../wasm/index.ts";
import { baseView, withEvents } from "../test/fixtures.ts";
import type { AiEmote } from "../wire/generated/AiEmote.ts";
import type { BotAnswer } from "../wire/generated/BotAnswer.ts";
import type { BotCall } from "../wire/generated/BotCall.ts";
import type { PersonaStream } from "../wire/generated/PersonaStream.ts";
import { practicePortraits, usePracticeEmotes } from "./emotes.ts";
import type { PracticeSnapshot, PracticeStartConfig } from "./protocol.ts";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../../..");

/**
 * A mocked `bots`: while `enabled`, each `personaEvents` with new events answers the next queued batch, so the
 * test decides which intents are pending and when. Disabled, it calls the real module (the shipped persona).
 */
const plan = vi.hoisted(() => ({ enabled: false, scripted: [] as AiEmote[][], replies: [] as AiEmote[] }));

/** `receive` is the only path to a bubble and a sound; a stub avoids the real rate limit's order dependence. */
const receiveSpy = vi.hoisted(() => vi.fn(() => true));

/** The `emit` the hook hands `useEmotes`; the real `send` calls it once the gate admits the emote. */
const emitted = vi.hoisted(() => ({
  emit: null as ((emote: EmoteId) => void) | null,
  hands: null as Record<PlayerId, readonly EmoteId[]> | null,
}));

vi.mock("../wasm/index.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../wasm/index.ts")>();
  return {
    ...actual,
    bots: (request: BotCall): BotAnswer => {
      if (!plan.enabled) return actual.bots(request);
      if (request.call === "dealPersona") {
        return {
          answer: "persona",
          persona: { seed: request.seed, cursor: 0 } as unknown as PersonaStream,
          emotes: [],
        };
      }
      if (request.call === "personaEvents") {
        const emotes = request.fresh.length > 0 ? (plan.scripted.shift() ?? []) : [];
        return { answer: "persona", persona: request.persona, emotes };
      }
      if (request.call === "personaPlayerEmote") {
        return { answer: "persona", persona: request.persona, emotes: [...plan.replies] };
      }
      if (request.call === "personaTurnLong") {
        return { answer: "persona", persona: request.persona, emotes: [] };
      }
      return actual.bots(request);
    },
  };
});

vi.mock("../emotes/useEmotes.ts", () => ({
  useEmotes: (opts: { emit?: (emote: EmoteId) => void; hands: Record<PlayerId, readonly EmoteId[]> | null }) => {
    emitted.emit = opts.emit ?? null;
    emitted.hands = opts.hands;
    return {
      visible: () => null,
      send: () => false,
      receive: receiveSpy,
      mute: () => undefined,
      muted: () => false,
      gate: () => ({ ok: true }),
      portraitOf: () => "vanilla",
      handOf: () => [],
      session: {},
    };
  },
}));

/** Each declaration in `files` of a persona table or roll `jackioh-shared` owns. */
export function personaCopies(files: ReadonlyMap<string, string>): string[] {
  const declares = /\b(?:const|let|var|function)\s+(AI_PERSONAS|AI_EMOTE|pickPersona|createEmotePersona|rollForTrigger|rollForReply)\b/g;
  return [...files].flatMap(([file, text]) => [...text.matchAll(declares)].map(([, name]) => `${file}: ${name}`));
}

describe("R5269000 the practice persona through the module", () => {
  const hand = EMOTE_IDS.slice(0, 8);

  it("R5269000 a deal is the module's, on the page's own stream; a lesson's is Silent and draws nothing", () => {
    const dealt = bots({ call: "dealPersona", seed: "practice-persona:0.5", seat: "p2", hand, lesson: false });
    const lesson = bots({ call: "dealPersona", seed: "practice-persona:0.5", seat: "p2", hand, lesson: true });
    if (dealt.answer !== "persona" || lesson.answer !== "persona") throw new Error("a deal answers persona");
    expect(dealt.persona.cursor).toBe(1);
    expect(dealt.persona.seed).toBe("practice-persona:0.5");
    expect(dealt.emotes).toEqual([]);
    expect(lesson.persona.persona.persona).toBe("silent");
    expect(lesson.persona.cursor).toBe(0);
  });

  it("R5269000 the long-turn wait is the module's AI_EMOTE", () => {
    expect(practiceConstants().AI_EMOTE.longTurnMs).toBeGreaterThan(0);
  });

  it("R5269000 the scan finds a persona table or roll declared in the client", () => {
    const files = new Map([
      ["apps/web/src/a.ts", "export const AI_PERSONAS = {};\nexport function pickPersona() {}\n"],
      ["apps/web/src/b.ts", "const longTurn = practiceConstants().AI_EMOTE.longTurnMs;\n"],
    ]);
    expect(personaCopies(files)).toEqual(["apps/web/src/a.ts: AI_PERSONAS", "apps/web/src/a.ts: pickPersona"]);
  });

  it("R5269000 no web source declares a persona table or roll of its own", () => {
    const out = execFileSync("git", ["ls-files", "apps/web/src"], { cwd: ROOT, encoding: "utf8" });
    const sources = out.split("\n").filter((file) => /\.tsx?$/.test(file) && !/\.test\.tsx?$/.test(file));
    const files = new Map(sources.map((file) => [file, readFileSync(join(ROOT, file), "utf8")]));
    expect(files.size).toBeGreaterThan(100);
    expect(personaCopies(files), "call `bots` (wasm/index.ts) instead").toEqual([]);
  });
});

type HookProps = {
  config: PracticeStartConfig | null;
  snapshot: PracticeSnapshot | null;
  aiSeat: PlayerId | null;
};

const CONFIG_A: PracticeStartConfig = { seed: "hook-a", difficulty: "easy", humanSeat: "p1", deck: { kind: "random" } };
const CONFIG_B: PracticeStartConfig = { seed: "hook-b", difficulty: "easy", humanSeat: "p1", deck: { kind: "random" } };

const TURN_START: GameEvent = { type: "turnStarted", player: "p1", turn: 3 };
const DAMAGE: GameEvent = { type: "damage", sourceId: null, targetId: "hero-p1", amount: 3, combat: false };

const FIRST: AiEmote = { emote: "greetings", delayMs: 1000 };
const SECOND: AiEmote = { emote: "laugh", delayMs: 5000 };

function snapshotWith(events: GameEvent[], viewer: PlayerId = "p1"): PracticeSnapshot {
  return { view: withEvents(baseView({ viewer }), events), legal: [], aiToAct: false, error: null };
}

function renderEmotes(initial: HookProps) {
  return renderHook((props: HookProps) => usePracticeEmotes(props.config, props.snapshot, props.aiSeat, null), {
    initialProps: initial,
  });
}

function playerSends(emote: EmoteId): void {
  act(() => {
    if (emitted.emit === null) throw new Error("the hook handed useEmotes no emit");
    emitted.emit(emote);
  });
}

/** A new game, the way back to the setup and an unmount all drop what is pending. */
describe("a queued AI emote belongs to its game", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    receiveSpy.mockClear();
    plan.enabled = true;
    plan.scripted = [];
  });

  afterEach(() => {
    cleanup();
    vi.useRealTimers();
    receiveSpy.mockClear();
    plan.enabled = false;
    plan.scripted = [];
  });

  it("a new game drops the emote still pending after an earlier one fired", () => {
    plan.scripted = [[FIRST]];
    const hooked = renderEmotes({ config: CONFIG_A, snapshot: snapshotWith([]), aiSeat: "p2" });
    act(() => {
      hooked.rerender({ config: CONFIG_A, snapshot: snapshotWith([TURN_START]), aiSeat: "p2" });
    });
    act(() => {
      vi.advanceTimersByTime(1500);
    });
    expect(receiveSpy).toHaveBeenCalledTimes(1);
    expect(receiveSpy).toHaveBeenCalledWith("p2", "greetings");
    // Queued after the first fired, onto the list the fired timer left.
    plan.scripted = [[SECOND]];
    act(() => {
      hooked.rerender({ config: CONFIG_A, snapshot: snapshotWith([TURN_START, DAMAGE]), aiSeat: "p2" });
    });
    act(() => {
      hooked.rerender({ config: CONFIG_B, snapshot: snapshotWith([]), aiSeat: "p2" });
    });
    act(() => {
      vi.advanceTimersByTime(10000);
    });
    expect(receiveSpy).toHaveBeenCalledTimes(1);
    expect(receiveSpy).not.toHaveBeenCalledWith("p2", "laugh");
  });

  it("going back to setup drops a pending emote", () => {
    plan.scripted = [[FIRST]];
    const hooked = renderEmotes({ config: CONFIG_A, snapshot: snapshotWith([]), aiSeat: "p2" });
    act(() => {
      hooked.rerender({ config: CONFIG_A, snapshot: snapshotWith([TURN_START]), aiSeat: "p2" });
    });
    act(() => {
      hooked.rerender({ config: null, snapshot: null, aiSeat: null });
    });
    act(() => {
      vi.advanceTimersByTime(10000);
    });
    expect(receiveSpy).not.toHaveBeenCalled();
  });

  it("unmounting drops a pending emote", () => {
    plan.scripted = [[FIRST]];
    const hooked = renderEmotes({ config: CONFIG_A, snapshot: snapshotWith([]), aiSeat: "p2" });
    act(() => {
      hooked.rerender({ config: CONFIG_A, snapshot: snapshotWith([TURN_START]), aiSeat: "p2" });
    });
    act(() => {
      hooked.unmount();
    });
    act(() => {
      vi.advanceTimersByTime(10000);
    });
    expect(receiveSpy).not.toHaveBeenCalled();
  });

  it("within one game each emote still arrives after its delay on the AI seat", () => {
    plan.scripted = [[FIRST, SECOND]];
    const hooked = renderEmotes({ config: CONFIG_A, snapshot: snapshotWith([]), aiSeat: "p2" });
    act(() => {
      hooked.rerender({ config: CONFIG_A, snapshot: snapshotWith([TURN_START, DAMAGE]), aiSeat: "p2" });
    });
    act(() => {
      vi.advanceTimersByTime(1500);
    });
    expect(receiveSpy).toHaveBeenCalledTimes(1);
    expect(receiveSpy).toHaveBeenLastCalledWith("p2", "greetings");
    act(() => {
      vi.advanceTimersByTime(5000);
    });
    expect(receiveSpy).toHaveBeenCalledTimes(2);
    expect(receiveSpy).toHaveBeenLastCalledWith("p2", "laugh");
  });
});

/** R677: after an odd number of Glitch swaps the view is drawn for the seat played now, not `config.humanSeat`. */
describe("R677 the answer to the player's emote follows the seat the player plays now", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    receiveSpy.mockClear();
    plan.enabled = true;
    plan.scripted = [];
    plan.replies = [];
    emitted.emit = null;
  });

  afterEach(() => {
    cleanup();
    vi.useRealTimers();
    receiveSpy.mockClear();
    plan.enabled = false;
    plan.scripted = [];
    plan.replies = [];
    emitted.emit = null;
  });

  it("R677 after a Glitch swap the answer reaches the AI's seat now and never the player's own", () => {
    plan.replies = [FIRST];
    // Dealt at p1, played on from p2 after one swap: the AI is at p1 now.
    renderEmotes({ config: CONFIG_A, snapshot: snapshotWith([], "p2"), aiSeat: "p2" });
    playerSends("thanks");
    act(() => {
      vi.advanceTimersByTime(1500);
    });
    expect(receiveSpy).toHaveBeenCalledTimes(1);
    expect(receiveSpy).toHaveBeenCalledWith("p1", "greetings");
    expect(receiveSpy).not.toHaveBeenCalledWith("p2", "greetings");
  });

  it("R677 with no swap the answer still reaches the AI's dealt seat", () => {
    plan.replies = [FIRST];
    renderEmotes({ config: CONFIG_A, snapshot: snapshotWith([], "p1"), aiSeat: "p2" });
    playerSends("thanks");
    act(() => {
      vi.advanceTimersByTime(1500);
    });
    expect(receiveSpy).toHaveBeenCalledTimes(1);
    expect(receiveSpy).toHaveBeenCalledWith("p2", "greetings");
    expect(receiveSpy).not.toHaveBeenCalledWith("p1", "greetings");
  });
});

describe("R10041000 the hands a practice game brings", () => {
  const PICKED: readonly EmoteId[] = ["greetings", "oops", "threaten", "sob", "fire", "popcorn", "crown", "void-stare"];

  afterEach(cleanup);

  it("R10041000 the player's seat brings the picked hand and the AI's is dealt; no pick deals both", () => {
    for (const humanSeat of ["p1", "p2"] as const) {
      const aiSeat = humanSeat === "p1" ? "p2" : "p1";
      const dealt = dealEmoteHands(CONFIG_A.seed);
      renderEmotes({ config: { ...CONFIG_A, humanSeat, emoteHand: PICKED }, snapshot: snapshotWith([], humanSeat), aiSeat });
      expect(emitted.hands?.[humanSeat]).toEqual(PICKED);
      expect(emitted.hands?.[aiSeat]).toEqual(dealt[aiSeat]);
      cleanup();
      renderEmotes({ config: { ...CONFIG_A, humanSeat }, snapshot: snapshotWith([], humanSeat), aiSeat });
      expect(emitted.hands).toEqual(dealt);
      cleanup();
    }
  });
});

describe("R9486000 the faces of a Tower or Dungeon fight come from its seed", () => {
  /** `practicePortraits` asks only whether the config has a `run` or an `assault` setup. */
  const tower = (seed: string): PracticeStartConfig => ({
    seed,
    difficulty: "medium",
    humanSeat: "p1",
    deck: { kind: "random" },
    assault: {} as NonNullable<PracticeStartConfig["assault"]>,
  });
  const dungeon = (seed: string): PracticeStartConfig => ({
    seed,
    difficulty: "medium",
    humanSeat: "p1",
    deck: { kind: "random" },
    run: {} as NonNullable<PracticeStartConfig["run"]>,
  });
  const SEEDS = Array.from({ length: 20 }, (_, n) => `seed-${String(n)}`);

  /** Every call answers differently, so a face drawn from `Math.random` would not repeat. */
  function stubRandom(): void {
    let calls = 0;
    vi.spyOn(Math, "random").mockImplementation(() => {
      calls += 1;
      return (calls % 11) / 11;
    });
  }

  it("R9486000 a Tower or Dungeon fight draws the same two faces from the same seed", () => {
    stubRandom();
    for (const config of [tower, dungeon]) {
      const faces = SEEDS.map((seed) => {
        const first = practicePortraits(config(seed));
        expect(practicePortraits(config(seed)), seed).toEqual(first);
        return JSON.stringify(first);
      });
      expect(new Set(faces).size, "the seed decides the faces").toBeGreaterThan(1);
    }
  });

  it("R9486000 a saved deck's portrait is the human's, none is vanilla, and the enemy's face does not move", () => {
    for (const seed of SEEDS) {
      const drawn = practicePortraits(tower(seed));
      expect(practicePortraits(tower(seed), "shredder")).toEqual({ p1: "shredder", p2: drawn.p2 });
      expect(practicePortraits(tower(seed), null)).toEqual({ p1: "vanilla", p2: drawn.p2 });
    }
  });

  it("R10040000 a favorite leaves a seeded fight's enemy as it was", () => {
    for (const seed of SEEDS) {
      for (const config of [tower, dungeon]) {
        const drawn = practicePortraits(config(seed));
        expect(practicePortraits(config(seed), undefined, "ky")).toEqual({ p1: "ky", p2: drawn.p2 });
        // A Tower's saved deck: its own hero wins, and one with none brings the favorite.
        expect(practicePortraits(config(seed), "shredder", "ky")).toEqual({ p1: "shredder", p2: drawn.p2 });
        expect(practicePortraits(config(seed), null, "ky")).toEqual({ p1: "ky", p2: drawn.p2 });
      }
    }
  });

  it("R10040000 a practice deck brings its own hero, else the favorite, and the tutorial neither", () => {
    const saved = (portrait: string | null): PracticeStartConfig => ({ seed: "s", difficulty: "easy", humanSeat: "p1", deck: { kind: "saved", index: 0, cards: [], portrait } });
    expect(practicePortraits(saved("gary"), undefined, "yile").p1).toBe("gary");
    expect(practicePortraits(saved("vanilla"), undefined, "yile").p1).toBe("vanilla");
    expect(practicePortraits(saved(null), undefined, "yile").p1).toBe("yile");
    expect(practicePortraits(saved(null)).p1).toBe("vanilla");
    expect(practicePortraits({ ...saved(null), lesson: {} as NonNullable<PracticeStartConfig["lesson"]> }, undefined, "yile")).toEqual({ p1: "vanilla", p2: "vanilla" });
  });

  it("R9486000 a free game still draws from Math.random", () => {
    const free: PracticeStartConfig = { seed: "seed-0", difficulty: "medium", humanSeat: "p1", deck: { kind: "random" } };
    const random = vi.spyOn(Math, "random").mockReturnValue(0);
    const low = practicePortraits(free);
    random.mockReturnValue(0.999);
    expect(practicePortraits(free)).not.toEqual(low);
  });
});
