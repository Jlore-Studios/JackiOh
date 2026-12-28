// R3729000: the Play hub's catalog: its groups, and each card's words, time and what it needs (#3729).

import { describe, expect, it, vi } from "vitest";

import { LOADOUT_DECKS } from "@jackioh/engine/config";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { dailyConstants } from "../wasm/index.ts";

const wasmCalls = vi.hoisted(() => [] as string[]);

vi.mock("../wasm/index.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../wasm/index.ts")>();
  return {
    ...actual,
    dailyConstants: (...args: Parameters<typeof actual.dailyConstants>): ReturnType<typeof actual.dailyConstants> => {
      wasmCalls.push("dailyConstants");
      return actual.dailyConstants(...args);
    },
    assaultConstants: (
      ...args: Parameters<typeof actual.assaultConstants>
    ): ReturnType<typeof actual.assaultConstants> => {
      wasmCalls.push("assaultConstants");
      return actual.assaultConstants(...args);
    },
  };
});
import { paths } from "../net/navigate.ts";
import { GAME_MINUTES, PLAY_GROUPS, minutesText, playCards, type PlayCard } from "./playModes.ts";

function byId(cards: readonly PlayCard[], id: PlayCard["id"]): PlayCard {
  const card = cards.find((candidate) => candidate.id === id);
  if (card === undefined) throw new Error(`no ${id} card`);
  return card;
}

describe("R3729000 the Play hub's catalog", () => {
  const signedIn = playCards({ signedIn: true, dailyWaiting: 0 });

  it("R3729000 the groups come in the order online, daily, friends, solo, and every card sits in one", () => {
    expect(PLAY_GROUPS).toEqual(["online", "daily", "friends", "solo"]);
    const order = signedIn.map((card) => PLAY_GROUPS.indexOf(card.group));
    expect(order).toEqual([...order].sort((a, b) => a - b));
    expect(signedIn.map((card) => card.group)).toEqual([
      "online",
      "online",
      "online",
      "daily",
      "friends",
      "friends",
      "solo",
      "solo",
      "solo",
      "solo",
      "solo",
    ]);
  });

  it("R9959000 Online is Best of 1, All random, Battlegrounds, then Conquest, and without Battlegrounds the rest keep that order", () => {
    const open = playCards({ signedIn: true, dailyWaiting: 0, battlegrounds: true });
    const closed = playCards({ signedIn: true, dailyWaiting: 0, battlegrounds: false });
    expect(open.filter((card) => card.group === "online").map((card) => card.id)).toEqual([
      "bo1",
      "random",
      "battlegrounds",
      "bo3",
    ]);
    expect(closed.map((card) => card.id)).toEqual(open.map((card) => card.id).filter((id) => id !== "battlegrounds"));
  });

  it("R3729000 every card has a name, a line, a time and what it needs, and a testid of its own", () => {
    for (const card of signedIn) {
      expect(card.name, card.id).not.toBe("");
      expect(card.line, card.id).not.toBe("");
      expect(card.time, card.id).not.toBe("");
      expect(card.needs, card.id).not.toBe("");
    }
    expect(new Set(signedIn.map((card) => card.testid)).size).toBe(signedIn.length);
  });

  it("R3729000 a signed-out visitor gets the solo cards alone, and the engine's module is not asked", () => {
    wasmCalls.length = 0;
    const visitor = playCards({ signedIn: false, dailyWaiting: 5 });
    expect(visitor.map((card) => card.id)).toEqual(["practice", "dungeon", "assault", "puzzles", "tutorial"]);
    expect(visitor.every((card) => card.group === "solo")).toBe(true);
    // The solo cards draw no module number: the run's length stays in the module for the signed-in Assault
    // screen, and the only module call here (`dailyTime`'s) belongs to the signed-in daily card.
    expect(wasmCalls).toEqual([]);
  });

  it("R3729000 the Assault card names no count: the run's length lives in the module, which a visitor never waits on", () => {
    for (const signedIn of [true, false]) {
      const assault = byId(playCards({ signedIn, dailyWaiting: 0 }), "assault");
      expect(assault.line).not.toMatch(/\d/);
    }
  });

  it("R3729000 the bo3 card names the trio size from the engine's LOADOUT_DECKS", () => {
    const restore = writeArabicDigits();
    try {
      const bo3 = byId(playCards({ signedIn: true, dailyWaiting: 0 }), "bo3");
      expect(bo3.line).toBe(`Win a game with each of your ${arabicDigits(LOADOUT_DECKS)} decks.`);
    } finally {
      restore();
    }
  });

  it("R3729000 the time of a card with a game length is GAME_MINUTES', as minutes", () => {
    for (const card of signedIn) {
      if (card.id === "daily") continue;
      expect(card.time, card.id).toBe(minutesText(GAME_MINUTES[card.id]));
    }
    for (const [min, max] of Object.values(GAME_MINUTES)) {
      expect(min).toBeGreaterThan(0);
      expect(max).toBeGreaterThanOrEqual(min);
    }
  });

  it("R3729000 the Daily card's time is the shortest and longest time per move, from the shared constants", () => {
    const days = dailyConstants().DAILY_TIME_PER_MOVE_DAYS;
    expect(days.length).toBeGreaterThan(0);
    const first = days[0];
    const last = days.at(-1);
    expect(byId(signedIn, "daily").time).toBe(`A move every ${String(first)} to ${String(last)} days`);
  });

  it("R3729000 the Daily card says how many games wait on the player while some do", () => {
    expect(byId(signedIn, "daily").line).not.toMatch(/Your move/);
    expect(byId(playCards({ signedIn: true, dailyWaiting: 1 }), "daily").line).toBe("Your move in 1 game");
    expect(byId(playCards({ signedIn: true, dailyWaiting: 3 }), "daily").line).toBe("Your move in 3 games");
  });

  it("R711000 the Daily card's waiting count prints in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      expect(byId(playCards({ signedIn: true, dailyWaiting: 12 }), "daily").line).toBe(
        `Your move in ${arabicDigits(12)} games`,
      );
    } finally {
      restore();
    }
  });

  it("R3729000 each card does what its group says: an Online card queues its mode, the rest link or open the lobby", () => {
    expect(signedIn.filter((card) => card.group === "online").map((card) => card.action)).toEqual([
      { kind: "queue", mode: "bo1" },
      { kind: "queue", mode: "random" },
      { kind: "queue", mode: "bo3" },
    ]);
    expect(byId(signedIn, "lobby").action).toEqual({ kind: "lobby" });
    expect(byId(signedIn, "daily").action).toEqual({ kind: "link", href: paths.daily });
    expect(byId(signedIn, "challenge").action).toEqual({ kind: "link", href: paths.together });
    expect(byId(signedIn, "practice").action).toEqual({ kind: "link", href: paths.practice });
    expect(byId(signedIn, "dungeon").action).toEqual({ kind: "link", href: paths.dungeon });
    expect(byId(signedIn, "puzzles").action).toEqual({ kind: "link", href: paths.puzzles });
    expect(byId(signedIn, "tutorial").action).toEqual({ kind: "link", href: paths.tutorial });
  });
});
