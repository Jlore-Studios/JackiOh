// `/series/<id>`: the Conquest series between its games (R330–R338, R262), from the mocked `SeriesView`:
// what it leaves out (the opponent's pick and deck names, R336) never appears, a pick (chosen, then
// locked in, R331) and a forfeit send only intent, and the clock counts from the server's `now`.

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { LOADOUT_DECKS } from "@jackioh/engine/config";
import { SERIES_MAX_GAMES, SERIES_PICK_SECONDS, SERIES_POLL_SECONDS, SERIES_WINS_NEEDED } from "@jackioh/server-config";
import { formatNumber, resetLocaleForTests, setLocaleForTests } from "../i18n/i18n.ts";
import { minuteSecondText } from "../game/countWords.ts";
import { BADGE_BUBBLE_TESTID } from "../game/badgeBubble.tsx";
import { ApiRequestError, ApiUnreachableError, forfeitSeries, getSeries, pickSeriesDeck, type SeriesView } from "../net/api.ts";
import { navigate } from "../net/navigate.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { expectLoadFailed } from "../test/failed.ts";
import { settle } from "../test/settle.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { fakeWorkers } from "../test/fakeWorker.ts";
import { must } from "../test/stubServer.ts";
import { expectOnePageTitle } from "../test/pageTitle.ts";
import SeriesRoute, { endReasonWords, seriesTestid } from "./series.tsx";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import { expectOneLanguage } from "../test/oneLanguage.ts";

vi.mock("../net/api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/api.ts")>();
  return { ...actual, getSeries: vi.fn(), pickSeriesDeck: vi.fn(), forfeitSeries: vi.fn() };
});
vi.mock("../net/navigate.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/navigate.ts")>();
  return { ...actual, navigate: vi.fn() };
});

const TOKEN = "token-1";
const SERIES_ID = "series-1";
/** The server's clock: nowhere near this device's, on purpose (R333). */
const SERVER_NOW = 1_000_000;
const MS_PER_SECOND = 1000;

const THEIR_SECRET_NAMES = ["Their Aggro", "Their Control", "Their Ramp"];

