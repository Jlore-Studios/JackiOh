// R10440001 against the real engine (WebAssembly): what the board draws while a long chain plays, read off the
// page after each cast. The boards it is held to are the engine's own of each moment (R10440000), whose life
// the test counts again from the events alone.

import type { Action, ActionBody, GameEvent, PlayerId, PlayerView } from "@jackioh/shared";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { devDeck, realPort } from "../audio/test/realGame.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { withCatalog } from "../test/board.tsx";
import type { SandboxOp } from "../wire/generated/SandboxOp.ts";
import type * as Animations from "./animations.ts";
import { newEventsSince, spanMs, type AnimationEntry, type AnimationQueue } from "./animations.ts";
import { testid, type Side } from "./contract.ts";
import Game from "./Game.tsx";
import { stepBy, trailOf, type TrailStep } from "./trail.ts";

/** The board's own queue, so a sample knows which entry is on. */
const held = vi.hoisted(() => ({ queue: null as AnimationQueue | null }));

vi.mock("./animations.ts", async (original) => {
  const real = await original<typeof Animations>();
  return {
    ...real,
    createAnimationQueue: (options?: Animations.AnimationQueueOptions) => {
      held.queue = real.createAnimationQueue(options);
      return held.queue;
    },
  };
});

const SEATS = ["p1", "p2"] as const;
const SIDES = ["you", "opponent"] as const;
const BOX = "classicplus-047";
const ENIGMATA = "stinkyscapeplus-t-the-enigmata";
const DRONE = "felinorsvshumans-140";
const HIT_JOB = "core-016";
const VANILLA = "core-008";
const TRAP = "traininggrounds-013";

/** How much further to wait for an entry that has not ended on its time. */
const LATE_MS = 5;
const LOOKS_MAX = 1_000;
/** For a test that plays a whole chain on the real page. */
const CHAIN = { timeout: 20_000 } as const;
/** The most events of the Box watched: it is played on the page four times. */
const SHORT_BOX = 110;

const port = realPort();

type Seats = Record<PlayerId, PlayerView>;
type Played = { before: Seats; after: Seats };
/** `ends`: the action watched is the turn's end after the play. */
type Setup = { seed: string; ops: SandboxOp[]; play: string; on?: { player: PlayerId; lane: number }; ends?: boolean };

const spawn = (player: PlayerId, defId: string, to: Extract<SandboxOp, { kind: "spawn" }>["to"]): SandboxOp => ({ kind: "spawn", player, defId, to });
const unitAt = (player: PlayerId, defId: string, lane: number): SandboxOp => spawn(player, defId, { zone: "field", row: "units", lane });

/** p1 plays `play` in a sandbox game at its main phase, after `ops`. */
function played({ seed, ops, play, on, ends = false }: Setup): Played {
  const deck = devDeck("cheap20");
  let state = port.beginGame(port.createGame({ seed, decks: [deck, deck], sandbox: true } as Parameters<typeof port.createGame>[0])).state;
  let nonce = 0;
  const raw = (player: PlayerId, body: ActionBody): void => {
    nonce += 1;
    const result = port.reduce(state, { ...body, playerId: player, nonce: `r10440001-${String(nonce)}` } as Action);
    if (result.error !== undefined) throw new Error(`${player} ${body.type}: ${result.error}`);
    state = result.state;
  };
  const views = (): Seats => ({ p1: port.viewFor(state, "p1"), p2: port.viewFor(state, "p2") });
  for (let step = 0; step < 40; step += 1) {
    const view = port.viewFor(state, "p1");
    if (view.active === "p1" && view.phase === "main" && view.pending === null) break;
    const who = SEATS.find((seat) => port.legalActions(state, seat).some((a) => a.type !== "concede" && a.type !== "offerDraw"));
    if (who === undefined) break;
    const legal = port.legalActions(state, who);
    const hand = port.viewFor(state, who).you.hand;
    if (legal.some((a) => a.type === "mulligan")) raw(who, { type: "mulligan", keep: Array.isArray(hand) ? hand.map((c) => c.instanceId) : [] });
    else raw(who, legal.find((a) => a.type === "answer") ?? { type: "endTurn" });
  }
  for (const op of [{ kind: "setMana", player: "p1", current: 10, max: 10 } as const, ...ops, spawn("p1", play, { zone: "hand" })]) raw("p1", { type: "sandbox", op });
  let before = views();
  const hand = before.p1.you.hand;
  const card = Array.isArray(hand) ? hand.findLast((c) => c.defId === play) : undefined;
  const target = on === undefined ? undefined : before[on.player].you.units[on.lane - 1]?.instanceId;
  const body = port
    .legalActions(state, "p1")
    .find((a) => a.type === "play" && a.instanceId === card?.instanceId && (target === undefined || JSON.stringify(a.targets).includes(`"${target}"`)));
  if (body === undefined) throw new Error(`no play of ${play}`);
  raw("p1", body);
  if (ends) {
    before = views();
    raw("p1", { type: "endTurn" });
  }
  return { before, after: views() };
}

