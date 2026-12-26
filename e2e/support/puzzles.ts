// Spec 65's hands on the Puzzles (#8367, SPEC §17): the E2E server's fixed puzzles and their winning lines, a line
// played on the board by its clicks, a try given up, and a player's own row of a leaderboard.

import { apiUrl, preferReducedMotion, timeouts, type E2EAccount } from "./config.ts";
import { profileOf } from "./daily.ts";
import { realTimePasses } from "./noFixedWait.ts";
import { ts } from "./testids.ts";
import { currentView, performThroughUi, SNAPSHOT_TIMEOUT, TUTORIAL_BOOT_TIMEOUT, type PlayerViewLike } from "./tutorial.ts";
import type { Action } from "./types.ts";
import { testid as gameTestid } from "../../apps/web/src/game/contract.ts";
import { puzzlesTestid } from "../../apps/web/src/puzzles/testids.ts";
import { PUZZLE_MIN_MS_PER_ACTION } from "../../apps/web/src/wire/serverConfig.ts";

/** `POST /api/e2e/puzzles` (crates/server/src/puzzles/e2e.rs). */
export const E2E_PUZZLES_PATH = "/api/e2e/puzzles";

/** Each fixed puzzle's winning line, by the puzzle's id. */
export type PuzzleLines = Record<string, Action[]>;

/** The puzzles are generated on the first ask, by the solver: seconds each on a runner. */
const STOCK_TIMEOUT = 180_000;

/** Stocks the fixed puzzles for `account`; `rushMs` shortens the Rushes and battles that start after. */
export function stockPuzzles(account: E2EAccount, rushMs?: number): Cypress.Chainable<PuzzleLines> {
  return profileOf(account).then(({ id }) =>
    cy
      .request<{ lines: PuzzleLines }>({
        method: "POST",
        url: apiUrl(E2E_PUZZLES_PATH),
        body: rushMs === undefined ? { profileId: id } : { profileId: id, rushMs },
        timeout: STOCK_TIMEOUT,
      })
      .its("body.lines"),
  );
}

/** Opens `path` signed in, with the board's motion reduced, so a line is played as fast as it is clicked. */
export function visitPuzzles(account: E2EAccount, path: string): void {
  cy.visitAs(account, path, { onBeforeLoad: preferReducedMotion });
}

/** The puzzle on the board once it takes a move; yields its id. */
function puzzleReady(): Cypress.Chainable<string> {
  let id = "";
  return cy
    .window({ log: false, timeout: TUTORIAL_BOOT_TIMEOUT })
    .should((win) => {
      const board = win.document.querySelector(ts(puzzlesTestid.board));
      const view = currentView(win);
      expect(board, "a puzzle is on the board").to.not.eq(null);
      expect(view !== null && view.result === null, "the puzzle is open").to.eq(true);
      const submit = win.document.querySelector<HTMLButtonElement>(ts(gameTestid.endTurn));
      expect(submit?.disabled, "Submit can be pressed").to.eq(false);
      id = board?.getAttribute("data-puzzle") ?? "";
    })
    .then(() => id);
}

function perform(action: Action): void {
  let before: PlayerViewLike | null = null;
  cy.settled();
  cy.window({ log: false }).then((win) => {
    before = currentView(win);
  });
  performThroughUi(action);
  // A Rush deals its next puzzle in place of a finished one, so the view may be gone by now.
  cy.window({ log: false, timeout: SNAPSHOT_TIMEOUT }).should((win) => {
    expect(currentView(win) !== before, `${action.type} came back from the worker`).to.eq(true);
  });
}

/** Plays the winning line of the puzzle on the board, no faster than the server lets a solve count (R8356001). */
export function solvePuzzle(lines: PuzzleLines): void {
  puzzleReady().then((id) => {
    const line = lines[id];
    expect(line, `the winning line of ${id}`).to.not.eq(undefined);
    if (line === undefined) return;
    // The board submits itself once Submit would solve it (R9269002), so a last Submit is not ours to press.
    const moves = line.at(-1)?.type === "endTurn" ? line.slice(0, -1) : line;
    moves.slice(0, -1).forEach(perform);
    realTimePasses(line.length * PUZZLE_MIN_MS_PER_ACTION);
    moves.slice(-1).forEach(perform);
    if (moves.length < line.length) submitsItself(id);
  });
}

/** Waits for the board to submit puzzle `id`: its game over, or in a Rush the next one dealt. */
function submitsItself(id: string): void {
  cy.window({ log: false, timeout: SNAPSHOT_TIMEOUT }).should((win) => {
    const board = win.document.querySelector(ts(puzzlesTestid.board));
    const open = board?.getAttribute("data-puzzle") === id && currentView(win)?.result === null;
    expect(open, "the board submitted itself").to.eq(false);
  });
}

/** Submits the puzzle on the board with no move made. */
export function failPuzzle(): void {
  puzzleReady();
  cy.settled();
  cy.get(ts(gameTestid.endTurn)).should("not.be.disabled").click();
}

/** The player's own row of a leaderboard, by its address; `value` when the board counts, else any rating. */
export function expectOwnRow(account: E2EAccount, board: string, tab: string, value?: number): void {
  visitPuzzles(account, `/puzzles/leaderboards?board=${board}&tab=${tab}`);
  cy.get(`${ts(puzzlesTestid.boardRow)}[data-you="you"]`, { timeout: timeouts.view })
    .should("have.length", 1)
    .find(".ladder-row__figure")
    .invoke("text")
    .should("match", value === undefined ? /^[\d,]+$/ : new RegExp(`^${String(value)}$`));
}
