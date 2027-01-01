// M5-T2: the client asks `legalActions` and narrows. These tests exist to prove that it never
// computes legality itself.

import type { ActionBody, ActivationView, CraftRecipe, PendingOption, PendingView, PlayerView, RevealAt, Selection } from "@jackioh/shared";
import { RANDOM_ATTACK_TARGET } from "@jackioh/engine/config";
import { describe, expect, it } from "vitest";

import {
  IDLE,
  answerAction,
  answerPlaguePlacement,
  answerTargetPrompt,
  attackTargetTestid,
  heroTargetId,
  hiddenTargetZone,
  highlightFor,
  isBuilding,
  isPlaguePlacementPrompt,
  matchTargetOption,
  onClickTarget,
  onControl,
  outstandingNeed,
  parseZoneKey,
  pendingHighlight,
  pickInPlay,
  selectionForOption,
  selectionKey,
  selectionTestid,
  targetBoardKeys,
  zoneKey,
  type Interaction,
} from "./actions.ts";
import { NOT_NOW, testid, type ClickTarget } from "./contract.ts";
import { baseView, card, emptySide, faceDownBackrow, faceUpBackrow, pendingFor, unit, waitingPending } from "../test/fixtures.ts";

function seatedView(over: Partial<PlayerView> = {}): PlayerView {
  return baseView({
    you: emptySide("p1", {
      hand: [
        card({ instanceId: "h1", defId: "core-002", cost: 1 }),
        card({ instanceId: "h2", defId: "core-019", cost: 3 }),
        card({ instanceId: "h3", defId: "core-077", cost: 6 }),
      ],
      units: [
        unit("p1", { instanceId: "u1" }),
        unit("p1", { instanceId: "u2" }),
        null,
        null,
        null,
      ],
    }),
    opponent: emptySide("p2", {
      hand: { count: 4 },
      units: [unit("p2", { instanceId: "e1" }), null, null, null, null],
    }),
    ...over,
  });
}

const playZone = (instanceId: string, lane: number): ActionBody => ({
  type: "play",
  instanceId,
  zone: { row: "units", lane },
});

describe("highlightFor: every lit testid came out of the legal array (M5-T2)", () => {
  it("lights the hand cards, units, switches and controls the engine listed, and nothing else", () => {
    const view = seatedView();
    const legal: ActionBody[] = [
      playZone("h1", 3),
      { type: "play", instanceId: "h2" },
      { type: "attack", attackerId: "u1", targetId: "e1" },
      { type: "switchPosition", instanceId: "u2" },
      { type: "endTurn" },
      { type: "concede" },
    ];

    const { legal: lit, selected } = highlightFor(view, legal, IDLE);

    expect(lit.has(testid.handCard("h1"))).toBe(true);
    expect(lit.has(testid.handCard("h2"))).toBe(true);
    expect(lit.has(testid.card("u1"))).toBe(true);
    expect(lit.has(testid.card("u2"))).toBe(true);
    expect(lit.has(testid.switchPosition("u2"))).toBe(true);
    expect(lit.has(testid.endTurn)).toBe(true);
    expect(lit.has(testid.concede)).toBe(true);

    // Absent from the array, so absent from the highlight: the board greys these out.
    expect(lit.has(testid.handCard("h3"))).toBe(false);
    expect(lit.has(testid.switchPosition("u1"))).toBe(false);
    expect(lit.has(testid.offerDraw)).toBe(false);
    expect(lit.has(testid.power)).toBe(false);
    expect(selected.size).toBe(0);
  });

  it("R9663091 lights the played card's perfect target as a condition, and only a target the engine listed", () => {
    const seen = (perfectTarget: string | undefined) => {
      const view = seatedView({
        you: emptySide("p1", { hand: [card({ instanceId: "h1", ...(perfectTarget === undefined ? {} : { perfectTarget }) })] }),
        opponent: emptySide("p2", { units: [unit("p2", { instanceId: "e1" }), unit("p2", { instanceId: "e2" }), null, null, null] }),
      });
      const legal: ActionBody[] = ["e1", "e2"].map((instanceId) => ({
        type: "play",
        instanceId: "h1",
        targets: [{ pick: "instance", instanceId }],
      }));
      const { interaction } = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h1" });
      expect(isBuilding(interaction)).toBe(true);
      const { glow, condition } = highlightFor(view, legal, interaction);
      expect(glow?.has(testid.card("e1")) && glow.has(testid.card("e2"))).toBe(true);
      return [...(condition ?? [])];
    };
    expect(seen("e2")).toEqual([testid.card("e2")]);
    expect(seen("elsewhere")).toEqual([]);
    expect(seen(undefined)).toEqual([]);
  });

  it("R9663030 a returned Unit is played or attacks by the place it goes to, and attacks alone when it can't be played", () => {
    const view = seatedView({
      you: emptySide("p1", { hand: [card({ instanceId: "h1", attacksFromHand: true })] }),
      opponent: emptySide("p2", { units: [unit("p2", { instanceId: "e1" }), null, null, null, null] }),
    });
    const attack: ActionBody = { type: "attack", attackerId: "h1", targetId: "e1" };
    const both: ActionBody[] = [playZone("h1", 3), attack];
    expect(highlightFor(view, both, IDLE).glow?.has(testid.handCard("h1"))).toBe(true);

    // The one play listed is not sent by the click that lifts the card: it may be meant to attack.
    const lifted = onClickTarget(view, both, IDLE, { on: "hand", instanceId: "h1" });
    expect(lifted.action).toBeUndefined();
    const { glow } = highlightFor(view, both, lifted.interaction);
    expect(glow?.has(testid.card("e1")) && glow.has(testid.zone("you", "units", 3))).toBe(true);
    const enemy = { on: "unit", instanceId: "e1", side: "opponent", lane: 1 } as const;
    expect(onClickTarget(view, both, lifted.interaction, enemy)).toEqual({ interaction: IDLE, action: attack });
    const zone = { on: "zone", side: "you", row: "units", lane: 3 } as const;
    expect(onClickTarget(view, both, lifted.interaction, zone).action).toEqual(playZone("h1", 3));

    // Too dear to play: the click picks it up as an attacker, and a second click puts it down.
    const aimed = onClickTarget(view, [attack], IDLE, { on: "hand", instanceId: "h1" });
    expect(aimed.interaction.stage).toBe("attacking");
    expect(highlightFor(view, [attack], aimed.interaction).selected).toEqual(new Set([testid.handCard("h1")]));
    expect(onClickTarget(view, [attack], aimed.interaction, enemy).action).toEqual(attack);
    expect(onClickTarget(view, [attack], aimed.interaction, { on: "hand", instanceId: "h1" }).interaction).toBe(IDLE);
  });

  it("greys out a card the player cannot afford, because the engine did not list it", () => {
    // The client holds no cost arithmetic; it just fails to find a `play` naming it.
    const view = seatedView({
      you: emptySide("p1", {
        mana: { current: 1, max: 6 },
        hand: [card({ instanceId: "h1", cost: 1 }), card({ instanceId: "h3", cost: 6 })],
      }),
    });
    const legal: ActionBody[] = [playZone("h1", 1), { type: "endTurn" }];

    const { legal: lit } = highlightFor(view, legal, IDLE);

    expect(lit.has(testid.handCard("h1"))).toBe(true);
    expect(lit.has(testid.handCard("h3"))).toBe(false);
  });

  it("lights only the zones the remaining candidates name while a play is in flight", () => {
    const view = seatedView();
    const legal: ActionBody[] = [playZone("h1", 3), playZone("h1", 5), { type: "endTurn" }];
    const after = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h1" });

    const { legal: lit, selected } = highlightFor(view, legal, after.interaction);

    expect(lit.has(testid.zone("you", "units", 3))).toBe(true);
    expect(lit.has(testid.zone("you", "units", 5))).toBe(true);
    expect(lit.has(testid.zone("you", "units", 1))).toBe(false);
    expect(lit.has(testid.zone("you", "backrow", 3))).toBe(false);
    expect(selected.has(testid.handCard("h1"))).toBe(true);
  });

  it("lights the attack targets the candidates name, hero included", () => {
    const view = seatedView();
    const legal: ActionBody[] = [
      { type: "attack", attackerId: "u1", targetId: "e1" },
      { type: "attack", attackerId: "u1", targetId: heroTargetId("p2") },
      { type: "attack", attackerId: "u2", targetId: "e1" },
    ];
    const after = onClickTarget(view, legal, IDLE, { on: "unit", instanceId: "u1", side: "you", lane: 1 });

    const { legal: lit, selected } = highlightFor(view, legal, after.interaction);

    expect(lit.has(testid.card("e1"))).toBe(true);
    expect(lit.has(testid.hero("opponent"))).toBe(true);
    expect(lit.has(testid.hero("you"))).toBe(false);
    expect(selected.has(testid.card("u1"))).toBe(true);
  });

  it("falls back to the open prompt's own options when legalActions offers only answers", () => {
    const view = seatedView({
      pending: pendingFor("target", [
        { key: "instance:e1", label: "Enemy", instanceId: "e1" },
        { key: "hero:p2", label: "Enemy hero", player: "p2" },
      ]),
    });

    const { legal: lit } = highlightFor(view, [], IDLE);

    expect(lit.has(testid.card("e1"))).toBe(true);
    expect(lit.has(testid.hero("opponent"))).toBe(true);
    expect(pendingHighlight(view, waitingPending).size).toBe(0);
  });
});

