// R8519000, R8519002–R8519004: the card behind the effects in flight, held up from its beat to its last effect
// where the board has no place that draws it. The runner here is the real one, on the page's (faked) timers.

import { CATALOG } from "@jackioh/cards";
import type { GameEvent, PlayerView } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { resetFxSettingsForTests } from "../../fx/settings.ts";
import { __resetSettingsForTests } from "../../settings/store.ts";
import { withCatalog } from "../../test/board.tsx";
import { baseView, emptySide, unit, withEvents } from "../../test/fixtures.ts";
import { legibilityBatch, playBatch, type LegibilityBatch } from "../../test/legibilityClip.ts";
import { createAnimationQueue, type AnimationQueue } from "../animations.ts";
import { CAUSE_FLOOR_MS, type EventCause } from "../causes.ts";
import CardShowcase from "./CardShowcase.tsx";
import { CAUSE_TEXT, SHOWCASE_FADE_MS, SHOWCASE_HOLD_MS, showcaseTestid as T } from "./constants.ts";

const STEP_MS = 50;
const SPELL = "core-010";
const TRAP = "core-041";
const nameOf = (defId: string): string => CATALOG[defId]?.name ?? "";
const TURN: GameEvent = { type: "turnStarted", player: "p2", turn: 4 };

type Seen = { defId: string | null; counter: string | null; kind: string | null; text: string; from: number; to: number };

