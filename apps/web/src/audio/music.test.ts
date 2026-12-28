// R631 (SPEC §10.11 "Music"): the music player on the real engine and fake context: bar lines, stings,
// the turn mix, resume, a stopped context, ducks. R1350, R1351: a card's intro, its duck, what cuts it.
// R3332002: a card's sting, its intro's opening on the effects bus.
// R9098000: a failed track's retries, on an event and on a timer.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  AUDIO_FETCH_TIMEOUT_MS,
  MUSIC_BAR_WAIT_MAX_S,
  MUSIC_BYTES_MAX,
  MUSIC_DUCK_GAIN,
  MUSIC_FADE_S,
  MUSIC_FOCUS_TC_S,
  MUSIC_HANDOFF_FADE_S,
  MUSIC_INTRO_CUT_FADE_S,
  MUSIC_INTRO_DUCK_GAIN,
  MUSIC_INTRO_GAIN,
  MUSIC_INTRO_LATE_S,
  MUSIC_JOIN_FADE_S,
  MUSIC_LEAD_S,
  MUSIC_OPEN_LOWPASS_HZ,
  MUSIC_OPPONENT_GAIN,
  MUSIC_OPPONENT_LOWPASS_HZ,
  MUSIC_RETRY_FIRST_MS,
  MUSIC_RETRY_MAX,
  MUSIC_STEM_IN_S,
  MUSIC_STEM_OUT_S,
  MUSIC_STING_FADE_S,
  MUSIC_STING_GAIN,
  MUSIC_STING_S,
} from "./constants.ts";
import { createAudioEngine } from "./engine.ts";
import { createMusicPlayer, type FocusPort, type MusicPlayer, type OnlinePort } from "./music.ts";
import { musicUrl } from "./musicData.ts";
import { resetAudioSettingsForTests, writeAudioSettings } from "./settings.ts";
import { deferSoundTablesForTests } from "./soundTablesLoader.ts";
import { FakeFetch, fakeContextFactory, settle, type FakeAudio, type FakeNode } from "./test/fakeAudio.ts";
import type { AudioEngine, MusicManifest, MusicTrack } from "./types.ts";

const url = (id: string, hash = "x"): string => musicUrl(id, hash);

/** Every track at 120 bpm in 4/4 has a two-second bar, which keeps the arithmetic readable. */
function loop(over: Partial<MusicTrack> = {}): MusicTrack {
  return { hash: "x", bytes: 1, bpm: 120, beatsPerBar: 4, loop: true, intro: 0, duration: 19.5, loopStart: 3, loopEnd: 19, handoff: null, ...over };
}

const MANIFEST: MusicManifest = {
  version: 1,
  format: "test",
  files: {
    menu: loop({ intro: 4, loopStart: 7, loopEnd: 23, duration: 23.5 }),
    "tavern-1": loop(),
    "tavern-danger": loop({ bpm: 90, loopEnd: 3 + 8 * (8 / 3), duration: 3.5 + 8 * (8 / 3) }),
    "tavern-start": { hash: "x", bytes: 1, bpm: 120, beatsPerBar: 4, loop: false, intro: 6, duration: 8.5, loopStart: null, loopEnd: null, handoff: 6 },
    // Six-second bars: a next bar line can be further off than MUSIC_BAR_WAIT_MAX_S.
    victory: loop({ bpm: 40, intro: 2, loopStart: 5, loopEnd: 29, duration: 29.5 }),
    // R1350: two cards' intros, two bars of music (4 s) and a second of ring-out.
    "intro-a": { hash: "x", bytes: 1, bpm: 120, beatsPerBar: 4, loop: false, intro: 4, duration: 5, loopStart: null, loopEnd: null, handoff: 4 },
    "intro-b": { hash: "x", bytes: 1, bpm: 120, beatsPerBar: 4, loop: false, intro: 4, duration: 5, loopStart: null, loopEnd: null, handoff: 4 },
  },
};

type Rig = { engine: AudioEngine; audio: FakeAudio; player: MusicPlayer; fetch: FakeFetch; focus: { focused: boolean; fire(): void }; online: { fire(): void }; page: { visibility: DocumentVisibilityState } };

const live: { engine: AudioEngine; player: MusicPlayer }[] = [];

async function rig(options: { unlock?: boolean; saveData?: () => boolean; manifest?: MusicManifest; defaultFetch?: boolean; defaultOnline?: boolean } = {}): Promise<Rig> {
  const factory = fakeContextFactory({ decodedSeconds: 30 });
  const page = { visibility: "visible" as DocumentVisibilityState };
  const engine = createAudioEngine({ createContext: factory.create, speech: null, visibility: () => page.visibility });
  const fetch = new FakeFetch();
  const listeners = new Set<() => void>();
  const focus = {
    focused: true,
    fire() {
      for (const l of [...listeners]) l();
    },
  };
  const port: FocusPort = {
    focused: () => focus.focused,
    subscribe: (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
  };
  const networkListeners = new Set<() => void>();
  const online = {
    fire() {
      for (const l of [...networkListeners]) l();
    },
  };
  const onlinePort: OnlinePort = {
    subscribe: (l) => {
      networkListeners.add(l);
      return () => networkListeners.delete(l);
    },
  };
  const player = createMusicPlayer({
    engine: () => engine,
    manifest: options.manifest ?? MANIFEST,
    // #7680: by default the player fetches through fetchAudioBytes (with its timeout); the injected
    // fake bypasses it, so the stall test asks for the default.
    ...(options.defaultFetch === true ? {} : { fetchBytes: fetch.fetchBytes }),
    focus: port,
    ...(options.defaultOnline === true ? {} : { online: onlinePort }),
    saveData: options.saveData,
  });
  live.push({ engine, player });
  if (options.unlock !== false) {
    engine.unlock();
    await settle();
  }
  return {
    engine,
    get audio() {
      return factory.last();
    },
    player,
    fetch,
    focus,
    online,
    page,
  };
}

/** The player's turn low-pass: the one biquad in the graph (no effect plays in these tests). */
function filterOf(audio: FakeAudio): FakeNode {
  const filters = audio.nodesOf("biquad");
  expect(filters).toHaveLength(1);
  const filter = filters[0];
  if (filter === undefined) throw new Error("no filter");
  return filter;
}

/** Started music sources, oldest first, each with the gain it plays through. */
function voices(audio: FakeAudio): { source: FakeNode; gain: FakeNode }[] {
  const filter = filterOf(audio);
  return audio
    .startedSources()
    .filter((n) => n.kind === "bufferSource" && audio.reaches(n, filter))
    .map((source) => {
      const gain = source.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain");
      if (gain === undefined) throw new Error("a source with no gain");
      return { source, gain };
    });
}

function rampsTo(gain: FakeNode, value: number): number[] {
  return gain
    .param("gain")
    .events.filter((e) => e.method === "linearRampToValueAtTime" && Math.abs(e.value - value) < 1e-9)
    .map((e) => ("time" in e ? e.time : Number.NaN));
}

const started = (r: Rig): string[] => r.player.log().filter((e) => e.kind === "start").map((e) => e.track);

beforeEach(() => {
  localStorage.clear();
  resetAudioSettingsForTests();
  writeAudioSettings({ muted: false, music: 0.5, duckMusic: true, playMusicInBackground: false });
});

afterEach(() => {
  for (const { engine, player } of live.splice(0)) {
    player.dispose();
    engine.dispose();
  }
});

describe("musicUrl", () => {
  it("serves a track from audio/music/ with its manifest hash under the app's base URL (#4393)", () => {
    expect(musicUrl("tavern-1", "0123456789abcdef")).toBe(
      `${import.meta.env.BASE_URL}audio/music/tavern-1.m4a?v=0123456789abcdef`,
    );
    expect(musicUrl("intro-a", "fedcba9876543210")).toBe(
      "/audio/music/intro-a.m4a?v=fedcba9876543210",
    );
  });
});

describe("R631 starting and stopping", () => {
  it("#4393 music and intro fetches carry the manifest hash, and changing the hash changes the fetched URL", async () => {
    const manifestA: MusicManifest = {
      ...MANIFEST,
      files: {
        ...MANIFEST.files,
        "tavern-1": loop({ hash: "hash-v1" }),
        "intro-a": { ...MANIFEST.files["intro-a"]!, hash: "intro-hash-v1" },
      },
    };
    const rA = await rig({ manifest: manifestA });
    rA.player.request({ track: "tavern-1" });
    await settle();
    expect(rA.fetch.urls()).toEqual(["/audio/music/tavern-1.m4a?v=hash-v1"]);

    rA.player.playIntro("intro-a");
    await settle();
    expect(rA.fetch.urls()).toContain("/audio/music/intro-a.m4a?v=intro-hash-v1");

    const manifestB: MusicManifest = {
      ...MANIFEST,
      files: {
        ...MANIFEST.files,
        "tavern-1": loop({ hash: "hash-v2" }),
        "intro-a": { ...MANIFEST.files["intro-a"]!, hash: "intro-hash-v2" },
      },
    };
    const rB = await rig({ manifest: manifestB });
    rB.player.request({ track: "tavern-1" });
    await settle();
    expect(rB.fetch.urls()).toEqual(["/audio/music/tavern-1.m4a?v=hash-v2"]);

    rB.player.playIntro("intro-a");
    await settle();
    expect(rB.fetch.urls()).toContain("/audio/music/intro-a.m4a?v=intro-hash-v2");
  });

  it("R631 schedules nothing before the context runs, then starts what was asked for", async () => {
    const r = await rig({ unlock: false });
    r.player.request({ track: "menu" });
    await settle();
    expect(r.fetch.urls()).toEqual([]);
    expect(started(r)).toEqual([]);

    r.engine.unlock();
    await settle();
    expect(started(r)).toEqual(["menu"]);
    expect(r.audio.violations).toEqual([]);
  });

  it("R631 a track from silence starts at once and loops between the manifest's loop points", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    const [v] = voices(r.audio);
    expect(v?.source.startTime).toBeCloseTo(MUSIC_LEAD_S, 9);
    expect(v?.source.startOffset).toBe(0);
    expect(v?.source.loop).toBe(true);
    expect(v?.source.loopStart).toBe(3);
    expect(v?.source.loopEnd).toBe(19);
    expect(r.fetch.urls()).toEqual([url("tavern-1")]);
    expect(r.player.current()).toBe("tavern-1");
  });

  it("R631 a track that opens on a sting comes in at once; one that does not fades in", async () => {
    const r = await rig();
    r.player.request({ track: "menu" });
    await settle();
    const [menu] = voices(r.audio);
    expect(rampsTo(menu?.gain as FakeNode, 1)).toEqual([MUSIC_LEAD_S + MUSIC_HANDOFF_FADE_S]);
  });

  it("R631 asking for the playing track again starts nothing new", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    r.player.request({ track: "tavern-1", opponentTurn: false });
    await settle();
    expect(voices(r.audio)).toHaveLength(1);
  });

  it("R631 silence fades everything out", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    r.audio.advance(4);
    r.player.request({ track: null });
    const [v] = voices(r.audio);
    expect(rampsTo(v?.gain as FakeNode, 0)).toEqual([r.audio.currentTime + MUSIC_FADE_S]);
    expect(v?.source.stopTime).toBeGreaterThan(r.audio.currentTime + MUSIC_FADE_S);
    expect(r.player.current()).toBeNull();
  });
});

