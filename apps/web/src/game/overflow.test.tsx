// R318 / §2.4: overflow notices render redacted fatigue, library-full, and hand-full events on both seats.
// R3910000: a draw the limit stopped is a "Draw limit" tag on the same deck pile.
// R97 hides unreadable cards; R200 keeps notices from owning animation state, R240 renders zero hits, and R201 scales durations.

import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";

import { CATALOG } from "@jackioh/cards";
import type { GameEvent, GameEventType, PlayerView, SideView } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { INSPECT_SHEET, closeInspect } from "../cards/index.ts";
import { ANIMATIONS, HIDDEN_ID, MIN_ENTRY_MS, targetFor } from "./animations.ts";
import Board from "./Board.tsx";
import { animTestid } from "./animations.ts";
import Game from "./Game.tsx";
import Log from "./Log.tsx";
import { NO_NOTICES, noticeTestid, noticesFrom } from "./OverflowNotices.tsx";
import { testid, type AnimationFrames } from "./contract.ts";
import { resetFxSettingsForTests, setFxSettings } from "../fx/settings.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { withCatalog } from "../test/board.tsx";
import { baseView, card, emptySide, withEvents } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { setReducedMotion } from "../test/setup.ts";

const PANTHER = "core-032";
const SHEEPISH = "core-041";
const VIRUS = "core-090-1";

function nameOf(defId: string): string {
  const name = CATALOG[defId]?.name;
  if (name === undefined || name === "") throw new Error(`the catalog has no name for ${defId}`);
  return name;
}

const TURN: GameEvent = { type: "turnStarted", player: "p1", turn: 5 };

function seatView(viewer: "p1" | "p2", events: GameEvent[] = [TURN]): PlayerView {
  const other = viewer === "p1" ? "p2" : "p1";
  return withEvents(
    baseView({
      viewer,
      you: emptySide(viewer, { libraryCount: 0 }),
      opponent: emptySide(other, { hand: { count: 4 }, libraryCount: 0 }),
    }),
    events,
  );
}

function play(viewer: "p1" | "p2", events: GameEvent[]): void {
  const { rerender } = render(withCatalog(<Game view={seatView(viewer)} legal={[]} onAction={vi.fn()} />));
  rerender(withCatalog(<Game view={seatView(viewer, [TURN, ...events])} legal={[]} onAction={vi.fn()} />));
}