describe("a hero as an attack target", () => {
  it("is addressed as hero-<playerId> and maps to the hero testid", () => {
    const view = seatedView();
    expect(heroTargetId("p2")).toBe("hero-p2");
    expect(attackTargetTestid(view, "hero-p2")).toBe(testid.hero("opponent"));
    expect(attackTargetTestid(view, "hero-p1")).toBe(testid.hero("you"));
    expect(attackTargetTestid(view, "e1")).toBe(testid.card("e1"));
  });
});

describe("onClickTarget: illegal clicks change nothing", () => {
  for (const row of [
    {
      name: "a hand card with no play in the legal array",
      legal: [playZone("h1", 1), { type: "endTurn" }],
      start: "idle",
      target: { on: "hand", instanceId: "h3" },
    },
    {
      name: "a zone no candidate names",
      legal: [playZone("h1", 3), playZone("h1", 5)],
      start: "playing",
      target: { on: "zone", side: "you", row: "units", lane: 1 },
    },
    {
      name: "a unit with no attack in the legal array",
      legal: [{ type: "attack", attackerId: "u1", targetId: "e1" }],
      start: "idle",
      target: { on: "unit", instanceId: "u2", side: "you", lane: 2 },
    },
    {
      name: "an attack target no candidate names",
      legal: [{ type: "attack", attackerId: "u1", targetId: "e1" }],
      start: "attacking",
      target: { on: "hero", side: "opponent" },
    },
    {
      name: "a switch with no switchPosition in the legal array",
      legal: [{ type: "endTurn" }],
      start: "idle",
      target: { on: "switch", instanceId: "u1" },
    },
    {
      name: "a unit with no attack while an attack is in flight",
      legal: [
        { type: "attack", attackerId: "u1", targetId: "e1" },
        { type: "switchPosition", instanceId: "u2" },
      ],
      start: "attacking",
      target: { on: "unit", instanceId: "u2", side: "you", lane: 2 },
    },
  ] as Array<{ name: string; legal: ActionBody[]; start: "idle" | "playing" | "attacking"; target: ClickTarget }>) {
    it(`ignores an illegal click: nothing is sent and the interaction is unchanged (${row.name})`, () => {
      const view = seatedView();
      const playing = onClickTarget(view, row.legal, IDLE, { on: "hand", instanceId: "h1" }).interaction;
      const attacking = onClickTarget(view, row.legal, IDLE, { on: "unit", instanceId: "u1", side: "you", lane: 1 })
        .interaction;
      const start = row.start === "idle" ? IDLE : row.start === "playing" ? playing : attacking;

      const result = onClickTarget(view, row.legal, start, row.target);

      expect(result.action).toBeUndefined();
      expect(result.notice).toBeUndefined();
      expect(result.interaction).toBe(start);
    });
  }
});

describe("the click reducer builds a play out of the candidates (R81)", () => {
  const view = seatedView();

  it("sends a spell the moment it is the only candidate", () => {
    const legal: ActionBody[] = [{ type: "play", instanceId: "h2" }, { type: "endTurn" }];

    const result = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h2" });

    expect(result.action).toEqual({ type: "play", instanceId: "h2" });
    expect(result.interaction).toEqual(IDLE);
  });

  it("… with a zone", () => {
    const legal: ActionBody[] = [playZone("h1", 3), playZone("h1", 4), playZone("h1", 5)];
    const playing = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h1" });

    expect(playing.action).toBeUndefined();
    expect(outstandingNeed(playing.interaction)).toEqual({
      kind: "zone",
      min: 1,
      max: 1,
      zones: [
        { row: "units", lane: 3 },
        { row: "units", lane: 4 },
        { row: "units", lane: 5 },
      ],
    });

    const result = onClickTarget(view, legal, playing.interaction, {
      on: "zone",
      side: "you",
      row: "units",
      lane: 4,
    });

    expect(result.action).toEqual({ type: "play", instanceId: "h1", zone: { row: "units", lane: 4 } });
    expect(result.interaction).toEqual(IDLE);
  });

  it("… with x, which the picker supplies rather than the board", () => {
    const legal: ActionBody[] = [
      { type: "play", instanceId: "h2", x: 0 },
      { type: "play", instanceId: "h2", x: 1 },
      { type: "play", instanceId: "h2", x: 2 },
    ];
    const playing = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h2" });

    expect(playing.action).toBeUndefined();
    expect(outstandingNeed(playing.interaction)).toEqual({ kind: "x", min: 1, max: 1, values: [0, 1, 2] });

    const result = pickInPlay(playing.interaction, { x: 2 });

    expect(result.action).toEqual({ type: "play", instanceId: "h2", x: 2 });
  });

  it("… with embiggen", () => {
    const legal: ActionBody[] = [
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, embiggen: false },
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, embiggen: true },
    ];
    const playing = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h1" });

    expect(outstandingNeed(playing.interaction)).toEqual({
      kind: "embiggen",
      min: 1,
      max: 1,
      values: [false, true],
    });

    const result = pickInPlay(playing.interaction, { embiggen: true });

    expect(result.action).toEqual({
      type: "play",
      instanceId: "h1",
      zone: { row: "units", lane: 1 },
      embiggen: true,
    });
  });

  it("… with tributes, clicked on the board", () => {
    const legal: ActionBody[] = [
      { type: "play", instanceId: "h3", zone: { row: "units", lane: 3 }, tributes: ["u1"] },
      { type: "play", instanceId: "h3", zone: { row: "units", lane: 3 }, tributes: ["u2"] },
    ];
    const playing = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h3" });

    expect(outstandingNeed(playing.interaction)).toEqual({
      kind: "tribute",
      min: 1,
      max: 1,
      instanceIds: ["u1", "u2"],
    });
    expect(highlightFor(view, legal, playing.interaction).legal.has(testid.card("u1"))).toBe(true);

    const result = onClickTarget(view, legal, playing.interaction, {
      on: "unit",
      instanceId: "u2",
      side: "you",
      lane: 2,
    });

    expect(result.action).toEqual({
      type: "play",
      instanceId: "h3",
      zone: { row: "units", lane: 3 },
      tributes: ["u2"],
    });
  });

  it("… with targets, on a unit and on a hero", () => {
    const onEnemy: Selection = { pick: "instance", instanceId: "e1" };
    const onHero: Selection = { pick: "hero", player: "p2" };
    const legal: ActionBody[] = [
      { type: "play", instanceId: "h2", targets: [onEnemy] },
      { type: "play", instanceId: "h2", targets: [onHero] },
    ];
    const playing = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h2" });

    expect(outstandingNeed(playing.interaction)).toEqual({
      kind: "target",
      min: 1,
      max: 1,
      selections: [onEnemy, onHero],
    });

    const onUnit = onClickTarget(view, legal, playing.interaction, {
      on: "unit",
      instanceId: "e1",
      side: "opponent",
      lane: 1,
    });
    expect(onUnit.action).toEqual({ type: "play", instanceId: "h2", targets: [onEnemy] });

    const onFace = onClickTarget(view, legal, playing.interaction, { on: "hero", side: "opponent" });
    expect(onFace.action).toEqual({ type: "play", instanceId: "h2", targets: [onHero] });
  });

  it("… with a declared hand pick, which travels in targets (R81)", () => {
    const pick: Selection = { pick: "instance", instanceId: "h3" };
    const legal: ActionBody[] = [
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, targets: [pick] },
      {
        type: "play",
        instanceId: "h1",
        zone: { row: "units", lane: 1 },
        targets: [{ pick: "instance", instanceId: "h2" }],
      },
    ];
    const playing = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h1" });

    const result = onClickTarget(view, legal, playing.interaction, { on: "hand", instanceId: "h3" });

    expect(result.action).toEqual({
      type: "play",
      instanceId: "h1",
      zone: { row: "units", lane: 1 },
      targets: [pick],
    });
  });

  it("… with a declared zone pick, which also travels in targets (R81)", () => {
    const mine: Selection = { pick: "zone", player: "p1", row: "backrow", lane: 2 };
    const theirs: Selection = { pick: "zone", player: "p2", row: "backrow", lane: 2 };
    const legal: ActionBody[] = [
      { type: "play", instanceId: "h2", targets: [mine] },
      { type: "play", instanceId: "h2", targets: [theirs] },
    ];
    const playing = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h2" });

    const result = onClickTarget(view, legal, playing.interaction, {
      on: "zone",
      side: "opponent",
      row: "backrow",
      lane: 2,
    });

    expect(result.action).toEqual({ type: "play", instanceId: "h2", targets: [theirs] });
  });

  it("… with modes, which the direction picker supplies (R81)", () => {
    const legal: ActionBody[] = [
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 2 }, modes: ["left"] },
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 2 }, modes: ["right"] },
    ];
    const playing = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h1" });

    expect(outstandingNeed(playing.interaction)).toEqual({
      kind: "mode",
      min: 1,
      max: 1,
      options: ["left", "right"],
    });

    const result = pickInPlay(playing.interaction, { modes: ["right"] });

    expect(result.action).toEqual({
      type: "play",
      instanceId: "h1",
      zone: { row: "units", lane: 2 },
      modes: ["right"],
    });
  });

  it("asks for x before the zone, because X changes the cost", () => {
    const legal: ActionBody[] = [0, 1].flatMap((x) =>
      [3, 4].map((lane): ActionBody => ({ type: "play", instanceId: "h1", x, zone: { row: "units", lane } })),
    );
    const playing = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h1" });
    expect(outstandingNeed(playing.interaction)).toMatchObject({ kind: "x" });

    const withX = pickInPlay(playing.interaction, { x: 1 });
    expect(withX.action).toBeUndefined();
    expect(outstandingNeed(withX.interaction)).toMatchObject({ kind: "zone" });

    const done = onClickTarget(view, legal, withX.interaction, {
      on: "zone",
      side: "you",
      row: "units",
      lane: 4,
    });
    expect(done.action).toEqual({ type: "play", instanceId: "h1", x: 1, zone: { row: "units", lane: 4 } });
  });

  it("puts a selected card back down when it is clicked again", () => {
    const legal: ActionBody[] = [playZone("h1", 3), playZone("h1", 4)];
    const playing = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h1" }).interaction;

    const result = onClickTarget(view, legal, playing, { on: "hand", instanceId: "h1" });

    expect(result.action).toBeUndefined();
    expect(result.interaction).toEqual(IDLE);
  });

  it("carries a picker choice the engine has not enumerated into the play, for R90 to judge", () => {
    // `legalActions` does not enumerate `modes` yet (its own comment: M3-T3). A choice made in a
    // picker is reported, not ruled on; a board click for the same thing stays inert.
    const legal: ActionBody[] = [{ type: "play", instanceId: "h2" }];
    const playing: Interaction = { stage: "playing", instanceId: "h2", candidates: legal, picked: {} };

    expect(outstandingNeed(playing)).toBeNull();
    expect(pickInPlay(playing, { modes: ["left"] }).action).toEqual({
      type: "play",
      instanceId: "h2",
      modes: ["left"],
    });
    expect(
      onClickTarget(view, legal, playing, { on: "unit", instanceId: "e1", side: "opponent", lane: 1 }).action,
    ).toBeUndefined();
  });
});