describe("R631 changes land on a bar line and crossfade", () => {
  it("R631 waits for the playing track's next bar line, then crossfades over MUSIC_FADE_S", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    r.audio.advance(3.1);
    r.player.request({ track: "tavern-danger" });
    await settle();
    const [old, next] = voices(r.audio);
    // tavern-1 started at the lead; its bar lines fall every 2 s from there.
    const bar = MUSIC_LEAD_S + 4;
    expect(next?.source.startTime).toBeCloseTo(bar, 9);
    expect(rampsTo(next?.gain as FakeNode, 1)).toEqual([bar + MUSIC_FADE_S]);
    expect(rampsTo(old?.gain as FakeNode, 0)).toEqual([bar + MUSIC_FADE_S]);
    expect(old?.source.stopTime).toBeGreaterThan(bar + MUSIC_FADE_S);
    expect(r.audio.violations).toEqual([]);
  });

  it("R631 a change undone before its bar line carries the playing track on from where it is, with no restart", async () => {
    // The menu theme keeps no resume point, so only this rule keeps it going.
    const r = await rig();
    r.player.request({ track: "menu" });
    await settle();
    r.audio.advance(3.1);
    r.player.request({ track: "tavern-1" });
    await settle();
    r.player.request({ track: "menu" });
    await settle();
    const bar = MUSIC_LEAD_S + 4;
    const [old, next, again] = voices(r.audio).map((v) => v.source);
    expect(next?.stopTime).toBeLessThanOrEqual(next?.startTime ?? 0);
    expect(again?.startTime).toBeCloseTo(bar, 9);
    expect(again?.startOffset).toBeCloseTo(bar - MUSIC_LEAD_S, 9);
    expect(old?.stopTime).toBeGreaterThan(bar + MUSIC_FADE_S);
    expect(rampsTo(voices(r.audio)[2]?.gain as FakeNode, 1)).toEqual([bar + MUSIC_FADE_S]);
    expect(r.player.current()).toBe("menu");
  });

  it("R631 never waits longer than MUSIC_BAR_WAIT_MAX_S for a bar line", async () => {
    const r = await rig();
    r.player.request({ track: "victory" });
    await settle();
    r.audio.advance(1);
    r.player.request({ track: "tavern-1" });
    await settle();
    const next = voices(r.audio)[1];
    // victory's next bar line is 6 s after its start, more than MUSIC_BAR_WAIT_MAX_S away.
    expect(6 - 1).toBeGreaterThan(MUSIC_BAR_WAIT_MAX_S);
    expect(next?.source.startTime).toBeCloseTo(1 + MUSIC_LEAD_S, 9);
  });

  it("R631 a station track picks up within the match where it left off, on a bar line", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    r.audio.advance(10);
    r.player.request({ track: "tavern-danger" });
    await settle();
    r.audio.advance(6);
    r.player.request({ track: "tavern-1" });
    await settle();
    const back = voices(r.audio)[2];
    // It left at its bar line 10.05 s after its start: track time 10.0, a whole number of bars.
    expect(back?.source.startOffset).toBeCloseTo(10, 9);
    r.player.resetResume();
    r.audio.advance(6);
    r.player.request({ track: "tavern-danger" });
    await settle();
    const danger = voices(r.audio)[3];
    expect(danger?.source.startOffset).toBe(0);
  });
});

describe("R631 a sting hands off", () => {
  it("R631 a match's sting leads in from the menu, and the in-game track starts on its last bar line", async () => {
    const r = await rig();
    r.player.request({ track: "menu" });
    await settle();
    r.audio.advance(1);
    r.player.request({ track: "tavern-1", intro: "tavern-start" });
    await settle();
    const [, sting, game] = voices(r.audio);
    const bar = MUSIC_LEAD_S + 2;
    expect(sting?.source.startTime).toBeCloseTo(bar, 9);
    expect(game?.source.startTime).toBeCloseTo(bar + 6, 9);
    expect(started(r)).toEqual(["menu", "tavern-start", "tavern-1"]);
  });

  it("R631 a change while the sting plays replaces what follows it, never the sting", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1", intro: "tavern-start" });
    await settle();
    r.audio.advance(2);
    r.player.request({ track: "tavern-danger" });
    await settle();
    const [sting, follower, danger] = voices(r.audio);
    expect(sting?.source.stopTime).toBeNull();
    expect(follower?.source.stopTime).toBeLessThanOrEqual(follower?.source.startTime ?? 0);
    expect(danger?.source.startTime).toBeCloseTo(MUSIC_LEAD_S + 6, 9);
  });

  it("R631 a sting never leads in mid-match", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    r.player.request({ track: "tavern-danger", intro: "tavern-start" });
    await settle();
    expect(started(r)).toEqual(["tavern-1", "tavern-danger"]);
  });
});

