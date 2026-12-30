// #965, §13.9, B41: a co-op replay, read once, stepped with the replay player's controls (a round for a turn)
// and refused in a 1v1 replay's words (R768). The views are fixtures the screen computes nothing from (rule 7).

import { CATALOG } from "@jackioh/cards";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { closeInspect } from "../cards/index.ts";
import { MUSIC_ROTATION_KEY } from "../audio/constants.ts";
import { setMusicPlayerForTests, type MusicPlayer, type MusicRequest } from "../audio/music.ts";
import { loadSoundTables } from "../audio/soundTablesLoader.ts";
import { resetFxSettingsForTests } from "../fx/settings.ts";

// The sound tables load lazily; the music assertions read the shipped ones.
await loadSoundTables();

function recordingPlayer(): MusicPlayer & { requests: MusicRequest[] } {
  const requests: MusicRequest[] = [];
  return {
    requests,
    request: (r: MusicRequest) => {
      requests.push(r);
    },
    playIntro: () => undefined,
    stopIntro: () => undefined,
    playSting: () => undefined,
    stopSting: () => undefined,
    preloadIntros: () => undefined,
    intro: () => null,
    resetResume: () => undefined,
    preload: () => undefined,
    prepare: () => undefined,
    setBusy: () => undefined,
    current: () => null,
    wanted: () => requests.at(-1)?.track ?? null,
    opponentTurn: () => requests.at(-1)?.opponentTurn ?? false,
    log: () => [],
    dispose: () => undefined,
  };
}
import { CatalogContext, lookupFromDefs } from "../game/catalog.ts";
import { ApiRequestError } from "../net/api.ts";
import { getDuosReplay } from "../net/duos.ts";
import { REPLAY_OPEN_ATTEMPTS, REPLAY_PLAY_GAP_MS } from "../replay/config.ts";
import { replayTestid } from "../replay/ReplayPlayer.tsx";
import { REPLAY_FAILURE_TEXT } from "../replay/source.ts";
import { onlineFailure } from "../replay/sources.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { duosView } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { savedReplay } from "../test/savedReplay.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import type { DuosView } from "../wire/generated/DuosView.ts";
import { duosReplayJson } from "./download.ts";
import DuosReplay, { nextRound, openDuosReplay, previousRound, type DuosReplaySteps } from "./DuosReplay.tsx";
import { duosTestid } from "./testids.ts";

vi.mock("../net/duos.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/duos.ts")>();
  return { ...actual, getDuosReplay: vi.fn() };
});

const lookup = lookupFromDefs(CATALOG);
const MATCH = "dm-1";

/** Each step's round: a round holds several steps, as a live game's rounds hold several actions. */
const ROUNDS = [0, 1, 1, 1, 2, 2, 3];
const LAST = ROUNDS.length - 1;
const CONCEDED: DuosView["result"] = { outcome: "win", winner: "b", reason: "concede" };

const STEPS: DuosView[] = ROUNDS.map((round, index) => duosView(round, index === LAST ? CONCEDED : null));

function serve(steps: readonly DuosView[] = STEPS): void {
  vi.mocked(getDuosReplay).mockResolvedValue({ seat: "a1", steps: [...steps] });
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.mocked(getDuosReplay).mockReset();
});

afterEach(async () => {
  cleanup();
  closeInspect();
  // R4606000: run a leaving board's deferred hand-back now, so none leaks into the next test.
  await act(async () => {});
  setMusicPlayerForTests(null);
  vi.useRealTimers();
  window.localStorage.clear();
  __resetSettingsForTests();
  resetFxSettingsForTests();
});

/** Lets the promises the screen waits on settle, without moving the clock. */
async function flush(): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(0);
  });
}