function view(overrides: Partial<SeriesView> = {}): SeriesView {
  return {
    id: SERIES_ID,
    status: "picking",
    gameNo: 1,
    winsNeeded: SERIES_WINS_NEEDED,
    maxGames: SERIES_MAX_GAMES,
    pickDeadline: SERVER_NOW + SERIES_PICK_SECONDS * MS_PER_SECOND,
    now: SERVER_NOW,
    currentMatchId: null,
    ranked: true,
    you: {
      seat: "p1",
      wins: 0,
      trioName: "Main trio",
      decks: [
        { slot: 0, name: "Aggro", cards: ["core-001"], won: false, games: 0 },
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
    ...overrides,
  };
}

/** Game 2's pick phase: you won game 1 with Aggro against their deck 2, which may play again. */
function game2(overrides: Partial<SeriesView> = {}): SeriesView {
  const base = view();
  return view({
    gameNo: 2,
    you: {
      ...base.you,
      wins: 1,
      decks: base.you.decks.map((deck) => (deck.slot === 0 ? { ...deck, won: true, games: 1 } : deck)),
    },
    games: [
      {
        gameNo: 1,
        matchId: "m-1",
        yourSlot: 0,
        opponentSlot: 1,
        youWentFirst: true,
        result: "win",
        reason: "hero-death",
      },
    ],
    ...overrides,
  });
}

beforeEach(() => {
  vi.mocked(getSeries).mockResolvedValue(view());
});

afterEach(() => {
  cleanup();
  vi.resetAllMocks();
  vi.restoreAllMocks();
});

/** Let a read that has been answered reach its handler and clear its in-flight mark. */
async function settleReads(): Promise<void> {
  await act(async () => {
    await new Promise<void>((resolve) => setTimeout(resolve, 0));
  });
}

async function renderSeries(): Promise<void> {
  render(<SeriesRoute seriesId={SERIES_ID} token={TOKEN} />);
  await screen.findByTestId(seriesTestid.score);
  await settle({ ticks: 1 });
}

describe("the series screen", () => {
  it("#6844 a deck named by its place reads its number in the reader's digits", async () => {
    const restore = writeArabicDigits();
    try {
      const base = game2();
      vi.mocked(getSeries).mockResolvedValue({ ...base, games: [{ ...base.games[0]!, yourSlot: 4 }] });
      await renderSeries();
      expect(screen.getByTestId(seriesTestid.opponentDeck(0))).toHaveTextContent(`Deck ${arabicDigits(1)}`);
      expect(screen.getByTestId(seriesTestid.game(1))).toHaveTextContent(`Deck ${arabicDigits(5)}`);
    } finally {
      restore();
    }
  });

  it("R711000 the score, the series line and the history print their counts in the reader's digits", async () => {
    const restore = writeArabicDigits();
    try {
      expect(
        endReasonWords({ endReason: "decided", outcome: "win", ranked: true }, SERIES_WINS_NEEDED, SERIES_MAX_GAMES),
      ).toBe(`You won a game with each of your ${arabicDigits(SERIES_WINS_NEEDED)} decks.`);
      vi.mocked(getSeries).mockResolvedValue(
        game2({ opponent: { ...game2().opponent, wins: 1, decks: [{ slot: 0, won: false }, { slot: 1, won: false }, { slot: 2, won: true }] } }),
      );
      await renderSeries();
      const score = screen.getByTestId(seriesTestid.score);
      expect(score).toHaveTextContent(`You ${arabicDigits(1)} – ${arabicDigits(1)} Opponent`);
      expect(score).toHaveTextContent(`Win with all ${arabicDigits(SERIES_WINS_NEEDED)} decks`);
      expect(score).toHaveTextContent(`game ${arabicDigits(2)} of at most ${arabicDigits(SERIES_MAX_GAMES)}`);
      expect(screen.getByTestId(seriesTestid.game(1))).toHaveTextContent(`Game ${arabicDigits(1)}:`);
    } finally {
      restore();
    }
  });

  it("R336 shows the score, your decks by name with the won one locked, and of the opponent only won decks and whether they picked", async () => {
    vi.mocked(getSeries).mockResolvedValue(
      game2({ opponent: { ...game2().opponent, wins: 1, decks: [{ slot: 0, won: false }, { slot: 1, won: false }, { slot: 2, won: true }] } }),
    );
    await renderSeries();

    expect(vi.mocked(getSeries)).toHaveBeenCalledWith(TOKEN, SERIES_ID);
    const score = screen.getByTestId(seriesTestid.score);
    expect(score).toHaveAttribute("data-you", "1");
    expect(score).toHaveAttribute("data-opponent", "1");
    expect(score).toHaveTextContent("You 1 – 1 Opponent");
    expect(score).toHaveTextContent(`Win with all ${String(SERIES_WINS_NEEDED)} decks`);
    expect(score).toHaveTextContent(`game 2 of at most ${String(SERIES_MAX_GAMES)}`);

    expect(screen.getByTestId(seriesTestid.deck(0))).toHaveAttribute("data-won", "true");
    expect(screen.getByTestId(seriesTestid.deck(0))).toHaveTextContent("won · locked");
    expect(screen.getByTestId(seriesTestid.deck(1))).toHaveAttribute("data-won", "false");
    expect(screen.getByTestId(seriesTestid.pick(0))).toBeDisabled();
    expect(screen.getByTestId(seriesTestid.pick(1))).toBeEnabled();
    expect(screen.getByTestId(seriesTestid.pick(2))).toBeEnabled();

    // The opponent: which decks have won, and whether they have picked. Never a name or a pick.
    expect(screen.getByTestId(seriesTestid.opponentDeck(2))).toHaveAttribute("data-won", "true");
    expect(screen.getByTestId(seriesTestid.opponentDeck(1))).toHaveAttribute("data-won", "false");
    const status = screen.getByTestId(seriesTestid.opponentStatus);
    expect(status).toHaveAttribute("data-picked", "false");
    expect(status).toHaveTextContent("Your opponent is choosing…");
    for (const name of THEIR_SECRET_NAMES) expect(screen.queryByText(new RegExp(name))).toBeNull();

    const game = screen.getByTestId(seriesTestid.game(1));
    expect(game).toHaveAttribute("data-result", "win");
    expect(game).toHaveTextContent("Game 1: Aggro vs their deck 2");
    expect(game).toHaveTextContent("you went first");
  });

  it("R336 tapping the picked deck's row opens its standing words, and a deck that is not picked opens nothing", async () => {
    vi.stubGlobal("innerWidth", 390);
    vi.stubGlobal("innerHeight", 800);
    try {
      const base = view();
      vi.mocked(getSeries).mockResolvedValue(view({ you: { ...base.you, pick: 1 } }));
      await renderSeries();
      expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(1);

      fireEvent.click(screen.getByTestId(seriesTestid.deck(0)));
      expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();

      const picked = screen.getByTestId(seriesTestid.deck(1));
      expect(picked).toHaveAttribute("data-picked", "true");
      expect(picked).toHaveAttribute("title", "Not played yet");
      expect(picked).toHaveTextContent("your pick");
      fireEvent.click(picked);
      // The bubble carries the title's own standing words.
      expect(screen.getByTestId(BADGE_BUBBLE_TESTID)).toHaveTextContent("Not played yet");
      expect(screen.getByTestId(BADGE_BUBBLE_TESTID)).toHaveTextContent(picked.getAttribute("title") ?? "");
      expect(picked).toHaveAttribute("data-open", "true");
      // A second tap on the row closes it, and so does a tap elsewhere.
      fireEvent.click(picked);
      expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
      fireEvent.click(picked);
      fireEvent.pointerDown(document.body);
      expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();

      expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(1);
      expect(vi.mocked(pickSeriesDeck)).not.toHaveBeenCalled();
      expect(vi.mocked(navigate)).not.toHaveBeenCalled();
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("#10604 German nouns keep their capital inside a sentence", async () => {
    setLocaleForTests("de", { "Not played yet": "Noch nicht gespielt" });
    try {
      await renderSeries();
      expect(screen.getByTestId(seriesTestid.deck(0))).toHaveTextContent("Noch nicht gespielt");
    } finally {
      resetLocaleForTests();
    }
  });

  it("R3223000 the screen has one visible h1, the PageTitle, while it loads and once it has loaded", async () => {
    vi.mocked(getSeries).mockResolvedValue(game2());
    render(<SeriesRoute seriesId={SERIES_ID} token={TOKEN} />);
    expectOnePageTitle("Conquest");
    cleanup();
    await renderSeries();
    expectOnePageTitle("Conquest");
  });

  it("R331 says when the opponent has picked, and still not what", async () => {
    vi.mocked(getSeries).mockResolvedValue(view({ opponent: { ...view().opponent, picked: true } }));
    await renderSeries();

    const status = screen.getByTestId(seriesTestid.opponentStatus);
    expect(status).toHaveAttribute("data-picked", "true");
    expect(status).toHaveTextContent("Your opponent has picked");
  });

  it("R331 a deck is chosen, then locked in: only the lock-in sends it, and then the panel waits, sealed", async () => {
    vi.mocked(pickSeriesDeck).mockImplementation((_token, _id, slot) =>
      Promise.resolve(view({ you: { ...view().you, pick: slot } })),
    );
    await renderSeries();

    const picker = screen.getByTestId(seriesTestid.picker);
    expect(picker).toHaveAttribute("data-state", "choosing");
    expect(screen.getByTestId(seriesTestid.lockIn)).toBeDisabled();

    // Choosing is local: nothing is sent, and a second choice replaces the first.
    fireEvent.click(screen.getByTestId(seriesTestid.pick(2)));
    fireEvent.click(screen.getByTestId(seriesTestid.pick(1)));
    expect(screen.getByTestId(seriesTestid.pick(1))).toBeChecked();
    expect(screen.getByTestId(seriesTestid.pick(2))).not.toBeChecked();
    expect(vi.mocked(pickSeriesDeck)).not.toHaveBeenCalled();
    expect(screen.getByTestId(seriesTestid.lockIn)).toHaveTextContent("Lock in Control");

    fireEvent.click(screen.getByTestId(seriesTestid.lockIn));
    await waitFor(() => {
      expect(screen.getByTestId(seriesTestid.picker)).toHaveAttribute("data-state", "waiting");
    });
    expect(vi.mocked(pickSeriesDeck)).toHaveBeenCalledTimes(1);
    expect(vi.mocked(pickSeriesDeck)).toHaveBeenCalledWith(TOKEN, SERIES_ID, 1, 1);
    expect(screen.getByTestId(seriesTestid.picker)).toHaveTextContent("Your opponent is choosing…");
    expect(screen.getByTestId(seriesTestid.picker)).toHaveTextContent("You're playing Control in game 1.");
    expect(screen.getByTestId(seriesTestid.deck(1))).toHaveAttribute("data-picked", "true");
    expect(screen.queryByTestId(seriesTestid.pick(2))).toBeNull();
    expect(screen.queryByTestId(seriesTestid.lockIn)).toBeNull();
  });

  it("R332 a last deck picked for the player is said so, and the panel only waits", async () => {
    const base = view();
    vi.mocked(getSeries).mockResolvedValue(
      view({
        gameNo: 3,
        you: {
          ...base.you,
          wins: 2,
          pick: 2,
          autoPick: true,
          decks: base.you.decks.map((deck) => (deck.slot === 2 ? deck : { ...deck, won: true, games: 1 })),
        },
      }),
    );
    await renderSeries();

    const picker = screen.getByTestId(seriesTestid.picker);
    expect(picker).toHaveAttribute("data-state", "waiting");
    expect(picker).toHaveAttribute("data-auto", "true");
    expect(picker).toHaveTextContent("Ramp is your last deck that hasn't won, so it was picked for you for game 3.");
    expect(screen.queryByTestId(seriesTestid.lockIn)).toBeNull();
  });

  it("a refused pick is shown in the server's words", async () => {
    vi.mocked(pickSeriesDeck).mockRejectedValue(
      new ApiRequestError(409, { code: "conflict", message: "The pick clock has run out for this game." }),
    );
    await renderSeries();
    fireEvent.click(screen.getByTestId(seriesTestid.pick(0)));
    fireEvent.click(screen.getByTestId(seriesTestid.lockIn));

    expect(await screen.findByTestId(seriesTestid.error)).toHaveTextContent("The pick clock has run out for this game.");
  });

  it("#6919 a refused lock-in's alert clears when the deck choice changes, with no new send", async () => {
    vi.mocked(pickSeriesDeck).mockRejectedValue(
      new ApiRequestError(409, { code: "conflict", message: "The pick clock has run out for this game." }),
    );
    await renderSeries();
    fireEvent.click(screen.getByTestId(seriesTestid.pick(0)));
    fireEvent.click(screen.getByTestId(seriesTestid.lockIn));

    expect(await screen.findByTestId(seriesTestid.error)).toHaveTextContent("The pick clock has run out for this game.");
    expect(vi.mocked(pickSeriesDeck)).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByTestId(seriesTestid.pick(1)));
    expect(screen.queryByTestId(seriesTestid.error)).toBeNull();
    expect(vi.mocked(pickSeriesDeck)).toHaveBeenCalledTimes(1);
  });

  it("R333 the pick clock counts down from the server's deadline, on the server's clock", async () => {
    const deviceNow = 5_000_000_000;
    const clock = vi.spyOn(Date, "now").mockReturnValue(deviceNow);
    await renderSeries();

    // The deadline is SERIES_PICK_SECONDS after the server's `now`, whatever this device's clock says.
    const shown = screen.getByTestId(seriesTestid.clock);
    expect(shown).toHaveAttribute("data-seconds", String(SERIES_PICK_SECONDS));
    expect(shown).toHaveTextContent(minuteSecondText(SERIES_PICK_SECONDS));

    const elapsed = 10;
    clock.mockReturnValue(deviceNow + elapsed * MS_PER_SECOND);
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    expect(screen.getByTestId(seriesTestid.clock)).toHaveAttribute(
      "data-seconds",
      String(SERIES_PICK_SECONDS - elapsed),
    );
  });

  it("R338 a game that starts while the player is here opens once, by itself", async () => {
    vi.mocked(pickSeriesDeck).mockResolvedValue(
      view({ status: "playing", pickDeadline: null, currentMatchId: "m-1", you: { ...view().you, pick: 0 } }),
    );
    await renderSeries();
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();

    // The second pick starts the game at once, and the answer says so.
    fireEvent.click(screen.getByTestId(seriesTestid.pick(0)));
    fireEvent.click(screen.getByTestId(seriesTestid.lockIn));
    const open = await screen.findByTestId(seriesTestid.openMatch);
    expect(open).toHaveAttribute("href", "/match/m-1");
    expect(open).toHaveTextContent("Open game 1");
    await waitFor(() => {
      expect(vi.mocked(navigate)).toHaveBeenCalledWith("/match/m-1");
    });
    expect(vi.mocked(navigate)).toHaveBeenCalledTimes(1);
  });

  it("a woken page reads the series again at once, and a game that started while away opens", async () => {
    const visibility = Object.getOwnPropertyDescriptor(document, "visibilityState");
    try {
      await renderSeries();
      expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(1);

      // A hidden tab reads nothing; a visible one reads once; so does the network coming back.
      setVisibility("hidden");
      await settleReads();
      expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(1);
      setVisibility("visible");
      await waitFor(() => {
        expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(2);
      });
      await settleReads();
      expect(vi.mocked(navigate)).not.toHaveBeenCalled();
      window.dispatchEvent(new Event("online"));
      await waitFor(() => {
        expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(3);
      });
      await settleReads();

      // The opponent locked in while the tab slept: the wake finds the game and opens it.
      vi.mocked(getSeries).mockResolvedValue(view({ status: "playing", pickDeadline: null, currentMatchId: "m-1" }));
      setVisibility("visible");
      await waitFor(() => {
        expect(vi.mocked(navigate)).toHaveBeenCalledWith("/match/m-1");
      });
      expect(vi.mocked(navigate)).toHaveBeenCalledTimes(1);
      expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(4);
    } finally {
      if (visibility === undefined) Reflect.deleteProperty(document, "visibilityState");
      else Object.defineProperty(document, "visibilityState", visibility);
    }
  });

  it("R3205000 the series pick keeps reading while the tab is hidden, for the pick clock expires it whichever tab is open (R333)", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const period = SERIES_POLL_SECONDS * MS_PER_SECOND;
    try {
      await renderSeries();
      expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(1);

      setVisibility("hidden");
      await settle({ advance: period });
      expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(2);
      await settle({ advance: period });
      expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(3);
    } finally {
      resetVisibility();
      vi.useRealTimers();
    }
  });

  it("R8986000 the series pick reads on the worker's ticks while the page's timers are held", async () => {
    // The page's interval is faked and never advanced: a long-hidden tab's, as good as stopped.
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const made = fakeWorkers();
    try {
      await renderSeries();
      expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(1);
      const worker = must(made[0], "the pick's worker");
      expect([...worker.waits().values()]).toEqual([SERIES_POLL_SECONDS * MS_PER_SECOND]);

      setVisibility("hidden");
      for (let reads = 2; reads <= 4; reads += 1) {
        worker.tick();
        await settle({ ticks: 5 });
        expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(reads);
      }

      cleanup();
      expect(worker.terminated, "no wait, no worker").toBe(true);
      expect(made).toHaveLength(1);
    } finally {
      cleanup();
      resetVisibility();
      vi.unstubAllGlobals();
      vi.useRealTimers();
    }
  });

  it("a woken read never overlaps another, and its late answer cannot undo a pick or reach a closed screen", async () => {
    const visibility = Object.getOwnPropertyDescriptor(document, "visibilityState");
    const held = (): { read: Promise<SeriesView>; answer: (view: SeriesView) => void } => {
      let answer: (view: SeriesView) => void = () => undefined;
      const read = new Promise<SeriesView>((resolve) => {
        answer = resolve;
      });
      return { read, answer };
    };
    try {
      vi.mocked(pickSeriesDeck).mockImplementation((_token, _id, slot) =>
        Promise.resolve(view({ you: { ...view().you, pick: slot } })),
      );
      const { unmount } = render(<SeriesRoute seriesId={SERIES_ID} token={TOKEN} />);
      await screen.findByTestId(seriesTestid.score);
      await settleReads();
      expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(1);

      // A read is out: more wakes add none.
      const first = held();
      vi.mocked(getSeries).mockReturnValueOnce(first.read);
      setVisibility("visible");
      await settleReads();
      expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(2);
      setVisibility("visible");
      window.dispatchEvent(new Event("online"));
      await settleReads();
      expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(2);

      // The player locks a deck in while that read is out, and its answer, sent before the pick, arrives after.
      fireEvent.click(screen.getByTestId(seriesTestid.pick(0)));
      fireEvent.click(screen.getByTestId(seriesTestid.lockIn));
      await waitFor(() => {
        expect(screen.getByTestId(seriesTestid.picker)).toHaveAttribute("data-state", "waiting");
      });
      first.answer(view());
      await settleReads();
      expect(screen.getByTestId(seriesTestid.picker)).toHaveAttribute("data-state", "waiting");

      // A read that is out when the player leaves is let go: the game it names opens nothing.
      const second = held();
      vi.mocked(getSeries).mockReturnValueOnce(second.read);
      setVisibility("visible");
      await settleReads();
      expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(3);
      unmount();
      second.answer(view({ status: "playing", pickDeadline: null, currentMatchId: "m-1" }));
      await settleReads();
      expect(vi.mocked(navigate)).not.toHaveBeenCalled();

      setVisibility("visible");
      await settleReads();
      expect(vi.mocked(getSeries)).toHaveBeenCalledTimes(3);
    } finally {
      if (visibility === undefined) Reflect.deleteProperty(document, "visibilityState");
      else Object.defineProperty(document, "visibilityState", visibility);
    }
  });

  it("R338 a player who comes back here during a game is offered it, not sent away", async () => {
    vi.mocked(getSeries).mockResolvedValue(view({ status: "playing", pickDeadline: null, currentMatchId: "m-1" }));
    await renderSeries();

    expect(screen.getByTestId(seriesTestid.openMatch)).toHaveAttribute("href", "/match/m-1");
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();
  });

  it("R334 a series is forfeited only between games, and only after a confirm", async () => {
    vi.mocked(forfeitSeries).mockResolvedValue(
      view({
        status: "over",
        pickDeadline: null,
        opponent: { ...view().opponent, wins: 0 },
        result: { outcome: "loss", endReason: "forfeit", ranked: true },
      }),
    );
    await renderSeries();

    fireEvent.click(screen.getByTestId(seriesTestid.forfeit));
    expect(screen.getByTestId(seriesTestid.forfeitConfirm)).toBeInTheDocument();
    // R604: a ranked series' forfeit is a rated loss, and the confirm says so.
    expect(screen.getByRole("alertdialog")).toHaveTextContent("your rating moves as for a loss");
    // R3221000: the safe choice comes first, the act last.
    const answers = screen.getByRole("alertdialog").querySelectorAll("button");
    expect([...answers].map((answer) => answer.getAttribute("data-testid"))).toEqual([
      seriesTestid.forfeitCancel,
      seriesTestid.forfeitConfirm,
    ]);
    fireEvent.click(screen.getByTestId(seriesTestid.forfeitCancel));
    expect(screen.queryByTestId(seriesTestid.forfeitConfirm)).toBeNull();
    expect(vi.mocked(forfeitSeries)).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId(seriesTestid.forfeit));
    fireEvent.click(screen.getByTestId(seriesTestid.forfeitConfirm));
    const result = await screen.findByTestId(seriesTestid.result);
    expect(vi.mocked(forfeitSeries)).toHaveBeenCalledWith(TOKEN, SERIES_ID);
    expect(result).toHaveAttribute("data-outcome", "loss");
    expect(result).toHaveTextContent("You forfeited the series.");
    expect(screen.queryByTestId(seriesTestid.forfeit)).toBeNull();
    cleanup();

    // R604: a room's series is unranked, so the confirm makes no rating claim.
    vi.mocked(getSeries).mockResolvedValue(view({ ranked: false }));
    await renderSeries();
    fireEvent.click(screen.getByTestId(seriesTestid.forfeit));
    expect(screen.getByRole("alertdialog")).toHaveTextContent("Your opponent wins it.");
    expect(screen.getByRole("alertdialog")).not.toHaveTextContent("rating");
    cleanup();

    // During a game there is no forfeit: the game is conceded on the board.
    vi.mocked(getSeries).mockResolvedValue(view({ status: "playing", pickDeadline: null, currentMatchId: "m-1" }));
    await renderSeries();
    expect(screen.queryByTestId(seriesTestid.forfeit)).toBeNull();
    expect(screen.getByText(/concede it on the board/)).toBeInTheDocument();
  });

  it("#7743 forfeit Forfeit wears the danger role, Stay stays quiet", async () => {
    await renderSeries();

    fireEvent.click(screen.getByTestId(seriesTestid.forfeit));
    expect(screen.getByTestId(seriesTestid.forfeitConfirm)).toHaveClass("button-danger");
    expect(screen.getByTestId(seriesTestid.forfeitCancel)).toHaveClass("link-button");
    expect(screen.getByTestId(seriesTestid.forfeitCancel)).not.toHaveClass("button-danger");
    // R3221000: the safe choice still comes first, the act last.
    const answers = screen.getByRole("alertdialog").querySelectorAll("button");
    expect([...answers].map((answer) => answer.getAttribute("data-testid"))).toEqual([
      seriesTestid.forfeitCancel,
      seriesTestid.forfeitConfirm,
    ]);
  });

  it("R262 a finished ranked series shows the result, why it ended and that it counted as one rated game", async () => {
    vi.mocked(getSeries).mockResolvedValue(
      game2({
        status: "over",
        pickDeadline: null,
        you: { ...game2().you, wins: SERIES_WINS_NEEDED },
        result: { outcome: "win", endReason: "decided", ranked: true },
      }),
    );
    await renderSeries();

    const result = screen.getByTestId(seriesTestid.result);
    expect(result).toHaveAttribute("data-outcome", "win");
    expect(result).toHaveTextContent("You won the series");
    expect(result).toHaveTextContent(`You won a game with each of your ${String(SERIES_WINS_NEEDED)} decks.`);
    expect(result).toHaveTextContent("Ranked series: counted as one rated game.");
    expect(screen.getByTestId(seriesTestid.backToPlay)).toHaveAttribute("href", "/play");
    expect(screen.getByTestId(seriesTestid.backToPlay)).toHaveTextContent("Back to Play");
    expect(screen.queryByTestId(seriesTestid.pick(1))).toBeNull();
    expect(screen.queryByTestId(seriesTestid.clock)).toBeNull();
  });

  it("R333 an abandoned series says so and is unrated", async () => {
    vi.mocked(getSeries).mockResolvedValue(
      view({
        status: "over",
        pickDeadline: null,
        result: { outcome: "abandoned", endReason: "abandoned", ranked: false },
      }),
    );
    await renderSeries();

    const result = screen.getByTestId(seriesTestid.result);
    expect(result).toHaveAttribute("data-outcome", "abandoned");
    expect(result).toHaveTextContent("Unrated");
  });

  it("R711000 the hero names the trio size from the engine's LOADOUT_DECKS", async () => {
    await renderSeries();
    expect(screen.getByTestId(seriesTestid.screen)).toHaveTextContent(
      `Win a game with each of your ${formatNumber(LOADOUT_DECKS)} decks.`,
    );
  });

  it("R337 a series Best of 3 decided before Conquest says so, not that every deck won", () => {
    const result = { outcome: "win" as const, endReason: "decided" as const, ranked: false };
    expect(endReasonWords(result, SERIES_WINS_NEEDED, SERIES_MAX_GAMES, { you: 2, opponent: 0 })).toBe(
      "You reached 2 game wins, which took the series under the Best-of-3 rules it began with.",
    );
    expect(endReasonWords(result, SERIES_WINS_NEEDED, SERIES_MAX_GAMES, { you: SERIES_WINS_NEEDED, opponent: 0 })).toBe(
      `You won a game with each of your ${String(SERIES_WINS_NEEDED)} decks.`,
    );
  });

  it("every way a series ends has words", () => {
    const winsNeeded = SERIES_WINS_NEEDED;
    const maxGames = SERIES_MAX_GAMES;
    for (const outcome of ["win", "loss", "draw", "abandoned"] as const) {
      for (const endReason of ["decided", "exhausted", "forfeit", "abandoned"] as const) {
        const words = endReasonWords({ outcome, endReason, ranked: false }, winsNeeded, maxGames);
        expect(words.length).toBeGreaterThan(0);
      }
    }
  });

  it("#2115 shows a panel skeleton until the series answers, then the score and none of the words", async () => {
    render(<SeriesRoute seriesId={SERIES_ID} token={TOKEN} />);

    // Before any await the stubbed read has not answered.
    const loading = screen.getByTestId(seriesTestid.loading);
    expect(loading).toHaveTextContent("Loading the series…");
    expectSkeleton(loading, "panel");
    expect(screen.queryByTestId(seriesTestid.score)).toBeNull();

    await screen.findByTestId(seriesTestid.score);
    await settle({ ticks: 1 });
    expect(screen.queryByTestId(seriesTestid.loading)).toBeNull();
    expect(screen.queryByText("Loading the series…")).toBeNull();
  });

  it("a series that cannot be read says why, in the server's words", async () => {
    vi.mocked(getSeries).mockRejectedValue(new ApiRequestError(404, { code: "not_found", message: "No such series." }));
    render(<SeriesRoute seriesId={SERIES_ID} token={TOKEN} />);

    expect(await screen.findByTestId(seriesTestid.error)).toHaveTextContent("No such series.");
  });

  it("R7364000 a series that didn't load offers Try again, which reads it at once", async () => {
    vi.mocked(getSeries).mockRejectedValueOnce(new ApiUnreachableError(new TypeError("Failed to fetch")));
    render(<SeriesRoute seriesId={SERIES_ID} token={TOKEN} />);

    const root = expectLoadFailed(await screen.findByTestId(seriesTestid.error), "The series didn't load.");
    expect(root).toHaveAttribute("role", "status");
    const reads = vi.mocked(getSeries).mock.calls.length;
    fireEvent.click(screen.getByTestId(seriesTestid.retry));
    // The press reads by itself, a few microtasks later: the next poll is SERIES_POLL_SECONDS away.
    await settle({ ticks: 2 });
    expect(vi.mocked(getSeries).mock.calls.length).toBe(reads + 1);
    await screen.findByTestId(seriesTestid.score);
    expect(screen.queryByTestId(seriesTestid.error)).toBeNull();
  });
});

describe("R9596000 a game of the series", () => {
  it("R9596000 its line and its result read in one language", async () => {
    const base = game2();
    vi.mocked(getSeries).mockResolvedValue({ ...base, games: [{ ...base.games[0]!, result: null }] });
    const { rerender } = render(<SeriesRoute seriesId={SERIES_ID} token={TOKEN} />);
    await screen.findByTestId(seriesTestid.score);
    await settle({ ticks: 1 });
    expectOneLanguage(
      {
        "Game {game}: {deck} vs their deck {theirs} —": "Partida {game}: {deck} contra su mazo {theirs} —",
        "in progress": "en curso",
        "you went first": "empezaste",
      },
      () => {
        rerender(<SeriesRoute seriesId={SERIES_ID} token={TOKEN} />);
        return screen.getByTestId(seriesTestid.game(1)).textContent;
      },
    );
  });
});
