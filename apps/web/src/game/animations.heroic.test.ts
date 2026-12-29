// R10019000: a Heroic ability's entry holds its pop-up's time, before its own effects.

import type { GameEvent } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import { baseView, unit, withEvents } from "../test/fixtures.ts";
import {
  BURST_BUDGET_MS,
  HEROIC_OPTION_MS,
  MIN_ENTRY_MS,
  createAnimationQueue,
  heroicAbilityOf,
  planEntries,
  type AnimationEntry,
} from "./animations.ts";

const HERO = "vainglorious-044";
const cue = (option: string, mighty = false): GameEvent => ({
  type: "heroicOption",
  player: "p2",
  instanceId: "h1",
  defId: HERO,
  option,
  ...(mighty ? { mighty: true } : {}),
});
const hit = (amount: number): GameEvent => ({ type: "damage", sourceId: "h1", targetId: "hero-p1", amount, combat: false });
const lost = (amount: number): GameEvent => ({ type: "healthLost", player: "p1", amount });

const MIGHTY: GameEvent[] = ["a", "b", "c", "d"].flatMap((option) => [cue(option, true), hit(1), lost(1), hit(2), lost(2)]);

/** The entries a queue plays, in order, with the time each is scheduled for. */
function played(events: GameEvent[], settings: { speed: number; motion: "system" | "reduce" } = { speed: 1, motion: "system" }) {
  const timers: (() => void)[] = [];
  const entries: AnimationEntry[] = [];
  const queue = createAnimationQueue({ reducedMotion: false, settings: () => settings, schedule: (fn) => void timers.push(fn) });
  queue.subscribeSignals((signal) => {
    if (signal.kind === "start" || signal.kind === "still") entries.push(signal.entry);
  });
  queue.enqueue(events, withEvents(baseView(), []));
  while (timers.length > 0) timers.shift()?.();
  return entries;
}

describe("R10019000 the Heroic pop-up's entry", () => {
  it("R10019000 each ability's entry comes before its own effects and keeps its whole time", () => {
    const entries = played(MIGHTY);
    const heroes = entries.filter((entry) => entry.heroic === true);
    expect(heroes.map((entry) => entry.events[0])).toEqual([cue("a", true), cue("b", true), cue("c", true), cue("d", true)]);
    for (const entry of heroes) expect(entry.durationMs).toBe(HEROIC_OPTION_MS);
    // Its own effects follow each cue, up to the next one.
    const at = heroes.map((entry) => entries.indexOf(entry));
    expect(at[0]).toBe(0);
    for (let i = 0; i < at.length - 1; i += 1) {
      const own = entries.slice((at[i] ?? 0) + 1, at[i + 1]).flatMap((entry) => entry.events);
      expect(own).toEqual([hit(1), lost(1), hit(2), lost(2)]);
    }
  });

  it("R10019000 the effects between two pop-ups are not squeezed to the floor", () => {
    const entries = played(MIGHTY);
    const rest = entries.filter((entry) => entry.heroic !== true);
    expect(rest.length).toBeGreaterThan(0);
    for (const entry of rest) expect(entry.durationMs).toBeGreaterThan(MIN_ENTRY_MS);
    let segment = 0;
    for (const entry of entries) {
      if (entry.heroic === true) segment = 0;
      else segment += entry.durationMs;
      expect(segment).toBeLessThanOrEqual(BURST_BUDGET_MS);
    }
  });

  it("R10019000 the effects speed scales it and reduced motion zeroes it", () => {
    const fast = played([cue("a")], { speed: 2, motion: "system" });
    expect(fast.map((entry) => entry.durationMs)).toEqual([HEROIC_OPTION_MS / 2]);
    const still = played([cue("a")], { speed: 1, motion: "reduce" });
    expect(still.map((entry) => [entry.heroic, entry.durationMs])).toEqual([[true, 0]]);
  });

  it("R10019000 a cue the view hides holds nothing", () => {
    const hidden: GameEvent = { type: "heroicOption", player: "p2", instanceId: "hidden", defId: "hidden", option: "a" };
    const [entry] = planEntries([hidden], baseView(), false);
    expect([entry?.heroic, entry?.durationMs]).toEqual([undefined, 0]);
  });

  it("R10019000 an Activate holds it only when a Heroic ability granted it", () => {
    const holder = unit("p2", { instanceId: "h1", defId: HERO, heroic: { options: ["wolfsMaw"] } });
    const view = baseView();
    view.opponent.units[0] = holder;
    const activated = (ability: string): GameEvent => ({ type: "activated", player: "p2", instanceId: "h1", defId: HERO, ability });
    expect(heroicAbilityOf(activated("wolfsMaw"), view)?.option).toBe("wolfsMaw");
    expect(heroicAbilityOf(activated("other"), view)).toBeNull();
    expect(heroicAbilityOf(activated("rotatePile"), view)?.option).toBe("ironMandate");
    const [granted] = planEntries([activated("wolfsMaw")], view, false);
    expect([granted?.heroic, granted?.durationMs]).toEqual([true, HEROIC_OPTION_MS]);
  });
});