describe("R631 the turn mix, focus and audibility", () => {
  it("R631 the opponent's turn ramps a low-pass and the level down, and the viewer's turn back up", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    const filter = filterOf(r.audio);
    const turn = filter.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain");
    r.player.request({ track: "tavern-1", opponentTurn: true });
    expect(filter.param("frequency").targets().at(-1)?.value).toBe(MUSIC_OPPONENT_LOWPASS_HZ);
    expect(turn?.param("gain").targets().at(-1)?.value).toBe(MUSIC_OPPONENT_GAIN);
    r.player.request({ track: "tavern-1", opponentTurn: false });
    expect(filter.param("frequency").targets().at(-1)?.value).toBe(MUSIC_OPEN_LOWPASS_HZ);
    expect(turn?.param("gain").targets().at(-1)?.value).toBe(1);
    expect(voices(r.audio)).toHaveLength(1);
  });

  it("R631 muted, or at zero volume, nothing loads; the music starts once it can be heard", async () => {
    writeAudioSettings({ muted: true });
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    expect(r.fetch.urls()).toEqual([]);
    writeAudioSettings({ muted: false, music: 0 });
    await settle();
    expect(r.fetch.urls()).toEqual([]);
    writeAudioSettings({ music: 0.4 });
    await settle();
    expect(started(r)).toEqual(["tavern-1"]);
  });

  it("R631 losing focus silences the music unless playMusicInBackground is on", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    const filter = filterOf(r.audio);
    const turn = filter.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain");
    const focusGain = turn?.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain");
    r.focus.focused = false;
    r.focus.fire();
    expect(focusGain?.param("gain").targets().at(-1)?.value).toBe(0);
    writeAudioSettings({ playMusicInBackground: true });
    expect(focusGain?.param("gain").targets().at(-1)?.value).toBe(1);
    writeAudioSettings({ playMusicInBackground: false });
    r.focus.focused = true;
    r.focus.fire();
    expect(focusGain?.param("gain").targets().at(-1)?.value).toBe(1);
  });

  it("R631 a file that cannot be fetched plays nothing, throws nothing, and is fetched again next time", async () => {
    const r = await rig();
    r.fetch.mode = "reject";
    r.player.request({ track: "tavern-1" });
    await settle();
    expect(started(r)).toEqual([]);
    expect(r.audio.violations).toEqual([]);
    r.fetch.mode = "resolve";
    r.player.request({ track: null });
    r.player.request({ track: "tavern-1" });
    await settle();
    expect(started(r)).toEqual(["tavern-1"]);
    expect(r.fetch.urls()).toEqual([url("tavern-1"), url("tavern-1")]);
  });

  it("R631 a track that cannot be had is not tried again at every idle, only when a request names it anew", async () => {
    const r = await rig();
    r.fetch.mode = "reject";
    r.player.request({ track: "tavern-1" });
    await settle();
    for (let i = 0; i < 5; i += 1) {
      r.player.setBusy(true);
      r.player.setBusy(false);
      await settle();
    }
    expect(r.fetch.urls()).toEqual([url("tavern-1")]);
    r.audio.decodeMode = "reject";
    r.fetch.mode = "resolve";
    r.player.request({ track: "tavern-danger" });
    await settle();
    r.player.setBusy(true);
    r.player.setBusy(false);
    await settle();
    expect(r.audio.decodeCalls).toHaveLength(1);
  });

  it("R631 a track that failed once (a passing network error) is tried again at the next turn boundary", async () => {
    const r = await rig();
    r.fetch.mode = "reject";
    r.player.request({ track: "tavern-1" });
    await settle();
    r.fetch.mode = "resolve";
    r.player.request({ track: "tavern-1" });
    await settle();
    expect(started(r)).toEqual([]);
    r.player.request({ track: "tavern-1", opponentTurn: true });
    await settle();
    expect(started(r)).toEqual(["tavern-1"]);
    expect(r.fetch.urls()).toEqual([url("tavern-1"), url("tavern-1")]);
  });

  it("#7680 a stalled track fetch aborts at the timeout and is fetched again on the next want", async () => {
    const r = await rig({ defaultFetch: true });
    const fetch = vi.fn((_input: string | URL) => new Promise<Response>(() => {}));
    vi.stubGlobal("fetch", fetch);
    try {
      vi.useFakeTimers();
      r.player.request({ track: "tavern-1" });
      await settle();
      expect(fetch).toHaveBeenCalledTimes(1);
      await vi.advanceTimersByTimeAsync(AUDIO_FETCH_TIMEOUT_MS);
      await settle();
      expect(started(r)).toEqual([]);
      expect(fetch).toHaveBeenCalledTimes(1);

      // A failed track waits for the next request that names it anew: the turn boundary retries it.
      r.player.request({ track: "tavern-1", opponentTurn: true });
      await settle();
      expect(fetch).toHaveBeenCalledTimes(2);
    } finally {
      vi.useRealTimers();
      vi.unstubAllGlobals();
    }
  });

  it("R631 a sting that cannot be fetched is skipped, and the track it leads into still plays", async () => {
    const r = await rig();
    r.fetch.modes.set(url("tavern-start"), "reject");
    r.player.request({ track: "tavern-1", intro: "tavern-start" });
    await settle();
    expect(started(r)).toEqual(["tavern-1"]);
  });

  it("R631 a turn or focus change made while the context is suspended lands when it runs again", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    const filter = filterOf(r.audio);
    const turn = filter.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain");
    const focusGain = turn?.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain");
    r.audio.state = "interrupted";
    r.player.request({ track: "tavern-1", opponentTurn: true });
    r.focus.focused = false;
    r.focus.fire();
    expect(filter.param("frequency").targets()).toEqual([]);
    expect(focusGain?.param("gain").targets()).toEqual([]);
    r.engine.unlock();
    await settle();
    expect(filter.param("frequency").targets().at(-1)?.value).toBe(MUSIC_OPPONENT_LOWPASS_HZ);
    expect(turn?.param("gain").targets().at(-1)?.value).toBe(MUSIC_OPPONENT_GAIN);
    expect(focusGain?.param("gain").targets().at(-1)?.value).toBe(0);
  });

  it("R631 nothing is fetched while the board animates; the music loads when the burst ends", async () => {
    const r = await rig();
    r.player.setBusy(true);
    r.player.request({ track: "tavern-1" });
    r.player.preload(["tavern-danger"]);
    await settle();
    expect(r.fetch.urls()).toEqual([]);
    r.player.setBusy(false);
    await settle();
    expect(started(r)).toEqual(["tavern-1"]);
    expect(r.fetch.urls()).toContain(url("tavern-danger"));
  });
});

describe("R631 the engine ducks the music", () => {
  /** The duck: the gain the music bus feeds, which feeds master. */
  function duckOf(audio: FakeAudio): FakeNode {
    const filter = filterOf(audio);
    let node: FakeNode = filter;
    for (let hop = 0; hop < 3; hop += 1) {
      const next = node.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain");
      if (next === undefined) throw new Error("the music chain ends early");
      node = next;
    }
    // filter → turn → focus → music bus; the duck is the bus's own target.
    const duck = node.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain");
    if (duck === undefined) throw new Error("no duck");
    return duck;
  }

  it("R631 dips under a big effect and lets go after it, while duckMusic is on", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    const duck = duckOf(r.audio);
    expect(r.engine.playSfx("trapSting")).toBe(true);
    const targets = duck.param("gain").targets();
    expect(targets.map((t) => t.value)).toEqual([MUSIC_DUCK_GAIN, 1]);
    expect(targets[1]?.time).toBeGreaterThan(targets[0]?.time ?? Number.POSITIVE_INFINITY);
  });

  it("R631 a routine effect does not duck, and nothing ducks with duckMusic off", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    const duck = duckOf(r.audio);
    r.engine.playSfx("draw");
    writeAudioSettings({ duckMusic: false });
    r.engine.playSfx("trapSting");
    expect(duck.param("gain").targets()).toEqual([]);
  });
});

