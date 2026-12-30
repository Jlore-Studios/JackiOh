// BUILD M5-T1 acceptance: what the board draws from one `PlayerView` and what it refuses to draw.
// The fixture is the only input. If a component needed something a `PlayerView` does not carry,
// no test here could pass without inventing it, which is the point (src/test/fixtures.ts).

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { KEYWORD_KINDS, type BackrowView, type PlayerView, type PreviewValue, type UnitView } from "@jackioh/shared";

import Board from "./Board.tsx";
import { noticeTestid } from "./OverflowNotices.tsx";
import { SAND_FEEL } from "./SandSurface.tsx";
import { LANES, NO_HIGHLIGHT, testid, type ClickTarget, type Highlight } from "./contract.ts";
import { HOVER_DELAY_MS } from "../cards/inspect/constants.ts";
import { INSPECT_CLOSE, INSPECT_HOVER } from "../cards/inspect/testids.ts";
import { wheelTestid } from "../cards/wheel/CardWheel.tsx";
import { withCatalog } from "../test/board.tsx";
import { baseView, emptySide, faceUpBackrow, fullBoardView, unit, withEvents } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { stubPhoneBar } from "../test/phoneBar.ts";
import { readSheet } from "../test/setup.ts";

const FIELD_SLOTS = [
  { side: "opponent", row: "backrow" },
  { side: "opponent", row: "units" },
  { side: "you", row: "units" },
  { side: "you", row: "backrow" },
] as const;

/** vitest stubs CSS imports, so the stylesheet is read as text. */
const boardCss = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "board.css"), "utf8");

function highlightOf(legal: string[], selected: string[] = []): Highlight {
  return { legal: new Set(legal), selected: new Set(selected) };
}

function setViewport(width: number, height: number): void {
  Object.defineProperty(window, "innerWidth", { value: width, writable: true, configurable: true });
  Object.defineProperty(window, "innerHeight", { value: height, writable: true, configurable: true });
  window.dispatchEvent(new Event("resize"));
}

const nameOf = (defId: string): string => CATALOG[defId]?.name ?? defId;

/** A unit as an entry beneath a unit pile's top (R10178000). */
function beneathUnit(owner: "p1" | "p2", over: Partial<UnitView>): NonNullable<BackrowView> {
  const shown = unit(owner, { canAct: false, ...over });
  return faceUpBackrow(owner, { instanceId: shown.instanceId, defId: shown.defId, radiant: shown.radiant, type: "Unit", unit: shown });
}

function wheelNames(): (string | undefined)[] {
  return screen.getAllByTestId(wheelTestid.card).map((card) => card.getAttribute("aria-label")?.replace(/^Show /, ""));
}

function forwardCard(): HTMLElement {
  const card = screen.getAllByTestId(wheelTestid.card).find((each) => each.getAttribute("data-offset") === "0");
  if (card === undefined) throw new Error("no card stands forward");
  return card;
}

function openPile(side: "you" | "opponent", row: "units" | "backrow"): void {
  const badge = screen.getByTestId(testid.zone(side, row, 1)).querySelector("[data-buried]");
  if (badge === null) throw new Error("the pile has no badge");
  fireEvent.click(badge);
}

afterEach(() => {
  // `globals: false` means @testing-library/react cannot register its own cleanup.
  cleanup();
  setViewport(1024, 768);
});

