// Issue #8515: the board shows a Unit summoned to attack at once through its whole attack.
// A Rush Token Launcher Activate summons its Rush Token and forces it onto an enemy Unit in one batch;
// the token often dies in the trade. The token must land with its real face, lunge, take the hit back,
// and only then play its death.

import type { GameEvent, PlayerView } from "@jackioh/shared";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { ANIMATIONS } from "./animations.ts";
import { testid } from "./contract.ts";
import Game from "./Game.tsx";
import { __resetSettingsForTests } from "../settings/store.ts";
import { withCatalog } from "../test/board.tsx";
import { baseView, emptySide, unit, withEvents } from "../test/fixtures.ts";

const TOKEN = "t1";
const FOE = "e1";

function preView(): PlayerView {
  return baseView({
    you: emptySide("p1", { units: [null, null, null, null, null] }),
    opponent: emptySide("p2", { units: [unit("p2", { instanceId: FOE, defId: "core-008", attack: 4, health: 4, maxHealth: 4 }), null, null, null, null] }),
  });
}

function batch(): GameEvent[] {
  return [
    { type: "summoned", player: "p1", instanceId: TOKEN, defId: "core-t-rush", row: "units", lane: 1, sourceId: "launcher1" },
    { type: "attackDeclared", attackerId: TOKEN, targetId: FOE, forced: true },
    { type: "damage", sourceId: TOKEN, targetId: FOE, amount: 3, combat: true },
    { type: "damage", sourceId: FOE, targetId: TOKEN, amount: 4, combat: true },
    { type: "destroyed", instanceId: TOKEN, defId: "core-t-rush", owner: "p1", controller: "p1", attack: 3, maxHealth: 3, killerId: FOE },
  ];
}

function newestDead(): PlayerView {
  return baseView({
    you: emptySide("p1", { units: [null, null, null, null, null] }),
    opponent: emptySide("p2", { units: [unit("p2", { instanceId: FOE, defId: "core-008", attack: 4, health: 1, maxHealth: 4 }), null, null, null, null] }),
  });
}

function newestAlive(): PlayerView {
  return baseView({
    you: emptySide("p1", { units: [unit("p1", { instanceId: TOKEN, defId: "core-t-rush", attack: 3, health: 1, maxHealth: 3 }), null, null, null, null] }),
    opponent: emptySide("p2", { units: [unit("p2", { instanceId: FOE, defId: "core-008", attack: 4, health: 1, maxHealth: 4 }), null, null, null, null] }),
  });
}

function zoneOf(card: HTMLElement): string | null {
  return card.closest('[data-testid^="zone-"]')?.getAttribute("data-testid") ?? null;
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

describe("issue #8515 a summoned Unit plays its forced attack on its own card", () => {
  it("the token lunges on its face, then leaves with the batch when it dies", () => {
    const before = withEvents(preView(), []);
    const events = batch();
    const after = withEvents(newestDead(), events);
    const onAction = vi.fn();
    const { rerender } = render(withCatalog(<Game view={before} legal={[]} onAction={onAction} />));
    rerender(withCatalog(<Game view={after} legal={[]} onAction={onAction} />));

    // Past the summon's scale and onto the lunge.
    act(() => {
      vi.advanceTimersByTime(ANIMATIONS.summoned.durationMs);
    });
    const card = screen.getByTestId(testid.card(TOKEN));
    expect(zoneOf(card)).toBe(testid.zone("you", "units", 1));
    expect(card.getAttribute("data-def-id")).toBe("core-t-rush");
    expect(card.getAttribute("data-animating")).toBe("attackDeclared");

    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    expect(screen.queryByTestId(testid.card(TOKEN))).toBeNull();
  });

  it("a surviving token stays shown after its attack", () => {
    const before = withEvents(preView(), []);
    const events = batch().slice(0, 3);
    const after = withEvents(newestAlive(), events);
    const onAction = vi.fn();
    const { rerender } = render(withCatalog(<Game view={before} legal={[]} onAction={onAction} />));
    rerender(withCatalog(<Game view={after} legal={[]} onAction={onAction} />));

    act(() => {
      vi.advanceTimersByTime(ANIMATIONS.summoned.durationMs);
    });
    const card = screen.getByTestId(testid.card(TOKEN));
    expect(card.getAttribute("data-def-id")).toBe("core-t-rush");
    expect(card.getAttribute("data-animating")).toBe("attackDeclared");

    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    const stood = screen.getByTestId(testid.card(TOKEN));
    expect(stood.getAttribute("data-def-id")).toBe("core-t-rush");
    expect(stood.getAttribute("data-animating")).toBeNull();
  });
});