describe("R1350 a card's intro on top of the music", () => {
  function busOf(r: Rig): FakeNode {
    const out = r.engine.musicOutput();
    if (out === null) throw new Error("no music bus");
    return r.audio.nodeOf(out.input);
  }

  /** The bed every track plays into, ahead of the turn's low-pass: what an intro ducks. */
  function bedOf(audio: FakeAudio): FakeNode {
    const [bed] = audio.inputsOf(filterOf(audio));
    if (bed === undefined) throw new Error("no bed");
    return bed;
  }

  /** Started intro sources, oldest first: on the music bus, but not through the turn's low-pass. */
  function clips(r: Rig): { source: FakeNode; gain: FakeNode }[] {
    const filter = filterOf(r.audio);
    const bus = busOf(r);
    return r.audio
      .startedSources()
      .filter((n) => n.kind === "bufferSource" && !r.audio.reaches(n, filter) && r.audio.reaches(n, bus))
      .map((source) => {
        const gain = source.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain");
        if (gain === undefined) throw new Error("an intro with no gain");
        return { source, gain };
      });
  }

  async function playing(): Promise<Rig> {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    r.audio.advance(2.5);
    return r;
  }

  it("R1350 plays once, at once, on the music bus beside the track playing and not through the opponent's-turn low-pass", async () => {
    const r = await playing();
    r.player.request({ track: "tavern-1", opponentTurn: true });
    r.player.playIntro("intro-a");
    await settle();
    const [clip] = clips(r);
    expect(clip?.source.startTime).toBeCloseTo(2.5 + MUSIC_LEAD_S, 9);
    expect(clip?.source.loop).toBe(false);
    expect(r.fetch.urls()).toContain(url("intro-a"));
    expect(r.player.intro()).toBe("intro-a");
    expect(voices(r.audio)).toHaveLength(1);
    expect(voices(r.audio)[0]?.source.stopTime).toBeNull();
    expect(r.player.current()).toBe("tavern-1");
    expect(r.audio.violations).toEqual([]);
  });

  it("R1350 ducks the bed to MUSIC_INTRO_DUCK_GAIN for its music, and lets it back up as its last bar ends", async () => {
    const r = await playing();
    r.player.playIntro("intro-a");
    await settle();
    const start = 2.5 + MUSIC_LEAD_S;
    const targets = bedOf(r.audio).param("gain").targets();
    expect(targets.map((t) => t.value)).toEqual([MUSIC_INTRO_DUCK_GAIN, 1]);
    expect(targets[0]?.time).toBeCloseTo(start, 9);
    expect(targets[1]?.time).toBeCloseTo(start + 4, 9);
    // A track that comes in meanwhile comes in ducked: it plays into the same bed.
    r.player.request({ track: "tavern-danger" });
    await settle();
    const danger = voices(r.audio)[1];
    expect(danger !== undefined && r.audio.reaches(danger.source, bedOf(r.audio))).toBe(true);
  });

  it("R2722000 plays the intro at MUSIC_INTRO_GAIN over a bed ducked to MUSIC_INTRO_DUCK_GAIN, lower than before", async () => {
    const r = await playing();
    r.player.playIntro("intro-a");
    await settle();
    const [clip] = clips(r);
    expect(clip?.gain.param("gain").value).toBe(MUSIC_INTRO_GAIN);
    expect(MUSIC_INTRO_GAIN).toBeGreaterThan(1);
    expect(MUSIC_INTRO_DUCK_GAIN).toBeLessThan(0.35);
    expect(bedOf(r.audio).param("gain").targets()[0]?.value).toBe(MUSIC_INTRO_DUCK_GAIN);
    // Cut short, it fades from its own gain, never jumping back to unity first.
    r.player.stopIntro();
    const set = clip?.gain.param("gain").events.find((e) => e.method === "setValueAtTime");
    expect(set?.value).toBe(MUSIC_INTRO_GAIN);
    expect(r.audio.violations).toEqual([]);
  });

  it("R1350 follows the music's volume and mute: through the music bus, and nothing fetched or played muted or at zero", async () => {
    writeAudioSettings({ muted: true });
    const r = await playing();
    r.player.playIntro("intro-a");
    writeAudioSettings({ muted: false, music: 0 });
    r.player.playIntro("intro-a");
    await settle();
    expect(r.fetch.urls()).not.toContain(url("intro-a"));
    writeAudioSettings({ music: 0.5 });
    await settle();
    expect(r.player.intro()).toBeNull();
    r.player.playIntro("intro-a");
    await settle();
    const [clip] = clips(r);
    expect(clip !== undefined && r.audio.reaches(clip.source, busOf(r))).toBe(true);
  });

  it("R1350 holds nothing: the voice channel stays free, so practice's pacing never waits on it", async () => {
    const r = await playing();
    r.player.playIntro("intro-a");
    await settle();
    expect(r.player.intro()).toBe("intro-a");
    expect(r.engine.speaking()).toBe(false);
  });

  it("R1350 fetches the intros asked for ahead only between animation bursts, and plays from what it fetched", async () => {
    const r = await playing();
    r.player.setBusy(true);
    r.player.preloadIntros(["intro-a"]);
    await settle();
    expect(r.fetch.urls()).not.toContain(url("intro-a"));
    r.player.setBusy(false);
    await settle();
    expect(r.fetch.urls().filter((u) => u === url("intro-a"))).toHaveLength(1);
    r.player.playIntro("intro-a");
    await settle();
    expect(clips(r)).toHaveLength(1);
    expect(r.fetch.urls().filter((u) => u === url("intro-a"))).toHaveLength(1);
  });
});

describe("R1351 what cuts an intro short", () => {
  function introGains(r: Rig): FakeNode[] {
    const filter = filterOf(r.audio);
    return r.audio
      .startedSources()
      .filter((n) => n.kind === "bufferSource" && !r.audio.reaches(n, filter))
      .map((n) => n.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain"))
      .filter((g): g is FakeNode => g !== undefined);
  }

  it("R1351 a second intro cuts the first with a MUSIC_INTRO_CUT_FADE_S fade, and the bed stays down for the second", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    r.player.playIntro("intro-a");
    await settle();
    r.audio.advance(2);
    r.player.playIntro("intro-b");
    await settle();
    const at = 2 + MUSIC_LEAD_S;
    const [first, second] = introGains(r);
    expect(rampsTo(first as FakeNode, 0)).toEqual([at + MUSIC_INTRO_CUT_FADE_S]);
    expect(r.audio.startedSources().filter((n) => n.kind === "bufferSource").at(-1)?.startTime).toBeCloseTo(at, 9);
    expect(second).toBeDefined();
    expect(r.player.intro()).toBe("intro-b");
    const bed = r.audio.inputsOf(filterOf(r.audio))[0];
    expect(bed?.param("gain").targets().at(-1)).toMatchObject({ value: 1 });
    expect(bed?.param("gain").targets().at(-1)?.time).toBeCloseTo(at + 4, 9);
    expect(started(r)).toEqual(["tavern-1", "intro-a", "intro-b"]);
  });

  it("R1351 the same intro asked for again while it plays or loads (copies of one card arriving together) changes nothing", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    r.fetch.modes.set(url("intro-a"), "hang");
    r.player.playIntro("intro-a");
    r.player.playIntro("intro-a");
    expect(r.fetch.urls().filter((u) => u === url("intro-a"))).toHaveLength(1);
    r.fetch.release(url("intro-a"));
    await settle();
    r.audio.advance(0.5);
    r.player.playIntro("intro-a");
    await settle();
    expect(introGains(r)).toHaveLength(1);
    expect(started(r)).toEqual(["tavern-1", "intro-a"]);
    r.audio.advance(5);
    r.player.playIntro("intro-a");
    await settle();
    expect(introGains(r)).toHaveLength(2);
  });

  it("R1351 stopIntro cuts it with the same fade and lets the bed straight back up", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    r.player.playIntro("intro-a");
    await settle();
    r.audio.advance(1);
    r.player.stopIntro();
    const [gain] = introGains(r);
    expect(rampsTo(gain as FakeNode, 0)).toEqual([1 + MUSIC_INTRO_CUT_FADE_S]);
    expect(r.player.intro()).toBeNull();
    const bed = r.audio.inputsOf(filterOf(r.audio))[0];
    expect(bed?.param("gain").targets().at(-1)).toMatchObject({ value: 1, time: 1 });
    expect(r.audio.violations).toEqual([]);
  });

  it("R1351 an intro asked for while the context is not running is dropped, never played on its resume", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    r.audio.state = "interrupted";
    r.player.playIntro("intro-a");
    r.engine.unlock();
    await settle();
    expect(r.player.intro()).toBeNull();
    expect(introGains(r)).toHaveLength(0);
  });

  it("R1351 an intro whose file is not ready MUSIC_INTRO_LATE_S after its moment is dropped", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    r.fetch.modes.set(url("intro-a"), "hang");
    r.player.playIntro("intro-a");
    await settle();
    r.audio.advance(MUSIC_INTRO_LATE_S + 0.1);
    r.fetch.release(url("intro-a"));
    await settle();
    expect(r.player.intro()).toBeNull();
    expect(introGains(r)).toHaveLength(0);
  });

  it("R1351 a stop while its file loads calls it off", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    r.fetch.modes.set(url("intro-a"), "hang");
    r.player.playIntro("intro-a");
    r.player.stopIntro();
    r.fetch.release(url("intro-a"));
    await settle();
    expect(introGains(r)).toHaveLength(0);
  });
});

