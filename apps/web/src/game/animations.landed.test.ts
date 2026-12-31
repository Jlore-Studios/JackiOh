// Issue #8515: a Unit summoned to attack at once (Rush Token Launcher's token) plays its attack
// through its real card face. Every entry of a batch is planned against the pre-batch view, so without
// a stand-in the token's `attackDeclared`, `damage` and `destroyed` entries have no frames and the board
// has no element to move.

import type { GameEvent, PlayerView } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import { HIDDEN_ID, planEntries, withBuffed, withLanded, type LandedUnit } from "./animations.ts";
import { createPlayTracker } from "./runs.ts";
import { testid } from "./contract.ts";
import { createLandedResolver } from "./slamResolver.ts";
import type { CardLookup } from "./catalog.ts";
import { baseView, emptySide, unit } from "../test/fixtures.ts";

const TOKEN = "t1";
const FOE = "e1";
const LAUNCHER = "launcher1";

function preView(): PlayerView {
  const foe = unit("p2", { instanceId: FOE, defId: "core-008", attack: 4, health: 4, maxHealth: 4 });
  return baseView({
    you: emptySide("p1", { units: [null, null, null, null, null] }),
    opponent: emptySide("p2", { units: [foe, null, null, null, null] }),
  });
}

function summoned(): GameEvent {
  return { type: "summoned", player: "p1", instanceId: TOKEN, defId: "core-t-rush", row: "units", lane: 1, sourceId: LAUNCHER };
}

function attack(): GameEvent {
  return { type: "attackDeclared", attackerId: TOKEN, targetId: FOE, forced: true };
}

function hitTarget(): GameEvent {
  return { type: "damage", sourceId: TOKEN, targetId: FOE, amount: 3, combat: true };
}

function hitBack(): GameEvent {
  return { type: "damage", sourceId: FOE, targetId: TOKEN, amount: 4, combat: true };
}

function died(): GameEvent {
  return { type: "destroyed", instanceId: TOKEN, defId: "core-t-rush", owner: "p1", controller: "p1", attack: 3, maxHealth: 3, killerId: FOE };
}

const catalog: CardLookup = () => ({ name: "Rush Token", type: "Unit", text: "", tags: [], attack: 3, health: 3 });

function plan(events: GameEvent[], pre: PlayerView, newest: PlayerView): ReturnType<typeof planEntries> {
  return planEntries(events, pre, false, createPlayTracker(), () => false, () => null, createLandedResolver(() => newest, () => catalog));
}

