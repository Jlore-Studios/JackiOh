// R5269000: the practice page's persona is `jackioh-shared`'s, dealt and rolled through the module's
// `bots`; the client keeps no table or roll of its own (CLAUDE.md rule 9, #5269).

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { EMOTE_IDS, type EmoteId, type GameEvent, type PlayerId } from "@jackioh/shared";

import { bots, practiceConstants } from "../wasm/index.ts";
import { baseView, withEvents } from "../test/fixtures.ts";
import type { AiEmote } from "../wire/generated/AiEmote.ts";
import type { BotAnswer } from "../wire/generated/BotAnswer.ts";
import type { BotCall } from "../wire/generated/BotCall.ts";
import type { PersonaStream } from "../wire/generated/PersonaStream.ts";
import { usePracticeEmotes } from "./emotes.ts";
import type { PracticeSnapshot, PracticeStartConfig } from "./protocol.ts";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../../..");

/**
 * The hook tests script the persona through a mocked `bots`: while `enabled`, a `dealPersona`
 * answers a stub stream and each `personaEvents` with new events answers the next queued batch,
 * so the test decides exactly which intents are pending and when. Disabled, every call goes to
 * the real module, so the block above keeps proving the shipped persona.
 */
const plan = vi.hoisted(() => ({ enabled: false, scripted: [] as AiEmote[][], replies: [] as AiEmote[] }));

/**
 * `receive` is the only path to a bubble and a sound, so a stubbed session with a spy on it
 * proves an emote never popped up and never played without the real session's rate limit
 * making the tests order-dependent.
 */
const receiveSpy = vi.hoisted(() => vi.fn(() => true));

/** The `emit` the hook hands `useEmotes`, which the real `send` calls once the gate admits the player's emote. */
const emitted = vi.hoisted(() => ({ emit: null as ((emote: EmoteId) => void) | null }));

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
  useEmotes: (opts: { emit?: (emote: EmoteId) => void }) => {
    emitted.emit = opts.emit ?? null;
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

/** Each declaration in `files` of a persona table or roll that `jackioh-shared` owns. */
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

/** The player's send: the mock hands over the hook's `emit`, which `useEmotes.send` calls after the gate admits an emote. */
function playerSends(emote: EmoteId): void {
  act(() => {
    if (emitted.emit === null) throw new Error("the hook handed useEmotes no emit");
    emitted.emit(emote);
  });
}

/**
 * A queued AI emote belongs to the game it was scheduled in: a new game, the way back to the
 * setup and an unmount all drop whatever is still pending, while one game keeps its own timing.
 */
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
    // Queued after the first fired, so it sits on the list the fired timer left behind.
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

/**
 * R677: after an odd number of Glitch swaps the player plays the other seat than the one dealt
 * (`config.humanSeat`), and the worker's view is drawn for the seat played now, so the AI's answer
 * to the player's emote goes to the seat across from `view.viewer`.
 */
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
    // Dealt at p1 (CONFIG_A.humanSeat), played on from p2 after one swap: the AI is at p1 now.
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
