// S6: B16 data-glow follows highlight.glow; B17 data-condition-active follows CardView.conditionActive (R195);
// R1844001 data-pareto-optimal follows CardView.paretoOptimal.

import type { ActionBody, CardView, PlayerView } from "@jackioh/shared";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { IDLE, highlightFor, onClickTarget, type Interaction } from "../../game/actions.ts";
import { testid } from "../../game/contract.ts";
import Game from "../../game/Game.tsx";
import {
  baseView,
  card,
  emptySide,
  faceDownBackrow,
  faceUpBackrow,
  heroPower,
  pendingFor,
  unit,
} from "../fixtures.ts";

afterEach(cleanup);

const noop = (): void => undefined;

function boardView(over: Partial<PlayerView> = {}): PlayerView {
  return baseView({
    you: emptySide("p1", {
      hero: { health: 30, armor: 0, powers: [heroPower], power: heroPower },
      hand: [
        card({ instanceId: "h1", defId: "core-002", cost: 1 }),
        card({ instanceId: "h2", defId: "core-019", cost: 3 }),
        card({ instanceId: "h3", defId: "core-077", cost: 6 }),
      ],
      units: [unit("p1", { instanceId: "u1" }), unit("p1", { instanceId: "u2" }), null, null, null],
      backrow: [faceUpBackrow("p1", { instanceId: "b1", defId: "core-020", type: "Field Spell" }), null, null, null, null],
    }),
    opponent: emptySide("p2", {
      hand: { count: 3 },
      units: [unit("p2", { instanceId: "e1" }), null, null, null, null],
      backrow: [faceDownBackrow, null, null, null, null],
    }),
    ...over,
  });
}

const LEGAL: ActionBody[] = [
  { type: "play", instanceId: "h1", zone: { row: "units", lane: 3 } },
  { type: "play", instanceId: "h1", zone: { row: "units", lane: 4 } },
  { type: "play", instanceId: "h2", targets: [{ pick: "instance", instanceId: "e1" }] },
  { type: "play", instanceId: "h2", targets: [{ pick: "hero", player: "p2" }] },
  { type: "attack", attackerId: "u1", targetId: "e1" },
  { type: "attack", attackerId: "u1", targetId: "hero-p2" },
  { type: "switchPosition", instanceId: "u2" },
  { type: "activatePower", instanceId: "power-1" },
  { type: "endTurn" },
  { type: "offerDraw" },
  { type: "concede" },
];

function ownHand(view: PlayerView): CardView[] {
  const hand = view.you.hand;
  if (!Array.isArray(hand)) throw new Error("the viewer's own hand should be full cards");
  return hand;
}

function zoneTestid(side: "you" | "opponent", row: "units" | "backrow", lane: number): string {
  return `zone-${side}-${row}-${lane}`;
}

function glowableTestids(view: PlayerView): string[] {
  const ids: string[] = ownHand(view).map((c) => testid.handCard(c.instanceId));
  for (const side of ["you", "opponent"] as const) {
    const seat = side === "you" ? view.you : view.opponent;
    for (const u of seat.units) if (u !== null) ids.push(testid.card(u.instanceId));
    for (const b of seat.backrow) if (b !== null && !b.faceDown) ids.push(testid.card(b.instanceId));
    for (const row of ["units", "backrow"] as const) {
      for (let lane = 1; lane <= 5; lane += 1) ids.push(zoneTestid(side, row, lane));
    }
    ids.push(testid.hero(side));
  }
  if (view.you.hero.power !== null) ids.push(testid.power);
  ids.push(testid.endTurn);
  return ids;
}

function byTestid(id: string): Element {
  const el = document.querySelector(`[data-testid="${id}"]`);
  if (el === null) throw new Error(`nothing renders data-testid="${id}"`);
  return el;
}

function expectDomGlow(view: PlayerView, glow: ReadonlySet<string>): void {
  for (const id of glowableTestids(view)) {
    expect(byTestid(id).getAttribute("data-glow"), id).toBe(glow.has(id) ? "ready" : null);
  }
  for (const el of document.querySelectorAll("[data-glow]")) {
    const id = el.getAttribute("data-testid") ?? "(no testid)";
    expect(glow.has(id), `${id} carries data-glow but is not in highlight.glow`).toBe(true);
    expect(el.getAttribute("data-glow"), id).toBe("ready");
  }
}