describe("Board", () => {
  it("renders the full board from a PlayerView", () => {
    // Once a bless-whatever snapshot; now the root contract and every region the animation table
    // reads, named one by one, so a dropped region fails here by name instead of by a diff.
    const view = fullBoardView();
    render(<Board view={view} />);

    const board = screen.getByTestId(testid.board);
    expect(board.getAttribute("data-viewer")).toBe("p1");
    expect(board.getAttribute("data-turn")).toBe("3");
    expect(board.getAttribute("data-phase")).toBe("main");
    expect(board.getAttribute("data-active")).toBe("you");

    for (const [side, player] of [
      ["you", "p1"],
      ["opponent", "p2"],
    ] as const) {
      const seat = board.querySelector(`.seat-${side}`);
      expect(seat?.getAttribute("data-player")).toBe(player);
      // Every region the animation table reads that the board renders: the backrow has none, its
      // zones are the elements (`zone-<side>-backrow-<lane>`, pinned below with the field).
      for (const region of ["hand", "library", "graveyard", "exile", "mana", "modifiers"] as const) {
        expect(screen.getByTestId(`${region}-${side}`), `${region}-${side}`).toBeInTheDocument();
      }
      expect(screen.getByTestId(testid.hero(side))).toBeInTheDocument();
      for (const lane of LANES) {
        for (const row of ["units", "backrow"] as const) {
          expect(screen.getByTestId(testid.zone(side, row, lane)), `${side} ${row} ${lane}`).toBeInTheDocument();
        }
      }
    }
  });

  it("#6894 the turn plate and the Black Hole count read in the reader's digits while data stays machine-raw", () => {
    const restore = writeArabicDigits();
    try {
      const { container } = render(
        <Board view={{ ...fullBoardView(), blackHole: { lane: 3, swallowed: 4, capacity: 10 } }} />,
      );
      expect(screen.getByTestId(testid.board)).toHaveAttribute("data-turn", "3");
      expect(container.querySelector(".turn-plate-number")).toHaveTextContent(`Turn ${arabicDigits(3)}`);
      expect(container.querySelector(`[data-testid="${testid.blackHoleCount}"]`)).toHaveTextContent(
        `${arabicDigits(4)}/${arabicDigits(10)}`,
      );
    } finally {
      restore();
    }
  });

  it("#6937 the mana title, pile labels and fatigue words write the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const view = fullBoardView();
      render(
        <Board
          view={{
            ...view,
            you: { ...view.you, libraryCount: 0, fatigueCount: 7 },
          }}
        />,
      );
      expect(screen.getByTestId("mana-you")).toHaveAttribute("title", `Mana ${arabicDigits(2)}/${arabicDigits(4)}`);
      expect(screen.getByTestId("mana-you")).toHaveAttribute("data-current", "2");
      expect(screen.getByTestId(testid.graveyard("you")).closest("[aria-label]")?.getAttribute("aria-label")).toContain(
        `${arabicDigits(2)} cards`,
      );
      expect(screen.getByTestId("graveyard-count-you")).toHaveTextContent(arabicDigits(2));
      expect(screen.getByTestId(noticeTestid.fatigue("you"))).toHaveTextContent(`Fatigue ${arabicDigits(7)}`);
      expect(document.body.innerHTML).toContain(`Fatigue ${arabicDigits(7)}`);
      expect(document.body.innerHTML).not.toContain("Fatigue 7");
    } finally {
      restore();
    }
  });

  it("shows the random-targets badge only when the view flags it", () => {
    const flagged = render(<Board view={{ ...fullBoardView(), randomTargets: true }} />);
    expect(screen.getByTestId("random-targets")).toHaveTextContent("Targets are random");
    expect(flagged.container.firstChild).toHaveAttribute("data-random-targets", "");
    flagged.unmount();

    render(<Board view={fullBoardView()} />);
    expect(screen.queryByTestId("random-targets")).toBeNull();
    expect(screen.getByTestId(testid.board)).not.toHaveAttribute("data-random-targets");
  });

  it("builds End turn into its rail and reflects existing legality without deciding a move", () => {
    const view = fullBoardView();
    const active = render(<Board view={view} highlight={highlightOf([testid.endTurn])} />);
    const endTurn = screen.getByTestId(testid.endTurn);
    expect(endTurn.closest(".turn-mechanism")?.getAttribute("data-turn-state")).toBe("waiting");
    expect(endTurn).not.toBeDisabled();

    active.rerender(<Board view={view} highlight={{ ...highlightOf([testid.endTurn, testid.hero("you")]), glow: new Set([testid.power]) }} />);
    expect(screen.getByTestId(testid.endTurn).getAttribute("data-turn-state")).toBe("ready");

    active.rerender(<Board view={{ ...view, active: view.opponent.player }} highlight={NO_HIGHLIGHT} />);
    expect(screen.getByTestId(testid.endTurn)).toHaveTextContent("Opponent's turn");
    expect(screen.getByTestId(testid.endTurn)).toBeDisabled();
  });

  it("R4734000 a finished view's End turn reads Game over, carries data-turn-state over and stays disabled", () => {
    const view = fullBoardView();
    const results: NonNullable<PlayerView["result"]>[] = [
      { winner: view.viewer, reason: "hero-death" },
      { winner: view.opponent.player, reason: "hero-death" },
      { winner: "draw", reason: "draw-accepted" },
    ];
    for (const result of results) {
      for (const active of [view.viewer, view.opponent.player]) {
        const board = render(<Board view={{ ...view, active, result }} highlight={NO_HIGHLIGHT} />);
        const endTurn = screen.getByTestId(testid.endTurn);
        const what = `${result.winner} won, ${active} active`;
        expect(endTurn, what).toHaveTextContent("Game over");
        expect(endTurn, what).not.toHaveTextContent("Opponent's turn");
        expect(endTurn.getAttribute("data-turn-state"), what).toBe("over");
        expect(endTurn.closest(".turn-mechanism")?.getAttribute("data-turn-state"), what).toBe("over");
        expect(endTurn, what).toBeDisabled();
        board.unmount();
      }
    }
  });

  it("R5770000 a mulligan view's End turn reads Mulligan, carries data-turn-state mulligan and stays disabled for either seat", () => {
    const view = { ...fullBoardView(), phase: "mulligan" as const };
    for (const active of [view.viewer, view.opponent.player]) {
      const board = render(<Board view={{ ...view, active }} highlight={NO_HIGHLIGHT} />);
      const endTurn = screen.getByTestId(testid.endTurn);
      const what = `${active} active`;
      expect(endTurn, what).toHaveTextContent("Mulligan");
      expect(endTurn, what).not.toHaveTextContent("Opponent's turn");
      expect(endTurn, what).not.toHaveTextContent("End turn");
      expect(endTurn.getAttribute("data-turn-state"), what).toBe("mulligan");
      expect(endTurn.closest(".turn-mechanism")?.getAttribute("data-turn-state"), what).toBe("mulligan");
      expect(endTurn, what).toBeDisabled();
      board.unmount();
    }
  });

  it("R5770000 the mulligan's turn plate takes neither seat's colours", () => {
    const view = { ...fullBoardView(), phase: "mulligan" as const };
    for (const active of [view.viewer, view.opponent.player]) {
      const board = render(<Board view={{ ...view, active }} highlight={NO_HIGHLIGHT} />);
      const plate = board.container.querySelector(".turn-plate");
      expect(plate?.getAttribute("data-side"), `${active} active`).toBe("mulligan");
      expect(plate, `${active} active`).toHaveTextContent("Mulligan");
      board.unmount();
    }
  });

  it("R5770000 a finished view still reads Game over in the mulligan phase", () => {
    const view = { ...fullBoardView(), phase: "mulligan" as const, result: { winner: "draw", reason: "draw-accepted" } as const };
    render(<Board view={view} highlight={NO_HIGHLIGHT} />);
    const endTurn = screen.getByTestId(testid.endTurn);
    expect(endTurn).toHaveTextContent("Game over");
    expect(endTurn.getAttribute("data-turn-state")).toBe("over");
  });

  it("R4734000 R5770000 Game over's and the mulligan's End turn are sunk as the opponent's turn is", () => {
    const buttonsCss = readSheet("src/buttons.css");
    const pair = '.board .control.control-end-turn[data-turn-state="enemy"], .board .control.control-end-turn[data-turn-state="over"], .board .control.control-end-turn[data-turn-state="mulligan"] {';
    expect(boardCss.replace(/\s+/g, " ")).toContain(pair);
    expect(buttonsCss.replace(/\s+/g, " ")).toContain(pair);
  });

  it("#5285 a board-wide card animation under a damage, slam or takeover tier leaves the animating card alone", () => {
    // jsdom does not resolve the cascade by specificity, so the sheet is read as text (as the End turn test above does).
    const css = boardCss.replace(/\/\*[\s\S]*?\*\//g, " ");
    const found: { family: string; selector: string; subject: string }[] = [];
    // A selector list split at its top-level commas: the ones inside `:not(...)` stay.
    const selectorsOf = (list: string): string[] => {
      const parts: string[] = [];
      let depth = 0;
      let from = 0;
      for (const [at, char] of [...list].entries()) {
        if (char === "(") depth += 1;
        else if (char === ")") depth -= 1;
        else if (char === "," && depth === 0) {
          parts.push(list.slice(from, at));
          from = at + 1;
        }
      }
      return [...parts, list.slice(from)];
    };
    for (const block of css.split("}")) {
      const [body = "", head = ""] = block.split("{").reverse(); // the innermost rule, inside any @media
      if (!/(?:^|[;\s])animation\s*:/.test(body)) continue; // the `animation` shorthand, not `animation-delay`
      for (const part of selectorsOf(head)) {
        const selector = part.trim().replace(/\s+/g, " ");
        const family = /\[data-(impact-tier|slam-tier|takeover)\b/.exec(selector)?.[1];
        const subject = selector.split(" ").at(-1) ?? "";
        const onBoardCards = /(?:^| )\.board /.test(selector) && /^(?:\.card|\[data-testid\^="card-"\])/.test(subject);
        if (family !== undefined && onBoardCards) found.push({ family, selector, subject });
      }
    }
    // The filter must not pass vacuously: all three families, and the impact (2), slam (4) and takeover (1) selectors.
    expect([...new Set(found.map((entry) => entry.family))].sort()).toEqual(["impact-tier", "slam-tier", "takeover"]);
    expect(found.length).toBeGreaterThanOrEqual(7);
    for (const entry of found) expect(entry.subject, entry.selector).toContain(":not([data-animating])");
  });

  it("#3219 a locked End turn is the real disabled, so it keeps the raised face main drew it with", () => {
    // End turn is a `button-primary`, whose disabled rule draws it unlit. A locked End turn
    // (nothing legal, as while an animation plays) carries `disabled` and not `aria-disabled`
    // alone, so main's gold rule, `:not(:disabled)`, never drew it either: it fell to the bare
    // `button` rule's raised face, which the disabled primary repeats. (jsdom weighs a selector list
    // by its heaviest selector, so its cascade cannot judge this; the attributes and the faces can.)
    const view = fullBoardView();
    const states = [
      { view, highlight: highlightOf([testid.endTurn]) },
      { view, highlight: { ...highlightOf([testid.endTurn, testid.hero("you")]), glow: new Set([testid.power]) } },
      { view, highlight: NO_HIGHLIGHT },
      { view: { ...view, active: view.opponent.player }, highlight: NO_HIGHLIGHT },
    ].map((props) => {
      const board = render(<Board {...props} />);
      const endTurn = screen.getByTestId(testid.endTurn);
      const seen = [
        endTurn.getAttribute("data-turn-state"),
        endTurn.classList.contains("button-primary") ? "primary" : "no role",
        endTurn.hasAttribute("disabled") ? "disabled" : "live",
        endTurn.getAttribute("aria-disabled") ?? "-",
      ].join(" ");
      board.unmount();
      return seen;
    });
    expect(states).toEqual(["waiting primary live -", "ready primary live -", "locked primary disabled true", "enemy primary disabled true"]);

    const buttons = readSheet("src/buttons.css").replace(/\/\*[\s\S]*?\*\//g, " ");
    const body = (selector: string): string => buttons.split(`\n${selector} {\n`)[1]?.split("}")[0] ?? "";
    const bare = body("button,\n.button-secondary");
    const unlit = body('.button-primary:is(:disabled, [aria-disabled="true"])');
    expect(bare).toContain("border: 1px solid var(--line-bright);");
    expect(bare).toContain("background: var(--bg-raised);");
    expect(unlit).toContain("border-color: var(--line-bright);");
    expect(unlit).toContain("background: var(--bg-raised);");
  });

  it("depresses the physical End turn mechanism only when it dispatches", () => {
    const view = fullBoardView();
    const onControl = vi.fn();
    render(<Board view={view} highlight={highlightOf([testid.endTurn])} onControl={onControl} />);

    fireEvent.click(screen.getByTestId(testid.endTurn));
    expect(onControl).toHaveBeenCalledWith("end-turn");
    expect(screen.getByTestId(testid.endTurn)).toHaveAttribute("data-pressed", "true");
    expect(boardCss).toContain("end-turn-turnover");
  });

  it("leaves every pointer gesture with a card or active interaction alone, while empty sand marks immediately", () => {
    const view = fullBoardView();
    const mounted = render(<Board view={view} />);
    const field = mounted.container.querySelector<HTMLElement>(".field");
    if (field === null) throw new Error("fixture must draw a field");
    Object.defineProperty(field, "getBoundingClientRect", {
      configurable: true,
      value: () => ({ left: 0, top: 0, width: 100, height: 100 }),
    });

    fireEvent.pointerDown(field, { clientX: 30, clientY: 40, pointerId: 1 });
    const firstTapMarks = field.querySelectorAll(".sand-mark").length;
    expect(firstTapMarks).toBeGreaterThanOrEqual(SAND_FEEL.baseGrains + 1);
    expect(field.querySelectorAll(".sand-mark--grain")).toHaveLength(firstTapMarks - 1);
    fireEvent.pointerDown(screen.getByTestId(testid.card(view.you.units[0]?.instanceId ?? "")), { clientX: 35, clientY: 45, pointerId: 2 });
    expect(field.querySelectorAll(".sand-mark")).toHaveLength(firstTapMarks);

    mounted.rerender(<Board view={view} sandDisabled />);
    fireEvent.pointerDown(field, { clientX: 40, clientY: 50, pointerId: 3 });
    expect(field.querySelectorAll(".sand-mark")).toHaveLength(firstTapMarks);
  });

  it("is given the fixture BUILD M5-T1 asks for: 10 units, 10 backrow cards and a stacked pile", () => {
    // The acceptance names the fixture's contents, so the fixture is asserted rather than trusted.
    // Both sides are counted, since "10 units" is the board's total.
    const view = fullBoardView();
    const units = [...view.you.units, ...view.opponent.units].filter((unit) => unit !== null);
    const backrow = [...view.you.backrow, ...view.opponent.backrow].filter((slot) => slot !== null);

    expect(units, "BUILD M5-T1: the fixture board holds 10 units").toHaveLength(10);
    expect(backrow, "BUILD M5-T1: the fixture board holds 10 backrow cards").toHaveLength(10);
    expect(units.filter((unit) => unit.buried > 0), "BUILD M5-T1: a stacked pile").not.toHaveLength(0);

    // And the board draws all twenty, so a fixture that grew a lane cannot pass while the board drops it.
    render(<Board view={view} />);
    const drawn = FIELD_SLOTS.flatMap((slot) =>
      LANES.map((lane) => screen.getByTestId(testid.zone(slot.side, slot.row, lane))),
    ).filter((zone) => zone.querySelector(".card, .card-back") !== null);
    expect(drawn).toHaveLength(20);
  });

  it("renders every zone of every lane, with no element wider than the viewport", () => {
    // jsdom has no layout engine, so this is structural: `document.body.scrollWidth` is always 0
    // there and asserting on it would be a fake pass. The real pixel check at 1280x720 and
    // 390x844 is the Cypress spec's job (BUILD M8).
    for (const [width, height] of [
      [1280, 720],
      [390, 844],
    ] as const) {
      setViewport(width, height);
      const { container, unmount } = render(<Board view={fullBoardView()} />);

      for (const lane of LANES) {
        expect(container.querySelector(`.lane[data-lane="${lane}"]`)).not.toBeNull();
        for (const slot of FIELD_SLOTS) {
          const zone = container.querySelector(`[data-testid="${testid.zone(slot.side, slot.row, lane)}"]`);
          expect(zone).not.toBeNull();
          expect(zone?.getAttribute("data-lane")).toBe(String(lane));
        }
      }

      for (const element of container.querySelectorAll<HTMLElement>("*")) {
        for (const property of ["width", "minWidth"] as const) {
          for (const value of [element.style[property], window.getComputedStyle(element)[property]]) {
            const px = /^([\d.]+)px$/.exec(value ?? "");
            if (px === null) continue;
            expect(Number(px[1])).toBeLessThanOrEqual(width);
          }
        }
      }

      unmount();
    }

    expect(boardCss).toContain("grid-template-columns: repeat(5, minmax(0, 1fr))");
    const declared = [...boardCss.matchAll(/(?:^|[\s;{])(?:min-)?width:\s*([\d.]+)px/g)].map((match) => Number(match[1]));
    expect(declared.length).toBeGreaterThan(0);
    expect(Math.max(...declared)).toBeLessThanOrEqual(390);
  });

  it("shows the opponent's hand as a count of backs with no card identity (SPEC §10.8)", () => {
    const view = fullBoardView();
    const { count } = view.opponent.hand as { count: number };
    render(<Board view={view} />);

    const hand = screen.getByTestId("hand-opponent");
    const backs = hand.querySelectorAll(".card-back");
    expect(backs).toHaveLength(count);
    expect(screen.getByTestId("hand-count-opponent")).toHaveTextContent(String(count));

    for (const back of backs) {
      expect(back.textContent).toBe("");
      expect(back.getAttribute("data-def-id")).toBeNull();
      expect(back.getAttribute("data-testid")).toBeNull();
    }
    expect(hand.querySelectorAll('[data-testid^="hand-card-"]')).toHaveLength(0);
    expect(hand.querySelectorAll(".card-name")).toHaveLength(0);

    // The viewer's own hand is the other half of the union: full cards with their own testids.
    const yours = screen.getByTestId("hand-you");
    expect(yours.querySelectorAll('[data-testid^="hand-card-"]')).toHaveLength(4);
  });

  it("renders a face-down trap with no def id and no name in its subtree (R33)", () => {
    const view = fullBoardView();
    expect(view.opponent.backrow[0]).toEqual({ faceDown: true });
    render(<Board view={view} />);

    const zone = screen.getByTestId(testid.zone("opponent", "backrow", 1));
    expect(zone.querySelector(".card-back")).not.toBeNull();
    expect(zone.querySelectorAll("[data-def-id]")).toHaveLength(0);
    expect(zone.querySelectorAll(".card-name")).toHaveLength(0);
    expect(zone.querySelectorAll('[data-testid^="card-"]')).toHaveLength(0);
    expect(zone.textContent).toBe("");
    expect(zone.innerHTML).not.toMatch(/core-\d+/);
  });

  it("shows a Stack pile's buried count and no card for the buried cards (§3.2)", () => {
    const view = fullBoardView();
    const pile = view.you.units[3];
    expect(pile?.buried).toBe(3);
    render(<Board view={view} />);

    const zone = screen.getByTestId(testid.zone("you", "units", 4));
    const badge = zone.querySelector('[data-buried="3"]');
    expect(badge).not.toBeNull();
    expect(badge).toHaveTextContent("3");
    // The cards beneath are out of play, so exactly one card is drawn for the pile.
    expect(zone.querySelectorAll(".card")).toHaveLength(1);
  });

  it("R10178000 a unit pile opens to its three faces on either side, and hovering one beneath previews that card, not the top", () => {
    vi.useFakeTimers();
    try {
      const pile = (owner: "p1" | "p2"): UnitView =>
        unit(owner, {
          defId: "core-034",
          buried: 2,
          beneath: [beneathUnit(owner, { defId: "core-008", attack: 9, health: 1, maxHealth: 7 }), beneathUnit(owner, { defId: "core-013" })],
        });
      const row = (owner: "p1" | "p2") => ({ units: [pile(owner), null, null, null, null] });
      const view = baseView({ you: emptySide("p1", row("p1")), opponent: emptySide("p2", row("p2")) });
      render(withCatalog(<Board view={view} />));
      const hover = (element: Element): void => {
        fireEvent.pointerEnter(element, { pointerType: "mouse" });
        act(() => vi.advanceTimersByTime(HOVER_DELAY_MS));
      };
      for (const side of ["you", "opponent"] as const) {
        openPile(side, "units");
        expect(wheelNames()).toEqual(["core-034", "core-008", "core-013"].map(nameOf));
        // The pointer is on the dialog, not on the board's card the dialog opened from.
        hover(forwardCard());
        expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
        for (const defId of ["core-008", "core-013"]) {
          fireEvent.click(screen.getByTestId(wheelTestid.next));
          hover(forwardCard());
          expect(within(screen.getByTestId(INSPECT_HOVER)).getAllByText(nameOf(defId)).length).toBeGreaterThan(0);
          expect(within(screen.getByTestId(INSPECT_HOVER)).queryByText(nameOf("core-034"))).toBeNull();
        }
        // The state it lies in, not its printed face: 9 attack, 1 health left.
        fireEvent.click(screen.getByTestId(wheelTestid.prev));
        expect(forwardCard().querySelector(".cf-atk")).toHaveAttribute("data-face-attack", "9");
        expect(forwardCard().querySelector(".cf-hp")).toHaveAttribute("data-face-health", "1");
        fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
      }
    } finally {
      vi.useRealTimers();
    }
  });

  it("R10178000 a face-down top opens to the face-up card under it", () => {
    const backrow: BackrowView[] = [
      { faceDown: true, cost: 2, buried: 2, beneath: [faceUpBackrow("p2", { defId: "core-073" }), { faceDown: true }] },
      null,
      null,
      null,
      null,
    ];
    render(withCatalog(<Board view={baseView({ opponent: emptySide("p2", { backrow }) })} />));
    openPile("opponent", "backrow");
    expect(wheelNames()).toEqual(["Unknown card", nameOf("core-073"), "Unknown card"]);
    expect(forwardCard()).toHaveAttribute("data-face", "back");
  });

  it("draws DEF rotation, radiant glow, counters and every keyword icon", () => {
    const view = fullBoardView();
    render(<Board view={view} />);

    const def = view.you.units[2];
    expect(def?.position).toBe("DEF");
    const defCard = screen.getByTestId(testid.card(def?.instanceId ?? ""));
    expect(defCard.getAttribute("style")).toContain("rotate(90deg)");
    expect(defCard.getAttribute("data-position")).toBe("DEF");

    const atk = view.you.units[0];
    expect(screen.getByTestId(testid.card(atk?.instanceId ?? "")).getAttribute("style")).toBeNull();

    const radiant = view.you.units[1];
    expect(radiant?.radiant).toBe(true);
    const radiantCard = screen.getByTestId(testid.card(radiant?.instanceId ?? ""));
    expect(radiantCard.className.split(/\s+/)).toContain("radiant");

    expect(radiantCard.querySelector('[data-counter="plague"]')).toHaveTextContent("2");
    expect(radiantCard.querySelector('[data-counter="grade"]')).toHaveTextContent("3");

    // Every keyword in the union is on that unit in the fixture, so every one has an icon.
    for (const kind of KEYWORD_KINDS) {
      const icon = radiantCard.querySelector(`[data-keyword="${kind}"]`);
      expect(icon, `missing keyword icon for ${kind}`).not.toBeNull();
    }
    expect(radiantCard.querySelector('[data-keyword="Armor"]')).toHaveTextContent("2");
    expect(radiantCard.querySelector('[data-keyword="Lucky"]')).toHaveTextContent("3");
    expect(radiantCard.querySelector(".shield-icon")).not.toBeNull();

    // A grade counter on a face-up backrow card comes off `BackrowView.counters`.
    const trap = view.you.backrow[1];
    if (trap === undefined || trap === null || trap.faceDown) throw new Error("fixture: you.backrow[1] is a face-up card");
    const trapCard = screen.getByTestId(testid.card(trap.instanceId));
    expect(trapCard.querySelector('[data-counter="grade"]')).toHaveTextContent("2");
  });

  it("fires onClick only for a legal target, and never computes legality itself", () => {
    const view = fullBoardView();
    const legalUnit = view.you.units[0];
    const illegalUnit = view.you.units[1];
    const onClick = vi.fn<(target: ClickTarget) => void>();

    render(<Board view={view} highlight={highlightOf([testid.card(legalUnit?.instanceId ?? "")])} onClick={onClick} />);

    const illegal = screen.getByTestId(testid.card(illegalUnit?.instanceId ?? ""));
    expect(illegal.getAttribute("data-legal")).toBe("false");
    expect(illegal.getAttribute("aria-disabled")).toBe("true");
    fireEvent.click(illegal);
    fireEvent.click(screen.getByTestId(testid.zone("you", "units", 5)));
    fireEvent.click(screen.getByTestId(testid.hero("opponent")));
    expect(onClick).not.toHaveBeenCalled();

    const legal = screen.getByTestId(testid.card(legalUnit?.instanceId ?? ""));
    expect(legal.getAttribute("data-legal")).toBe("true");
    fireEvent.click(legal);
    expect(onClick).toHaveBeenCalledTimes(1);
    expect(onClick).toHaveBeenCalledWith({ on: "unit", instanceId: legalUnit?.instanceId, side: "you", lane: 1 });
  });

  it("greys everything out with no highlight, and marks the selected element", () => {
    const view = fullBoardView();
    const { container, unmount } = render(<Board view={view} highlight={NO_HIGHLIGHT} />);
    expect(container.querySelectorAll('[data-legal="true"]')).toHaveLength(0);
    expect(container.querySelectorAll('[data-legal="false"]').length).toBeGreaterThan(0);
    unmount();

    const id = testid.card(view.you.units[0]?.instanceId ?? "");
    render(<Board view={view} highlight={highlightOf([id], [id])} />);
    expect(screen.getByTestId(id).getAttribute("data-selected")).toBe("true");
  });

  it("marks locked zones with data-locked (BUILD M5-T4 `locked`)", () => {
    const view = fullBoardView();
    const { container } = render(<Board view={view} />);

    expect(screen.getByTestId(testid.zone("you", "backrow", 3)).getAttribute("data-locked")).toBe("true");
    expect(screen.getByTestId(testid.zone("opponent", "units", 2)).getAttribute("data-locked")).toBe("true");
    expect(container.querySelectorAll('[data-locked="true"]')).toHaveLength(2);
    expect(screen.getByTestId(testid.zone("you", "backrow", 1)).getAttribute("data-locked")).toBeNull();
  });

  it("renders the seats, piles, crystals, controls and log the animation table reads", () => {
    const view = fullBoardView();
    render(<Board view={view} highlight={highlightOf([testid.endTurn, testid.power])} />);

    expect(screen.getByTestId(testid.hero("you"))).toHaveTextContent("21");
    expect(screen.getByTestId(testid.hero("opponent"))).toHaveTextContent("30");
    expect(screen.getByTestId("library-count-you")).toHaveTextContent("12");
    expect(screen.getByTestId("graveyard-count-you")).toHaveTextContent("2");
    expect(screen.getByTestId("exile-count-you")).toHaveTextContent("1");
    expect(screen.getByTestId("library-count-opponent")).toHaveTextContent("9");

    // `manaChanged`: "crystal count equals mana".
    const mana = screen.getByTestId("mana-you");
    expect(mana.querySelectorAll(".mana-crystal")).toHaveLength(view.you.mana.max);
    expect(mana.querySelectorAll('.mana-crystal[data-filled="true"]')).toHaveLength(view.you.mana.current);

    // The hero power button is the one `power` testid; `turnEnded` wants end-turn disable-able.
    expect(screen.getByTestId(testid.power)).toBeEnabled();
    expect(screen.getByTestId(testid.endTurn)).toBeEnabled();
    expect(screen.getByTestId(testid.offerDraw)).toBeDisabled();
    expect(screen.getByTestId(testid.concede)).toBeDisabled();
    expect(screen.getByTestId(testid.log)).toBeInTheDocument();
  });

  // BUILD M5-T4 `modifierChanged`: "badge list equals the view's modifiers" (R169).
  it("draws one modifier badge per view modifier, on both seats, and none of its own", () => {
    const view = fullBoardView();
    render(<Board view={view} />);

    for (const [side, modifiers] of [
      ["you", view.you.modifiers],
      ["opponent", view.opponent.modifiers],
    ] as const) {
      const list = screen.getByTestId(`modifiers-${side}`);
      const badges = [...list.querySelectorAll(".modifier-badge")];

      expect(badges.map((badge) => badge.getAttribute("data-modifier-id"))).toEqual(
        modifiers.map((modifier) => modifier.id),
      );
      expect(badges.map((badge) => badge.textContent)).toEqual(modifiers.map((modifier) => modifier.label));
    }

    // Both seats: §10.8 gives a player no privacy over their own badges, and the opponent's list is
    // the one an animation on `modifiers-opponent` needs to land on.
    expect(screen.getByTestId("modifiers-you").querySelectorAll(".modifier-badge")).toHaveLength(2);
    expect(screen.getByTestId("modifiers-opponent").querySelectorAll(".modifier-badge")).toHaveLength(1);
  });

  it("keeps the modifier list in the DOM when it is empty, so the fade has something to play on", () => {
    // `modifierChanged { added: false }` animates after the badge is gone, so the container is not
    // conditional on the list being non-empty.
    const view = fullBoardView();
    const emptied = { ...view, you: { ...view.you, modifiers: [] } };
    const animating = new Map([["modifiers-you", "modifierChanged" as const]]);

    render(<Board view={emptied} animating={animating} />);

    const list = screen.getByTestId("modifiers-you");
    expect(list).toBeInTheDocument();
    expect(list.querySelectorAll(".modifier-badge")).toHaveLength(0);
    expect(list.getAttribute("data-animating")).toBe("modifierChanged");
  });

  it("sets data-animating and takes the pop text from the matching event", () => {
    const view = fullBoardView();
    const target = view.you.units[0];
    const withDamage = withEvents(view, [
      { type: "damage", sourceId: null, targetId: target?.instanceId ?? "", amount: 3, combat: true },
      { type: "healthLost", player: view.you.player, amount: 5 },
    ]);
    const cardId = testid.card(target?.instanceId ?? "");
    const animating = new Map([
      [cardId, "damage" as const],
      [testid.hero("you"), "healthLost" as const],
    ]);

    render(<Board view={withDamage} animating={animating} />);

    const card = screen.getByTestId(cardId);
    expect(card.getAttribute("data-animating")).toBe("damage");
    expect(card.querySelector(".damage-pop")).toHaveTextContent("3");

    const hero = screen.getByTestId(testid.hero("you"));
    expect(hero.getAttribute("data-animating")).toBe("healthLost");
    expect(hero.querySelector(".loss-pop")).toHaveTextContent("5");

    expect(screen.getByTestId(testid.hero("opponent")).querySelector(".loss-pop")).toBeNull();
  });

  it("R961 each seat's Jade Counter shows beside its hero above 0, nothing before", () => {
    const plain = fullBoardView();
    render(<Board view={plain} />);
    expect(document.querySelectorAll(".hero-jade")).toHaveLength(0);
    cleanup();

    const jaded = {
      ...plain,
      you: { ...plain.you, jade: 5 },
      opponent: { ...plain.opponent, jade: 2 },
    };
    render(<Board view={jaded} />);
    const badges = [...document.querySelectorAll(".hero-jade")];
    expect(badges.map((badge) => badge.getAttribute("data-jade")).sort()).toEqual(["2", "5"]);
    for (const badge of badges) expect(badge.getAttribute("title")).toBe("Jade Counter");
  });

  it("enemyLabel names the opponent hero's seat, and the viewer's stays You", () => {
    render(<Board view={fullBoardView()} enemyLabel="AI · Easy" />);
    expect(screen.getByTestId(testid.hero("opponent")).querySelector(".hero-seat")).toHaveTextContent("AI · Easy");
    expect(screen.getByTestId(testid.hero("you")).querySelector(".hero-seat")).toHaveTextContent("You");
    cleanup();

    render(<Board view={fullBoardView()} />);
    expect(screen.getByTestId(testid.hero("opponent")).querySelector(".hero-seat")).toHaveTextContent("Opponent");
  });

  it("R7329000 controlExtras are rows of the match menu, beside Concede, on a desktop as on a phone", () => {
    for (const phoneLayout of [false, true]) {
      const restore = stubPhoneBar(phoneLayout);
      try {
        render(
          <Board
            view={fullBoardView()}
            controlExtras={
              <button type="button" className="control control-practice-new" data-testid="practice-new-game">
                New game
              </button>
            }
          />,
        );
        const where = phoneLayout ? "phone" : "desktop";
        // The menu is mounted but closed, so its rows are hidden with it.
        expect(screen.getByTestId(testid.matchMenuPanel), where).toHaveAttribute("hidden");
        const extra = screen.getByTestId("practice-new-game");
        expect(extra.closest('[data-testid="match-menu-panel"]'), where).not.toBeNull();
        expect(screen.getByTestId(testid.concede).closest('[data-testid="match-menu-panel"]'), where).not.toBeNull();

        fireEvent.click(screen.getByTestId(testid.matchMenu));
        expect(screen.getByTestId(testid.matchMenuPanel), where).not.toHaveAttribute("hidden");
        expect(screen.getByTestId("practice-new-game"), where).toBeInTheDocument();
        cleanup();
      } finally {
        restore();
      }
    }
  });

  it("R36 a blocked Offer draw is a row of the match menu at phone width: the dot points at it and a tap on it reads the turns left", () => {
    const restore = stubPhoneBar(true);
    try {
      const blocked: PlayerView = { ...fullBoardView(), drawOfferBlockedTurns: 2 };
      const onControl = vi.fn();
      render(<Board view={blocked} onControl={onControl} />);
      // The dot is on ⋯, whose menu holds the row; the row keeps its short label and its hover title.
      const toggle = screen.getByTestId(testid.matchMenu);
      expect(toggle).toHaveAttribute("data-dot", "true");
      fireEvent.click(toggle);
      const row = screen.getByTestId(testid.offerDraw);
      expect(row.closest('[data-testid="match-menu-panel"]')).not.toBeNull();
      expect(row).toHaveTextContent("Draw blocked (2)");
      expect(row).toHaveAttribute("title", "Offer draw blocked (2 of your turns left)");

      // No hover: a tap on the row's wrapper reads the same words, and nothing is sent or armed.
      fireEvent.click(screen.getByTestId("offer-draw-tap"));
      expect(screen.getByTestId("badge-bubble")).toHaveTextContent("2 of your turns left");
      expect(screen.getByTestId(testid.matchMenuPanel)).not.toHaveAttribute("hidden");
      fireEvent.click(row);
      expect(onControl).not.toHaveBeenCalled();
    } finally {
      restore();
    }
  });

  it("R36 with no block the Offer draw row has no dot, no wrapper and no bubble", () => {
    render(<Board view={fullBoardView()} />);
    expect(screen.getByTestId(testid.matchMenu)).not.toHaveAttribute("data-dot");
    expect(screen.queryByTestId("offer-draw-tap")).toBeNull();
  });

  it("R36 board.css lets a touch screen's press through the dead Offer draw button to its wrapper, and only there", () => {
    expect(boardCss).toMatch(/@media \(pointer: coarse\), \(hover: none\) \{\s*\.control-tap > \.control:disabled \{\s*pointer-events: none;/);
  });

  it("R1840000 R1840005 R2250000 both seats' Credits show as a badge on their hero, and nothing without them; no Resource tray is drawn", () => {
    const plain = fullBoardView();
    render(<Board view={plain} />);
    for (const side of ["you", "opponent"]) {
      expect(screen.queryByTestId(`market-credits-${side}`)).toBeNull();
    }
    cleanup();

    const stocked: PlayerView = {
      ...plain,
      you: { ...plain.you, marketCredits: 7 },
      opponent: { ...plain.opponent, marketCredits: 2 },
    };
    render(<Board view={stocked} />);
    // Credits are public on both seats.
    expect(screen.getByTestId("market-credits-you").getAttribute("data-credits")).toBe("7");
    expect(screen.getByTestId("market-credits-opponent").getAttribute("data-credits")).toBe("2");
    expect(screen.getByTestId("market-credits-you").getAttribute("title")).toBe("Credits");
    // R1840005: the count is a badge in the hero's row, as the Jade Counter is, not a strip by the hand.
    for (const side of ["you", "opponent"] as const) {
      const badge = screen.getByTestId(`market-credits-${side}`);
      expect(badge.classList.contains("hero-credits")).toBe(true);
      expect(screen.getByTestId(testid.hero(side)).contains(badge)).toBe(true);
    }
    // #2877's hero tray (`tray-<side>`, `tray-more-<side>`, `tray-list-<side>`) reuses the
    // prefix; the Resource tray's names were `tray-card-*` and `tray-count-*`, which stay gone.
    expect(document.querySelector("[data-testid^='tray-card-'], [data-testid^='tray-count-']")).toBeNull();
  });

  it("writes the log from view.events without naming a drawn card", () => {
    const view = fullBoardView();
    const logged = withEvents(view, [
      { type: "turnStarted", player: view.you.player, turn: 3 },
      { type: "drawn", player: view.opponent.player, instanceId: "x1", defId: "core-042" },
      { type: "positionSwitched", instanceId: view.you.units[2]?.instanceId ?? "", position: "DEF" },
    ]);
    render(<Board view={logged} />);

    const log = screen.getByTestId(testid.log);
    expect(log.querySelectorAll(".log-line")).toHaveLength(3);
    expect(log).toHaveTextContent("Turn 3: You");
    expect(log).toHaveTextContent("Opponent drew a card");
    expect(log.innerHTML).not.toContain("core-042");
  });

  it("R1224 the tray locks the instalment's crystals and lists what is owed", () => {
    const view = fullBoardView();
    render(
      <Board
        view={{
          ...view,
          you: {
            ...view.you,
            mana: { current: 3, max: 4 },
            credit: { available: 3, owed: [1, 1, 1], locked: 1, used: true },
          },
        }}
      />,
    );

    // Four crystals, three filled; the top one (index 3 ≥ current and ≥ 4 − 1) is locked.
    const tray = screen.getByTestId("mana-you");
    expect(tray.querySelectorAll(".mana-crystal")).toHaveLength(4);
    expect(tray.querySelectorAll('.mana-crystal[data-locked="true"]')).toHaveLength(1);
    expect(tray.querySelectorAll('.mana-crystal[data-locked="true"][data-filled="false"]')).toHaveLength(1);

    const chip = screen.getByTestId("credit-you");
    expect(chip).toHaveTextContent("+3 credit");
    expect(chip).toHaveTextContent("owed 1·1·1");
    expect(chip).toHaveAttribute("data-used", "true");
  });

  it("R1224 the locked tray names its instalment count", () => {
    const view = fullBoardView();
    render(
      <Board
        view={{
          ...view,
          you: {
            ...view.you,
            mana: { current: 3, max: 4 },
            credit: { available: 3, owed: [1, 1, 1], locked: 1, used: true },
          },
        }}
      />,
    );

    // The crystals render as today; the title names the lock beside the base.
    const tray = screen.getByTestId("mana-you");
    expect(tray.querySelectorAll(".mana-crystal")).toHaveLength(4);
    expect(tray.querySelectorAll('.mana-crystal[data-locked="true"]')).toHaveLength(1);
    expect(tray).toHaveAttribute("title", "Mana 3/4; 1 locked");
  });

  it("R5389000 the hindered tray names its hindered count", () => {
    const view = fullBoardView();
    render(
      <Board
        view={{
          ...view,
          you: {
            ...view.you,
            modifiers: [...view.you.modifiers, { id: "nextTurnMana", label: "Next refresh −2 mana" }],
          },
        }}
      />,
    );

    // The crystals render as today; the title names the hinder beside the base.
    const tray = screen.getByTestId("mana-you");
    expect(tray.querySelectorAll(".mana-crystal")).toHaveLength(4);
    expect(tray).toHaveAttribute("title", "Mana 2/4; 2 hindered");
  });

  it("#10171 the tray prints its locked and hindered counts in the title's words", () => {
    const lockedView = fullBoardView();
    const lockedRender = render(
      <Board
        view={{
          ...lockedView,
          you: {
            ...lockedView.you,
            mana: { current: 3, max: 4 },
            credit: { available: 3, owed: [1, 1, 1], locked: 1, used: true },
          },
        }}
      />,
    );
    const lockedTray = screen.getByTestId("mana-you");
    expect(lockedTray).toHaveAttribute("title", "Mana 3/4; 1 locked");
    expect(lockedTray.querySelector(".mana-marks")).toHaveTextContent("1 locked");
    lockedRender.unmount();

    const hinderedView = fullBoardView();
    const hinderedRender = render(
      <Board
        view={{
          ...hinderedView,
          you: {
            ...hinderedView.you,
            modifiers: [...hinderedView.you.modifiers, { id: "nextTurnMana", label: "Next refresh −2 mana" }],
          },
        }}
      />,
    );
    const hinderedTray = screen.getByTestId("mana-you");
    expect(hinderedTray).toHaveAttribute("title", "Mana 2/4; 2 hindered");
    expect(hinderedTray.querySelector(".mana-marks")).toHaveTextContent("2 hindered");
    hinderedRender.unmount();

    const both = fullBoardView();
    render(
      <Board
        view={{
          ...both,
          you: {
            ...both.you,
            mana: { current: 3, max: 4 },
            credit: { available: 3, owed: [1, 1, 1], locked: 1, used: true },
            modifiers: [...both.you.modifiers, { id: "nextTurnMana", label: "Next refresh −2 mana" }],
          },
        }}
      />,
    );
    const tray = screen.getByTestId("mana-you");
    expect(tray.querySelector(".mana-marks")).toHaveTextContent("1 locked; 2 hindered");
    expect(tray).toHaveAttribute("title", "Mana 3/4; 1 locked; 2 hindered");
  });

  it("#10171 the printed counts write the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const view = fullBoardView();
      render(
        <Board
          view={{
            ...view,
            you: {
              ...view.you,
              mana: { current: 3, max: 4 },
              credit: { available: 3, owed: [2, 1], locked: 1, used: true },
              modifiers: [...view.you.modifiers, { id: "nextTurnMana", label: "Next refresh −2 mana" }],
            },
          }}
        />,
      );
      const tray = screen.getByTestId("mana-you");
      expect(tray.querySelector(".mana-marks")).toHaveTextContent(
        `${arabicDigits(1)} locked; ${arabicDigits(2)} hindered`,
      );
      expect(tray).toHaveAttribute(
        "title",
        `Mana ${arabicDigits(3)}/${arabicDigits(4)}; ${arabicDigits(1)} locked; ${arabicDigits(2)} hindered`,
      );
    } finally {
      restore();
    }
  });

  it("#10171 a tray with nothing locked or hindered prints its mana alone", () => {
    render(<Board view={fullBoardView()} />);
    const tray = screen.getByTestId("mana-you");
    expect(tray.querySelector(".mana-marks")).toBeNull();
    expect(tray.textContent).toBe("2/4");
  });

  it("#10171 infinite mana prints no counts", () => {
    const view = fullBoardView();
    render(
      <Board
        view={{
          ...view,
          you: {
            ...view.you,
            infiniteMana: true,
            mana: { current: 3, max: 4 },
            credit: { locked: 1 },
            modifiers: [...view.you.modifiers, { id: "nextTurnMana", label: "Next refresh −2 mana" }],
          },
        }}
      />,
    );
    const tray = screen.getByTestId("mana-you");
    expect(tray.querySelector(".mana-text")).toHaveTextContent("∞");
    expect(tray.querySelector(".mana-marks")).toBeNull();
    expect(tray).toHaveAttribute("title", "Mana: infinite");
  });

  it("#6937 the mana text and the credit chip write the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const view = fullBoardView();
      render(
        <Board
          view={{
            ...view,
            you: { ...view.you, mana: { current: 3, max: 4 }, credit: { available: 3, owed: [2, 1], locked: 1, used: true } },
          }}
        />,
      );
      expect(screen.getByTestId("mana-you").querySelector(".mana-text")).toHaveTextContent(`${arabicDigits(3)}/${arabicDigits(4)}`);
      expect(screen.getByTestId("mana-you")).toHaveAttribute("data-current", "3");
      const chip = screen.getByTestId("credit-you");
      expect(chip).toHaveTextContent(`+${arabicDigits(3)} credit`);
      expect(chip).toHaveTextContent(`owed ${arabicDigits(2)}·${arabicDigits(1)}`);
      expect(chip).toHaveAttribute("data-available", "3");
    } finally {
      restore();
    }
  });

  it("R1225 the credit chip says whether the line was used", () => {
    const view = fullBoardView();
    const { rerender } = render(
      <Board view={{ ...view, you: { ...view.you, credit: { available: 4, owed: [], used: false } } }} />,
    );
    expect(screen.getByTestId("credit-you")).toHaveAttribute("data-used", "false");
    expect(screen.getByTestId("credit-you")).toHaveTextContent("unused");

    rerender(
      <Board view={{ ...view, you: { ...view.you, credit: { available: 4, owed: [], used: true } } }} />,
    );
    expect(screen.getByTestId("credit-you")).toHaveAttribute("data-used", "true");
    expect(screen.getByTestId("credit-you")).not.toHaveTextContent("unused");

    // The Radiant face has no use-it-or-lose-it: no `used`, and the chip says nothing about it.
    rerender(<Board view={{ ...view, you: { ...view.you, credit: { available: 4, owed: [] } } }} />);
    expect(screen.getByTestId("credit-you")).toHaveAttribute("data-used", "none");
    expect(screen.getByTestId("credit-you")).not.toHaveTextContent("used");
  });
});