async function advance(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

async function open(onLeave: () => void = vi.fn()): Promise<void> {
  render(
    <CatalogContext.Provider value={lookup}>
      <DuosReplay matchId={MATCH} onLeave={onLeave} />
    </CatalogContext.Provider>,
  );
  await flush();
}

async function press(id: string): Promise<void> {
  fireEvent.click(screen.getByTestId(id));
  await flush();
}

async function key(init: KeyboardEventInit): Promise<void> {
  fireEvent.keyDown(window, init);
  await flush();
}

async function jump(index: number): Promise<void> {
  fireEvent.change(screen.getByTestId(replayTestid.scrubber), { target: { value: String(index) } });
  await flush();
}

function shownStep(): number {
  return Number(screen.getByTestId(duosTestid.replay).getAttribute("data-step"));
}

/** Which mount shows it: it changes on a fresh mount. */
function shownBoard(): number {
  return Number(screen.getByTestId(duosTestid.replay).getAttribute("data-board"));
}

describe("the co-op replay screen", () => {
  it("B41 opens at step 0 with the replay controls, reading the replay once", async () => {
    serve();
    render(
      <CatalogContext.Provider value={lookup}>
        <DuosReplay matchId={MATCH} onLeave={vi.fn()} />
      </CatalogContext.Provider>,
    );
    expect(screen.getByTestId(replayTestid.loading)).toBeInTheDocument();
    expectSkeleton(screen.getByTestId(replayTestid.loading), "panel");
    await flush();
    expect(screen.queryByTestId(replayTestid.loading)).toBeNull();
    expect(screen.queryByText("Loading the replay…")).toBeNull();
    expect(shownStep()).toBe(0);
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent(`Step 1 of ${String(ROUNDS.length)} · Round 0`);
    const toolbar = screen.getByTestId(replayTestid.controls);
    expect(toolbar).toHaveAttribute("role", "toolbar");
    const labels = [...toolbar.querySelectorAll("button")].map((control) => control.getAttribute("aria-label") ?? control.textContent);
    expect(labels).toEqual(["To the start", "Back a turn", "Back a step", "Play", "Forward a step", "Forward a turn", "To the end", "Download JSON"]);
    expect(getDuosReplay).toHaveBeenCalledTimes(1);
    expect(getDuosReplay).toHaveBeenCalledWith(MATCH);

    await press(replayTestid.forwardStep);
    await press(replayTestid.end);
    await press(replayTestid.start);
    expect(getDuosReplay, "the steps are held: no move asks the server again").toHaveBeenCalledTimes(1);
  });

  it("#7058 the readout reads in the reader's digits", async () => {
    const restore = writeArabicDigits();
    try {
      serve();
      await open();
      await press(replayTestid.forwardStep);
      expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent(`Step ${arabicDigits(2)} of ${arabicDigits(7)} · Round ${arabicDigits(1)}`);
    } finally {
      restore();
    }
  });

  it("B41 each control reaches its step, a round standing for a turn", async () => {
    serve();
    await open();
    for (const id of [replayTestid.start, replayTestid.backTurn, replayTestid.backStep]) expect(screen.getByTestId(id), id).toBeDisabled();
    for (const id of [replayTestid.play, replayTestid.forwardStep, replayTestid.forwardTurn, replayTestid.end]) {
      expect(screen.getByTestId(id), id).toBeEnabled();
    }

    await press(replayTestid.forwardStep);
    expect(shownStep()).toBe(1);
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent("Step 2 of 7 · Round 1");
    await press(replayTestid.forwardTurn);
    expect(shownStep(), "the first step of the next round").toBe(4);
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent("Round 2");
    await press(replayTestid.forwardTurn);
    expect(shownStep()).toBe(6);

    for (const id of [replayTestid.play, replayTestid.forwardStep, replayTestid.forwardTurn, replayTestid.end]) {
      expect(screen.getByTestId(id), id).toBeDisabled();
    }
    await press(replayTestid.backStep);
    expect(shownStep()).toBe(5);
    await press(replayTestid.forwardTurn);
    expect(shownStep()).toBe(6);

    await press(replayTestid.backTurn);
    expect(shownStep(), "the start of the round the step is in, or of the one before it").toBe(4);
    await press(replayTestid.backTurn);
    expect(shownStep()).toBe(1);
    await press(replayTestid.backTurn);
    expect(shownStep()).toBe(0);

    await press(replayTestid.end);
    expect(shownStep()).toBe(LAST);
    await press(replayTestid.start);
    expect(shownStep()).toBe(0);
  });

  it("B41 a step forward keeps the board and any other move mounts a fresh one", async () => {
    serve();
    await open();
    const first = shownBoard();
    await press(replayTestid.forwardStep);
    expect(shownBoard(), "a step forward carries the board on").toBe(first);
    await press(replayTestid.forwardStep);
    expect(shownBoard()).toBe(first);
    await press(replayTestid.backStep);
    const afterBack = shownBoard();
    expect(afterBack, "a step back mounts afresh").toBeGreaterThan(first);
    await jump(5);
    expect(shownBoard(), "a jump mounts afresh").toBeGreaterThan(afterBack);
    expect(screen.getByTestId(replayTestid.scrubber), "the controls outlive the board").toBeInTheDocument();
  });

  it("B41 the scrubber jumps to its value", async () => {
    serve();
    await open();
    const scrubber = screen.getByTestId(replayTestid.scrubber);
    expect(scrubber).toHaveAttribute("max", String(LAST));
    await jump(5);
    expect(shownStep()).toBe(5);
    expect(screen.getByTestId(replayTestid.scrubber)).toHaveValue("5");
    await jump(0);
    expect(shownStep()).toBe(0);
  });

  it("B41 the scrubber moves the board when it is let go, not at every tick", async () => {
    serve();
    await open();
    const scrubber = screen.getByTestId(replayTestid.scrubber);
    const board = shownBoard();
    const mounted = screen.getByTestId(duosTestid.board);
    fireEvent.pointerDown(scrubber);
    fireEvent.change(scrubber, { target: { value: "3" } });
    fireEvent.change(scrubber, { target: { value: "5" } });
    await flush();
    expect(scrubber).toHaveValue("5");
    expect(shownStep(), "nothing moved yet").toBe(0);
    expect(shownBoard()).toBe(board);
    expect(screen.getByTestId(duosTestid.board), "the same board, never mounted afresh").toBe(mounted);
    fireEvent.pointerUp(scrubber);
    await flush();
    expect(shownStep()).toBe(5);
    expect(shownBoard(), "mounted exactly once more").toBe(board + 1);
    expect(screen.getByTestId(duosTestid.board)).not.toBe(mounted);
    expect(screen.getByTestId(replayTestid.scrubber), "the controls outlive the board").toBe(scrubber);

    fireEvent.pointerDown(scrubber);
    fireEvent.change(scrubber, { target: { value: "2" } });
    fireEvent.pointerCancel(scrubber);
    await flush();
    expect(shownStep()).toBe(5);
    expect(shownBoard()).toBe(board + 1);
    expect(scrubber).toHaveValue("5");
  });

  it("B41 holds the scrubber and names the target step and round while the board stays", async () => {
    serve();
    await open();
    const target = 5;
    const scrubber = screen.getByTestId(replayTestid.scrubber);
    const board = shownBoard();
    const mounted = screen.getByTestId(duosTestid.board);
    fireEvent.pointerDown(scrubber);
    fireEvent.change(scrubber, { target: { value: String(target) } });
    await flush();
    expect(scrubber).toHaveValue(String(target));
    expect(shownStep(), "nothing moved yet").toBe(0);
    expect(shownBoard()).toBe(board);
    expect(screen.getByTestId(duosTestid.board), "the same board, never mounted afresh").toBe(mounted);
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent(`Step 6 of 7 · Round 2`);
    fireEvent.pointerUp(scrubber);
    await flush();
    expect(shownStep(), "release moves to the held step").toBe(target);
    expect(shownBoard(), "mounted exactly once more").toBe(board + 1);
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent(`Step 6 of 7 · Round 2`);

    // A cancelled hold names the applied step again and moves nothing.
    fireEvent.pointerDown(scrubber);
    fireEvent.change(scrubber, { target: { value: "2" } });
    await flush();
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent(`Step 3 of 7 · Round 1`);
    fireEvent.pointerCancel(scrubber);
    await flush();
    expect(shownStep()).toBe(target);
    expect(shownBoard()).toBe(board + 1);
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent(`Step 6 of 7 · Round 2`);
    expect(scrubber).toHaveValue(String(target));
  });

  it("B41 the arrow keys move a step and shift+arrow a round", async () => {
    serve();
    await open();
    await key({ key: "ArrowRight" });
    expect(shownStep()).toBe(1);
    await key({ key: "ArrowRight" });
    expect(shownStep()).toBe(2);
    await key({ key: "ArrowLeft" });
    expect(shownStep()).toBe(1);
    await key({ key: "ArrowRight", shiftKey: true });
    expect(shownStep(), "the first step of the next round").toBe(4);
    await key({ key: "ArrowRight", shiftKey: true });
    expect(shownStep()).toBe(6);
    await key({ key: "ArrowLeft", shiftKey: true });
    expect(shownStep()).toBe(4);
    await key({ key: "ArrowLeft", shiftKey: true });
    expect(shownStep()).toBe(1);
    await key({ key: "ArrowLeft", shiftKey: true });
    expect(shownStep()).toBe(0);
    await key({ key: "ArrowLeft" });
    expect(shownStep(), "at the start a key goes nowhere").toBe(0);
    await jump(LAST);
    await key({ key: "ArrowRight" });
    await key({ key: "ArrowRight", shiftKey: true });
    expect(shownStep(), "at the end a key goes nowhere").toBe(LAST);
  });

  it("B41 the player leaves a key to the control that has it, and to the browser's own shortcuts", async () => {
    serve();
    await open();
    // The scrubber moves itself with the arrows; the player does not move it twice.
    fireEvent.keyDown(screen.getByTestId(replayTestid.scrubber), { key: "ArrowRight" });
    await flush();
    expect(shownStep()).toBe(0);
    for (const modifier of [{ altKey: true }, { ctrlKey: true }, { metaKey: true }]) {
      await key({ key: "ArrowRight", ...modifier });
      expect(shownStep(), JSON.stringify(modifier)).toBe(0);
    }
    await key({ key: "ArrowUp" });
    expect(shownStep()).toBe(0);
  });

  it("B41 a move that remounts the board gives the pressed control the focus again", async () => {
    serve();
    await open();
    await press(replayTestid.forwardStep);
    expect(shownStep()).toBe(1);
    const forward = screen.getByTestId(replayTestid.backStep);
    forward.focus();
    expect(document.activeElement).toBe(forward);
    await press(replayTestid.backStep);
    expect(shownStep()).toBe(0);
    // The toolbar sits outside the remounted board, so focus stays on the pressed control.
    expect(forward).toBe(screen.getByTestId(replayTestid.backStep));
    expect(document.activeElement).toBe(screen.getByTestId(replayTestid.backStep));
  });

  it("B41 play advances one step per gap and stops at the last step", async () => {
    // Reduced motion drains the board's animations at once, so only the gap is left to wait out.
    writeSettings({ reduceMotion: true });
    serve();
    await open();
    const play = (): HTMLElement => screen.getByTestId(replayTestid.play);
    await press(replayTestid.play);
    expect(play()).toHaveAttribute("aria-pressed", "true");
    expect(play()).toHaveAttribute("aria-label", "Pause");
    await advance(REPLAY_PLAY_GAP_MS - 1);
    expect(shownStep(), "not before the gap").toBe(0);
    await advance(1);
    expect(shownStep()).toBe(1);

    await press(replayTestid.forwardStep);
    expect(play()).toHaveAttribute("aria-pressed", "false");
    await advance(4 * REPLAY_PLAY_GAP_MS);
    expect(shownStep()).toBe(2);

    await jump(LAST - 1);
    await press(replayTestid.play);
    await advance(REPLAY_PLAY_GAP_MS);
    expect(shownStep()).toBe(LAST);
    expect(play()).toHaveAttribute("aria-pressed", "false");
    expect(play()).toBeDisabled();
  });

  it("B41 the last step names the team's result and draws no result panel", async () => {
    serve();
    await open();
    await press(replayTestid.end);
    expect(screen.queryByTestId(duosTestid.result)).toBeNull();
    expect(screen.getByTestId(duosTestid.round)).toHaveTextContent("Your team lost");
    await press(replayTestid.start);
    expect(screen.getByTestId(duosTestid.round)).not.toHaveTextContent("Your team lost");
  });

  it("B41 nothing live is offered on the replay's board", async () => {
    serve();
    await open();
    expect(screen.getByTestId(duosTestid.board)).toBeInTheDocument();
    expect(screen.getByTestId("game")).toHaveAttribute("data-replay", "true");
    expect(screen.queryByTestId(duosTestid.concede)).toBeNull();
    expect(screen.queryByTestId(duosTestid.waiting)).toBeNull();
    expect(screen.queryByTestId(duosTestid.cardActions)).toBeNull();
  });

  it("B41 a refusal reads as a 1v1 replay's does, with the way back", async () => {
    const refusals: { error: ApiRequestError; text: string }[] = [
      { error: new ApiRequestError(410, { code: "gone", message: "expired" }), text: REPLAY_FAILURE_TEXT.expired },
      {
        error: new ApiRequestError(422, {
          code: "replay_unavailable",
          message: "this replay cannot be shown: earlier_patch",
          details: { reason: "earlier_patch" },
        }),
        text: REPLAY_FAILURE_TEXT.earlier_patch,
      },
      {
        error: new ApiRequestError(422, {
          code: "replay_unavailable",
          message: "this replay cannot be shown: rules_changed",
          details: { reason: "rules_changed" },
        }),
        text: REPLAY_FAILURE_TEXT.rules_changed,
      },
    ];
    // R768: an unknown match and a non-participant's read the same, and say it as a 1v1 replay's 404 does.
    const unknown = new ApiRequestError(404, { code: "not_found", message: "no such co-op match" });
    refusals.push({ error: unknown, text: "no such co-op match" });
    expect(onlineFailure(unknown).reason).toBe("error");

    for (const { error, text } of refusals) {
      vi.mocked(getDuosReplay).mockReset().mockRejectedValue(error);
      const onLeave = vi.fn();
      const { unmount } = render(
        <CatalogContext.Provider value={lookup}>
          <DuosReplay matchId={MATCH} onLeave={onLeave} />
        </CatalogContext.Provider>,
      );
      await flush();
      expect(screen.getByTestId(replayTestid.failure), error.code).toHaveTextContent(text);
      expect(screen.queryByTestId(duosTestid.replay)).toBeNull();
      fireEvent.click(screen.getByTestId(replayTestid.back));
      expect(onLeave).toHaveBeenCalledTimes(1);
      unmount();
    }
  });

  it("#1691 a co-op replay that could not be read offers Try again, which reads it again and plays", async () => {
    vi.mocked(getDuosReplay).mockRejectedValueOnce(
      new ApiRequestError(503, { code: "unavailable", message: "the server is unavailable" }),
    );
    serve();
    await open();
    expect(screen.getByTestId(replayTestid.failure)).toHaveTextContent("the server is unavailable");
    expect(screen.getByTestId(replayTestid.retry)).toBeEnabled();
    expect(screen.queryByTestId(duosTestid.replay)).toBeNull();

    await press(replayTestid.retry);
    expect(screen.queryByTestId(replayTestid.failure)).toBeNull();
    expect(screen.queryByTestId(replayTestid.retry)).toBeNull();
    expect(shownStep()).toBe(0);
    expect(getDuosReplay).toHaveBeenCalledTimes(2);
  });

  it("#1691 an expired or refused co-op replay offers no Try again", async () => {
    const refusals = [
      new ApiRequestError(410, { code: "gone", message: "expired" }),
      new ApiRequestError(422, {
        code: "replay_unavailable",
        message: "this replay cannot be shown: earlier_patch",
        details: { reason: "earlier_patch" },
      }),
      new ApiRequestError(422, {
        code: "replay_unavailable",
        message: "this replay cannot be shown: rules_changed",
        details: { reason: "rules_changed" },
      }),
    ];
    for (const error of refusals) {
      vi.mocked(getDuosReplay).mockReset().mockRejectedValue(error);
      const { unmount } = render(
        <CatalogContext.Provider value={lookup}>
          <DuosReplay matchId={MATCH} onLeave={vi.fn()} />
        </CatalogContext.Provider>,
      );
      await flush();
      expect(screen.getByTestId(replayTestid.failure), error.code).toBeInTheDocument();
      expect(screen.queryByTestId(replayTestid.retry), error.message).toBeNull();
      unmount();
    }
  });

  it("B41 the way back is on the board's rail while the replay plays", async () => {
    serve();
    const onLeave = vi.fn();
    await open(onLeave);
    fireEvent.click(screen.getByTestId(replayTestid.back));
    expect(onLeave).toHaveBeenCalledTimes(1);
  });

  it("R4606000 stepping back, scrubbing and jumping rounds keeps the rotation and the wanted track", async () => {
    const player = recordingPlayer();
    setMusicPlayerForTests(player);
    try {
      serve();
      await open();
      const rotation = (): string | null => localStorage.getItem(MUSIC_ROTATION_KEY);
      const baseline = rotation();
      expect(baseline, "opening the co-op replay moves the rotation on").not.toBeNull();
      const wanted = player.wanted();
      expect(wanted, "the replay's board wants a track").not.toBeNull();
      const checkKept = (): void => {
        expect(rotation(), "the rotation after the move").toBe(baseline);
        expect(player.wanted(), "the wanted track after the move").toBe(wanted);
      };
      await press(replayTestid.forwardStep);
      expect(shownStep()).toBe(1);
      checkKept();
      await press(replayTestid.backStep);
      expect(shownStep()).toBe(0);
      checkKept();
      await jump(5);
      expect(shownStep()).toBe(5);
      checkKept();
      await press(replayTestid.backTurn);
      expect(shownStep()).toBe(4);
      checkKept();
      await press(replayTestid.forwardTurn);
      expect(shownStep()).toBe(6);
      // R6234000: the last step is the team game-over folded onto the shown duel: the rotation stays,
      // the defeat track plays, as a 1v1 replay's last step does.
      expect(rotation(), "the rotation on the game-over step").toBe(baseline);
      expect(player.wanted(), "the game-over step wants the defeat track").toBe("defeat");
      const firstGame = player.requests.findIndex((r) => r.track !== null && r.track !== "menu");
      expect(firstGame).toBeGreaterThanOrEqual(0);
      expect(player.requests.slice(firstGame).some((r) => r.track === "menu"), "no menu theme between the moves").toBe(false);
      expect(
        player.requests.filter((r) => r.intro !== null && r.intro !== undefined).length,
        "the match-start sting plays at most once",
      ).toBeLessThanOrEqual(1);
    } finally {
      setMusicPlayerForTests(null);
    }
  });

  it("R3218000 the replay's Back is the top bar's pill, on the failure screen and on the board's rail", async () => {
    vi.mocked(getDuosReplay).mockRejectedValue(new ApiRequestError(410, { code: "gone", message: "expired" }));
    await open();
    expect(screen.getByTestId(replayTestid.failure)).toBeInTheDocument();
    const failed = screen.getByTestId(replayTestid.back);
    expect(failed).toHaveClass("top-bar-button", "top-bar-button--text");
    expect(failed.closest("nav")).toHaveClass("screen-nav");
    cleanup();

    serve();
    await open();
    const played = screen.getByTestId(replayTestid.back);
    expect(played).toHaveClass("top-bar-button", "top-bar-button--text");
    expect(played.closest("nav")).toHaveClass("screen-nav");
  });
});

describe("opening a co-op replay", () => {
  it("B41 a match whose result is still being written is asked again, REPLAY_OPEN_ATTEMPTS times in all", async () => {
    const waits: number[] = [];
    const wait = (ms: number): Promise<void> => {
      waits.push(ms);
      return Promise.resolve();
    };
    const notYet = new ApiRequestError(409, { code: "conflict", message: "this co-op match hasn't finished" });
    serve();
    vi.mocked(getDuosReplay).mockRejectedValueOnce(notYet).mockRejectedValueOnce(notYet);
    const opened = await openDuosReplay(MATCH, wait);
    expect(opened).toEqual(STEPS);
    expect(waits).toEqual([1000, 2000]);

    vi.mocked(getDuosReplay).mockReset().mockRejectedValue(notYet);
    waits.length = 0;
    await expect(openDuosReplay(MATCH, wait)).rejects.toMatchObject({ reason: "error" });
    expect(getDuosReplay).toHaveBeenCalledTimes(REPLAY_OPEN_ATTEMPTS);
    expect(waits).toEqual([1000, 2000, 4000, 4000, 4000, 4000, 4000, 4000, 4000]);
  });

  it("B41 any other refusal rejects after one call, and an empty answer is an error", async () => {
    const wait = vi.fn<(ms: number) => Promise<void>>();
    vi.mocked(getDuosReplay).mockRejectedValue(new ApiRequestError(404, { code: "not_found", message: "no such co-op match" }));
    await expect(openDuosReplay(MATCH, wait)).rejects.toMatchObject({ reason: "error", message: "no such co-op match" });
    expect(getDuosReplay).toHaveBeenCalledTimes(1);
    expect(wait).not.toHaveBeenCalled();

    serve([]);
    await expect(openDuosReplay(MATCH, wait)).rejects.toMatchObject({ reason: "error" });
  });
});

describe("a round standing for a turn", () => {
  const steps = STEPS as unknown as DuosReplaySteps;

  it("B41 nextRound is the first step of a later round, or the last step", () => {
    expect(ROUNDS.map((_, at) => nextRound(steps, at))).toEqual([1, 4, 4, 4, 6, 6, 6]);
  });

  it("B41 previousRound is the first step of the round the step is in, or of the one before it", () => {
    expect(ROUNDS.map((_, at) => previousRound(steps, at))).toEqual([0, 0, 1, 1, 1, 4, 4]);
  });
});

describe("R1242000 Download JSON", () => {
  let saved: File[];

  beforeEach(() => {
    saved = [];
    Object.defineProperty(URL, "createObjectURL", {
      configurable: true,
      value: vi.fn((file: File) => {
        saved.push(file);
        return "blob:jackioh-duos-replay";
      }),
    });
    Object.defineProperty(URL, "revokeObjectURL", { configurable: true, value: vi.fn() });
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("R1242000 a finished replay offers Download JSON in its controls, which saves the seat's views and nothing of the match", async () => {
    vi.mocked(getDuosReplay).mockResolvedValue({
      seat: "a1",
      steps: [...STEPS],
      seed: "duos-seed",
      log: [],
      decks: {},
    } as Awaited<ReturnType<typeof getDuosReplay>>);
    await open();
    const toolbar = screen.getByTestId(replayTestid.controls);
    const button = within(toolbar).getByTestId(duosTestid.replayDownload);
    expect(button).toHaveTextContent("Download JSON");
    fireEvent.click(button);
    // This file uses fake timers, so the clock goes back to real ones before the file is made and read.
    vi.useRealTimers();
    await waitFor(() => expect(saved).toHaveLength(1));
    const file = saved[0];
    if (file === undefined) throw new Error("nothing was saved");
    expect(file.name).toBe("jackioh-duos-replay.json.gz");
    const { text, json } = await savedReplay(file);
    expect(json).toEqual(duosReplayJson(STEPS as unknown as DuosReplaySteps));
    expect(text).not.toContain(MATCH);
    expect(text).not.toContain("duos-seed");
    expect(text).not.toMatch(/"(seed|log|decks|handicaps|state|pings|profileId|username|accountId|matchId)":/u);
  });

  it("R1242000 a replay loading, refused or expired offers no Download JSON", async () => {
    vi.mocked(getDuosReplay).mockReturnValue(new Promise<Awaited<ReturnType<typeof getDuosReplay>>>(() => {}));
    render(
      <CatalogContext.Provider value={lookup}>
        <DuosReplay matchId={MATCH} onLeave={vi.fn()} />
      </CatalogContext.Provider>,
    );
    expect(screen.getByTestId(replayTestid.loading)).toBeInTheDocument();
    expect(screen.queryByTestId(duosTestid.replayDownload)).toBeNull();
    cleanup();

    const refusals: ApiRequestError[] = [
      new ApiRequestError(410, { code: "gone", message: "expired" }),
      new ApiRequestError(422, {
        code: "replay_unavailable",
        message: "this replay cannot be shown: earlier_patch",
        details: { reason: "earlier_patch" },
      }),
      new ApiRequestError(404, { code: "not_found", message: "no such co-op match" }),
    ];
    for (const error of refusals) {
      vi.mocked(getDuosReplay).mockReset().mockRejectedValue(error);
      const onLeave = vi.fn();
      const { unmount } = render(
        <CatalogContext.Provider value={lookup}>
          <DuosReplay matchId={MATCH} onLeave={onLeave} />
        </CatalogContext.Provider>,
      );
      await flush();
      expect(screen.getByTestId(replayTestid.failure), error.code).toBeInTheDocument();
      expect(screen.queryByTestId(duosTestid.replayDownload)).toBeNull();
      unmount();
    }
  });
});