describe("issue #8515 a summoned Unit that attacks is on the entry's view", () => {
  it("the token lunges, takes the hit back and dies on its own card", () => {
    const pre = preView();
    const newest = baseView({
      you: emptySide("p1", { units: [null, null, null, null, null] }),
      opponent: emptySide("p2", { units: [unit("p2", { instanceId: FOE, defId: "core-008", attack: 4, health: 1, maxHealth: 4 }), null, null, null, null] }),
    });
    const events = [summoned(), attack(), hitTarget(), hitBack(), died()];
    const entries = plan(events, pre, newest);

    const attacked = entries.find((entry) => entry.type === "attackDeclared");
    expect(attacked?.frames.get(testid.card(TOKEN))).toBe("attackDeclared");
    expect(attacked?.view.you.units[0]?.instanceId).toBe(TOKEN);
    expect(attacked?.landed?.[0]).toMatchObject({ instanceId: TOKEN, side: "you", row: "units", lane: 1 });
    // The stand-in is drawn from the printed face because the token died before the newest view.
    expect(attacked?.landed?.[0]?.unit.defId).toBe("core-t-rush");

    const back = entries.find((entry) => entry.type === "damage" && entry.events.some((e) => e.type === "damage" && e.targetId === TOKEN));
    expect(back?.frames.get(testid.card(TOKEN))).toBe("damage");

    const gone = entries.find((entry) => entry.type === "destroyed");
    // The destroy still marks the card (not the pile) because the stand-in view holds it.
    expect(gone?.frames.get(testid.card(TOKEN))).toBe("destroyed");
    expect(gone?.landed?.[0]?.instanceId).toBe(TOKEN);
  });

  it("a surviving token stays on its own Unit from the newest view", () => {
    const pre = preView();
    const stood = unit("p1", { instanceId: TOKEN, defId: "core-t-rush", attack: 3, health: 1, maxHealth: 3 });
    const newest = baseView({
      you: emptySide("p1", { units: [stood, null, null, null, null] }),
      opponent: emptySide("p2", { units: [unit("p2", { instanceId: FOE, defId: "core-008", attack: 4, health: 1, maxHealth: 4 }), null, null, null, null] }),
    });
    const entries = plan([summoned(), attack(), hitTarget()], pre, newest);

    const attacked = entries.find((entry) => entry.type === "attackDeclared");
    expect(attacked?.frames.get(testid.card(TOKEN))).toBe("attackDeclared");
    // The surviving Unit is the newest view's own object, with its standing stats.
    expect(attacked?.landed?.[0]?.unit).toBe(stood);
  });

  it("an Animated card that attacks stands in the unit lane it wakes in", () => {
    const woke: GameEvent = { type: "animated", player: "p1", instanceId: TOKEN, defId: "core-t-rush", backrowLane: 2, unitLane: 4 };
    const pre = preView();
    const attacked = plan([woke, attack()], pre, pre).find((entry) => entry.type === "attackDeclared");
    expect(attacked?.landed?.[0]).toMatchObject({ instanceId: TOKEN, side: "you", row: "units", lane: 4 });
    expect(attacked?.view.you.units.map((unit) => unit?.instanceId ?? null)).toEqual([null, null, null, TOKEN, null]);
  });

  it("a summon nothing attacks with plans as before", () => {
    const pre = preView();
    const newest = baseView({
      you: emptySide("p1", { units: [unit("p1", { instanceId: TOKEN, defId: "core-t-rush" }), null, null, null, null] }),
      opponent: emptySide("p2", { units: [unit("p2", { instanceId: FOE, defId: "core-008" }), null, null, null, null] }),
    });
    const events: GameEvent[] = [summoned()];
    const plain = planEntries(events, pre, false);
    const withStandIn = plan(events, pre, newest);
    expect(withStandIn).toEqual(plain);
    expect(withStandIn.every((entry) => entry.landed === undefined)).toBe(true);
  });

  it("an opponent's hidden summon draws only the sentinel (R97)", () => {
    const pre = preView();
    const newest = preView();
    const hiddenSummon: GameEvent = { type: "summoned", player: "p2", instanceId: HIDDEN_ID, defId: HIDDEN_ID, row: "units", lane: 2 };
    const hiddenAttack: GameEvent = { type: "attackDeclared", attackerId: HIDDEN_ID, targetId: "y1", forced: true };
    const entries = plan([hiddenSummon, hiddenAttack], pre, newest);
    expect(entries.every((entry) => entry.landed === undefined)).toBe(true);
    const attacked = entries.find((entry) => entry.type === "attackDeclared");
    expect(attacked?.frames.size ?? 0).toBe(0);
  });

  it("an occupied lane is not overlaid", () => {
    const blocked = unit("p1", { instanceId: "y1", defId: "core-004" });
    const pre = baseView({
      you: emptySide("p1", { units: [blocked, null, null, null, null] }),
      opponent: emptySide("p2", { units: [unit("p2", { instanceId: FOE, defId: "core-008" }), null, null, null, null] }),
    });
    const newest = baseView({
      you: emptySide("p1", { units: [blocked, null, null, null, null] }),
      opponent: emptySide("p2", { units: [unit("p2", { instanceId: FOE, defId: "core-008" }), null, null, null, null] }),
    });
    const entries = plan([summoned(), attack()], pre, newest);
    expect(entries.every((entry) => entry.landed === undefined)).toBe(true);
    const attacked = entries.find((entry) => entry.type === "attackDeclared");
    expect(attacked?.frames.size ?? 0).toBe(0);
    // The standing Unit keeps its lane: the overlay never replaces or stacks.
    expect(attacked?.view.you.units[0]?.instanceId).toBe("y1");
  });
});

describe("issue #8515 withLanded", () => {
  const stands = (side: "you" | "opponent", lane: number, instanceId = TOKEN): LandedUnit => ({
    instanceId,
    side,
    row: "units",
    lane,
    unit: unit(side === "you" ? "p1" : "p2", { instanceId }),
  });
  const ids = (view: PlayerView): (string | null)[][] =>
    [view.you, view.opponent].map((side) => side.units.map((unit) => unit?.instanceId ?? null));

  it("lays each stand-in on its own side's empty lane, the last included, and leaves the base as it was", () => {
    const base = preView();
    const laid = withLanded(base, [stands("you", 1), stands("you", 5, "t5"), stands("opponent", 2, "t2")]);
    expect(ids(laid)).toEqual([
      [TOKEN, null, null, null, "t5"],
      [FOE, "t2", null, null, null],
    ]);
    expect(ids(base)).toEqual([
      [null, null, null, null, null],
      [FOE, null, null, null, null],
    ]);
  });

  it("returns the base itself when nothing lands: no stand-in, a taken lane or one off the board", () => {
    const base = preView();
    for (const landed of [[], [stands("opponent", 1)], [stands("you", 0)], [stands("you", 6)]]) {
      expect(withLanded(base, landed)).toBe(base);
    }
    expect(base.you.units).toHaveLength(5);
  });
});

describe("R10354003 withBuffed", () => {
  it("R10354003 a card stands at what the changes shown so far make of it, and its view is left as it was", () => {
    const base = preView();
    const foe = base.opponent.units[0];
    if (foe == null) throw new Error("no Unit");
    const shown = withBuffed(base, [
      { type: "buffed", instanceId: foe.instanceId, attack: -foe.attack - 1, health: 2 },
      { type: "buffed", instanceId: "elsewhere", attack: 5, health: 5 },
    ]);
    expect(shown.opponent.units[0]).toEqual({ ...foe, attack: 0, health: foe.health + 2, maxHealth: foe.maxHealth + 2 });
    expect(base.opponent.units[0]).toBe(foe);
    expect(withBuffed(base, [])).toBe(base);
  });
});
