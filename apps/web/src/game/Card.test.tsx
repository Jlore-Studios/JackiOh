// `Card.tsx` (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, "`Card.tsx`: what survives, and what is new", behaviors B16–B20).
// The board is the only honest mount: every prop a `Card` gets here is the prop `Zone`, `Backrow`,
// `Hand` and `Board` really pass it, from `fullBoardView()` (src/test/fixtures.ts, the only
// `PlayerView` source), rendered with the real catalog in `CatalogContext`, as the routes do once
// `GET /api/catalog` answers, and with none, the state before it does.

import { readFileSync } from "node:fs";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { KEYWORD_KINDS, type BackrowView, type CardView, type PlayerView, type UnitView } from "@jackioh/shared";

import {
  CARD_SETTINGS_DEFAULTS,
  CardBack,
  INSPECT_CLOSE,
  INSPECT_FACE_DOWN,
  INSPECT_HOVER,
  INSPECT_SHEET,
  KEYWORD_MARK,
  REVEAL_AT_LABEL,
  SICK_WORDS,
  TERM_TOOLTIP_TESTID,
  UNREVEALED_NOTE,
  closeInspect,
  writeCardSettings,
} from "../cards/index.ts";
import { GLOSSARY } from "../test/faceData.ts";
import { TERM_HOVER_DELAY_MS } from "../cards/constants.ts";
import { LONG_PRESS_MS } from "../cards/inspect/constants.ts";
import { isFullArtCard } from "../cards/fullArt.ts";
import { defaultLookOf, isFullBleed } from "../cards/versions.ts";
import { KEYWORD_VISUALS } from "../cards/keywordVisuals.ts";
import { wearsCatEars } from "../cards/CatEars.tsx";
import { INSPECT_COMPLEXITY, INSPECT_FACE_DOWN_MARKS, INSPECT_LOC } from "../cards/inspect/testids.ts";
import { markWords } from "../cards/marks.ts";
import Board from "./Board.tsx";
import { BoardModeContext } from "./boardMode.ts";
import { BADGE_BUBBLE_TESTID } from "./badgeBubble.tsx";
import { COUNTERED_NOTE } from "./glow.ts";
import Card, * as CardModule from "./Card.tsx";
import { testid, type AnimatingMap, type ClickTarget, type Highlight } from "./contract.ts";
import { renderBoard, withCatalog } from "../test/board.tsx";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { baseView, card, emptySide, faceUpBackrow, fullBoardView } from "../test/fixtures.ts";
import { readSheet } from "../test/setup.ts";
import { must } from "../test/stubServer.ts";

afterEach(() => {
  // `globals: false`: @testing-library/react cannot register its own cleanup.
  cleanup();
  closeInspect();
  vi.useRealTimers();
  writeCardSettings(CARD_SETTINGS_DEFAULTS);
});

/* helpers */

/** Longer than any inspect delay (hover or long-press), so "nothing opened" is not "not yet". */
const PAST_ANY_INSPECT_DELAY_MS = 2_000;

type FaceUpBackrow = Extract<NonNullable<BackrowView>, { faceDown: false }>;

function yourUnit(view: PlayerView, lane: number): UnitView {
  return must(view.you.units[lane - 1], `your unit in lane ${lane}`);
}

function enemyUnit(view: PlayerView, lane: number): UnitView {
  return must(view.opponent.units[lane - 1], `the opponent's unit in lane ${lane}`);
}

function yourBackrow(view: PlayerView, lane: number): FaceUpBackrow {
  const slot = view.you.backrow[lane - 1];
  if (slot === null || slot === undefined || slot.faceDown) throw new Error(`your backrow lane ${lane} is not face-up`);
  return slot;
}

function handOf(view: PlayerView): CardView[] {
  const hand = view.you.hand;
  if (!Array.isArray(hand)) throw new Error("the viewer's hand should be full cards");
  return hand;
}

function nameOf(defId: string): string {
  return must(CATALOG[defId], `catalog entry ${defId}`).name;
}

function cardRoot(instanceId: string): HTMLElement {
  return screen.getByTestId(testid.card(instanceId));
}

function handRoot(instanceId: string): HTMLElement {
  return screen.getByTestId(testid.handCard(instanceId));
}

function inside(root: Element, selector: string): HTMLElement {
  const found = root.querySelector<HTMLElement>(selector);
  if (found === null) throw new Error(`no ${selector} inside ${root.getAttribute("data-testid") ?? root.className}`);
  return found;
}

function faceUpRoots(container: Element): HTMLElement[] {
  return [...container.querySelectorAll<HTMLElement>('[data-testid^="card-"], [data-testid^="hand-card-"]')];
}

function allUnits(view: PlayerView): UnitView[] {
  return [...view.you.units, ...view.opponent.units].filter((u): u is UnitView => u !== null);
}

/**
 * R3046000: whether a Unit on the board prints full art with the Full-art cards setting on: a full-art card, or
 * (R3343001) a Mythic, whose Default prints full art while the setting is on.
 */
function printsFullArt(defId: string): boolean {
  return isFullArtCard(defId) || isFullBleed(defaultLookOf(defId));
}

function highlightOf(legal: string[], selected: string[] = []): Highlight {
  return { legal: new Set(legal), selected: new Set(selected) };
}

/** The face-down backs on the board: the opponent's hand, and every face-down backrow slot. */
function backs(container: Element): HTMLElement[] {
  return [...container.querySelectorAll<HTMLElement>(".card-back")];
}

/* B16 */

describe("B16: a face-down card is a back and nothing else", () => {
  it("B16 a face-down backrow card is one .card.card-back with no text, def id, testid or name", () => {
    const container = renderBoard(fullBoardView());
    const zone = screen.getByTestId(testid.zone("opponent", "backrow", 1));
    const found = zone.querySelectorAll(".card");
    expect(found).toHaveLength(1);
    const back = found[0] as HTMLElement;
    expect(back.classList.contains("card-back")).toBe(true);
    expect(back.textContent).toBe("");
    expect(back.hasAttribute("data-def-id")).toBe(false);
    expect(back.hasAttribute("data-testid")).toBe(false);
    expect(back.querySelector(".card-name")).toBeNull();
    expect(back.querySelectorAll("[data-def-id], [data-testid]")).toHaveLength(0);
    expect(zone.innerHTML).not.toMatch(/core-\d+/);
    expect(backs(container).length).toBeGreaterThan(0);
  });

  it("B16 every back on the board (hand and backrow, both seats) carries data-face-down and a label, and nothing that names a card", () => {
    const view = fullBoardView();
    const container = renderBoard(view);
    const all = backs(container);
    // 6 opponent hand backs, 2 face-down backrow cards of yours, 4 of the opponent's.
    expect(all).toHaveLength(12);
    const names = Object.values(CATALOG).map((def) => def.name);
    for (const back of all) {
      expect(back.classList.contains("card")).toBe(true);
      expect(back.textContent).toBe("");
      expect(back.getAttribute("data-face-down")).toBe("true");
      const label = back.getAttribute("aria-label") ?? "";
      expect(label.trim()).not.toBe("");
      expect(label).not.toMatch(/core-\d+/);
      for (const name of names) expect(label.includes(name), `a back's label names ${name}`).toBe(false);
      expect(back.hasAttribute("data-def-id")).toBe(false);
      expect(back.hasAttribute("data-rarity")).toBe(false);
      expect(back.hasAttribute("data-card-type")).toBe(false);
      expect(back.querySelector(".card-name, .card-text, .cf-art, .cost-gem")).toBeNull();
      expect(back.innerHTML).not.toMatch(/core-\d+/);
    }
  });

  it("B16 a back is none of the three face forms", () => {
    const container = renderBoard(fullBoardView());
    for (const back of backs(container)) {
      expect(["minion", "full", "compact"]).not.toContain(back.getAttribute("data-face"));
      expect(back.querySelector(".cf")).toBeNull();
    }
  });

  it("B16 R370 a hand back has no title while hover previews are off; a backrow back says only that it is a face-down trap", () => {
    writeCardSettings({ hoverPreviews: false });
    const container = renderBoard(fullBoardView());
    for (const back of backs(container)) {
      if (back.closest(".zone") === null) expect(back.hasAttribute("title")).toBe(false);
      else expect(back.getAttribute("title")).toBe("Face-down Trap");
    }
  });

  it("B16 R370 hovering or long-pressing a hand back opens nothing, while the same gestures on a face-up card do", () => {
    vi.useFakeTimers();
    const view = fullBoardView();
    const container = renderBoard(view);

    // A backrow back opens what the view says of it (R370, below); a hand back opens nothing.
    for (const back of backs(container).filter((element) => element.closest(".zone") === null)) {
      fireEvent.pointerEnter(back, { pointerType: "mouse" });
      act(() => {
        vi.advanceTimersByTime(PAST_ANY_INSPECT_DELAY_MS);
      });
      fireEvent.pointerLeave(back, { pointerType: "mouse" });

      fireEvent.pointerDown(back, { pointerType: "touch", clientX: 10, clientY: 10 });
      act(() => {
        vi.advanceTimersByTime(PAST_ANY_INSPECT_DELAY_MS);
      });
      fireEvent.pointerUp(back, { pointerType: "touch", clientX: 10, clientY: 10 });
    }
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
    expect(document.querySelectorAll('[data-testid^="inspect-"]')).toHaveLength(0);

    // The control: the very same gestures on a face-up card do open, so the silence above is the
    // back's and not a gesture that never reached anything.
    const speciesist = handRoot(must(handOf(view)[0], "a hand card").instanceId);
    fireEvent.pointerEnter(speciesist, { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(PAST_ANY_INSPECT_DELAY_MS);
    });
    const preview = screen.getByTestId(INSPECT_HOVER);
    expect(speciesist.contains(preview)).toBe(false);
    fireEvent.pointerLeave(speciesist, { pointerType: "mouse" });
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();

    // R2617000: the hold is the hover, open while the finger is down, until R8685000's pin would turn it into the sheet.
    fireEvent.pointerDown(speciesist, { pointerType: "touch", clientX: 10, clientY: 10 });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS);
    });
    expect(screen.getByTestId(INSPECT_HOVER)).toBeInTheDocument();
    fireEvent.pointerUp(speciesist, { pointerType: "touch", clientX: 10, clientY: 10 });
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
  });

  it("B16 CardBack alone is span.cf-back plus span.card-back-mark, with no text, no <text> or <title>", () => {
    const { container } = render(<CardBack />);
    expect(container.querySelector("span.cf-back")).not.toBeNull();
    expect(container.querySelector("span.card-back-mark")).not.toBeNull();
    expect(container.textContent).toBe("");
    expect(container.querySelectorAll("text, title")).toHaveLength(0);
    for (const svg of container.querySelectorAll("svg")) expect(svg.getAttribute("aria-hidden")).toBe("true");
    expect(container.innerHTML).not.toMatch(/core-\d+|data-def-id|data-testid/);
  });
});

