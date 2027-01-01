// R10343025: a Two-Man pair on the board: both cards in their one zone, the front on the left, the rear used as any Unit.

import { CATALOG } from "@jackioh/cards";
import type { ActionBody, ActivationView, PlayerView, UnitView } from "@jackioh/shared";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { withCatalog } from "../test/board.tsx";
import { baseView, emptySide, faceUpBackrow, unit } from "../test/fixtures.ts";
import { locateInstance } from "./animations.ts";
import Board from "./Board.tsx";
import { cardInView } from "./cardInView.ts";
import { CatalogContext, lookupFromDefs } from "./catalog.ts";
import { testid } from "./contract.ts";
import Game from "./Game.tsx";

const PING: ActivationView = { ability: "ping", label: "Deal {damage} damage.", usesLeft: 1, usable: true };

afterEach(cleanup);

/** A Smoke in front of `rear`, in your middle zone, over `buried` dormant cards. */
function pairView(over: Partial<UnitView> = {}, buried = 0): PlayerView {
  const rear = unit("p1", { instanceId: "rear", attack: 4, health: 6, maxHealth: 6, canAct: true, ...over });
  const front = unit("p1", { instanceId: "front", defId: "vaingloriousplus-t-smoke", type: "Field Spell", canAct: false, buried, rears: [rear] });
  return baseView({
    you: emptySide("p1", { units: [null, null, front, null, null] }),
    opponent: emptySide("p2", { hand: { count: 0 }, units: [unit("p2", { instanceId: "foe" }), null, null, null, null] }),
  });
}

function order(zone: HTMLElement): (string | undefined)[] {
  return [...zone.querySelectorAll<HTMLElement>('[data-testid^="card-"]')].map((card) => card.dataset["testid"]);
}

describe("R10343025 a Two-Man pair", () => {
  it("R10343025 stands in one zone, the front on the left, and its rear is drawn as a Unit with its own numbers", () => {
    render(withCatalog(<Board view={pairView()} />));
    const zone = screen.getByTestId(testid.zone("you", "units", 3));
    expect(zone.dataset["pair"]).toBe("2");
    expect(order(zone)).toEqual([testid.card("front"), testid.card("rear")]);
    expect(zone.querySelectorAll(":scope > .pair-seat > .card")).toHaveLength(2);
    const rear = screen.getByTestId(testid.card("rear"));
    expect(rear.querySelector(".stat-attack")?.getAttribute("data-attack")).toBe("4");
    expect(rear.querySelector(".stat-health")?.getAttribute("data-health")).toBe("6");
  });

  it("R10343025 draws a lone card in its zone with no seat around it", () => {
    render(withCatalog(<Board view={pairView()} />));
    const zone = screen.getByTestId(testid.zone("opponent", "units", 1));
    expect(zone.dataset["pair"]).toBeUndefined();
    expect(zone.querySelector(":scope > .card")).not.toBeNull();
  });

  it("R10343025 stands in a backrow zone too, behind a public card", () => {
    const rear = unit("p1", { instanceId: "rear" });
    const view = baseView({
      you: emptySide("p1", { backrow: [faceUpBackrow("p1", { instanceId: "front", defId: "vaingloriousplus-t-smoke", type: "Field Spell", rears: [rear] }), null, null, null, null] }),
    });
    render(withCatalog(<Board view={view} />));
    expect(order(screen.getByTestId(testid.zone("you", "backrow", 1)))).toEqual([testid.card("front"), testid.card("rear")]);
  });

  it("R10343025 a rear attacks from its own card and shows its own Activate", () => {
    const attack: ActionBody = { type: "attack", attackerId: "rear", targetId: "foe" };
    const onAction = vi.fn();
    render(
      <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
        <Game view={pairView({ activations: [PING] })} legal={[attack, { type: "activate", instanceId: "rear", ability: "ping" }]} onAction={onAction} />
      </CatalogContext.Provider>,
    );
    expect(screen.getByTestId(testid.card("rear")).dataset["legal"]).toBe("true");
    expect(screen.getByTestId(testid.card("front")).dataset["legal"]).not.toBe("true");
    expect(screen.getByTestId("activate-rear")).toBeInstanceOf(HTMLElement);
    fireEvent.click(screen.getByTestId(testid.card("rear")));
    fireEvent.click(screen.getByTestId(testid.card("foe")));
    expect(onAction).toHaveBeenCalledWith(attack);
  });

  it("R10343025 finds a rear by its id where the animations and the log look it up", () => {
    const view = pairView();
    expect(cardInView(view, "rear")?.instanceId).toBe("rear");
    expect(locateInstance(view, "rear")).toBe(testid.card("rear"));
  });
});

describe("R10742012 a Trap set on a unit zone", () => {
  const trap = () => faceUpBackrow("p1", { instanceId: "trap", defId: "core-041", type: "Trap" });

  it("R10742012 lies behind the Unit there, in the same zone", () => {
    const view = baseView({
      you: emptySide("p1", { units: [null, null, unit("p1", { instanceId: "front" }), null, null], setInUnits: [{ lane: 3, behind: true, card: trap() }] }),
    });
    render(withCatalog(<Board view={view} />));
    expect(order(screen.getByTestId(testid.zone("you", "units", 3)))).toEqual([testid.card("front"), testid.card("trap")]);
    expect(cardInView(view, "trap")?.instanceId).toBe("trap");
  });

  it("R10742012 lies behind a Unit in the backrow, in that zone alone", () => {
    const standing = faceUpBackrow("p1", { instanceId: "front", type: "Unit" });
    const view = baseView({
      you: emptySide("p1", { backrow: [standing, null, null, null, null], setInUnits: [{ row: "backrow", lane: 1, behind: true, card: trap() }] }),
    });
    render(withCatalog(<Board view={view} />));
    expect(order(screen.getByTestId(testid.zone("you", "backrow", 1)))).toContain(testid.card("trap"));
    expect(screen.getByTestId(testid.zone("you", "units", 1)).querySelector(`[data-testid="${testid.card("trap")}"]`)).toBeNull();
  });

  it("R10742012 shows the other seat a back and nothing of the card", () => {
    const view = baseView({
      opponent: emptySide("p2", {
        hand: { count: 0 },
        units: [unit("p2", { instanceId: "foe" }), null, null, null, null],
        setInUnits: [{ lane: 1, behind: true, card: { faceDown: true } }],
      }),
    });
    render(withCatalog(<Board view={view} />));
    const zone = screen.getByTestId(testid.zone("opponent", "units", 1));
    expect(zone.dataset["pair"]).toBe("2");
    expect(order(zone)).toEqual([testid.card("foe")]);
  });
});
