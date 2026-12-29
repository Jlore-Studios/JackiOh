// R4606000 (SPEC §10.11 "Music"): a leaving board hands the music back on a microtask, proven here on
// `musicScene.ts` alone, without a `Game`'s own hold on the menu theme.

import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { MUSIC_INTRO_CUT_FADE_S, MUSIC_LEAD_S, MUSIC_STING_S } from "./constants.ts";
import { createAudioEngine } from "./engine.ts";
import { createMusicPlayer, setMusicPlayerForTests, type MusicPlayer, type MusicRequest } from "./music.ts";
import { MENU_TRACK, musicUrl } from "./musicData.ts";
import { enterGameMusic, enterModeMusic, gameMusicClaims, holdMenuMusic } from "./musicScene.ts";
import { resetAudioSettingsForTests, writeAudioSettings } from "./settings.ts";
import { FakeFetch, fakeContextFactory, settle, type FakeNode } from "./test/fakeAudio.ts";
import type { MusicManifest } from "./types.ts";

/** A player that records what it is asked for and plays nothing. */
function recordingPlayer(): MusicPlayer & { requests: MusicRequest[]; stingStops: number; stings: string[] } {
  const requests: MusicRequest[] = [];
  const stings: string[] = [];
  const counter = { stingStops: 0 };
  return {
    requests,
    stings,
    get stingStops() {
      return counter.stingStops;
    },
    request: (r: MusicRequest) => {
      requests.push(r);
    },
    playIntro: () => undefined,
    stopIntro: () => undefined,
    playSting: (id: string) => {
      stings.push(id);
    },
    stopSting: () => {
      counter.stingStops += 1;
    },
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

const GAME: MusicRequest = { track: "tavern-1", opponentTurn: false };
const MENU: MusicRequest = { track: MENU_TRACK, opponentTurn: false };
const SILENCE: MusicRequest = { track: null };

async function flushMicrotasks(): Promise<void> {
  await Promise.resolve();
}

let player: ReturnType<typeof recordingPlayer>;

afterEach(() => {
  setMusicPlayerForTests(null);
});

describe("R4606000 a board leaving hands the music back on a microtask", () => {
  it("R4606000 a board leaving asks for nothing in the leave itself and hands the menu theme back on a microtask", async () => {
    player = recordingPlayer();
    setMusicPlayerForTests(player);
    const release = holdMenuMusic();
    const board = enterGameMusic();
    board.request(GAME);
    const before = player.requests.length;
    board.leave();
    expect(player.requests.length, "the leave itself asks for nothing").toBe(before);
    await flushMicrotasks();
    expect(player.requests.slice(before)).toEqual([MENU]);
    expect(gameMusicClaims()).toBe(0);
    release();
  });

  it("R4606000 a board entering before the microtask claims the music with no menu theme or silence between", async () => {
    player = recordingPlayer();
    setMusicPlayerForTests(player);
    const release = holdMenuMusic();
    const first = enterGameMusic();
    first.request(GAME);
    const before = player.requests.length;
    first.leave();
    const second = enterGameMusic();
    second.request(GAME);
    await flushMicrotasks();
    const asked = player.requests.slice(before);
    expect(asked.some((r) => r.track === MENU_TRACK)).toBe(false);
    expect(asked.some((r) => r.track === null)).toBe(false);
    expect(asked.at(-1)).toEqual(GAME);
    second.leave();
    await flushMicrotasks();
    release();
  });

  it("R4606000 a board leaving with nothing holding the menu theme asks for silence on the microtask", async () => {
    player = recordingPlayer();
    setMusicPlayerForTests(player);
    const board = enterGameMusic();
    board.request(GAME);
    const before = player.requests.length;
    board.leave();
    expect(player.requests.length).toBe(before);
    await flushMicrotasks();
    expect(player.requests.slice(before)).toEqual([SILENCE]);
  });
});

describe("R3332002 a board leaving stops the sting it started", () => {
  const MANIFEST: MusicManifest = {
    version: 1,
    format: "test",
    files: {
      "intro-a": { hash: "x", bytes: 1, bpm: 120, beatsPerBar: 4, loop: false, intro: 4, duration: 5, loopStart: null, loopEnd: null, handoff: 4 },
    },
  };

  function rampsTo(gain: FakeNode, value: number): number[] {
    return gain
      .param("gain")
      .events.filter((e) => e.method === "linearRampToValueAtTime" && Math.abs(e.value - value) < 1e-9)
      .map((e) => ("time" in e ? e.time : Number.NaN));
  }

  const factory = fakeContextFactory({ decodedSeconds: 30 });
  let fetch = new FakeFetch();
  let live: { dispose(): void; engineDispose(): void } | null = null;

  /** A real player on a fake context: with no track, the only started source with a gain is the sting. */
  async function realRig(): Promise<void> {
    const engine = createAudioEngine({ createContext: factory.create, speech: null, visibility: () => "visible" });
    fetch = new FakeFetch();
    const real = createMusicPlayer({ engine: () => engine, manifest: MANIFEST, fetchBytes: fetch.fetchBytes, focus: null });
    live = { dispose: () => real.dispose(), engineDispose: () => engine.dispose() };
    setMusicPlayerForTests(real);
    engine.unlock();
    await settle();
  }

  const gainOf = (n: FakeNode): FakeNode | undefined => n.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain");
  // The engine's unlock plays one silent sample straight to the destination: a sting has a gain of its own.
  const sources = (): FakeNode[] => factory.last().startedSources().filter((n) => n.kind === "bufferSource" && gainOf(n) !== undefined);

  beforeEach(() => {
    localStorage.clear();
    resetAudioSettingsForTests();
    writeAudioSettings({ muted: false, music: 0.5 });
  });

  afterEach(() => {
    live?.dispose();
    live?.engineDispose();
    live = null;
  });

  it("R3332002 a board that leaves while its sting plays ramps the sting to 0 within MUSIC_INTRO_CUT_FADE_S and stops its source", async () => {
    await realRig();
    const board = enterGameMusic();
    board.playSting("intro-a");
    await settle();
    const audio = factory.last();
    audio.advance(0.5);
    board.leave();
    await settle();
    const [source] = sources();
    if (source === undefined) throw new Error("no sting");
    const gain = gainOf(source);
    if (gain === undefined) throw new Error("a sting with no gain");
    expect(rampsTo(gain, 0).at(-1)).toBeCloseTo(0.5 + MUSIC_INTRO_CUT_FADE_S, 9);
    expect(source.stopTime).toBeLessThan(MUSIC_LEAD_S + MUSIC_STING_S);
    expect(audio.violations).toEqual([]);
  });

  it("R3332002 a sting still loading when the board leaves never starts", async () => {
    await realRig();
    fetch.modes.set(musicUrl("intro-a", "x"), "hang");
    const board = enterGameMusic();
    board.playSting("intro-a");
    await settle();
    board.leave();
    fetch.release(musicUrl("intro-a", "x"));
    await settle();
    expect(sources()).toEqual([]);
  });

  it("R3332002 a board that is not on top when it leaves stops no sting of the board above it", async () => {
    player = recordingPlayer();
    setMusicPlayerForTests(player);
    const older = enterGameMusic();
    older.playSting("a");
    const newer = enterGameMusic();
    newer.playSting("b");
    older.leave();
    expect(player.stingStops).toBe(0);
    newer.leave();
    expect(player.stingStops).toBe(1);
    // A board that never stung leaves without asking.
    const quiet = enterGameMusic();
    quiet.leave();
    expect(player.stingStops).toBe(1);
    expect(player.stings).toEqual(["a", "b"]);
    await flushMicrotasks();
  });
});

describe("R9953000 a mode with music of its own", () => {
  const MODE: MusicRequest = { track: "bg-tavern-1" };

  it.each(["mode", "board"] as const)("R9953000 holds the music over its board, the %s mounted first, and hands it back when left", async (first) => {
    player = recordingPlayer();
    setMusicPlayerForTests(player);
    const release = holdMenuMusic();
    const early = first === "board" ? enterGameMusic() : null;
    const mode = enterModeMusic();
    const board = early ?? enterGameMusic();
    board.request(GAME);
    mode.request(MODE);
    board.request(GAME);
    expect(player.requests.at(-1)).toEqual(MODE);
    board.leave();
    await flushMicrotasks();
    expect(player.requests.at(-1)).toEqual(MODE);
    mode.leave();
    await flushMicrotasks();
    expect(player.requests.at(-1)).toEqual(MENU);
    release();
  });

  it("R9953000 a card's intro in it is its short sting, which leaves the mode's music alone", () => {
    player = recordingPlayer();
    setMusicPlayerForTests(player);
    const mode = enterModeMusic();
    const board = enterGameMusic();
    board.playIntro("intro-a");
    expect(player.stings).toEqual(["intro-a"]);
    board.leave();
    mode.leave();
  });
});