/* B17 */

describe("B17: everything Card.tsx rendered before, it still renders", () => {
  it("B17 Card.tsx keeps every export", () => {
    // #3633: the default export is the card component, memoized on `sameCardProps`.
    expect(CardModule.default).toMatchObject({ $$typeof: Symbol.for("react.memo"), compare: CardModule.sameCardProps });
    expect(typeof (CardModule.default as unknown as { type: unknown }).type).toBe("function");
    expect(CardModule.default).toBe(Card);
    for (const name of [
      "cx",
      "isLegal",
      "isSelected",
      "legalAttr",
      "encodeTarget",
      "decodeTarget",
      "beginDrag",
      "allowDrop",
      "completeDrop",
      "PopLayer",
    ] as const) {
      expect(typeof CardModule[name], name).toBe("function");
    }
    expect(typeof CardModule.DRAG_MIME).toBe("string");
    expect(CardModule.DRAG_MIME).not.toBe("");

    // The helpers Zone, Backrow and Board already call, with the meaning they rely on.
    expect(CardModule.cx("card", false, "radiant")).toBe("card radiant");
    const lit = highlightOf(["card-u1"], ["card-u1"]);
    expect(CardModule.isLegal(lit, "card-u1")).toBe(true);
    expect(CardModule.isLegal(lit, "card-u2")).toBe(false);
    expect(CardModule.isLegal(undefined, "card-u1")).toBe(false);
    expect(CardModule.isSelected(lit, "card-u1")).toBe(true);
    expect(CardModule.isSelected(lit, "card-u2")).toBe(false);
    expect(CardModule.legalAttr(true)).toBe("true");
    expect(CardModule.legalAttr(false)).toBe("false");
  });

  it("B17 CardProps and Pops are unchanged: a back from { card: null }, and a PopLayer from a Pops", () => {
    const props: CardModule.CardProps = { card: null, className: "card-hand" };
    const { container } = render(<Card {...props} />);
    const back = inside(container, ".card");
    expect(back.classList.contains("card-back")).toBe(true);
    expect(back.classList.contains("card-hand")).toBe(true);
    cleanup();

    const pops: CardModule.Pops = { damage: 3, heal: 2, loss: 5 };
    const layer = render(<CardModule.PopLayer pops={pops} />).container;
    expect(inside(layer, ".pop-layer > .damage-pop")).toHaveTextContent("3");
    expect(inside(layer, ".pop-layer > .heal-pop")).toHaveTextContent("2");
    expect(inside(layer, ".pop-layer > .loss-pop")).toHaveTextContent("5");
  });

  it("#6937 the counter badges and the pops write the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const view = fullBoardView();
      const unit = yourUnit(view, 2);
      unit.counters = { ...unit.counters, burn: 5, toxic: 2 };
      renderBoard(view);
      const counted = cardRoot(unit.instanceId);
      expect(inside(counted, '[data-counter="plague"]')).toHaveTextContent(arabicDigits(2));
      expect(inside(counted, '[data-counter="burn"]')).toHaveTextContent(arabicDigits(5));
      expect(inside(counted, '[data-counter="toxic"]')).toHaveTextContent(arabicDigits(2));
      cleanup();

      const layer = render(<CardModule.PopLayer pops={{ damage: 3, heal: 2, loss: 5 }} />).container;
      expect(inside(layer, ".damage-pop")).toHaveTextContent(arabicDigits(3));
      expect(inside(layer, ".heal-pop")).toHaveTextContent(arabicDigits(2));
      expect(inside(layer, ".loss-pop")).toHaveTextContent(arabicDigits(5));
    } finally {
      restore();
    }
  });

  it("B17 the root keeps its classes: card, card-unit or card-spell, radiant, and the caller's className", () => {
    const view = fullBoardView();
    const container = renderBoard(view);

    for (const root of faceUpRoots(container)) {
      const classes = root.classList;
      expect(classes.contains("card"), root.dataset.testid).toBe(true);
      expect(Number(classes.contains("card-unit")) + Number(classes.contains("card-spell")), root.dataset.testid).toBe(1);
    }
    for (const u of allUnits(view)) {
      expect(cardRoot(u.instanceId).classList.contains("card-unit"), u.defId).toBe(true);
      expect(cardRoot(u.instanceId).classList.contains("radiant"), u.defId).toBe(u.radiant);
    }
    for (const c of handOf(view)) {
      expect(handRoot(c.instanceId).classList.contains("card-hand"), c.defId).toBe(true);
      expect(handRoot(c.instanceId).classList.contains("radiant"), c.defId).toBe(c.radiant);
    }
    expect(cardRoot(yourBackrow(view, 1).instanceId).classList.contains("card-backrow")).toBe(true);
    expect(cardRoot(yourBackrow(view, 5).instanceId).classList.contains("radiant")).toBe(true);
  });

  it("B17 the root keeps data-def-id, data-radiant, data-owner, data-controller, data-position and data-can-act", () => {
    const view = fullBoardView();
    renderBoard(view);

    for (const u of allUnits(view)) {
      const root = cardRoot(u.instanceId);
      expect(root.getAttribute("data-def-id"), u.instanceId).toBe(u.defId);
      expect(root.getAttribute("data-radiant") === "true", u.instanceId).toBe(u.radiant);
      expect(root.getAttribute("data-position"), u.instanceId).toBe(u.position);
      expect(root.hasAttribute("data-owner"), u.instanceId).toBe(true);
      expect(root.hasAttribute("data-controller"), u.instanceId).toBe(true);
    }

    const mine = cardRoot(yourUnit(view, 1).instanceId);
    const theirs = cardRoot(enemyUnit(view, 1).instanceId);
    expect(mine.getAttribute("data-owner")).not.toBe(theirs.getAttribute("data-owner"));
    expect(mine.getAttribute("data-owner")).toBe(mine.getAttribute("data-controller"));
    expect(theirs.getAttribute("data-owner")).toBe(theirs.getAttribute("data-controller"));

    // canAct false (lane 5) against canAct true (lane 1).
    const rested = cardRoot(yourUnit(view, 5).instanceId);
    expect(rested.getAttribute("data-can-act")).not.toBe(mine.getAttribute("data-can-act"));
    expect(rested.hasAttribute("data-can-act") || mine.hasAttribute("data-can-act")).toBe(true);

    for (const c of handOf(view)) {
      expect(handRoot(c.instanceId).getAttribute("data-def-id")).toBe(c.defId);
      expect(handRoot(c.instanceId).getAttribute("data-radiant") === "true").toBe(c.radiant);
    }
    const trap = yourBackrow(view, 5);
    expect(cardRoot(trap.instanceId).getAttribute("data-def-id")).toBe(trap.defId);
    expect(cardRoot(trap.instanceId).getAttribute("data-radiant")).toBe("true");
    expect(cardRoot(trap.instanceId).hasAttribute("data-owner")).toBe(true);
    expect(cardRoot(trap.instanceId).hasAttribute("data-controller")).toBe(true);
  });

  it("B17 a DEF card's root carries exactly the rotation as its inline style, and no other root has a style", () => {
    const view = fullBoardView();
    const container = renderBoard(view);
    const defIds = new Set(allUnits(view).filter((u) => u.position === "DEF").map((u) => testid.card(u.instanceId)));
    expect(defIds.size).toBe(2);

    for (const root of faceUpRoots(container)) {
      const id = root.getAttribute("data-testid") ?? "";
      if (defIds.has(id)) {
        expect(root.style.length, id).toBe(1);
        expect(root.style.transform, id).toBe("rotate(90deg) scale(var(--def-scale, 1))");
      } else {
        expect(root.getAttribute("style"), id).toBeNull();
      }
    }
    for (const back of backs(container)) expect(back.getAttribute("style")).toBeNull();
  });

  // `draggable` does not show on the board: drag to play is on pointer events
  // (https://github.com/Jlore-Studios/JackiOh/blob/593066692e79d8799c13ebaf96038ea151749896/docs/polish/7-mobile-ux.md), because HTML5 drag never fires on touch and its dragstart cancels a
  // pointer drag. Card.tsx still honors it for a caller that does.
  it("B17 data-legal, aria-disabled, tabIndex, data-selected and data-animating keep their meaning, and the board drags by pointer", () => {
    const view = fullBoardView();
    const legal = yourUnit(view, 1);
    const illegal = yourUnit(view, 2);
    const id = testid.card(legal.instanceId);
    const animating: AnimatingMap = new Map([[id, "buffed" as const]]);
    renderBoard(view, { highlight: highlightOf([id], [id]), animating });

    const root = cardRoot(legal.instanceId);
    expect(root.getAttribute("data-legal")).toBe("true");
    expect(root.hasAttribute("aria-disabled")).toBe(false);
    expect(root.getAttribute("tabindex")).toBe("0");
    expect(root.hasAttribute("draggable")).toBe(false);
    expect(root.getAttribute("data-selected")).toBe("true");
    expect(root.getAttribute("data-animating")).toBe("buffed");

    const other = cardRoot(illegal.instanceId);
    expect(other.getAttribute("data-legal")).toBe("false");
    expect(other.getAttribute("aria-disabled")).toBe("true");
    expect(other.getAttribute("data-selected")).not.toBe("true");
    expect(other.hasAttribute("data-animating")).toBe(false);
  });

  it("B17 a click or Enter on a legal card (or anywhere inside its face) reports it; an illegal card reports nothing", () => {
    const view = fullBoardView();
    const legal = yourUnit(view, 1);
    const illegal = yourUnit(view, 2);
    const onClick = vi.fn<(target: ClickTarget) => void>();
    renderBoard(view, { highlight: highlightOf([testid.card(legal.instanceId)]), onClick });

    const other = cardRoot(illegal.instanceId);
    fireEvent.click(other);
    fireEvent.keyDown(other, { key: "Enter" });
    fireEvent.click(inside(other, ".card-name"));
    expect(onClick).not.toHaveBeenCalled();

    const root = cardRoot(legal.instanceId);
    const target: ClickTarget = { on: "unit", instanceId: legal.instanceId, side: "you", lane: 1 };
    fireEvent.click(root);
    expect(onClick).toHaveBeenLastCalledWith(target);
    fireEvent.keyDown(root, { key: "Enter" });
    expect(onClick).toHaveBeenCalledTimes(2);
    expect(onClick).toHaveBeenLastCalledWith(target);
    fireEvent.click(inside(root, ".card-name"));
    expect(onClick).toHaveBeenCalledTimes(3);
    expect(onClick).toHaveBeenLastCalledWith(target);
  });

  it("B17 .cost-gem[data-cost] and .card-name survive on every face-up card, minion, compact and full", () => {
    const view = fullBoardView();
    const container = renderBoard(view);
    for (const root of faceUpRoots(container)) {
      const id = root.getAttribute("data-testid") ?? "";
      expect(root.querySelectorAll(".cost-gem[data-cost]"), id).toHaveLength(1);
      expect(root.querySelectorAll(".card-name"), id).toHaveLength(1);
    }
    for (const u of allUnits(view)) {
      const root = cardRoot(u.instanceId);
      expect(inside(root, ".cost-gem").getAttribute("data-cost"), u.defId).toBe(String(u.cost));
      expect(inside(root, ".card-name").textContent, u.defId).toBe(nameOf(u.defId));
    }
    // Ceaseless Void on the board at 0 against its printed 100: the minion's gem is marked down.
    const voidCard = cardRoot(enemyUnit(view, 5).instanceId);
    expect(inside(voidCard, ".cost-gem").getAttribute("data-tone")).toBe("down");
  });

  it("B17 the minion keeps .stats: .stat-attack[data-attack], .stat-health[data-health][data-max-health] reading health/max", () => {
    const view = fullBoardView();
    renderBoard(view);
    for (const u of allUnits(view)) {
      const root = cardRoot(u.instanceId);
      const stats = inside(root, ".stats");
      const attack = inside(stats, ".stat.stat-attack");
      expect(attack.getAttribute("data-attack"), u.defId).toBe(String(u.attack));
      expect(attack.textContent, u.defId).toBe(String(u.attack));
      const health = inside(stats, ".stat.stat-health");
      expect(health.getAttribute("data-health"), u.defId).toBe(String(u.health));
      expect(health.getAttribute("data-max-health"), u.defId).toBe(String(u.maxHealth));
      expect(health.textContent, u.defId).toBe(`${u.health}/${u.maxHealth}`);
      expect(inside(health, ".cf-max").textContent, u.defId).toBe(`/${u.maxHealth}`);
    }
  });

  it("B17 .stat-armor[data-armor] only when armor is above 0", () => {
    const view = fullBoardView();
    renderBoard(view);
    for (const u of allUnits(view)) {
      const armor = cardRoot(u.instanceId).querySelector(".stats .stat.stat-armor");
      if (u.armor > 0) {
        expect(armor, u.defId).not.toBeNull();
        expect(armor?.getAttribute("data-armor"), u.defId).toBe(String(u.armor));
      } else {
        expect(armor, u.defId).toBeNull();
      }
    }
  });

  it("B17 one [data-keyword] badge per keyword, with the two-letter mark and its number", () => {
    const view = fullBoardView();
    renderBoard(view);
    const everything = yourUnit(view, 2);
    const root = cardRoot(everything.instanceId);

    for (const keyword of everything.keywords) {
      const badges = root.querySelectorAll<HTMLElement>(`.keywords > [data-keyword="${keyword.kind}"]`);
      expect(badges, keyword.kind).toHaveLength(1);
      const badge = badges[0] as HTMLElement;
      const mark = KEYWORD_MARK[keyword.kind];
      if ("n" in keyword) {
        expect(badge.textContent, keyword.kind).toBe(`${mark} ${keyword.n}`);
        expect(badge.getAttribute("data-n"), keyword.kind).toBe(String(keyword.n));
      } else {
        expect(badge.textContent, keyword.kind).toBe(mark);
        expect(badge.hasAttribute("data-n"), keyword.kind).toBe(false);
      }
      expect((badge.getAttribute("title") ?? "").trim(), keyword.kind).not.toBe("");
    }
    expect(root.querySelectorAll("[data-keyword]")).toHaveLength(KEYWORD_KINDS.length);
  });

  it("B17 a unit with no keywords has no badge, and one with a single keyword has exactly one", () => {
    const view = fullBoardView();
    renderBoard(view);
    expect(cardRoot(yourUnit(view, 5).instanceId).querySelectorAll("[data-keyword]")).toHaveLength(0);
    const taunt = cardRoot(yourUnit(view, 1).instanceId).querySelectorAll("[data-keyword]");
    expect(taunt).toHaveLength(1);
    expect(taunt[0]?.getAttribute("data-keyword")).toBe("Taunt");
  });

  it("B17 .shield-icon[data-icon=shield][aria-label='Divine Shield'] while Divine Shield, and not otherwise", () => {
    const view = fullBoardView();
    renderBoard(view);
    for (const u of allUnits(view)) {
      const shield = cardRoot(u.instanceId).querySelector(".shield-icon");
      if (u.keywords.some((k) => k.kind === "Divine Shield")) {
        expect(shield, u.defId).not.toBeNull();
        expect(shield?.getAttribute("data-icon"), u.defId).toBe("shield");
        expect(shield?.getAttribute("aria-label"), u.defId).toBe("Divine Shield");
        // Without a role, axe finds the label prohibited on a span.
        expect(shield?.getAttribute("role"), u.defId).toBe("img");
      } else {
        expect(shield, u.defId).toBeNull();
      }
    }
  });

  it("R3540005 a unit's Burn and Toxic draw as their own badges beside its Plague Counters", () => {
    const view = fullBoardView();
    const unit = yourUnit(view, 2);
    unit.counters = { ...unit.counters, burn: 5, toxic: 2 };
    renderBoard(view);

    const counted = cardRoot(unit.instanceId);
    expect(inside(counted, '.counter.counter-burn[data-counter="burn"]')).toHaveTextContent("5");
    expect(inside(counted, '.counter.counter-toxic[data-counter="toxic"]')).toHaveTextContent("2");
    expect(inside(counted, '.counter.counter-plague[data-counter="plague"]')).toHaveTextContent("2");
    expect(inside(counted, ".counter-burn").getAttribute("title")).toBe("Burn Counters");
    expect(inside(counted, ".counter-toxic").getAttribute("title")).toBe("Toxic Counters");
    // A unit with neither draws neither.
    const plain = cardRoot(yourUnit(view, 1).instanceId);
    expect(plain.querySelector(".counter-burn")).toBeNull();
    expect(plain.querySelector(".counter-toxic")).toBeNull();
  });

  it("R10317000 the switch button is the card game's alone: a Battlegrounds fight's board has none", () => {
    const { rerender } = render(withCatalog(<Board view={fullBoardView()} />));
    expect(document.querySelectorAll("[data-testid^='switch-']").length).toBeGreaterThan(0);
    rerender(<BoardModeContext.Provider value="battlegrounds">{withCatalog(<Board view={fullBoardView()} />)}</BoardModeContext.Provider>);
    expect(document.querySelectorAll(".zone .card-unit").length).toBeGreaterThan(0);
    expect(document.querySelectorAll("[data-testid^='switch-']")).toHaveLength(0);
  });

  it("B17 counters, the buried badge, the position tag and the switch button survive, outside .cf", () => {
    const view = fullBoardView();
    renderBoard(view);

    const counted = cardRoot(yourUnit(view, 2).instanceId);
    const plague = inside(counted, '.counter.counter-plague[data-counter="plague"]');
    const grade = inside(counted, '.counter.counter-grade[data-counter="grade"]');
    expect(plague).toHaveTextContent("2");
    expect(grade).toHaveTextContent("3");

    const trap = cardRoot(yourBackrow(view, 2).instanceId);
    const trapGrade = inside(trap, '.counter.counter-grade[data-counter="grade"]');
    expect(trapGrade).toHaveTextContent("2");

    const pile = cardRoot(yourUnit(view, 4).instanceId);
    const buried = inside(pile, '.buried-badge[data-buried="3"]');
    expect(buried).toHaveTextContent("3");

    const defUnit = yourUnit(view, 3);
    const def = cardRoot(defUnit.instanceId);
    const tag = inside(def, ".position-tag");

    // #258: the switch is out of the card, its sibling in the zone, where it has room for 44 px.
    const switchButton = screen.getByTestId(testid.switchPosition(defUnit.instanceId));
    expect(switchButton.tagName).toBe("BUTTON");
    expect(def.contains(switchButton), "the switch sits outside its card").toBe(false);
    expect(switchButton.parentElement).toBe(def.parentElement);
    expect(switchButton.parentElement?.getAttribute("data-testid")).toBe(testid.zone("you", "units", 3));
    const first = yourUnit(view, 1);
    expect(screen.getByTestId(testid.switchPosition(first.instanceId)).parentElement).toBe(cardRoot(first.instanceId).parentElement);

    for (const [what, el, root] of [
      ["plague counter", plague, counted],
      ["grade counter", grade, counted],
      ["backrow grade counter", trapGrade, trap],
      ["buried badge", buried, pile],
      ["position tag", tag, def],
    ] as const) {
      expect(el.closest(".cf"), `${what} sits outside .cf`).toBeNull();
      expect(el.closest(".card"), `${what} belongs to its own card`).toBe(root);
    }

    expect(cardRoot(first.instanceId).querySelector(".buried-badge")).toBeNull();
    expect(cardRoot(first.instanceId).querySelector(".counter")).toBeNull();
  });

  it("B17 a damage pop renders in .pop-layer on the card, outside .cf", () => {
    const view = fullBoardView();
    const target = yourUnit(view, 1);
    const id = testid.card(target.instanceId);
    const withDamage: PlayerView = {
      ...view,
      events: [{ type: "damage", sourceId: null, targetId: target.instanceId, amount: 3, combat: true }],
    };
    renderBoard(withDamage, { animating: new Map([[id, "damage" as const]]) });

    const pop = inside(cardRoot(target.instanceId), ".pop-layer > .damage-pop");
    expect(pop).toHaveTextContent("3");
    expect(pop.closest(".cf")).toBeNull();
    expect(cardRoot(yourUnit(view, 2).instanceId).querySelector(".damage-pop")).toBeNull();
  });

  it("B17 with no catalog in context every face-up card still renders, named by the engine's own catalog", () => {
    const view = fullBoardView();
    render(<Board view={view} />);
    for (const u of allUnits(view)) {
      const root = cardRoot(u.instanceId);
      expect(inside(root, ".card-name").textContent, u.instanceId).toBe(nameOf(u.defId));
      expect(inside(root, ".stat-attack").getAttribute("data-attack"), u.instanceId).toBe(String(u.attack));
    }
    for (const c of handOf(view)) {
      expect(inside(handRoot(c.instanceId), ".card-name").textContent).toBe(nameOf(c.defId));
    }
  });
});