describe("R3332002 a card's sting is its intro's opening", () => {
  function busOf(r: Rig, out: { input: AudioNode } | null): FakeNode {
    if (out === null) throw new Error("no bus");
    return r.audio.nodeOf(out.input);
  }

  /** Started sting sources with their gains, oldest first, on the effects bus. */
  function stings(r: Rig): { source: FakeNode; gain: FakeNode }[] {
    const sfx = busOf(r, r.engine.sfxOutput());
    const music = busOf(r, r.engine.musicOutput());
    return r.audio
      .startedSources()
      .filter((n) => n.kind === "bufferSource" && r.audio.reaches(n, sfx) && !r.audio.reaches(n, music))
      .map((source) => {
        const gain = source.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain");
        if (gain === undefined) throw new Error("a sting with no gain");
        return { source, gain };
      });
  }

  const stung = (r: Rig): string[] => r.player.log().filter((e) => e.kind === "sting").map((e) => e.track);

  async function playing(): Promise<Rig> {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    r.audio.advance(2.5);
    return r;
  }

  it("R3332002 a sting plays its intro's opening on the effects bus and fades out by MUSIC_STING_S", async () => {
    const r = await playing();
    r.player.playSting("intro-a");
    await settle();
    const at = 2.5 + MUSIC_LEAD_S;
    const [sting] = stings(r);
    if (sting === undefined) throw new Error("no sting");
    // The intro's own file from its start, through its own gain into the effects bus.
    expect(r.fetch.urls()).toContain(url("intro-a"));
    expect(sting.source.startTime).toBeCloseTo(at, 9);
    expect(sting.source.startOffset ?? 0).toBe(0);
    expect(sting.source.loop).toBe(false);
    // At MUSIC_STING_GAIN, faded over MUSIC_STING_FADE_S, stopped just after MUSIC_STING_S.
    const gain = sting.gain.param("gain");
    expect(gain.value).toBe(MUSIC_STING_GAIN);
    const hold = gain.events.find((e) => e.method === "setValueAtTime");
    expect(hold?.value).toBe(MUSIC_STING_GAIN);
    expect(hold?.time).toBeCloseTo(at + MUSIC_STING_S - MUSIC_STING_FADE_S, 9);
    const [end] = rampsTo(sting.gain, 0);
    expect(end).toBeCloseTo(at + MUSIC_STING_S, 9);
    expect(sting.source.stopTime).toBeGreaterThan(at + MUSIC_STING_S);
    expect(sting.source.stopTime).toBeLessThan(at + MUSIC_STING_S + MUSIC_STING_FADE_S);
    // It is an effect, not an intro: the track plays on unducked, and no intro is playing.
    const [bed] = r.audio.inputsOf(filterOf(r.audio));
    expect(bed?.param("gain").targets()).toEqual([]);
    expect(voices(r.audio)).toHaveLength(1);
    expect(voices(r.audio)[0]?.source.stopTime).toBeNull();
    expect(r.player.intro()).toBeNull();
    expect(r.player.log().filter((e) => e.kind === "sting")).toEqual([{ kind: "sting", track: "intro-a", at }]);
    expect(r.audio.violations).toEqual([]);
  });

  it("R3332002 a sting follows the effects, not the music: refused muted, with the effects at zero, for no clip, or on a stopped context", async () => {
    writeAudioSettings({ muted: true });
    const r = await playing();
    r.player.playSting("intro-a");
    writeAudioSettings({ muted: false, sfx: 0 });
    r.player.playSting("intro-a");
    await settle();
    expect(r.fetch.urls()).not.toContain(url("intro-a"));
    writeAudioSettings({ sfx: 0.8 });
    // A loop and an id the manifest does not hold are no clip.
    r.player.playSting("tavern-1");
    r.player.playSting("intro-zzz");
    // Nothing waits for a resume: a sting asked for on a stopped context is dropped.
    r.audio.state = "interrupted";
    r.player.playSting("intro-a");
    r.engine.unlock();
    await settle();
    expect(stings(r)).toEqual([]);
    expect(stung(r)).toEqual([]);
    // The music at zero leaves it playing: that is when it plays instead of the intro.
    writeAudioSettings({ music: 0 });
    r.player.playSting("intro-a");
    await settle();
    expect(stings(r)).toHaveLength(1);
    expect(stung(r)).toEqual(["intro-a"]);
    expect(r.audio.violations).toEqual([]);
  });

  it("R3332002 a newer sting cuts the last, its own card again restarts nothing, and stopIntro leaves it be", async () => {
    const r = await playing();
    r.player.playSting("intro-a");
    await settle();
    r.audio.advance(0.5);
    r.player.playSting("intro-b");
    await settle();
    const at = 3 + MUSIC_LEAD_S;
    const [first, second] = stings(r);
    if (first === undefined || second === undefined) throw new Error("two stings");
    expect(second.source.startTime).toBeCloseTo(at, 9);
    expect(rampsTo(first.gain, 0).at(-1)).toBeCloseTo(at + MUSIC_INTRO_CUT_FADE_S, 9);
    expect(first.source.stopTime).toBeLessThan(2.5 + MUSIC_LEAD_S + MUSIC_STING_S);
    expect(r.audio.violations).toEqual([]);
    // The same card's sting while it sounds changes nothing.
    r.player.playSting("intro-b");
    await settle();
    expect(stings(r)).toHaveLength(2);
    // R1351's cuts are an intro's: stopIntro leaves the sting.
    r.player.stopIntro();
    expect(rampsTo(second.gain, 0)).toHaveLength(1);
    expect(stung(r)).toEqual(["intro-a", "intro-b"]);
  });

  it("R3332002 a sting asked for while the page is hidden starts no source, and one asked for once visible does", async () => {
    const r = await playing();
    r.page.visibility = "hidden";
    r.player.playSting("intro-a");
    await settle();
    // The helper reads the effects bus, which is closed while hidden.
    r.page.visibility = "visible";
    expect(stings(r)).toEqual([]);
    expect(stung(r)).toEqual([]);
    r.player.playSting("intro-a");
    await settle();
    expect(stings(r)).toHaveLength(1);
    expect(r.audio.violations).toEqual([]);
  });

  it("R3332002 a sting asked for while visible, whose file decodes after the page hides, starts no source", async () => {
    const r = await playing();
    r.fetch.modes.set(url("intro-a"), "hang");
    r.player.playSting("intro-a");
    await settle();
    r.page.visibility = "hidden";
    r.fetch.release(url("intro-a"));
    await settle();
    r.page.visibility = "visible";
    expect(stings(r)).toEqual([]);
    expect(stung(r)).toEqual([]);
    expect(r.audio.violations).toEqual([]);
  });

  it("R3332002 stopSting fades a playing sting out within MUSIC_INTRO_CUT_FADE_S, and calls off a loading one", async () => {
    const r = await playing();
    r.player.playSting("intro-a");
    await settle();
    r.audio.advance(0.5);
    r.player.stopSting();
    const [sting] = stings(r);
    if (sting === undefined) throw new Error("no sting");
    expect(rampsTo(sting.gain, 0).at(-1)).toBeCloseTo(3 + MUSIC_INTRO_CUT_FADE_S, 9);
    expect(sting.source.stopTime).toBeLessThan(2.5 + MUSIC_LEAD_S + MUSIC_STING_S);
    // One still loading never starts.
    r.fetch.modes.set(url("intro-b"), "hang");
    r.player.playSting("intro-b");
    await settle();
    r.player.stopSting();
    r.fetch.release(url("intro-b"));
    await settle();
    expect(stings(r)).toHaveLength(1);
    expect(stung(r)).toEqual(["intro-a"]);
    expect(r.audio.violations).toEqual([]);
  });

  it("R3332002 a sting whose file is not ready MUSIC_INTRO_LATE_S after its moment is dropped, and dispose stops one playing", async () => {
    const r = await playing();
    r.fetch.modes.set(url("intro-a"), "hang");
    r.player.playSting("intro-a");
    await settle();
    r.audio.advance(MUSIC_INTRO_LATE_S + 0.1);
    r.fetch.release(url("intro-a"));
    await settle();
    expect(stings(r)).toEqual([]);
    r.player.playSting("intro-b");
    await settle();
    const [sting] = stings(r);
    r.player.dispose();
    expect(sting?.source.stopTime).toBe(0);
    expect(sting?.gain.disconnects).toBeGreaterThan(0);
  });

  it("R3332002 the intros fetched ahead are fetched with the music at zero too, for the sting cut from them", async () => {
    writeAudioSettings({ music: 0 });
    const r = await rig();
    r.player.preloadIntros(["intro-a"]);
    await settle();
    expect(r.fetch.urls()).toEqual([url("intro-a")]);
    r.player.playSting("intro-a");
    await settle();
    expect(stings(r)).toHaveLength(1);
    expect(r.fetch.urls()).toEqual([url("intro-a")]);
  });
});