// The sorted testids of every element the board marks `data-counted` (#991).
function countedIn(container: HTMLElement): string[] {
  return Array.from(container.querySelectorAll('[data-counted="true"]'))
    .map((element) => element.getAttribute("data-testid") ?? "")
    .sort();
}

function withHandPreview(view: PlayerView, preview: PreviewValue[] | undefined): { view: PlayerView; handId: string } {
  const hand = view.you.hand;
  if (!Array.isArray(hand)) throw new Error("the fixture's own hand is cards");
  const [first, ...rest] = hand;
  if (first === undefined) throw new Error("the fixture's own hand has a card");
  return { view: { ...view, you: { ...view.you, hand: [{ ...first, preview }, ...rest] } }, handId: first.instanceId };
}

function twoUnits(view: PlayerView): [string, string] {
  const theirs = view.opponent.units[0]?.instanceId;
  const yours = view.you.units[1]?.instanceId;
  if (theirs === undefined || yours === undefined) throw new Error("the fixture's units are there");
  return [theirs, yours];
}

describe("the cards a hand card's preview counts (#991)", () => {
  it("#991 rings exactly the two units the hovered hand card's preview names, and nothing once the pointer leaves", () => {
    const [a, b] = twoUnits(fullBoardView());
    const { view, handId } = withHandPreview(fullBoardView(), [{ label: "all permanents", value: 2, ids: [a, b] }]);
    const { container } = render(<Board view={view} />);
    expect(countedIn(container)).toEqual([]);

    const handCard = screen.getByTestId(testid.handCard(handId));
    fireEvent.pointerEnter(handCard, { pointerType: "mouse" });
    expect(countedIn(container)).toEqual([testid.card(a), testid.card(b)].sort());

    fireEvent.pointerLeave(handCard, { pointerType: "mouse" });
    expect(countedIn(container)).toEqual([]);
  });

  it("#991 rings them while the hand card is selected, with no pointer on it", () => {
    const [a, b] = twoUnits(fullBoardView());
    const { view, handId } = withHandPreview(fullBoardView(), [{ label: "all permanents", value: 2, ids: [a, b] }]);
    const { container } = render(
      <Board view={view} highlight={highlightOf([testid.handCard(handId)], [testid.handCard(handId)])} />,
    );
    expect(countedIn(container)).toEqual([testid.card(a), testid.card(b)].sort());
  });

  it("#991 rings nothing when the preview's ids are absent or empty", () => {
    const previews: PreviewValue[][] = [
      [{ label: "cards in your exile", value: 3 }],
      [{ label: "only your opponent's", value: 0, ids: [] }],
    ];
    for (const preview of previews) {
      const { view, handId } = withHandPreview(fullBoardView(), preview);
      const selected = testid.handCard(handId);
      const { container, unmount } = render(<Board view={view} highlight={highlightOf([selected], [selected])} />);
      fireEvent.pointerEnter(screen.getByTestId(selected), { pointerType: "mouse" });
      expect(countedIn(container)).toEqual([]);
      unmount();
    }
  });

  it("#991 never rings a card the viewer cannot read", () => {
    const [a] = twoUnits(fullBoardView());
    const { view, handId } = withHandPreview(fullBoardView(), [
      { label: "all permanents", value: 2, ids: [a, "hidden-trap"] },
    ]);
    const { container } = render(<Board view={view} />);
    fireEvent.pointerEnter(screen.getByTestId(testid.handCard(handId)), { pointerType: "mouse" });

    expect(countedIn(container)).toEqual([testid.card(a)]);
    expect(container.querySelectorAll('[data-face-down="true"][data-counted]')).toHaveLength(0);
    expect(screen.queryByTestId(testid.card("hidden-trap"))).toBeNull();
  });
});