/* B18 */

describe("B18: Card picks its form from its props", () => {
  it("B18 a unit is the minion form, with a frame CardArt in .cf-portrait (#3341), or R3046000 the full-art card's art across the face", () => {
    const view = fullBoardView();
    renderBoard(view);
    for (const u of allUnits(view)) {
      const root = cardRoot(u.instanceId);
      expect(root.getAttribute("data-face"), u.defId).toBe("minion");
      const cf = inside(root, ".cf");
      expect(cf.getAttribute("data-layout"), u.defId).toBe("minion");
      // R3046000: a full-art card (the fixture's core-004, -008, -011 and -013) prints its art across the face;
      // R3343001: so does a Mythic (the fixture's core-100), its Default full art while the setting is on.
      const fullArt = printsFullArt(u.defId);
      expect(cf.getAttribute("data-full-art"), u.defId).toBe(fullArt ? "true" : null);
      // R3339000: a Legendary or Mythic Unit is art first in any look: its art runs edge to edge, full-art card or not.
      const artFirst = cf.getAttribute("data-art-first") === "true";
      const edgeToEdge = fullArt || artFirst;
      inside(cf, `.cf-portrait > .cf-art.cf-art--${edgeToEdge ? "full" : "frame"}`);
      expect(cf.querySelector(`.cf-art--${edgeToEdge ? "frame" : "full"}`), u.defId).toBeNull();
      expect(cf.querySelector(".card-text"), u.defId).toBeNull();
    }
  });

  it("R3046000 the board's full-art Units print the art across the face with the name after it, and the others draw it up to the frame", () => {
    const view = fullBoardView();
    renderBoard(view);
    const full = allUnits(view).filter((u) => printsFullArt(u.defId));
    // The fixture board has Gary, Tempo Timmy, Mr. Vanilla and Jlockeed Shredder-10 among its units (R3343001: and a
    // Mythic, core-100, whose Default prints full art while the Full-art cards setting is on).
    expect(full.map((u) => u.defId)).toEqual(expect.arrayContaining(["core-004", "core-008", "core-011", "core-013"]));
    expect(full.length).toBeLessThan(allUnits(view).length);
    for (const u of allUnits(view)) {
      const cf = inside(cardRoot(u.instanceId), ".cf");
      const art = inside(cf, ".cf-portrait > .cf-art");
      const name = inside(cf, ".card-name");
      expect(art.compareDocumentPosition(name) & Node.DOCUMENT_POSITION_FOLLOWING, u.defId).not.toBe(0);
      expect(name.textContent, u.defId).toBe(nameOf(u.defId));
      // R3339000: edge to edge for a full-art card and for an art-first one (Legendary or Mythic), up to the frame for the rest.
      expect(art.classList.contains("cf-art--full"), u.defId).toBe(printsFullArt(u.defId) || cf.getAttribute("data-art-first") === "true");
      // Its stats, cost and chips stay on the face, full art or not.
      expect(inside(cf, ".stat-attack").getAttribute("data-attack"), u.defId).toBe(String(u.attack));
      inside(cf, ".cost-gem");
    }
  });

  it("B18 a face-up backrow card is the compact form, and .card-type reads the BackrowView.type (no catalog)", () => {
    const view = fullBoardView();
    render(<Board view={view} />);
    for (const lane of [1, 2, 5]) {
      const slot = yourBackrow(view, lane);
      const root = cardRoot(slot.instanceId);
      expect(root.getAttribute("data-face"), slot.defId).toBe("compact");
      const cf = inside(root, ".cf");
      expect(cf.getAttribute("data-layout"), slot.defId).toBe("compact");
      expect(inside(cf, ".card-type").textContent, slot.defId).toBe(slot.type);
      expect(cf.querySelector(".card-text"), slot.defId).toBeNull();
      expect(cf.querySelector(".cf-stats"), slot.defId).toBeNull();
      expect(cf.querySelector(".cf-tags"), slot.defId).toBeNull();
    }
  });

  it("B18 a face-up backrow card with the catalog is compact, typed and named from its def", () => {
    const base = fullBoardView();
    const sheepish = faceUpBackrow("p1", { defId: "core-041", type: "Trap" }) as FaceUpBackrow;
    const view: PlayerView = {
      ...base,
      you: { ...base.you, backrow: [sheepish, ...base.you.backrow.slice(1)] },
    };
    renderBoard(view);
    const root = cardRoot(sheepish.instanceId);
    expect(root.getAttribute("data-face")).toBe("compact");
    expect(inside(root, ".card-type").textContent).toBe("Trap");
    expect(inside(root, ".card-name").textContent).toBe("Sheepish");
    expect(root.querySelector(".card-text")).toBeNull();
    // A card that prints no full art keeps its window (R3046000).
    expect(inside(root, ".cf").hasAttribute("data-full-art")).toBe(false);
    expect(root.querySelector(".cf-art--full")).toBeNull();
  });

  it("R3046000 a full-art face-up backrow card is compact, prints its art across the face and its name after the art, with no type line", () => {
    const base = fullBoardView();
    const breadAndButter = faceUpBackrow("p1", { defId: "core-018", type: "Field Trap" }) as FaceUpBackrow;
    const view: PlayerView = {
      ...base,
      you: { ...base.you, backrow: [breadAndButter, ...base.you.backrow.slice(1)] },
    };
    renderBoard(view);
    const root = cardRoot(breadAndButter.instanceId);
    expect(root.getAttribute("data-face")).toBe("compact");
    expect(root.getAttribute("data-card-type")).toBe("Field Trap");
    const cf = inside(root, ".cf");
    expect(cf.getAttribute("data-layout")).toBe("compact");
    expect(cf.getAttribute("data-full-art")).toBe("true");
    const art = inside(cf, ".cf-art-frame > .cf-art.cf-art--full");
    const name = inside(cf, ".card-name");
    expect(art.compareDocumentPosition(name) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
    expect(name.textContent).toBe("Bread and Butter");
    expect(cf.querySelector(".card-type")).toBeNull();
    expect(cf.querySelector(".card-text")).toBeNull();
    inside(cf, ".cost-gem");
  });

  it("B18 with the catalog loaded, .card-type still reads the BackrowView.type where the def's type differs", () => {
    const view = fullBoardView();
    const lanes = [1, 2, 5].map((lane) => yourBackrow(view, lane));
    const mismatched = lanes.filter((slot) => must(CATALOG[slot.defId], slot.defId).type !== slot.type);
    // The premise: the fixture files catalog Units and a Field Spell under other backrow types.
    expect(mismatched.map((slot) => slot.defId)).toEqual(["core-020", "core-061", "core-084"]);

    renderBoard(view);
    for (const slot of mismatched) {
      const root = cardRoot(slot.instanceId);
      expect(root.getAttribute("data-face"), slot.defId).toBe("compact");
      expect(root.getAttribute("data-card-type"), slot.defId).toBe(slot.type);
      const cf = inside(root, ".cf");
      expect(cf.getAttribute("data-card-type"), slot.defId).toBe(slot.type);
      expect(inside(cf, ".card-type").textContent, slot.defId).toBe(slot.type);
      expect(inside(cf, ".card-name").textContent, slot.defId).toBe(nameOf(slot.defId));
    }
  });

  it("B18 a hand card is the full form, with .card-text", () => {
    const view = fullBoardView();
    renderBoard(view);
    const speciesist = must(handOf(view)[0], "Speciesist in hand");
    const root = handRoot(speciesist.instanceId);
    expect(root.getAttribute("data-face")).toBe("full");
    const cf = inside(root, ".cf");
    expect(cf.getAttribute("data-layout")).toBe("full");
    expect(inside(cf, ".card-text").textContent).toContain("Cry:");
    for (const c of handOf(view)) {
      expect(handRoot(c.instanceId).getAttribute("data-face"), c.defId).toBe("full");
      inside(handRoot(c.instanceId), ".card-text");
    }
  });

  it("B18 a card mid-resolution is the full form, with .card-text", () => {
    const base = fullBoardView();
    const flood = card({ defId: "core-017", cost: 3 });
    const view: PlayerView = { ...base, you: { ...base.you, resolving: [flood] } };
    renderBoard(view);
    const root = cardRoot(flood.instanceId);
    expect(screen.getByTestId("resolving-you").contains(root)).toBe(true);
    expect(root.getAttribute("data-face")).toBe("full");
    expect(inside(root, ".card-text").textContent).toContain("Bounce all Units.");
  });
});

/* B19 */

describe("B19: what a face-up root adds", () => {
  it("R5264500 a Felinor tag the view gives a card its definition does not print wears cat ears, on the board and in a hand", () => {
    const base = fullBoardView();
    const gary = yourUnit(base, 1);
    const curvature = must(handOf(base)[3], "Professor Curvature");
    const tagsOf = (defId: string) => must(CATALOG[defId], defId).tags;
    expect(tagsOf(gary.defId)).not.toContain("Felinor");
    expect(tagsOf(curvature.defId)).not.toContain("Felinor");
    const view: PlayerView = {
      ...base,
      you: {
        ...base.you,
        units: base.you.units.map((u, i) => (i === 0 && u !== null ? { ...u, tags: [...tagsOf(u.defId), "Felinor"] } : u)),
        hand: handOf(base).map((c, i) => (i === 3 ? { ...c, tags: [...tagsOf(c.defId), "Felinor"] } : c)),
      },
    };
    renderBoard(view);
    const ears = inside(cardRoot(gary.instanceId), ".cf-cat-ears");
    expect(ears.getAttribute("aria-hidden")).toBe("true");
    expect(ears.getAttribute("data-granted-tag")).toBe("Felinor");
    expect(ears.querySelectorAll("path").length).toBeGreaterThan(0);
    expect(ears.textContent).toBe("");
    expect(handRoot(curvature.instanceId).querySelector(".cf-cat-ears")).not.toBeNull();
    // No other card wears them: none has a granted tag.
    expect(document.querySelectorAll(".cf-cat-ears")).toHaveLength(2);
    // A Felinor the definition prints is no grant, and with no definition to read there are none.
    expect(wearsCatEars(["Felinor"], ["Felinor"])).toBe(false);
    expect(wearsCatEars(undefined, ["Human"])).toBe(false);
    expect(wearsCatEars(["Human", "Felinor"], undefined)).toBe(false);
    expect(wearsCatEars(["Human", "Felinor"], ["Human"])).toBe(true);
  });

  it("R5691030 the cat ears stand wholly inside the card's top edge, since the card clips what leaves its box", () => {
    // jsdom lays nothing out, so the sheets are read: half above the edge, the clip cut the ears to a sliver.
    const rule = (sheet: string, selector: RegExp): string => selector.exec(readSheet(sheet).replace(/\/\*[\s\S]*?\*\//g, ""))?.[1] ?? "";
    expect(rule("src/game/board.css", /(?:^|\n)\.card \{([^}]*)\}/), "PREMISE: a card clips its children").toContain("overflow: hidden;");
    const ears = rule("src/cards/cards.css", /\n\.cf-cat-ears \{([^}]*)\}/);
    expect(ears).toContain("position: absolute;");
    expect(ears).toContain("top: 0;");
    // Moved across to the middle, never up: no vertical move, no other offset.
    expect(ears).toContain("transform: translateX(-50%);");
    expect(ears).not.toMatch(/translate\(|translateY|translate:|inset|margin|bottom/);
  });

  it("B19 cf-host and cf-host--<form> on every face-up root", () => {
    const base = fullBoardView();
    const view: PlayerView = { ...base, you: { ...base.you, resolving: [card({ defId: "core-017" })] } };
    const container = renderBoard(view);
    for (const root of faceUpRoots(container)) {
      const form = root.getAttribute("data-face") ?? "";
      expect(["minion", "full", "compact"], root.dataset.testid).toContain(form);
      expect(root.classList.contains("cf-host"), root.dataset.testid).toBe(true);
      expect(root.classList.contains(`cf-host--${form}`), root.dataset.testid).toBe(true);
    }
  });

  it("B19 data-rarity when known and data-card-type (the prop type first, then the def's)", () => {
    const view = fullBoardView();
    renderBoard(view);
    const gary = cardRoot(yourUnit(view, 1).instanceId);
    expect(gary.getAttribute("data-rarity")).toBe("Common");
    expect(gary.getAttribute("data-card-type")).toBe("Unit");
    const cube = cardRoot(enemyUnit(view, 3).instanceId);
    expect(cube.getAttribute("data-rarity")).toBe("Epic");

    const curvature = handRoot(must(handOf(view)[3], "Professor Curvature").instanceId);
    expect(curvature.getAttribute("data-rarity")).toBe("Rare");
    expect(curvature.getAttribute("data-card-type")).toBe("Unit");

    for (const lane of [1, 2, 5]) {
      const slot = yourBackrow(view, lane);
      expect(cardRoot(slot.instanceId).getAttribute("data-card-type"), slot.defId).toBe(slot.type);
    }
    expect(cardRoot(yourBackrow(view, 5).instanceId).getAttribute("data-rarity")).toBe("Rare");
  });

  it("B19 with no catalog in context the engine's own catalog still sets data-rarity and data-card-type", () => {
    const view = fullBoardView();
    const { container } = render(<Board view={view} />);
    for (const root of faceUpRoots(container)) {
      const printed = must(CATALOG[root.dataset.defId ?? ""], root.dataset.testid ?? "a card");
      expect(root.getAttribute("data-rarity"), root.dataset.testid).toBe(printed.rarity);
      expect((root.getAttribute("data-card-type") ?? "") !== "", root.dataset.testid).toBe(true);
    }
    for (const lane of [1, 2, 5]) {
      const slot = yourBackrow(view, lane);
      expect(cardRoot(slot.instanceId).getAttribute("data-card-type")).toBe(slot.type);
    }
  });

  it("B19 data-field-trap=true on a Field Trap, and on nothing else", () => {
    const view = fullBoardView();
    const container = renderBoard(view);
    const fieldTrap = cardRoot(yourBackrow(view, 2).instanceId);
    expect(yourBackrow(view, 2).type).toBe("Field Trap");
    expect(fieldTrap.getAttribute("data-field-trap")).toBe("true");
    const marked = [...faceUpRoots(container), ...backs(container)].filter((root) => root.hasAttribute("data-field-trap"));
    expect(marked).toEqual([fieldTrap]);
  });

  it("B19 no title on a face-up root while hover previews are on (the default)", () => {
    const container = renderBoard(fullBoardView());
    for (const root of faceUpRoots(container)) expect(root.hasAttribute("title"), root.dataset.testid).toBe(false);
  });

  it("B19 title is the card's name while hover previews are off", () => {
    writeCardSettings({ hoverPreviews: false });
    const view = fullBoardView();
    renderBoard(view);
    for (const c of handOf(view)) expect(handRoot(c.instanceId).getAttribute("title")).toBe(nameOf(c.defId));
    for (const u of allUnits(view)) expect(cardRoot(u.instanceId).getAttribute("title")).toBe(nameOf(u.defId));
    const slot = yourBackrow(view, 1);
    expect(cardRoot(slot.instanceId).getAttribute("title")).toBe(nameOf(slot.defId));
  });

  it("B19 every keyword badge has the classes keyword and keyword-icon", () => {
    const container = renderBoard(fullBoardView());
    const badges = [...container.querySelectorAll("[data-keyword]")];
    expect(badges.length).toBeGreaterThan(KEYWORD_KINDS.length);
    for (const badge of badges) {
      expect(badge.classList.contains("keyword"), badge.getAttribute("data-keyword") ?? "").toBe(true);
      expect(badge.classList.contains("keyword-icon"), badge.getAttribute("data-keyword") ?? "").toBe(true);
    }
  });

  it("B19 no unit draws an asleep or exhausted mark from canAct, which is false for every enemy unit on your turn", () => {
    // canAct is "the controller is active and has an exertion left", and a
    // summoning-sick unit may still switch (§4.1): it says neither "asleep" nor "can attack".
    const view = fullBoardView();
    const container = renderBoard(view);
    const enemy = { ...enemyUnit(view, 1), canAct: false };
    const rested = yourUnit(view, 5);
    expect(rested.canAct).toBe(false);
    for (const u of allUnits(view)) {
      expect(cardRoot(u.instanceId).querySelector(".cf-exhausted"), u.defId).toBeNull();
    }
    expect(container.querySelector(".cf-exhausted, .cf-icon--exhausted")).toBeNull();
    cleanup();
    renderBoard({ ...view, opponent: { ...view.opponent, units: [enemy, ...view.opponent.units.slice(1)] } });
    expect(cardRoot(enemy.instanceId).querySelector(".cf-exhausted")).toBeNull();
    // The state is still on the root for anyone who reads it as state.
    expect(cardRoot(enemy.instanceId).getAttribute("data-can-act")).toBe("false");
  });

  it("B19 keyword chips: Taunt, Divine Shield, Durability (R8394000) and plated Armor are drawn as states, the rest as at most three chips", () => {
    const view = fullBoardView();
    renderBoard(view);
    for (const u of allUnits(view)) {
      const root = cardRoot(u.instanceId);
      const visible = [...root.querySelectorAll<HTMLElement>(".keywords > [data-keyword]:not([data-chip='hidden'])")];
      const more = root.querySelector<HTMLElement>(".keywords > .cf-kw-more");
      const chips = u.keywords.filter(
        // R2577000: a keyword that does nothing on the field gets no chip either.
        (k) => k.kind !== "Taunt" && k.kind !== "Divine Shield" && k.kind !== "Durability" && !(k.kind === "Armor" && u.armor > 0) && KEYWORD_VISUALS[k.kind].onField,
      );
      // Every keyword keeps its badge in the DOM (e2e reads [data-keyword]).
      expect(root.querySelectorAll("[data-keyword]"), u.defId).toHaveLength(u.keywords.length);
      if (chips.length <= 3) {
        expect(visible.map((chip) => chip.getAttribute("data-keyword")), u.defId).toEqual(chips.map((k) => k.kind));
        expect(more, u.defId).toBeNull();
      } else {
        expect(visible, u.defId).toHaveLength(2);
        expect(more?.textContent, u.defId).toBe(`+${String(chips.length - 2)}`);
        expect(more?.hasAttribute("data-keyword"), u.defId).toBe(false);
        expect(more?.getAttribute("title"), u.defId).toContain(chips[2]?.kind ?? "");
      }
    }
    // The fixture's lane-2 unit carries every keyword, so the fold is exercised.
    expect(cardRoot(yourUnit(view, 2).instanceId).querySelector(".cf-kw-more")).not.toBeNull();
  });

  it("B19 the .cf of a unit with Taunt has data-taunt=true, and no other unit's does", () => {
    const view = fullBoardView();
    renderBoard(view);
    for (const u of allUnits(view)) {
      const cf = inside(cardRoot(u.instanceId), ".cf");
      if (u.keywords.some((k) => k.kind === "Taunt")) expect(cf.getAttribute("data-taunt"), u.defId).toBe("true");
      else expect(cf.hasAttribute("data-taunt"), u.defId).toBe(false);
    }
  });

  it("B19 minion stat tones compare the view's numbers with the printed face", () => {
    const view = fullBoardView();
    renderBoard(view);
    const tones = (u: UnitView): [string | null, string | null] => {
      const root = cardRoot(u.instanceId);
      return [
        inside(root, ".stat-attack").getAttribute("data-tone"),
        inside(root, ".stat-health").getAttribute("data-tone"),
      ];
    };
    // Gary the Gambler prints 1/1; the view has 2 attack and 1 of 3 health.
    expect(tones(yourUnit(view, 1))).toEqual(["buffed", "damaged"]);
    // Mr. Vanilla prints 4/4; the view has 4/4.
    expect(tones(enemyUnit(view, 1))).toEqual(["base", "base"]);
    // Radiant Carnivorous Cube prints 4/8 radiant; the view has 3 attack and 2 of 2.
    expect(tones(enemyUnit(view, 3))).toEqual(["reduced", "reduced"]);
    // Ceaseless Void prints 10/10; the view has 10/10.
    expect(tones(enemyUnit(view, 5))).toEqual(["base", "base"]);
  });

  it("R10022000 a 1v1 board still marks the same Unit against its 1v1 card", () => {
    // Boulderfist Ogre is 6/7 in 1v1 and 4/5 in Battlegrounds.
    const tones = (attack: number, health: number): [string | null, string | null] => {
      const view = fullBoardView();
      const unit = yourUnit(view, 1);
      Object.assign(unit, { defId: "traininggrounds-004", radiant: false, attack, health, maxHealth: health });
      renderBoard(view);
      const root = cardRoot(unit.instanceId);
      const read: [string | null, string | null] = [
        inside(root, ".stat-attack").getAttribute("data-tone"),
        inside(root, ".stat-health").getAttribute("data-tone"),
      ];
      cleanup();
      return read;
    };
    expect(tones(6, 7)).toEqual(["base", "base"]);
    expect(tones(5, 6)).toEqual(["reduced", "reduced"]);
  });

  it("B19 with no catalog in context every minion's tones are the same, the engine holding the catalog", () => {
    const view = fullBoardView();
    const tones = () =>
      allUnits(view).map((u) => {
        const root = cardRoot(u.instanceId);
        return [
          inside(root, ".stat-attack").getAttribute("data-tone"),
          inside(root, ".stat-health").getAttribute("data-tone"),
        ];
      });
    render(<Board view={view} />);
    const bare = tones();
    cleanup();
    renderBoard(view);
    expect(bare).toEqual(tones());
  });
});

/* B20 */

describe("B20: one .card per card, and the name lookups still land", () => {
  it("B20 no element inside a card carries the card class token", () => {
    const base = fullBoardView();
    const view: PlayerView = { ...base, you: { ...base.you, resolving: [card({ defId: "core-017" })] } };
    const container = renderBoard(view);
    for (const root of container.querySelectorAll(".card")) {
      expect(root.querySelectorAll(".card"), root.getAttribute("data-testid") ?? "a back").toHaveLength(0);
    }
  });

  it("B20 the fixture board holds 20 field cards, and the stacked pile's zone holds one", () => {
    const container = renderBoard(fullBoardView());
    expect(container.querySelectorAll(".field .card")).toHaveLength(20);
    expect(screen.getByTestId(testid.zone("you", "units", 4)).querySelectorAll(".card")).toHaveLength(1);
    for (const side of ["you", "opponent"] as const) {
      for (const row of ["units", "backrow"] as const) {
        for (const lane of [1, 2, 3, 4, 5]) {
          expect(screen.getByTestId(testid.zone(side, row, lane)).querySelectorAll(".card"), `${side} ${row} ${lane}`).toHaveLength(1);
        }
      }
    }
  });

  it("B20 every card- and hand-card- testid is a card root, and there are exactly as many as face-up cards", () => {
    const view = fullBoardView();
    const container = renderBoard(view);
    const field = [...container.querySelectorAll<HTMLElement>('[data-testid^="card-"]')];
    const hand = [...container.querySelectorAll<HTMLElement>('[data-testid^="hand-card-"]')];
    // 10 units, plus 4 face-up backrow cards (three of yours, one of the opponent's).
    expect(field).toHaveLength(14);
    expect(hand).toHaveLength(handOf(view).length);
    for (const root of [...field, ...hand]) {
      expect(root.classList.contains("card"), root.dataset.testid).toBe(true);
      expect(root.querySelectorAll('[data-testid^="card-"], [data-testid^="hand-card-"]'), root.dataset.testid).toHaveLength(0);
    }
  });

  it("B20 cy.fieldCardByName and cy.handCardByName, emulated, resolve to the named card", () => {
    const view = fullBoardView();
    const container = renderBoard(view);

    // support/commands.ts: get the prefixed roots, `.contains(name)`, `.closest(prefix)`. The first
    // root in document order whose text holds the name is the one Cypress would land on.
    const resolve = (prefix: string, name: string): Element | undefined =>
      [...container.querySelectorAll(`[data-testid^="${prefix}"]`)].find((root) => (root.textContent ?? "").includes(name));

    const fieldCards: { instanceId: string; defId: string }[] = [
      ...allUnits(view),
      ...[...view.you.backrow, ...view.opponent.backrow].filter(
        (slot): slot is FaceUpBackrow => slot !== null && !slot.faceDown,
      ),
    ];
    for (const c of fieldCards) {
      expect(resolve("card-", nameOf(c.defId)), nameOf(c.defId)).toBe(cardRoot(c.instanceId));
    }
    for (const c of handOf(view)) {
      expect(resolve("hand-card-", nameOf(c.defId)), nameOf(c.defId)).toBe(handRoot(c.instanceId));
    }
  });
});

describe("R693: lines of code is a hidden stat in matches", () => {
  it("R693 a board card's hover preview ends with no lines of code", () => {
    vi.useFakeTimers();
    const view = fullBoardView();
    renderBoard(view);
    for (const root of [
      handRoot(must(handOf(view)[0], "a hand card").instanceId),
      cardRoot(yourUnit(view, 1).instanceId),
    ]) {
      fireEvent.pointerEnter(root, { pointerType: "mouse" });
      act(() => {
        vi.advanceTimersByTime(PAST_ANY_INSPECT_DELAY_MS);
      });
      expect(screen.getByTestId(INSPECT_HOVER)).toBeInTheDocument();
      expect(screen.queryByTestId(INSPECT_LOC)).toBeNull();
      // R5558000: no level either, as the match hides the lines of code (R693).
      expect(screen.queryByTestId(INSPECT_COMPLEXITY)).toBeNull();
      fireEvent.pointerLeave(root, { pointerType: "mouse" });
    }
  });
});

describe("R1046 the owner's face-down play wears its reveal timing", () => {
  it("badges your own set card with its timing, and no back wears one", () => {
    const view = fullBoardView();
    view.you.backrow[2] = faceUpBackrow("p1", {
      instanceId: "set1",
      defId: "core-061",
      type: "Field Trap",
      unrevealed: true,
      revealAt: "startOfNextTurn",
    });
    const container = renderBoard(view);

    expect(screen.getByTestId(testid.revealAt("set1"))).toHaveTextContent("Start of your next turn");
    // The badge is the owner's alone: backs and every other card show none.
    expect(container.querySelectorAll(".reveal-at-badge")).toHaveLength(1);
  });

  /** A touch long press on `target` with hover previews off, which opens the inspect sheet (R2617000). */
  function longPress(target: Element): void {
    writeCardSettings({ hoverPreviews: false });
    fireEvent.pointerDown(target, { pointerType: "touch", pointerId: 1, clientX: 10, clientY: 10 });
    act(() => {
      vi.advanceTimersByTime(PAST_ANY_INSPECT_DELAY_MS);
    });
    fireEvent.pointerUp(target, { pointerType: "touch", pointerId: 1, clientX: 10, clientY: 10 });
  }

  it("R1046 a long press on your own unrevealed card spells its reveal timing in the sheet", () => {
    vi.useFakeTimers();
    const view = fullBoardView();
    view.you.backrow[2] = faceUpBackrow("p1", { instanceId: "set1", defId: "core-061", type: "Field Trap", unrevealed: true, revealAt: "startOfNextTurn" });
    view.you.backrow[3] = faceUpBackrow("p1", { instanceId: "set2", defId: "core-061", type: "Field Trap", unrevealed: true });
    renderBoard(view);
    longPress(cardRoot("set1"));
    const sheet = screen.getByTestId(INSPECT_SHEET);
    expect(sheet).toHaveTextContent(UNREVEALED_NOTE);
    expect(sheet).toHaveTextContent(`Reveals: ${REVEAL_AT_LABEL["startOfNextTurn"]}`);
    fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
    cleanup();

    // No timing in the view (nor `unrevealed`): no reveal line.
    renderBoard(view);
    longPress(cardRoot("set2"));
    expect(screen.getByTestId(INSPECT_SHEET)).toHaveTextContent(UNREVEALED_NOTE);
    expect(screen.getByTestId(INSPECT_SHEET)).not.toHaveTextContent("Reveals:");
  });

  it("R1046 .reveal-at-badge is a placed plate that never grows past its card", () => {
    const css = readSheet("src/game/facedown.css").replace(/\/\*[\s\S]*?\*\//g, "");
    const rule = /\.reveal-at-badge \{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(rule).toMatch(/position: absolute;/);
    expect(rule).toMatch(/max-width: \d+%;/);
    expect(/\.reveal-at-badge-text \{([^}]*)\}/.exec(css)?.[1] ?? "").toMatch(/text-overflow: ellipsis;/);
  });
});

describe("R849000 R437 the sheet reads a sick unit's and a back's public facts on touch", () => {
  function longPress(target: Element): void {
    writeCardSettings({ hoverPreviews: false });
    fireEvent.pointerDown(target, { pointerType: "touch", pointerId: 1, clientX: 10, clientY: 10 });
    act(() => {
      vi.advanceTimersByTime(PAST_ANY_INSPECT_DELAY_MS);
    });
    fireEvent.pointerUp(target, { pointerType: "touch", pointerId: 1, clientX: 10, clientY: 10 });
  }

  it("R849000 a long press on an opponent's sick unit spells that it cannot attack, and no other reason", () => {
    vi.useFakeTimers();
    const view = fullBoardView();
    const sick = { ...enemyUnit(view, 1), sick: true as const };
    const fit = { ...enemyUnit(view, 2) };
    delete fit.sick;
    renderBoard({ ...view, opponent: { ...view.opponent, units: [sick, fit, ...view.opponent.units.slice(2)] } });
    longPress(cardRoot(sick.instanceId));
    let sheet = screen.getByTestId(INSPECT_SHEET);
    expect(sheet.querySelector('[data-state="attackReason"]')).toHaveTextContent(SICK_WORDS);
    fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
    cleanup();

    renderBoard({ ...view, opponent: { ...view.opponent, units: [sick, fit, ...view.opponent.units.slice(2)] } });
    longPress(cardRoot(fit.instanceId));
    sheet = screen.getByTestId(INSPECT_SHEET);
    expect(sheet.querySelector('[data-state="attackReason"]')).toBeNull();
  });

  it("R849000 a reason the engine sent for your own unit keeps winning over the sick words", () => {
    vi.useFakeTimers();
    const view = fullBoardView();
    const mine = { ...yourUnit(view, 1), sick: true as const, attackReason: "Frozen: it can't attack" };
    renderBoard({ ...view, you: { ...view.you, units: [mine, ...view.you.units.slice(1)] } });
    longPress(cardRoot(mine.instanceId));
    const reason = screen.getByTestId(INSPECT_SHEET).querySelector('[data-state="attackReason"]');
    expect(reason).toHaveTextContent("Frozen: it can't attack");
    expect(reason).not.toHaveTextContent(SICK_WORDS);
  });

  it("R437 a long press on a face-down back with marks spells each mark in words, and one with none prints none", () => {
    vi.useFakeTimers();
    const view = fullBoardView();
    view.opponent.backrow = [
      { faceDown: true, cost: 2, marks: [{ mark: "duo", color: "purple" }, { mark: "steal", color: "red" }] },
      { faceDown: true, cost: 1 },
      null,
      null,
      null,
    ];
    renderBoard(view);
    const back = (lane: number): Element =>
      must(screen.getByTestId(testid.zone("opponent", "backrow", lane)).querySelector(".card-back"), "the back");
    longPress(back(1));
    const marks = screen.getByTestId(INSPECT_FACE_DOWN_MARKS);
    expect(marks.querySelectorAll('[data-state="mark"]')).toHaveLength(2);
    expect(marks).toHaveTextContent(markWords("duo").text);
    expect(marks).toHaveTextContent(markWords("steal").text);
    fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
    cleanup();

    renderBoard(view);
    longPress(back(2));
    expect(screen.getByTestId(INSPECT_FACE_DOWN)).toBeInTheDocument();
    expect(screen.queryByTestId(INSPECT_FACE_DOWN_MARKS)).toBeNull();
  });
});

describe("R2098000 a hand card's term shows its rule on hover and on a long press, and a tap on it still reports the card", () => {
  it("R2098000 hovering, tapping and holding a hand card's Cry term", () => {
    vi.useFakeTimers();
    const view = fullBoardView();
    const speciesist = must(handOf(view)[0], "a hand card");
    const onClick = vi.fn<(target: ClickTarget) => void>();
    renderBoard(view, { highlight: highlightOf([testid.handCard(speciesist.instanceId)]), onClick });
    const term = inside(handRoot(speciesist.instanceId), '.cf-term[data-term="Cry"]');
    expect(term).toHaveAttribute("data-tip", "pointer");
    expect(term).not.toHaveAttribute("tabindex");

    fireEvent.pointerEnter(term, { pointerType: "mouse" });
    expect(screen.queryByTestId(TERM_TOOLTIP_TESTID)).toBeNull();
    act(() => {
      vi.advanceTimersByTime(TERM_HOVER_DELAY_MS);
    });
    expect(screen.getByRole("tooltip")).toHaveTextContent(`${GLOSSARY.Cry.label} ${GLOSSARY.Cry.rule}`);
    fireEvent.pointerLeave(term, { pointerType: "mouse" });
    expect(screen.queryByTestId(TERM_TOOLTIP_TESTID)).toBeNull();

    fireEvent.click(term);
    expect(onClick).toHaveBeenLastCalledWith({ on: "hand", instanceId: speciesist.instanceId });

    fireEvent.pointerDown(term, { pointerType: "touch", pointerId: 1, clientX: 10, clientY: 10 });
    act(() => {
      vi.advanceTimersByTime(PAST_ANY_INSPECT_DELAY_MS);
    });
    expect(screen.getByRole("tooltip")).toHaveTextContent(GLOSSARY.Cry.rule);
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
    fireEvent.pointerUp(term, { pointerType: "touch", pointerId: 1, clientX: 10, clientY: 10 });
    fireEvent.click(term);
    expect(onClick).toHaveBeenCalledTimes(1);
  });
});

describe("#3633 a card draws again only for what it draws", () => {
  const onClick = (): void => undefined;
  const base = (): CardModule.CardProps => ({
    testId: "card-u1",
    card: card({ instanceId: "u1" }),
    target: { on: "unit", instanceId: "u1", side: "you", lane: 1 },
    animating: new Map([["card-u7", "damage"]]) as AnimatingMap,
    pops: { damage: 2 },
    onClick,
  });

  it("#3633 sameCardProps: a queue step that names other cards, and inline data that holds the same, change nothing", () => {
    const prev = base();
    // A queue step hands every card a new map: one naming only other cards is the same to this one.
    expect(CardModule.sameCardProps(prev, { ...prev, animating: new Map([["card-u8", "destroyed"]]) as AnimatingMap })).toBe(true);
    // The target and the pops a parent builds anew each render count by what they hold.
    expect(CardModule.sameCardProps(prev, { ...prev, target: { on: "unit", instanceId: "u1", side: "you", lane: 1 }, pops: { damage: 2 } })).toBe(true);
    expect(CardModule.sameCardProps(prev, { ...prev, pops: { damage: 3 } })).toBe(false);
    expect(CardModule.sameCardProps(prev, { ...prev, target: { on: "unit", instanceId: "u1", side: "you", lane: 2 } })).toBe(false);
  });

  it("#3633 sameCardProps: its own testid, its card- testid and its switch's animating, and any other new prop, draw it again", () => {
    const prev = base();
    for (const id of ["card-u1", testid.switchPosition("u1")]) {
      expect(CardModule.sameCardProps(prev, { ...prev, animating: new Map([[id, "damage"]]) as AnimatingMap }), id).toBe(false);
    }
    const inHand = { ...prev, testId: testid.handCard("u1") };
    expect(CardModule.sameCardProps(inHand, { ...inHand, animating: new Map([["card-u1", "activated"]]) as AnimatingMap })).toBe(false);
    expect(CardModule.cardAnimatingKeys(inHand)).toEqual([testid.handCard("u1"), "card-u1", testid.switchPosition("u1")]);
    expect(CardModule.sameCardProps(prev, { ...prev, onClick: () => undefined })).toBe(false);
    expect(CardModule.sameCardProps(prev, { ...prev, card: card({ instanceId: "u1" }) })).toBe(false);
  });
});

describe("#6988 each title-only badge on a card opens its explanation on a tap", () => {
  /** Taps the badge, says what the bubble holds, and that a tap elsewhere closes it. */
  function tap(badge: HTMLElement): string {
    expect(badge).not.toHaveAttribute("tabindex");
    const title = badge.getAttribute("title");
    expect(title).not.toBeNull();
    fireEvent.click(badge);
    const bubble = screen.getByTestId(BADGE_BUBBLE_TESTID);
    expect(bubble).toHaveTextContent(title ?? "");
    fireEvent.pointerDown(document.body);
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
    return title ?? "";
  }

  it("#6988 the plague, grade, burn and toxic counters and the spent Zz open their hover text", () => {
    const view = fullBoardView();
    const unit = yourUnit(view, 2);
    unit.counters = { ...unit.counters, burn: 5, toxic: 2 };
    renderBoard(view);
    const counted = cardRoot(unit.instanceId);
    expect(tap(inside(counted, ".counter-plague"))).toBe("Plague Counters");
    expect(tap(inside(counted, ".counter-grade"))).toMatch(/^Grade /);
    expect(tap(inside(counted, ".counter-burn"))).toBe("Burn Counters");
    expect(tap(inside(counted, ".counter-toxic"))).toBe("Toxic Counters");
  });

  it("#6988 the spent Zz opens its note", () => {
    const view = fullBoardView();
    const spent = must(yourUnit(view, 1), "a unit");
    spent.canAct = false;
    renderBoard(view);
    expect(tap(inside(cardRoot(spent.instanceId), ".spent-badge"))).toBe("No action left this turn");
  });

  it("#6988 the spent Zz and the countered mark take the pointer, and give it up on a card that takes none", () => {
    const sheet = (name: string): string =>
      readFileSync(new URL(name, import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    const spent = sheet("./spent.css");
    expect(spent).toMatch(/\.card-unit > \.spent-badge \{[^}]*pointer-events: auto;/);
    expect(spent).toMatch(/:is\(\[data-animating\], \[data-fx-concealed\], \.fx-layer\) \.spent-badge \{[^}]*pointer-events: none;/);
    const countered = sheet("./countered.css");
    expect(countered).toMatch(/\.countered-warning-badge \{[^}]*pointer-events: auto;/);
    expect(countered).toMatch(/:is\(\[data-animating\], \[data-fx-concealed\], \.fx-layer\) \.countered-warning-badge \{[^}]*pointer-events: none;/);
  });

  it("#6988 the face-down plague count opens its explanation", () => {
    const view = fullBoardView();
    view.opponent.backrow = [{ faceDown: true, cost: 2, plague: 3 }, null, null, null, null];
    renderBoard(view);
    const back = screen.getByTestId(testid.zone("opponent", "backrow", 1)).querySelector<HTMLElement>(".card-back");
    expect(tap(inside(must(back, "the back"), '[data-counter="plague"]'))).toBe("Plague Counters");
  });

  it("#6988 the countered warning and the choices-cut dots open their notes, and a tap on them still reports the hand card", () => {
    const view = baseView({
      you: emptySide("p1", {
        mana: { current: 4, max: 4 },
        hand: [card({ instanceId: "h1", defId: "core-020", cost: 2, counteredOnPlay: true, choicesTruncated: true })],
      }),
    });
    const onClick = vi.fn();
    renderBoard(view, { highlight: highlightOf([testid.handCard("h1")]), onClick });
    const root = handRoot("h1");
    expect(tap(inside(root, ".countered-warning-badge"))).toBe(COUNTERED_NOTE);
    expect(tap(screen.getByTestId(testid.choicesTruncated("h1")))).toBe(CardModule.CHOICES_TRUNCATED_NOTE);
    expect(onClick).toHaveBeenCalledTimes(2);
    expect(onClick).toHaveBeenLastCalledWith({ on: "hand", instanceId: "h1" });
  });
});
