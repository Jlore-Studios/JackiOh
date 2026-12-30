// The replay player (#511) over a fake source of one seeded game's steps (`test/replay.ts`), the player's
// own contract: no log, seed or state reaches it. The rail's modifier list follows the step on the board (R169).

import { CATALOG } from "@jackioh/cards";
import { REPLAY_PAGE_STEPS } from "@jackioh/engine/config";
import type { ReplayStep } from "@jackioh/engine";
import type { CardView, PendingOption, PendingView, PlayerView, SideView } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { INSPECT_HOVER, closeInspect } from "../cards/index.ts";
import { HOVER_DELAY_MS } from "../cards/inspect/index.ts";
import { resetFxSettingsForTests, setFxSettings } from "../fx/settings.ts";
import { ANIMATIONS, newEventsSince } from "../game/animations.ts";
import { CatalogContext, lookupFromDefs } from "../game/catalog.ts";
import { testid } from "../game/contract.ts";
import Game from "../game/Game.tsx";
import { modifierListTestid } from "../game/ModifierList.tsx";
import { revealTestid } from "../game/reveal.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { opponentModifiers, pendingFor, waitingPending, yourModifiers } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { stubPhonePortrait } from "../test/phoneBar.ts";
import { fakeReplaySource, firstBeatStep, foldedReplaySteps } from "../test/replay.ts";
import type { FakeReplaySource } from "../test/replay.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { expectOnePageTitle } from "../test/pageTitle.ts";
import { REPLAY_PLAY_GAP_MS } from "./config.ts";
import { exportGif } from "./gif/export.ts";
import type { GifExportResult } from "./gif/export.ts";
import ReplayPlayer, { replayTestid } from "./ReplayPlayer.tsx";
import { gifTestid } from "./ShareGif.tsx";
import { REPLAY_FAILURE_TEXT, ReplayFailure } from "./source.ts";
import { MUSIC_ROTATION_KEY } from "../audio/constants.ts";
import { setMusicPlayerForTests, type MusicPlayer, type MusicRequest } from "../audio/music.ts";
import { loadSoundTables } from "../audio/soundTablesLoader.ts";

// The sound tables load lazily; the music assertions read the shipped ones.
await loadSoundTables();

// #6598: the shared-opening test makes the last turn's GIF without the real encoder.
vi.mock("./gif/export.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./gif/export.ts")>();
  return { ...actual, exportGif: vi.fn(), canShareFile: vi.fn(), shareGif: vi.fn() };
});
const exporting = vi.mocked(exportGif);
const GIF_FILE = new File([Uint8Array.from([0x47, 0x49, 0x46])], "jackioh-replay-last.gif", { type: "image/gif" });
const READY: GifExportResult = { kind: "ready", file: GIF_FILE, attempt: { preset: "landscape", fps: 10 } };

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

const steps = foldedReplaySteps();
const LAST = steps.length - 1;
const TURN_STARTS = steps.flatMap((step, index) => (index === 0 || steps[index - 1]?.turn !== step.turn ? [index] : []));
const lookup = lookupFromDefs(CATALOG);

/** The cards of a hand: the viewer's own always, the opponent's once the game is over (R434). */
function cardsOf(hand: SideView["hand"]): CardView[] {
  return Array.isArray(hand) ? hand : [];
}