describe("R446 a Unit placed on your Ivory Tower by clicking the Tower", () => {
  // The Tower covers its backrow zone, so the zone itself is never clicked: its card is.
  const view = seatedView({
    you: emptySide("p1", {
      hand: [card({ instanceId: "h1", defId: "core-008", cost: 1 })],
      backrow: [
        null,
        faceUpBackrow("p1", { instanceId: "tower", defId: "classicplus-033" }),
        null,
        faceUpBackrow("p1", { instanceId: "well", defId: "core-006" }),
        null,
      ],
    }),
  });
  const onTower: ActionBody = { type: "play", instanceId: "h1", zone: { row: "backrow", lane: 2 } };
  const legal: ActionBody[] = [playZone("h1", 3), onTower];
  const playing = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h1" }).interaction;

  it("clicking the Tower card sends the backrow play", () => {
    const result = onClickTarget(view, legal, playing, {
      on: "backrow",
      instanceId: "tower",
      side: "you",
      lane: 2,
    });

    expect(result.action).toEqual(onTower);
    expect(result.interaction).toEqual(IDLE);
  });

  it("an opponent's backrow card changes nothing", () => {
    const result = onClickTarget(view, legal, playing, {
      on: "backrow",
      instanceId: "tower",
      side: "opponent",
      lane: 2,
    });

    expect(result.action).toBeUndefined();
    expect(result.interaction).toBe(playing);
  });

  it("a backrow lane no candidate names changes nothing", () => {
    const result = onClickTarget(view, legal, playing, {
      on: "backrow",
      instanceId: "well",
      side: "you",
      lane: 4,
    });

    expect(result.action).toBeUndefined();
    expect(result.interaction).toBe(playing);
  });
});

describe("R3864000 R391 a Tribute played into its own zone by clicking the unit standing in it", () => {
  // e2e spec 48 (#4079): the one Tribute is fixed, so the play asks only its zone, and the unit's own zone is one.
  const view = seatedView({
    you: emptySide("p1", {
      hand: [card({ instanceId: "h1", defId: "traininggrounds-054", cost: 4 })],
      units: [unit("p1", { instanceId: "u1" }), null, null, null, null],
    }),
    opponent: emptySide("p2", { units: [unit("p2", { instanceId: "e1" }), null, null, null, null] }),
  });
  const rock = (lane: number): ActionBody => ({
    type: "play",
    instanceId: "h1",
    zone: { row: "units", lane },
    tributes: ["u1"],
  });
  const legal: ActionBody[] = [1, 2, 3, 4, 5].map(rock);
  const playing = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h1" }).interaction;

  it("R3864000 R391 asks only the zone, and a click on the unit plays it into the unit's own zone", () => {
    expect(outstandingNeed(playing)?.kind).toBe("zone");
    const result = onClickTarget(view, legal, playing, { on: "unit", instanceId: "u1", side: "you", lane: 1 });

    expect(result.action).toEqual(rock(1));
    expect(result.interaction).toEqual(IDLE);
  });

  it("R3864000 an opponent's unit changes nothing", () => {
    const result = onClickTarget(view, legal, playing, { on: "unit", instanceId: "e1", side: "opponent", lane: 1 });

    expect(result.action).toBeUndefined();
    expect(result.interaction).toBe(playing);
  });
});