function glowFor(view: PlayerView, legal: readonly ActionBody[], interaction: Interaction): ReadonlySet<string> {
  return highlightFor(view, legal, interaction).glow ?? new Set<string>();
}

describe("B16 data-glow on the board follows highlight.glow", () => {
  it("B16 at rest: playable hand cards, the ready attacker and the power glow; nothing else does", () => {
    const view = boardView();
    render(<Game view={view} legal={LEGAL} onAction={noop} />);

    const glow = glowFor(view, LEGAL, IDLE);
    for (const id of [testid.handCard("h1"), testid.handCard("h2"), testid.card("u1"), testid.power]) {
      expect(glow.has(id), id).toBe(true);
    }
    expectDomGlow(view, glow);

    expect(screen.getByTestId(testid.card("u2"))).not.toHaveAttribute("data-glow");
    expect(screen.getByTestId(testid.endTurn)).not.toHaveAttribute("data-glow");
    expect(screen.getByTestId(testid.offerDraw)).not.toHaveAttribute("data-glow");
    expect(screen.getByTestId(testid.concede)).not.toHaveAttribute("data-glow");
    expect(screen.getByTestId(testid.handCard("h3"))).not.toHaveAttribute("data-glow");
  });

  it("B16 with a card selected, its zones glow and the hand does not", () => {
    const view = boardView();
    render(<Game view={view} legal={LEGAL} onAction={noop} />);

    fireEvent.click(screen.getByTestId(testid.handCard("h1")));

    const playing = onClickTarget(view, LEGAL, IDLE, { on: "hand", instanceId: "h1" }).interaction;
    const glow = glowFor(view, LEGAL, playing);
    expect(glow.has(testid.zone("you", "units", 3))).toBe(true);
    expect(glow.has(testid.zone("you", "units", 4))).toBe(true);
    expectDomGlow(view, glow);

    expect(screen.getByTestId(testid.zone("you", "units", 3))).toHaveAttribute("data-glow", "ready");
    expect(screen.getByTestId(testid.handCard("h1"))).not.toHaveAttribute("data-glow");
    expect(screen.getByTestId(testid.handCard("h2"))).not.toHaveAttribute("data-glow");
    expect(screen.getByTestId(testid.zone("you", "units", 5))).not.toHaveAttribute("data-glow");
  });

  it("B16 with an attacker selected, the enemy unit and hero glow and the attacker does not", () => {
    const view = boardView();
    render(<Game view={view} legal={LEGAL} onAction={noop} />);

    fireEvent.click(screen.getByTestId(testid.card("u1")));

    const attacking = onClickTarget(view, LEGAL, IDLE, { on: "unit", instanceId: "u1", side: "you", lane: 1 })
      .interaction;
    const glow = glowFor(view, LEGAL, attacking);
    expectDomGlow(view, glow);

    expect(screen.getByTestId(testid.card("e1"))).toHaveAttribute("data-glow", "ready");
    expect(screen.getByTestId(testid.hero("opponent"))).toHaveAttribute("data-glow", "ready");
    expect(screen.getByTestId(testid.card("u1"))).not.toHaveAttribute("data-glow");
    expect(screen.getByTestId(testid.hero("you"))).not.toHaveAttribute("data-glow");
    expect(screen.getByTestId(testid.power)).not.toHaveAttribute("data-glow");
  });

  it("B16 with the viewer's prompt open, the cells its options name glow", () => {
    const view = boardView({
      pending: pendingFor("target", [
        { key: "instance:e1", label: "Enemy", instanceId: "e1" },
        { key: "hero:p2", label: "Enemy hero", player: "p2" },
      ]),
    });
    render(<Game view={view} legal={[]} onAction={noop} />);

    const glow = glowFor(view, [], IDLE);
    expectDomGlow(view, glow);
    expect(screen.getByTestId(testid.card("e1"))).toHaveAttribute("data-glow", "ready");
    expect(screen.getByTestId(testid.hero("opponent"))).toHaveAttribute("data-glow", "ready");
  });

  it("B16 end-turn glows once nothing else can act, and draw and concede still do not", () => {
    const view = boardView();
    const legal: ActionBody[] = [{ type: "endTurn" }, { type: "offerDraw" }, { type: "concede" }];
    render(<Game view={view} legal={legal} onAction={noop} />);

    const glow = glowFor(view, legal, IDLE);
    expectDomGlow(view, glow);
    expect(screen.getByTestId(testid.endTurn)).toHaveAttribute("data-glow", "ready");
    expect(screen.getByTestId(testid.offerDraw)).not.toHaveAttribute("data-glow");
    expect(screen.getByTestId(testid.concede)).not.toHaveAttribute("data-glow");
  });

  it("B16 with no legal actions nothing on the board carries data-glow", () => {
    const view = boardView();
    render(<Game view={view} legal={[]} onAction={noop} />);

    expect(document.querySelectorAll("[data-glow]")).toHaveLength(0);
  });

  it("B16 a legal element without glow keeps data-legal and gets no data-glow", () => {
    const view = boardView();
    render(<Game view={view} legal={LEGAL} onAction={noop} />);

    // Glow does not replace the data-legal click gate.
    const u2 = screen.getByTestId(testid.card("u2"));
    expect(u2).toHaveAttribute("data-legal", "true");
    expect(u2).not.toHaveAttribute("data-glow");
    const u1 = screen.getByTestId(testid.card("u1"));
    expect(u1).toHaveAttribute("data-legal", "true");
    expect(u1).toHaveAttribute("data-glow", "ready");
  });
});

