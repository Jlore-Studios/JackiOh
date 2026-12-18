// The game-audio hook preloads the board's voices once the engine runs, even when the view
// arrived before the first gesture (SPEC §10.11): a locked view preloads on unlock, with no
// second view change.

import { renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { setAudioEngineForTests } from "./engine.ts";
import { setMusicPlayerForTests, type MusicPlayer } from "./music.ts";
import { resetAudioSettingsForTests } from "./settings.ts";
import { setSoundTablesForTests, type SoundTables } from "./soundTablesLoader.ts";
import { fakeAudioEngine } from "./test/fakeAudio.ts";
import type { AudioEngine, AudioState, CardAudioTable, VoiceManifest } from "./types.ts";
import { useGameAudio } from "./useGameAudio.ts";
import { voiceKeysForView } from "./voiceData.ts";
import type { AnimationQueue } from "../game/animations.ts";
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