describe("the attack flow", () => {
  const view = seatedView();

  it("click-click: attacker, then an enemy unit", () => {
    const legal: ActionBody[] = [
      { type: "attack", attackerId: "u1", targetId: "e1" },
      { type: "attack", attackerId: "u1", targetId: heroTargetId("p2") },
    ];

    const attacking = onClickTarget(view, legal, IDLE, { on: "unit", instanceId: "u1", side: "you", lane: 1 });
    expect(attacking.action).toBeUndefined();
    expect(attacking.interaction).toEqual({
      stage: "attacking",
      attackerId: "u1",
      candidates: legal,
    });

    const result = onClickTarget(view, legal, attacking.interaction, {
      on: "unit",
      instanceId: "e1",
      side: "opponent",
      lane: 1,
    });
    expect(result.action).toEqual({ type: "attack", attackerId: "u1", targetId: "e1" });
    expect(result.interaction).toEqual(IDLE);
  });

  it("goes face when the hero is clicked", () => {
    const legal: ActionBody[] = [{ type: "attack", attackerId: "u1", targetId: heroTargetId("p2") }];
    const attacking = onClickTarget(view, legal, IDLE, { on: "unit", instanceId: "u1", side: "you", lane: 1 })
      .interaction;

    const result = onClickTarget(view, legal, attacking, { on: "hero", side: "opponent" });

    expect(result.action).toEqual({ type: "attack", attackerId: "u1", targetId: "hero-p2" });
  });

  it("sends a random attack on the attacker's click", () => {
    const random: ActionBody = { type: "attack", attackerId: "u1", targetId: RANDOM_ATTACK_TARGET };

    const result = onClickTarget(view, [random], IDLE, { on: "unit", instanceId: "u1", side: "you", lane: 1 });

    expect(result.action).toEqual(random);
    expect(result.interaction).toEqual(IDLE);
  });

  for (const { listed, legal } of [
    { listed: "alone", legal: [{ type: "attack", attackerId: "u1", targetId: "e1" }] },
    {
      listed: "with another attacker listed",
      legal: [
        { type: "attack", attackerId: "u1", targetId: "e1" },
        { type: "attack", attackerId: "u2", targetId: "e1" },
      ],
    },
  ] as Array<{ listed: string; legal: ActionBody[] }>) {
    it(`deselects the attacker when it is clicked again (${listed})`, () => {
      const attacking = onClickTarget(view, legal, IDLE, { on: "unit", instanceId: "u1", side: "you", lane: 1 })
        .interaction;

      const result = onClickTarget(view, legal, attacking, { on: "unit", instanceId: "u1", side: "you", lane: 1 });

      expect(result.action).toBeUndefined();
      expect(result.interaction).toEqual(IDLE);
    });
  }

  it("emits the switchPosition the engine listed", () => {
    const legal: ActionBody[] = [{ type: "switchPosition", instanceId: "u2" }, { type: "endTurn" }];

    const result = onClickTarget(view, legal, IDLE, { on: "switch", instanceId: "u2" });

    expect(result.action).toEqual({ type: "switchPosition", instanceId: "u2" });
    expect(result.interaction).toEqual(IDLE);
  });

  it("switches the attack to another attacker when it is clicked", () => {
    const legal: ActionBody[] = [
      { type: "attack", attackerId: "u1", targetId: "e1" },
      { type: "attack", attackerId: "u2", targetId: "e1" },
      { type: "attack", attackerId: "u2", targetId: heroTargetId("p2") },
    ];
    const attacking = onClickTarget(view, legal, IDLE, { on: "unit", instanceId: "u1", side: "you", lane: 1 })
      .interaction;

    const result = onClickTarget(view, legal, attacking, { on: "unit", instanceId: "u2", side: "you", lane: 2 });

    expect(result.action).toBeUndefined();
    expect(result.interaction).toEqual({ stage: "attacking", attackerId: "u2", candidates: [legal[1], legal[2]] });
  });

  it("attacks a unit the picked attacker can target even when that unit can attack too", () => {
    const legal: ActionBody[] = [
      { type: "attack", attackerId: "u1", targetId: "u2" },
      { type: "attack", attackerId: "u2", targetId: "e1" },
    ];
    const attacking = onClickTarget(view, legal, IDLE, { on: "unit", instanceId: "u1", side: "you", lane: 1 })
      .interaction;

    const result = onClickTarget(view, legal, attacking, { on: "unit", instanceId: "u2", side: "you", lane: 2 });

    expect(result.action).toEqual({ type: "attack", attackerId: "u1", targetId: "u2" });
    expect(result.interaction).toEqual(IDLE);
  });

  it("sends a random attack at once when the attack is switched to it", () => {
    const random: ActionBody = { type: "attack", attackerId: "u2", targetId: RANDOM_ATTACK_TARGET };
    const legal: ActionBody[] = [{ type: "attack", attackerId: "u1", targetId: "e1" }, random];
    const attacking = onClickTarget(view, legal, IDLE, { on: "unit", instanceId: "u1", side: "you", lane: 1 })
      .interaction;

    const result = onClickTarget(view, legal, attacking, { on: "unit", instanceId: "u2", side: "you", lane: 2 });

    expect(result.action).toEqual(random);
    expect(result.interaction).toEqual(IDLE);
  });
});

describe("onControl", () => {
  const legal: ActionBody[] = [
    { type: "endTurn" },
    { type: "concede" },
    { type: "activatePower", instanceId: "hp1" },
  ];

  it("returns the matching legal action", () => {
    expect(onControl(legal, "end-turn")).toEqual({ type: "endTurn" });
    expect(onControl(legal, "concede")).toEqual({ type: "concede" });
    expect(onControl(legal, "power")).toEqual({ type: "activatePower", instanceId: "hp1" });
  });

  it("returns undefined for a control the engine did not list", () => {
    expect(onControl(legal, "offer-draw")).toBeUndefined();
  });
});

