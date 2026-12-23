// Logging a game (R639): once, at the end, from the player's own seat, and only when the route says the game is
// the player's own.

import { renderHook } from "@testing-library/react";
import type { GameEvent, PlayerView } from "@jackioh/shared";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { baseView, card, emptySide, resetIds, unit } from "../test/fixtures.ts";
import { PLAYER_STATS_KEY } from "./config.ts";
import { dropPlayerStatsCache, readPlayerStats } from "./store.ts";
import * as syncModule from "./sync.ts";
import { useGameStats } from "./useGameStats.ts";

beforeEach(() => {
  resetIds();
  window.localStorage.clear();
  dropPlayerStatsCache();
  vi.spyOn(syncModule, "syncPlayerStats");
});

afterEach(() => {
  vi.restoreAllMocks();
});

function play(defId: string, player: "p1" | "p2" = "p1"): GameEvent {
  return { type: "cardPlayed", player, instanceId: `i-${defId}`, defId, costPaid: 1 };
}

function viewWith(events: GameEvent[], over: Partial<PlayerView> = {}): PlayerView {
  return baseView({
    you: emptySide("p1", { hand: [card({ defId: "core-001" })] }),
    events,
    ...over,
  });
}

describe("R639 useGameStats", () => {
  it("R639 logs a finished game once: what was seen, what was played, and the result", () => {
    const first = viewWith([]);
    const { rerender } = renderHook(({ view }) => useGameStats(view, true), { initialProps: { view: first } });
    expect(readPlayerStats().games).toBe(0);

    const second = viewWith([play("core-001"), play("core-002", "p2")]);
    rerender({ view: second });
    expect(readPlayerStats().games).toBe(0);

    const over = viewWith([play("core-001"), play("core-002", "p2")], { result: { winner: "p1", reason: "hero-death" } });
    rerender({ view: over });
    const stats = readPlayerStats();
    expect(stats).toMatchObject({ games: 1, wins: 1, losses: 0 });
    expect(stats.cards["core-001"]).toMatchObject({ seen: 1, played: 1 });
    expect(stats.cards["core-002"]).toMatchObject({ playedAgainst: 1 });

    rerender({ view: { ...over } });
    expect(readPlayerStats().games).toBe(1);
  });

  it("R639 an events window that slides is counted only for what is new", () => {
    const a = viewWith([play("core-001")]);
    const { rerender } = renderHook(({ view }) => useGameStats(view, true), { initialProps: { view: a } });
    // The window now holds the old play and a new one: the old is not played twice.
    rerender({ view: viewWith([play("core-001"), play("core-003")]) });
    rerender({
      view: viewWith([play("core-001"), play("core-003")], { result: { winner: "p2", reason: "concede" } }),
    });
    const stats = readPlayerStats();
    expect(stats.losses).toBe(1);
    expect(stats.cards["core-003"]?.played).toBe(1);
    expect(stats.cards["core-001"]?.played ?? 0).toBe(0);
  });

  it("R1743000 the view before reaches the count: a hit's overkill, the turns and the streak land in the totals", () => {
    const board = (health: number): Partial<PlayerView> => ({
      you: emptySide("p1", { units: [unit("p1", { instanceId: "mine", defId: "core-004" }), null, null, null, null] }),
      opponent: emptySide("p2", { units: [unit("p2", { instanceId: "enemy", health }), null, null, null, null] }),
    });
    const turn: GameEvent = { type: "turnStarted", player: "p1", turn: 4 };
    const attack: GameEvent = { type: "attackDeclared", attackerId: "mine", targetId: "enemy", forced: false };
    const hit: GameEvent = { type: "damage", sourceId: "mine", targetId: "enemy", amount: 5, combat: true };
    const { rerender } = renderHook(({ view }) => useGameStats(view, true), { initialProps: { view: viewWith([], board(2)) } });
    rerender({ view: viewWith([turn, attack, hit], board(0)) });
    rerender({ view: viewWith([turn, attack, hit], { ...board(0), result: { winner: "p1", reason: "hero-death" } }) });
    const stats = readPlayerStats();
    expect(stats).toMatchObject({ games: 1, wins: 1, streak: 1, bestStreak: 1, longestGame: 4 });
    expect(stats.cards["core-004"]).toMatchObject({ attacks: 1, damageDealt: 5, biggestHit: 5, overkill: 3 });
  });

  it("R639 a board the route does not track logs nothing", () => {
    const { rerender } = renderHook(({ view }) => useGameStats(view, false), { initialProps: { view: viewWith([]) } });
    rerender({ view: viewWith([], { result: { winner: "p1", reason: "hero-death" } }) });
    expect(readPlayerStats().games).toBe(0);
    expect(window.localStorage.getItem(PLAYER_STATS_KEY)).toBeNull();
  });

  it("R639 a remount on the finished view counts nothing and syncs nothing", () => {
    const live = viewWith([]);
    const over = viewWith([], { result: { winner: "p1", reason: "hero-death" } });
    const first = renderHook(({ view }) => useGameStats(view, true), { initialProps: { view: live } });
    first.rerender({ view: over });
    expect(readPlayerStats().games).toBe(1);
    expect(syncModule.syncPlayerStats).toHaveBeenCalledTimes(1);

    // The replay unmounts Game and Back mounts it again on the finished view.
    first.unmount();
    renderHook(({ view }) => useGameStats(view, true), { initialProps: { view: over } });
    expect(readPlayerStats().games).toBe(1);
    expect(syncModule.syncPlayerStats).toHaveBeenCalledTimes(1);
  });

  it("R639 live, finished, live, finished on one mount counts two", () => {
    const { rerender } = renderHook(({ view }) => useGameStats(view, true), { initialProps: { view: viewWith([]) } });
    rerender({ view: viewWith([], { result: { winner: "p1", reason: "hero-death" } }) });
    expect(readPlayerStats().games).toBe(1);
    rerender({ view: viewWith([]) });
    rerender({ view: viewWith([], { result: { winner: "p2", reason: "hero-death" } }) });
    expect(readPlayerStats()).toMatchObject({ games: 2, wins: 1, losses: 1 });
  });

  it("R639 a new game on the same board starts a log of its own", () => {
    const { rerender } = renderHook(({ view }) => useGameStats(view, true), { initialProps: { view: viewWith([]) } });
    rerender({ view: viewWith([], { result: { winner: "p1", reason: "hero-death" } }) });
    expect(readPlayerStats().games).toBe(1);

    rerender({ view: baseView({ you: emptySide("p1", { hand: [card({ defId: "core-007" })] }) }) });
    rerender({ view: baseView({ result: { winner: "draw", reason: "turn-cap" } }) });
    const stats = readPlayerStats();
    expect(stats).toMatchObject({ games: 2, draws: 1 });
    expect(stats.cards["core-007"]?.seen).toBe(1);
    expect(stats.cards["core-001"]?.seen).toBe(1);
  });
});

