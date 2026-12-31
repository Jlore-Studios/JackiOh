// `routes/SeriesPicker.tsx`: the series pick's deck choice (R331), and a server update that locks the
// chosen deck clearing the choice.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { SERIES_MAX_GAMES, SERIES_WINS_NEEDED } from "@jackioh/server-config";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { minuteSecondText } from "../game/countWords.ts";
import type { SeriesView } from "../net/api.ts";
import SeriesPicker, { deckStanding, seriesPickerTestid } from "./SeriesPicker.tsx";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";

afterEach(() => {
  cleanup();
  resetLocaleForTests();
});

function view(aggroWon: boolean): SeriesView {
  return {
    id: "series-1",
    status: "picking",
    gameNo: aggroWon ? 2 : 1,
    winsNeeded: SERIES_WINS_NEEDED,
    maxGames: SERIES_MAX_GAMES,
    pickDeadline: 60_000,
    now: 0,
    currentMatchId: null,
    ranked: true,
    you: {
      seat: "p1",
      wins: aggroWon ? 1 : 0,
      trioName: "Main trio",
      decks: [
        { slot: 0, name: "Aggro", cards: ["core-001"], won: aggroWon, games: aggroWon ? 1 : 0 },
        { slot: 1, name: "Control", cards: ["core-002"], won: false, games: 0 },
        { slot: 2, name: "Ramp", cards: ["core-003"], won: false, games: 0 },
      ],
      pick: null,
      autoPick: false,
    },
    opponent: {
      wins: 0,
      decks: [
        { slot: 0, won: false },
        { slot: 1, won: false },
        { slot: 2, won: false },
      ],
      picked: false,
    },
    games: [],
    result: null,
  };
}

describe("the series pick", () => {
  it("R331 a chosen deck the server then locks as won is no longer chosen, and Lock in asks for a deck", () => {
    const onLockIn = vi.fn();
    const { rerender } = render(<SeriesPicker view={view(false)} secondsLeft={30} busy={false} onLockIn={onLockIn} onSelect={vi.fn()} />);
    fireEvent.click(screen.getByTestId(seriesPickerTestid.choice(0)));
    expect(screen.getByTestId(seriesPickerTestid.lockIn)).toHaveTextContent("Lock in Aggro");

    rerender(<SeriesPicker view={view(true)} secondsLeft={30} busy={false} onLockIn={onLockIn} onSelect={vi.fn()} />);
    expect(screen.getByTestId(seriesPickerTestid.choice(0))).not.toBeChecked();
    const lockIn = screen.getByTestId(seriesPickerTestid.lockIn);
    expect(lockIn).toBeDisabled();
    expect(lockIn).toHaveTextContent("Choose a deck");
    fireEvent.click(lockIn);
    expect(onLockIn).not.toHaveBeenCalled();
  });

  it("R711000 the standings, the game numbers and the card counts print in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      expect(deckStanding({ slot: 0, name: "Aggro", cards: ["core-001"], won: false, games: 12 })).toBe(
        `Played ${arabicDigits(12)} times, not won`,
      );
      render(<SeriesPicker view={view(false)} secondsLeft={30} busy={false} onLockIn={vi.fn()} onSelect={vi.fn()} />);
      const panel = screen.getByTestId(seriesPickerTestid.picker);
      expect(panel).toHaveTextContent(`Game ${arabicDigits(1)}: choose your deck`);
      expect(panel).toHaveTextContent(`${arabicDigits(1)} card`);
    } finally {
      restore();
    }
  });

  it("the pick clock's text equals minuteSecondText at 30, 7 and 0, in English and Chinese, and keeps data-seconds", async () => {
    const { rerender } = render(<SeriesPicker view={view(false)} secondsLeft={30} busy={false} onLockIn={vi.fn()} onSelect={vi.fn()} />);
    for (const locale of ["en", "zh-CN"] as const) {
      await act(async () => {
        await setLocale(locale);
      });
      for (const secondsLeft of [30, 7, 0]) {
        rerender(<SeriesPicker view={view(false)} secondsLeft={secondsLeft} busy={false} onLockIn={vi.fn()} onSelect={vi.fn()} />);
        const clock = screen.getByTestId(seriesPickerTestid.clock);
        expect(clock).toHaveAttribute("data-seconds", String(secondsLeft));
        expect(clock.textContent).toBe(minuteSecondText(secondsLeft));
      }
    }
  });
});