describe("answerAction: one case per PromptKind (§10.6)", () => {
  const view = seatedView();

  it("discover → a mode selection carrying the def id", () => {
    const pending = pendingFor("discover", [
      { key: "mode:core-043", label: "Flood", defId: "core-043" },
      { key: "mode:core-055", label: "Archivist", defId: "core-055" },
      { key: "mode:core-066", label: "Lava Golem", defId: "core-066" },
    ]);
    if (!pending.forYou) throw new Error("fixture");

    expect(answerAction(pending, ["mode:core-055"], view)).toEqual({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "mode", option: "core-055" }],
    });
  });

  it("target → an instance or a hero", () => {
    const pending = pendingFor("target", [
      { key: "instance:e1", label: "Enemy", instanceId: "e1" },
      { key: "hero:p2", label: "Enemy hero", player: "p2" },
    ]);
    if (!pending.forYou) throw new Error("fixture");

    expect(answerAction(pending, ["instance:e1"], view)).toEqual({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "instance", instanceId: "e1" }],
    });
    expect(answerAction(pending, ["hero:p2"], view)).toEqual({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "hero", player: "p2" }],
    });
  });

  it("mode → the option string, prefix stripped", () => {
    const pending = pendingFor("mode", [
      { key: "mode:Deal 3 damage", label: "Deal 3 damage" },
      { key: "mode:Draw a card", label: "Draw a card" },
    ]);
    if (!pending.forYou) throw new Error("fixture");

    expect(answerAction(pending, ["mode:Draw a card"], view)).toEqual({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "mode", option: "Draw a card" }],
    });
  });

  it("mulligan → its own action type, in hand order (§10.2)", () => {
    const pending = pendingFor(
      "mulligan",
      [
        { key: "h1", label: "One", instanceId: "h1" },
        { key: "h2", label: "Two", instanceId: "h2" },
        { key: "h3", label: "Three", instanceId: "h3" },
      ],
      { min: 0, max: 3 },
    );
    if (!pending.forYou) throw new Error("fixture");

    expect(answerAction(pending, ["h3", "h1"], view)).toEqual({ type: "mulligan", keep: ["h1", "h3"] });
    expect(answerAction(pending, [], view)).toEqual({ type: "mulligan", keep: [] });
  });

  it("hand → the chosen card in hand", () => {
    const pending = pendingFor("hand", [
      { key: "instance:h1", label: "One", instanceId: "h1" },
      { key: "instance:h2", label: "Two", instanceId: "h2" },
    ]);
    if (!pending.forYou) throw new Error("fixture");

    expect(answerAction(pending, ["instance:h2"], view)).toEqual({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "instance", instanceId: "h2" }],
    });
  });

  it("zone → a zone selection", () => {
    const pending = pendingFor("zone", [
      { key: "zone:p1:units:1", label: "Unit lane 1", player: "p1", row: "units", lane: 1 },
      { key: "zone:p1:backrow:4", label: "Backrow lane 4", player: "p1", row: "backrow", lane: 4 },
    ]);
    if (!pending.forYou) throw new Error("fixture");

    expect(answerAction(pending, ["zone:p1:units:1"], view)).toEqual({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "zone", player: "p1", row: "units", lane: 1 }],
    });
  });

  it("tribute → one instance selection per sacrificed unit", () => {
    const pending = pendingFor(
      "tribute",
      [
        { key: "instance:u1", label: "One", instanceId: "u1" },
        { key: "instance:u2", label: "Two", instanceId: "u2" },
      ],
      { min: 2, max: 2 },
    );
    if (!pending.forYou) throw new Error("fixture");

    expect(answerAction(pending, ["instance:u1", "instance:u2"], view)).toEqual({
      type: "answer",
      choiceId: "ch1",
      selection: [
        { pick: "instance", instanceId: "u1" },
        { pick: "instance", instanceId: "u2" },
      ],
    });
  });

  it("direction → left or right as a mode", () => {
    const pending = pendingFor("direction", [
      { key: "mode:left", label: "left" },
      { key: "mode:right", label: "right" },
    ]);
    if (!pending.forYou) throw new Error("fixture");

    expect(answerAction(pending, ["mode:left"], view)).toEqual({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "mode", option: "left" }],
    });
  });

  it("x → the number as a mode option, the only Selection member that can carry it", () => {
    const pending = pendingFor("x", [
      { key: "0", label: "0" },
      { key: "1", label: "1" },
      { key: "2", label: "2" },
    ]);
    if (!pending.forYou) throw new Error("fixture");

    expect(answerAction(pending, ["2"], view)).toEqual({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "mode", option: "2" }],
    });
  });

  it("embiggen → the flag as a mode option", () => {
    const pending = pendingFor("embiggen", [
      { key: "false", label: "Normal" },
      { key: "true", label: "Embiggened" },
    ]);
    if (!pending.forYou) throw new Error("fixture");

    expect(answerAction(pending, ["true"], view)).toEqual({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "mode", option: "true" }],
    });
  });

  it("craft → the preset's recipe (R880)", () => {
    const recipe: CraftRecipe = {
      cost: 2,
      type: "Unit",
      adjective: "Pure",
      noun: "Closure",
      attack: 5,
      health: 6,
      keywords: [],
      echo: 0,
      hats: [],
    };
    const pending = pendingFor(
      "craft",
      [{ key: "craft:#digest", label: "Pure Closure", recipe: { ...recipe } }],
      { budget: 2 },
    );
    if (!pending.forYou) throw new Error("fixture");

    expect(answerAction(pending, ["craft:#digest"], view)).toEqual({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "craft", recipe: { ...recipe } }],
    });
    expect(selectionKey({ pick: "craft", recipe: { ...recipe } })).toBe(
      `craft:${JSON.stringify(recipe)}`,
    );
    expect(selectionTestid(view, { pick: "craft", recipe: { ...recipe } })).toBeNull();
  });

  it("market → a lot's mode, a barter's instance, Leave's none (R1000, R1001)", () => {
    const pending = pendingFor(
      "market",
      [
        { key: "mode:core-080", label: "Lot", defId: "core-080", cost: 30 },
        { key: "instance:h1", label: "Traded", instanceId: "h1", defId: "core-005", cost: -15 },
        { key: "none", label: "Leave" },
      ],
      { budget: 50 },
    );
    if (!pending.forYou) throw new Error("fixture");

    const answer = (selection: Selection[]) => ({ type: "answer", choiceId: "ch1", selection });
    expect(answerAction(pending, ["mode:core-080"], view)).toEqual(answer([{ pick: "mode", option: "core-080" }]));
    expect(answerAction(pending, ["instance:h1"], view)).toEqual(answer([{ pick: "instance", instanceId: "h1" }]));
    expect(answerAction(pending, ["none"], view)).toEqual(answer([{ pick: "none" }]));
  });

  it("maps a no-op option to { pick: 'none' }", () => {
    expect(selectionForOption({ key: "none", label: "Nothing" })).toEqual({ pick: "none" });
    expect(selectionForOption({ key: "none:nothing", label: "Nothing" })).toEqual({ pick: "none" });
  });

  it("sends the engine's own enumerated answer when the legal array is handed over", () => {
    // `prompts.promptAnswers` lists every answer the open prompt accepts, in option order. Given
    // that array the client sends one of ITS bodies rather than its own reconstruction, so the
    // order the player happened to click in cannot produce an action the engine never listed.
    const pending = pendingFor(
      "tribute",
      [
        { key: "instance:u1", label: "One", instanceId: "u1" },
        { key: "instance:u2", label: "Two", instanceId: "u2" },
      ],
      { min: 2, max: 2 },
    );
    if (!pending.forYou) throw new Error("fixture");
    const enumerated: ActionBody = {
      type: "answer",
      choiceId: "ch1",
      selection: [
        { pick: "instance", instanceId: "u1" },
        { pick: "instance", instanceId: "u2" },
      ],
    };

    const built = answerAction(pending, ["instance:u2", "instance:u1"], view, [enumerated]);

    expect(built).toBe(enumerated);
  });

  it("picks the enumerated mulligan subset over its own", () => {
    const pending = pendingFor(
      "mulligan",
      [
        { key: "h1", label: "One", instanceId: "h1" },
        { key: "h2", label: "Two", instanceId: "h2" },
      ],
      { min: 0, max: 2 },
    );
    if (!pending.forYou) throw new Error("fixture");
    const enumerated: ActionBody = { type: "mulligan", keep: ["h2", "h1"] };

    expect(answerAction(pending, ["h1", "h2"], view, [enumerated])).toBe(enumerated);
  });
});

describe("an empty legal array offers nothing", () => {
  it("lights nothing when the engine lists nothing — the client never reads view.result itself", () => {
    // `legalActions` returns [] once `state.result` is set, or when it is not your turn.
    const view = seatedView({ result: { winner: "p1", reason: "hero-death" } });
    const idle = highlightFor(view, [], IDLE);
    expect(idle.legal.size).toBe(0);
    expect(idle.selected.size).toBe(0);
  });

  it("drops a selection that was in flight when the engine's answer went empty", () => {
    const view = seatedView();
    const stale: Interaction = { stage: "attacking", attackerId: "u1", candidates: [] };
    expect(highlightFor(view, [], stale).legal.size).toBe(0);
  });

  it("R211 drops a selection in flight when only concede is left, and keeps concede live", () => {
    // With the other seat's prompt open, `legalActions` offers this seat concede and nothing else.
    const view = seatedView();
    const legal: ActionBody[] = [{ type: "concede" }];
    const attacking: Interaction = {
      stage: "attacking",
      attackerId: "u1",
      candidates: [{ type: "attack", attackerId: "u1", targetId: "e1" }],
    };
    const playing: Interaction = {
      stage: "playing",
      instanceId: "h1",
      candidates: [playZone("h1", 3)],
      picked: {},
    };

    for (const stale of [attacking, playing]) {
      const { legal: lit, selected } = highlightFor(view, legal, stale);
      expect([...lit]).toEqual([testid.concede]);
      expect(selected.size).toBe(0);
    }
  });
});

describe("a selection keeps the rest of the board's affordances", () => {
  it("leaves the other playable cards and the controls live while a play is in flight", () => {
    const view = seatedView();
    const legal: ActionBody[] = [
      playZone("h1", 3),
      playZone("h1", 4),
      { type: "play", instanceId: "h2" },
      { type: "endTurn" },
      { type: "concede" },
    ];
    const playing = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h1" }).interaction;

    const { legal: lit } = highlightFor(view, legal, playing);

    expect(lit.has(testid.handCard("h2"))).toBe(true);
    expect(lit.has(testid.endTurn)).toBe(true);
    expect(lit.has(testid.concede)).toBe(true);
    expect(lit.has(testid.handCard("h3"))).toBe(false);
  });

  it("leaves the other attackers live while an attack is in flight", () => {
    const view = seatedView();
    const legal: ActionBody[] = [
      { type: "attack", attackerId: "u1", targetId: "e1" },
      { type: "attack", attackerId: "u2", targetId: "e1" },
      { type: "endTurn" },
    ];
    const attacking = onClickTarget(view, legal, IDLE, { on: "unit", instanceId: "u1", side: "you", lane: 1 })
      .interaction;

    const { legal: lit } = highlightFor(view, legal, attacking);

    expect(lit.has(testid.card("u2"))).toBe(true);
    expect(lit.has(testid.endTurn)).toBe(true);
  });
});