describe("background: the OS closes the context mid-game (issue #2034)", () => {
  /** The focus gain: the last gain in the bed → filter → turn → focus chain into the music bus. */
  function focusGainOf(audio: FakeAudio): FakeNode {
    const filter = filterOf(audio);
    const turn = filter.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain");
    const focus = turn?.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain");
    if (focus === undefined) throw new Error("no focus gain");
    return focus;
  }

  it("background: after the context is closed and rebuilt, the wanted track starts on the new context", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    expect(started(r)).toEqual(["tavern-1"]);
    const before = r.audio;
    expect(voices(before)).toHaveLength(1);

    before.state = "closed";
    r.engine.unlock();
    await settle();

    const after = r.audio;
    expect(after).not.toBe(before);
    expect(voices(after)).toHaveLength(1);
    expect(started(r)).toEqual(["tavern-1", "tavern-1"]);
    const focus = focusGainOf(after);
    expect(focus.param("gain").targets().at(-1)?.value).toBe(1);
    expect(after.violations).toEqual([]);
    expect(before.violations).toEqual([]);
  });

  it("background: focus loss then resume re-issues the focus ramp from silence", async () => {
    const r = await rig();
    r.player.request({ track: "tavern-1" });
    await settle();
    const focus = focusGainOf(r.audio);

    r.focus.focused = false;
    r.focus.fire();
    expect(focus.param("gain").targets().at(-1)?.value).toBe(0);
    r.audio.state = "suspended";

    r.focus.focused = true;
    r.focus.fire();
    r.engine.unlock();
    await settle();

    const events = focus.param("gain").events;
    const cancel = events.at(-2);
    const ramp = events.at(-1);
    expect(cancel).toMatchObject({ method: "cancelScheduledValues", time: r.audio.currentTime });
    expect(ramp).toMatchObject({ method: "setTargetAtTime", value: 1, time: r.audio.currentTime, timeConstant: MUSIC_FOCUS_TC_S });
    expect(events.filter((e) => (e.method === "setValueAtTime" || e.method === "linearRampToValueAtTime") && e.value === 1)).toEqual([]);
    expect(r.audio.violations).toEqual([]);
  });

  describe("#4130 lazy sound tables loading in music player", () => {
    it("#4130 a track requested before tables arrive starts once tables load", async () => {
      const deferred = deferSoundTablesForTests();
      const factory = fakeContextFactory({ decodedSeconds: 30 });
      const engine = createAudioEngine({ createContext: factory.create, speech: null, visibility: () => "visible" });
      const fetch = new FakeFetch();
      const player = createMusicPlayer({ engine: () => engine, manifest: undefined, fetchBytes: fetch.fetchBytes });
      live.push({ engine, player });
      engine.unlock();
      await settle();

      player.request({ track: "menu" });
      await settle();
      expect(player.current()).toBeNull();
      expect(player.log()).toEqual([]);

      deferred.resolve({
        cardAudio: { voices: {}, effects: {}, cards: {}, emotes: {} },
        voiceManifest: { version: 1, format: "test", files: {} },
        musicManifest: MANIFEST,
        musicCards: {},
      });
      await settle();

      expect(player.current()).toBe("menu");
      expect(player.log().map((e) => e.track)).toEqual(["menu"]);
    });

    it("#4130 a sting requested before tables arrive plays once tables load", async () => {
      const deferred = deferSoundTablesForTests();
      const factory = fakeContextFactory({ decodedSeconds: 30 });
      const engine = createAudioEngine({ createContext: factory.create, speech: null, visibility: () => "visible" });
      const fetch = new FakeFetch();
      const player = createMusicPlayer({ engine: () => engine, manifest: undefined, fetchBytes: fetch.fetchBytes });
      live.push({ engine, player });
      engine.unlock();
      await settle();

      player.playSting("intro-a");
      await settle();
      expect(player.log()).toEqual([]);

      deferred.resolve({
        cardAudio: { voices: {}, effects: {}, cards: {}, emotes: {} },
        voiceManifest: { version: 1, format: "test", files: {} },
        musicManifest: MANIFEST,
        musicCards: {},
      });
      await settle();

      expect(player.log().filter((e) => e.kind === "sting").map((e) => e.track)).toEqual(["intro-a"]);
    });
  });
});

describe("R4363000 the music prefetch waits while the browser asks to save data", () => {
  it("R4363000 held track and intro preloads fetch nothing while the browser asks to save data, and the current track still plays", async () => {
    const r = await rig({ saveData: () => true });
    r.player.preload(["tavern-danger"]);
    r.player.preloadIntros(["intro-a"]);
    await settle();
    expect(r.fetch.urls()).toEqual([]);
    r.player.request({ track: "tavern-1" });
    await settle();
    expect(started(r)).toEqual(["tavern-1"]);
    expect(r.fetch.urls()).toEqual([url("tavern-1")]);
    r.player.playIntro("intro-a");
    await settle();
    expect(r.fetch.urls().filter((u) => u === url("intro-a"))).toHaveLength(1);
  });

  it("R4363000 held preloads drain on the next pump after the signal clears", async () => {
    let saving = true;
    const r = await rig({ saveData: () => saving });
    r.player.preload(["tavern-danger"]);
    r.player.preloadIntros(["intro-a"]);
    await settle();
    expect(r.fetch.urls()).toEqual([]);
    saving = false;
    r.player.setBusy(true);
    r.player.setBusy(false);
    await settle();
    expect(r.fetch.urls()).toContain(url("tavern-danger"));
    expect(r.fetch.urls()).toContain(url("intro-a"));
  });
});