/** The first of the seeds `setup` makes whose play is as `wanted`. */
function playedWhere(setup: (seed: string) => Setup, wanted: (game: Played) => boolean): Played {
  for (let n = 0; n < 60; n += 1) {
    const game = played(setup(`r10440001-${String(n)}`));
    if (wanted(game)) return game;
  }
  throw new Error("no seed plays so");
}

type Seen = Record<Side, { life: number; deck: number; graveyard: number; units: (string | null)[] }>;

const numberIn = (id: string): number => Number((screen.getByTestId(id).textContent ?? "").replace(/\D/g, ""));

function onPage(): Seen {
  const seen = (side: Side): Seen[Side] => ({
    life: Number(screen.getByTestId(testid.hero(side)).querySelector("[data-health]")?.getAttribute("data-health")),
    deck: numberIn(`library-count-${side}`),
    graveyard: numberIn(`graveyard-count-${side}`),
    units: [1, 2, 3, 4, 5].map((lane) => screen.getByTestId(testid.zone(side, "units", lane)).querySelector("[data-def-id]")?.getAttribute("data-testid") ?? null),
  });
  return { you: seen("you"), opponent: seen("opponent") };
}

function told(view: PlayerView): Seen {
  const seen = (side: Side): Seen[Side] => ({
    life: view[side].hero.health,
    deck: view[side].libraryCount,
    graveyard: view[side].graveyard.length,
    units: view[side].units.map((unit) => (unit === null ? null : testid.card(unit.instanceId))),
  });
  return { you: seen("you"), opponent: seen("opponent") };
}

/** The page as an entry began: its first event, and whether it is a cast. */
type Sample = { event: GameEvent; cast: boolean; seen: Seen };

type Watching = {
  /** Called as each cast and each death begins. */
  each?: (container: HTMLElement) => void;
  /** Stop at the first entry past this many events. */
  until?: number;
};

/** Plays `game` on `seat`'s board and looks at the page as each cast and each death begins. */
function watch(game: Played, seat: PlayerId, { each, until }: Watching = {}) {
  const before = game.before[seat];
  const after = game.after[seat];
  const fresh = newEventsSince(before.events, after.events);
  const legal: ActionBody[] = [{ type: "endTurn" }];
  const board = (view: PlayerView) => withCatalog(<Game view={view} legal={legal} onAction={() => undefined} />);
  const { rerender, container } = render(board(before));
  const samples: Sample[] = [];
  rerender(board(after));
  const isPast = (entry: AnimationEntry): boolean => until !== undefined && entry.events.some((event) => fresh.indexOf(event) >= until);
  const isLook = (entry: AnimationEntry): boolean => entry.cast !== undefined || entry.events[0]?.type === "destroyed";
  const next = (): AnimationEntry | null => held.queue?.inFlight() ?? null;
  for (let looks = 0, entry = next(); entry !== null && !isPast(entry) && looks < LOOKS_MAX; entry = next(), looks += 1) {
    const [event] = entry.events;
    if (event !== undefined && isLook(entry)) samples.push({ event, cast: entry.cast !== undefined, seen: onPage() });
    each?.(container);
    // The page is drawn once for each look: what plays between two is one act.
    act(() => {
      let on: AnimationEntry | null = entry;
      do {
        const played = on;
        vi.advanceTimersByTime(spanMs(played));
        while (next() === played) vi.advanceTimersByTime(LATE_MS);
        on = next();
      } while (on !== null && !isLook(on) && !isPast(on));
    });
  }
  if (until === undefined) expect(held.queue?.inFlight(), "the chain has played out").toBeNull();
  return { before, after, fresh, samples, steps: trailOf(after, fresh, before), end: onPage() };
}