describe("R1044 playing face-down as a Trap", () => {
  const view = seatedView();
  const set = (lane: number, faceDown: RevealAt): ActionBody => ({
    type: "play",
    instanceId: "h1",
    zone: { row: "backrow", lane },
    faceDown,
  });
  const legal: ActionBody[] = [
    playZone("h1", 3),
    set(1, "endOfThisTurn"),
    set(1, "startOfNextTurn"),
    set(1, "endOfNextTurn"),
    set(2, "startOfNextTurn"),
  ];
  const start = () => onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h1" }).interaction;

  it("faceDown is asked first, face-up first", () => {
    expect(outstandingNeed(start())).toEqual({
      kind: "faceDown",
      min: 1,
      max: 1,
      options: ["up", "endOfThisTurn", "startOfNextTurn", "endOfNextTurn"],
    });
  });

  it('picking "up" drops the set plays', () => {
    const result = pickInPlay(start(), { faceDown: "up" });

    expect(result.action).toEqual(playZone("h1", 3));
    expect(result.interaction).toEqual(IDLE);
  });

  it("a zone click keeps only the set plays", () => {
    const result = onClickTarget(view, legal, start(), { on: "zone", side: "you", row: "backrow", lane: 1 });

    expect(result.action).toBeUndefined();
    expect(outstandingNeed(result.interaction)).toEqual({
      kind: "faceDown",
      min: 1,
      max: 1,
      options: ["endOfThisTurn", "startOfNextTurn", "endOfNextTurn"],
    });
  });

  it("a target click drops them", () => {
    const targeted: ActionBody[] = [
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 3 }, targets: [{ pick: "hero", player: "p2" }] },
      set(1, "startOfNextTurn"),
    ];
    const playing = onClickTarget(view, targeted, IDLE, { on: "hand", instanceId: "h1" }).interaction;
    const result = onClickTarget(view, targeted, playing, { on: "hero", side: "opponent" });

    expect(result.action).toEqual({
      type: "play",
      instanceId: "h1",
      zone: { row: "units", lane: 3 },
      targets: [{ pick: "hero", player: "p2" }],
    });
  });

  it("the sent body has faceDown", () => {
    const zoned = onClickTarget(view, legal, start(), {
      on: "zone",
      side: "you",
      row: "backrow",
      lane: 1,
    }).interaction;
    const result = pickInPlay(zoned, { faceDown: "startOfNextTurn" });

    expect(result.action).toEqual(set(1, "startOfNextTurn"));
    expect(result.interaction).toEqual(IDLE);
  });
});

describe("R10742011 a Two-Man card over another card", () => {
  const view = seatedView();
  const over = (lane: number, place?: "stack" | "left" | "right"): ActionBody => ({
    type: "play",
    instanceId: "h1",
    zone: { row: "units", lane, ...(place === undefined ? {} : { place }) },
  });
  const start = (legal: ActionBody[]) => onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h1" }).interaction;
  const zone = (lane: number) => ({ on: "zone", side: "you", row: "units", lane }) as const;

  it("R10742011 asks the way in once the zone is picked, and sends the one picked", () => {
    const legal = [over(1, "right"), over(1, "stack"), over(1, "left"), over(3)];
    const zoned = onClickTarget(view, legal, start(legal), zone(1));

    expect(zoned.action).toBeUndefined();
    expect(outstandingNeed(zoned.interaction)).toEqual({ kind: "place", min: 1, max: 1, options: ["stack", "left", "right"] });
    expect(pickInPlay(zoned.interaction, { place: "left" })).toEqual({ interaction: IDLE, action: over(1, "left") });
  });

  it("R10742011 offers only the ways the engine lists, and asks nothing with one", () => {
    const two = [over(1, "stack"), over(1, "right"), over(2, "right")];

    expect(outstandingNeed(onClickTarget(view, two, start(two), zone(1)).interaction)).toMatchObject({ options: ["stack", "right"] });
    expect(onClickTarget(view, two, start(two), zone(2)).action).toEqual(over(2, "right"));
  });

  it("R10742011 asks nothing over an empty zone", () => {
    const legal = [over(1, "stack"), over(1, "left"), over(3)];

    expect(onClickTarget(view, legal, start(legal), zone(3)).action).toEqual(over(3));
  });
});

describe("R3543000 a Flexible play lights both rows", () => {
  const view = seatedView();

  it("R3543000 a unit-row and a backrow play of one card light both zones, and the backrow click sends that play", () => {
    const backrow = { type: "play", instanceId: "h1", zone: { row: "backrow", lane: 1 } } as const;
    const legal: ActionBody[] = [playZone("h1", 3), backrow];
    const playing = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h1" }).interaction;

    const { legal: lit } = highlightFor(view, legal, playing);

    expect(lit.has(testid.zone("you", "units", 3))).toBe(true);
    expect(lit.has(testid.zone("you", "backrow", 1))).toBe(true);
    expect(lit.has(testid.zone("you", "units", 1))).toBe(false);

    const result = onClickTarget(view, legal, playing, { on: "zone", side: "you", row: "backrow", lane: 1 });

    expect(result.action).toEqual(backrow);
  });
});

describe("R5238002 a card that plays on either side lights the other side's open zones and plays into them", () => {
  const view = seatedView();
  const ownZone = { row: "units", lane: 3 } as const;
  const theirZone = { row: "units", lane: 3, player: "p2" } as const;
  const own: ActionBody = { type: "play", instanceId: "h1", zone: ownZone };
  const theirs: ActionBody = { type: "play", instanceId: "h1", zone: theirZone };

  it("R5238002 R5264500 both sides' lane 3 light, each on its own side, and each click sends its own play (FvH #42 Big Billy)", () => {
    const legal = [own, theirs];
    const playing = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h1" }).interaction;

    const { legal: lit, glow } = highlightFor(view, legal, playing);

    expect(lit.has(testid.zone("you", "units", 3))).toBe(true);
    expect(lit.has(testid.zone("opponent", "units", 3))).toBe(true);
    expect(glow?.has(testid.zone("opponent", "units", 3))).toBe(true);
    expect(lit.has(testid.zone("opponent", "units", 2))).toBe(false);
    // The two zones are two choices, never one lane read twice.
    expect(outstandingNeed(playing)).toEqual({ kind: "zone", min: 1, max: 1, zones: [ownZone, theirZone] });
    expect(onClickTarget(view, legal, playing, { on: "zone", side: "opponent", row: "units", lane: 3 }).action).toEqual(theirs);
    expect(onClickTarget(view, legal, playing, { on: "zone", side: "you", row: "units", lane: 3 }).action).toEqual(own);
  });

  it("R5238002 R5264500 a play the engine lists no other-side zone for takes no click there, and lights none", () => {
    const legal = [own, playZone("h1", 4)];
    const playing = onClickTarget(view, legal, IDLE, { on: "hand", instanceId: "h1" }).interaction;

    const result = onClickTarget(view, legal, playing, { on: "zone", side: "opponent", row: "units", lane: 3 });

    expect(result.action).toBeUndefined();
    expect(result.interaction).toEqual(playing);
    expect(highlightFor(view, legal, playing).legal.has(testid.zone("opponent", "units", 3))).toBe(false);
  });

  it("R5238002 R5264500 a zone's key keeps the other side's player, and an own-side zone's key is unchanged", () => {
    expect(zoneKey(ownZone)).toBe("units:3");
    expect(zoneKey(theirZone)).toBe("units:3:p2");
    expect(parseZoneKey("units:3:p2")).toEqual(theirZone);
    expect(parseZoneKey("backrow:2")).toEqual({ row: "backrow", lane: 2 });
    expect(parseZoneKey("units:3:p9")).toBeNull();
    expect(parseZoneKey("units:3:p2:x")).toBeNull();
  });
});

describe("R1086 Equip plays (issue #532)", () => {
  it("R1086 an Equip card onto a friendly Unit sends equip: true", () => {
    const legal: ActionBody[] = [
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 } },
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, equip: true },
    ];
    const playing = onClickTarget(seatedView(), legal, IDLE, { on: "hand", instanceId: "h1" });

    // One zone, two ways to play it: the picker asks which.
    expect(outstandingNeed(playing.interaction)).toEqual({
      kind: "equip",
      min: 1,
      max: 1,
      values: [true, false],
    });

    const result = pickInPlay(playing.interaction, { equip: true });

    expect(result.action).toEqual({
      type: "play",
      instanceId: "h1",
      zone: { row: "units", lane: 1 },
      equip: true,
    });
  });

  it("R1086 Stack and Equip on one zone ask which", () => {
    const legal: ActionBody[] = [
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 } },
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, equip: true },
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 3 } },
    ];
    const playing = onClickTarget(seatedView(), legal, IDLE, { on: "hand", instanceId: "h1" });

    expect(outstandingNeed(playing.interaction)).toEqual({
      kind: "zone",
      min: 1,
      max: 1,
      zones: [
        { row: "units", lane: 1 },
        { row: "units", lane: 3 },
      ],
    });

    const zoned = onClickTarget(seatedView(), legal, playing.interaction, {
      on: "zone",
      side: "you",
      row: "units",
      lane: 1,
    });
    expect(outstandingNeed(zoned.interaction)).toEqual({
      kind: "equip",
      min: 1,
      max: 1,
      values: [true, false],
    });

    const stacked = pickInPlay(zoned.interaction, { equip: false });
    expect(stacked.action).toEqual({
      type: "play",
      instanceId: "h1",
      zone: { row: "units", lane: 1 },
      equip: false,
    });
  });
});

