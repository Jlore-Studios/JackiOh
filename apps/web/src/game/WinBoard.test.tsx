// R7053000: a game-winning card's win piece on the board. The `gameOver` naming the card (`wonBy`,
// R7053001) holds the board for its own piece (`data-set-piece="<key>"`, its shape on
// `data-set-piece-shape`) behind the "Tap to skip" hint, and the result overlay shows only once it ends.
// Under Reduce motion, with the effects off or Big moments off, and on every ending no card won, the
// overlay shows at once, as before.

import { CATALOG } from "@jackioh/cards";
import type { GameEvent, PlayerView } from "@jackioh/shared";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { resetFxSettingsForTests, setFxSettings } from "../fx/settings.ts";
import { WIN_HOLD_MS, WIN_LAND_MS, WIN_PIECES, winKeyOf, type WinKey } from "../fx/wins/index.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { fullBoardView, withEvents } from "../test/fixtures.ts";
import { CatalogContext, lookupFromDefs } from "./catalog.ts";
import { testid } from "./contract.ts";
import Game from "./Game.tsx";

const lookup = lookupFromDefs(CATALOG);
const START: GameEvent[] = [{ type: "turnStarted", player: "p1", turn: 5 }];
const SKIP_HINT = "set-piece-skip";
type Over = GameEvent & { type: "gameOver" };

/** The issue's 11 cards (#7053), each with its real ending (Edge of the Universe both of its faces'). */
const WINNERS: readonly (readonly [string, Over])[] = [
  ["meditative-008", { type: "gameOver", winner: "p1", reason: "won-by-effect" }],
  ["meditative-020", { type: "gameOver", winner: "p1", reason: "alt-win" }],
  ["stinkyscape-004", { type: "gameOver", winner: "p1", reason: "won-by-effect" }],
  ["stinkyscape-004-4", { type: "gameOver", winner: "p2", reason: "won-by-effect" }],
  ["stinkyscape-148-1", { type: "gameOver", winner: "p1", reason: "fled" }],
  ["stinkyscape-148-1", { type: "gameOver", winner: "p1", reason: "fled-decisive" }],
  ["stinkyscapeplus-079", { type: "gameOver", winner: "p1", reason: "won-by-effect" }],
  ["stinkyscapeplus-t-alnilam", { type: "gameOver", winner: "p2", reason: "won-by-effect" }],
  ["felinorsvshumans-082", { type: "gameOver", winner: "p2", reason: "won-by-effect" }],
  ["felinorsvshumans-196", { type: "gameOver", winner: "p1", reason: "won-by-effect" }],
  ["stinkyscapeplusplus-039", { type: "gameOver", winner: "p1", reason: "won-by-effect" }],
  ["infiniteassault-216-1", { type: "gameOver", winner: "p1", reason: "won-by-effect" }],
];

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.useRealTimers();
  window.localStorage.clear();
  __resetSettingsForTests();
  resetFxSettingsForTests();
  document.body.innerHTML = "";
});

/** The board mid-game, then the view the game ended in, carrying `over` as its last event. */
function end(over: Over): HTMLElement {
  const view: PlayerView = fullBoardView();
  const { rerender } = render(
    <CatalogContext.Provider value={lookup}>
      <Game view={withEvents(view, START)} legal={[]} onAction={vi.fn()} />
    </CatalogContext.Provider>,
  );
  const { type: _, wonBy: __, ...result } = over;
  rerender(
    <CatalogContext.Provider value={lookup}>
      <Game view={{ ...withEvents(view, [over]), result }} legal={[]} onAction={vi.fn()} />
    </CatalogContext.Provider>,
  );
  return screen.getByTestId("game");
}

function advance(ms: number): void {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

describe("R7053000 a winning card's win piece before the result overlay", () => {
  it.each(WINNERS)("R7053000 %s plays its own win piece before the result overlay", (id, over) => {
    const key = winKeyOf(id) as WinKey;
    const game = end({ ...over, wonBy: id });
    expect(game).toHaveAttribute("data-set-piece", key);
    expect(game).toHaveAttribute("data-set-piece-shape", WIN_PIECES[key].shape);
    expect(screen.getByTestId(SKIP_HINT)).toBeInTheDocument();
    expect(screen.queryByTestId(testid.result)).toBeNull();
    // Just short of its end, it still holds; at its end the overlay shows.
    advance(WIN_HOLD_MS[key] + WIN_LAND_MS - 10);
    expect(screen.queryByTestId(testid.result)).toBeNull();
    advance(20);
    expect(game).not.toHaveAttribute("data-set-piece");
    expect(screen.getByTestId(testid.result)).toHaveAttribute("data-reason", over.reason);
  });

  it("R7053000 the overlay shows at once under reduced motion, effects off or Big moments off", () => {
    const [id, over] = WINNERS[0] ?? ["", { type: "gameOver", winner: "p1", reason: "won-by-effect" }];
    const settings: (() => void)[] = [
      () => writeSettings({ reduceMotion: true }),
      () => setFxSettings({ intensity: "off" }),
      () => setFxSettings({ bigMoments: "off" }),
    ];
    for (const set of settings) {
      set();
      const game = end({ ...over, wonBy: id });
      expect(game).not.toHaveAttribute("data-set-piece");
      expect(screen.queryByTestId(SKIP_HINT)).toBeNull();
      expect(screen.getByTestId(testid.result)).toBeInTheDocument();
      cleanup();
      __resetSettingsForTests();
      resetFxSettingsForTests();
    }
  });

  it("R7053000 hero death, concede, turn cap, voted out and a draw show the overlay at once", () => {
    const endings: Over[] = [
      { type: "gameOver", winner: "p1", reason: "hero-death" },
      { type: "gameOver", winner: "p2", reason: "concede" },
      { type: "gameOver", winner: "draw", reason: "turn-cap" },
      { type: "gameOver", winner: "p1", reason: "voted-out" },
      // Two holders draw: no card won, so the engine names none.
      { type: "gameOver", winner: "draw", reason: "alt-win" },
    ];
    for (const over of endings) {
      const game = end(over);
      expect(game, over.reason).not.toHaveAttribute("data-set-piece");
      expect(screen.getByTestId(testid.result)).toHaveAttribute("data-reason", over.reason);
      cleanup();
    }
  });
});
