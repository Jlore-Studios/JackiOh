// The board's series banner (R336): the score and each side's won decks while a series game is on,
// and once it is over the way on to the next game or the series' result.

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { SERIES_MAX_GAMES, SERIES_POLL_SECONDS, SERIES_WINS_NEEDED } from "@jackioh/server-config";
import { BADGE_BUBBLE_TESTID } from "../game/badgeBubble.tsx";
import { SERIES_BANNER_READ_ATTEMPTS, SERIES_BANNER_RETRY_MS } from "../game/config.ts";
import { getSeriesForMatch, type SeriesView } from "../net/api.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { settle } from "../test/settle.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import { SeriesBanner, SeriesContinue, nextStep, seriesBannerTestid, useMatchSeries } from "./SeriesBanner.tsx";

vi.mock("../net/api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/api.ts")>();
  return { ...actual, getSeriesForMatch: vi.fn() };
});

const TOKEN = "token-1";
const MATCH_ID = "m-1";

function series(overrides: Partial<SeriesView> = {}): SeriesView {
  return {
    id: "series-1",
    status: "playing",
    gameNo: 1,
    winsNeeded: SERIES_WINS_NEEDED,
    maxGames: SERIES_MAX_GAMES,
    pickDeadline: null,
    now: 0,
    currentMatchId: MATCH_ID,
    ranked: true,
    you: {
      seat: "p1",
      wins: 0,
      trioName: "Main trio",
      decks: [
        { slot: 0, name: "Aggro", cards: [], won: false, games: 1 },
        { slot: 1, name: "Control", cards: [], won: false, games: 0 },
        { slot: 2, name: "Ramp", cards: [], won: false, games: 0 },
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
    ...overrides,
  };
}

/** The banner and the result panel's way on, as match.tsx mounts them; `pushed` is the socket's last `series` frame. */
function Harness({ gameOver, pushed = null }: { gameOver: boolean; pushed?: SeriesView | null }) {
  const found = useMatchSeries(TOKEN, MATCH_ID, gameOver, pushed);
  return (
    <>
      <SeriesBanner series={found} matchId={MATCH_ID} gameOver={gameOver} />
      <div data-testid="panel">
        <SeriesContinue series={found} matchId={MATCH_ID} />
      </div>
    </>
  );
}

afterEach(() => {
  cleanup();
  vi.resetAllMocks();
  vi.useRealTimers();
  resetVisibility();
});

describe("the series banner", () => {
  it("R336 shows the score and each side's won decks on a series game, and no way on while the game is played", async () => {
    const you = series().you;
    vi.mocked(getSeriesForMatch).mockResolvedValue({
      series: series({
        you: { ...you, wins: 1, decks: you.decks.map((deck) => (deck.slot === 0 ? { ...deck, won: true } : deck)) },
        opponent: { ...series().opponent, wins: 1, decks: [{ slot: 0, won: false }, { slot: 1, won: false }, { slot: 2, won: true }] },
      }),
    });
    render(<Harness gameOver={false} />);

    const banner = await screen.findByTestId(seriesBannerTestid.banner);
    expect(vi.mocked(getSeriesForMatch)).toHaveBeenCalledWith(TOKEN, MATCH_ID);
    expect(banner).toHaveAttribute("data-series-id", "series-1");
    expect(banner).toHaveTextContent("Conquest · You 1 – 1 Opponent");
    expect(screen.getByTestId(seriesBannerTestid.yourDeck(0))).toHaveAttribute("data-won", "true");
    expect(screen.getByTestId(seriesBannerTestid.yourDeck(1))).toHaveAttribute("data-won", "false");
    expect(screen.getByTestId(seriesBannerTestid.opponentDeck(2))).toHaveAttribute("data-won", "true");
    expect(screen.getByLabelText("Your decks: 1 of 3 have won a game")).toBeInTheDocument();
    expect(screen.getByLabelText("Their decks: 1 of 3 have won a game")).toBeInTheDocument();
    expect(screen.queryByTestId(seriesBannerTestid.continue)).toBeNull();
  });

  it("R336 tapping one of your pips opens its deck's name and standing, and a tap elsewhere closes it", async () => {
    vi.stubGlobal("innerWidth", 390);
    vi.stubGlobal("innerHeight", 800);
    try {
      const you = series().you;
      vi.mocked(getSeriesForMatch).mockResolvedValue({
        series: series({
          you: { ...you, decks: you.decks.map((deck) => (deck.slot === 0 ? { ...deck, won: true } : deck)) },
        }),
      });
      render(<Harness gameOver={false} />);
      await screen.findByTestId(seriesBannerTestid.banner);

      const won = screen.getByTestId(seriesBannerTestid.yourDeck(0));
      expect(won).toHaveAttribute("title", "Aggro: won");
      fireEvent.click(won);
      expect(screen.getByTestId(BADGE_BUBBLE_TESTID)).toHaveTextContent("Aggro: won");
      expect(won).toHaveAttribute("data-open", "true");
      // A second tap on the same pip closes it.
      fireEvent.click(won);
      expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();

      // A pip not yet won reads its own words too.
      const fresh = screen.getByTestId(seriesBannerTestid.yourDeck(1));
      expect(fresh).toHaveAttribute("title", "Control: not won yet");
      fireEvent.click(fresh);
      expect(screen.getByTestId(BADGE_BUBBLE_TESTID)).toHaveTextContent("Control: not won yet");
      // A tap elsewhere closes it.
      fireEvent.pointerDown(document.body);
      expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("R336 tapping an opposing pip opens 'Deck {slot}: …' in the reader's digits and sends nothing", async () => {
    const restore = writeArabicDigits();
    vi.stubGlobal("innerWidth", 390);
    vi.stubGlobal("innerHeight", 800);
    try {
      const base = series();
      vi.mocked(getSeriesForMatch).mockResolvedValue({
        series: series({
          opponent: { ...base.opponent, decks: [{ slot: 0, won: true }, { slot: 1, won: false }, { slot: 2, won: false }] },
        }),
      });
      const href = window.location.href;
      render(<Harness gameOver={false} />);
      await screen.findByTestId(seriesBannerTestid.banner);
      expect(vi.mocked(getSeriesForMatch)).toHaveBeenCalledTimes(1);

      const pip = screen.getByTestId(seriesBannerTestid.opponentDeck(0));
      const words = `Deck ${arabicDigits(1)}: won`;
      expect(pip).toHaveAttribute("title", words);
      expect(pip).toHaveAttribute("data-won", "true");
      fireEvent.click(pip);
      const bubble = screen.getByTestId(BADGE_BUBBLE_TESTID);
      // The bubble carries the title's own words, and the pip keeps them too.
      expect(bubble).toHaveTextContent(words);
      expect(bubble).toHaveTextContent(pip.getAttribute("title") ?? "");
      // The tap sends nothing and navigates nowhere.
      expect(vi.mocked(getSeriesForMatch)).toHaveBeenCalledTimes(1);
      expect(window.location.href).toBe(href);
      fireEvent.pointerDown(document.body);
      expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
      expect(vi.mocked(getSeriesForMatch)).toHaveBeenCalledTimes(1);
    } finally {
      restore();
      vi.unstubAllGlobals();
    }
  });

  it("R711000 the score and the decks' standing print in the reader's digits", async () => {
    const restore = writeArabicDigits();
    try {
      const you = series().you;
      vi.mocked(getSeriesForMatch).mockResolvedValue({
        series: series({
          gameNo: 12,
          you: { ...you, wins: 1, decks: you.decks.map((deck) => (deck.slot === 0 ? { ...deck, won: true } : deck)) },
          opponent: { ...series().opponent, wins: 1 },
        }),
      });
      render(<Harness gameOver={false} />);
      const banner = await screen.findByTestId(seriesBannerTestid.banner);
      expect(banner).toHaveTextContent(`Conquest · You ${arabicDigits(1)} – ${arabicDigits(1)} Opponent`);
      expect(screen.getByLabelText(`Your decks: ${arabicDigits(1)} of ${arabicDigits(3)} have won a game`)).toBeInTheDocument();
      expect(nextStep(series({ gameNo: 12, status: "picking", pickDeadline: 1, currentMatchId: null }), MATCH_ID)).toEqual({
        href: "/series/series-1",
        label: `Continue to game ${arabicDigits(12)}`,
      });
    } finally {
      restore();
    }
  });

  it("R338 once the game is over, reads the series again and offers Continue to the next game", async () => {
    vi.mocked(getSeriesForMatch).mockResolvedValue({ series: series() });
    const { rerender } = render(<Harness gameOver={false} />);
    await screen.findByTestId(seriesBannerTestid.banner);

    // The game ends; the series has moved to game 2's picks.
    vi.mocked(getSeriesForMatch).mockResolvedValue({
      series: series({ status: "picking", gameNo: 2, currentMatchId: null, you: { ...series().you, wins: 1 } }),
    });
    rerender(<Harness gameOver />);

    await waitFor(() => {
      expect(screen.getByTestId(seriesBannerTestid.continue)).toHaveTextContent("Continue to game 2");
    });
    expect(screen.getByTestId(seriesBannerTestid.continue)).toHaveAttribute("href", "/series/series-1");
    expect(screen.getByTestId(seriesBannerTestid.banner)).toHaveTextContent("You 1 – 0 Opponent");
    // The board's result panel offers the same way on.
    expect(screen.getByTestId(seriesBannerTestid.panelContinue)).toHaveAttribute("href", "/series/series-1");
  });

  it("R332 goes straight to the next game's board when it is already running (both last decks were picked)", () => {
    const running = series({ gameNo: 3, currentMatchId: "m-3" });
    expect(nextStep(running, MATCH_ID)).toEqual({ href: "/match/m-3", label: "Continue to game 3" });
    // Still this game: the series has not moved on yet.
    expect(nextStep(series(), MATCH_ID)).toEqual({ href: "/series/series-1", label: "Back to the series" });
  });

  it("shows the series' result once it is over", async () => {
    vi.mocked(getSeriesForMatch).mockResolvedValue({
      series: series({
        status: "over",
        gameNo: 2,
        currentMatchId: null,
        you: { ...series().you, wins: SERIES_WINS_NEEDED },
        result: { outcome: "win", endReason: "decided", ranked: true },
      }),
    });
    render(<Harness gameOver />);

    const result = await screen.findByTestId(seriesBannerTestid.result);
    expect(result).toHaveAttribute("data-outcome", "win");
    expect(result).toHaveTextContent("You won the series");
    expect(screen.getByTestId(seriesBannerTestid.continue)).toHaveAttribute("href", "/series/series-1");
  });

  it("a match that is not a series game shows nothing and asks once", async () => {
    vi.mocked(getSeriesForMatch).mockResolvedValue({ series: null });
    const { rerender } = render(<Harness gameOver={false} />);
    await waitFor(() => {
      expect(vi.mocked(getSeriesForMatch)).toHaveBeenCalledTimes(1);
    });
    rerender(<Harness gameOver />);
    await act(async () => {
      await Promise.resolve();
    });

    expect(screen.queryByTestId(seriesBannerTestid.banner)).toBeNull();
    expect(screen.getByTestId("panel")).toBeEmptyDOMElement();
    expect(vi.mocked(getSeriesForMatch)).toHaveBeenCalledTimes(1);
  });
});

describe("R3205000 the series banner in a hidden tab", () => {
  const PERIOD = SERIES_POLL_SECONDS * 1000;

  it("R3205000 reads nothing while the tab is hidden, once when it shows, and goes on at its pace", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    vi.mocked(getSeriesForMatch).mockResolvedValue({ series: series() });
    render(<Harness gameOver />);
    // The first answer turns the poll on, which reads again as its effect starts over.
    await settle({ advance: 0 });
    await settle({ advance: 0 });
    const reads = (): number => vi.mocked(getSeriesForMatch).mock.calls.length;
    const first = reads();
    expect(first).toBeGreaterThan(0);

    setVisibility("hidden");
    await settle({ advance: 3 * PERIOD });
    expect(reads()).toBe(first);

    setVisibility("visible");
    await settle({ advance: 0 });
    expect(reads()).toBe(first + 1);

    await settle({ advance: PERIOD });
    expect(reads()).toBe(first + 2);
  });
});

describe("the series read's bounded retry (R336)", () => {
  const RETRY = SERIES_BANNER_RETRY_MS;
  // One effect run reads at most SERIES_BANNER_READ_ATTEMPTS times (`read(1)`, then retries
  // while `reads < ATTEMPTS`): the `1 + ATTEMPTS` totals the ranks suite asserts count a mount
  // read plus a later run, so only cross-phase assertions below use it.
  const BUDGET = 1 + SERIES_BANNER_READ_ATTEMPTS;
  const PERIOD = SERIES_POLL_SECONDS * 1000;

  async function advance(ms: number): Promise<void> {
    await act(async () => {
      await vi.advanceTimersByTimeAsync(ms);
    });
  }

  /**
   * Every series read answers the next entry in turn (the last one repeats) and counts the
   * read. An `Error` entry rejects instead, like a failed fetch.
   */
  function stubSeriesReads(entries: unknown[]): () => number {
    let reads = 0;
    vi.mocked(getSeriesForMatch).mockImplementation(() => {
      const entry = entries[Math.min(reads, entries.length - 1)];
      reads += 1;
      if (entry instanceof Error) return Promise.reject(entry);
      return Promise.resolve(entry as { series: SeriesView | null });
    });
    return () => reads;
  }

  it("a pre-game read that fails once still shows the banner, within the named budget", async () => {
    vi.useFakeTimers();
    const reads = stubSeriesReads([new Error("offline"), { series: series() }]);
    render(<Harness gameOver={false} />);
    await advance(0);
    // The retry waits the named delay: one read out, no banner yet.
    expect(reads()).toBe(1);
    expect(screen.queryByTestId(seriesBannerTestid.banner)).toBeNull();

    await advance(RETRY);
    expect(screen.getByTestId(seriesBannerTestid.banner)).toHaveAttribute("data-series-id", "series-1");
    expect(reads()).toBe(2);
    expect(reads()).toBeLessThanOrEqual(BUDGET);
    // Success schedules nothing further while the game is played.
    await advance(RETRY * SERIES_BANNER_READ_ATTEMPTS);
    expect(reads()).toBe(2);
  });

  it("a post-game read that fails once still offers the Continue link", async () => {
    vi.useFakeTimers();
    const next = series({
      status: "picking",
      gameNo: 2,
      currentMatchId: null,
      you: { ...series().you, wins: 1 },
    });
    const reads = stubSeriesReads([new Error("offline at game over"), { series: next }]);
    render(<Harness gameOver />);
    await advance(0);
    expect(screen.queryByTestId(seriesBannerTestid.continue)).toBeNull();

    await advance(RETRY);
    expect(screen.getByTestId(seriesBannerTestid.continue)).toHaveTextContent("Continue to game 2");
    expect(screen.getByTestId(seriesBannerTestid.panelContinue)).toHaveAttribute("href", "/series/series-1");
    expect(reads()).toBeLessThanOrEqual(BUDGET);
  });

  it("a read that keeps failing settles silently with a bounded number of reads", async () => {
    vi.useFakeTimers();
    const reads = stubSeriesReads([new Error("offline")]);
    render(<Harness gameOver />);
    await advance(0);
    expect(reads()).toBe(1);

    await advance(RETRY * (SERIES_BANNER_READ_ATTEMPTS + 2));
    expect(reads()).toBe(SERIES_BANNER_READ_ATTEMPTS);
    expect(screen.queryByTestId(seriesBannerTestid.banner)).toBeNull();
    expect(screen.getByTestId("panel")).toBeEmptyDOMElement();
  });

  it("a well-formed `{ series: null }` latches at once and never reads again", async () => {
    vi.useFakeTimers();
    const reads = stubSeriesReads([{ series: null }]);
    const { rerender } = render(<Harness gameOver={false} />);
    await advance(0);
    expect(screen.queryByTestId(seriesBannerTestid.banner)).toBeNull();
    expect(reads()).toBe(1);

    rerender(<Harness gameOver />);
    await advance(RETRY * (SERIES_BANNER_READ_ATTEMPTS + 2));
    expect(reads()).toBe(1);
    expect(screen.queryByTestId(seriesBannerTestid.banner)).toBeNull();
  });

  it("malformed bodies retry instead of latching, until a well-formed one lands", async () => {
    vi.useFakeTimers();
    const reads = stubSeriesReads([{ series: 7 }, { noSeries: true }, { series: series() }]);
    render(<Harness gameOver={false} />);
    await advance(0);
    expect(reads()).toBe(1);
    expect(screen.queryByTestId(seriesBannerTestid.banner)).toBeNull();

    await advance(RETRY);
    expect(reads()).toBe(2);
    expect(screen.queryByTestId(seriesBannerTestid.banner)).toBeNull();

    await advance(RETRY);
    expect(screen.getByTestId(seriesBannerTestid.banner)).toHaveAttribute("data-series-id", "series-1");
    expect(reads()).toBeLessThanOrEqual(BUDGET);
  });

  it("reads exhausted before the game ends do not block the post-game Continue link", async () => {
    vi.useFakeTimers();
    const next = series({
      status: "picking",
      gameNo: 2,
      currentMatchId: null,
      you: { ...series().you, wins: 1 },
    });
    const reads = stubSeriesReads([
      ...Array<unknown>(SERIES_BANNER_READ_ATTEMPTS).fill(new Error("offline")),
      { series: next },
    ]);
    const { rerender } = render(<Harness gameOver={false} />);
    await advance(0);
    await advance(RETRY * (SERIES_BANNER_READ_ATTEMPTS + 2));
    expect(reads()).toBe(SERIES_BANNER_READ_ATTEMPTS);
    expect(screen.queryByTestId(seriesBannerTestid.banner)).toBeNull();

    // Exhaustion latches nothing, so the game ending still gets a fresh read.
    rerender(<Harness gameOver />);
    await advance(0);
    expect(screen.getByTestId(seriesBannerTestid.continue)).toHaveTextContent("Continue to game 2");
    expect(screen.getByTestId(seriesBannerTestid.panelContinue)).toHaveAttribute("href", "/series/series-1");
  });

  it("a pushed series wins with no reads going out at all", async () => {
    vi.useFakeTimers();
    const reads = stubSeriesReads([new Error("offline")]);
    render(<Harness gameOver pushed={series()} />);
    await advance(RETRY * (SERIES_BANNER_READ_ATTEMPTS + 2) + PERIOD);
    expect(reads()).toBe(0);
    expect(screen.getByTestId(seriesBannerTestid.banner)).toBeInTheDocument();
  });

  it("a push landing mid-retry cancels the retry", async () => {
    vi.useFakeTimers();
    const reads = stubSeriesReads([new Error("offline"), { series: series() }]);
    const { rerender } = render(<Harness gameOver={false} />);
    await advance(0);
    expect(reads()).toBe(1);

    const pushed = series({ you: { ...series().you, wins: 1 } });
    rerender(<Harness gameOver={false} pushed={pushed} />);
    await advance(RETRY * (SERIES_BANNER_READ_ATTEMPTS + 2));
    expect(reads()).toBe(1);
    expect(screen.getByTestId(seriesBannerTestid.banner)).toHaveTextContent("You 1 – 0 Opponent");
  });

  it("the period poll runs only while a live series continues", async () => {
    vi.useFakeTimers();
    const reads = stubSeriesReads([
      {
        series: series({
          status: "over",
          gameNo: 2,
          currentMatchId: null,
          you: { ...series().you, wins: SERIES_WINS_NEEDED },
          result: { outcome: "win", endReason: "decided", ranked: true },
        }),
      },
    ]);
    render(<Harness gameOver />);
    await advance(0);
    expect(screen.getByTestId(seriesBannerTestid.result)).toBeInTheDocument();
    expect(reads()).toBe(1);

    await advance(PERIOD * 3);
    expect(reads()).toBe(1);
  });

  it("a failing poll tick reads once per period, with no retry chain of its own", async () => {
    vi.useFakeTimers();
    const reads = stubSeriesReads([{ series: series() }, new Error("offline")]);
    render(<Harness gameOver />);
    await advance(0);
    expect(screen.getByTestId(seriesBannerTestid.banner)).toBeInTheDocument();
    // The effect's own read after the series landed spends its bounded chain; by the third
    // period it is over, so only the ticks read from here on.
    await advance(PERIOD * 3);
    const settled = reads();
    await advance(PERIOD * 5);
    expect(reads() - settled).toBe(5);
    // The failure left the last good banner on screen.
    expect(screen.getByTestId(seriesBannerTestid.banner)).toBeInTheDocument();
  });
});

describe("R3213000 the series the match socket pushes", () => {
  const PERIOD = SERIES_POLL_SECONDS * 1000;
  const reads = (): number => vi.mocked(getSeriesForMatch).mock.calls.length;

  it("R3213000 a view pushed before the result is drawn, and nothing but the mount's read goes out through the result", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    vi.mocked(getSeriesForMatch).mockResolvedValue({ series: series() });
    const { rerender } = render(<Harness gameOver={false} />);
    await settle({ advance: 0 });
    expect(reads()).toBe(1);

    // The socket's greeting pushes the series, then the game ends and the series moves on to game 2's picks.
    rerender(<Harness gameOver={false} pushed={series()} />);
    await settle({ advance: 0 });
    const next = series({ status: "picking", gameNo: 2, currentMatchId: null, you: { ...series().you, wins: 1 } });
    rerender(<Harness gameOver pushed={next} />);
    await settle({ advance: 3 * PERIOD });
    expect(reads()).toBe(1);
    expect(screen.getByTestId(seriesBannerTestid.continue)).toHaveTextContent("Continue to game 2");
    expect(screen.getByTestId(seriesBannerTestid.banner)).toHaveTextContent("You 1 – 0 Opponent");
    expect(screen.getByTestId(seriesBannerTestid.panelContinue)).toHaveAttribute("href", "/series/series-1");
  });

  it("R3213000 once the pushed view goes back to null, the banner keeps it and the poll starts again", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    vi.mocked(getSeriesForMatch).mockResolvedValue({ series: series() });
    const { rerender } = render(<Harness gameOver={false} />);
    await settle({ advance: 0 });
    rerender(<Harness gameOver pushed={series()} />);
    await settle({ advance: 3 * PERIOD });
    expect(reads()).toBe(1);

    // The socket dropped: one read at once, then one per period while the series goes on.
    rerender(<Harness gameOver pushed={null} />);
    await settle({ advance: 0 });
    expect(screen.getByTestId(seriesBannerTestid.banner)).toBeInTheDocument();
    expect(reads()).toBe(2);
    await settle({ advance: PERIOD });
    expect(reads()).toBe(3);
    await settle({ advance: PERIOD });
    expect(reads()).toBe(4);
  });
});