describe("R9098000 a failed track is tried again", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  /** A rig whose wanted track's first download has just failed. */
  async function failedOn(track: string, options: Parameters<typeof rig>[0] = {}): Promise<Rig> {
    const r = await rig(options);
    r.fetch.mode = "reject";
    r.player.request({ track });
    await settle();
    expect(r.fetch.urls()).toEqual([url(track)]);
    return r;
  }

  async function wait(ms: number): Promise<void> {
    await vi.advanceTimersByTimeAsync(ms);
    await settle();
  }

  /** Long past every timed try there is. */
  const longAfter = MUSIC_RETRY_FIRST_MS * 2 ** (MUSIC_RETRY_MAX + 2);

  it("R9098000 the network coming back starts a failed menu track with no new request", async () => {
    const r = await failedOn("menu");
    r.fetch.mode = "resolve";
    r.online.fire();
    await settle();
    expect(started(r)).toEqual(["menu"]);
    expect(r.fetch.urls()).toEqual([url("menu"), url("menu")]);
    // Playing, so another return of the network fetches nothing.
    r.online.fire();
    await wait(longAfter);
    expect(r.fetch.urls()).toHaveLength(2);
  });

  it("R9098000 regaining focus starts a failed track, and losing it fetches nothing", async () => {
    const r = await failedOn("menu");
    r.fetch.mode = "resolve";
    r.focus.focused = false;
    r.focus.fire();
    await settle();
    expect(r.fetch.urls()).toHaveLength(1);
    r.focus.focused = true;
    r.focus.fire();
    await settle();
    expect(started(r)).toEqual(["menu"]);
    expect(r.fetch.urls()).toHaveLength(2);
  });

  it("R9098000 a sound setting changed starts a failed track", async () => {
    const r = await failedOn("menu");
    r.fetch.mode = "resolve";
    writeAudioSettings({ sfx: 0.3 });
    await settle();
    expect(started(r)).toEqual(["menu"]);
    expect(r.fetch.urls()).toHaveLength(2);
  });

  it("R9098000 with no event a failed download is tried again after each doubling wait, MUSIC_RETRY_MAX times and no more", async () => {
    const r = await failedOn("menu");
    for (let tries = 0; tries < MUSIC_RETRY_MAX; tries += 1) {
      await wait(MUSIC_RETRY_FIRST_MS * 2 ** tries - 1);
      expect(r.fetch.urls()).toHaveLength(1 + tries);
      // A second sync on a pending load makes no second timer and no second count.
      if (tries === 0) {
        r.fetch.mode = "hang";
        await wait(1);
        r.player.request({ track: "menu" });
        r.player.setBusy(false);
        writeAudioSettings({ sfx: 0.4 });
        await settle();
        r.fetch.fail();
        r.fetch.mode = "reject";
        await settle();
      } else {
        await wait(1);
      }
      expect(r.fetch.urls()).toHaveLength(2 + tries);
    }
    await wait(longAfter);
    expect(r.fetch.urls()).toHaveLength(1 + MUSIC_RETRY_MAX);
    expect(started(r)).toEqual([]);
    expect(r.audio.violations).toEqual([]);
  });

  it("R9098000 a timed try that reaches the file starts the track", async () => {
    const r = await failedOn("menu");
    r.fetch.mode = "resolve";
    await wait(MUSIC_RETRY_FIRST_MS);
    expect(started(r)).toEqual(["menu"]);
  });

  it("R9098000 event retries do not restore the timed tries; another track wanted does", async () => {
    const r = await failedOn("menu");
    await wait(longAfter);
    expect(r.fetch.urls()).toHaveLength(1 + MUSIC_RETRY_MAX);
    r.online.fire();
    await settle();
    r.focus.fire();
    await settle();
    writeAudioSettings({ music: 0.6 });
    await settle();
    await wait(longAfter);
    // One fetch for each event, and no timer after any of them.
    expect(r.fetch.urls()).toHaveLength(4 + MUSIC_RETRY_MAX);
    r.player.request({ track: "tavern-1" });
    await settle();
    await wait(longAfter);
    expect(r.fetch.urls().filter((u) => u === url("tavern-1"))).toHaveLength(1 + MUSIC_RETRY_MAX);
  });

  it("R9098000 a track that loads gets its timed tries back", async () => {
    const extras = Array.from({ length: MUSIC_BYTES_MAX }, (_, i) => `extra-${i}`);
    const manifest = { ...MANIFEST, files: { ...MANIFEST.files, ...Object.fromEntries(extras.map((id) => [id, loop()])) } };
    const r = await failedOn("menu", { manifest });
    r.fetch.mode = "resolve";
    await wait(MUSIC_RETRY_FIRST_MS);
    expect(started(r)).toEqual(["menu"]);
    // Later its bytes are evicted and the OS closes the context, so the same want is fetched again.
    r.player.preload(extras);
    await settle();
    const before = r.fetch.urls().filter((u) => u === url("menu")).length;
    r.fetch.mode = "reject";
    r.audio.state = "closed";
    r.engine.unlock();
    await settle();
    await wait(longAfter);
    expect(r.fetch.urls().filter((u) => u === url("menu"))).toHaveLength(before + 1 + MUSIC_RETRY_MAX);
  });

  it("R9098000 an event or a turn change calls off the pending timed try, and its own failure starts the wait over", async () => {
    const r = await failedOn("menu");
    const half = MUSIC_RETRY_FIRST_MS / 2;
    await wait(half);
    r.online.fire();
    await settle();
    await wait(half);
    r.player.request({ track: "menu", opponentTurn: true });
    await settle();
    expect(r.fetch.urls()).toHaveLength(3);
    await wait(MUSIC_RETRY_FIRST_MS - 1);
    expect(r.fetch.urls()).toHaveLength(3);
    await wait(1);
    expect(r.fetch.urls()).toHaveLength(4);
  });

  it("R9098000 no timed try runs while the browser asks to save data, yet the network coming back still starts the track", async () => {
    let saving = true;
    const r = await failedOn("menu", { saveData: () => saving });
    await wait(longAfter);
    expect(r.fetch.urls()).toHaveLength(1);
    // Armed while it was off, and turned on before it fires.
    saving = false;
    r.online.fire();
    await settle();
    expect(r.fetch.urls()).toHaveLength(2);
    saving = true;
    await wait(longAfter);
    expect(r.fetch.urls()).toHaveLength(2);
    r.fetch.mode = "resolve";
    r.online.fire();
    await settle();
    expect(started(r)).toEqual(["menu"]);
  });

  it("R9098000 no timed try runs while muted, once another track is wanted, or after dispose", async () => {
    const muted = await failedOn("menu");
    writeAudioSettings({ muted: true });
    await wait(longAfter);
    expect(muted.fetch.urls()).toHaveLength(1);
    muted.player.dispose();
    writeAudioSettings({ muted: false });

    const moved = await failedOn("menu");
    moved.fetch.mode = "resolve";
    moved.player.request({ track: "tavern-1" });
    await settle();
    await wait(longAfter);
    expect(moved.fetch.urls()).toEqual([url("menu"), url("tavern-1")]);
    moved.player.request({ track: null });
    moved.player.dispose();

    const gone = await failedOn("menu");
    gone.player.dispose();
    expect(vi.getTimerCount()).toBe(0);
    gone.online.fire();
    await wait(longAfter);
    expect(gone.fetch.urls()).toHaveLength(1);
  });

  it("R9098000 a track that cannot be decoded gets no timed try", async () => {
    const r = await rig();
    r.audio.decodeMode = "reject";
    r.player.request({ track: "menu" });
    await settle();
    await wait(longAfter);
    expect(r.audio.decodeCalls).toHaveLength(1);
    expect(r.fetch.urls()).toHaveLength(1);
    // An event may still try the bytes again, as a turn change does.
    r.online.fire();
    await settle();
    expect(r.audio.decodeCalls).toHaveLength(2);
    expect(r.fetch.urls()).toHaveLength(1);
  });

  it("R9098000 a timed try due during an animation burst waits for its end, and setBusy(false) alone still fetches nothing", async () => {
    const r = await failedOn("menu");
    r.player.setBusy(true);
    r.player.setBusy(false);
    await settle();
    expect(r.fetch.urls()).toHaveLength(1);
    r.player.setBusy(true);
    r.fetch.mode = "resolve";
    await wait(MUSIC_RETRY_FIRST_MS);
    expect(r.fetch.urls()).toHaveLength(1);
    r.player.setBusy(false);
    await settle();
    expect(started(r)).toEqual(["menu"]);
  });

  it("R9098000 the browser's own online event reaches the default port", async () => {
    const r = await failedOn("menu", { defaultOnline: true });
    r.fetch.mode = "resolve";
    window.dispatchEvent(new Event("online"));
    await settle();
    expect(started(r)).toEqual(["menu"]);
  });
});