describe("R821000 a Plague Counter placement is answered on the board", () => {
  const ONE = "Place a Plague Counter on a permanent";
  const MANY = "Place 3 Plague Counters on a permanent";
  const view = seatedView();
  // Every permanent on the field: your unit, their unit and their face-down card, which names its zone.
  const options: PendingOption[] = [
    { key: "instance:u1", label: "Mine", instanceId: "u1", defId: "core-002" },
    { key: "instance:e1", label: "Theirs", instanceId: "e1", defId: "core-002" },
    { key: "instance:t1", label: "Face-down card", instanceId: "t1", player: "p2", row: "backrow", lane: 3 },
  ];
  const placement = pendingFor("target", options, { prompt: MANY });
  const answer = (instanceId: string): ActionBody => ({
    type: "answer",
    choiceId: "ch1",
    selection: [{ pick: "instance", instanceId }],
  });

  it("is recognized by the engine's two sentences and the shape of its options, and nothing else", () => {
    expect(isPlaguePlacementPrompt(placement)).toBe(true);
    expect(isPlaguePlacementPrompt(pendingFor("target", options, { prompt: ONE }))).toBe(true);
    expect(isPlaguePlacementPrompt(pendingFor("target", options, { prompt: "Choose a target" }))).toBe(false);
    expect(isPlaguePlacementPrompt(pendingFor("target", options, { prompt: MANY, min: 1, max: 2 }))).toBe(false);
    expect(isPlaguePlacementPrompt(pendingFor("pick", options, { prompt: MANY }))).toBe(false);
    expect(
      isPlaguePlacementPrompt(pendingFor("target", [...options, { key: "hero:p2", label: "Hero", player: "p2" }], { prompt: MANY })),
    ).toBe(false);
    expect(isPlaguePlacementPrompt(pendingFor("target", [], { prompt: MANY }))).toBe(false);
    expect(isPlaguePlacementPrompt(waitingPending)).toBe(false);
    expect(isPlaguePlacementPrompt(null)).toBe(false);
  });

  it("selects an option by its id even when it names its zone too (R177)", () => {
    expect(selectionForOption(options[2]!)).toEqual({ pick: "instance", instanceId: "t1" });
    expect(selectionForOption({ key: "zone:p1:units:2", label: "Lane 2", player: "p1", row: "units", lane: 2 })).toEqual({
      pick: "zone",
      player: "p1",
      row: "units",
      lane: 2,
    });
  });

  it("lights the cards and the zone a face-down card lies in (R4781000: the zone for any target prompt)", () => {
    const lit = pendingHighlight(view, placement);
    expect(lit.has(testid.card("u1"))).toBe(true);
    expect(lit.has(testid.card("e1"))).toBe(true);
    expect(lit.has(testid.zone("opponent", "backrow", 3))).toBe(true);
    const other = pendingHighlight(view, pendingFor("target", options, { prompt: "Choose a target" }));
    // R4781000: any `target` prompt for the viewer lights the zone a face-down card lies in now.
    expect(other.has(testid.zone("opponent", "backrow", 3))).toBe(true);
  });

  it("answers a click on an offered unit, or on the zone of a face-down card, with the engine's answer", () => {
    expect(answerPlaguePlacement(view, [], placement, { on: "unit", instanceId: "e1", side: "opponent", lane: 1 })).toEqual(
      answer("e1"),
    );
    expect(answerPlaguePlacement(view, [], placement, { on: "unit", instanceId: "u1", side: "you", lane: 1 })).toEqual(
      answer("u1"),
    );
    expect(answerPlaguePlacement(view, [], placement, { on: "zone", side: "opponent", row: "backrow", lane: 3 })).toEqual(
      answer("t1"),
    );
    // The body the engine itself lists wins, as for a list.
    const listed = answer("t1");
    expect(answerPlaguePlacement(view, [listed], placement, { on: "zone", side: "opponent", row: "backrow", lane: 3 })).toBe(
      listed,
    );
  });

  it("answers nothing else: another zone, a card or hero it did not offer, a hand card, another prompt", () => {
    const click = (target: Parameters<typeof answerPlaguePlacement>[3], pending: PendingView | null = placement) =>
      answerPlaguePlacement(view, [], pending, target);
    expect(click({ on: "zone", side: "opponent", row: "backrow", lane: 4 })).toBeNull();
    // Your side's zone 3 is not their face-down card's.
    expect(click({ on: "zone", side: "you", row: "backrow", lane: 3 })).toBeNull();
    // A zone holding a card with an id is picked by that card, not by the zone.
    expect(click({ on: "zone", side: "opponent", row: "units", lane: 1 })).toBeNull();
    expect(click({ on: "unit", instanceId: "u2", side: "you", lane: 2 })).toBeNull();
    expect(click({ on: "backrow", instanceId: "b9", side: "you", lane: 1 })).toBeNull();
    expect(click({ on: "hand", instanceId: "h1" })).toBeNull();
    expect(click({ on: "hero", side: "opponent" })).toBeNull();
    const target = pendingFor("target", options, { prompt: "Choose a target" });
    expect(click({ on: "unit", instanceId: "e1", side: "opponent", lane: 1 }, target)).toBeNull();
    expect(click({ on: "unit", instanceId: "e1", side: "opponent", lane: 1 }, waitingPending)).toBeNull();
    expect(click({ on: "unit", instanceId: "e1", side: "opponent", lane: 1 }, null)).toBeNull();
  });
});