describe("R8940000 a game with an id counts however it ends", () => {
  const lost: Partial<PlayerView> = { result: { winner: "p2", reason: "hero-death" } };

  function board(view: PlayerView, gameId = "g-1") {
    return renderHook(({ view: shown }) => useGameStats(shown, true, gameId), { initialProps: { view } });
  }

  /** One sitting on a live board: the views it saw, then closed. */
  function sitting(views: readonly PlayerView[], gameId = "g-1"): void {
    const [first, ...rest] = views;
    if (first === undefined) throw new Error("a sitting needs a view");
    const mounted = board(first, gameId);
    for (const view of rest) mounted.rerender({ view });
    mounted.unmount();
  }

  it("R8940000 a game seen live, closed and reopened already lost counts one game and one loss, and ends the streak", () => {
    const won = board(viewWith([]), "g-0");
    won.rerender({ view: viewWith([], { result: { winner: "p1", reason: "hero-death" } }) });
    expect(readPlayerStats()).toMatchObject({ games: 1, streak: 1 });
    vi.mocked(syncModule.syncPlayerStats).mockClear();

    sitting([viewWith([])]);
    board(viewWith([], lost));
    expect(readPlayerStats()).toMatchObject({ games: 2, losses: 1, streak: 0, bestStreak: 1 });
    expect(syncModule.syncPlayerStats).toHaveBeenCalledTimes(1);
  });

  it("R8940000 opening the counted game again records nothing more and syncs nothing", () => {
    sitting([viewWith([])]);
    board(viewWith([], lost)).unmount();
    // Back from the replay, or opened from the list again.
    board(viewWith([], lost));
    expect(readPlayerStats().games).toBe(1);
    expect(syncModule.syncPlayerStats).toHaveBeenCalledTimes(1);
  });

  it("R8940000 cards played in an earlier sitting are in the totals, and a Created card seen in both sittings counts once", () => {
    const made: Partial<PlayerView> = {
      you: emptySide("p1", { hand: [card({ instanceId: "made-1", defId: "core-002", created: true })] }),
    };
    sitting([viewWith([], made), viewWith([play("core-003")], made)]);
    sitting([viewWith([play("core-003")], made), viewWith([play("core-003"), play("core-004")], made)]);
    board(viewWith([], lost));

    const { cards, games } = readPlayerStats();
    expect(games).toBe(1);
    expect(cards["core-003"]).toMatchObject({ played: 1, playedInLoss: 1 });
    expect(cards["core-004"]).toMatchObject({ played: 1, playedInLoss: 1 });
    expect(cards["core-002"]).toMatchObject({ seen: 1, created: 1 });
  });

  it("R8940000 a finished game never open here while live records nothing", () => {
    board(viewWith([], lost));
    expect(readPlayerStats().games).toBe(0);
    expect(syncModule.syncPlayerStats).not.toHaveBeenCalled();
  });

  it("R8940000 two boards live on one game as it ends count it once, even when the second shows another live view after the first counted", () => {
    const first = board(viewWith([]));
    const second = board(viewWith([]));
    first.rerender({ view: viewWith([], lost) });
    second.rerender({ view: viewWith([play("core-001")]) });
    second.rerender({ view: viewWith([play("core-001")], lost) });
    expect(readPlayerStats()).toMatchObject({ games: 1, losses: 1 });
    expect(syncModule.syncPlayerStats).toHaveBeenCalledTimes(1);
  });

  it("R8940000 a live view after the board counted its game does not count it again", () => {
    const { rerender } = board(viewWith([]));
    rerender({ view: viewWith([], lost) });
    rerender({ view: viewWith([]) });
    rerender({ view: viewWith([], lost) });
    expect(readPlayerStats().games).toBe(1);
  });

  it("R8940000 refused storage counts a game that ends on the open board, and not one first seen over", () => {
    // A game kept while storage still worked: it can no longer be removed, so reopening it must not count it.
    sitting([viewWith([])], "kept");
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("full", "QuotaExceededError");
    });
    board(viewWith([], lost), "kept").unmount();
    board(viewWith([], lost), "unseen").unmount();
    expect(readPlayerStats().games).toBe(0);

    const open = board(viewWith([]), "open");
    open.rerender({ view: viewWith([], lost) });
    expect(readPlayerStats()).toMatchObject({ games: 1, losses: 1 });
  });

  it("R8940000 the other seat's log of the same game is not picked up", () => {
    sitting([viewWith([])]);
    board(viewWith([], { ...lost, viewer: "p2", you: emptySide("p2"), opponent: emptySide("p1") }));
    expect(readPlayerStats().games).toBe(0);
  });
});
