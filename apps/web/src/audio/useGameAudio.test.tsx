// The game-audio hook preloads the board's voices once the engine runs, even when the view
// arrived before the first gesture (SPEC §10.11): a locked view preloads on unlock, with no
// second view change.

import { renderHook } from "@testing-library/react";
import { useLayoutEffect, useRef } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { createAudioEngine, setAudioEngineForTests } from "./engine.ts";
import { setMusicPlayerForTests, type MusicPlayer } from "./music.ts";
import { resetAudioSettingsForTests } from "./settings.ts";
import { setSoundTablesForTests, type SoundTables } from "./soundTablesLoader.ts";
import { fakeAudioEngine, fakeContextFactory } from "./test/fakeAudio.ts";
import type { AudioEngine, AudioState, CardAudioTable, VoiceManifest } from "./types.ts";
import { useGameAudio } from "./useGameAudio.ts";
import { shownCardsOfView, voiceKeysForView } from "./voiceData.ts";
import { createAnimationQueue, type AnimationQueue } from "../game/animations.ts";
import { CROWD_FEEL } from "../game/damageFeel.ts";
import type { GameEvent, PlayerView } from "@jackioh/shared";
import { baseView, card, emptySide, unit } from "../test/fixtures.ts";

const LINES: CardAudioTable = {
  voices: {
    hustler: { say: "Rocko (English (US))", rate: 215, pbas: 50, pmod: 45, web: { pitch: 1.1, rate: 1.15 } },
    narrator: { say: "Eddy (English (UK))", rate: 185, pbas: 45, pmod: 35, web: { pitch: 0.9, rate: 0.95 } },
  },
  effects: {},
  cards: {
    "core-004": {
      kind: "unit",
      play: { voice: "hustler", text: "Double or nothing, baby!" },
      death: { voice: "hustler", text: "House always wins." },
    },
    "core-005": {
      kind: "spell",
      cast: { voice: "narrator", text: "Hoarding is self care." },
    },
  },
  emotes: {},
};

const MANIFEST: VoiceManifest = {
  version: 1,
  format: "m4af aac@22050 mono 32000",
  files: {
    "core-004-play": { hash: "0123456789abcdef", bytes: 9_000 },
    "core-004-death": { hash: "0123456789abcdef", bytes: 9_000 },
  },
};

const TABLES: SoundTables = {
  cardAudio: LINES,
  voiceManifest: MANIFEST,
  musicManifest: { version: 1, format: "test", files: {} },
  musicCards: {},
};

/** A music player that records nothing: the hook's music path is not what this file is about. */
function stubMusic(): MusicPlayer {
  return {
    request: () => undefined,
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
    wanted: () => null,
    opponentTurn: () => false,
    log: () => [],
    dispose: () => undefined,
  };
}

/** An idle runner: the hook's busy tracking never fires, so only the preload paths run. */
function stubRunner(): AnimationQueue {
  return {
    inFlight: () => null,
    idle: () => true,
    subscribe: () => () => undefined,
  } as unknown as AnimationQueue;
}

beforeEach(() => {
  resetAudioSettingsForTests();
  setMusicPlayerForTests(stubMusic());
  setSoundTablesForTests(TABLES);
});

afterEach(() => {
  setAudioEngineForTests(null);
  setMusicPlayerForTests(null);
  setSoundTablesForTests(null);
  resetAudioSettingsForTests();
  vi.restoreAllMocks();
});

describe("useGameAudio voice preload across unlock", () => {
  it("unlock with a held view fetches that view's voice keys without a second view change", () => {
    const view = baseView({
      you: emptySide("p1", {
        hand: [card({ defId: "core-004" })],
        units: [unit("p1", { defId: "core-004" }), null, null, null, null],
      }),
    });
    const expected = voiceKeysForView(view, LINES);
    expect(expected.length).toBeGreaterThan(0);

    let state: AudioState = "locked";
    const listeners = new Set<() => void>();
    const engine = fakeAudioEngine({
      state: vi.fn<AudioEngine["state"]>(() => state),
      subscribeState: vi.fn<AudioEngine["subscribeState"]>((listener) => {
        listeners.add(listener);
        return () => {
          listeners.delete(listener);
        };
      }),
    });
    setAudioEngineForTests(engine);

    const { unmount } = renderHook(() => useGameAudio(stubRunner(), view));

    expect(engine.preloadVoices, "a locked view preloads nothing").not.toHaveBeenCalled();

    state = "running";
    for (const listener of [...listeners]) listener();

    expect(engine.preloadVoices).toHaveBeenCalledTimes(1);
    expect(engine.preloadVoices).toHaveBeenCalledWith(expected);
    unmount();
  });
});

describe("useGameAudio what the views show reaches the sweep", () => {
  it("R9521000 every view's cards reach the engine, a locked one's too, and a silent board's never", () => {
    const first = baseView({ you: emptySide("p1", { hand: [card({ defId: "core-004" })] }) });
    const second = baseView({ you: emptySide("p1", { hand: [card({ defId: "core-005" })] }) });
    const engine = fakeAudioEngine({ state: vi.fn<AudioEngine["state"]>(() => "locked") });
    setAudioEngineForTests(engine);

    const { rerender, unmount } = renderHook(({ view }) => useGameAudio(stubRunner(), view), {
      initialProps: { view: first },
    });
    rerender({ view: second });

    expect(engine.preloadVoices, "locked: nothing is preloaded").not.toHaveBeenCalled();
    expect(engine.showCards.mock.calls.map(([cards]) => cards)).toEqual([shownCardsOfView(first), shownCardsOfView(second)]);
    expect(engine.showCards.mock.calls[0]?.[0].shown).toEqual(["core-004"]);
    unmount();

    engine.showCards.mockClear();
    renderHook(() => useGameAudio(stubRunner(), first, true)).unmount();
    expect(engine.showCards).not.toHaveBeenCalled();
  });
});