function advance(ms: number): void {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

function attributeValues(root: Element): string[] {
  return [root, ...root.querySelectorAll("*")].flatMap((el) =>
    [...el.attributes].filter((attr) => attr.name !== "aria-hidden").map((attr) => attr.value),
  );
}

function inFlight(): string | null {
  return screen.queryByTestId("animation-queue")?.getAttribute("data-animating") ?? null;
}

function clearStorage(): void {
  try {
    window.localStorage.clear();
  } catch {
    // Storage is optional.
  }
}

beforeEach(() => {
  vi.useFakeTimers();
  clearStorage();
  resetFxSettingsForTests();
  __resetSettingsForTests();
});

afterEach(() => {
  // The inspect store is module-level and sheets are portals: close one a test left open.
  act(() => {
    closeInspect();
  });
  cleanup();
  vi.useRealTimers();
  setReducedMotion(false);
  clearStorage();
  resetFxSettingsForTests();
  __resetSettingsForTests();
});

const fatigue = (player: "p1" | "p2", count: number): GameEvent => ({ type: "fatigue", player, count, amount: count });
const hit = (player: "p1" | "p2", amount: number): GameEvent => ({
  type: "damage",
  sourceId: null,
  targetId: `hero-${player}`,
  amount,
  combat: false,
});

describe("R318 the animation table's three rows", () => {
  it("R318 fatigue runs 600 ms, a full library 500 and a burn 700, on the owner's library pile or hand from either seat", () => {
    expect(ANIMATIONS.fatigue.durationMs).toBe(600);
    expect(ANIMATIONS.libraryOverflow.durationMs).toBe(500);
    expect(ANIMATIONS.burned.durationMs).toBe(700);
    expect(ANIMATIONS.fatigue.fx).toEqual({ recipe: "fatigue" });
    expect(ANIMATIONS.libraryOverflow.fx).toEqual({ recipe: "overflow" });
    expect(ANIMATIONS.burned.fx).toEqual({ recipe: "burn" });

    for (const viewer of ["p1", "p2"] as const) {
      const view = seatView(viewer);
      for (const owner of ["p1", "p2"] as const) {
        const side = owner === viewer ? "you" : "opponent";
        expect(targetFor(fatigue(owner, 1), view), `${viewer} sees ${owner}'s fatigue`).toBe(`library-${side}`);
        expect(
          targetFor({ type: "libraryOverflow", player: owner, instanceId: HIDDEN_ID, defId: HIDDEN_ID, outcome: "notCreated" }, view),
          `${viewer} sees ${owner}'s full library`,
        ).toBe(`library-${side}`);
        expect(
          targetFor({ type: "burned", instanceId: "c9", defId: SHEEPISH, owner }, view),
          `${viewer} sees ${owner}'s burn`,
        ).toBe(`hand-${side}`);
      }
    }
  });
});

describe("R318 fatigue on the library pile", () => {
  for (const viewer of ["p1", "p2"] as const) {
    const side = viewer === "p1" ? "you" : "opponent";
    it(`R318 p1's third fatigue draw, seen by ${viewer}: the pile shakes under "Fatigue 3", and the badge stays up while the hit lands`, () => {
      play(viewer, [fatigue("p1", 3), hit("p1", 3)]);

      const pile = screen.getByTestId(animTestid.library(side));
      expect(pile).toHaveAttribute("data-animating", "fatigue");
      const notice = within(pile).getByTestId(noticeTestid.pile(side));
      expect(notice).toHaveClass("pile-notice");
      expect(notice).toHaveAttribute("data-kind", "fatigue");
      expect(notice).toHaveTextContent(/^Fatigue 3$/);
      expect(notice).toHaveAttribute("data-playing", "true");
      expect(notice, "a notice carries no data-animating of its own (R200)").not.toHaveAttribute("data-animating");
      expect(notice.querySelector("[data-animating]")).toBeNull();
      expect(screen.queryByTestId(noticeTestid.pile(side === "you" ? "opponent" : "you"))).toBeNull();

      advance(ANIMATIONS.fatigue.durationMs);
      expect(inFlight()).toBe("damage");
      expect(screen.getByTestId(testid.hero(side))).toHaveAttribute("data-animating", "damage");
      expect(screen.getByTestId(testid.hero(side)).querySelector(".damage-pop")).toHaveTextContent("3");
      expect(pile).not.toHaveAttribute("data-animating");
      expect(screen.getByTestId(noticeTestid.pile(side))).toHaveTextContent(/^Fatigue 3$/);
      expect(screen.getByTestId(noticeTestid.pile(side))).not.toHaveAttribute("data-playing");

      advance(ANIMATIONS.damage.durationMs);
      expect(inFlight()).toBeNull();
      expect(screen.queryByTestId(noticeTestid.pile(side))).toBeNull();
    });
  }

  it("R318 a hit Armor took whole still shows the badge, and R240's zero hit on the hero", () => {
    play("p1", [fatigue("p1", 2), hit("p1", 0)]);
    expect(screen.getByTestId(noticeTestid.pile("you"))).toHaveTextContent(/^Fatigue 2$/);
    advance(ANIMATIONS.fatigue.durationMs);
    expect(screen.getByTestId(testid.hero("you"))).toHaveAttribute("data-animating", "damage");
    expect(screen.getByTestId(testid.hero("you")).querySelector(".damage-pop"), "R240's hit of 0 pops as any 0 hit").toHaveTextContent(/^0$/);
    expect(screen.getByTestId(noticeTestid.pile("you"))).toHaveTextContent(/^Fatigue 2$/);
  });

  it("R318 two fatigue draws in one burst: the newest started wins, and data-playing follows its own entry", () => {
    play("p1", [fatigue("p1", 1), hit("p1", 1), fatigue("p1", 2), hit("p1", 2)]);
    expect(screen.getByTestId(noticeTestid.pile("you"))).toHaveTextContent(/^Fatigue 1$/);
    expect(screen.getByTestId(noticeTestid.pile("you"))).toHaveAttribute("data-playing", "true");

    advance(ANIMATIONS.fatigue.durationMs);
    expect(screen.getByTestId(noticeTestid.pile("you"))).toHaveTextContent(/^Fatigue 1$/);
    expect(screen.getByTestId(noticeTestid.pile("you"))).not.toHaveAttribute("data-playing");

    advance(ANIMATIONS.damage.durationMs);
    expect(inFlight()).toBe("fatigue");
    expect(screen.getAllByTestId(noticeTestid.pile("you"))).toHaveLength(1);
    expect(screen.getByTestId(noticeTestid.pile("you"))).toHaveTextContent(/^Fatigue 2$/);
    expect(screen.getByTestId(noticeTestid.pile("you"))).toHaveAttribute("data-playing", "true");
  });
});

describe("R318 a full library on the library pile", () => {
  for (const viewer of ["p1", "p2"] as const) {
    const side = viewer === "p1" ? "you" : "opponent";
    it(`R318 a copy p1's full library never created, seen by ${viewer}: "Deck full" and the card's face`, () => {
      play(viewer, [{ type: "libraryOverflow", player: "p1", instanceId: "c80", defId: PANTHER, outcome: "notCreated" }]);

      const pile = screen.getByTestId(animTestid.library(side));
      expect(pile).toHaveAttribute("data-animating", "libraryOverflow");
      const notice = within(pile).getByTestId(noticeTestid.pile(side));
      expect(notice).toHaveAttribute("data-kind", "libraryFull");
      expect(notice).toHaveAttribute("data-playing", "true");
      expect(notice).toHaveTextContent("Deck full");
      expect(notice).not.toHaveAttribute("data-animating");
      const refused = within(notice).getByTestId(noticeTestid.overflowCard(side));
      expect(refused).toHaveClass("overflow-card");
      expect(refused).toHaveAttribute("data-face", "face");
      expect(refused).toHaveAttribute("data-outcome", "notCreated");
      expect(refused).toHaveTextContent(nameOf(PANTHER));

      advance(ANIMATIONS.libraryOverflow.durationMs);
      expect(screen.queryByTestId(noticeTestid.pile(side))).toBeNull();
    });
  }

  it("R318 an existing card sent to the graveyard drops toward it, and the notice rests through its enteredGraveyard", () => {
    play("p2", [
      { type: "libraryOverflow", player: "p2", instanceId: "c81", defId: VIRUS, outcome: "graveyard" },
      { type: "enteredGraveyard", instanceId: "c81", defId: VIRUS, owner: "p2" },
    ]);
    const refused = screen.getByTestId(noticeTestid.overflowCard("you"));
    expect(refused).toHaveAttribute("data-outcome", "graveyard");
    expect(refused).toHaveAttribute("data-face", "face");
    expect(refused).toHaveTextContent(nameOf(VIRUS));

    advance(ANIMATIONS.libraryOverflow.durationMs);
    expect(inFlight()).toBe("enteredGraveyard");
    expect(screen.getByTestId(noticeTestid.pile("you"))).not.toHaveAttribute("data-playing");
    expect(screen.getByTestId(noticeTestid.pile("you"))).toHaveTextContent("Deck full");
  });

  it("R318 a card the viewer may not read (R97's sentinel) is a back, and the notice names nothing", () => {
    play("p1", [{ type: "libraryOverflow", player: "p2", instanceId: HIDDEN_ID, defId: HIDDEN_ID, outcome: "notCreated" }]);
    const notice = screen.getByTestId(noticeTestid.pile("opponent"));
    const refused = within(notice).getByTestId(noticeTestid.overflowCard("opponent"));
    expect(refused).toHaveAttribute("data-face", "back");
    expect(refused.textContent, "a back draws no text at all").toBe("");
    expect(refused.querySelector(".cf-back")).not.toBeNull();
    expect(notice.textContent).toBe("Deck full");
    expect(attributeValues(notice)).not.toContain(HIDDEN_ID);
  });

  it("R318 three refusals in a row (#33's three copies) are three notices, each playing its own motion", () => {
    const refusal = (id: string): GameEvent => ({ type: "libraryOverflow", player: "p1", instanceId: id, defId: PANTHER, outcome: "notCreated" });
    play("p1", [refusal("c90"), refusal("c91"), refusal("c92")]);
    const seen: Element[] = [];
    for (let k = 0; k < 3; k += 1) {
      const notice = screen.getByTestId(noticeTestid.pile("you"));
      expect(notice, `refusal ${String(k + 1)}`).toHaveAttribute("data-playing", "true");
      // A fresh element restarts its CSS animation.
      expect(seen, `refusal ${String(k + 1)} is a new notice`).not.toContain(notice);
      seen.push(notice);
      advance(ANIMATIONS.libraryOverflow.durationMs);
    }
    expect(screen.queryByTestId(noticeTestid.pile("you"))).toBeNull();
  });

  it("R318 a refused Radiant copy shows the Radiant face it would have had", () => {
    play("p1", [{ type: "libraryOverflow", player: "p1", instanceId: "c93", defId: PANTHER, outcome: "notCreated", radiant: true }]);
    const refused = screen.getByTestId(noticeTestid.overflowCard("you"));
    expect(refused.querySelector("[data-radiant-face='true']"), "the face is the Radiant one").not.toBeNull();
    cleanup();
    play("p1", [{ type: "libraryOverflow", player: "p1", instanceId: "c94", defId: PANTHER, outcome: "notCreated" }]);
    expect(screen.getByTestId(noticeTestid.overflowCard("you")).querySelector("[data-radiant-face='true']")).toBeNull();
  });

  it("R318 a ceased unit-token card fizzles like a copy that was never made", () => {
    play("p1", [{ type: "libraryOverflow", player: "p1", instanceId: "c82", defId: "core-t-sheep", outcome: "ceased" }]);
    expect(screen.getByTestId(noticeTestid.overflowCard("you"))).toHaveAttribute("data-outcome", "ceased");
    expect(screen.getByTestId(noticeTestid.overflowCard("you"))).toHaveTextContent(nameOf("core-t-sheep"));
  });

  it("R4821002 a ceased card's notice reads Ceased to exist, never Deck full", () => {
    play("p1", [{ type: "libraryOverflow", player: "p2", instanceId: "c85", defId: "core-t-sheep", outcome: "ceased" }]);
    const notice = screen.getByTestId(noticeTestid.pile("opponent"));
    expect(notice).toHaveAttribute("data-kind", "libraryFull");
    expect(notice.querySelector(".pile-notice-tag")?.textContent).toBe("Ceased to exist");
    expect(notice).not.toHaveTextContent("Deck full");
    expect(within(notice).getByTestId(noticeTestid.overflowCard("opponent"))).toHaveAttribute("data-outcome", "ceased");
  });

  it("R318 a fatigue then a refusal on one pile: the newest started wins", () => {
    play("p1", [fatigue("p1", 1), { type: "libraryOverflow", player: "p1", instanceId: "c83", defId: PANTHER, outcome: "notCreated" }]);
    expect(screen.getByTestId(noticeTestid.pile("you"))).toHaveAttribute("data-kind", "fatigue");
    advance(ANIMATIONS.fatigue.durationMs);
    expect(screen.getAllByTestId(noticeTestid.pile("you"))).toHaveLength(1);
    expect(screen.getByTestId(noticeTestid.pile("you"))).toHaveAttribute("data-kind", "libraryFull");
  });
});

describe("R318 a full hand over the hand", () => {
  const burn = (owner: "p1" | "p2", defId: string, instanceId = "c90"): GameEvent[] => [
    { type: "drawn", player: owner, instanceId, defId },
    { type: "burned", instanceId, defId, owner },
    { type: "enteredGraveyard", instanceId, defId, owner },
  ];

  for (const viewer of ["p1", "p2"] as const) {
    const side = viewer === "p1" ? "you" : "opponent";
    it(`R318 p1's burned draw, seen by ${viewer}: "Hand full" over p1's hand and the card's name`, () => {
      play(viewer, burn("p1", SHEEPISH));
      expect(screen.queryByTestId(noticeTestid.burn(side)), "nothing before the burn's own entry starts").toBeNull();

      advance(ANIMATIONS.drawn.durationMs);
      expect(inFlight()).toBe("burned");
      const hand = screen.getByTestId(animTestid.hand(side));
      const notice = within(hand).getByTestId(noticeTestid.burn(side));
      expect(notice).toHaveClass("burn-notice");
      expect(notice.tagName).toBe("DIV");
      expect(notice).toHaveAttribute("data-playing", "true");
      expect(notice).not.toHaveAttribute("data-animating");
      expect(hand, "the hand region itself never takes data-animating").not.toHaveAttribute("data-animating");
      expect(notice.querySelector(".burn-tag")).toHaveTextContent(/^Hand full$/);
      const burned = within(notice).getByTestId(noticeTestid.burnCard(side));
      expect(burned).toHaveClass("burn-card");
      expect(burned).toHaveAttribute("data-face", "face");
      expect(burned).toHaveTextContent(nameOf(SHEEPISH));
      expect(screen.getByTestId(`hand-count-${side}`)).toHaveTextContent(side === "you" ? "0" : "4");

      advance(ANIMATIONS.burned.durationMs);
      expect(inFlight()).toBe("enteredGraveyard");
      expect(screen.getByTestId(noticeTestid.burn(side))).not.toHaveAttribute("data-playing");
      advance(ANIMATIONS.enteredGraveyard.durationMs);
      expect(screen.queryByTestId(noticeTestid.burn(side))).toBeNull();
    });
  }

  it("R318 a burned card the viewer may not read is a back over the opponent's hand, named nowhere", () => {
    play("p1", [
      { type: "drawn", player: "p2", instanceId: HIDDEN_ID, defId: HIDDEN_ID },
      { type: "burned", instanceId: HIDDEN_ID, defId: HIDDEN_ID, owner: "p2" },
    ]);
    advance(ANIMATIONS.drawn.durationMs);
    const notice = within(screen.getByTestId(animTestid.hand("opponent"))).getByTestId(noticeTestid.burn("opponent"));
    const burned = within(notice).getByTestId(noticeTestid.burnCard("opponent"));
    expect(burned).toHaveAttribute("data-face", "back");
    expect(burned.textContent).toBe("");
    expect(notice.textContent).toBe("Hand full");
    expect(attributeValues(notice)).not.toContain(HIDDEN_ID);
  });

  it("R5355000 a burned Radiant card shows the Radiant face it burned with, as a refused one does", () => {
    play("p1", [{ type: "burned", instanceId: "c92", defId: PANTHER, owner: "p1", radiant: true }]);
    const burned = screen.getByTestId(noticeTestid.burnCard("you"));
    expect(burned.querySelector("[data-radiant-face='true']"), "the face is the Radiant one").not.toBeNull();
    cleanup();
    play("p1", [{ type: "burned", instanceId: "c93", defId: PANTHER, owner: "p1" }]);
    expect(screen.getByTestId(noticeTestid.burnCard("you")).querySelector("[data-radiant-face='true']")).toBeNull();
  });

  it("R318 notices on both seats' piles and hands at once, each on its own side", () => {
    play("p1", [
      { type: "burned", instanceId: "c91", defId: SHEEPISH, owner: "p1" },
      fatigue("p2", 4),
    ]);
    expect(screen.getByTestId(noticeTestid.burn("you"))).toBeInTheDocument();
    advance(ANIMATIONS.burned.durationMs);
    expect(screen.getByTestId(noticeTestid.burn("you"))).not.toHaveAttribute("data-playing");
    expect(within(screen.getByTestId(animTestid.library("opponent"))).getByTestId(noticeTestid.pile("opponent"))).toHaveTextContent(
      /^Fatigue 4$/,
    );
    expect(screen.queryByTestId(noticeTestid.pile("you"))).toBeNull();
    expect(screen.queryByTestId(noticeTestid.burn("opponent"))).toBeNull();
  });
});

describe("R318 touching a notice's card opens its rules", () => {
  const burnOf = (owner: "p1" | "p2", defId: string, instanceId = "c90"): GameEvent[] => [
    { type: "drawn", player: owner, instanceId, defId },
    { type: "burned", instanceId, defId, owner },
    { type: "enteredGraveyard", instanceId, defId, owner },
  ];

  function openCard(trigger: HTMLElement): HTMLElement {
    expect(trigger.tagName).toBe("BUTTON");
    expect(trigger).toHaveAttribute("data-inspectable", "true");
    expect(trigger).toHaveAttribute("aria-haspopup", "dialog");
    fireEvent.click(trigger);
    return screen.getByTestId(INSPECT_SHEET);
  }

  for (const viewer of ["p1", "p2"] as const) {
    const side = viewer === "p1" ? "you" : "opponent";
    it(`R318 touching the Deck-full card opens the card's full rules, seen by ${viewer}`, () => {
      play(viewer, [{ type: "libraryOverflow", player: "p1", instanceId: "c80", defId: PANTHER, outcome: "notCreated" }]);
      const refused = screen.getByTestId(noticeTestid.overflowCard(side));
      expect(refused.querySelector(".card-text"), "the compact notice draws no rules").toBeNull();
      const sheet = openCard(refused);
      expect(sheet).toHaveTextContent(nameOf(PANTHER));
      expect(sheet.querySelector(".card-text"), "the sheet draws the full face").not.toBeNull();
    });
  }

  for (const viewer of ["p1", "p2"] as const) {
    const side = viewer === "p1" ? "you" : "opponent";
    it(`R318 touching the Hand-full card opens the card's full rules, seen by ${viewer}`, () => {
      play(viewer, burnOf("p1", SHEEPISH));
      advance(ANIMATIONS.drawn.durationMs);
      const burned = screen.getByTestId(noticeTestid.burnCard(side));
      expect(burned.querySelector(".card-text"), "the compact notice draws no rules").toBeNull();
      const sheet = openCard(burned);
      expect(sheet).toHaveTextContent(nameOf(SHEEPISH));
      expect(sheet.querySelector(".card-text"), "the sheet draws the full face").not.toBeNull();
    });
  }

  it("R318 a hidden-sentinel notice still renders a back and opens nothing, on the pile and over the hand", () => {
    play("p1", [
      { type: "libraryOverflow", player: "p2", instanceId: HIDDEN_ID, defId: HIDDEN_ID, outcome: "notCreated" },
      { type: "drawn", player: "p2", instanceId: HIDDEN_ID, defId: HIDDEN_ID },
      { type: "burned", instanceId: HIDDEN_ID, defId: HIDDEN_ID, owner: "p2" },
    ]);
    advance(ANIMATIONS.libraryOverflow.durationMs);
    advance(ANIMATIONS.drawn.durationMs);
    for (const hidden of [
      screen.getByTestId(noticeTestid.overflowCard("opponent")),
      screen.getByTestId(noticeTestid.burnCard("opponent")),
    ]) {
      expect(hidden).toHaveAttribute("data-face", "back");
      expect(hidden.tagName).not.toBe("BUTTON");
      expect(hidden.hasAttribute("data-inspectable")).toBe(false);
      fireEvent.click(hidden);
      expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
    }
  });

  it("R318 the sheet carries the definition face, not the listed one above", () => {
    // The refused copy sits in a graveyard the view still lists, at a changed cost: the notice
    // draws that listed face, while the sheet opens the definition's own.
    const printed = CATALOG[VIRUS]?.cost;
    if (typeof printed !== "number") throw new Error("the fixture needs a numeric printed cost");
    const live = printed === 9 ? 8 : 9;
    const piles = {
      you: emptySide("p1", { libraryCount: 0, graveyard: [card({ instanceId: "c81", defId: VIRUS, cost: live })] }),
      opponent: emptySide("p2", { hand: { count: 4 }, libraryCount: 0 }),
    };
    const before = withEvents(baseView({ viewer: "p1", ...piles }), [TURN]);
    const after = withEvents(baseView({ viewer: "p1", ...piles }), [
      TURN,
      { type: "libraryOverflow", player: "p1", instanceId: "c81", defId: VIRUS, outcome: "graveyard" },
    ]);
    const { rerender } = render(withCatalog(<Game view={before} legal={[]} onAction={vi.fn()} />));
    rerender(withCatalog(<Game view={after} legal={[]} onAction={vi.fn()} />));
    const refused = screen.getByTestId(noticeTestid.overflowCard("you"));
    expect(refused.querySelector(".cost-gem")).toHaveAttribute("data-cost", String(live));
    const sheet = openCard(refused);
    expect(sheet).toHaveTextContent(nameOf(VIRUS));
    expect(sheet.querySelector(".cost-gem")).toHaveAttribute("data-cost", String(printed));
  });
});

describe("R318 the settings", () => {
  const BURST: GameEvent[] = [
    fatigue("p1", 1),
    hit("p1", 1),
    { type: "libraryOverflow", player: "p2", instanceId: "c84", defId: PANTHER, outcome: "notCreated" },
    { type: "burned", instanceId: "c85", defId: SHEEPISH, owner: "p1" },
  ];

  function expectNothingMounted(): void {
    expect(inFlight()).toBeNull();
    for (const side of ["you", "opponent"] as const) {
      expect(screen.queryByTestId(noticeTestid.pile(side))).toBeNull();
      expect(screen.queryByTestId(noticeTestid.burn(side))).toBeNull();
    }
  }

  it("R318 the settings panel's Reduce motion starts no entry, so nothing mounts", () => {
    writeSettings({ reduceMotion: true });
    play("p1", BURST);
    expectNothingMounted();
  });

  it("R318 prefers-reduced-motion starts no entry, so nothing mounts", () => {
    setReducedMotion(true);
    play("p1", BURST);
    expectNothingMounted();
  });

  it("R318 the effects store's reduce setting does the same", () => {
    setFxSettings({ motion: "reduce" });
    play("p1", BURST);
    expectNothingMounted();
  });

  it("R318 the effects speed scales the notices' entries (R201): twice as fast, half as long", () => {
    setFxSettings({ speed: 2 });
    play("p1", [fatigue("p1", 1), hit("p1", 1)]);
    const half = Math.max(MIN_ENTRY_MS, ANIMATIONS.fatigue.durationMs / 2);
    advance(half - 1);
    expect(inFlight()).toBe("fatigue");
    expect(screen.getByTestId(noticeTestid.pile("you"))).toHaveAttribute("data-playing", "true");
    advance(1);
    expect(inFlight()).toBe("damage");
    expect(screen.getByTestId(noticeTestid.pile("you"))).not.toHaveAttribute("data-playing");
  });

  it("R318 and half as fast, twice as long", () => {
    setFxSettings({ speed: 0.5 });
    play("p1", [
      { type: "burned", instanceId: "c86", defId: SHEEPISH, owner: "p1" },
      { type: "enteredGraveyard", instanceId: "c86", defId: SHEEPISH, owner: "p1" },
    ]);
    advance(ANIMATIONS.burned.durationMs * 2 - 1);
    expect(inFlight()).toBe("burned");
    expect(screen.getByTestId(noticeTestid.burn("you"))).toHaveAttribute("data-playing", "true");
    advance(1);
    expect(inFlight()).toBe("enteredGraveyard");
  });
});

describe("R318 a board handed only what is animating", () => {
  it("R318 draws the notice from the view's own events, as the number pops fall back to", () => {
    const view = seatView("p1", [TURN, fatigue("p2", 2)]);
    render(withCatalog(<Board view={view} animating={new Map([[animTestid.library("opponent"), "fatigue"]])} />));
    const notice = screen.getByTestId(noticeTestid.pile("opponent"));
    expect(notice).toHaveTextContent(/^Fatigue 2$/);
    expect(notice).toHaveAttribute("data-playing", "true");
  });

  it("R318 and nothing at all when nothing is animating", () => {
    render(withCatalog(<Board view={seatView("p1", [TURN, fatigue("p2", 2)])} />));
    expect(screen.queryByTestId(noticeTestid.pile("opponent"))).toBeNull();
  });
});

describe("R1639000 an empty deck's resting fatigue badge", () => {
  function fatigued(you: Partial<SideView>, opponent: Partial<SideView> = {}, events: GameEvent[] = [TURN]): PlayerView {
    return withEvents(
      baseView({ you: emptySide("p1", you), opponent: emptySide("p2", { hand: { count: 4 }, ...opponent }) }),
      events,
    );
  }

  it("R1639000 an empty deck that has dealt fatigue shows its count at rest, in its pile and label, on both seats", () => {
    render(withCatalog(<Board view={fatigued({ libraryCount: 0, fatigueCount: 2 }, { libraryCount: 0, fatigueCount: 5 })} />));
    const pile = screen.getByTestId(animTestid.library("you"));
    expect(within(pile).getByTestId(noticeTestid.fatigue("you"))).toHaveTextContent(/^Fatigue 2$/);
    expect(within(screen.getByTestId(animTestid.library("opponent"))).getByTestId(noticeTestid.fatigue("opponent"))).toHaveTextContent(
      /^Fatigue 5$/,
    );
    expect(pile).toHaveAttribute("title", "Deck, Fatigue 2");
    expect(screen.getByTestId("library-count-you")).toHaveTextContent(/^0$/);
    expect(screen.queryByTestId(noticeTestid.pile("you"))).toBeNull();
    expect(screen.getByTestId(animTestid.graveyard("you")).querySelector(".pile-fatigue")).toBeNull();
  });

  it("R1639000 a deck with cards, or one that has dealt no fatigue, shows no badge", () => {
    const { unmount } = render(withCatalog(<Board view={fatigued({ libraryCount: 3, fatigueCount: 2 })} />));
    expect(screen.queryByTestId(noticeTestid.fatigue("you"))).toBeNull();
    expect(screen.getByTestId(animTestid.library("you"))).toHaveAttribute("title", "Deck");
    unmount();
    render(withCatalog(<Board view={fatigued({ libraryCount: 0, fatigueCount: 0 })} />));
    expect(screen.queryByTestId(noticeTestid.fatigue("you"))).toBeNull();
    expect(screen.getByTestId(animTestid.library("you"))).toHaveAttribute("title", "Deck");
  });

  it("R1639000 while R318's notice is up the pile holds one fatigue badge, the notice's, and the resting one returns after", () => {
    const { rerender } = render(
      withCatalog(<Game view={fatigued({ libraryCount: 0, fatigueCount: 2 })} legal={[]} onAction={vi.fn()} />),
    );
    rerender(
      withCatalog(
        <Game
          view={fatigued({ libraryCount: 0, fatigueCount: 3 }, {}, [TURN, fatigue("p1", 3), hit("p1", 3)])}
          legal={[]}
          onAction={vi.fn()}
        />,
      ),
    );
    const pile = screen.getByTestId(animTestid.library("you"));
    function expectTheNoticesBadgeOnly(): void {
      const badges = within(pile).getAllByText(/^Fatigue \d+$/);
      expect(badges).toHaveLength(1);
      expect(badges[0]).toHaveTextContent("Fatigue 3");
      expect(screen.getByTestId(noticeTestid.pile("you"))).toContainElement(badges[0] as HTMLElement);
      expect(screen.queryByTestId(noticeTestid.fatigue("you"))).toBeNull();
    }
    expectTheNoticesBadgeOnly();
    advance(ANIMATIONS.fatigue.durationMs);
    expectTheNoticesBadgeOnly();
    advance(ANIMATIONS.damage.durationMs);
    expect(screen.queryByTestId(noticeTestid.pile("you"))).toBeNull();
    expect(screen.getByTestId(noticeTestid.fatigue("you"))).toHaveTextContent(/^Fatigue 3$/);
  });
});

describe("R318 the log says each overflow in words", () => {
  function lines(view: PlayerView): string[] {
    render(withCatalog(<Log view={view} />));
    return [...screen.getByTestId(testid.log).querySelectorAll(".log-line")].map((li) => li.textContent ?? "");
  }

  it("R318 names the card only where the viewer reads it, and each outcome in its own words", () => {
    expect(
      lines(
        seatView("p1", [
          fatigue("p1", 3),
          fatigue("p2", 1),
          { type: "libraryOverflow", player: "p1", instanceId: "c1", defId: VIRUS, outcome: "notCreated" },
          { type: "libraryOverflow", player: "p2", instanceId: "c2", defId: PANTHER, outcome: "graveyard" },
          { type: "libraryOverflow", player: "p1", instanceId: "c3", defId: "core-t-sheep", outcome: "ceased" },
          { type: "libraryOverflow", player: "p2", instanceId: HIDDEN_ID, defId: HIDDEN_ID, outcome: "notCreated" },
          { type: "burned", instanceId: "c4", defId: SHEEPISH, owner: "p1" },
          { type: "burned", instanceId: HIDDEN_ID, defId: HIDDEN_ID, owner: "p2" },
        ]),
      ),
    ).toEqual([
      "Your deck is empty: fatigue 3",
      "The opponent's deck is empty: fatigue 1",
      `Your deck is full: ${nameOf(VIRUS)} was not created`,
      `The opponent's deck is full: ${nameOf(PANTHER)} went to the graveyard`,
      `${nameOf("core-t-sheep")} could not go into your deck: it ceased to exist`,
      "The opponent's deck is full: a card was not created",
      `Your hand is full: ${nameOf(SHEEPISH)} burned`,
      "The opponent's hand is full: a card burned",
    ]);
  });
});

describe("R3910000 a draw the limit stopped on the deck pile", () => {
  const limited = (player: "p1" | "p2"): GameEvent => ({ type: "drawLimited", player });

  it("R3910000 noticesFrom turns a deck pile animating drawLimited into a drawLimit notice, for each side", () => {
    for (const viewer of ["p1", "p2"] as const) {
      for (const owner of ["p1", "p2"] as const) {
        const side = owner === viewer ? "you" : "opponent";
        const view = seatView(viewer, [TURN, limited(owner)]);
        const notices = noticesFrom(view, new Map<string, GameEventType>([[animTestid.library(side), "drawLimited"]]));
        expect(notices.pile.get(side), `${viewer} sees ${owner}'s draw limit`).toEqual({ kind: "drawLimit", playing: true, entry: 0 });
        expect(notices.pile.size).toBe(1);
        expect(notices.burn.size).toBe(0);
      }
    }
  });

  for (const viewer of ["p1", "p2"] as const) {
    for (const owner of ["p1", "p2"] as const) {
      const side = owner === viewer ? "you" : "opponent";
      const other = side === "you" ? "opponent" : "you";
      it(`R3910000 the Game draws "Draw limit" on ${owner}'s Deck pile, seen by ${viewer}, while the entry plays`, () => {
        play(viewer, [limited(owner)]);

        const pile = screen.getByTestId(animTestid.library(side));
        expect(pile).toHaveAttribute("data-animating", "drawLimited");
        const notice = within(pile).getByTestId(noticeTestid.pile(side));
        expect(notice).toHaveAttribute("data-kind", "drawLimit");
        expect(notice).toHaveAttribute("data-playing", "true");
        expect(notice).toHaveTextContent(/^Draw limit$/);
        expect(screen.queryByTestId(noticeTestid.pile(other))).toBeNull();

        advance(ANIMATIONS.drawLimited.durationMs);
        expect(inFlight()).toBeNull();
        expect(screen.queryByTestId(noticeTestid.pile(side))).toBeNull();
      });
    }
  }

  it("R3910000 the Game draws the same tag with effects Off", () => {
    setFxSettings({ intensity: "off" });
    play("p1", [limited("p1")]);

    const notice = within(screen.getByTestId(animTestid.library("you"))).getByTestId(noticeTestid.pile("you"));
    expect(notice).toHaveAttribute("data-kind", "drawLimit");
    expect(notice).toHaveTextContent(/^Draw limit$/);
  });

  it("R3910000 reduced motion starts no entry, so no notice draws, as Deck full does not", () => {
    setReducedMotion(true);
    play("p1", [limited("p1")]);

    expect(screen.queryByTestId(noticeTestid.pile("you"))).toBeNull();
  });

  it("R3910000 the draw limit's tag has a look and an entrance of its own", () => {
    const read = (path: string): string => {
      for (const candidate of [path, `apps/web/${path}`]) {
        const file = resolve(process.cwd(), candidate);
        if (existsSync(file)) return readFileSync(file, "utf8");
      }
      throw new Error(`${path} not found from ${process.cwd()}`);
    };
    expect(read("src/game/overflow.css")).toContain('.pile-notice[data-kind="drawLimit"] > .pile-notice-tag');
    expect(read("src/game/animations.css")).toContain(
      `calc(${String(ANIMATIONS.drawLimited.durationMs)}ms * var(--anim-scale) * var(--anim-squeeze, 1))`,
    );
    expect(read("src/game/animations.css")).toContain('.pile-notice[data-kind="drawLimit"][data-playing="true"] > .pile-notice-tag');
  });
});

describe("noticesFrom over a long event list", () => {
  type Owner = "p1" | "p2";
  const overflow = (player: Owner, instanceId: string): GameEvent => ({
    type: "libraryOverflow",
    player,
    instanceId,
    defId: PANTHER,
    outcome: "graveyard",
  });
  const burned = (owner: Owner, instanceId: string): GameEvent => ({ type: "burned", instanceId, defId: SHEEPISH, owner });
  const sideFor = (viewer: Owner, owner: Owner): "you" | "opponent" => (owner === viewer ? "you" : "opponent");

  /** All four regions: p1's pile refuses a copy, p2's takes fatigue, and both hands burn. */
  function fourRegions(viewer: Owner): Map<string, GameEventType> {
    return new Map<string, GameEventType>([
      [animTestid.library(sideFor(viewer, "p1")), "libraryOverflow"],
      [animTestid.library(sideFor(viewer, "p2")), "fatigue"],
      [animTestid.hand(sideFor(viewer, "p1")), "burned"],
      [animTestid.hand(sideFor(viewer, "p2")), "burned"],
    ]);
  }

  /** 2,000 events: older matches first, then each region's newest at a different depth, p1's pile's deepest. */
  function longList(): GameEvent[] {
    const events = Array.from({ length: 2000 }, (_, i) => hit(i % 2 === 0 ? "p1" : "p2", 1));
    const at: [number, GameEvent][] = [
      [3, overflow("p1", "old-1")],
      [4, fatigue("p2", 1)],
      [5, burned("p1", "old-2")],
      [6, burned("p2", "old-3")],
      [40, overflow("p1", "new-pile")],
      [700, fatigue("p2", 2)],
      [900, fatigue("p2", 3)],
      [1200, burned("p1", "old-4")],
      [1500, burned("p1", "new-hand-1")],
      [1990, burned("p2", "new-hand-2")],
      // Newer than p1's refusal, on the same pile, and not the type it is animating.
      [1995, fatigue("p1", 9)],
    ];
    for (const [index, event] of at) events[index] = event;
    return events;
  }

  /** The list behind a count of the events read out of it. */
  function counted(events: GameEvent[]): { events: GameEvent[]; reads: () => number } {
    let reads = 0;
    const proxy = new Proxy(events, {
      get(target, key, receiver): unknown {
        if (typeof key === "string" && /^\d+$/.test(key)) reads += 1;
        return Reflect.get(target, key, receiver);
      },
    });
    return { events: proxy, reads: () => reads };
  }

  it("noticesFrom picks the newest matching event for every animated region of a long event list", () => {
    for (const viewer of ["p1", "p2"] as const) {
      const notices = noticesFrom(seatView(viewer, longList()), fourRegions(viewer));
      expect(notices.pile, viewer).toStrictEqual(
        new Map([
          [
            sideFor(viewer, "p1"),
            {
              kind: "libraryFull",
              card: { instanceId: "new-pile", defId: PANTHER },
              outcome: "graveyard",
              playing: true,
              entry: 0,
            },
          ],
          [sideFor(viewer, "p2"), { kind: "fatigue", count: 3, playing: true, entry: 0 }],
        ]),
      );
      expect(notices.burn, viewer).toStrictEqual(
        new Map([
          [sideFor(viewer, "p1"), { card: { instanceId: "new-hand-1", defId: SHEEPISH }, playing: true, entry: 0 }],
          [sideFor(viewer, "p2"), { card: { instanceId: "new-hand-2", defId: SHEEPISH }, playing: true, entry: 0 }],
        ]),
      );
    }
  });

  it("noticesFrom keeps each animated entry to its own events", () => {
    const pile = animTestid.library("you");
    const hand = animTestid.hand("you");
    const first: AnimationFrames = { frames: new Map([[pile, "fatigue"]]), events: [fatigue("p1", 1)] };
    const second: AnimationFrames = {
      frames: new Map<string, GameEventType>([
        [pile, "libraryOverflow"],
        [hand, "burned"],
      ]),
      events: [overflow("p1", "c1"), { type: "burned", instanceId: "c2", defId: SHEEPISH, owner: "p1", radiant: true }, burned("p2", "c3")],
    };
    const third: AnimationFrames = { frames: new Map([[pile, "libraryOverflow"]]), events: [overflow("p1", "c4")] };
    const missing: AnimationFrames = { frames: new Map([[animTestid.hand("opponent"), "burned"]]), events: [hit("p2", 1)] };
    const later = { kind: "libraryFull", card: { instanceId: "c4", defId: PANTHER }, outcome: "graveyard", entry: 2 };
    const radiantBurn = { card: { instanceId: "c2", defId: SHEEPISH, radiant: true }, playing: false, entry: 1 };

    const view = seatView("p1");
    const notices = noticesFrom(view, third.frames, [first, second, third, missing]);
    expect(notices.pile).toStrictEqual(new Map([["you", { ...later, playing: true }]]));
    expect(notices.burn).toStrictEqual(new Map([["you", radiantBurn]]));

    // The last entry plays too when the board's map only names the same type on its region.
    const copied = noticesFrom(view, new Map(third.frames), [first, second, third]);
    expect(copied.pile).toStrictEqual(new Map([["you", { ...later, playing: true }]]));
    expect(noticesFrom(view, undefined, [first, second, third]).pile).toStrictEqual(new Map([["you", { ...later, playing: false }]]));
    expect(noticesFrom(view, missing.frames, [missing])).toBe(NO_NOTICES);
  });

  it("noticesFrom reads each event at most once however many regions animate", () => {
    const view = seatView("p1");
    const long = counted(longList());
    expect(noticesFrom({ ...view, events: long.events }, fourRegions("p1")).pile.size).toBe(2);
    expect(long.reads()).toBeLessThanOrEqual(long.events.length);

    const newest = counted([...longList(), fatigue("p1", 10)]);
    noticesFrom({ ...view, events: newest.events }, new Map<string, GameEventType>([[animTestid.library("you"), "fatigue"]]));
    expect(newest.reads(), "the walk stops at the last region's match").toBe(1);

    const idle = counted(longList());
    const damage = new Map<string, GameEventType>([[testid.hero("you"), "damage"]]);
    expect(noticesFrom({ ...view, events: idle.events }, damage)).toBe(NO_NOTICES);
    expect(idle.reads(), "no frame asks for a notice").toBe(0);
  });
});

describe("R318 the stylesheets", () => {
  function sheet(fromWeb: string): string {
    for (const candidate of [fromWeb, `apps/web/${fromWeb}`]) {
      const path = resolve(process.cwd(), candidate);
      if (existsSync(path)) return readFileSync(path, "utf8");
    }
    throw new Error(`${fromWeb} not found from ${process.cwd()}`);
  }

  function block(css: string, selector: string): string {
    const at = css.indexOf(`${selector} {`);
    expect(at, `a rule for ${selector}`).toBeGreaterThanOrEqual(0);
    return css.slice(at, css.indexOf("}", at));
  }

  it("R318 the notices float over the board out of flow and never take a pointer event", () => {
    const css = sheet("src/game/overflow.css");
    for (const selector of [".pile > .pile-notice", ".hand > .burn-notice"]) {
      const rule = block(css, selector);
      expect(rule).toMatch(/position:\s*absolute/);
      expect(rule).toMatch(/pointer-events:\s*none/);
      expect(rule).toMatch(/z-index:\s*var\(--z-overflow\)/);
    }
  });

  it("R318 each row's motion follows the squeeze and stops under reduced motion", () => {
    const css = sheet("src/game/animations.css");
    for (const type of ["fatigue", "libraryOverflow", "burned"] as const) {
      expect(css).toContain(`@keyframes ${ANIMATIONS[type].animation}`);
      expect(css).toContain(`calc(${String(ANIMATIONS[type].durationMs)}ms * var(--anim-scale) * var(--anim-squeeze, 1))`);
    }
    const reduced = css.slice(css.indexOf("@media (prefers-reduced-motion: reduce)"));
    for (const part of [".pile-notice-tag", ".overflow-card", ".burn-tag", ".burn-card"]) expect(reduced).toContain(part);
    expect(css).not.toContain('[data-animating="burned"]');
  });
});

describe("#6937 the fatigue notice's digits", () => {
  it("#6937 the fatigue notice writes the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      play("p1", [fatigue("p1", 3)]);
      expect(screen.getByTestId(noticeTestid.pile("you"))).toHaveTextContent(`Fatigue ${arabicDigits(3)}`);
    } finally {
      restore();
    }
  });
});
