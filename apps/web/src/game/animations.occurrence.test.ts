// R97, R385: `newEventsSince` hands the runner only the events its view has not shown yet, found by
// matching the end of the old window against the start of the new one with `sameOccurrence`. R97 judges a
// card by where it sits NOW, so an older event can read differently in the next view: the engine's
// `redactEvent` rewrites some fields with a hidden card's identity, and `REWRITTEN_WITH_IDENTITY` has to
// name each or two copies of one event stop matching and the whole 32-event window is animated again.
// Found by the R318 sweep in animations.window.test.ts (game 57): a `counterChanged` for a Brittle count
// on a card hidden in the old view and readable in the new one.

import type { GameEvent } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import { HIDDEN_ID, newEventsSince, sameOccurrence } from "./animations.ts";

const filler = (n: number): GameEvent => ({ type: "manaChanged", player: "p1", current: n, max: n });

/** [what the engine rewrites, the copy a viewer who may not read the card has, the copy once it may]. */
const PAIRS: readonly (readonly [string, GameEvent, GameEvent])[] = [
  [
    "R385 a Brittle count goes with the card's identity",
    { type: "counterChanged", instanceId: HIDDEN_ID, counter: "brittle", value: -1 },
    { type: "counterChanged", instanceId: "c84", counter: "brittle", value: 2 },
  ],
  [
    "R227 a stolen card's former id goes with its identity",
    { type: "controlChanged", instanceId: HIDDEN_ID, controller: "p1", row: "units", lane: 2 },
    { type: "controlChanged", instanceId: "c84", controller: "p1", row: "units", lane: 2, formerId: "c12" },
  ],
  [
    "R386 a hidden Degrade shows that a card changed, never how",
    { type: "degraded", instanceId: HIDDEN_ID, defId: HIDDEN_ID, change: { kind: "number", key: HIDDEN_ID, delta: 0 } },
    { type: "degraded", instanceId: "c84", defId: "core-004", change: { kind: "stats", attack: -1, health: -1 } },
  ],
  [
    "R386 a hidden Upgrade likewise",
    { type: "upgraded", instanceId: HIDDEN_ID, defId: HIDDEN_ID, change: { kind: "number", key: HIDDEN_ID, delta: 0 } },
    { type: "upgraded", instanceId: "c84", defId: "core-004", change: { kind: "cost", delta: -1 } },
  ],
  [
    "Classic+ #41 a number set outright goes with the card",
    { type: "numberChanged", instanceId: HIDDEN_ID, defId: HIDDEN_ID, key: HIDDEN_ID, value: 0 },
    { type: "numberChanged", instanceId: "c84", defId: "classicplus-041", key: "damage", value: 7 },
  ],
  [
    "R448 a card set face-down announces as a Trap whatever type it is",
    { type: "cardAnnounced", player: "p2", instanceId: HIDDEN_ID, defId: HIDDEN_ID, cardType: "Trap", costPaid: 1, targets: [], faceDown: true },
    { type: "cardAnnounced", player: "p2", instanceId: "c84", defId: "core-018", cardType: "Field Trap", costPaid: 1, targets: [], faceDown: true },
  ],
  [
    // Found by the R318 sweep (game library-43) once the Stinkyscape++ release (#5677) re-dealt its decks: S+ #24
    // set Cloaked, then revealed.
    "R1046 a Cloaked card set face-down hides its X and its Embiggen with its identity",
    { type: "cardPlayed", player: "p1", instanceId: HIDDEN_ID, defId: HIDDEN_ID, costPaid: 1, fromHand: { index: 0, of: 3 } },
    { type: "cardPlayed", player: "p1", instanceId: "c112", defId: "stinkyscapeplus-024", costPaid: 1, x: 2, embiggened: false, formerId: "c90", fromHand: { index: 0, of: 3 } },
  ],
  [
    "R7600000 a played Smoothie's Fruits go with its identity",
    { type: "cardPlayed", player: "p2", instanceId: HIDDEN_ID, defId: HIDDEN_ID, costPaid: 3 },
    {
      type: "cardPlayed",
      player: "p2",
      instanceId: "c40",
      defId: "stinkyscapeplus-017",
      costPaid: 3,
      runs: [
        { defId: "classicplus-065", radiant: false },
        { defId: "classicplus-066", radiant: false },
      ],
    },
  ],
  [
    // Found by the R318 sweep (game hand-1) once #8846's numbers moved its game: a Pierce hit whose source
    // went back to a hidden hand.
    "R2783001 a hit's keyword goes with its source's identity",
    { type: "damage", sourceId: HIDDEN_ID, targetId: "c52", amount: 4, combat: false },
    { type: "damage", sourceId: "c24", targetId: "c52", amount: 4, combat: false, via: "Pierce" },
  ],
  [
    "R2783001 an absorbed hit's likewise",
    { type: "damageAbsorbed", sourceId: HIDDEN_ID, targetId: "c52", absorbed: 4, combat: false },
    { type: "damageAbsorbed", sourceId: "c24", targetId: "c52", absorbed: 4, combat: false, via: "Pierce" },
  ],
  [
    "R2783001 the keyword a Unit came back by goes with its identity",
    { type: "summoned", player: "p2", instanceId: HIDDEN_ID, defId: HIDDEN_ID, row: "units", lane: 2 },
    { type: "summoned", player: "p2", instanceId: "c84", defId: "core-004", row: "units", lane: 2, via: "Reborn" },
  ],
  [
    "R4395001, R4423000 a dead card's face, what it stood as, died as and died by go with its identity",
    { type: "destroyed", instanceId: HIDDEN_ID, defId: HIDDEN_ID, owner: "p2", controller: "p2", attack: 1, maxHealth: 1, killerId: null },
    {
      type: "destroyed",
      instanceId: "c84",
      defId: "core-004",
      owner: "p2",
      controller: "p2",
      attack: 1,
      maxHealth: 1,
      killerId: null,
      radiant: true,
      animated: true,
      diedAs: "Unit",
      via: "Poisonous",
    },
  ],
  [
    "R5355000 a burned card's face goes with its identity",
    { type: "burned", instanceId: HIDDEN_ID, defId: HIDDEN_ID, owner: "p2" },
    { type: "burned", instanceId: "c84", defId: "core-004", owner: "p2", radiant: true },
  ],
];