describe("useGameAudio crowd at the end of a game (issue #8890)", () => {
  // Each reaction's band-pass frequency; a patron's murmur sits on none of them.
  const OOH = 620;
  const GASP = 430;
  const CHEER = 510;
  const ROAR = 270;
  const APPLAUSE = 360;
  const REACTIONS: readonly number[] = [OOH, GASP, CHEER, ROAR, APPLAUSE];
  /** Long enough for the hit's entry, its quiet period and its tail. */
  const REACTION_PLAYED_MS = 5_000;

  const opened: AudioEngine[] = [];

  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    for (const engine of opened.splice(0)) engine.dispose();
    vi.useRealTimers();
  });

  const hit = (amount: number): GameEvent => ({ type: "damage", sourceId: null, targetId: "hero-p2", amount, combat: false });
  const won: PlayerView["result"] = { winner: "p1", reason: "hero-death" };

  /**
   * A board on a real engine and queue, fed as Game feeds it: the hook first, then a layout effect that
   * enqueues the view's new events. `crowd()` is every sound that reached the crowd bus, by its frequency.
   */
  function board(first: PlayerView, reducedMotion = false) {
    const factory = fakeContextFactory({ state: "running" });
    const engine = createAudioEngine({ createContext: factory.create, lifecycle: null, speech: null });
    opened.push(engine);
    engine.unlock();
    setAudioEngineForTests(engine);
    const audio = factory.last();
    const output = engine.crowdOutput();
    if (output === null) throw new Error("an unlocked engine exposes its crowd output");
    const bus = audio.nodeOf(output.crowd);
    const runner = createAnimationQueue({ reducedMotion });

    const rendered = renderHook(
      ({ view }: { view: PlayerView }) => {
        useGameAudio(runner, view);
        const fed = useRef(view);
        useLayoutEffect(() => {
          const previous = fed.current;
          fed.current = view;
          const fresh = view.events.slice(previous.events.length);
          if (previous !== view && fresh.length > 0) runner.enqueue(fresh, previous);
        }, [view]);
      },
      { initialProps: { view: first } },
    );

    const crowd = (): number[] =>
      audio
        .startedSources()
        .filter((source) => audio.reaches(source, bus))
        .map((source) => {
          const filter = source.connections[0];
          if (filter === undefined || !("kind" in filter)) throw new Error("a crowd sound goes through its filter");
          return filter.param("frequency").settled();
        });
    return {
      crowd,
      reactions: (): number[] => crowd().filter((hz) => REACTIONS.includes(hz)),
      show: (view: PlayerView): void => rendered.rerender({ view }),
      leave: (): void => rendered.unmount(),
    };
  }

  const opening = baseView();
  const winning = (amount: number): PlayerView => baseView({ events: [hit(amount)], result: won });

  it.each([
    [7, "ooh", [OOH]],
    [10, "gasp then cheer", [GASP, CHEER]],
    [20, "roar then applause", [ROAR, APPLAUSE]],
  ])("R8890000 the hit that wins the game draws its reaction: %i damage, %s", (amount, _name, expected) => {
    const table = board(opening);
    table.show(winning(amount));
    vi.advanceTimersByTime(REACTION_PLAYED_MS);
    expect(table.reactions()).toEqual(expected);
    table.leave();
  });

  it("R8890000 with Reduce motion on, the winning hit still draws its roar and applause", () => {
    const table = board(opening, true);
    table.show(winning(20));
    vi.advanceTimersByTime(REACTION_PLAYED_MS);
    expect(table.reactions()).toEqual([ROAR, APPLAUSE]);
    table.leave();
  });

  it("R8890000 once the queue is idle with a result, the patrons stop and a later hit draws nothing", () => {
    const table = board(opening);
    table.show(winning(20));
    vi.advanceTimersByTime(REACTION_PLAYED_MS);
    const heard = table.crowd();
    vi.advanceTimersByTime(CROWD_FEEL.patronMaxMs * 2);
    expect(table.crowd()).toEqual(heard);

    table.show(baseView({ events: [hit(20), hit(20)], result: won }));
    vi.advanceTimersByTime(CROWD_FEEL.patronMaxMs * 2);
    expect(table.crowd()).toEqual(heard);
    table.leave();
  });

  it("R8890000 a result with nothing to animate, as a concession is, stops the patrons", () => {
    const table = board(opening);
    table.show(baseView({ result: won }));
    vi.advanceTimersByTime(CROWD_FEEL.patronMaxMs * 2);
    expect(table.crowd()).toEqual([]);
    table.leave();
  });

  it("R8890000 a board mounted on a finished game makes no crowd sound", () => {
    const running = board(opening);
    vi.advanceTimersByTime(CROWD_FEEL.patronMaxMs);
    expect(running.crowd().length, "a game still on murmurs").toBeGreaterThan(0);
    running.leave();

    const finished = board(winning(20));
    vi.advanceTimersByTime(CROWD_FEEL.patronMaxMs * 2);
    expect(finished.crowd()).toEqual([]);
    finished.leave();
  });

  it("R8890000 leaving the board drops the winning hit's waiting reaction", () => {
    // Reduce motion: the queue is idle, and the crowd ended, inside the reaction's quiet period.
    const table = board(opening, true);
    table.show(winning(20));
    vi.advanceTimersByTime(CROWD_FEEL.reactionDebounceMs - 1);
    table.leave();
    vi.advanceTimersByTime(REACTION_PLAYED_MS);
    expect(table.reactions()).toEqual([]);
  });
});