/** `side`'s life after `events`, counted from the damage and healing alone. */
function lifeAfter(before: PlayerView, side: Side, events: readonly GameEvent[]): number {
  const hero = `hero-${before[side].player}`;
  return events.reduce(
    (life, event) => (event.type === "damage" && event.targetId === hero ? life - event.amount : event.type === "healed" && event.targetId === hero ? life + event.amount : life),
    before[side].hero.health,
  );
}

const resolvedAt = (events: readonly GameEvent[], defId?: string): number[] =>
  events.flatMap((event, at) => (event.type === "cardResolved" && (defId === undefined || event.defId === defId) ? [at + 1] : []));

const boardBy = (steps: readonly TrailStep[], events: number): Seen => {
  const step = stepBy(steps, events);
  if (step === null) throw new Error(`no step by event ${String(events)}`);
  return told(step.view);
};

/** Each later cast's start: the casts over by then, how many of them the page did not show yet, and the page. */
function atEachCast(run: ReturnType<typeof watch>): { over: number; behind: number; seen: Seen }[] {
  const ends = resolvedAt(run.fresh);
  return run.samples.flatMap((sample) => {
    if (!sample.cast) return [];
    const start = run.fresh.indexOf(sample.event);
    const over = ends.filter((end) => end <= start);
    if (over.length === 0) return [];
    const drawn = JSON.stringify(sample.seen);
    if (drawn === JSON.stringify(boardBy(run.steps, start))) return [{ over: start, behind: 0, seen: sample.seen }];
    const shown = over.findLastIndex((end) => JSON.stringify(boardBy(run.steps, end)) === drawn);
    return [{ over: start, behind: over.length - 1 - shown, seen: sample.seen }];
  });
}

const boxGame = (seed: string): Setup => ({
  seed,
  play: BOX,
  ops: [unitAt("p1", VANILLA, 1), unitAt("p2", VANILLA, 2), spawn("p2", TRAP, { zone: "field", row: "backrow", lane: 1 })],
});

const enigmataGame = (seed: string): Setup => ({ seed, play: ENIGMATA, ends: true, ops: [{ kind: "setHero", player: "p1", health: 60 }, { kind: "setHero", player: "p2", health: 60 }] });

/** The Box the tests watch: short, both seats' life told by its damage and healing, and p2's turn after it. */
let box: Played | null = null;
function boxPlayed(): Played {
  box ??= playedWhere(boxGame, (game) => {
    const { before, after } = game;
    const fresh = newEventsSince(before.p1.events, after.p1.events);
    const tells = SIDES.every((side) => lifeAfter(before.p1, side, fresh) === after.p1[side].hero.health);
    const lastCast = fresh.findLastIndex((event) => event.type === "cardPlayed");
    const moves = SIDES.some((side) => lifeAfter(before.p1, side, fresh.slice(0, lastCast)) !== before.p1[side].hero.health);
    return after.p2.active === "p2" && after.p2.result === null && after.p2.pending === null && tells && moves && fresh.length <= SHORT_BOX && hiddenThroughout(before, after).length > 1;
  });
  return box;
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  window.localStorage.clear();
  __resetSettingsForTests();
});

