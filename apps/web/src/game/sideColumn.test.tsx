// R7329000, R7329001 (#7329): the board's side column: the turn plate, End turn, one row of icon buttons, and
// nothing that ends the game beside End turn.

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { PlayerView } from "@jackioh/shared";

import Board from "./Board.tsx";
import { TURN_PLATE_QUERY } from "./config.ts";
import { NO_HIGHLIGHT, testid, type Highlight } from "./contract.ts";
import { fullBoardView } from "../test/fixtures.ts";
import { stubPhoneBar, stubPhonePortrait, stubTurnPlate } from "../test/phoneBar.ts";
import { readSheet } from "../test/setup.ts";

const LEGAL: Highlight = { legal: new Set([testid.endTurn, testid.offerDraw, testid.concede]), selected: new Set() };

let restore: (() => void)[] = [];

afterEach(() => {
  cleanup();
  for (const undo of restore.reverse()) undo();
  restore = [];
});

function bar(): HTMLElement {
  const found = screen.getByTestId(testid.board).querySelector<HTMLElement>(".control-bar");
  if (found === null) throw new Error("no control bar");
  return found;
}

/** The bar's child that is, or holds, `selector`. */
function childOf(selector: string): Element {
  const element = bar().querySelector(selector);
  if (element === null) throw new Error(`no ${selector} in the control bar`);
  let child: Element = element;
  while (child.parentElement !== bar()) {
    if (child.parentElement === null) throw new Error(`${selector} is not in the control bar`);
    child = child.parentElement;
  }
  return child;
}

function indexOf(selector: string): number {
  return Array.from(bar().children).indexOf(childOf(selector));
}

/** The blocks of `sheet` that open with `prelude`, each up to the next top-level `@media`, joined. */
function block(sheet: string, prelude: string): string {
  const out: string[] = [];
  for (let at = sheet.indexOf(`@media ${prelude} {`); at !== -1; at = sheet.indexOf(`@media ${prelude} {`, at + 1)) {
    const next = sheet.indexOf("\n@media", at + 1);
    out.push(sheet.slice(at, next === -1 ? undefined : next));
  }
  expect(out.length, `@media ${prelude}`).toBeGreaterThan(0);
  return out.join("\n");
}