beforeEach(() => {
  vi.useFakeTimers();
  localStorage.clear();
  exporting.mockReset();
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

/** Settles a move's promises without moving the clock. */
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

async function open(
  source: FakeReplaySource = fakeReplaySource(steps),
  onLeave: () => void = vi.fn(),
  opponentLabel?: string,
): Promise<FakeReplaySource> {
  render(
    <CatalogContext.Provider value={lookup}>
      <ReplayPlayer source={source} onLeave={onLeave} {...(opponentLabel === undefined ? {} : { opponentLabel })} />
    </CatalogContext.Provider>,
  );
  await flush();
  return source;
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
  return Number(screen.getByTestId(replayTestid.player).getAttribute("data-step"));
}

function shownBoard(): number {
  return Number(screen.getByTestId(replayTestid.player).getAttribute("data-board"));
}

function gaps(): number {
  return document.querySelectorAll('[data-event="gap"]').length;
}

describe("the replay player", () => {
  it("#7058 the readout reads in the reader's digits", async () => {
    const restore = writeArabicDigits();
    try {
      render(
        <CatalogContext.Provider value={lookup}>
          <ReplayPlayer source={fakeReplaySource(steps)} onLeave={vi.fn()} />
        </CatalogContext.Provider>,
      );
      await flush();
      expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent(
        `Step ${arabicDigits(1)} of ${arabicDigits(steps.length.toLocaleString("en"))} · Turn ${arabicDigits(String(steps[0]?.turn))}`,
      );
    } finally {
      restore();
    }
  });

  it("opens on the first step and reads its readout", async () => {
    render(
      <CatalogContext.Provider value={lookup}>
        <ReplayPlayer source={fakeReplaySource(steps)} onLeave={vi.fn()} />
      </CatalogContext.Provider>,
    );
    expect(screen.getByTestId(replayTestid.loading)).toBeInTheDocument();
    expectSkeleton(screen.getByTestId(replayTestid.loading), "panel");
    await flush();
    expect(screen.queryByTestId(replayTestid.loading)).toBeNull();
    expect(screen.queryByText("Loading the replay…")).toBeNull();
    expect(shownStep()).toBe(0);
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent(`Step 1 of ${String(steps.length)} · Turn ${String(steps[0]?.turn)}`);
    const toolbar = screen.getByTestId(replayTestid.controls);
    expect(toolbar).toHaveAttribute("role", "toolbar");
    const labels = [...toolbar.querySelectorAll("button")].map((control) => control.getAttribute("aria-label"));
    expect(labels).toEqual(["To the start", "Back a turn", "Back a step", "Play", "Forward a step", "Forward a turn", "To the end"]);
    expect(TURN_STARTS.length, "the folded game spans enough turns").toBeGreaterThanOrEqual(3);
  });

  it("R3223000 the player has one visible h1, the PageTitle, in its Back bar", async () => {
    await open();
    expectOnePageTitle("Replays");
  });

  it("each control reaches the expected step", async () => {
    await open();
    const ids = {
      backs: [replayTestid.start, replayTestid.backTurn, replayTestid.backStep],
      forwards: [replayTestid.play, replayTestid.forwardStep, replayTestid.forwardTurn, replayTestid.end],
    };
    const [, second = 0, third = 0] = TURN_STARTS;

    for (const id of ids.backs) expect(screen.getByTestId(id), id).toBeDisabled();
    for (const id of ids.forwards) expect(screen.getByTestId(id), id).toBeEnabled();

    await press(replayTestid.forwardStep);
    expect(shownStep()).toBe(1);
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent(`Step 2 of ${String(steps.length)}`);
    for (const id of ids.backs) expect(screen.getByTestId(id), id).toBeEnabled();

    await press(replayTestid.forwardTurn);
    expect(shownStep()).toBe(second);
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent(`Turn ${String(steps[second]?.turn)}`);
    await press(replayTestid.forwardTurn);
    expect(shownStep()).toBe(third);

    // Two steps into that turn: back a turn is its own first step, and again the turn before's.
    await press(replayTestid.forwardStep);
    await press(replayTestid.forwardStep);
    expect(shownStep()).toBe(third + 2);
    await press(replayTestid.backTurn);
    expect(shownStep()).toBe(third);
    await press(replayTestid.backTurn);
    expect(shownStep()).toBe(second);

    await press(replayTestid.backStep);
    expect(shownStep()).toBe(second - 1);
    await press(replayTestid.start);
    expect(shownStep()).toBe(0);

    await press(replayTestid.end);
    expect(shownStep()).toBe(LAST);
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent(`Step ${String(steps.length)} of ${String(steps.length)}`);
    for (const id of ids.forwards) expect(screen.getByTestId(id), id).toBeDisabled();
    for (const id of ids.backs) expect(screen.getByTestId(id), id).toBeEnabled();

    await press(replayTestid.backStep);
    expect(shownStep()).toBe(LAST - 1);
    await press(replayTestid.forwardTurn);
    expect(shownStep()).toBe(LAST);
  });

  it("the scrubber jumps to its value", async () => {
    await open();
    const scrubber = screen.getByTestId(replayTestid.scrubber);
    expect(scrubber).toHaveAttribute("min", "0");
    expect(scrubber).toHaveAttribute("max", String(LAST));
    expect(scrubber).toHaveValue(String(0));
    await jump(20);
    expect(shownStep()).toBe(20);
    expect(scrubber).toHaveValue("20");
    await jump(5);
    expect(shownStep()).toBe(5);
    await jump(LAST);
    expect(shownStep()).toBe(LAST);
  });

  it("the scrubber moves the board when it is let go, not at every tick, and a move keeps focus on its control", async () => {
    await open();
    const scrubber = screen.getByTestId(replayTestid.scrubber);
    const board = shownBoard();
    fireEvent.pointerDown(scrubber);
    fireEvent.change(scrubber, { target: { value: "7" } });
    fireEvent.change(scrubber, { target: { value: "20" } });
    await flush();
    expect(scrubber, "the same scrubber, still under the pointer").toBe(screen.getByTestId(replayTestid.scrubber));
    expect(scrubber).toHaveValue("20");
    expect(shownStep(), "nothing moved yet").toBe(0);
    expect(shownBoard()).toBe(board);
    fireEvent.pointerUp(scrubber);
    await flush();
    expect(shownStep()).toBe(20);
    expect(screen.getByTestId(replayTestid.scrubber)).toHaveValue("20");

    // A jump makes a new board; the control that made it gets the focus again.
    const forward = screen.getByTestId(replayTestid.backStep);
    forward.focus();
    expect(document.activeElement).toBe(forward);
    await press(replayTestid.backStep);
    expect(shownStep()).toBe(19);
    expect(screen.getByTestId(replayTestid.backStep)).not.toBe(forward);
    expect(document.activeElement).toBe(screen.getByTestId(replayTestid.backStep));
  });

  it("holds the scrubber and names the target step and turn while the board stays", async () => {
    await open();
    // The opening fetch holds the first two pages, and the folded game's second turn starts within them.
    const [, target = 0] = TURN_STARTS;
    const scrubber = screen.getByTestId(replayTestid.scrubber);
    const board = shownBoard();
    fireEvent.pointerDown(scrubber);
    fireEvent.change(scrubber, { target: { value: String(target) } });
    await flush();
    expect(scrubber).toHaveValue(String(target));
    expect(shownStep(), "nothing moved yet").toBe(0);
    expect(shownBoard()).toBe(board);
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent(
      `Step ${String(target + 1)} of ${String(steps.length)} · Turn ${String(steps[target]?.turn)}`,
    );
    fireEvent.pointerUp(scrubber);
    await flush();
    expect(shownStep(), "release moves to the held step").toBe(target);
    expect(shownBoard(), "mounted exactly once more").toBe(board + 1);
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent(
      `Step ${String(target + 1)} of ${String(steps.length)} · Turn ${String(steps[target]?.turn)}`,
    );
  });

  it("holds the scrubber past the pages in memory and names the target step with no turn", async () => {
    const source = await open();
    const read = [...source.calls];
    const readout = (): string | null => screen.getByTestId(replayTestid.readout).textContent;
    expect(LAST, "the last step is past the first two pages").toBeGreaterThanOrEqual(2 * REPLAY_PAGE_STEPS);
    const scrubber = screen.getByTestId(replayTestid.scrubber);
    fireEvent.pointerDown(scrubber);
    fireEvent.change(scrubber, { target: { value: String(LAST) } });
    await flush();
    expect(shownStep(), "nothing moved yet").toBe(0);
    expect(readout()).toBe(`Step ${String(steps.length)} of ${String(steps.length)}`);
    expect(source.calls, "a preview fetches nothing").toEqual(read);
    fireEvent.pointerUp(scrubber);
    await flush();
    expect(shownStep()).toBe(LAST);
    expect(readout()).toBe(`Step ${String(steps.length)} of ${String(steps.length)} · Turn ${String(steps[LAST]?.turn)}`);
  });

  it("a toolbar remounted mid-hold drops the preview, so the readout names the applied step", async () => {
    await open();
    const scrubber = screen.getByTestId(replayTestid.scrubber);
    await key({ key: "ArrowRight" });
    await key({ key: "ArrowRight" });
    fireEvent.pointerDown(scrubber);
    fireEvent.change(scrubber, { target: { value: "7" } });
    await flush();
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent("Step 8 of");
    // A step back mounts a fresh board, and the toolbar in its rail with it.
    await key({ key: "ArrowLeft" });
    expect(screen.getByTestId(replayTestid.scrubber)).not.toBe(scrubber);
    expect(shownStep()).toBe(1);
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent("Step 2 of");
    await key({ key: "ArrowRight" });
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent("Step 3 of");
  });

  it("the arrow keys move a step and shift+arrow a turn", async () => {
    await open();
    const [, second = 0, third = 0] = TURN_STARTS;
    await key({ key: "ArrowRight" });
    expect(shownStep()).toBe(1);
    await key({ key: "ArrowRight" });
    expect(shownStep()).toBe(2);
    await key({ key: "ArrowLeft" });
    expect(shownStep()).toBe(1);
    await key({ key: "ArrowRight", shiftKey: true });
    expect(shownStep()).toBe(second);
    await key({ key: "ArrowRight", shiftKey: true });
    expect(shownStep()).toBe(third);
    await key({ key: "ArrowLeft", shiftKey: true });
    expect(shownStep()).toBe(second);
    await key({ key: "ArrowLeft", shiftKey: true });
    await key({ key: "ArrowLeft" });
    await key({ key: "ArrowLeft" });
    expect(shownStep()).toBe(0);
    await key({ key: "ArrowLeft" });
    expect(shownStep()).toBe(0);
    await jump(LAST);
    await key({ key: "ArrowRight" });
    await key({ key: "ArrowRight", shiftKey: true });
    expect(shownStep()).toBe(LAST);
  });

  it("leaves a key to the control that has it, and to the browser's own shortcuts", async () => {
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

  it("play advances one step per gap at the effects speed and pause stops it", async () => {
    // Reduced motion drains the animations of a step with no causes at once (R8519003).
    writeSettings({ reduceMotion: true });
    await open(fakeReplaySource(steps.map((step) => ({ ...step, view: { ...step.view, causes: [] } }))));
    // Looked up each time: a jump mounts the board, and its controls, afresh.
    const play = (): HTMLElement => screen.getByTestId(replayTestid.play);
    expect(play()).toHaveAttribute("aria-pressed", "false");
    await press(replayTestid.play);
    expect(play()).toHaveAttribute("aria-pressed", "true");
    expect(play()).toHaveAttribute("aria-label", "Pause");

    await advance(REPLAY_PLAY_GAP_MS - 1);
    expect(shownStep(), "not before the gap").toBe(0);
    await advance(1);
    expect(shownStep()).toBe(1);
    await advance(REPLAY_PLAY_GAP_MS);
    expect(shownStep()).toBe(2);

    act(() => {
      setFxSettings({ speed: 2 });
    });
    await advance(REPLAY_PLAY_GAP_MS / 2 - 1);
    expect(shownStep()).toBe(2);
    await advance(1);
    expect(shownStep()).toBe(3);
    await advance(REPLAY_PLAY_GAP_MS / 2);
    expect(shownStep()).toBe(4);

    await press(replayTestid.play);
    expect(play()).toHaveAttribute("aria-pressed", "false");
    await advance(4 * REPLAY_PLAY_GAP_MS);
    expect(shownStep(), "paused").toBe(4);

    await press(replayTestid.play);
    await press(replayTestid.forwardStep);
    expect(shownStep()).toBe(5);
    expect(play()).toHaveAttribute("aria-pressed", "false");
    await advance(4 * REPLAY_PLAY_GAP_MS);
    expect(shownStep()).toBe(5);

    await jump(LAST - 1);
    await press(replayTestid.play);
    await advance(REPLAY_PLAY_GAP_MS / 2);
    expect(shownStep()).toBe(LAST);
    expect(play()).toHaveAttribute("aria-pressed", "false");
    expect(play()).toBeDisabled();
  });

  it("play waits for the board's animation before it starts the next step", async () => {
    const animated = firstAnimatedStep();
    await open();
    await jump(animated - 1);
    await press(replayTestid.play);
    // The step forward is taken at the gap; its animation then holds the one after.
    await advance(REPLAY_PLAY_GAP_MS);
    expect(shownStep()).toBe(animated);
    expect(screen.getByTestId("animation-queue")).toBeInTheDocument();
    await advance(REPLAY_PLAY_GAP_MS);
    expect(shownStep(), "the animation is still in flight").toBe(animated);
  });

  it("R8519003 under reduced motion play waits for a step's cause beat, then goes on", async () => {
    writeSettings({ reduceMotion: true });
    const beat = firstBeatStep(steps);
    await open();
    await jump(beat - 1);
    await press(replayTestid.play);
    await advance(REPLAY_PLAY_GAP_MS);
    expect(shownStep()).toBe(beat);
    await advance(REPLAY_PLAY_GAP_MS);
    expect(shownStep(), "the cause is still held up").toBe(beat);
    // The beats end, and Play counts its gap from there.
    await advance(10_000);
    expect(shownStep()).toBe(beat);
    await advance(REPLAY_PLAY_GAP_MS - 1);
    expect(shownStep(), "not before the gap").toBe(beat);
    await advance(1);
    expect(shownStep()).toBe(beat + 1);
  });

  it("#6598 arrow keys do nothing before the opening step lands", async () => {
    let release!: () => void;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    const base = fakeReplaySource(steps);
    const held: FakeReplaySource = {
      total: base.total,
      calls: base.calls,
      page: (from, count) => gate.then(() => base.page(from, count)),
    };
    render(
      <CatalogContext.Provider value={lookup}>
        <ReplayPlayer source={held} onLeave={vi.fn()} />
      </CatalogContext.Provider>,
    );
    await flush();
    expect(screen.getByTestId(replayTestid.loading)).toBeInTheDocument();

    // Shift+Left while loading leaves the event to the browser and moves nothing.
    let canceled = true;
    await act(async () => {
      canceled = !fireEvent.keyDown(window, { key: "ArrowLeft", shiftKey: true });
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(canceled).toBe(false);
    expect(screen.getByTestId(replayTestid.loading)).toBeInTheDocument();

    release();
    await flush();
    expect(screen.queryByTestId(replayTestid.loading)).toBeNull();
    expect(shownStep()).toBe(0);
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent(`Step 1 of ${String(steps.length)}`);
  });

  it("#6598 arrow keys during loading do not steal the shared opening", async () => {
    exporting.mockResolvedValue(READY);
    const lastTurn = steps.flatMap((step) => (step.turn === steps[LAST]?.turn ? [step.step] : []));
    for (const init of [{ key: "ArrowRight" }, { key: "ArrowRight", shiftKey: true }]) {
      exporting.mockClear();
      let release!: () => void;
      const gate = new Promise<void>((resolve) => {
        release = resolve;
      });
      const base = fakeReplaySource(steps);
      const held: FakeReplaySource = {
        total: base.total,
        calls: base.calls,
        page: (from, count) => gate.then(() => base.page(from, count)),
      };
      render(
        <CatalogContext.Provider value={lookup}>
          <ReplayPlayer source={held} onLeave={vi.fn()} start="last" shareOnOpen />
        </CatalogContext.Provider>,
      );
      await flush();
      expect(screen.getByTestId(replayTestid.loading)).toBeInTheDocument();
      await key(init);
      expect(screen.getByTestId(replayTestid.loading)).toBeInTheDocument();

      release();
      for (let settled = 0; settled < 10 && exporting.mock.calls.length === 0; settled += 1) {
        await flush();
      }
      expect(screen.queryByTestId(replayTestid.loading)).toBeNull();
      expect(shownStep()).toBe(LAST);
      expect(exporting).toHaveBeenCalledTimes(1);
      expect((exporting.mock.calls[0]?.[0].clip ?? []).map((step) => step.step)).toEqual(lastTurn);
      cleanup();
    }
  });

  it("#6598 pausing drops a step still being fetched", async () => {
    // Reduced motion leaves only the cause beats to wait for (R8519003).
    writeSettings({ reduceMotion: true });
    let release!: () => void;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    const base = fakeReplaySource(steps);
    // Page 0 opens at once; the next is held back until the test releases it.
    const held: FakeReplaySource = {
      total: base.total,
      calls: base.calls,
      page: (from, count) => (from === 0 ? base.page(from, count) : gate.then(() => base.page(from, count))),
    };
    render(
      <CatalogContext.Provider value={lookup}>
        <ReplayPlayer source={held} onLeave={vi.fn()} />
      </CatalogContext.Provider>,
    );
    await flush();
    expect(shownStep()).toBe(0);
    await jump(15);
    expect(shownStep()).toBe(15);
    // Let step 15's animations drain, so Play's timer starts at the gap below.
    await advance(10_000);

    await press(replayTestid.play);
    // The gap fires show(16) while its page is still held back.
    await advance(REPLAY_PLAY_GAP_MS);
    expect(screen.queryByTestId(replayTestid.player)).toBeInTheDocument();
    expect(shownStep(), "the step is still being fetched").toBe(15);
    await press(replayTestid.play);
    expect(screen.getByTestId(replayTestid.play)).toHaveAttribute("aria-pressed", "false");

    release();
    await flush();
    expect(shownStep(), "the late step is dropped").toBe(15);
    expect(screen.queryByTestId(replayTestid.failure)).toBeNull();
    expect(screen.getByTestId(replayTestid.readout)).toHaveTextContent(`Step 16 of ${String(steps.length)}`);
  });
});

/** The first step from the third on whose own events animate. */
function firstAnimatedStep(): number {
  const found = steps.findIndex(
    (step, index) =>
      index >= 3 &&
      newEventsSince(steps[index - 1]?.view.events ?? [], step.view.events).some((event) => ANIMATIONS[event.type].durationMs > 0),
  );
  if (found < 0) throw new Error("no step of the folded game animates");
  return found;
}

describe("the board a replay draws", () => {
  it("the board offers no legal action or glow, any prompt only to look at, and clicks change nothing", async () => {
    await open();
    const quiet = (): void => {
      // R2211000: a prompt is drawn on a replay, read-only; none of it can be answered.
      expect(screen.queryByTestId("prompt-submit")).toBeNull();
      for (const modal of screen.queryAllByTestId("prompt-modal")) {
        expect(modal.hasAttribute("data-read-only") || modal.hasAttribute("data-prompt-waiting")).toBe(true);
      }
      expect(document.querySelector("[data-glow]")).toBeNull();
      expect(document.querySelector('[data-legal="true"]')).toBeNull();
      expect(screen.getByTestId(testid.endTurn)).toBeDisabled();
    };
    // Step 0 is the mulligan, which a live board answers with a prompt.
    expect(steps[0]?.view.pending).not.toBeNull();
    quiet();
    expect(screen.getByTestId("game")).toHaveAttribute("data-replay", "true");

    // A step where the viewer holds the turn and a hand.
    const mine = steps.findIndex(
      (step) => step.view.pending === null && step.view.active === step.view.viewer && cardsOf(step.view.you.hand).length > 0,
    );
    expect(mine, "the folded game has a step to play from").toBeGreaterThan(0);
    await jump(mine);
    expect(screen.queryByTestId("prompt-scrim")).toBeNull();
    quiet();

    const board = screen.getByTestId("game");
    const before = board.innerHTML;
    const hand = cardsOf(steps[mine]?.view.you.hand ?? { count: 0 })[0];
    if (hand === undefined) throw new Error("no card in hand");
    for (const id of [testid.handCard(hand.instanceId), testid.endTurn, testid.power, testid.concede, testid.hero("you"), testid.hero("opponent")]) {
      const target = screen.queryByTestId(id);
      if (target !== null) fireEvent.click(target);
    }
    await flush();
    expect(shownStep()).toBe(mine);
    quiet();
    expect(screen.queryByTestId(testid.concedeDialog)).toBeNull();
    // A click only lifts the card it touched in hand: a look and not a move.
    expect(board.innerHTML.replaceAll(' data-lifted="true"', "")).toBe(before);

    fireEvent.pointerEnter(screen.getByTestId(testid.handCard(hand.instanceId)), { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(HOVER_DELAY_MS);
    });
    expect(screen.getByTestId(INSPECT_HOVER)).toBeInTheDocument();
  });

  it("R3976000 each hero wears its seat's portrait from the source and opens no emote menu; a source with none draws vanilla", async () => {
    const viewer = steps[0]?.view.viewer ?? "p1";
    const portraits = viewer === "p1" ? { p1: "gary", p2: "shredder" } as const : { p1: "shredder", p2: "gary" } as const;
    await open({ ...fakeReplaySource(steps), portraits: () => portraits });
    const portraitOf = (side: "you" | "opponent"): string | null =>
      screen.getByTestId(testid.hero(side)).querySelector(".hero-portrait")?.getAttribute("data-portrait") ?? null;
    expect([portraitOf("you"), portraitOf("opponent")]).toEqual(["gary", "shredder"]);

    // No menu opens, by a click or by the portrait's button, which is not there.
    for (const side of ["you", "opponent"] as const) {
      fireEvent.click(screen.getByTestId(testid.hero(side)));
      await flush();
    }
    expect(screen.queryByTestId("emote-menu")).toBeNull();
    expect(screen.queryByTestId("emote-mute-menu")).toBeNull();
    expect(document.querySelector(".hero-portrait-open")).toBeNull();
    await press(replayTestid.forwardStep);
    expect([portraitOf("you"), portraitOf("opponent")]).toEqual(["gary", "shredder"]);

    cleanup();
    await open();
    expect([portraitOf("you"), portraitOf("opponent")]).toEqual(["vanilla", "vanilla"]);
  });

  it("a step forward runs the animation queue; back and a jump remount without animating and the log reports no gap", async () => {
    const animated = firstAnimatedStep();
    await open();
    if (animated - 1 > 0) await jump(animated - 1);
    const board = shownBoard();
    expect(screen.queryByTestId("animation-queue")).toBeNull();

    await press(replayTestid.forwardStep);
    expect(shownStep()).toBe(animated);
    expect(shownBoard()).toBe(board);
    expect(screen.getByTestId("animation-queue")).toBeInTheDocument();
    await advance(10_000);
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    expect(gaps()).toBe(0);
    expect(document.querySelectorAll("[data-event]").length, "the log has lines to read").toBeGreaterThan(0);

    await press(replayTestid.backStep);
    expect(shownStep()).toBe(animated - 1);
    expect(shownBoard()).toBe(board + 1);
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    expect(gaps()).toBe(0);
    expect(document.querySelectorAll("[data-event]").length).toBeGreaterThan(0);

    await jump(LAST);
    expect(shownBoard()).toBe(board + 2);
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    expect(gaps()).toBe(0);
    await jump(animated);
    expect(shownBoard()).toBe(board + 3);
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    expect(gaps()).toBe(0);

    await press(replayTestid.forwardStep);
    expect(shownBoard()).toBe(board + 3);
  });

  it("a board handed an older view reads it as a gap, which is why a step back remounts it", () => {
    // Two steps whose event windows share nothing: the later is shown, then the earlier is handed over.
    let pair: [number, number] | null = null;
    for (let later = 1; later < steps.length && pair === null; later += 1) {
      const earlier = later - 1;
      const events = steps[earlier]?.view.events ?? [];
      if (events.length > 0 && newEventsSince(steps[later]?.view.events ?? [], events).length === events.length) pair = [earlier, later];
    }
    if (pair === null) throw new Error("no step of the folded game follows one whose events it shares none of");
    const [earlier, later] = pair;
    const board = (index: number) => (
      <CatalogContext.Provider value={lookup}>
        <Game view={steps[index]?.view as PlayerView} legal={[]} onAction={vi.fn()} replay />
      </CatalogContext.Provider>
    );
    const { rerender } = render(board(later));
    expect(gaps()).toBe(0);
    rerender(board(earlier));
    // The board takes the older view once its queue has played the events it takes for new.
    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    expect(gaps()).toBe(1);
  });

  it("the final step shows both hands", async () => {
    await open();
    await press(replayTestid.end);
    expect(shownStep()).toBe(LAST);
    const view = steps[LAST]?.view;
    if (view === undefined) throw new Error("no last step");
    const theirs = cardsOf(view.opponent.hand);
    const yours = cardsOf(view.you.hand);
    expect(theirs.length, "the opponent's hand is shown, and holds cards").toBeGreaterThan(0);
    expect(yours.length, "the viewer holds cards at the end").toBeGreaterThan(0);

    expect(screen.getByTestId(testid.result)).toBeInTheDocument();
    for (const card of theirs) expect(screen.getByTestId(revealTestid.handCard(card.instanceId))).toBeInTheDocument();
    for (const card of yours) expect(screen.getByTestId(testid.handCard(card.instanceId))).toBeInTheDocument();
  });
});

/** `steps` with no modifier live on either side but at step `at`, where both carry R169's fixture badges. */
function withModifiersAt(at: number): ReplayStep[] {
  return steps.map((step, index) => ({
    ...step,
    view: {
      ...step.view,
      you: { ...step.view.you, modifiers: index === at ? yourModifiers : [] },
      opponent: { ...step.view.opponent, modifiers: index === at ? opponentModifiers : [] },
    },
  }));
}

function withPendingAt(at: number, pending: PendingView): ReplayStep[] {
  return steps.map((step, index) => (index === at ? { ...step, view: { ...step.view, pending } } : step));
}

function laterStep(): number {
  const found = steps.findIndex(
    (step, index) => index > 0 && step.view.pending === null && step.view.mulligan === undefined && step.view.result === null,
  );
  if (found < 0) throw new Error("no later step of the folded game is a plain one");
  return found;
}

describe("R2211000 a replay shows the seat's own choices, read-only", () => {
  const THREE: PendingOption[] = [
    { key: "mode:core-043", label: "Flood", defId: "core-043" },
    { key: "mode:core-055", label: "Archivist", defId: "core-055" },
    { key: "mode:core-066", label: "Lava Golem", defId: "core-066" },
  ];
  const modal = (): HTMLElement => screen.getByTestId("prompt-modal");
  const options = (): HTMLElement[] => [...document.querySelectorAll<HTMLElement>("[data-testid^='prompt-option-']")];

  it("R2211000 step 0's mulligan is drawn folded and read-only, and step, Play and jump work from it", async () => {
    const opening = steps[0]?.view.pending;
    if (opening === null || opening === undefined || !opening.forYou) throw new Error("the folded game does not open on the viewer's prompt");
    await open();
    expect(shownStep()).toBe(0);
    expect(modal()).toHaveAttribute("data-prompt-kind", "mulligan");
    expect(modal()).toHaveAttribute("data-read-only", "true");
    expect(modal()).toHaveAttribute("data-collapsed", "true");
    expect(options()).toEqual([]);

    fireEvent.click(screen.getByTestId("prompt-peek"));
    expect(options()).toHaveLength(opening.options.length);
    expect(options().length).toBeGreaterThan(0);
    const pressed = options().map((option) => option.getAttribute("aria-pressed"));
    for (const option of options()) {
      expect(option).toHaveAttribute("aria-disabled", "true");
      fireEvent.click(option);
    }
    await flush();
    expect(options().map((option) => option.getAttribute("aria-pressed"))).toEqual(pressed);
    expect(screen.queryByTestId("prompt-submit")).toBeNull();
    expect(shownStep()).toBe(0);

    await press(replayTestid.forwardStep);
    expect(shownStep()).toBe(1);
    await press(replayTestid.backStep);
    expect(shownStep()).toBe(0);
    expect(modal()).toHaveAttribute("data-collapsed", "true");

    await jump(LAST);
    expect(shownStep()).toBe(LAST);
    await press(replayTestid.start);
    expect(shownStep()).toBe(0);

    await press(replayTestid.play);
    await advance(REPLAY_PLAY_GAP_MS);
    expect(shownStep()).toBe(1);
  });

  it("R2211000 the seat's own Discover mid-game shows the cards it offered, inert", async () => {
    const at = laterStep();
    await open(fakeReplaySource(withPendingAt(at, pendingFor("discover", THREE))));
    await jump(at);
    expect(shownStep()).toBe(at);
    expect(modal()).toHaveAttribute("data-read-only", "true");
    expect(modal()).toHaveAttribute("data-collapsed", "true");

    fireEvent.click(screen.getByTestId("prompt-peek"));
    expect(options()).toHaveLength(3);
    for (const option of options()) {
      expect(option).toHaveAttribute("aria-disabled", "true");
      fireEvent.click(option);
    }
    await flush();
    expect(shownStep()).toBe(at);
    expect(screen.queryByTestId("prompt-submit")).toBeNull();
    expect(screen.queryByTestId("prompt-cancel")).toBeNull();
  });

  it("R2211000 a step where the other seat is choosing shows the waiting panel and no option", async () => {
    const at = laterStep();
    await open(fakeReplaySource(withPendingAt(at, waitingPending)));
    await jump(at);
    expect(modal()).toHaveAttribute("data-prompt-waiting", "waiting");
    expect(modal()).toHaveTextContent("Your opponent is choosing…");
    expect(options()).toEqual([]);
    expect(screen.queryByTestId("prompt-peek")).toBeNull();
  });
});

describe("R169 the modifier list in the replay", () => {
  it("R169 the rail's chip follows the step on the board and hides on a step with no modifier", async () => {
    await open(fakeReplaySource(withModifiersAt(1)));
    expect(shownStep()).toBe(0);
    expect(screen.queryByTestId(modifierListTestid.chip)).toBeNull();

    await press(replayTestid.forwardStep);
    expect(shownStep()).toBe(1);
    const chip = screen.getByTestId(modifierListTestid.chip);
    expect(chip).toHaveAttribute("data-count", String(yourModifiers.length + opponentModifiers.length));

    fireEvent.click(chip);
    const panel = screen.getByTestId(modifierListTestid.panel);
    for (const modifier of yourModifiers) {
      expect(panel.querySelector('[data-side="you"]')).toHaveTextContent(modifier.label);
    }
    for (const modifier of opponentModifiers) {
      expect(panel.querySelector('[data-side="opponent"]')).toHaveTextContent(modifier.label);
    }
    expect(Array.from(panel.querySelectorAll(".modifier-list__who"), (who) => who.textContent)).toEqual(["You", "Opponent"]);

    await press(replayTestid.backStep);
    expect(shownStep()).toBe(0);
    expect(screen.queryByTestId(modifierListTestid.chip)).toBeNull();
    expect(screen.queryByTestId(modifierListTestid.panel)).toBeNull();
  });
});

describe("#3698 the replay names the opponent it is given", () => {
  const seat = (side: "you" | "opponent"): string | null => screen.getByTestId(testid.hero(side)).querySelector(".hero-seat")?.textContent ?? null;

  async function openModifiers(opponentLabel?: string): Promise<string | null> {
    await open(fakeReplaySource(withModifiersAt(1)), vi.fn(), opponentLabel);
    await press(replayTestid.forwardStep);
    fireEvent.click(screen.getByTestId(modifierListTestid.chip));
    return Array.from(screen.getByTestId(modifierListTestid.panel).querySelectorAll(".modifier-list__who"), (who) => who.textContent).join("|");
  }

  it("#3698 opponentLabel names the opponent hero's seat and the modifier list", async () => {
    expect(await openModifiers("Bob#12")).toBe("You|Bob#12");
    expect(seat("opponent")).toBe("Bob#12");
    expect(seat("you")).toBe("You");
  });

  it("#3698 without opponentLabel the seat and the modifier list say Opponent", async () => {
    expect(await openModifiers()).toBe("You|Opponent");
    expect(seat("opponent")).toBe("Opponent");
    expect(seat("you")).toBe("You");
  });
});

describe("leaving, paging and failing", () => {
  it("Back calls the leave handler", async () => {
    const onLeave = vi.fn();
    await open(fakeReplaySource(steps), onLeave);
    await press(replayTestid.back);
    expect(onLeave).toHaveBeenCalledTimes(1);
  });

  it("R3218000 the replay's Back is the top bar's pill, in the player and on the failure screen", async () => {
    await open();
    const played = screen.getByTestId(replayTestid.back);
    expect(played).toHaveClass("top-bar-button", "top-bar-button--text");
    expect(played.closest("nav")).toHaveClass("screen-nav");
    cleanup();

    await open(fakeReplaySource(steps, { failFrom: 0, failure: new ReplayFailure("expired") }));
    const failed = screen.getByTestId(replayTestid.back);
    expect(failed).toHaveClass("top-bar-button", "top-bar-button--text");
    expect(failed.closest("nav")).toHaveClass("screen-nav");
  });

  it("each failure shows its message", async () => {
    for (const reason of ["earlier_patch", "rules_changed", "expired"] as const) {
      const onLeave = vi.fn();
      await open(fakeReplaySource(steps, { failFrom: 0, failure: new ReplayFailure(reason) }), onLeave);
      expect(screen.getByTestId(replayTestid.failure), reason).toHaveTextContent(REPLAY_FAILURE_TEXT[reason]);
      expect(screen.queryByTestId("game")).toBeNull();
      await press(replayTestid.back);
      expect(onLeave, `${reason}: Back still leaves`).toHaveBeenCalledTimes(1);
      cleanup();
    }
    expect(REPLAY_FAILURE_TEXT).toEqual({
      earlier_patch: "This game was played on an earlier patch.",
      rules_changed: "This game was played under older rules.",
      expired: "This replay has expired.",
    });

    await open(fakeReplaySource(steps, { failFrom: 0, failure: new ReplayFailure("error", "Couldn't reach JackiOh.") }));
    expect(screen.getByTestId(replayTestid.failure)).toHaveTextContent("Couldn't reach JackiOh.");
    cleanup();

    // A later page that fails, reached with a jump, shows the reason.
    const second = 16;
    await open(fakeReplaySource(steps, { failFrom: second, failure: new ReplayFailure("expired") }));
    expect(shownStep()).toBe(0);
    await press(replayTestid.end);
    expect(screen.getByTestId(replayTestid.failure)).toHaveTextContent("This replay has expired.");
  });

  it("a failure while playing stops it and says why", async () => {
    writeSettings({ reduceMotion: true });
    await open(fakeReplaySource(steps, { failFrom: 16, failure: new ReplayFailure("rules_changed") }));
    await jump(15);
    await press(replayTestid.play);
    await advance(REPLAY_PLAY_GAP_MS);
    expect(screen.getByTestId(replayTestid.failure)).toHaveTextContent("This game was played under older rules.");
  });

  it("pages are fetched ahead of the shown step", async () => {
    const source = await open();
    expect(source.calls).toEqual([0, 16]);
    // Stepping through the first page asks for nothing more; reaching the second asks for the third.
    await jump(15);
    expect(source.calls).toEqual([0, 16]);
    await press(replayTestid.forwardStep);
    expect(shownStep()).toBe(16);
    expect(source.calls).toEqual([0, 16, 32]);
  });

  it("#1568 a page that could not be had offers Try again, which asks for it again and goes on", async () => {
    const healthy = fakeReplaySource(steps);
    let down = false;
    const flaky: FakeReplaySource = {
      total: healthy.total,
      calls: healthy.calls,
      page: (from, count) =>
        down ? Promise.reject(new ReplayFailure("error", "Couldn't reach JackiOh.")) : healthy.page(from, count),
    };
    await open(flaky);
    down = true;
    await press(replayTestid.end);

    expect(screen.getByTestId(replayTestid.failure)).toHaveTextContent("Couldn't reach JackiOh.");
    expect(screen.getByTestId(replayTestid.retry)).toBeInTheDocument();

    down = false;
    await press(replayTestid.retry);
    expect(screen.queryByTestId(replayTestid.failure)).toBeNull();
    expect(screen.queryByTestId(replayTestid.retry)).toBeNull();
    expect(shownStep()).toBe(LAST);
  });

  it("#8870 an Arrow key does nothing on the failure screen, where no step is on the board", async () => {
    const healthy = fakeReplaySource(steps);
    let down = false;
    const flaky: FakeReplaySource = {
      total: healthy.total,
      calls: healthy.calls,
      page: (from, count) =>
        down ? Promise.reject(new ReplayFailure("error", "Couldn't reach JackiOh.")) : healthy.page(from, count),
    };
    await open(flaky);
    down = true;
    await press(replayTestid.end);
    expect(screen.getByTestId(replayTestid.failure)).toBeInTheDocument();

    const key = new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true, cancelable: true });
    await act(async () => {
      window.dispatchEvent(key);
      await Promise.resolve();
    });
    expect(key.defaultPrevented).toBe(false);
    // Try again still repeats the move that failed.
    down = false;
    await press(replayTestid.retry);
    expect(shownStep()).toBe(LAST);
  });

  it("#1568 an expired replay offers no Try again", async () => {
    await open(fakeReplaySource(steps, { failFrom: 0, failure: new ReplayFailure("expired") }));

    expect(screen.getByTestId(replayTestid.failure)).toHaveTextContent("This replay has expired.");
    expect(screen.queryByTestId(replayTestid.retry)).toBeNull();
  });
});

/** Page 0 at once; every other page held until `release`, then answered, or refused when `refuse` is set. */
function heldPages(refuse = false): { source: FakeReplaySource; release: () => void } {
  let release!: () => void;
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  const base = fakeReplaySource(steps);
  const source: FakeReplaySource = {
    total: base.total,
    calls: base.calls,
    page: (from, count) =>
      from === 0
        ? base.page(from, count)
        : gate.then(() => (refuse ? Promise.reject(new ReplayFailure("error", "Couldn't reach JackiOh.")) : base.page(from, count))),
  };
  return { source, release };
}

// docs/implicit-states.md state 31: the replay player's position (`at`, `failure`, `playing`, `wanted`).
describe("state 31 the newest move wins (#784, #6598)", () => {
  it("#784 a move to the step already on the board drops an older move still loading", async () => {
    for (const move of ["ArrowLeft", "scrubber"] as const) {
      const { source, release } = heldPages();
      await open(source);
      expect(shownStep()).toBe(0);
      await press(replayTestid.end);
      expect(shownStep(), "End's page is still on its way").toBe(0);
      if (move === "ArrowLeft") await key({ key: "ArrowLeft" });
      else {
        // Held, dragged away and back to step 0, and let go there.
        const scrubber = screen.getByTestId(replayTestid.scrubber);
        fireEvent.pointerDown(scrubber);
        fireEvent.change(scrubber, { target: { value: "5" } });
        fireEvent.change(scrubber, { target: { value: "0" } });
        fireEvent.pointerUp(window);
        await flush();
      }
      release();
      await flush();
      expect(shownStep(), `${move}: End's late answer is dropped`).toBe(0);
      cleanup();
    }
  });

  it("#784 an older move's failure after a newer move landed is dropped", async () => {
    const { source, release } = heldPages(true);
    await open(source);
    await jump(9);
    await press(replayTestid.end);
    expect(shownStep()).toBe(9);
    await press(replayTestid.backStep);
    expect(shownStep(), "step 8 is on page 0, held").toBe(8);
    release();
    await flush();
    expect(screen.queryByTestId(replayTestid.failure), "End's refusal is out of date").toBeNull();
    expect(shownStep()).toBe(8);
  });

  it("#1568 a turn move that failed is the move Try again repeats", async () => {
    const healthy = fakeReplaySource(steps);
    let down = false;
    const flaky: FakeReplaySource = {
      total: healthy.total,
      calls: healthy.calls,
      page: (from, count) =>
        down && from > 0 ? Promise.reject(new ReplayFailure("error", "Couldn't reach JackiOh.")) : healthy.page(from, count),
    };
    // Step 15 is page 0's last; its prefetch is refused too, so the turn move must fetch step 16 itself.
    down = true;
    await open(flaky);
    await jump(15);
    await key({ key: "ArrowRight", shiftKey: true });
    expect(screen.getByTestId(replayTestid.failure)).toHaveTextContent("Couldn't reach JackiOh.");

    down = false;
    await press(replayTestid.retry);
    const nextTurn = TURN_STARTS.find((start) => start > 15) ?? LAST;
    expect(screen.queryByTestId(replayTestid.failure)).toBeNull();
    expect(shownStep(), "the turn move, not a step").toBe(nextTurn);
  });

  it("#1568 a turn move refused after Play was pressed stops Play under its failure", async () => {
    writeSettings({ reduceMotion: true });
    const healthy = fakeReplaySource(steps);
    let refuse!: () => void;
    const gate = new Promise<void>((resolve) => {
      refuse = resolve;
    });
    let first = true;
    const flaky: FakeReplaySource = {
      total: healthy.total,
      calls: healthy.calls,
      page: (from, count) => {
        if (from === 0 || !first) return healthy.page(from, count);
        // The first ask past page 0 (step 15's prefetch, which the turn move joins) is slow, then refused.
        first = false;
        healthy.calls.push(from);
        return gate.then(() => Promise.reject(new ReplayFailure("error", "Couldn't reach JackiOh.")));
      },
    };
    await open(flaky);
    await jump(15);
    await key({ key: "ArrowRight", shiftKey: true });
    await press(replayTestid.play);
    refuse();
    await flush();
    expect(screen.getByTestId(replayTestid.failure)).toHaveTextContent("Couldn't reach JackiOh.");
    const asked = [...flaky.calls];
    await advance(REPLAY_PLAY_GAP_MS * 3);
    expect(flaky.calls, "Play asks for nothing behind the failure").toEqual(asked);

    await press(replayTestid.retry);
    const nextTurn = TURN_STARTS.find((start) => start > 15) ?? LAST;
    expect(screen.queryByTestId(replayTestid.failure)).toBeNull();
    expect(shownStep(), "Try again repeats the turn move from where it was asked").toBe(nextTurn);
  });
});

describe("R4606000 the replay keeps the match's music", () => {
  it("R4606000 stepping back, scrubbing and jumping turns keeps the rotation and the wanted track", async () => {
    const player = recordingPlayer();
    setMusicPlayerForTests(player);
    try {
      await open();
      const [, second = 0] = TURN_STARTS;
      const rotation = (): string | null => localStorage.getItem(MUSIC_ROTATION_KEY);
      const baseline = rotation();
      expect(baseline, "opening the replay moves the rotation on").not.toBeNull();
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
      await jump(second);
      expect(shownStep()).toBe(second);
      checkKept();
      await press(replayTestid.backTurn);
      expect(shownStep()).toBe(0);
      checkKept();
      await press(replayTestid.forwardTurn);
      expect(shownStep()).toBe(second);
      checkKept();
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
});

// R9625000: an upright phone's replay has its own arrangement; e2e/cypress/component/replay-phone.cy.tsx measures
// it, and these hold what jsdom can see.
describe("R9625000 a replay on an upright phone", () => {
  let restore: () => void = () => undefined;

  afterEach(() => {
    restore();
  });

  const transport = (): HTMLElement => {
    const found = document.querySelector<HTMLElement>(".replay-transport");
    if (found === null) throw new Error("no transport");
    return found;
  };
  const menu = (): HTMLElement => screen.getByTestId(testid.matchMenuPanel);
  const openMenu = (): void => {
    fireEvent.click(screen.getByTestId(testid.matchMenu));
  };

  it("R9625000 an upright phone draws no End turn and keeps log, menu and settings", async () => {
    restore = stubPhonePortrait(true);
    await open();
    expect(screen.queryByTestId(testid.endTurn)).toBeNull();
    const board = screen.getByTestId(testid.board);
    const bar = board.querySelector(".control-bar");
    expect(bar, "the control bar is the board's first element").toBe(board.firstElementChild);
    for (const id of [replayTestid.back, "log-toggle", testid.matchMenu, "settings-open-game"]) {
      expect(bar?.contains(screen.getByTestId(id)), id).toBe(true);
    }
    const toolbar = screen.getByTestId(replayTestid.controls);
    expect(transport().contains(toolbar)).toBe(true);
    expect(toolbar.closest(".game"), "the transport stands outside the keyed board").toBeNull();
    openMenu();
    expect(menu().contains(screen.getByTestId(gifTestid.toggle))).toBe(true);
  });

  it("R9625000 off an upright phone the controls stay in the rail", async () => {
    restore = stubPhonePortrait(false);
    await open();
    expect(screen.getByTestId(testid.endTurn)).toBeInTheDocument();
    expect(screen.getByTestId(replayTestid.controls).closest(".board-rail")).not.toBeNull();
    expect(screen.getByTestId(gifTestid.toggle).closest(".board-rail")).not.toBeNull();
    expect(document.querySelector(".replay-transport")).toBeNull();
    expect(document.querySelector(".replay-readout--widest")).toBeNull();
  });

  it("R9625000 the result chip stands at the field's foot on the last step", async () => {
    restore = stubPhonePortrait(true);
    await open();
    await press(replayTestid.end);
    expect(screen.getByTestId(testid.result).closest(".turn-over--field")).not.toBeNull();
  });

  it("R9625000 a jump keeps focus on the pressed control", async () => {
    restore = stubPhonePortrait(true);
    await open();
    const forward = screen.getByTestId(replayTestid.forwardTurn);
    forward.focus();
    const board = shownBoard();
    await press(replayTestid.forwardTurn);
    expect(shownBoard(), "a new board").not.toBe(board);
    expect(screen.getByTestId(replayTestid.forwardTurn), "the same button: the transport was not remounted").toBe(forward);
    expect(document.activeElement).toBe(forward);
  });

  it("R9625000 a control that disables under the keyboard hands its focus to a neighbor", async () => {
    restore = stubPhonePortrait(true);
    await open();
    const end = screen.getByTestId(replayTestid.end);
    // The board's own key handler hears the key (R7363002): the focus is a keyboard player's.
    fireEvent.keyDown(document.body, { key: "Enter" });
    end.focus();
    await press(replayTestid.end);
    expect(end).toBeDisabled();
    expect(document.activeElement).not.toBe(end);
    expect(transport().contains(document.activeElement), "the focus stays in the transport").toBe(true);
  });

  it("R9625000 Share with a friend opens inside the menu without closing it", async () => {
    restore = stubPhonePortrait(true);
    render(
      <CatalogContext.Provider value={lookup}>
        <ReplayPlayer
          source={fakeReplaySource(steps)}
          onLeave={vi.fn()}
          actions={
            <button type="button" data-testid="replay-extra">
              Extra
            </button>
          }
        />
      </CatalogContext.Provider>,
    );
    await flush();
    openMenu();
    fireEvent.click(screen.getByTestId("replay-extra"));
    expect(menu()).not.toHaveAttribute("hidden");
  });

  it("R9625000 the GIF toggle closes the menu and its panel closes by Close and Escape", async () => {
    restore = stubPhonePortrait(true);
    await open();
    expect(screen.queryByTestId(gifTestid.panel)).toBeNull();
    openMenu();
    fireEvent.click(screen.getByTestId(gifTestid.toggle));
    expect(menu()).toHaveAttribute("hidden");
    const panel = screen.getByTestId(gifTestid.panel);
    expect(transport().contains(panel)).toBe(true);
    // Stepping leaves it open, so a clip's ends can be marked.
    await press(replayTestid.forwardStep);
    expect(screen.getByTestId(gifTestid.panel)).toBe(panel);
    fireEvent.click(screen.getByTestId(gifTestid.close));
    expect(screen.queryByTestId(gifTestid.panel)).toBeNull();
    openMenu();
    fireEvent.click(screen.getByTestId(gifTestid.toggle));
    await key({ key: "Escape" });
    expect(screen.queryByTestId(gifTestid.panel)).toBeNull();
  });
});