function flaggedView(): PlayerView {
  return baseView({
    you: emptySide("p1", {
      hero: { health: 30, armor: 0, powers: [heroPower], power: heroPower },
      hand: [
        card({ instanceId: "h1", defId: "core-010", cost: 0, conditionActive: true }),
        card({ instanceId: "h2", defId: "core-019", cost: 3 }),
      ],
      units: [
        unit("p1", { instanceId: "u1", conditionActive: true }),
        unit("p1", { instanceId: "u2" }),
        null,
        null,
        null,
      ],
      backrow: [
        faceUpBackrow("p1", { instanceId: "b1", defId: "core-093", type: "Field Spell", conditionActive: true }),
        faceUpBackrow("p1", { instanceId: "b2", defId: "core-020", type: "Field Spell" }),
        null,
        null,
        null,
      ],
    }),
    opponent: emptySide("p2", {
      hand: { count: 4 },
      units: [unit("p2", { instanceId: "e1" }), null, null, null, null],
      backrow: [faceDownBackrow, faceDownBackrow, null, null, null],
    }),
  });
}

function conditionTestids(): string[] {
  return [...document.querySelectorAll("[data-condition-active]")]
    .map((el) => el.getAttribute("data-testid") ?? "(no testid)")
    .sort();
}

describe("B17 data-condition-active follows the view's conditionActive", () => {
  it("B17 hand, unit and backrow roots carry it exactly when their CardView does, and nothing else does", () => {
    render(<Game view={flaggedView()} legal={[]} onAction={noop} />);

    expect(conditionTestids()).toEqual([testid.card("b1"), testid.card("u1"), testid.handCard("h1")].sort());
    for (const id of [testid.handCard("h1"), testid.card("u1"), testid.card("b1")]) {
      expect(screen.getByTestId(id)).toHaveAttribute("data-condition-active", "true");
    }
    for (const id of [testid.handCard("h2"), testid.card("u2"), testid.card("b2"), testid.card("e1")]) {
      expect(screen.getByTestId(id)).not.toHaveAttribute("data-condition-active");
    }
  });

  it("B17 card backs never carry it: the opponent's hand and face-down backrow", () => {
    render(<Game view={flaggedView()} legal={[]} onAction={noop} />);

    const theirHand = screen.getByTestId("hand-opponent");
    expect(theirHand.querySelectorAll("[data-condition-active]")).toHaveLength(0);
    for (let lane = 1; lane <= 5; lane += 1) {
      const zone = screen.getByTestId(zoneTestid("opponent", "backrow", lane));
      expect(zone.querySelectorAll("[data-condition-active]"), `opponent backrow ${lane}`).toHaveLength(0);
    }
  });

  it("B17 the flag and the green glow are separate attributes on one playable card", () => {
    const legal: ActionBody[] = [
      { type: "play", instanceId: "h1" },
      { type: "play", instanceId: "h2", zone: { row: "units", lane: 3 } },
      { type: "endTurn" },
    ];
    render(<Game view={flaggedView()} legal={legal} onAction={noop} />);

    const flaggedAndPlayable = screen.getByTestId(testid.handCard("h1"));
    expect(flaggedAndPlayable).toHaveAttribute("data-glow", "ready");
    expect(flaggedAndPlayable).toHaveAttribute("data-condition-active", "true");
    const playableOnly = screen.getByTestId(testid.handCard("h2"));
    expect(playableOnly).toHaveAttribute("data-glow", "ready");
    expect(playableOnly).not.toHaveAttribute("data-condition-active");
  });

  it("B17 a flagged card the engine does not list keeps the flag and gets no glow", () => {
    render(<Game view={flaggedView()} legal={[{ type: "endTurn" }]} onAction={noop} />);

    const flagged = screen.getByTestId(testid.handCard("h1"));
    expect(flagged).toHaveAttribute("data-condition-active", "true");
    expect(flagged).not.toHaveAttribute("data-glow");
  });
});