describe("R7329000 the side column", () => {
  it("R7329000 reads, in order, the turn plate with its note last, the status line, End turn, then ⋯, the mute and the gear, the gear last", () => {
    restore.push(stubPhoneBar(false));
    render(
      <Board
        view={fullBoardView()}
        highlight={LEGAL}
        matchStatus={<span data-testid="route-status">Modifiers</span>}
        turnNote={<span data-testid="route-note">AI is thinking…</span>}
      />,
    );

    const plate = bar().querySelector(".turn-plate");
    expect(plate?.lastElementChild).toHaveClass("turn-plate-note");
    expect(plate?.lastElementChild).toContainElement(screen.getByTestId("route-note"));
    // The banner says the turn, so only the plate's note is read out.
    expect(plate).not.toHaveAttribute("aria-hidden");
    expect(plate?.querySelector(".turn-plate-number")).toHaveAttribute("aria-hidden", "true");
    expect(plate?.querySelector(".turn-plate-whose")).toHaveAttribute("aria-hidden", "true");

    const order = [".turn-plate", ".board-status", ".turn-mechanism", `[data-testid="${testid.matchMenu}"]`, ".audio-toggle", '[data-testid="settings-open-game"]'];
    const at = order.map(indexOf);
    for (let i = 1; i < at.length; i++) {
      expect(at[i], `${order[i] ?? ""} after ${order[i - 1] ?? ""}`).toBeGreaterThan(at[i - 1] ?? Infinity);
    }
    expect(bar().lastElementChild).toHaveAttribute("data-testid", "settings-open-game");
    // End turn's housing holds End turn alone (and the clock, when the view has one).
    expect(childOf(`[data-testid="${testid.endTurn}"]`)).toHaveClass("turn-mechanism");
    expect(screen.queryByTestId("language-game")).toBeNull();
  });

  it("R7329000 no note, no line: the plate draws none for a route that passes nothing", () => {
    render(<Board view={fullBoardView()} highlight={LEGAL} />);
    expect(bar().querySelector(".turn-plate-note")).toBeNull();
  });

  it("#7906 upright on a phone the status line and the note float over the opponent's hand in `.board-float`, and the bar, which ⋯'s menu opens from, keeps neither", () => {
    restore.push(stubPhonePortrait(true));
    render(
      <Board
        view={fullBoardView()}
        highlight={LEGAL}
        matchStatus={<span data-testid="route-status">Modifiers</span>}
        turnNote={<span data-testid="route-note">AI is thinking…</span>}
      />,
    );

    const float = screen.getByTestId(testid.board).querySelector(":scope > .board-float");
    expect(float?.firstElementChild).toHaveClass("board-status");
    expect(float?.lastElementChild).toHaveClass("turn-plate-note");
    expect(float).toContainElement(screen.getByTestId("route-status"));
    expect(float).toContainElement(screen.getByTestId("route-note"));
    expect(bar().querySelector(".board-status, .turn-plate-note")).toBeNull();
    // The bar is still the box the menu and the shop are placed in: a phone's block never takes its `position` away.
    const portrait = block(readSheet("src/game/board.css"), "(max-width: 600px)");
    expect(portrait).toMatch(/\.board > \.board-float\s*\{[^}]*position:\s*absolute;/);
    expect(portrait).not.toMatch(/\.control-bar\s*\{[^}]*position:\s*static/);
  });

  it("#8289 a status that stays draws in the control bar on a phone, one that comes and goes in the float", () => {
    restore.push(stubPhonePortrait(true));
    // A route whose status is filled all game (a dungeon fight's enemy, a watch's "N s behind") keeps it in the bar,
    // where the opponent's hand, its count and its R434 reveal stay uncovered; the note still floats.
    const { unmount } = render(
      <Board
        view={fullBoardView()}
        highlight={LEGAL}
        matchStatus={<span data-testid="route-status">Watching a friend</span>}
        matchStatusStays
        turnNote={<span data-testid="route-note">AI is thinking…</span>}
      />,
    );
    const board = screen.getByTestId(testid.board);
    expect(bar().querySelector(".board-status")).toContainElement(screen.getByTestId("route-status"));
    expect(board.querySelector(":scope > .board-float .board-status")).toBeNull();
    expect(board.querySelector(":scope > .board-float")).toContainElement(screen.getByTestId("route-note"));
    unmount();

    // With no note either, nothing floats at all.
    render(<Board view={fullBoardView()} highlight={LEGAL} matchStatus={<span data-testid="route-status">Watching a friend</span>} matchStatusStays />);
    expect(screen.getByTestId(testid.board).querySelector(":scope > .board-float")).toBeNull();
    expect(bar().querySelector(".board-status")).toContainElement(screen.getByTestId("route-status"));
    cleanup();

    // Without the prop the status comes and goes: it floats, as #7906 drew it.
    render(<Board view={fullBoardView()} highlight={LEGAL} matchStatus={<span data-testid="route-status">Modifiers</span>} />);
    expect(screen.getByTestId(testid.board).querySelector(":scope > .board-float")).toContainElement(screen.getByTestId("route-status"));
    expect(bar().querySelector(".board-status")).toBeNull();
  });

  it("#7906 the rail's one row holds only on a tablet and a phone held upright, spares a replay's toolbar, and cuts no #990 rank line", () => {
    const css = readSheet("src/game/board.css");
    const at = css.indexOf("@media (max-width: 600px) and (orientation: portrait),");
    expect(at, "the one-row rule's own media query").toBeGreaterThan(-1);
    const query = css.slice(at, css.indexOf("{", at));
    expect(query).not.toMatch(/min-width:\s*1025px|orientation:\s*landscape/);
    const rules = [...css.slice(at, css.indexOf("\n}\n", css.indexOf("white-space: nowrap", at))).matchAll(/^ {2}([^{}@]+)\{([^{}]*)\}/gm)];
    const cutting = rules.filter(([, , body]) => /text-overflow|white-space:\s*nowrap|flex-wrap:\s*nowrap/.test(body ?? ""));
    expect(cutting.length).toBeGreaterThanOrEqual(2);
    for (const [, selector] of cutting) {
      expect(selector).toContain('.game[data-replay="true"] .board-rail');
    }
    // The cutting rule names the rank line out, so no specificity can undo #990's wrap.
    const lines = cutting.find(([, , body]) => /text-overflow/.test(body ?? ""));
    expect(lines?.[1]).toMatch(/> :not\([^)]*\.match-ranks[^)]*\)\s*$/);
    const outside = css.slice(0, at) + css.slice(css.indexOf("\n}\n", at));
    expect(outside).not.toMatch(/\.control-bar > \.board-rail[^{]*\{[^}]*text-overflow/);
  });

  it("R7329000 nothing that ends the game sits beside End turn: Offer draw and Concede are rows of ⋯'s closed menu, Concede last and drawn as the act that cannot be taken back, on a desktop as on a phone", () => {
    for (const phone of [false, true]) {
      const undo = stubPhoneBar(phone);
      const where = phone ? "phone" : "desktop";
      render(
        <Board
          view={fullBoardView()}
          highlight={LEGAL}
          controlExtras={
            <button type="button" className="control control-practice-new" data-testid="practice-new-game">
              New game
            </button>
          }
        />,
      );
      const panel = screen.getByTestId(testid.matchMenuPanel);
      const concede = screen.getByTestId(testid.concede);
      const endTurn = screen.getByTestId(testid.endTurn);

      for (const id of [testid.offerDraw, testid.concede, "practice-new-game"]) {
        const control = screen.getByTestId(id);
        expect(panel.contains(control), `${id} in ⋯'s menu (${where})`).toBe(true);
        expect(control.parentElement, `${id} not a button of the bar (${where})`).not.toBe(bar());
      }
      expect(panel, where).not.toBeVisible();
      expect(panel.lastElementChild, where).toBe(concede);
      expect(concede, where).toHaveClass("button-danger");
      expect(endTurn, where).toHaveClass("button-primary");
      // End turn's neighbours in the bar are no control that ends the game.
      const housing = childOf(`[data-testid="${testid.endTurn}"]`);
      for (const neighbour of [housing.previousElementSibling, housing.nextElementSibling]) {
        expect(neighbour?.matches(".control-concede, .control-offer-draw, .control-practice-new") ?? false, where).toBe(false);
        expect(neighbour?.querySelector(".control-concede, .control-offer-draw") ?? null, where).toBeNull();
      }
      cleanup();
      undo();
    }
  });

  it("R7329000 board.css draws the icon row with one rule wherever the controls have a column, opens ⋯'s menu downward over the log, and keeps the note alone on a phone held upright", () => {
    const sheet = readSheet("src/game/board.css");
    const sidebar = block(sheet, "(min-width: 1025px), (min-width: 900px) and (orientation: landscape) and (min-height: 501px)");
    expect(sidebar).toMatch(
      /\.board \.control-bar \.match-menu-toggle,\s*\.board \.control-bar \.audio-toggle,\s*\.board \.control-bar \.friends-button--game,\s*\.board \.control-bar \[data-testid="settings-open-game"\]\s*\{\s*flex:\s*1 1 0;\s*min-width:\s*var\(--hit-min\);\s*min-height:\s*var\(--hit-min\);\s*padding:\s*0;/,
    );
    expect(sidebar).toMatch(/\.board \.control-bar \.match-menu\s*\{\s*top:\s*calc\(100% \+ 6px\);\s*bottom:\s*auto;/);
    // Offer draw and Concede no longer share a row of the sidebar.
    expect(sidebar).not.toMatch(/control-offer-draw|control-concede/);
    // Upright on a phone a note stands alone in the row.
    expect(sheet).toMatch(/\n\.turn-plate\s*\{\s*display:\s*contents;\s*\}/);
    expect(sheet).toMatch(/\n\.turn-plate-number,\s*\.turn-plate-whose\s*\{\s*display:\s*none;\s*\}/);
  });
});

describe("R7329001 End turn names no turn where the turn plate does", () => {
  const VIEW = fullBoardView();
  const CASES: { what: string; view: PlayerView; state: string; upright: string }[] = [
    { what: "the opponent's turn", view: { ...VIEW, active: VIEW.opponent.player }, state: "enemy", upright: "Opponent's turn" },
    { what: "a finished game", view: { ...VIEW, result: { winner: VIEW.viewer, reason: "hero-death" } }, state: "over", upright: "Game over" },
    { what: "the mulligan", view: { ...VIEW, phase: "mulligan" }, state: "mulligan", upright: "Mulligan" },
  ];

  it("R7329001 where the plate shows, End turn reads End turn, sunk and disabled, in the opponent's turn, after the game and in the mulligan", () => {
    restore.push(stubTurnPlate(true));
    for (const { what, view, state } of CASES) {
      render(<Board view={view} highlight={NO_HIGHLIGHT} />);
      const endTurn = screen.getByTestId(testid.endTurn);
      expect(endTurn, what).toHaveTextContent(/^End turn$/);
      expect(endTurn.getAttribute("data-turn-state"), what).toBe(state);
      expect(endTurn.closest(".turn-mechanism")?.getAttribute("data-turn-state"), what).toBe(state);
      expect(endTurn, what).toBeDisabled();
      cleanup();
    }
  });

  it("R7329001 on a phone held upright, with no plate, End turn still names the turn (R4734000, R5770000)", () => {
    restore.push(stubTurnPlate(false));
    for (const { what, view, upright } of CASES) {
      render(<Board view={view} highlight={NO_HIGHLIGHT} />);
      expect(screen.getByTestId(testid.endTurn), what).toHaveTextContent(upright);
      cleanup();
    }
  });

  it("R7329001 a route's own words stand where the plate shows, and your turn reads as ever", () => {
    restore.push(stubTurnPlate(true));
    render(<Board view={{ ...VIEW, active: VIEW.opponent.player }} highlight={NO_HIGHLIGHT} endTurnLabel="End turn and send" />);
    expect(screen.getByTestId(testid.endTurn)).toHaveTextContent(/^End turn and send$/);
    cleanup();

    render(<Board view={VIEW} highlight={LEGAL} />);
    const endTurn = screen.getByTestId(testid.endTurn);
    expect(endTurn).toHaveTextContent(/^End turn$/);
    expect(endTurn).not.toBeDisabled();
  });

  it("R7329001 TURN_PLATE_QUERY is the query of board.css's plate block, which draws the plate and its words", () => {
    expect(TURN_PLATE_QUERY).toBe("(min-width: 761px) and (min-height: 501px), (orientation: landscape) and (max-height: 500px)");
    const plate = block(readSheet("src/game/board.css"), TURN_PLATE_QUERY);
    expect(plate).toMatch(/\.turn-plate\s*\{\s*display:\s*flex;/);
    expect(plate).toMatch(/\.turn-plate-number\s*\{\s*display:\s*block;/);
    expect(plate).toMatch(/\.turn-plate-whose\s*\{\s*display:\s*block;/);
    // practice.css quiets "AI is thinking…" inside the plate at the same query.
    expect(block(readSheet("src/practice/practice.css"), TURN_PLATE_QUERY)).toMatch(/\.turn-plate \.practice-thinking\s*\{/);
  });
});

describe("R7329000 the seats read at a glance", () => {
  it("R7329000 the hero's label starts clear of its health badge, and the seat's mana count is the health's size", () => {
    const seat = block(readSheet("src/game/board.css"), "(min-width: 761px) and (min-height: 501px)");
    expect(seat).toMatch(/\.seat \.hero-portrait \.hero-health\s*\{\s*right:\s*-10px;/);
    expect(seat).toMatch(/\.seat \.hero-seat\s*\{\s*margin-inline-start:\s*var\(--space-4\);/);
    expect(seat).toMatch(/\.seat > \.mana \.mana-text\s*\{\s*font-size:\s*var\(--type-xl-em\);/);
    expect(seat).toMatch(/\.seat \.hero-health,\s*\.seat \.hero-armor\s*\{[^}]*font-size:\s*var\(--type-xl-em\);/);
  });
});