describe("B23 a route's slot beside each hero (heroAside, #2706)", () => {
  it("B23 heroAside draws `own` right after the viewer's hero and `enemy` beside the opponent's", () => {
    const { container } = render(
      <Board
        view={fullBoardView()}
        heroAside={{
          own: <span data-testid="aside-own">own</span>,
          enemy: <span data-testid="aside-enemy">enemy</span>,
        }}
      />,
    );
    const own = screen.getByTestId("aside-own").closest(".hero-aside");
    expect(own?.parentElement).toBe(container.querySelector(".seat-you"));
    expect(own?.previousElementSibling).toBe(screen.getByTestId(testid.hero("you")));
    expect(own).toHaveAttribute("data-side", "you");
    const enemy = screen.getByTestId("aside-enemy").closest(".hero-aside");
    expect(enemy?.parentElement).toBe(container.querySelector(".seat-opponent"));
    expect(enemy?.previousElementSibling).toBe(screen.getByTestId(testid.hero("opponent")));
    // A click in the aside is the route's: the board reports nothing.
    const onClick = vi.fn();
    const { unmount } = render(<Board view={fullBoardView()} onClick={onClick} heroAside={{ own: <button type="button">relics</button> }} />);
    fireEvent.click(screen.getByRole("button", { name: "relics" }));
    expect(onClick).not.toHaveBeenCalled();
    unmount();
  });

  it("B23 without heroAside, or with a side left out, no aside is drawn there", () => {
    const { container, rerender } = render(<Board view={fullBoardView()} />);
    expect(container.querySelector(".hero-aside")).toBeNull();
    rerender(<Board view={fullBoardView()} heroAside={{ enemy: <span>enemy</span> }} />);
    expect(container.querySelectorAll(".hero-aside")).toHaveLength(1);
    expect(container.querySelector(".seat-you .hero-aside")).toBeNull();
  });

  it("B23 on a desktop seat the aside stands right of the hero, in the plate's one row", () => {
    expect(boardCss).toMatch(/\.seat > \.hero-aside \{\s*grid-column: 3;\s*grid-row: 1;\s*justify-self: start;\s*\}/);
  });
});