describe("R10440001 the board keeps up with a chain", () => {
  it("R10440001 a Jogg's Box moves the board after each cast", CHAIN, () => {
    const run = watch(boxPlayed(), "p1");
    const casts = atEachCast(run);
    expect(casts.length).toBeGreaterThan(5);
    for (const { over, behind, seen } of casts) {
      expect(behind, `every cast over by event ${String(over)} is on the board`).toBe(0);
      for (const side of SIDES) expect(seen[side].life, `${side} at event ${String(over)}`).toBe(lifeAfter(run.before, side, run.fresh.slice(0, over)));
    }
    const start = told(run.before);
    const last = casts.at(-1)?.seen;
    expect(SIDES.some((side) => last?.[side].life !== start[side].life), "life moved before the end").toBe(true);
    expect(last?.you.graveyard).toBeGreaterThan(start.you.graveyard);
    expect(new Set(casts.map(({ seen }) => JSON.stringify(seen))).size, "and kept moving").toBeGreaterThan(4);
    expect(run.end).toEqual(told(run.after));
  });

  it("R10440001 the third Enigmata Box is no further behind than the first", CHAIN, () => {
    const boxesOf = ({ before, after }: Played): number[] => resolvedAt(newEventsSince(before.p1.events, after.p1.events), BOX);
    const game = playedWhere(enigmataGame, (chain) => boxesOf(chain).length >= 3);
    const boxes = boxesOf(game);
    // Low graphics leaves out only what is drawn over the board, so it keeps up there too, and plays sooner here.
    writeSettings({ lowGraphics: true });
    const run = watch(game, "p1", { until: boxes[2] });
    const casts = atEachCast(run);
    const behindIn = (box: number): number => {
      const own = casts.filter(({ over }) => over > (boxes[box - 1] ?? 0) && over <= (boxes[box] ?? 0));
      expect(own.length, `casts seen in Box ${String(box + 1)}`).toBeGreaterThan(3);
      return Math.max(...own.map(({ behind }) => behind));
    };
    expect(behindIn(0)).toBe(0);
    expect(behindIn(2)).toBeLessThanOrEqual(behindIn(0));
  });

  it("R10440001 a chain of Deaths clears each Unit as it dies", () => {
    const game = played({
      seed: "r10440001-deaths",
      play: HIT_JOB,
      ops: [unitAt("p1", DRONE, 1), unitAt("p2", DRONE, 1), unitAt("p2", DRONE, 2)],
      on: { player: "p2", lane: 1 },
    });
    const run = watch(game, "p1");
    const deaths = run.fresh.flatMap((event, at) => (event.type === "destroyed" ? [{ at, id: testid.card(event.instanceId) }] : []));
    expect(deaths).toHaveLength(3);
    const stands = (seen: Seen, id: string): boolean => SIDES.some((side) => seen[side].units.includes(id));
    deaths.forEach(({ at, id }, n) => {
      const dying = run.samples.find(({ event }) => event === run.fresh[at]);
      if (dying === undefined) throw new Error(`death ${String(n + 1)} has no entry`);
      expect(stands(dying.seen, id), `Unit ${String(n + 1)} is there to die`).toBe(true);
      for (const gone of deaths.slice(0, n)) expect(stands(dying.seen, gone.id), "those before it are not").toBe(false);
    });
    expect(run.end).toEqual(told(run.after));
  });

  it("R10440001 no move is offered until the newest view shows", () => {
    // The Box ends p1's turn, so its last act is to give p2 one.
    const button = (container: HTMLElement): string | null => container.querySelector("[data-turn-state]")?.getAttribute("data-turn-state") ?? null;
    const states: (string | null)[] = [];
    watch(boxPlayed(), "p2", { each: (container) => states.push(button(container)) });
    expect(states.length).toBeGreaterThan(8);
    expect(states.filter((state) => state !== "enemy" && state !== "locked"), "while it plays").toEqual([]);
    expect(["ready", "waiting"], "and once it has").toContain(button(document.body));
  });

  it("R10440001 the opponent's seat sees no hidden card between casts", () => {
    const game = boxPlayed();
    const hidden = hiddenThroughout(game.before, game.after);
    let looks = 0;
    const run = watch(game, "p2", {
      each: (container) => {
        looks += 1;
        for (const id of hidden) expect(container.querySelector(`[data-testid="${testid.card(id)}"]`), `${id} on the page`).toBeNull();
      },
    });
    expect(looks).toBeGreaterThan(8);
    expect(run.steps.length).toBeGreaterThan(8);
    for (const { view } of run.steps) {
      const text = JSON.stringify({ you: view.you, opponent: view.opponent });
      for (const id of hidden) expect(text.includes(`"${id}"`), `${id} in a step`).toBe(false);
      expect(Array.isArray(view.opponent.hand), "a hand is a count").toBe(false);
    }
  });

  it("R10440001 under reduced motion the board ends on the newest view", () => {
    writeSettings({ reduceMotion: true });
    const run = watch(boxPlayed(), "p1");
    for (const { behind } of atEachCast(run)) expect(behind).toBe(0);
    expect(run.end).toEqual(told(run.after));
  });
});

/** p1's cards that sat in its hand from before the play to its end, which p2 may never read. */
function hiddenThroughout(before: Seats, after: Seats): string[] {
  const hand = (view: PlayerView): string[] => (Array.isArray(view.you.hand) ? view.you.hand.map((card) => card.instanceId) : []);
  const still = new Set(hand(after.p1));
  const public2 = JSON.stringify(after.p2);
  return hand(before.p1).filter((id) => still.has(id) && !public2.includes(`"${id}"`));
}
