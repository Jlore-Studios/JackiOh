// R3729000, R9987000: the Play hub's catalog: its groups, and each card's words, time, need and art (#3729, #9987).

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
import { GAME_MINUTES, PLAY_GROUPS, minutesText, modeTag, playCards, type PlayCard } from "./playModes.ts";

/** R10049000: a tag is one short phrase, on one line of the panel. */
const TAG_MAX = 30;

function byId(cards: readonly PlayCard[], id: PlayCard["id"]): PlayCard {
  const card = cards.find((candidate) => candidate.id === id);
  if (card === undefined) throw new Error(`no ${id} card`);
  return card;
}

describe("R3729000 the Play hub's catalog", () => {
  const signedIn = playCards({ signedIn: true, dailyWaiting: 0 });

  it("R3729000 R9987000 the groups come in the order online, friends, solo, and every card sits in one", () => {
    expect(PLAY_GROUPS).toEqual(["online", "friends", "solo"]);
    const order = signedIn.map((card) => PLAY_GROUPS.indexOf(card.group));
    expect(order).toEqual([...order].sort((a, b) => a - b));
    expect(signedIn.map((card) => card.group)).toEqual([
      "online",
      "online",
      "online",
      "online",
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
      "daily",
    ]);
    expect(closed.map((card) => card.id)).toEqual(open.map((card) => card.id).filter((id) => id !== "battlegrounds"));
  });

  it("R9987000 every card has a name, a word for its button and a testid of its own, and what it need not say is left out", () => {
    for (const card of signedIn) {
      expect(card.name, card.id).not.toBe("");
      expect(card.go, card.id).not.toBe("");
      for (const said of [card.line, card.time, card.needs]) expect(said, card.id).not.toBe("");
    }
    expect(signedIn.filter((card) => card.line === null).map((card) => card.id)).toEqual(["tutorial"]);
    expect(signedIn.filter((card) => card.time === null).map((card) => card.id)).toEqual(["daily"]);
    // A need shows only where there is one.
    expect(signedIn.filter((card) => card.needs !== null).map((card) => [card.id, card.needs])).toEqual([
      ["bo1", "One saved deck"],
      ["bo3", "A trio of decks"],
    ]);
    // R9987002: the two that turn over, and what they turn with.
    expect(signedIn.filter((card) => card.resets !== null).map((card) => [card.id, card.resets])).toEqual([
      ["assault", "week"],
      ["puzzles", "day"],
    ]);
    expect(new Set(signedIn.map((card) => card.testid)).size).toBe(signedIn.length);
  });

  it("R9987000 each card says these words, and no line is a sentence", () => {
    const all = playCards({ signedIn: true, guests: true, dailyWaiting: 0, battlegrounds: true });
    expect(Object.fromEntries(all.map((card) => [card.id, card.line]))).toEqual({
      bo1: "One game, ranked",
      bo3: `Win once with each of ${String(LOADOUT_DECKS)} decks`,
      random: "Both players get a random deck",
      casual: "No rank at stake",
      battlegrounds: "Auto-battler, last one standing wins",
      daily: "1 to 14 days a move",
      lobby: "Share a code to play",
      challenge: "Play someone on your friends list",
      practice: "Against the AI",
      dungeon: "Build your deck as you go",
      assault: "Climb a tower of AI-made bosses",
      puzzles: "Find the winning turn",
      tutorial: null,
    });
    for (const card of all) expect(card.line ?? "", card.id).not.toMatch(/\.$/u);
  });

  it("R10049000 each way to play has words of its own, short, and none of its line's or its name's", () => {
    const all = playCards({ signedIn: true, guests: true, dailyWaiting: 0, battlegrounds: true });
    expect(new Set(all.map((card) => card.tag)).size).toBe(all.length);
    for (const { id, name, line, tag } of all) {
      expect(tag, id).toBe(modeTag(id));
      expect(tag.length, id).toBeGreaterThan(0);
      expect(tag.length, id).toBeLessThanOrEqual(TAG_MAX);
      expect(tag, id).not.toContain(name);
      if (line !== null) expect(tag, id).not.toContain(line);
    }
  });

  it("R3729000 a signed-out visitor gets the solo cards alone, and the engine's module is not asked", () => {
    wasmCalls.length = 0;
    const visitor = playCards({ signedIn: false, dailyWaiting: 5 });
    expect(visitor.map((card) => card.id)).toEqual(["practice", "dungeon", "assault", "puzzles", "tutorial"]);
    expect(visitor.every((card) => card.group === "solo")).toBe(true);
    // The solo cards draw no module number: the run's length stays in the module for the signed-in Assault
    // screen, and the only module call here (`dailyLine`'s) belongs to the signed-in daily card.
    expect(wasmCalls).toEqual([]);
  });

  it("R10420005 R10637000 while guest play is on a visitor sees every card, Casual first, and what needs an account is a way to sign in", () => {
    wasmCalls.length = 0;
    const visitor = playCards({ signedIn: false, guests: true, dailyWaiting: 0, battlegrounds: true, jlards: true });
    expect(wasmCalls, "the hub does not wait for the engine's module").toEqual([]);
    const person = playCards({ signedIn: true, guests: true, dailyWaiting: 0, battlegrounds: true, jlards: true });
    expect(visitor.map((card) => card.id).sort()).toEqual(person.map((card) => card.id).sort());
    expect(visitor[0]?.id).toBe("casual");
    const online = person.filter((card) => card.group === "online").map((card) => card.id);
    expect(online.indexOf("casual")).toBe(online.indexOf("random") + 1);
    expect(person.some((card) => card.needsAccount)).toBe(false);
    for (const card of visitor) {
      const theirs = card.group === "solo" || ["casual", "battlegrounds", "jlards", "lobby"].includes(card.id);
      expect(card.needsAccount === true, card.id).toBe(!theirs);
      if (!theirs) expect([card.needs, card.go, card.action], card.id).toEqual(["An account", "Sign in", { kind: "link", href: paths.login }]);
    }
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
      expect(bo3.line).toBe(`Win once with each of ${arabicDigits(LOADOUT_DECKS)} decks`);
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

  it("R3729000 R9987000 the Daily card's line is the shortest and longest time per move, from the shared constants", () => {
    const days = dailyConstants().DAILY_TIME_PER_MOVE_DAYS;
    expect(days.length).toBeGreaterThan(0);
    const first = days[0];
    const last = days.at(-1);
    expect(byId(signedIn, "daily").line).toBe(`${String(first)} to ${String(last)} days a move`);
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
    expect(signedIn.filter((card) => card.group === "online" && card.id !== "daily").map((card) => card.action)).toEqual([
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