describe("R1844001 the Pareto hint lights the hand cards the view flags", () => {
  it("R1844001 only a flagged hand card carries data-pareto-optimal", () => {
    const view = flaggedView();
    const [first, ...rest] = ownHand(view);
    if (first === undefined) throw new Error("the fixture's hand has a first card");
    view.you.hand = [{ ...first, paretoOptimal: true }, ...rest];
    render(<Game view={view} legal={[]} onAction={noop} />);

    const flagged = [...document.querySelectorAll("[data-pareto-optimal]")].map((el) => el.getAttribute("data-testid"));
    expect(flagged).toEqual([testid.handCard("h1")]);
    expect(screen.getByTestId(testid.handCard("h1"))).toHaveAttribute("data-pareto-optimal", "true");
    expect(screen.getByTestId(testid.handCard("h2"))).not.toHaveAttribute("data-pareto-optimal");
  });
});

describe("R7760040 data-mighty follows the engine's heroic view", () => {
  it("R7760040 a hand card its terms unlocked and a unit that resolved Mighty carry it; nothing else does", () => {
    const view = baseView({
      you: emptySide("p1", {
        hand: [
          card({ instanceId: "h1", defId: "core-002", cost: 1, heroic: { unlocked: true } }),
          card({ instanceId: "h2", defId: "core-019", cost: 3, heroic: { options: ["one"] } }),
        ],
        units: [unit("p1", { instanceId: "u1", heroic: { mighty: true } }), unit("p1", { instanceId: "u2" }), null, null, null],
      }),
      opponent: emptySide("p2", {
        hand: { count: 1 },
        units: [unit("p2", { instanceId: "e1", heroic: { mighty: true } }), null, null, null, null],
      }),
    });
    render(<Game view={view} legal={[]} onAction={noop} />);
    const marked = [...document.querySelectorAll('[data-mighty="true"]')].map((el) => el.getAttribute("data-testid")).sort();
    expect(marked).toEqual([testid.card("e1"), testid.card("u1"), testid.handCard("h1")].sort());
  });
});

/** A board holding the viewer's `hand`, and both rows of units. */
function mightyView(hand: CardView[], mine: ReturnType<typeof unit>[] = [], theirs: ReturnType<typeof unit>[] = []): PlayerView {
  const lanes = (units: ReturnType<typeof unit>[]) => [0, 1, 2, 3, 4].map((at) => units[at] ?? null);
  return baseView({
    you: emptySide("p1", { hand, units: lanes(mine) }),
    opponent: emptySide("p2", { hand: { count: 1 }, units: lanes(theirs) }),
  });
}

function expectGlows(id: string, glow: "ready" | null, condition: boolean): void {
  const el = screen.getByTestId(id);
  expect(el.getAttribute("data-glow"), id).toBe(glow);
  expect(el.getAttribute("data-condition-active"), id).toBe(condition ? "true" : null);
}