describe("R9953000 R9953001 a mode's own music", () => {
  const MODE: MusicManifest = {
    ...MANIFEST,
    files: {
      ...MANIFEST.files,
      "bg-tavern-1": loop({ intro: 0, loopStart: 0, loopEnd: 16, duration: 24.5, stems: [{ name: "house", at: 0, loopEnd: 16 }, { name: "tense", at: 16.25, loopEnd: 8 }] }),
      "bg-combat-1": loop({
        intro: 2,
        loopStart: 2,
        loopEnd: 18,
        duration: 28.5,
        stems: [{ name: "pulse", at: 0, loopEnd: 10 }, { name: "theme", at: 10.25, loopEnd: 18 }],
      }),
      "bg-won": { hash: "x", bytes: 1, bpm: 120, beatsPerBar: 4, loop: false, intro: 4, duration: 5, loopStart: null, loopEnd: null, handoff: 4 },
    },
  };
  const HOUSE = { house: 1, tense: 0 };

  /** The sources of a started track's stems, each with its own gain. */
  const lastStems = (r: Rig, count: number): { source: FakeNode; gain: FakeNode }[] => voices(r.audio).slice(-count);

  it("R9953001 every stem starts at one instant in its own part of the file, and one left out is silent", async () => {
    const r = await rig({ manifest: MODE });
    r.player.request({ track: "bg-combat-1", stems: { pulse: 1 } });
    await settle();
    const [pulse, theme] = lastStems(r, 2);
    expect(pulse?.source.startTime).toBe(theme?.source.startTime);
    expect([pulse?.source.loopStart, pulse?.source.loopEnd]).toEqual([2, 10]);
    expect([theme?.source.loopStart, theme?.source.loopEnd]).toEqual([12.25, 28.25]);
    expect(pulse?.gain.param("gain").events.at(0)).toMatchObject({ value: 1 });
    expect(theme?.gain.param("gain").events.at(0)).toMatchObject({ value: 0 });
  });

  it("R9953001 a stem opens full on the next beat and closes from one, and nothing starts again", async () => {
    const r = await rig({ manifest: MODE });
    r.player.request({ track: "bg-combat-1", stems: { pulse: 1, theme: 0 } });
    await settle();
    const [, theme] = lastStems(r, 2);
    const origin = theme?.source.startTime ?? Number.NaN;
    r.audio.advance(3.1);
    r.player.request({ track: "bg-combat-1", stems: { pulse: 1, theme: 0.6 } });
    const [opened] = rampsTo(theme?.gain as FakeNode, 0.6);
    const beats = ((opened ?? Number.NaN) - origin) / 0.5;
    expect(beats).toBeCloseTo(Math.round(beats), 6);
    expect((opened ?? 0) - r.audio.currentTime).toBeLessThan(0.5 + MUSIC_LEAD_S + MUSIC_STEM_IN_S);
    r.audio.advance(2);
    r.player.request({ track: "bg-combat-1", stems: { pulse: 1, theme: 0 } });
    const closed = (rampsTo(theme?.gain as FakeNode, 0).at(-1) ?? Number.NaN) - MUSIC_STEM_OUT_S - origin;
    expect(closed / 0.5).toBeCloseTo(Math.round(closed / 0.5), 6);
    expect(started(r)).toEqual(["bg-combat-1"]);
  });

  it("R9953000 a fight comes in on the next beat, and the tavern goes at once", async () => {
    const r = await rig({ manifest: MODE });
    r.player.request({ track: "bg-tavern-1", stems: HOUSE });
    await settle();
    const [house] = lastStems(r, 2);
    r.audio.advance(4.3);
    r.player.request({ track: "bg-combat-1", onBeat: true, stems: { pulse: 1 } });
    await settle();
    const [pulse] = lastStems(r, 2);
    const at = pulse?.source.startTime ?? Number.NaN;
    expect(at - r.audio.currentTime).toBeLessThan(0.5 + MUSIC_LEAD_S);
    expect((at - (house?.source.startTime ?? 0)) / 0.5).toBeCloseTo(Math.round((at - (house?.source.startTime ?? 0)) / 0.5), 6);
    expect(house?.source.stopTime).toBeLessThan(at + MUSIC_JOIN_FADE_S + 0.2);
  });

  it("R9953000 the tavern goes on where it stopped, after the fight's sting, and the shop does not cut that", async () => {
    const r = await rig({ manifest: MODE });
    r.player.request({ track: "bg-tavern-1", stems: HOUSE });
    await settle();
    r.audio.advance(9);
    r.player.request({ track: "bg-combat-1", onBeat: true, stems: { pulse: 1 } });
    await settle();
    r.audio.advance(6);
    r.player.request({ track: "bg-tavern-1", intro: "bg-won", onBeat: true, stems: HOUSE });
    await settle();
    expect(started(r)).toEqual(["bg-tavern-1", "bg-combat-1", "bg-won", "bg-tavern-1"]);
    const [house, tense] = lastStems(r, 2);
    expect(house?.source.startOffset).toBe(8);
    // The shorter stem is where it would have been had it played all along.
    expect(tense?.source.startOffset).toBe(16.25);
    r.audio.advance(1);
    r.player.request({ track: "bg-tavern-1", intro: null, stems: { house: 0, tense: 1 } });
    await settle();
    expect(started(r)).toHaveLength(4);
    expect(r.player.log().filter(({ kind, track }) => kind === "stop" && track === "bg-won")).toEqual([]);
    r.player.resetResume();
  });

  it("R9953000 what is prepared is decoded already when it is asked for, and waits out an animation", async () => {
    const r = await rig({ manifest: MODE });
    r.player.request({ track: "bg-tavern-1", stems: HOUSE });
    await settle();
    r.player.setBusy(true);
    r.player.prepare(["bg-combat-1"]);
    await settle();
    expect(r.fetch.urls()).toEqual([url("bg-tavern-1")]);
    r.player.setBusy(false);
    await settle();
    expect(r.fetch.urls()).toEqual([url("bg-tavern-1"), url("bg-combat-1")]);
    r.player.request({ track: "bg-combat-1", onBeat: true, stems: { pulse: 1 } });
    expect(started(r), "with nothing left to wait for").toEqual(["bg-tavern-1", "bg-combat-1"]);
  });

  it("R9953000 while the browser asks to save data nothing is prepared", async () => {
    const r = await rig({ manifest: MODE, saveData: () => true });
    r.player.request({ track: "bg-tavern-1", stems: HOUSE });
    r.player.prepare(["bg-combat-1"]);
    await settle();
    expect(r.fetch.urls()).toEqual([url("bg-tavern-1")]);
  });
});