describe("R4781000 a target prompt is answered on the board", () => {
  const view = seatedView();
  const options: PendingOption[] = [
    { key: "instance:e1", label: "Theirs", instanceId: "e1", defId: "core-002" },
    { key: "instance:u1", label: "Mine", instanceId: "u1", defId: "core-002" },
    { key: "instance:t1", label: "Face-down card", instanceId: "t1", player: "p2", row: "backrow", lane: 3 },
    { key: "hero:p2", label: "Enemy hero", player: "p2" },
  ];
  const single = pendingFor("target", options, { prompt: "Choose a target" });
  // A hand card and a zone selection stay list-only: offered, but no board click names them.
  const multi = pendingFor(
    "target",
    [
      ...options,
      { key: "instance:h1", label: "Hand", instanceId: "h1", defId: "core-002" },
      { key: "zone:p1:units:2", label: "Lane 2", player: "p1", row: "units", lane: 2 },
    ],
    { prompt: "Choose up to two targets", min: 1, max: 2 },
  );
  const answer = (instanceId: string): ActionBody => ({
    type: "answer",
    choiceId: "ch1",
    selection: [{ pick: "instance", instanceId }],
  });

  it("matches a lit enemy unit, a lit own unit, a lit hero and a lit face-down card's zone", () => {
    expect(matchTargetOption(view, single, { on: "unit", instanceId: "e1", side: "opponent", lane: 1 })).toBe(options[0]);
    expect(matchTargetOption(view, single, { on: "unit", instanceId: "u1", side: "you", lane: 1 })).toBe(options[1]);
    expect(matchTargetOption(view, single, { on: "hero", side: "opponent" })).toBe(options[3]);
    expect(matchTargetOption(view, single, { on: "zone", side: "opponent", row: "backrow", lane: 3 })).toBe(options[2]);
  });

  it("matches nothing else: a hand card, an unoffered click, a list-only zone, another prompt", () => {
    // A hand card answers from the list, even when offered.
    expect(matchTargetOption(view, multi, { on: "hand", instanceId: "h1" })).toBeNull();
    // A zone selection answers from the list too.
    expect(matchTargetOption(view, multi, { on: "zone", side: "you", row: "units", lane: 2 })).toBeNull();
    expect(matchTargetOption(view, single, { on: "unit", instanceId: "u2", side: "you", lane: 2 })).toBeNull();
    expect(matchTargetOption(view, single, { on: "hero", side: "you" })).toBeNull();
    expect(matchTargetOption(view, single, { on: "zone", side: "you", row: "backrow", lane: 3 })).toBeNull();
    expect(matchTargetOption(view, single, { on: "switch", instanceId: "u1" })).toBeNull();
    expect(matchTargetOption(view, waitingPending, { on: "unit", instanceId: "e1", side: "opponent", lane: 1 })).toBeNull();
    expect(matchTargetOption(view, null, { on: "unit", instanceId: "e1", side: "opponent", lane: 1 })).toBeNull();
    expect(
      matchTargetOption(view, pendingFor("mode", options, { prompt: "Choose a target" }), {
        on: "unit",
        instanceId: "e1",
        side: "opponent",
        lane: 1,
      }),
    ).toBeNull();
    const placement = pendingFor("target", options.slice(0, 3), { prompt: "Place 3 Plague Counters on a permanent" });
    expect(
      matchTargetOption(view, placement, { on: "unit", instanceId: "e1", side: "opponent", lane: 1 }),
    ).toBeNull();
  });

  it("answers a one-pick click at once with the engine's listed body, and nothing for several picks", () => {
    const listed = answer("e1");
    expect(answerTargetPrompt(view, [listed], single, { on: "unit", instanceId: "e1", side: "opponent", lane: 1 })).toBe(
      listed,
    );
    expect(answerTargetPrompt(view, [], single, { on: "hero", side: "opponent" })).toEqual({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "hero", player: "p2" }],
    });
    expect(answerTargetPrompt(view, [], single, { on: "zone", side: "opponent", row: "backrow", lane: 3 })).toEqual(
      answer("t1"),
    );
    // A prompt of several picks toggles instead, so it sends nothing.
    expect(answerTargetPrompt(view, [], multi, { on: "unit", instanceId: "e1", side: "opponent", lane: 1 })).toBeNull();
    expect(answerTargetPrompt(view, [], single, { on: "unit", instanceId: "u2", side: "you", lane: 2 })).toBeNull();
  });

  it("maps several-pick options to card, hero and hidden-zone testids, and nothing for one pick", () => {
    const keys = targetBoardKeys(view, multi);
    expect(keys?.get(testid.card("e1"))).toBe("instance:e1");
    expect(keys?.get(testid.card("u1"))).toBe("instance:u1");
    expect(keys?.get(testid.zone("opponent", "backrow", 3))).toBe("instance:t1");
    expect(keys?.get(testid.hero("opponent"))).toBe("hero:p2");
    // A hand card and a zone selection keep no board key.
    expect(keys?.get(testid.handCard("h1"))).toBeUndefined();
    expect(keys?.get(testid.zone("you", "units", 2))).toBeUndefined();
    expect(targetBoardKeys(view, single)).toBeNull();
    const placement = pendingFor("target", options.slice(0, 3), { prompt: "Place 3 Plague Counters on a permanent" });
    expect(targetBoardKeys(view, placement)).toBeNull();
    expect(targetBoardKeys(view, pendingFor("mode", options, { prompt: "Choose a target" }))).toBeNull();
    expect(targetBoardKeys(view, waitingPending)).toBeNull();
    expect(targetBoardKeys(view, null)).toBeNull();
  });
});

describe("R3777001 a face-down enemy backrow card is a play's target by the zone its back lies in", () => {
  const hiddenTargets: NonNullable<PlayerView["hiddenTargets"]> = [
    { instanceId: "t1", zone: { player: "p2", row: "backrow", lane: 2 } },
  ];
  // Their lane 2 is a back with no id (R33); their lane 4 is a public Field Spell.
  const backrow = [null, faceDownBackrow, null, faceUpBackrow("p2", { instanceId: "b1" }), null];
  const view = (withHidden = true): PlayerView => {
    const seated = seatedView();
    return {
      ...seated,
      opponent: { ...seated.opponent, backrow },
      ...(withHidden ? { hiddenTargets } : {}),
    };
  };
  const aimed = (instanceId: string): ActionBody => ({
    type: "play",
    instanceId: "h1",
    targets: [{ pick: "instance", instanceId }],
  });
  const legal: ActionBody[] = [aimed("t1"), aimed("b1"), { type: "endTurn" }];
  const building = (shown: PlayerView): Interaction => onClickTarget(shown, legal, IDLE, { on: "hand", instanceId: "h1" }).interaction;

  it("R3777001 names the zone of the hidden target, and nothing for an id it does not list", () => {
    expect(hiddenTargetZone(view(), "t1")).toEqual({ side: "opponent", row: "backrow", lane: 2 });
    expect(hiddenTargetZone(view(), "b1")).toBeNull();
    expect(hiddenTargetZone(view(false), "t1")).toBeNull();
    expect(selectionTestid(view(), { pick: "instance", instanceId: "t1" })).toBe(testid.zone("opponent", "backrow", 2));
    expect(selectionTestid(view(), { pick: "instance", instanceId: "b1" })).toBe(testid.card("b1"));
  });

  it("R3777001 lights the zone of the face-down target while the play is built", () => {
    const shown = view();
    const lit = highlightFor(shown, legal, building(shown));
    expect(lit.legal.has(testid.zone("opponent", "backrow", 2))).toBe(true);
    expect(lit.glow?.has(testid.zone("opponent", "backrow", 2))).toBe(true);
    expect(lit.legal.has(testid.card("b1"))).toBe(true);
    // Without the view's word for it, the back's zone is not lit: nothing says which id lies there.
    const bare = view(false);
    expect(highlightFor(bare, legal, building(bare)).legal.has(testid.zone("opponent", "backrow", 2))).toBe(false);
  });

  it("R3777001 a click on that zone sends the play naming the hidden id, and no other zone sends anything", () => {
    const shown = view();
    const lane = (side: "you" | "opponent", at: number): ClickTarget => ({ on: "zone", side, row: "backrow", lane: at });
    expect(onClickTarget(shown, legal, building(shown), lane("opponent", 2)).action).toEqual(aimed("t1"));
    expect(onClickTarget(shown, legal, building(shown), lane("opponent", 3)).action).toBeUndefined();
    expect(onClickTarget(shown, legal, building(shown), lane("you", 2)).action).toBeUndefined();
    const bare = view(false);
    expect(onClickTarget(bare, legal, building(bare), lane("opponent", 2)).action).toBeUndefined();
    expect(onClickTarget(shown, legal, IDLE, lane("opponent", 2)).action).toBeUndefined();
  });
});

describe("R3768000 a greyed Activate press returns the view's reason", () => {
  const ACTIVATE = { on: "activate", instanceId: "u1" } as const;
  const SPENT = "that ability has already been used this turn";
  const viewWith = (activations?: ActivationView[]): PlayerView =>
    seatedView({
      you: emptySide("p1", { units: [unit("p1", { instanceId: "u1", ...(activations === undefined ? {} : { activations }) }), null, null, null, null] }),
    });
  const ping = (reason?: string): ActivationView => ({ ability: "ping", label: "x", usesLeft: 0, usable: false, ...(reason === undefined ? {} : { reason }) });

  it("R3768000 an activate click with no listed activation returns the reason as its notice", () => {
    const result = onClickTarget(viewWith([ping(SPENT)]), [{ type: "endTurn" }], IDLE, ACTIVATE);
    expect(result).toEqual({ interaction: IDLE, notice: SPENT });
    expect(result.action).toBeUndefined();
  });

  it("R3768000 a named ability takes its own reason, and an unlisted one gives no notice", () => {
    const view = viewWith([ping(SPENT), { ...ping("not enough mana"), ability: "zap" }]);
    expect(onClickTarget(view, [], IDLE, { ...ACTIVATE, ability: "zap" }).notice).toBe("not enough mana");
    expect(onClickTarget(view, [], IDLE, { ...ACTIVATE, ability: "nope" })).toEqual({ interaction: IDLE });
  });

  it("R3768000 a card the view lists no activations for gives no notice, and a missing reason falls back to NOT_NOW", () => {
    expect(onClickTarget(viewWith(), [], IDLE, ACTIVATE)).toEqual({ interaction: IDLE });
    expect(onClickTarget(viewWith([ping()]), [], IDLE, ACTIVATE).notice).toBe(NOT_NOW);
  });

  it("R3768000 an Activate press while an attack is picked is greyed too: a notice, no activation, the attack kept", () => {
    const view = viewWith([{ ...ping(), usable: true, usesLeft: 1 }]);
    const activate: ActionBody = { type: "activate", instanceId: "u1", ability: "ping" };
    const attacking: Interaction = { stage: "attacking", attackerId: "u2", candidates: [] };
    const result = onClickTarget(view, [activate], attacking, ACTIVATE);
    expect(result).toEqual({ interaction: attacking, notice: NOT_NOW });
    expect(result.action).toBeUndefined();
  });
});