function advance(ms: number): void {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

/** What is held up now. */
function up(): Omit<Seen, "from" | "to"> | null {
  const root = screen.queryByTestId(T.root);
  if (root === null) return null;
  return {
    defId: root.getAttribute("data-showcase-def"),
    counter: screen.queryByTestId(T.ordinal)?.textContent ?? null,
    kind: root.getAttribute("data-showcase"),
    text: root.textContent ?? "",
  };
}

/** Plays `batch` with the showcase listening, as Game wires them, and lists each thing it held up. */
function play(batch: LegibilityBatch, opts: { reduced?: boolean; until?: number; stepped?: boolean } = {}): { seen: Seen[]; queue: AnimationQueue } {
  const queue = createAnimationQueue({ reducedMotion: opts.reduced ?? false, onShow: () => undefined });
  // R10440001: a board after each event.
  const steps = opts.stepped === true ? batch.fresh.map((_, i) => ({ at: i + 1, view: { ...batch.before } })) : [];
  const tree = (view: PlayerView) => withCatalog(<CardShowcase view={view} queue={queue} />);
  const { rerender } = render(tree(batch.before));
  rerender(tree(batch.after));
  act(() => queue.enqueue(batch.fresh, batch.before, { causes: batch.causes, latest: batch.after, steps }));
  const seen: Seen[] = [];
  for (let t = 0; t < (opts.until ?? Infinity) && (!queue.idle() || up() !== null); t += STEP_MS) {
    const now = up();
    const last = seen.at(-1);
    if (now !== null) {
      if (last !== undefined && last.to === t - STEP_MS && last.defId === now.defId && last.counter === now.counter) last.to = t;
      else seen.push({ ...now, from: t, to: t });
    }
    advance(STEP_MS);
  }
  return { seen, queue };
}

/** The opponent's spell `s1`, played before this batch, hitting `n` of the viewer's Units in it. */
function lateSpell(events: GameEvent[], causes: EventCause[]): LegibilityBatch {
  const units = ["u1", "u2"].map((instanceId) => unit("p1", { instanceId }));
  const before = withEvents(baseView({ you: { ...emptySide("p1"), units: [...units, null, null, null] } as PlayerView["you"] }), [TURN]);
  const after = withEvents(before, [TURN, ...events]);
  return { before, after, fresh: events, causes };
}

beforeEach(() => {
  vi.useFakeTimers();
  resetFxSettingsForTests();
  __resetSettingsForTests();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  resetFxSettingsForTests();
  __resetSettingsForTests();
});

const played = (instanceId: string, defId = SPELL, costPaid = 2): GameEvent => ({ type: "cardPlayed", player: "p2", instanceId, defId, costPaid });
const resolved = (instanceId: string, defId = SPELL): GameEvent => ({ type: "cardResolved", player: "p2", instanceId, defId, permanent: false, costPaid: 2 });
const hit = (sourceId: string, targetId: string): GameEvent => ({ type: "damage", sourceId, targetId, amount: 2, combat: false });

describe("R8519000 the card behind an effect", () => {
  it("R8519000 a source that already left the board shows in the showcase", () => {
    const events = [played("s1"), hit("s1", "u1"), hit("s1", "u2"), resolved("s1")];
    const batch = lateSpell(events, [{}, { sourceId: "s1", parent: 0 }, { sourceId: "s1", parent: 0 }, {}]);
    const own: LegibilityBatch = { ...batch, fresh: events.map((event) => (event.type === "cardPlayed" || event.type === "cardResolved" ? { ...event, player: "p1" } : event)) };
    const mine = { ...own, after: withEvents(own.before, [TURN, ...own.fresh]) };
    const { seen, queue } = play(mine);
    expect(seen.map(({ defId, kind }) => ({ defId, kind })), "the viewer's own spell, once").toEqual([{ defId: SPELL, kind: "cause" }]);
    expect(seen[0]?.text).toContain(nameOf(SPELL));
    expect(queue.idle()).toBe(true);
  });

  it("R8519000 a play already held up is kept up for its effects, never shown twice", () => {
    const events = [played("s1"), hit("s1", "u1"), hit("s1", "u2"), resolved("s1")];
    const { seen } = play(lateSpell(events, [{}, { sourceId: "s1", parent: 0 }, { sourceId: "s1", parent: 0 }, {}]));
    expect(seen.map(({ defId, kind }) => ({ defId, kind }))).toEqual([{ defId: SPELL, kind: "played" }]);
    expect((seen[0]?.to ?? 0) - (seen[0]?.from ?? 0)).toBeGreaterThanOrEqual(SHOWCASE_HOLD_MS - SHOWCASE_FADE_MS);
  });

  it.each([false, true])("R8519000 a press puts it away for the rest of its cause, the board stepping on (R10440001) %s", (stepped) => {
    const events = [played("s1"), hit("s1", "u1"), hit("s1", "u2"), hit("s1", "u1"), resolved("s1")];
    const caused: EventCause = { sourceId: "s1", parent: 0 };
    const { queue } = play(lateSpell(events, [{}, caused, caused, caused, {}]), { until: 800, stepped });
    expect(up()?.defId).toBe(SPELL);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(up()).toBeNull();
    for (let i = 0; i < 100 && !queue.idle(); i += 1) {
      advance(STEP_MS);
      expect(up()).toBeNull();
    }
    expect(queue.idle()).toBe(true);
  });
});

describe("R8519002 R8519003 a Radiant Jogg's Box", () => {
  it.each([false, true])("R8519002 every card it casts is held up in order with its counter, reduced motion %s", (reduced) => {
    const batch = legibilityBatch("joggs-box");
    const casts = play(batch, { reduced }).seen.filter((held) => held.counter !== null);
    expect(casts.map((held) => held.counter)).toEqual(Array.from({ length: 16 }, (_, i) => `${String(i + 1)}/16`));
    const [box, ...rest] = batch.fresh.flatMap((event) => (event.type === "cardPlayed" ? [event.defId === "hidden" ? null : event.defId] : []));
    expect(box).toBe("classicplus-047");
    expect(casts.map((held) => held.defId)).toEqual(rest);
    for (const held of casts) expect(held.to - held.from + STEP_MS, held.counter ?? "").toBeGreaterThanOrEqual(CAUSE_FLOOR_MS);
  });

  it("R8519003 under reduced motion a Trap's reveal is held up once, with its effects' beat", () => {
    const events: GameEvent[] = [{ type: "trapFired", controller: "p2", instanceId: "t1", defId: TRAP, row: "backrow", lane: 0 } as GameEvent, hit("t1", "u1")];
    const { seen } = play(lateSpell(events, [{}, { sourceId: "t1", parent: 0 }]), { reduced: true });
    expect(seen.map(({ defId, kind }) => ({ defId, kind }))).toEqual([{ defId: TRAP, kind: "trap" }]);
  });
});

describe("R8519004 a card the viewer may not read", () => {
  it.each([false, true])("R8519004 a hidden cast and a hidden trap show a card back and no name, reduced motion %s", (reduced) => {
    const events: GameEvent[] = [
      played("box", "classicplus-047"),
      played("hidden", "hidden", 0),
      hit("box", "u1"),
      resolved("hidden", "hidden"),
      resolved("box", "classicplus-047"),
      { type: "trapFired", controller: "p2", instanceId: "hidden", defId: "hidden", row: "backrow", lane: 0 } as GameEvent,
      { type: "drawn", player: "p2" } as unknown as GameEvent,
    ];
    const batch = lateSpell(events, [{}, { sourceId: "box", parent: 0 }, {}, {}, {}, {}, {}]);
    const queue = createAnimationQueue({ reducedMotion: reduced });
    const tree = (view: PlayerView) => withCatalog(<CardShowcase view={view} queue={queue} />);
    const { rerender } = render(tree(batch.before));
    rerender(tree(batch.after));
    act(() => queue.enqueue(batch.fresh, batch.before, { causes: batch.causes, latest: batch.after }));
    const kinds = new Set<string>();
    for (let t = 0; t < 12_000 && (!queue.idle() || up() !== null); t += STEP_MS) {
      const back = screen.queryByTestId(T.back);
      const root = screen.queryByTestId(T.root);
      const kind = root?.getAttribute("data-showcase") ?? null;
      if (kind === "multicast" || kind === "trap") {
        kinds.add(kind);
        expect(back, `${kind} is a back`).not.toBeNull();
        expect(root?.hasAttribute("data-showcase-def")).toBe(false);
        expect(screen.queryByTestId(T.name)).toBeNull();
      }
      // The hit after the hidden cast has no cause, so nobody says a hidden card did it.
      expect(root?.textContent ?? "").not.toContain(CAUSE_TEXT.unknown);
      advance(STEP_MS);
    }
    expect(kinds).toEqual(new Set(["multicast", "trap"]));
  });

  const kill = { type: "destroyed", instanceId: "u1", defId: "core-001", owner: "p1", controller: "p1" } as unknown as GameEvent;
  const KILLS: [string, GameEvent[], EventCause[]][] = [
    ["hit", [hit("hidden", "u1"), kill], [{}, { parent: 0, depth: 1 }]],
    [
      "attack",
      [{ type: "attackDeclared", attackerId: "hidden", targetId: "u1", forced: false }, { ...hit("hidden", "u1"), combat: true } as GameEvent, kill],
      [{}, {}, { parent: 1, depth: 1 }],
    ],
  ];
  it.each(KILLS.flatMap(([name, events, causes]) => [false, true].map((reduced) => ({ name, events, causes, reduced }))))(
    "R8519004 a kill by a hidden card's $name gets no beat, no mark and no card held up, reduced motion $reduced",
    ({ events, causes, reduced }) => {
      const batch = lateSpell(events, causes);
      const { entries } = playBatch(batch, { reduced });
      expect(entries.filter((entry) => entry.beat !== undefined || entry.cause !== undefined)).toEqual([]);
      expect(entries).toEqual(playBatch(batch, { reduced, causes: false }).entries);
      expect(play(batch, { reduced }).seen).toEqual([]);
    },
  );
});