describe("R97 sameOccurrence matches an event across the view that hid its card and the view that shows it", () => {
  for (const [name, hidden, open] of PAIRS) {
    it(`${name}: in either order`, () => {
      expect(sameOccurrence(hidden, open)).toBe(true);
      expect(sameOccurrence(open, hidden)).toBe(true);
    });

    it(`${name}: newEventsSince still hands the runner only what is new`, () => {
      const fresh = [filler(7), filler(8)];
      const before = [filler(1), hidden, filler(2)];
      const after = [filler(1), open, filler(2), ...fresh];

      expect(newEventsSince(before, after)).toEqual(fresh);
    });
  }

  it("two different events on a readable card are still not the same occurrence", () => {
    const a: GameEvent = { type: "counterChanged", instanceId: "c84", counter: "brittle", value: 2 };
    const b: GameEvent = { type: "counterChanged", instanceId: "c84", counter: "brittle", value: 1 };

    expect(sameOccurrence(a, b)).toBe(false);
  });

  it("a rewritten field is skipped only where the card was hidden: a Brittle count still has to agree between two open copies", () => {
    const open: GameEvent = { type: "counterChanged", instanceId: "c84", counter: "brittle", value: 2 };
    const hiddenOther: GameEvent = { type: "counterChanged", instanceId: HIDDEN_ID, counter: "plague", value: 3 };

    expect(sameOccurrence(open, { ...open })).toBe(true);
    expect(sameOccurrence(open, hiddenOther)).toBe(false);
  });

  it("R2783001 a hit's keyword is skipped only where its source was hidden: two open hits have to agree on it", () => {
    const plain: GameEvent = { type: "damage", sourceId: "c24", targetId: "c52", amount: 4, combat: false };

    expect(sameOccurrence(plain, { ...plain, via: "Pierce" })).toBe(false);
    expect(sameOccurrence({ ...plain, sourceId: HIDDEN_ID }, { ...plain, via: "Pierce", amount: 5 })).toBe(false);
  });
});

describe("R97 sameOccurrence compares like with like", () => {
  it("R97 the sentinel stands for an id, a string: never for a number, a list, a record or nothing", () => {
    for (const other of [0, 7, ["c84"], { instanceId: "c84" }, null, undefined]) {
      expect(sameOccurrence(HIDDEN_ID, other)).toBe(false);
      expect(sameOccurrence(other, HIDDEN_ID)).toBe(false);
    }
  });

  it("R97 two lists are one occurrence item by item, at one length, and a list is never a string or a record", () => {
    expect(sameOccurrence(["c84", HIDDEN_ID], ["c84", "c12"])).toBe(true);
    expect(sameOccurrence(["c84"], ["c84", "c12"])).toBe(false);
    expect(sameOccurrence(["c84", "c12"], ["c84"])).toBe(false);
    expect(sameOccurrence(["c84"], ["c12"])).toBe(false);
    expect(sameOccurrence(["7"], "7")).toBe(false);
    expect(sameOccurrence("7", ["7"])).toBe(false);
  });

  it("R97 a record is never the same as what is no record", () => {
    for (const other of [0, null, "x"]) {
      expect(sameOccurrence({}, other)).toBe(false);
      expect(sameOccurrence(other, {})).toBe(false);
      expect(sameOccurrence({ type: "manaChanged" }, other)).toBe(false);
    }
  });

  it("R97 a field one copy carries and the other lacks makes two occurrences, unless the engine rewrites it", () => {
    const lacking = { type: "counterChanged", instanceId: "c84", counter: "brittle" };
    const full = { ...lacking, value: 2 };

    expect(sameOccurrence(full, lacking)).toBe(false);
    expect(sameOccurrence(lacking, full)).toBe(false);
    // Where the card is hidden the engine rewrites the count with it, so the copies still match.
    expect(sameOccurrence({ ...lacking, instanceId: HIDDEN_ID }, full)).toBe(true);
  });
});