describe("R7760040 a Mighty card wears the condition-met glow", () => {
  it("R7760040 a playable Heroic card is green until its Mighty condition is met, then condition-met, and green again if it stops", () => {
    const at = (unlocked: boolean): PlayerView =>
      mightyView([
        card({ instanceId: "h1", defId: "core-002", cost: 1, heroic: unlocked ? { unlocked: true } : { options: ["one"] } }),
        // A Mighty version that only asks for a premium is not Mighty until it is played for it.
        card({ instanceId: "h2", defId: "core-019", cost: 3, heroic: { tribute: 1 } }),
      ]);
    const legal: ActionBody[] = [
      { type: "play", instanceId: "h1" },
      { type: "play", instanceId: "h2" },
      { type: "endTurn" },
    ];
    const { rerender } = render(<Game view={at(false)} legal={legal} onAction={noop} />);

    for (const unlocked of [false, true, false]) {
      rerender(<Game view={at(unlocked)} legal={legal} onAction={noop} />);
      expectGlows(testid.handCard("h1"), "ready", unlocked);
      expectGlows(testid.handCard("h2"), "ready", false);
    }
  });

  it("R7760040 a unit that resolved Mighty has the condition-met glow on either side, and one that did not has none", () => {
    const view = mightyView(
      [],
      [unit("p1", { instanceId: "u1", heroic: { mighty: true } }), unit("p1", { instanceId: "u2", heroic: { options: ["one"] } })],
      [unit("p2", { instanceId: "e1", heroic: { mighty: true } }), unit("p2", { instanceId: "e2" })],
    );
    render(<Game view={view} legal={[]} onAction={noop} />);

    expect(conditionTestids()).toEqual([testid.card("e1"), testid.card("u1")].sort());
  });

  it("R7760040 a Radiant Mighty card has the condition-met glow and keeps its Radiant frame", () => {
    const view = mightyView(
      [card({ instanceId: "h1", defId: "core-002", cost: 1, radiant: true, heroic: { unlocked: true } })],
      [unit("p1", { instanceId: "u1", radiant: true, heroic: { mighty: true } })],
      [unit("p2", { instanceId: "e1", radiant: true, heroic: { mighty: true } })],
    );
    render(<Game view={view} legal={[{ type: "play", instanceId: "h1" }]} onAction={noop} />);

    for (const id of [testid.handCard("h1"), testid.card("u1"), testid.card("e1")]) {
      const el = screen.getByTestId(id);
      expect(el, id).toHaveAttribute("data-condition-active", "true");
      expect(el, id).toHaveAttribute("data-radiant", "true");
      expect(el, id).toHaveClass("radiant");
    }
  });

  it("R7760040 an enemy Mighty unit stays green while it is a target", () => {
    const view = mightyView(
      [],
      [unit("p1", { instanceId: "u1", conditionTargets: ["e2"] })],
      [
        unit("p2", { instanceId: "e1", heroic: { mighty: true } }),
        unit("p2", { instanceId: "e2", heroic: { mighty: true } }),
        unit("p2", { instanceId: "e3", heroic: { mighty: true } }),
      ],
    );
    const legal: ActionBody[] = [
      { type: "attack", attackerId: "u1", targetId: "e1" },
      { type: "attack", attackerId: "u1", targetId: "e2" },
      { type: "endTurn" },
    ];
    render(<Game view={view} legal={legal} onAction={noop} />);
    expectGlows(testid.card("e1"), null, true);

    fireEvent.click(screen.getByTestId(testid.card("u1")));
    // Yellow on a target says the attack's own condition holds against it (R1121), so e1 stays green.
    expectGlows(testid.card("e1"), "ready", false);
    expect(screen.getByTestId(testid.card("e1"))).toHaveAttribute("data-mighty", "true");
    expectGlows(testid.card("e2"), "ready", true);
    // No target of this attack, so nothing to confuse it with.
    expectGlows(testid.card("e3"), null, true);

    fireEvent.click(screen.getByTestId(testid.card("u1")));
    expectGlows(testid.card("e1"), null, true);
  });
});
