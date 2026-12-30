// The audio engine against a fake Web Audio context (docs/polish/2-sound.md, B1 and B3 to B11).
// `elapse`/`tick` move every clock together (`now`, each fake `currentTime`, vitest's timers), so a test
// holds whichever one an implementation reads.

import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from "vitest";

import {
  AUDIO_FETCH_TIMEOUT_MS,
  CARD_EFFECT_DELAY_MS,
  EFFECT_PITCH_JITTER,
  EFFECT_SEQUENCE_GAP_MS,
  GAIN_SMOOTHING_S,
  HIDDEN_DEF_ID,
  LOG_LIMIT,
  MUSIC_DUCK_ATTACK_TC_S,
  MUSIC_DUCK_GAIN,
  MUSIC_DUCK_RELEASE_TC_S,
  MUSIC_DUCK_SFX,
  PICKUP_MIN_GAP_MS,
  QUIET_SFX_GAIN,
  RAPID_SFX,
  SCOPE_CLOSE_FADE_S,
  SFX_MAX_VOICES,
  SFX_RETRIGGER_MS,
  VOICE_DECODED_MAX,
  VOICE_FADE_S,
  VOICE_LATE_MS,
  VOICE_PREFETCH_CONCURRENCY,
  VOICE_PREFETCH_DELAY_MS,
  VOICE_PREFETCH_MAX_BYTES,
  VOICE_PRELOAD_MAX,
  VOICE_PRIORITY,
  VOICE_QUEUE_MAX,
  VOICE_QUEUE_WAIT_MS,
  VOICE_SPEECH_MAX_MS,
  VOICE_TRIM_LEAD_S,
  VOICE_TRIM_TAIL_S,
  VOICE_TRIM_THRESHOLD,
  REVERB_CHANNELS,
  REVERB_SFX_SEND,
  REVERB_VOICE_SEND,
  SFX_DUCK_ATTACK_TC_S,
  SFX_DUCK_RELEASE_TC_S,
  SFX_VOICE_DUCK_GAIN,
} from "./constants.ts";
import {
  audibleSpan,
  browserLifecycle,
  browserSpeechPort,
  createAudioEngine,
  DISCONNECT_GRACE_MS,
  fetchAudioBytes,
  getAudioEngine,
  setAudioEngineForTests,
  type AudioEngineOptions,
  type MatchFeelAudioEngine,
} from "./engine.ts";
import { FetchTimeoutError } from "../net/fetchWithTimeout.ts";
import { LIMITER } from "./mix.ts";
import { resetAudioSettingsForTests, subscribeAudioSettings, writeAudioSettings } from "./settings.ts";
import { SFX, SFX_IDS, type SfxRecipe, type SfxSpec } from "./sfx.ts";
import { setPieceBed } from "./setPieceBeds.ts";
import {
  FakeAudio,
  FakeClock,
  FakeFetch,
  fakeContextFactory,
  fakeSpeech,
  settle,
  type FakeContextFactory,
  type FakeNode,
  type FakeSpeech,
  type ParamEvent,
} from "./test/fakeAudio.ts";
import { deferSoundTablesForTests, setSoundTablesForTests, type SoundTables } from "./soundTablesLoader.ts";
import { deferSfxForTests, setSfxForTests } from "./sfxLoader.ts";
import * as sfxRecipes from "./sfx.ts";
import type { AudioEngine, PlayedCue, SfxId, SfxParams, VoiceKey, CardAudioTable, PlayableLineKind, VoiceManifest } from "./types.ts";
import { cardVoiceKeys, voiceUrl } from "./voiceData.ts";
import { SOUND_TABLES } from "./soundTables.ts";
import { must } from "../test/stubServer.ts";

/* Fixtures */

/** Distinct levels, so the sfx and voice buses can be told apart by their gain. */
const LEVELS = { master: 0.5, sfx: 0.3, voice: 0.7 } as const;

const LINES: CardAudioTable = {
  voices: {
    hustler: { say: "Rocko (English (US))", rate: 215, pbas: 50, pmod: 45, web: { pitch: 1.1, rate: 1.15 } },
    narrator: { say: "Eddy (English (UK))", rate: 185, pbas: 45, pmod: 35, web: { pitch: 0.9, rate: 0.95 } },
  },
  effects: {},
  cards: {
    "core-004": { kind: "unit", play: { voice: "hustler", text: "Double or nothing, baby!" }, death: { voice: "hustler", text: "House always wins." } },
    "core-005": { kind: "spell", cast: { voice: "narrator", text: "Hoarding is self care." } },
    "core-008": { kind: "unit", play: { voice: "narrator", text: "Hello. I am very normal." }, death: { voice: "narrator", text: "Plain. Simple. Gone." } },
  },
  emotes: {},
};

const FILE = { hash: "0123456789abcdef", bytes: 9_000 };

/** core-004 and core-008 have files; core-005's cast line does not, so it takes the speech path. */
const MANIFEST: VoiceManifest = {
  version: 1,
  format: "m4af aac@22050 mono 32000",
  files: {
    "core-004-play": FILE,
    "core-004-death": FILE,
    "core-008-play": FILE,
    "core-008-death": FILE,
  },
};

const PRELOAD_KEYS: VoiceKey[] = Array.from({ length: 30 }, (_, i) => `core-2${String(i).padStart(2, "0")}-play` as VoiceKey);
/** More keys than the decoded cache holds, for B51. */
const MANY_KEYS: VoiceKey[] = Array.from({ length: VOICE_DECODED_MAX + 4 }, (_, i) => `core-3${String(i).padStart(2, "0")}-play` as VoiceKey);

const PRELOAD_MANIFEST: VoiceManifest = {
  ...MANIFEST,
  files: { ...MANIFEST.files, ...Object.fromEntries(PRELOAD_KEYS.map((key) => [key, FILE])) },
};

const MANY_MANIFEST: VoiceManifest = {
  ...MANIFEST,
  files: { ...MANIFEST.files, ...Object.fromEntries(MANY_KEYS.map((key) => [key, FILE])) },
};

const url = (key: string, hash = FILE.hash): string => voiceUrl(key as VoiceKey, hash);
/** R9521000: what the sweep fetches of a manifest whose cards no view has named: their play and cast lines. */
const openers = (manifest: VoiceManifest): string[] =>
  Object.keys(manifest.files)
    .filter((key) => /-(?:play|cast)\d*$/.test(key))
    .map((key) => url(key));

/* The rig */

type Rig = {
  engine: MatchFeelAudioEngine;
  factory: FakeContextFactory;
  fetch: FakeFetch;
  speech: FakeSpeech;
  clock: FakeClock;
  page: { visibility: DocumentVisibilityState };
  life: { visible: boolean; fire(): void };
};

const engines: AudioEngine[] = [];

function rig(options: { factory?: FakeContextFactory; engine?: Partial<AudioEngineOptions> } = {}): Rig {
  const factory = options.factory ?? fakeContextFactory({ state: "suspended", resumeMode: "run" });
  const fetch = new FakeFetch();
  const speech = fakeSpeech();
  const clock = new FakeClock(10_000);
  const page: { visibility: DocumentVisibilityState } = { visibility: "visible" };
  const listeners = new Set<() => void>();
  const life = {
    visible: true,
    fire(): void {
      for (const listener of [...listeners]) listener();
    },
  };
  const engine = createAudioEngine({
    createContext: factory.create,
    lifecycle: {
      visible: () => life.visible,
      subscribe: (listener: () => void) => {
        listeners.add(listener);
        return () => {
          listeners.delete(listener);
        };
      },
    },
    speech: speech.port,
    fetchBytes: fetch.fetchBytes,
    now: clock.now,
    visibility: () => (page.visibility === "hidden" || !life.visible ? "hidden" : "visible"),
    lines: LINES,
    manifest: MANIFEST,
    ...options.engine,
  });
  engines.push(engine);
  return { engine, factory, fetch, speech, clock, page, life };
}

/** Unlocks and hands back the one context it built. */
function unlocked(r: Rig): FakeAudio {
  r.engine.unlock();
  return r.factory.last();
}

/** Moves every clock the engine can read, then lets settled promises run. */
async function elapse(r: Rig, ms: number): Promise<void> {
  r.clock.advance(ms);
  for (const audio of r.factory.made) audio.advance(ms / 1000);
  await vi.advanceTimersByTimeAsync(ms);
  await settle();
}

/** The synchronous `elapse`, for loops of SFX that need no promise to settle. */
function tick(r: Rig, ms: number): void {
  r.clock.advance(ms);
  for (const audio of r.factory.made) audio.advance(ms / 1000);
  vi.advanceTimersByTime(ms);
}

type Buses = { compressor: FakeNode; master: FakeNode; sfx: FakeNode; sfxDuck: FakeNode; voice: FakeNode };

/** The graph unlock() builds: sfx → its duck (R669) and voice → master → compressor → destination. */
function buses(audio: FakeAudio): Buses {
  const compressors = audio.nodesOf("compressor");
  expect(compressors, "one DynamicsCompressor").toHaveLength(1);
  const compressor = must(compressors[0], "the compressor");
  const masters = audio.inputsOf(compressor).filter((n) => n.kind === "gain");
  expect(masters, "one master gain into the compressor").toHaveLength(1);
  const master = must(masters[0], "the master gain");
  const feeds = audio.inputsOf(master).filter((n) => n.kind === "gain");
  const near = (n: FakeNode, level: number): boolean => Math.abs(n.param("gain").settled() - level) < 1e-6;
  const voice = feeds.filter((n) => near(n, LEVELS.voice));
  expect(voice, "one voice bus into master, at the voice level").toHaveLength(1);
  const sfx = feeds.flatMap((duck) => audio.inputsOf(duck).filter((n) => n.kind === "gain" && near(n, LEVELS.sfx)));
  expect(sfx, "one sfx bus into master through its duck, at the sfx level").toHaveLength(1);
  const sfxBus = must(sfx[0], "the sfx bus");
  const sfxDuck = must(
    feeds.find((n) => sfxBus.connections.includes(n)),
    "the sfx duck",
  );
  return { compressor, master, sfx: sfxBus, sfxDuck, voice: must(voice[0], "the voice bus") };
}

type VoiceCue = Extract<PlayedCue, { kind: "voice" }>;

function voiceEntries(r: Rig): VoiceCue[] {
  return r.engine.log().filter((c): c is VoiceCue => c.kind === "voice");
}

function lastVoice(r: Rig): VoiceCue | undefined {
  return voiceEntries(r).at(-1);
}

/** Buffer sources that have been started and can be heard through the voice bus. */
function voiceSources(audio: FakeAudio, voiceBus: FakeNode): FakeNode[] {
  return audio.startedSources().filter((n) => n.kind === "bufferSource" && audio.reaches(n, voiceBus));
}

/** The gain the music bus plays through, which a dip lowers (R631). */
function musicDuckOf(r: Rig, audio: FakeAudio): FakeNode {
  const music = audio.nodeOf(must(r.engine.musicOutput(), "the music bus").input);
  return must(
    music.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain"),
    "the music duck",
  );
}

/** What was scheduled on a gain, in order, without the values written directly. */
const scheduled = (node: FakeNode): ParamEvent[] => node.param("gain").events.filter((e) => e.method !== "value");
const cancelled = (time: number): ParamEvent => ({ method: "cancelScheduledValues", time });
const toward = (value: number, time: number, timeConstant: number): ParamEvent => ({ method: "setTargetAtTime", value, time, timeConstant });
const dipped = (time: number): ParamEvent => toward(MUSIC_DUCK_GAIN, time, MUSIC_DUCK_ATTACK_TC_S);
const lifted = (time: number): ParamEvent => toward(1, time, MUSIC_DUCK_RELEASE_TC_S);

/** Loads recipes that build no node and each last `seconds`, so a cue's end is exact; call it before `rig`. */
function flatRecipes(seconds = 0.5): { recipe: Mock<SfxRecipe>; renderSfx: Mock<typeof sfxRecipes.renderSfx> } {
  const recipe = vi.fn<SfxRecipe>(() => seconds);
  const renderSfx = vi.fn<typeof sfxRecipes.renderSfx>(() => seconds);
  const flat: Partial<Record<SfxId, SfxSpec>> = {};
  for (const id of SFX_IDS) flat[id] = { ...SFX[id], recipe };
  setSfxForTests({ ...sfxRecipes, SFX: { ...SFX, ...flat }, renderSfx });
  return { recipe, renderSfx };
}

beforeEach(() => {
  vi.useFakeTimers();
  localStorage.clear();
  resetAudioSettingsForTests();
  writeAudioSettings({ ...LEVELS, muted: false, voiceOn: true });
  // #4428: every test starts with the recipes loaded (the last may have emptied them), as after first paint.
  setSfxForTests(sfxRecipes);
});

afterEach(() => {
  setSfxForTests(null);
  setSoundTablesForTests(null);
  for (const engine of engines.splice(0)) {
    try {
      engine.dispose();
    } catch {
      // A dispose that throws is not what these tests are about.
    }
  }
  setAudioEngineForTests(null);
  resetAudioSettingsForTests();
  localStorage.clear();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

/* B1 and B3: before a gesture, and with no Web Audio at all */

describe("fetchAudioBytes", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("reads a file's bytes, and a refusal throws naming who asked (#2160)", async () => {
    const bytes = new ArrayBuffer(4);
    vi.stubGlobal("fetch", vi.fn(async () => Promise.resolve(new Response(bytes, { status: 200 }))));
    expect((await fetchAudioBytes("/a.ogg")).byteLength).toBe(4);
    vi.stubGlobal("fetch", vi.fn(async () => Promise.resolve(new Response(null, { status: 404 }))));
    await expect(fetchAudioBytes("/a.ogg")).rejects.toThrow("audio: GET /a.ogg answered 404");
    await expect(fetchAudioBytes("/m.ogg", "music")).rejects.toThrow("music: GET /m.ogg answered 404");
  });

  it("#7680 a fetch that never answers rejects at the timeout and aborts its signal", async () => {
    const signals: AbortSignal[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((_input: string | URL, init?: RequestInit) => {
        if (init?.signal != null) signals.push(init.signal);
        return new Promise<Response>(() => {});
      }),
    );
    const pending = fetchAudioBytes("/a.ogg");
    const outcome = pending.then(
      () => "resolved",
      (cause: unknown) => cause,
    );
    await vi.advanceTimersByTimeAsync(AUDIO_FETCH_TIMEOUT_MS);
    const error = (await outcome) as Error;
    expect(error.message).toContain("timed out");
    expect(signals).toHaveLength(1);
    expect(signals[0]?.aborted).toBe(true);
  });

  it("#7925 a download that sends no headers rejects with FetchTimeoutError, not the fetch's AbortError", async () => {
    const signals: AbortSignal[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((_input: string | URL, init?: RequestInit) => {
        const signal = init?.signal;
        if (signal == null) throw new Error("no signal");
        signals.push(signal);
        // A browser rejects the fetch's promise synchronously inside `abort()`, with the signal's reason.
        return new Promise<Response>((_resolve, reject) => {
          signal.addEventListener("abort", () => {
            reject(signal.reason);
          });
        });
      }),
    );
    const outcome = fetchAudioBytes("/a.ogg").then(
      () => "resolved",
      (cause: unknown) => cause,
    );
    await vi.advanceTimersByTimeAsync(AUDIO_FETCH_TIMEOUT_MS);
    const error = (await outcome) as FetchTimeoutError;
    expect(error).toBeInstanceOf(FetchTimeoutError);
    expect(error.url).toBe("/a.ogg");
    expect(signals[0]?.aborted).toBe(true);
  });

  it("R9520000 a sound file that arrives slowly but steadily gives its bytes", async () => {
    let source!: ReadableStreamDefaultController<Uint8Array>;
    const body = new ReadableStream<Uint8Array>({
      start(controller) {
        source = controller;
      },
    });
    vi.stubGlobal("fetch", vi.fn(async () => Promise.resolve(new Response(body, { status: 200 }))));
    const pending = fetchAudioBytes("/a.ogg");
    for (let i = 0; i < 6; i += 1) {
      await vi.advanceTimersByTimeAsync(AUDIO_FETCH_TIMEOUT_MS - 1);
      source.enqueue(new Uint8Array(4));
    }
    source.close();
    expect((await pending).byteLength).toBe(24);
  });

  it("#7891 a body that stalls after fast headers still rejects at the timeout", async () => {
    const signals: AbortSignal[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((_input: string | URL, init?: RequestInit) => {
        if (init?.signal != null) signals.push(init.signal);
        // A body that sends nothing and never ends.
        return Promise.resolve(new Response(new ReadableStream<Uint8Array>(), { status: 200 }));
      }),
    );
    const pending = fetchAudioBytes("/a.ogg");
    const outcome = pending.then(
      () => "resolved",
      (cause: unknown) => cause,
    );
    await vi.advanceTimersByTimeAsync(AUDIO_FETCH_TIMEOUT_MS);
    const error = (await outcome) as FetchTimeoutError;
    expect(error).toBeInstanceOf(FetchTimeoutError);
    expect(error.url).toBe("/a.ogg");
    expect(signals).toHaveLength(1);
    expect(signals[0]?.aborted).toBe(true);
  });
});

describe("B1 nothing exists before the first gesture", () => {
  it("B1 builds no AudioContext, refuses every cue and logs nothing until unlock()", async () => {
    const r = rig();

    expect(r.engine.state()).toBe("locked");
    expect(r.engine.playSfx("draw")).toBe(false);
    expect(r.engine.playSfx("impact", { amount: 3 }, 100)).toBe(false);
    expect(r.engine.playVoice("core-004", "play")).toBe(false);
    expect(r.engine.playVoice("core-005", "cast", 150)).toBe(false);
    r.engine.preloadVoices(["core-004-play", "core-008-death"]);
    await elapse(r, 5_000);

    expect(r.factory.create).not.toHaveBeenCalled();
    expect(r.engine.contextsCreated()).toBe(0);
    expect(r.engine.state()).toBe("locked");
    expect(r.engine.log()).toEqual([]);
    expect(r.fetch.fetchBytes).not.toHaveBeenCalled();
    expect(r.speech.speak).not.toHaveBeenCalled();
  });

  it("B1 the first unlock() builds exactly one context and leaves the locked state", () => {
    const r = rig();
    r.engine.unlock();

    expect(r.factory.create).toHaveBeenCalledTimes(1);
    expect(r.engine.contextsCreated()).toBe(1);
    expect(r.engine.state()).not.toBe("locked");
    expect(r.engine.state()).not.toBe("unsupported");
  });
});

describe("B3 with no Web Audio every call is a refused no-op", () => {
  it("B3 createContext: null is unsupported, and unlock and every play call do nothing", async () => {
    const r = rig({ engine: { createContext: null } });

    expect(r.engine.state()).toBe("unsupported");
    expect(() => r.engine.unlock()).not.toThrow();
    expect(r.engine.state()).toBe("unsupported");
    expect(r.engine.playSfx("draw")).toBe(false);
    expect(r.engine.playSfx("victory", {}, 0)).toBe(false);
    expect(r.engine.playVoice("core-004", "play", 150)).toBe(false);
    expect(r.engine.playVoice("core-005", "cast")).toBe(false);
    expect(() => r.engine.preloadVoices(["core-004-play"])).not.toThrow();
    await elapse(r, 5_000);

    expect(r.engine.log()).toEqual([]);
    expect(r.engine.contextsCreated()).toBe(0);
    expect(r.fetch.fetchBytes).not.toHaveBeenCalled();
    expect(r.speech.speak).not.toHaveBeenCalled();
  });

  it("B3 jsdom has no AudioContext, so a default engine and the singleton are unsupported", () => {
    const w = window as Window & { AudioContext?: unknown; webkitAudioContext?: unknown };
    expect(w.AudioContext, "jsdom provides no AudioContext").toBeUndefined();
    expect(w.webkitAudioContext).toBeUndefined();

    const engine = createAudioEngine();
    engines.push(engine);
    expect(engine.state()).toBe("unsupported");
    expect(() => engine.unlock()).not.toThrow();
    expect(engine.playSfx("uiClick")).toBe(false);
    expect(engine.playVoice("core-004", "play")).toBe(false);
    expect(engine.log()).toEqual([]);

    setAudioEngineForTests(null);
    const single = getAudioEngine();
    expect(getAudioEngine()).toBe(single);
    expect(single.state()).toBe("unsupported");
    expect(single.contextsCreated()).toBe(0);
  });

  it("B3 setAudioEngineForTests replaces the singleton, and null drops it", () => {
    const r = rig();
    setAudioEngineForTests(r.engine);
    expect(getAudioEngine()).toBe(r.engine);

    setAudioEngineForTests(null);
    const fresh = getAudioEngine();
    expect(fresh).not.toBe(r.engine);
    expect(fresh.state()).toBe("unsupported");
  });
});

describe("B3 the page's own ports and defaults", () => {
  type Utterance = {
    text: string;
    lang: string;
    pitch: number;
    rate: number;
    volume: number;
    onend: (() => void) | null;
    onerror: (() => void) | null;
  };
  type PageSpeech = { synth: { speak: Mock<(u: Utterance) => void>; cancel: Mock<() => void> }; made: Utterance[] };

  function stubSpeech(): PageSpeech {
    const made: Utterance[] = [];
    class PageUtterance implements Utterance {
      lang = "";
      pitch = 1;
      rate = 1;
      volume = 1;
      onend: (() => void) | null = null;
      onerror: (() => void) | null = null;
      readonly text: string;
      constructor(text: string) {
        this.text = text;
        made.push(this);
      }
    }
    const synth = { speak: vi.fn<(u: Utterance) => void>(), cancel: vi.fn<() => void>() };
    vi.stubGlobal("speechSynthesis", synth);
    vi.stubGlobal("SpeechSynthesisUtterance", PageUtterance);
    return { synth, made };
  }

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("B9 browserSpeechPort is null unless the page has both speechSynthesis and SpeechSynthesisUtterance", () => {
    expect(browserSpeechPort()).toBeNull();
    stubSpeech();
    expect(browserSpeechPort()).not.toBeNull();
    vi.stubGlobal("speechSynthesis", undefined);
    expect(browserSpeechPort()).toBeNull();
    stubSpeech();
    vi.stubGlobal("SpeechSynthesisUtterance", undefined);
    expect(browserSpeechPort()).toBeNull();
  });

  it("B9 browserSpeechPort speaks en-US at the voice's pitch, rate and volume, and ends a line once", () => {
    const { synth, made } = stubSpeech();
    const port = must(browserSpeechPort(), "the port");
    const ended = vi.fn();
    port.speak("Double or nothing", { pitch: 1.1, rate: 0.9, volume: 0.4 }, ended);
    const line = must(made[0], "the utterance");
    expect(synth.speak).toHaveBeenCalledWith(line);
    expect(line).toMatchObject({ text: "Double or nothing", lang: "en-US", pitch: 1.1, rate: 0.9, volume: 0.4 });
    line.onend?.();
    line.onerror?.();
    expect(ended).toHaveBeenCalledTimes(1);

    const failed = vi.fn();
    port.speak("Plain.", { pitch: 1, rate: 1, volume: 1 }, failed);
    must(made[1], "the second utterance").onerror?.();
    expect(failed).toHaveBeenCalledTimes(1);
  });

  it("B9 browserSpeechPort ends a line whose speak throws, and its cancel swallows a throw", () => {
    const { synth } = stubSpeech();
    const port = must(browserSpeechPort(), "the port");
    synth.speak.mockImplementation(() => {
      throw new Error("busy");
    });
    const ended = vi.fn();
    port.speak("Hello.", { pitch: 1, rate: 1, volume: 1 }, ended);
    expect(ended).toHaveBeenCalledTimes(1);

    port.cancel();
    expect(synth.cancel).toHaveBeenCalledTimes(1);
    synth.cancel.mockImplementation(() => {
      throw new Error("gone");
    });
    expect(() => port.cancel()).not.toThrow();
  });

  it("B9 a default engine speaks a line with no file through the page's speechSynthesis", async () => {
    const { synth, made } = stubSpeech();
    const r = rig({ engine: { speech: undefined } });
    unlocked(r);
    expect(r.engine.playVoice("core-005", "cast", 0)).toBe(true);
    await elapse(r, 10);
    expect(synth.speak).toHaveBeenCalledTimes(1);
    expect(made[0]?.text).toBe("Hoarding is self care.");
  });

  it("B3 browserLifecycle reads the page's visibility and hears visibilitychange, pagehide and pageshow until unsubscribed", () => {
    const life = must(browserLifecycle(), "the lifecycle");
    const visibility = vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
    expect(life.visible()).toBe(false);
    visibility.mockReturnValue("visible");
    expect(life.visible()).toBe(true);

    const heard = vi.fn();
    const fire = (): void => {
      document.dispatchEvent(new Event("visibilitychange"));
      window.dispatchEvent(new Event("pagehide"));
      window.dispatchEvent(new Event("pageshow"));
    };
    const off = life.subscribe(heard);
    fire();
    expect(heard).toHaveBeenCalledTimes(3);
    off();
    fire();
    expect(heard).toHaveBeenCalledTimes(3);
  });

  it("B3 a default engine follows the page's lifecycle: hiding it cancels a speaking line", async () => {
    const r = rig({ engine: { lifecycle: undefined } });
    unlocked(r);
    expect(r.engine.playVoice("core-005", "cast", 0)).toBe(true);
    await elapse(r, 10);
    expect(r.speech.spoken).toHaveLength(1);

    vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
    document.dispatchEvent(new Event("visibilitychange"));
    expect(r.speech.cancel).toHaveBeenCalledTimes(1);
    expect(r.engine.speaking()).toBe(false);
  });

  it.each(["AudioContext", "webkitAudioContext"])("B3 a default engine builds its context with the page's %s", (name) => {
    const factory = fakeContextFactory({ state: "suspended", resumeMode: "run" });
    vi.stubGlobal(name, function PageContext(): AudioContext {
      return factory.create();
    });
    const engine = createAudioEngine({ lifecycle: null, speech: null, lines: LINES, manifest: MANIFEST });
    engines.push(engine);
    engine.unlock();
    expect(factory.create).toHaveBeenCalledTimes(1);
    expect(engine.state()).toBe("running");
  });

  it("B3 a default engine reads performance.now() and the document's visibility", () => {
    vi.spyOn(performance, "now").mockReturnValue(4_321);
    const visibility = vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
    const factory = fakeContextFactory({ state: "suspended", resumeMode: "run" });
    const engine = createAudioEngine({ createContext: factory.create, lifecycle: null, speech: null, lines: LINES, manifest: MANIFEST });
    engines.push(engine);
    engine.unlock();
    expect(engine.playSfx("draw")).toBe(false);
    visibility.mockReturnValue("visible");
    expect(engine.playSfx("draw")).toBe(true);
    expect(engine.log()).toEqual([expect.objectContaining({ kind: "sfx", id: "draw", atMs: 4_321 })]);
  });
});

// B4: the graph and its gains
describe("B4 the bus graph", () => {
  it("B4 unlock wires sfx and voice buses into master, master into a compressor, and that into the destination", () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);

    expect(bus.compressor.connections).toContain(audio.destination);
    expect(bus.master.connections).toContain(bus.compressor);
    expect(bus.sfx.connections).toContain(bus.sfxDuck);
    expect(bus.sfxDuck.connections).toContain(bus.master);
    expect(bus.voice.connections).toContain(bus.master);
    expect(bus.master.param("gain").settled()).toBeCloseTo(LEVELS.master, 6);
    expect(bus.sfx.param("gain").settled()).toBeCloseTo(LEVELS.sfx, 6);
    expect(bus.voice.param("gain").settled()).toBeCloseTo(LEVELS.voice, 6);
    expect(audio.violations).toEqual([]);
  });

  it("B4 the master DynamicsCompressor is set as a hard-knee limiter (mix.ts LIMITER), not the default 30 dB knee", () => {
    const audio = unlocked(rig());
    const { compressor } = buses(audio);

    expect(compressor.param("threshold").settled()).toBeCloseTo(LIMITER.thresholdDb, 6);
    expect(compressor.param("knee").settled()).toBeCloseTo(LIMITER.kneeDb, 6);
    expect(compressor.param("ratio").settled()).toBeCloseTo(LIMITER.ratio, 6);
    expect(compressor.param("attack").settled()).toBeCloseTo(LIMITER.attackS, 6);
    expect(compressor.param("release").settled()).toBeCloseTo(LIMITER.releaseS, 6);
    expect(LIMITER.kneeDb, "a hard knee: a lone cue passes untouched").toBe(0);
  });

  it("B4 muted holds the master bus at 0 while the sfx and voice buses keep their levels", () => {
    writeAudioSettings({ muted: true });
    const audio = unlocked(rig());
    const bus = buses(audio);

    expect(bus.master.param("gain").settled()).toBe(0);
    expect(bus.sfx.param("gain").settled()).toBeCloseTo(LEVELS.sfx, 6);
    expect(bus.voice.param("gain").settled()).toBeCloseTo(LEVELS.voice, 6);
  });

  it("B4 a later writeAudioSettings reaches each live bus through setTargetAtTime", () => {
    const audio = unlocked(rig());
    const bus = buses(audio);
    audio.currentTime = 7.25;

    const lastTarget = (node: FakeNode) => node.param("gain").targets().at(-1);

    writeAudioSettings({ master: 0.2 });
    expect(lastTarget(bus.master)).toMatchObject({ time: 7.25, timeConstant: GAIN_SMOOTHING_S });
    expect(lastTarget(bus.master)?.value).toBeCloseTo(0.2, 6);

    writeAudioSettings({ sfx: 0.9 });
    expect(lastTarget(bus.sfx)).toMatchObject({ time: 7.25, timeConstant: GAIN_SMOOTHING_S });
    expect(lastTarget(bus.sfx)?.value).toBeCloseTo(0.9, 6);

    writeAudioSettings({ voice: 0.1 });
    expect(lastTarget(bus.voice)).toMatchObject({ time: 7.25, timeConstant: GAIN_SMOOTHING_S });
    expect(lastTarget(bus.voice)?.value).toBeCloseTo(0.1, 6);

    writeAudioSettings({ muted: true });
    expect(lastTarget(bus.master)).toMatchObject({ value: 0, time: 7.25, timeConstant: GAIN_SMOOTHING_S });

    writeAudioSettings({ muted: false });
    expect(lastTarget(bus.master)?.value).toBeCloseTo(0.2, 6);
    expect(audio.violations).toEqual([]);
  });
});

// B5: the acceptance gate and the log
describe("B5 the acceptance gate", () => {
  it("B5 an accepted sfx returns true, is logged, and plays through the sfx bus from currentTime + delayMs/1000", () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    audio.currentTime = 2;
    const before = audio.nodes.length;

    expect(r.engine.playSfx("impact", { amount: 4 }, 250)).toBe(true);

    expect(r.engine.log().at(-1)).toMatchObject({ kind: "sfx", id: "impact", params: { amount: 4 }, delayMs: 250 });
    const sources = audio.nodes.slice(before).filter((n) => n.started);
    expect(sources.length, "the recipe started at least one source").toBeGreaterThan(0);
    for (const source of sources) {
      expect(must(source.startTime, "a start time")).toBeGreaterThanOrEqual(2.25 - 1e-9);
      expect(audio.reaches(source, bus.sfx), `${source.kind} is heard through the sfx bus`).toBe(true);
      expect(audio.reaches(source, bus.voice), `${source.kind} stays off the voice bus`).toBe(false);
    }
    expect(audio.violations).toEqual([]);
  });

  it("B5 while muted playSfx and playVoice return false and log nothing", async () => {
    const r = rig();
    unlocked(r);
    writeAudioSettings({ muted: true });

    expect(r.engine.playSfx("draw")).toBe(false);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(false);
    expect(r.engine.playVoice("core-005", "cast", 0)).toBe(false);
    await elapse(r, 1_000);

    expect(r.engine.log()).toEqual([]);
    expect(r.fetch.fetchBytes).not.toHaveBeenCalled();
    expect(r.speech.speak).not.toHaveBeenCalled();
  });

  it("B5 while the page is hidden playSfx and playVoice return false and log nothing, and accept again once visible", () => {
    const r = rig();
    unlocked(r);
    r.page.visibility = "hidden";

    expect(r.engine.playSfx("draw")).toBe(false);
    expect(r.engine.playVoice("core-004", "play")).toBe(false);
    expect(r.engine.log()).toEqual([]);

    r.page.visibility = "visible";
    expect(r.engine.playSfx("draw")).toBe(true);
    expect(r.engine.log()).toHaveLength(1);
  });

  it("R3332002 sfxOutput is null while the page is hidden and returns once it is visible", () => {
    const r = rig();
    unlocked(r);
    expect(r.engine.sfxOutput()).not.toBeNull();
    r.page.visibility = "hidden";
    expect(r.engine.sfxOutput()).toBeNull();
    r.page.visibility = "visible";
    expect(r.engine.sfxOutput()).not.toBeNull();
  });

  it("hidden: only the clock alarm's own beats (alarm flag) are accepted while hidden", () => {
    const r = rig();
    unlocked(r);
    r.page.visibility = "hidden";

    // The alarm's own beats carry the caller-scoped exemption (stepClockAlarm's `{ alarm: true }`).
    expect(r.engine.playSfx("heartbeat", undefined, undefined, { alarm: true })).toBe(true);
    expect(r.engine.playSfx("clockTick", { amount: 3 }, undefined, { alarm: true })).toBe(true);
    // Without the flag they stay silent, as a set-piece bed's `clockTick` through the director does.
    expect(r.engine.playSfx("heartbeat")).toBe(false);
    expect(r.engine.playSfx("clockTick", { amount: 5 })).toBe(false);
    expect(r.engine.playSfx("draw")).toBe(false);
    expect(r.engine.playVoice("core-004", "play")).toBe(false);
    expect(r.engine.log().map((c) => (c.kind === "sfx" ? c.id : c.kind))).toEqual(["heartbeat", "clockTick"]);

    r.page.visibility = "visible";
    expect(r.engine.playSfx("draw")).toBe(true);
    expect(r.engine.log()).toHaveLength(3);
  });

  it("hidden: muted still refuses the alarm", () => {
    const r = rig();
    unlocked(r);
    writeAudioSettings({ muted: true });
    r.page.visibility = "hidden";

    expect(r.engine.playSfx("heartbeat", undefined, undefined, { alarm: true })).toBe(false);
    expect(r.engine.playSfx("clockTick", { amount: 3 }, undefined, { alarm: true })).toBe(false);
    expect(r.engine.log()).toEqual([]);
  });

  it("B5 voiceOn false refuses playVoice but still accepts playSfx", async () => {
    const r = rig();
    unlocked(r);
    writeAudioSettings({ voiceOn: false });

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(false);
    expect(r.engine.playVoice("core-005", "cast", 0)).toBe(false);
    await elapse(r, 1_000);
    expect(voiceEntries(r)).toEqual([]);
    expect(r.speech.speak).not.toHaveBeenCalled();

    expect(r.engine.playSfx("summon")).toBe(true);
    expect(r.engine.log().map((c) => c.kind)).toEqual(["sfx"]);
  });

  it("B5 a closed context refuses every cue", () => {
    const r = rig();
    const audio = unlocked(r);
    audio.state = "closed";

    expect(r.engine.state()).toBe("closed");
    expect(r.engine.playSfx("draw")).toBe(false);
    expect(r.engine.playVoice("core-004", "play")).toBe(false);
    expect(r.engine.log()).toEqual([]);
  });

  it("B5 a hidden card's id is refused even when the tables name a line and a file for it", async () => {
    const lines: CardAudioTable = {
      ...LINES,
      cards: { ...LINES.cards, [HIDDEN_DEF_ID]: { kind: "unit", play: { voice: "narrator", text: "You cannot see me." } } },
    };
    const manifest: VoiceManifest = { ...MANIFEST, files: { ...MANIFEST.files, [`${HIDDEN_DEF_ID}-play`]: FILE } };
    const r = rig({ engine: { lines, manifest } });
    unlocked(r);

    expect(r.engine.playVoice(HIDDEN_DEF_ID, "play", 0)).toBe(false);
    await elapse(r, 1_000);
    expect(r.engine.log()).toEqual([]);
    expect(r.fetch.fetchBytes).not.toHaveBeenCalled();
    expect(r.speech.speak).not.toHaveBeenCalled();
  });

  it("B5 playVoice never throws: a clock that fails refuses the line", () => {
    const r = rig({
      engine: {
        now: () => {
          throw new Error("the clock failed");
        },
      },
    });
    unlocked(r);

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(false);
    expect(r.engine.scope().playVoice("core-005", "cast", 0)).toBe(false);
    expect(r.engine.log()).toEqual([]);
  });

  it("B5 log() hands back a copy: a cue accepted later leaves a log read before it as it was", () => {
    const r = rig();
    unlocked(r);
    const before = r.engine.log();

    expect(r.engine.playSfx("draw")).toBe(true);
    expect(before).toEqual([]);
    expect(r.engine.log()).toHaveLength(1);
  });

  it("B5 the log keeps only the last LOG_LIMIT accepted cues, oldest first", () => {
    const r = rig();
    unlocked(r);
    const total = LOG_LIMIT + 5;

    for (let i = 0; i < total; i += 1) {
      tick(r, 2_000);
      expect(r.engine.playSfx("uiClick", undefined, i), `cue ${String(i)}`).toBe(true);
    }

    const log = r.engine.log();
    expect(log).toHaveLength(LOG_LIMIT);
    expect(log.map((c) => c.delayMs)).toEqual(Array.from({ length: LOG_LIMIT }, (_, k) => k + 5));
  });

  it("B5 clearLog empties the log", () => {
    const r = rig();
    unlocked(r);
    r.engine.playSfx("draw");
    r.engine.clearLog();
    expect(r.engine.log()).toEqual([]);
  });

  it("#4428 a sound asked for before the recipes load is skipped without an error", async () => {
    const deferred = deferSfxForTests();
    try {
      const r = rig();
      const audio = unlocked(r);
      const before = audio.nodes.length;

      expect(r.engine.playSfx("draw")).toBe(false);
      expect(r.engine.playSfx("impact", { amount: 4 })).toBe(false);
      await settle();

      expect(r.engine.log()).toEqual([]);
      expect(audio.nodes.length, "no source is built for a skipped sound").toBe(before);
      expect(audio.violations).toEqual([]);
    } finally {
      deferred.resolve(sfxRecipes);
    }
  });

  it("#4428 the same sound plays once the recipes have loaded", async () => {
    const deferred = deferSfxForTests();
    try {
      const r = rig();
      const audio = unlocked(r);
      const bus = buses(audio);

      expect(r.engine.playSfx("impact", { amount: 4 }, 250)).toBe(false);
      expect(r.engine.log()).toEqual([]);

      deferred.resolve(sfxRecipes);
      await settle();

      // Past the unlock's silent frame: only the recipe's sources count, as in B5 above.
      const before = audio.nodes.length;
      expect(r.engine.playSfx("impact", { amount: 4 }, 250)).toBe(true);
      expect(r.engine.log().at(-1)).toMatchObject({ kind: "sfx", id: "impact", params: { amount: 4 }, delayMs: 250 });
      const sources = audio.nodes.slice(before).filter((n) => n.started);
      expect(sources.length, "the recipe started at least one source").toBeGreaterThan(0);
      for (const source of sources) {
        expect(audio.reaches(source, bus.sfx), `${source.kind} is heard through the sfx bus`).toBe(true);
      }
      expect(audio.violations).toEqual([]);
    } finally {
      setSfxForTests(null);
    }
  });
});

// B6: SFX retrigger and polyphony
describe("B6 SFX limits", () => {
  it("B6 the same id again within SFX_RETRIGGER_MS is refused and not logged, while another id is accepted", () => {
    const r = rig();
    unlocked(r);

    expect(r.engine.playSfx("draw")).toBe(true);
    tick(r, SFX_RETRIGGER_MS - 1);
    expect(r.engine.playSfx("draw")).toBe(false);
    expect(r.engine.playSfx("draw", { amount: 2 }, 50)).toBe(false);
    expect(r.engine.playSfx("play")).toBe(true);

    expect(r.engine.log().map((c) => (c.kind === "sfx" ? c.id : c.defId))).toEqual(["draw", "play"]);
  });

  it("B6 the same id is accepted again once SFX_RETRIGGER_MS has passed", () => {
    const r = rig();
    unlocked(r);

    expect(r.engine.playSfx("draw")).toBe(true);
    tick(r, SFX_RETRIGGER_MS);
    expect(r.engine.playSfx("draw")).toBe(true);
    expect(r.engine.log()).toHaveLength(2);
  });

  it("accepts every rapid sand tap without consuming ordinary SFX polyphony", () => {
    const r = rig();
    unlocked(r);
    const taps = SFX_MAX_VOICES + 3;

    for (let tap = 0; tap < taps; tap += 1) {
      expect(r.engine.playSfx("sand", { sandVariant: tap % 4, sandBuild: tap + 1 }), `sand tap ${String(tap)}`).toBe(true);
    }
    expect(r.engine.log().filter((cue) => cue.kind === "sfx" && cue.id === "sand")).toHaveLength(taps);
    expect(r.engine.playSfx("draw"), "sand must not spend the ordinary SFX voice budget").toBe(true);
  });

  it("plays each playmat tap in a rapid burst, past the retrigger window and the voice cap (#1954)", () => {
    const taps: SfxId[] = ["tapWood", "tapFelt", "tapStone", "tapNeon", "tapParchment", "tapAstral"];
    for (const id of taps) {
      const r = rig();
      unlocked(r);
      const bursts = SFX_MAX_VOICES + 3;

      for (let tap = 0; tap < bursts; tap += 1) {
        expect(r.engine.playSfx(id, { sandVariant: tap % 4, sandBuild: tap + 1 }), `${id} tap ${String(tap)}`).toBe(true);
      }
      expect(r.engine.log().filter((cue) => cue.kind === "sfx" && cue.id === id)).toHaveLength(bursts);
      expect(r.engine.playSfx("draw"), `${id} must not spend the ordinary SFX voice budget`).toBe(true);
    }
  });

  it("B6 with SFX_MAX_VOICES cues still sounding the next cue is refused, and accepted once they end", () => {
    const r = rig();
    unlocked(r);
    const ids: SfxId[] = [...SFX_IDS].sort((a, b) => SFX[b].durationMs - SFX[a].durationMs).slice(0, SFX_MAX_VOICES + 1);
    const extra = must(ids.pop(), "one id beyond the cap");

    for (const id of ids) expect(r.engine.playSfx(id), id).toBe(true);
    expect(r.engine.playSfx(extra)).toBe(false);
    expect(r.engine.log()).toHaveLength(SFX_MAX_VOICES);

    tick(r, Math.max(...SFX_IDS.map((id) => SFX[id].durationMs)) + 50);
    expect(r.engine.playSfx(extra)).toBe(true);
    expect(r.engine.log()).toHaveLength(SFX_MAX_VOICES + 1);
  });

  it("B6 a cue's delay counts toward how long it is still sounding", () => {
    const r = rig();
    unlocked(r);
    const longest = Math.max(...SFX_IDS.map((id) => SFX[id].durationMs));
    const ids = SFX_IDS.slice(0, SFX_MAX_VOICES + 1);
    const extra = must(ids.at(-1), "one id beyond the cap");

    for (const id of ids.slice(0, SFX_MAX_VOICES)) expect(r.engine.playSfx(id, {}, 5_000), id).toBe(true);
    // Each was delayed by 5 s; started at once, all would have finished.
    tick(r, longest + 50);
    expect(r.engine.playSfx(extra)).toBe(false);

    tick(r, 5_000);
    expect(r.engine.playSfx(extra)).toBe(true);
  });

  it("R3334000 a fuse run's docks sent at once each sound at their own beat; two at one beat do not, nor does another id", () => {
    const r = rig();
    unlocked(r);
    const beat = SFX_RETRIGGER_MS * 5;

    expect(r.engine.playSfx("starshipDock", { amount: 1 }, 0)).toBe(true);
    expect(r.engine.playSfx("starshipDock", { amount: 2 }, beat)).toBe(true);
    expect(r.engine.playSfx("starshipDock", { amount: 3 }, beat * 2)).toBe(true);
    // Two docks at one beat stack as one; one earlier than the last but too close is refused.
    expect(r.engine.playSfx("starshipDock", { amount: 4 }, beat * 2)).toBe(false);
    expect(r.engine.playSfx("starshipDock", { amount: 4 }, beat * 2 - SFX_RETRIGGER_MS + 1)).toBe(false);
    // Every other id still reads the time it is sent (B6).
    expect(r.engine.playSfx("draw", {}, 0)).toBe(true);
    expect(r.engine.playSfx("draw", {}, beat)).toBe(false);

    expect(r.engine.log().flatMap((c) => (c.kind === "sfx" && c.id === "starshipDock" ? [c.params?.amount] : []))).toEqual([1, 2, 3]);
  });
});

/* B7 to B10: voice lines */

describe("B7 one voice at a time, and a short queue behind it", () => {
  it("B7 an equal-priority request while a line is pending waits, logged pending, and starts once the channel frees", async () => {
    const r = rig();
    unlocked(r);
    r.fetch.mode = "hang";

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(r.engine.playVoice("core-008", "play", 0)).toBe(true);
    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["pending", "pending"]);

    r.fetch.release();
    await settle();
    expect(voiceEntries(r).map((e) => e.outcome), "the first line starts; the second still waits").toEqual(["file", "pending"]);

    await elapse(r, 1_050);
    expect(voiceEntries(r).map((e) => e.outcome), "the first line ended and the waiting one took over").toEqual(["file", "file"]);
  });

  it("B7 at most VOICE_QUEUE_MAX lines wait; one more of no higher priority is refused and not logged", async () => {
    const r = rig();
    unlocked(r);
    r.fetch.mode = "hang";

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    for (let i = 0; i < VOICE_QUEUE_MAX; i += 1) expect(r.engine.playVoice("core-008", "death", 0, VOICE_PRIORITY.play), `waiter ${String(i)}`).toBe(true);
    expect(r.engine.playVoice("core-005", "cast", 0)).toBe(false);
    expect(r.engine.playVoice("core-004", "death", 0, VOICE_PRIORITY.summon)).toBe(false);

    expect(voiceEntries(r)).toHaveLength(1 + VOICE_QUEUE_MAX);
  });

  it("B7 a file line holds the channel until its buffer has played", async () => {
    const r = rig();
    unlocked(r);

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(lastVoice(r)?.outcome).toBe("file");

    await elapse(r, 500);
    expect(r.engine.playVoice("core-008", "death", 0, VOICE_PRIORITY.play), "accepted into the queue").toBe(true);
    await settle();
    expect(lastVoice(r)?.outcome, "the 1 s line is still sounding, so it waits").toBe("pending");

    await elapse(r, 600);
    expect(lastVoice(r)?.outcome, "the line has ended and the waiting one plays").toBe("file");
  });

  it("B7 a spoken line holds the channel until the speech port reports its end", async () => {
    const r = rig();
    unlocked(r);

    expect(r.engine.playVoice("core-005", "cast", 0)).toBe(true);
    await elapse(r, 10);
    expect(r.speech.spoken).toHaveLength(1);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await elapse(r, 1_000);
    expect(lastVoice(r)?.outcome, "still speaking, so it waits").toBe("pending");

    must(r.speech.spoken[0], "the spoken line").onEnd();
    await settle();
    expect(lastVoice(r)?.outcome).toBe("file");
  });

  it("B7 a spoken line that never ends frees the channel after VOICE_SPEECH_MAX_MS", async () => {
    const r = rig();
    unlocked(r);

    expect(r.engine.playVoice("core-005", "cast", 0)).toBe(true);
    await elapse(r, VOICE_SPEECH_MAX_MS - 100);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(lastVoice(r)?.outcome).toBe("pending");

    await elapse(r, 200);
    expect(lastVoice(r)?.outcome).toBe("file");
  });
});

describe("B8 voice files", () => {
  it("B8 a manifest line is fetched from /audio/voice/<defId>-<line>.m4a, decoded, and started on the voice bus at currentTime + delayMs/1000", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    audio.currentTime = 3;

    expect(r.engine.playVoice("core-004", "play", 150)).toBe(true);
    await settle();

    expect(r.fetch.urls()).toEqual([url("core-004-play")]);
    expect(audio.decodeCalls).toHaveLength(1);
    const started = voiceSources(audio, bus.voice);
    expect(started).toHaveLength(1);
    const line = must(started[0], "the line's buffer source");
    expect(line.startTime).toBeCloseTo(3.15, 6);
    expect(line.buffer?.duration).toBeCloseTo(1, 6);
    expect(audio.reaches(line, bus.sfx)).toBe(false);
    expect(lastVoice(r)).toMatchObject({ kind: "voice", defId: "core-004", line: "play", delayMs: 150, outcome: "file" });
    expect(r.speech.speak).not.toHaveBeenCalled();
    expect(audio.violations).toEqual([]);
  });

  it("#4393 voice fetches carry the manifest hash, and changing the hash changes the fetched URL", async () => {
    const manifestA: VoiceManifest = { ...MANIFEST, files: { "core-004-play": { hash: "hash-v1", bytes: 1000 } } };
    const rA = rig({ engine: { manifest: manifestA } });
    unlocked(rA);
    expect(rA.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(rA.fetch.urls()).toEqual(["/audio/voice/core-004-play.m4a?v=hash-v1"]);

    const manifestB: VoiceManifest = { ...MANIFEST, files: { "core-004-play": { hash: "hash-v2", bytes: 1000 } } };
    const rB = rig({ engine: { manifest: manifestB } });
    unlocked(rB);
    expect(rB.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(rB.fetch.urls()).toEqual(["/audio/voice/core-004-play.m4a?v=hash-v2"]);
  });

  it("B8 the log entry reads pending until the line starts, then file", async () => {
    const r = rig();
    unlocked(r);
    r.fetch.mode = "hang";

    expect(r.engine.playVoice("core-008", "death", 120)).toBe(true);
    await settle();
    expect(lastVoice(r)).toMatchObject({ kind: "voice", defId: "core-008", line: "death", delayMs: 120, outcome: "pending" });

    expect(r.fetch.release()).toBe(1);
    await settle();
    expect(lastVoice(r)?.outcome).toBe("file");
    expect(voiceEntries(r)).toHaveLength(1);
  });

  it("B8 a second play of the same key reuses the buffer and makes no second fetch", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    await elapse(r, 1_500);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();

    expect(r.fetch.fetchBytes).toHaveBeenCalledTimes(1);
    expect(audio.decodeCalls).toHaveLength(1);
    expect(voiceSources(audio, bus.voice)).toHaveLength(2);
    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["file", "file"]);
  });
});

describe("B9 the speech fallback", () => {
  it("B9 a key missing from the manifest is spoken after its delay, with its text, the persona's web voice and master × voice volume", async () => {
    const r = rig();
    unlocked(r);

    expect(r.engine.playVoice("core-005", "cast", 150)).toBe(true);
    await settle();
    expect(r.speech.speak, "not before the delay").not.toHaveBeenCalled();

    await elapse(r, 150);
    expect(r.speech.spoken).toHaveLength(1);
    const said = must(r.speech.spoken[0], "a spoken line");
    expect(said.text).toBe("Hoarding is self care.");
    expect(said.voice.pitch).toBeCloseTo(0.9, 6);
    expect(said.voice.rate).toBeCloseTo(0.95, 6);
    expect(said.voice.volume).toBeCloseTo(LEVELS.master * LEVELS.voice, 6);
    expect(r.fetch.fetchBytes).not.toHaveBeenCalled();
    expect(lastVoice(r)).toMatchObject({ defId: "core-005", line: "cast", outcome: "speech" });
  });

  it("B9 a manifest key whose fetch rejects is spoken instead, and the failed load is fetched again on the next play (B51)", async () => {
    const r = rig();
    unlocked(r);
    r.fetch.mode = "reject";

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await elapse(r, 10);
    expect(r.speech.spoken.map((s) => s.text)).toEqual(["Double or nothing, baby!"]);
    const said = must(r.speech.spoken[0], "a spoken line");
    expect(said.voice.pitch).toBeCloseTo(1.1, 6);
    expect(said.voice.rate).toBeCloseTo(1.15, 6);
    expect(said.voice.volume).toBeCloseTo(LEVELS.master * LEVELS.voice, 6);
    expect(lastVoice(r)?.outcome).toBe("speech");

    said.onEnd();
    await settle();
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await elapse(r, 10);
    expect(r.fetch.fetchBytes).toHaveBeenCalledTimes(2);
    expect(r.speech.spoken).toHaveLength(2);
  });

  it("B9 a manifest key whose decode rejects is spoken instead", async () => {
    const r = rig();
    const audio = unlocked(r);
    audio.decodeMode = "reject";

    expect(r.engine.playVoice("core-008", "death", 0)).toBe(true);
    await elapse(r, 10);

    expect(r.speech.spoken.map((s) => s.text)).toEqual(["Plain. Simple. Gone."]);
    expect(lastVoice(r)?.outcome).toBe("speech");
  });

  for (const row of [
    { defId: "core-005", line: "cast", delay: 150, fetch: "ok" },
    { defId: "core-004", line: "death", delay: 0, fetch: "reject" },
  ] as Array<{ defId: string; line: PlayableLineKind; delay: number; fetch: "ok" | "reject" }>) {
    it(`B9 with no speech port a line that cannot be heard (${row.defId} ${row.line}) ends failed, and nothing throws`, async () => {
      const r = rig({ engine: { speech: null } });
      unlocked(r);
      if (row.fetch === "reject") r.fetch.mode = "reject";

      expect(r.engine.playVoice(row.defId, row.line, row.delay)).toBe(true);
      await elapse(r, 500);

      expect(lastVoice(r)).toMatchObject({ defId: row.defId, line: row.line, outcome: "failed" });
    });
  }
});

describe("B10 late lines are dropped", () => {
  it("B10 a buffer not ready VOICE_LATE_MS after the request never starts, is logged late, and frees the channel", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    r.fetch.mode = "hang";

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await elapse(r, VOICE_LATE_MS + 10);

    expect(lastVoice(r)).toMatchObject({ defId: "core-004", line: "play", outcome: "late" });
    expect(r.engine.playVoice("core-008", "play", 0), "the channel is free again").toBe(true);

    // The late file finally arrives: it still never plays.
    expect(r.fetch.release(url("core-004-play"))).toBe(1);
    await settle();
    expect(voiceSources(audio, bus.voice)).toEqual([]);
    expect(voiceEntries(r)[0]?.outcome).toBe("late");
  });

  it("B10 a buffer that arrives inside VOICE_LATE_MS still plays", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    r.fetch.mode = "hang";

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await elapse(r, VOICE_LATE_MS - 200);
    r.fetch.release();
    await settle();

    expect(voiceSources(audio, bus.voice)).toHaveLength(1);
    expect(lastVoice(r)?.outcome).toBe("file");
  });
});

describe("R9954003 addVoices", () => {
  it("R9954003 a line of a mode's own is fetched from the address it was given, plays on the voice channel, and may be fetched ahead", async () => {
    const r = rig();
    const audio = unlocked(r);
    const address = "/audio/bartender/bobby-bar-open1.m4a?v=0123456789ab";

    r.engine.addVoices(new Map([["bobby-bar-open1", address]]));
    r.engine.preloadVoices(["bobby-bar-open1"]);
    await settle();
    expect(r.fetch.urls()).toEqual([address]);

    expect(r.engine.playVoice("bobby", "bar-open1", 0)).toBe(true);
    await settle();
    expect(r.fetch.urls()).toEqual([address]);
    expect(voiceSources(audio, buses(audio).voice)).toHaveLength(1);
    expect(lastVoice(r)).toMatchObject({ defId: "bobby", line: "bar-open1", outcome: "file" });
  });
});

describe("B11 preloadVoices", () => {
  it("B11 fetches nothing before unlock", async () => {
    const r = rig({ engine: { manifest: PRELOAD_MANIFEST } });

    r.engine.preloadVoices(PRELOAD_KEYS);
    await elapse(r, 1_000);

    expect(r.fetch.fetchBytes).not.toHaveBeenCalled();
    expect(r.factory.create).not.toHaveBeenCalled();
  });

  it("B11 a locked preload is held without fetching, and unlock fetches the held keys once", async () => {
    const r = rig({ engine: { manifest: PRELOAD_MANIFEST } });

    r.engine.preloadVoices(PRELOAD_KEYS);
    await elapse(r, 1_000);

    expect(r.factory.create).not.toHaveBeenCalled();
    expect(r.engine.contextsCreated()).toBe(0);
    expect(r.engine.log()).toEqual([]);
    expect(r.fetch.fetchBytes).not.toHaveBeenCalled();

    r.engine.unlock();
    await settle();

    const urls = r.fetch.urls();
    expect(urls).toHaveLength(VOICE_PRELOAD_MAX);
    expect(new Set(urls).size).toBe(VOICE_PRELOAD_MAX);
    for (const u of urls) expect(PRELOAD_KEYS.map((key) => url(key))).toContain(u);

    await settle();
    expect(r.fetch.urls()).toHaveLength(VOICE_PRELOAD_MAX);
  });

  it("B11 unlock fetches a held preload inside the gesture, before anything it awaits", () => {
    const r = rig();
    r.engine.preloadVoices(["core-004-play"]);
    r.engine.unlock();
    expect(r.fetch.urls()).toEqual([url("core-004-play")]);
  });

  it("B11 a muted locked preload is dropped, not held: unlock fetches nothing", async () => {
    const r = rig({ engine: { manifest: PRELOAD_MANIFEST } });
    writeAudioSettings({ ...LEVELS, muted: true, voiceOn: true });

    r.engine.preloadVoices(PRELOAD_KEYS);
    await elapse(r, 1_000);

    r.engine.unlock();
    await settle();

    expect(r.fetch.fetchBytes).not.toHaveBeenCalled();
  });

  it("B11 after unlock it fetches at most VOICE_PRELOAD_MAX manifest keys per call, never one it requested before", async () => {
    const r = rig({ engine: { manifest: PRELOAD_MANIFEST } });
    unlocked(r);
    const outside: VoiceKey[] = ["core-005-cast", "core-999-play", "core-004-cast"];
    const keys = [...outside, ...PRELOAD_KEYS];

    r.engine.preloadVoices(keys);
    await settle();
    const first = r.fetch.urls();
    expect(first).toHaveLength(VOICE_PRELOAD_MAX);
    expect(new Set(first).size).toBe(VOICE_PRELOAD_MAX);
    for (const u of first) expect(PRELOAD_KEYS.map((key) => url(key))).toContain(u);

    r.engine.preloadVoices(keys);
    await settle();
    const all = r.fetch.urls();
    expect(all).toHaveLength(PRELOAD_KEYS.length);
    expect(new Set(all)).toEqual(new Set(PRELOAD_KEYS.map((key) => url(key))));

    r.engine.preloadVoices(keys);
    await settle();
    expect(r.fetch.urls()).toHaveLength(PRELOAD_KEYS.length);
  });

  it("B11 keys outside the manifest are never fetched", async () => {
    const r = rig();
    unlocked(r);

    r.engine.preloadVoices(["core-005-cast", "core-999-death", "hidden-play"]);
    await settle();

    expect(r.fetch.fetchBytes).not.toHaveBeenCalled();
  });

  it("B11 a key already played is not fetched again by a preload, and a preloaded key plays without a second fetch", async () => {
    const r = rig();
    unlocked(r);

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    r.engine.preloadVoices(["core-004-play", "core-008-death"]);
    await settle();
    expect(r.fetch.urls()).toEqual([url("core-004-play"), url("core-008-death")]);

    await elapse(r, 1_500);
    expect(r.engine.playVoice("core-008", "death", 0)).toBe(true);
    await settle();
    expect(r.fetch.fetchBytes).toHaveBeenCalledTimes(2);
    expect(lastVoice(r)?.outcome).toBe("file");
  });
});

// B46: nothing is scheduled on a context that is not running
describe("B46 a context that is not running schedules nothing", () => {
  for (const state of ["suspended", "interrupted"] as const) {
    it(`B46 while ${state}, cues are accepted and logged, flagged, but no node is built, nothing is fetched and no line holds the channel`, async () => {
      const r = rig({ factory: fakeContextFactory({ state, resumeMode: "stay" }) });
      const audio = unlocked(r);
      const nodesAfterUnlock = audio.nodes.length;
      expect(r.engine.state()).toBe("suspended");

      for (let i = 0; i < 40; i += 1) {
        tick(r, 500);
        expect(r.engine.playSfx("impact", { amount: 5 }), `sfx ${String(i)}`).toBe(true);
        expect(r.engine.playVoice(i % 2 === 0 ? "core-004" : "core-008", "play", 150), `line ${String(i)}`).toBe(true);
      }
      await settle();

      expect(audio.nodes.length, "no node was built").toBe(nodesAfterUnlock);
      expect(r.fetch.fetchBytes).not.toHaveBeenCalled();
      const sfx = r.engine.log().filter((c) => c.kind === "sfx");
      expect(sfx).toHaveLength(40);
      expect(sfx.every((c) => c.kind === "sfx" && c.suspended === true)).toBe(true);
      expect(new Set(voiceEntries(r).map((e) => e.outcome))).toEqual(new Set(["suspended"]));
    });
  }

  it("B46 once the context runs, new cues schedule, and nothing requested while suspended ever starts", async () => {
    const r = rig({ factory: fakeContextFactory({ state: "suspended", resumeMode: "stay" }) });
    const audio = unlocked(r);
    const bus = buses(audio);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    expect(r.engine.playSfx("draw")).toBe(true);
    await settle();

    audio.state = "running";
    await elapse(r, 200);
    expect(voiceSources(audio, bus.voice), "the suspended line never starts").toEqual([]);

    expect(r.engine.playVoice("core-008", "play", 0)).toBe(true);
    await settle();
    expect(voiceSources(audio, bus.voice)).toHaveLength(1);
    expect(lastVoice(r)).toMatchObject({ defId: "core-008", outcome: "file" });
  });
});

/* B47 and B48: priorities and the queue */

describe("B47 a more important line cuts in", () => {
  it("B47 a react line during a playing file line fades that line out and stops it within VOICE_FADE_S, then plays", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);

    expect(r.engine.playVoice("core-004", "play", 0, VOICE_PRIORITY.play)).toBe(true);
    await settle();
    await elapse(r, 300);
    const [first] = voiceSources(audio, bus.voice);
    const firstSource = must(first, "the play line's source");
    const trim = must(firstSource.connections[0], "its persona gain");
    expect(trim).toBeInstanceOf(Object);

    const cutAt = audio.currentTime;
    expect(r.engine.playVoice("core-008", "death", 0, VOICE_PRIORITY.react)).toBe(true);
    await settle();

    const stop = must(firstSource.stopTime, "the cut line was stopped");
    expect(stop).toBeGreaterThanOrEqual(cutAt);
    expect(stop).toBeLessThanOrEqual(cutAt + VOICE_FADE_S + 1e-9);
    const fade = audio.paramLog.filter((p) => p.event.method === "setTargetAtTime" && p.event.value === 0 && p.param.node !== bus.voice && p.param.node !== bus.master);
    expect(fade.length, "the cut line's gain is faded to 0").toBeGreaterThan(0);
    expect(voiceSources(audio, bus.voice)).toHaveLength(2);
    expect(voiceEntries(r).map((e) => `${e.defId}-${e.line}:${e.outcome}`)).toEqual(["core-004-play:file", "core-008-death:file"]);
    expect(audio.violations).toEqual([]);
  });

  it("B47 a react line while a play line is still loading drops it: it never starts, even when its file arrives", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    r.fetch.modes.set(url("core-004-play"), "hang");

    expect(r.engine.playVoice("core-004", "play", 0, VOICE_PRIORITY.play)).toBe(true);
    await settle();
    expect(r.engine.playVoice("core-008", "death", 0, VOICE_PRIORITY.react)).toBe(true);
    await settle();
    r.fetch.release(url("core-004-play"));
    await settle();

    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["dropped", "file"]);
    expect(voiceSources(audio, bus.voice)).toHaveLength(1);
  });

  it("B47 a react line during a spoken line cancels the speech", async () => {
    const r = rig();
    unlocked(r);

    expect(r.engine.playVoice("core-005", "cast", 0, VOICE_PRIORITY.play)).toBe(true);
    await elapse(r, 10);
    expect(r.speech.spoken).toHaveLength(1);
    expect(r.engine.playVoice("core-004", "death", 0, VOICE_PRIORITY.react)).toBe(true);
    await settle();

    expect(r.speech.cancel).toHaveBeenCalled();
    expect(lastVoice(r)?.outcome).toBe("file");
  });

  it("B47 a line of equal or lower priority never cuts in", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);

    expect(r.engine.playVoice("core-004", "death", 0, VOICE_PRIORITY.react)).toBe(true);
    await settle();
    expect(r.engine.playVoice("core-008", "death", 0, VOICE_PRIORITY.react)).toBe(true);
    expect(r.engine.playVoice("core-008", "play", 0, VOICE_PRIORITY.summon)).toBe(true);
    await settle();

    const [first] = voiceSources(audio, bus.voice);
    expect(first?.stopTime ?? null).toBeNull();
    expect(voiceSources(audio, bus.voice)).toHaveLength(1);
  });

  it("B47 without a priority a line counts as a play line", async () => {
    const r = rig();
    unlocked(r);
    expect(r.engine.playVoice("core-004", "play")).toBe(true);
    expect(lastVoice(r)?.priority).toBe(VOICE_PRIORITY.play);
  });
});

describe("B48 the queue", () => {
  it("B48 when the channel frees, the most important waiting line starts first, the oldest on a tie", async () => {
    const r = rig();
    unlocked(r);

    expect(r.engine.playVoice("core-004", "death", 0, VOICE_PRIORITY.react)).toBe(true);
    await settle();
    expect(r.engine.playVoice("core-008", "play", 0, VOICE_PRIORITY.summon)).toBe(true);
    expect(r.engine.playVoice("core-008", "death", 0, VOICE_PRIORITY.react)).toBe(true);
    // Two steps, so the jump ending the first does not sweep up the second's end timer.
    await elapse(r, 900);
    await elapse(r, 150);

    expect(voiceEntries(r).map((e) => `${e.defId}-${e.line}:${e.outcome}`)).toEqual([
      "core-004-death:file",
      "core-008-play:pending",
      "core-008-death:file",
    ]);
  });

  it("B48 a line that has waited longer than VOICE_QUEUE_WAIT_MS by the time the channel frees is dropped as late", async () => {
    const r = rig({ factory: fakeContextFactory({ state: "suspended", resumeMode: "run", decodedSeconds: 3 }) });
    const audio = unlocked(r);
    const bus = buses(audio);

    expect(r.engine.playVoice("core-004", "death", 0)).toBe(true);
    await settle();
    expect(r.engine.playVoice("core-008", "play", 0)).toBe(true);
    await elapse(r, VOICE_QUEUE_WAIT_MS + 1_600);

    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["file", "late"]);
    expect(voiceSources(audio, bus.voice)).toHaveLength(1);
  });

  it("B48 with the queue full, a more important line displaces the least important waiting one", async () => {
    const r = rig();
    unlocked(r);

    expect(r.engine.playVoice("core-004", "death", 0, VOICE_PRIORITY.react)).toBe(true);
    await settle();
    for (let i = 0; i < VOICE_QUEUE_MAX; i += 1) expect(r.engine.playVoice("core-008", "play", 0, VOICE_PRIORITY.summon)).toBe(true);
    expect(r.engine.playVoice("core-008", "death", 0, VOICE_PRIORITY.play)).toBe(true);

    const outcomes = voiceEntries(r).map((e) => `${e.line}!${String(e.priority)}:${e.outcome}`);
    expect(outcomes).toContain(`play!${String(VOICE_PRIORITY.summon)}:dropped`);
    expect(outcomes.filter((o) => o.endsWith(":pending"))).toHaveLength(VOICE_QUEUE_MAX);
  });
});

// B49: a rendered line plays and holds the channel for its audible span
describe("B49 a rendered line's silent head and tail are skipped", () => {
  /** 2 s of silence with a tone from 0.30 s to 1.20 s. */
  const speechBetween = (samples: Float32Array, rate: number): void => {
    for (let i = Math.round(0.3 * rate); i < Math.round(1.2 * rate); i += 1) samples[i] = 0.25 * Math.sin(i / 7);
  };

  it("B49 start(at, offset, duration) covers the audible span, less VOICE_TRIM_LEAD_S before it and plus VOICE_TRIM_TAIL_S after", async () => {
    const r = rig({ factory: fakeContextFactory({ state: "suspended", resumeMode: "run", decodedSeconds: 2, decodedFill: speechBetween }) });
    const audio = unlocked(r);
    const bus = buses(audio);

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();

    const line = must(voiceSources(audio, bus.voice)[0], "the line");
    expect(line.playDuration).not.toBeNull();
    const offset = 0.3 - VOICE_TRIM_LEAD_S;
    const length = 1.2 + VOICE_TRIM_TAIL_S - offset;
    expect(line.endTime() - must(line.startTime, "start")).toBeCloseTo(length, 2);
    expect(audibleSpan(must(line.buffer, "buffer").proxy)).toEqual({ offsetS: expect.closeTo(offset, 3) as number, lengthS: expect.closeTo(length, 2) as number });
  });

  it("B49 the channel frees at the end of the speech, not of the buffer", async () => {
    const r = rig({ factory: fakeContextFactory({ state: "suspended", resumeMode: "run", decodedSeconds: 2, decodedFill: speechBetween }) });
    unlocked(r);

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    await elapse(r, 1_050);
    expect(r.engine.playVoice("core-008", "play", 0)).toBe(true);
    await settle();

    expect(lastVoice(r)?.outcome, "the channel was free well before the 2 s buffer ended").toBe("file");
  });

  it("B49 a buffer with no audible sample plays whole", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    const line = must(voiceSources(audio, bus.voice)[0], "the line");
    expect(line.endTime() - must(line.startTime, "start")).toBeCloseTo(1, 6);
  });
});

describe("B49 audibleSpan reads a buffer's samples once", () => {
  const RATE = 100;
  type Fake = { buffer: AudioBuffer; read: Mock<() => Float64Array> };

  function fake(loud: readonly number[], level = 0.25, duration = 1): Fake {
    const samples = new Float64Array(RATE);
    for (const i of loud) samples[i] = level;
    const read = vi.fn(() => samples);
    return { buffer: { sampleRate: RATE, duration, getChannelData: read } as unknown as AudioBuffer, read };
  }

  it("B49 a sample exactly at VOICE_TRIM_THRESHOLD is silence, so the buffer plays whole", () => {
    expect(audibleSpan(fake([40, 59], VOICE_TRIM_THRESHOLD).buffer)).toEqual({ offsetS: 0, lengthS: 1 });
  });

  it("B49 the span runs from the first loud sample less the lead to the last plus the tail", () => {
    const offset = 40 / RATE - VOICE_TRIM_LEAD_S;
    expect(audibleSpan(fake([40, 59]).buffer)).toEqual({ offsetS: offset, lengthS: 60 / RATE + VOICE_TRIM_TAIL_S - offset });
  });

  it("B49 sound at the first sample starts the span at 0, and one loud sample is enough", () => {
    expect(audibleSpan(fake([0, 50]).buffer)).toEqual({ offsetS: 0, lengthS: 51 / RATE + VOICE_TRIM_TAIL_S });
    expect(audibleSpan(fake([0]).buffer)).toEqual({ offsetS: 0, lengthS: 1 / RATE + VOICE_TRIM_TAIL_S });
  });

  it("B49 the tail stops at the buffer's end", () => {
    const offset = 99 / RATE - VOICE_TRIM_LEAD_S;
    expect(audibleSpan(fake([99]).buffer)).toEqual({ offsetS: offset, lengthS: 1 - offset });
  });

  it("B49 a span that would end where it starts plays the buffer whole", () => {
    const offset = 50 / RATE - VOICE_TRIM_LEAD_S;
    expect(audibleSpan(fake([50], 0.25, offset).buffer)).toEqual({ offsetS: 0, lengthS: offset });
  });

  it("B49 a buffer whose samples cannot be read plays whole", () => {
    const { buffer, read } = fake([50]);
    read.mockImplementation(() => {
      throw new Error("IndexSizeError");
    });
    expect(audibleSpan(buffer)).toEqual({ offsetS: 0, lengthS: 1 });
  });

  it("B49 a buffer's span is worked out once and kept", () => {
    const { buffer, read } = fake([40, 59]);
    const first = audibleSpan(buffer);
    expect(audibleSpan(buffer)).toBe(first);
    expect(read).toHaveBeenCalledTimes(1);
  });
});

// B50: mute and voice lines off stop the line that is speaking
describe("B50 muting stops voice at once", () => {
  it("B50 muting cancels a spoken fallback line and drops every waiting line", async () => {
    const r = rig();
    unlocked(r);

    expect(r.engine.playVoice("core-005", "cast", 0)).toBe(true);
    await elapse(r, 10);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    writeAudioSettings({ muted: true });

    expect(r.speech.cancel).toHaveBeenCalled();
    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["speech", "dropped"]);
    writeAudioSettings({ muted: false });
    expect(r.engine.playVoice("core-008", "play", 0), "the channel is free").toBe(true);
    await settle();
    expect(lastVoice(r)?.outcome).toBe("file");
  });

  it("B50 turning voice lines off stops a playing file line and silences the voice bus", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    const line = must(voiceSources(audio, bus.voice)[0], "the line");
    writeAudioSettings({ voiceOn: false });

    expect(line.stopTime).not.toBeNull();
    expect(bus.voice.param("gain").targets().at(-1)?.value).toBe(0);
    writeAudioSettings({ voiceOn: true });
    expect(bus.voice.param("gain").targets().at(-1)?.value).toBeCloseTo(LEVELS.voice, 6);
  });
});

describe("B51 caches and prefetch", () => {
  it("B51 a rejected voice fetch is not kept: the next play fetches again and voices the file", async () => {
    const r = rig();
    unlocked(r);
    r.fetch.mode = "reject";

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await elapse(r, 10);
    expect(lastVoice(r)?.outcome).toBe("speech");
    expect(r.fetch.urls()).toEqual([url("core-004-play")]);

    r.fetch.mode = "resolve";
    r.speech.spoken.at(-1)?.onEnd();
    await settle();
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await elapse(r, 10);

    expect(r.fetch.urls()).toEqual([url("core-004-play"), url("core-004-play")]);
    expect(lastVoice(r)?.outcome).toBe("file");

    r.engine.preloadVoices(["core-004-play"]);
    await settle();
    expect(r.fetch.urls(), "the success is kept").toHaveLength(2);
  });

  it("B51 a failed prefetch is retried when the line is played, and prefetch never rejects", async () => {
    const r = rig({ engine: { manifest: PRELOAD_MANIFEST } });
    unlocked(r);
    r.fetch.mode = "reject";

    r.engine.preloadVoices(["core-004-play"]);
    await elapse(r, VOICE_PREFETCH_DELAY_MS + 1_000);
    const all = openers(PRELOAD_MANIFEST);
    expect(r.fetch.urls(), "each line tried once in the pass, no retry loop").toHaveLength(all.length + 1);
    const before = r.fetch.urls().filter((u) => u === url("core-004-play")).length;

    r.fetch.mode = "resolve";
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await elapse(r, 10);

    expect(r.fetch.urls().filter((u) => u === url("core-004-play"))).toHaveLength(before + 1);
    expect(lastVoice(r)?.outcome).toBe("file");
  });

  it("B51 at most VOICE_DECODED_MAX lines stay decoded; an evicted one decodes again from its bytes, with no second fetch", async () => {
    const r = rig({ engine: { manifest: MANY_MANIFEST } });
    const audio = unlocked(r);

    for (let i = 0; i < MANY_KEYS.length; i += VOICE_PRELOAD_MAX) r.engine.preloadVoices(MANY_KEYS.slice(i, i + VOICE_PRELOAD_MAX));
    await settle();
    expect(audio.decodeCalls).toHaveLength(MANY_KEYS.length);

    const evicted = must(MANY_KEYS[0], "the oldest key");
    const [defId] = [evicted.slice(0, -"-play".length)];
    expect(r.engine.playVoice(defId, "play", 0)).toBe(true);
    await settle();

    expect(audio.decodeCalls, "decoded again").toHaveLength(MANY_KEYS.length + 1);
    expect(r.fetch.urls().filter((u) => u === url(evicted)), "fetched once").toHaveLength(1);
    expect(lastVoice(r)?.outcome).toBe("file");

    const recent = must(MANY_KEYS.at(-1), "the newest key");
    expect(r.engine.playVoice(recent.slice(0, -"-play".length), "play", 0, VOICE_PRIORITY.react)).toBe(true);
    await settle();
    expect(audio.decodeCalls, "a recent key is still decoded").toHaveLength(MANY_KEYS.length + 1);
  });

  it("B51 VOICE_PREFETCH_DELAY_MS after the first preload on a running context, every unseen card's play and cast line is fetched once, a few at a time", async () => {
    const r = rig({ engine: { manifest: PRELOAD_MANIFEST } });
    unlocked(r);
    r.fetch.mode = "hang";

    r.engine.preloadVoices(["core-004-play"]);
    await settle();
    expect(r.fetch.urls()).toEqual([url("core-004-play")]);

    await elapse(r, VOICE_PREFETCH_DELAY_MS);
    expect(r.fetch.urls(), "a few at a time").toHaveLength(1 + VOICE_PREFETCH_CONCURRENCY);
    for (let i = 0; i < 40; i += 1) {
      r.fetch.release();
      await settle();
    }

    const all = openers(PRELOAD_MANIFEST);
    expect(new Set(r.fetch.urls())).toEqual(new Set(all));
    expect(r.fetch.urls()).toHaveLength(all.length);
  });

  it("B51 a context that is not running prefetches nothing", async () => {
    const r = rig({ factory: fakeContextFactory({ state: "suspended", resumeMode: "stay" }), engine: { manifest: PRELOAD_MANIFEST } });
    unlocked(r);

    r.engine.preloadVoices(["core-004-play"]);
    await elapse(r, VOICE_PREFETCH_DELAY_MS + 1_000);

    expect(r.fetch.urls()).toEqual([url("core-004-play")]);
  });

  it("#4316 no preload asked: tables landing on a running context fetch no voice bytes", async () => {
    const deferred = deferSoundTablesForTests();
    const r = rig({ engine: { lines: undefined, manifest: undefined } });
    const audio = unlocked(r);
    expect(r.engine.state()).toBe("running");

    deferred.resolve({
      cardAudio: LINES,
      voiceManifest: PRELOAD_MANIFEST,
      musicManifest: { version: 1, format: "", files: {} },
      musicCards: {},
    });
    await elapse(r, VOICE_PREFETCH_DELAY_MS + 5_000);

    expect(r.fetch.fetchBytes).not.toHaveBeenCalled();
    expect(audio.violations).toEqual([]);
  });

  it("#4316 a preload asked for before the tables arrive fetches its lines, then the sweep", async () => {
    const deferred = deferSoundTablesForTests();
    const r = rig({ engine: { lines: undefined, manifest: undefined } });
    unlocked(r);
    r.fetch.mode = "hang";

    r.engine.preloadVoices(["core-004-play"]);
    await settle();
    expect(r.fetch.fetchBytes, "held for the tables").not.toHaveBeenCalled();

    deferred.resolve({
      cardAudio: LINES,
      voiceManifest: PRELOAD_MANIFEST,
      musicManifest: { version: 1, format: "", files: {} },
      musicCards: {},
    });
    await settle();
    expect(r.fetch.urls()).toEqual([url("core-004-play")]);

    await elapse(r, VOICE_PREFETCH_DELAY_MS);
    expect(r.fetch.urls(), "a few at a time").toHaveLength(1 + VOICE_PREFETCH_CONCURRENCY);
    for (let i = 0; i < 40; i += 1) {
      r.fetch.release();
      await settle();
    }

    const all = openers(PRELOAD_MANIFEST);
    expect(new Set(r.fetch.urls())).toEqual(new Set(all));
    expect(r.fetch.urls()).toHaveLength(all.length);
  });

  it("B51 preloading a line that is already decoded marks it recently used, so the next eviction takes another", async () => {
    const r = rig({ engine: { manifest: MANY_MANIFEST } });
    const audio = unlocked(r);
    const full = MANY_KEYS.slice(0, VOICE_DECODED_MAX);
    for (let i = 0; i < full.length; i += VOICE_PRELOAD_MAX) r.engine.preloadVoices(full.slice(i, i + VOICE_PRELOAD_MAX));
    await settle();
    expect(audio.decodeCalls).toHaveLength(VOICE_DECODED_MAX);

    const oldest = must(full[0], "the oldest key");
    r.engine.preloadVoices([oldest]);
    r.engine.preloadVoices([must(MANY_KEYS[VOICE_DECODED_MAX], "one key more than the cache holds")]);
    await settle();
    expect(audio.decodeCalls, "only the new key decoded").toHaveLength(VOICE_DECODED_MAX + 1);

    expect(r.engine.playVoice(oldest.slice(0, -"-play".length), "play", 0)).toBe(true);
    await settle();
    expect(audio.decodeCalls, "the touched key stayed decoded").toHaveLength(VOICE_DECODED_MAX + 1);
    expect(lastVoice(r)?.outcome).toBe("file");
  });
});

describe("#7680 a stalled voice download times out instead of hanging the page", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  /** The default `fetchBytes` (global `fetch` through `fetchAudioBytes`), answering nothing. */
  function hungDefaultFetch(): { fetch: ReturnType<typeof vi.fn>; signals: AbortSignal[] } {
    const signals: AbortSignal[] = [];
    const fetch = vi.fn((_input: string | URL, init?: RequestInit) => {
      if (init?.signal != null) signals.push(init.signal);
      return new Promise<Response>(() => {});
    });
    vi.stubGlobal("fetch", fetch);
    return { fetch, signals };
  }

  it("a stalled line is dropped late, aborts at the timeout, and is fetched again on the next play", async () => {
    const r = rig({ engine: { fetchBytes: undefined } });
    unlocked(r);
    const { fetch, signals } = hungDefaultFetch();

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(fetch).toHaveBeenCalledTimes(1);
    await elapse(r, VOICE_LATE_MS + 10);
    expect(lastVoice(r)?.outcome).toBe("late");

    await elapse(r, AUDIO_FETCH_TIMEOUT_MS);
    expect(signals[0]?.aborted).toBe(true);

    // The timed-out bytes were dropped, so the next play fetches again.
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it("R9520000 a prefetch that stalls mid-body frees its slot", async () => {
    const r = rig({ engine: { manifest: PRELOAD_MANIFEST, fetchBytes: undefined } });
    unlocked(r);
    // Headers and one chunk, then nothing.
    const fetch = vi.fn(async () =>
      Promise.resolve(
        new Response(
          new ReadableStream<Uint8Array>({
            start(controller) {
              controller.enqueue(new Uint8Array(4));
            },
          }),
          { status: 200 },
        ),
      ),
    );
    vi.stubGlobal("fetch", fetch);

    r.engine.preloadVoices(["core-004-play"]);
    await settle();
    await elapse(r, VOICE_PREFETCH_DELAY_MS);
    expect(fetch).toHaveBeenCalledTimes(1 + VOICE_PREFETCH_CONCURRENCY);
    await elapse(r, AUDIO_FETCH_TIMEOUT_MS);
    expect(fetch.mock.calls.length).toBeGreaterThan(1 + VOICE_PREFETCH_CONCURRENCY);
  });

  it("two hung prefetches free their slots at the timeout, and every swept line is still tried once", async () => {
    const r = rig({ engine: { manifest: PRELOAD_MANIFEST, fetchBytes: undefined } });
    unlocked(r);
    const { fetch } = hungDefaultFetch();

    r.engine.preloadVoices(["core-004-play"]);
    await settle();
    expect(fetch).toHaveBeenCalledTimes(1);

    await elapse(r, VOICE_PREFETCH_DELAY_MS);
    expect(fetch).toHaveBeenCalledTimes(1 + VOICE_PREFETCH_CONCURRENCY);

    for (let i = 0; i < 20; i += 1) {
      await elapse(r, AUDIO_FETCH_TIMEOUT_MS);
    }
    const all = openers(PRELOAD_MANIFEST);
    expect(fetch).toHaveBeenCalledTimes(all.length);
    expect(new Set(fetch.mock.calls.map((call) => call[0]))).toEqual(new Set(all));

    // A line the timed-out pass tried is fetched again when it is played.
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(fetch.mock.calls.filter((call) => call[0] === url("core-004-play"))).toHaveLength(2);
  });
});

describe("R4316000 no voice bulk prefetch while the browser asks to save data", () => {
  it("R4316000 while the save-data port holds, preloadVoices fetches only its own keys and nothing else follows", async () => {
    const saving = rig({ engine: { manifest: PRELOAD_MANIFEST, saveData: () => true } });
    unlocked(saving);
    saving.engine.preloadVoices(["core-004-play"]);
    await elapse(saving, VOICE_PREFETCH_DELAY_MS + 5_000);
    expect(saving.fetch.urls()).toEqual([url("core-004-play")]);

    const full = rig({ engine: { manifest: PRELOAD_MANIFEST, saveData: () => false } });
    unlocked(full);
    full.fetch.mode = "hang";
    full.engine.preloadVoices(["core-004-play"]);
    await settle();
    await elapse(full, VOICE_PREFETCH_DELAY_MS);
    expect(full.fetch.urls(), "a few at a time").toHaveLength(1 + VOICE_PREFETCH_CONCURRENCY);
  });
});

// B58: no background voice work while the board animates
describe("B58 background voice work waits while the engine is busy", () => {
  /** Resolves every hanging request, over and over, until nothing new is asked for. */
  async function drainFetches(r: Rig): Promise<void> {
    for (let i = 0; i < 60; i += 1) {
      r.fetch.release();
      await settle();
    }
  }

  it("B58 while busy the prefetch starts no request; when busy clears it resumes, a few at a time, and fetches each line once", async () => {
    const r = rig({ engine: { manifest: PRELOAD_MANIFEST } });
    unlocked(r);
    r.fetch.mode = "hang";
    r.engine.preloadVoices(["core-004-play"]);
    await settle();

    r.engine.setBusy(true);
    await elapse(r, VOICE_PREFETCH_DELAY_MS + 5_000);
    expect(r.fetch.urls(), "the prefetch came due mid-burst and waited").toEqual([url("core-004-play")]);

    r.engine.setBusy(false);
    await settle();
    expect(r.fetch.urls()).toHaveLength(1 + VOICE_PREFETCH_CONCURRENCY);

    // Requests already in flight when a burst starts finish, but start nothing after them.
    r.engine.setBusy(true);
    await drainFetches(r);
    expect(r.fetch.urls(), "nothing new while busy").toHaveLength(1 + VOICE_PREFETCH_CONCURRENCY);

    r.engine.setBusy(false);
    await settle();
    expect(r.fetch.urls()).toHaveLength(1 + 2 * VOICE_PREFETCH_CONCURRENCY);
    await drainFetches(r);
    const all = openers(PRELOAD_MANIFEST);
    expect(new Set(r.fetch.urls())).toEqual(new Set(all));
    expect(r.fetch.urls(), "each line once").toHaveLength(all.length);
  });

  it("B58 a preload asked for while busy is held, and only the newest one runs when busy clears", async () => {
    const r = rig({ engine: { manifest: PRELOAD_MANIFEST } });
    unlocked(r);

    r.engine.setBusy(true);
    r.engine.preloadVoices(["core-200-play"]);
    r.engine.preloadVoices(["core-201-play", "core-202-play"]);
    await settle();
    expect(r.fetch.fetchBytes).not.toHaveBeenCalled();

    r.engine.setBusy(false);
    await settle();
    expect(r.fetch.urls()).toEqual([url("core-201-play"), url("core-202-play")]);
    expect(r.factory.last().decodeCalls).toHaveLength(2);

    r.engine.setBusy(true);
    r.engine.setBusy(false);
    await settle();
    expect(r.fetch.urls(), "a held preload runs once").toHaveLength(2);
  });

  it("B58 a line asked to play while busy is fetched at once and heard", async () => {
    const r = rig();
    unlocked(r);
    r.engine.setBusy(true);

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    expect(r.fetch.urls()).toEqual([url("core-004-play")]);
    await settle();

    expect(lastVoice(r)?.outcome).toBe("file");
  });

  it("B58 muted, or with voice lines off, nothing is preloaded or prefetched; voice lines back on resume the prefetch", async () => {
    const r = rig({ engine: { manifest: PRELOAD_MANIFEST } });
    unlocked(r);
    r.fetch.mode = "hang";
    r.engine.preloadVoices(["core-004-play"]);
    await settle();

    writeAudioSettings({ voiceOn: false });
    r.engine.preloadVoices(["core-200-play"]);
    await elapse(r, VOICE_PREFETCH_DELAY_MS + 1_000);
    expect(r.fetch.urls(), "voice lines off").toEqual([url("core-004-play")]);

    writeAudioSettings({ voiceOn: true });
    await settle();
    expect(r.fetch.urls()).toHaveLength(1 + VOICE_PREFETCH_CONCURRENCY);

    writeAudioSettings({ muted: true });
    r.engine.preloadVoices(["core-229-play"]);
    await drainFetches(r);
    expect(r.fetch.urls(), "muted").toHaveLength(1 + VOICE_PREFETCH_CONCURRENCY);
    expect(r.fetch.urls()).not.toContain(url("core-229-play"));

    writeAudioSettings({ muted: false });
    await settle();
    expect(r.fetch.urls()).toHaveLength(1 + 2 * VOICE_PREFETCH_CONCURRENCY);
  });

  it("R5284000 voice at 0 makes no prefetch request; raising it resumes the prefetch", async () => {
    const r = rig({ engine: { manifest: PRELOAD_MANIFEST } });
    unlocked(r);
    r.fetch.mode = "hang";
    r.engine.preloadVoices(["core-004-play"]);
    await settle();

    writeAudioSettings({ voice: 0 });
    r.engine.preloadVoices(["core-200-play"]);
    await elapse(r, VOICE_PREFETCH_DELAY_MS + 1_000);
    expect(r.fetch.urls(), "voice at 0").toEqual([url("core-004-play")]);

    writeAudioSettings({ voice: 0.7 });
    await settle();
    expect(r.fetch.urls()).toHaveLength(1 + VOICE_PREFETCH_CONCURRENCY);
  });

  it("B58 a preload held for the tables outlasts a burst that begins while Voice lines are off", async () => {
    const deferred = deferSoundTablesForTests();
    const r = rig({ engine: { lines: undefined, manifest: undefined } });
    unlocked(r);
    r.engine.preloadVoices(["core-004-play"]);
    await settle();

    writeAudioSettings({ voiceOn: false });
    r.engine.setBusy(true);
    writeAudioSettings({ voiceOn: true });
    r.engine.setBusy(false);
    deferred.resolve({
      cardAudio: LINES,
      voiceManifest: MANIFEST,
      musicManifest: { version: 1, format: "", files: {} },
      musicCards: {},
    });
    await settle();
    expect(r.fetch.urls()).toEqual([url("core-004-play")]);
  });
});

// R9521000: the sweep fetches the shown cards' lines, then the openers of unseen ones up to a limit
describe("R9521000 the background sweep fetches what the game may need, not the whole library", () => {
  const SHIPPED = SOUND_TABLES.voiceManifest;
  const SHIPPED_LINES = SOUND_TABLES.cardAudio;
  const shipped = { lines: SHIPPED_LINES, manifest: SHIPPED };

  const keyOf = (requested: string): string => must(/audio\/voice\/(.+)\.m4a/.exec(requested)?.[1], requested);
  const bytesOf = (key: string): number => must(SHIPPED.files[key], key).bytes;
  /** Every line a shown card may speak that has a recording. */
  const linesOf = (defId: string): string[] => cardVoiceKeys(SHIPPED_LINES, defId).filter((key) => Object.hasOwn(SHIPPED.files, key));

  /** Starts the sweep (a running preload of nothing schedules it) and lets its delay pass. */
  async function sweep(r: Rig): Promise<void> {
    r.engine.preloadVoices([]);
    await elapse(r, VOICE_PREFETCH_DELAY_MS);
  }

  /** Lets every resolving fetch and the next one it starts run, until nothing new is asked for. */
  async function drain(r: Rig): Promise<void> {
    let last = -1;
    while (r.fetch.urls().length !== last) {
      last = r.fetch.urls().length;
      await settle(200);
    }
  }

  /** Releases the requests in flight, `rounds` times over: each frees slots for the next ones. */
  async function release(r: Rig, rounds: number): Promise<void> {
    for (let i = 0; i < rounds; i += 1) {
      r.fetch.release();
      await settle();
    }
  }

  const requested = (r: Rig): string[] => r.fetch.urls().map(keyOf);

  /** core-001 and classic-001 (two casts, a pool) and stinkyscapeplusplus-003 (activate, a pool, and hurt). */
  const SHOWN = ["core-001", "classic-001", "stinkyscapeplusplus-003"];

  it("R9521000 with the shipped manifest, the background download stays within VOICE_PREFETCH_MAX_BYTES plus the shown cards' lines", async () => {
    const r = rig({ engine: shipped });
    unlocked(r);
    const later = ["core-002", "meditative-001"];
    r.engine.showCards({ shown: SHOWN, next: ["classic-002"], sets: ["Core"] });
    await sweep(r);
    await drain(r);

    const shownKeys = new Set(SHOWN.flatMap(linesOf));
    const unseen = requested(r).filter((key) => !shownKeys.has(key));
    const unseenBytes = unseen.reduce((sum, key) => sum + bytesOf(key), 0);
    const largest = Math.max(...Object.values(SHIPPED.files).map((file) => file.bytes));
    expect(unseenBytes).toBeLessThanOrEqual(VOICE_PREFETCH_MAX_BYTES);
    expect(unseenBytes, "it fills the allowance").toBeGreaterThan(VOICE_PREFETCH_MAX_BYTES - largest);
    for (const key of shownKeys) expect(requested(r)).toContain(key);

    // A second game on the same page: its cards' lines come, and no new allowance does.
    const before = r.fetch.urls().length;
    r.engine.showCards({ shown: later, next: ["meditative-002"], sets: ["Meditative"] });
    await sweep(r);
    await drain(r);
    const added = requested(r).slice(before);
    expect(added.length).toBeGreaterThan(0);
    expect(new Set(added).size).toBe(added.length);
    for (const key of added) expect(later.flatMap(linesOf), "only the shown cards' lines").toContain(key);
  });

  it("R9521000 every hook line of a shown card is fetched before any unseen card's line, and a card shown mid-sweep goes next", async () => {
    const r = rig({ engine: shipped });
    unlocked(r);
    r.fetch.mode = "hang";
    r.engine.showCards({ shown: SHOWN, next: [], sets: [] });
    await sweep(r);
    const wanted = SHOWN.flatMap(linesOf);
    expect(wanted).toContain("stinkyscapeplusplus-003-activate2");
    expect(wanted).toContain("stinkyscapeplusplus-003-hurt");
    await release(r, wanted.length);
    expect(requested(r).slice(0, wanted.length)).toEqual(wanted);
    expect(requested(r).length, "the unseen openers follow").toBeGreaterThan(wanted.length);
    for (const key of requested(r).slice(wanted.length)) expect(key).toMatch(/-(?:play|cast)\d*$/);

    const before = r.fetch.urls().length;
    r.engine.showCards({ shown: ["core-002"], next: [], sets: [] });
    await release(r, linesOf("core-002").length);
    expect(requested(r).slice(before, before + linesOf("core-002").length)).toEqual(linesOf("core-002"));
  });

  /** A manifest of real ids, small enough that the limit never bites; its deaths and attacks are never swept. */
  const UNSEEN_MANIFEST: VoiceManifest = {
    ...MANIFEST,
    files: Object.fromEntries(
      [
        "core-001-play",
        "core-001-death",
        "classic-001-cast",
        "classic-001-cast2",
        "classic-002-attack",
        "classic-002-play",
        "meditative-001-activate",
        "meditative-001-cast",
        "meditative-002-play",
      ].map((key) => [key, FILE]),
    ),
  };

  it("R9521000 unseen cards bring only play and cast lines: the library first, then the game's sets, then the rest", async () => {
    const r = rig({ engine: { manifest: UNSEEN_MANIFEST } });
    unlocked(r);
    r.engine.showCards({ shown: [], next: ["classic-002"], sets: ["Meditative"] });
    await sweep(r);
    await drain(r);

    expect(requested(r)).toEqual([
      "classic-002-play",
      "meditative-001-cast",
      "meditative-002-play",
      "core-001-play",
      "classic-001-cast",
      "classic-001-cast2",
    ]);
  });

  it("R9967003 while a mode says no unseen card may come, only the shown cards' lines are fetched", async () => {
    const r = rig({ engine: { ...shipped, manifest: UNSEEN_MANIFEST } });
    unlocked(r);
    r.engine.showCards({ shown: ["core-001"], next: [], sets: ["Meditative"], unseen: false });
    await sweep(r);
    await drain(r);
    expect(requested(r)).toEqual(linesOf("core-001").filter((key) => Object.hasOwn(UNSEEN_MANIFEST.files, key)));

    r.engine.showCards({ shown: [], next: [], sets: [] });
    await sweep(r);
    await drain(r);
    expect(requested(r)).toContain("meditative-001-cast");
  });

  it("R9521000 an unseen card's line is not held: playing it asks fetchBytes again and voices the file", async () => {
    const r = rig({ engine: { manifest: PRELOAD_MANIFEST } });
    unlocked(r);
    await sweep(r);
    await drain(r);
    expect(r.fetch.urls().filter((u) => u === url("core-008-play"))).toHaveLength(1);

    expect(r.engine.playVoice("core-008", "play", 0)).toBe(true);
    await settle();

    expect(r.fetch.urls().filter((u) => u === url("core-008-play"))).toHaveLength(2);
    expect(lastVoice(r)?.outcome).toBe("file");
  });

  it("R9521000 a line played while its unseen fetch is in flight shares the request, and its bytes are kept", async () => {
    const r = rig({ engine: { manifest: MANY_MANIFEST } });
    unlocked(r);
    r.fetch.mode = "hang";
    await sweep(r);
    expect(r.fetch.urls()).toContain(url("core-004-play"));

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(r.fetch.urls().filter((u) => u === url("core-004-play")), "one request").toHaveLength(1);
    r.fetch.release(url("core-004-play"));
    await settle();
    expect(lastVoice(r)?.outcome).toBe("file");

    // Evict its decoded buffer: it decodes again from the bytes, with no second request.
    r.fetch.mode = "resolve";
    for (let i = 0; i < MANY_KEYS.length; i += VOICE_PRELOAD_MAX) r.engine.preloadVoices(MANY_KEYS.slice(i, i + VOICE_PRELOAD_MAX));
    await elapse(r, 5_000);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(r.fetch.urls().filter((u) => u === url("core-004-play"))).toHaveLength(1);
  });

  it("R9521000 cards shown while locked, muted or busy are fetched once the sweep may run", async () => {
    const deferred = deferSoundTablesForTests();
    const r = rig({ engine: { lines: undefined, manifest: undefined } });
    r.engine.showCards({ shown: ["core-001"], next: [], sets: [] });
    unlocked(r);
    writeAudioSettings({ muted: true });
    r.engine.showCards({ shown: ["classic-001"], next: [], sets: [] });
    writeAudioSettings({ muted: false });
    r.engine.setBusy(true);
    r.engine.showCards({ shown: ["core-002"], next: [], sets: [] });
    r.engine.preloadVoices([]);
    deferred.resolve({
      cardAudio: SHIPPED_LINES,
      voiceManifest: SHIPPED,
      musicManifest: { version: 1, format: "", files: {} },
      musicCards: {},
    });
    await elapse(r, VOICE_PREFETCH_DELAY_MS + 1_000);
    expect(r.fetch.urls(), "nothing while busy").toEqual([]);

    r.engine.setBusy(false);
    await settle();
    await elapse(r, VOICE_PREFETCH_DELAY_MS);
    await drain(r);

    const wanted = ["core-001", "classic-001", "core-002"].flatMap(linesOf);
    expect(requested(r).slice(0, wanted.length)).toEqual(wanted);
  });

  it("R9521000 under save-data showCards fetches nothing", async () => {
    const r = rig({ engine: { ...shipped, saveData: () => true } });
    unlocked(r);
    r.engine.showCards({ shown: SHOWN, next: ["classic-002"], sets: ["Core"] });
    await sweep(r);
    r.engine.showCards({ shown: ["core-002"], next: [], sets: [] });
    await drain(r);

    expect(r.fetch.fetchBytes).not.toHaveBeenCalled();
  });

  it("R9521000 a failed line is tried once, not again on every view", async () => {
    const r = rig({ engine: shipped });
    unlocked(r);
    r.fetch.mode = "reject";
    const view = { shown: ["core-001"], next: ["classic-002"], sets: ["Core" as const] };
    r.engine.showCards(view);
    await sweep(r);
    await drain(r);
    const asked = r.fetch.urls();
    expect(new Set(asked).size).toBe(asked.length);

    r.engine.showCards(view);
    r.engine.showCards(view);
    await drain(r);

    expect(r.fetch.urls()).toEqual(asked);
  });
});

// R5284000: a voice line or effect nobody can hear
describe("R5284000 a voice line nobody can hear holds no channel and ducks nothing", () => {
  /** Both a file line and a speech line, asked for at the level `write` sets. */
  async function silent(write: { voice?: number; master?: number }): Promise<void> {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    writeAudioSettings({ duckMusic: true, ...write });
    const music = audio.nodeOf(must(r.engine.musicOutput(), "the music bus").input);
    const duck = must(music.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain"), "the duck");
    const heard = vi.fn();
    r.engine.subscribeSpeaking(heard);

    expect(r.engine.playVoice("core-004", "play", 0), "file line").toBe(false);
    expect(r.engine.playVoice("core-005", "cast", 0), "speech line").toBe(false);
    await elapse(r, 10);
    expect(r.engine.speaking()).toBe(false);
    expect(heard).not.toHaveBeenCalled();
    expect(r.speech.spoken).toEqual([]);
    expect(voiceEntries(r)).toEqual([]);
    expect(bus.sfxDuck.param("gain").targets(), "the effects duck stays at 1").toEqual([]);
    expect(duck.param("gain").targets(), "the music duck stays at 1").toEqual([]);
  }

  it("R5284000 voice at 0 with Voice lines on: playVoice is false, speaking stays false, no duck and no speech", async () => {
    await silent({ voice: 0 });
  });

  it("R5284000 master at 0 holds the same", async () => {
    await silent({ master: 0 });
  });

  it("R5284000 dropping voice to 0 stops a playing file line and a speech line and frees the channel", async () => {
    const r = rig();
    unlocked(r);
    const heard = vi.fn();
    r.engine.subscribeSpeaking(heard);

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(r.engine.speaking()).toBe(true);
    heard.mockClear();
    writeAudioSettings({ voice: 0 });
    expect(r.engine.speaking(), "file line").toBe(false);
    expect(heard).toHaveBeenCalledTimes(1);

    writeAudioSettings({ voice: 0.7 });
    expect(r.engine.playVoice("core-005", "cast", 0)).toBe(true);
    await elapse(r, 10);
    expect(r.engine.speaking()).toBe(true);
    writeAudioSettings({ voice: 0 });
    expect(r.speech.cancel).toHaveBeenCalled();
    expect(r.engine.speaking(), "speech line").toBe(false);
  });
});

/* Integration: `speaking`, behind `data-speaking` (SPEC §9.9: practice holds the AI's next step while a line plays) */

describe("speaking: a line holds the voice channel from its request until it ends", () => {
  it("is false before any line, true from the request of a file line (loading included), false once it has played", async () => {
    const r = rig();
    unlocked(r);
    const heard = vi.fn();
    r.engine.subscribeSpeaking(heard);
    expect(r.engine.speaking()).toBe(false);

    r.fetch.mode = "hang";
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    expect(r.engine.speaking(), "loading its file already holds the channel").toBe(true);
    expect(heard).toHaveBeenCalledTimes(1);

    r.fetch.release();
    await settle();
    expect(lastVoice(r)?.outcome).toBe("file");
    expect(r.engine.speaking()).toBe(true);

    await elapse(r, 1_050);
    expect(r.engine.speaking(), "the 1 s line has played").toBe(false);
    expect(heard).toHaveBeenCalledTimes(2);
  });

  it("stays true across a queued line taking over, and across a cut-in, with no flicker", async () => {
    const r = rig();
    unlocked(r);
    const heard = vi.fn();
    r.engine.subscribeSpeaking(heard);

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(r.engine.playVoice("core-008", "play", 0)).toBe(true);
    expect(r.engine.playVoice("core-004", "death", 0, VOICE_PRIORITY.react), "cuts in").toBe(true);
    await settle();
    expect(r.engine.speaking()).toBe(true);
    expect(heard, "one change: free to held").toHaveBeenCalledTimes(1);

    await elapse(r, 1_050);
    await elapse(r, 1_050);
    await elapse(r, 1_050);
    expect(r.engine.speaking()).toBe(false);
    expect(heard, "and one back, once nothing is left to say").toHaveBeenCalledTimes(2);
  });

  it("a spoken fallback line holds it until the speech ends; muting frees it at once", async () => {
    const r = rig();
    unlocked(r);
    expect(r.engine.playVoice("core-005", "cast", 0)).toBe(true);
    await elapse(r, 10);
    expect(r.engine.speaking()).toBe(true);
    must(r.speech.spoken[0], "the spoken line").onEnd();
    await settle();
    expect(r.engine.speaking()).toBe(false);

    expect(r.engine.playVoice("core-005", "cast", 0)).toBe(true);
    await elapse(r, 10);
    const heard = vi.fn();
    r.engine.subscribeSpeaking(heard);
    writeAudioSettings({ muted: true });
    expect(r.engine.speaking()).toBe(false);
    expect(heard).toHaveBeenCalledTimes(1);
  });

  it("an unsubscribed listener hears nothing more, a throwing one stops no other, and dispose frees the channel", async () => {
    const r = rig();
    unlocked(r);
    const gone = vi.fn();
    const stop = r.engine.subscribeSpeaking(gone);
    const angry = vi.fn(() => {
      throw new Error("a subscriber that throws");
    });
    const calm = vi.fn();
    r.engine.subscribeSpeaking(angry);
    r.engine.subscribeSpeaking(calm);
    stop();

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    expect(gone).not.toHaveBeenCalled();
    expect(angry).toHaveBeenCalledTimes(1);
    expect(calm).toHaveBeenCalledTimes(1);

    r.engine.dispose();
    expect(r.engine.speaking()).toBe(false);
  });
});

// R655: card effects and the pick-up
describe("R655 a card's effect and a Unit picked up to attack", () => {
  /** #66: effects on play and attack, both on death; #4: both on attack; #8: no attack. */
  const FX_LINES: CardAudioTable = {
    voices: LINES.voices,
    effects: {
      thud: { sfx: "impact", pitch: 0.5, gain: 0.5, params: { amount: 8 } },
      rumble: { sfx: "death", pitch: 2, gain: 1 },
    },
    cards: {
      ...LINES.cards,
      "core-066": {
        kind: "unit",
        play: { effect: "thud" },
        attack: { effect: "rumble" },
        death: { voice: "hustler", text: "Just gravel now.", effect: "thud" },
      },
      "core-004": {
        kind: "unit",
        play: { voice: "hustler", text: "Double or nothing, baby!" },
        attack: { voice: "hustler", text: "All in!", effect: "rumble" },
        death: { voice: "hustler", text: "House always wins." },
      },
    },
    emotes: {},
  };
  const FX_MANIFEST: VoiceManifest = { ...MANIFEST, files: { ...MANIFEST.files, "core-004-attack": FILE } };

  function fxRig(engine: Partial<AudioEngineOptions> = {}): Rig {
    return rig({ engine: { lines: FX_LINES, manifest: FX_MANIFEST, random: () => 0.5, ...engine } });
  }

  type EffectCue = Extract<PlayedCue, { kind: "effect" }>;
  const effectEntries = (r: Rig): EffectCue[] => r.engine.log().filter((c): c is EffectCue => c.kind === "effect");
  /** The per-cue gain nodes made since `from` that feed the sfx bus directly. */
  const cueGains = (audio: FakeAudio, sfxBus: FakeNode, from: number): FakeNode[] =>
    audio.nodes.slice(from).filter((n) => n.kind === "gain" && n.connections.includes(sfxBus));
  const cents = (pitch: number): number => 1200 * Math.log2(pitch);

  it("R655 an effect plays its recipe on the sfx bus from currentTime + delayMs/1000, logged with its card, hook and name", () => {
    const r = fxRig();
    const audio = unlocked(r);
    const bus = buses(audio);
    audio.currentTime = 2;
    const before = audio.nodes.length;

    expect(r.engine.playEffect("core-066", "play", 250)).toBe(true);

    expect(r.engine.log().at(-1)).toEqual({ kind: "effect", defId: "core-066", hook: "play", effect: "thud", delayMs: 250, atMs: 10_000 });
    const sources = audio.nodes.slice(before).filter((n) => n.started);
    expect(sources.length, "the recipe started at least one source").toBeGreaterThan(0);
    for (const source of sources) {
      expect(must(source.startTime, "a start time")).toBeGreaterThanOrEqual(2.25 - 1e-9);
      expect(audio.reaches(source, bus.sfx), `${source.kind} is heard through the sfx bus`).toBe(true);
      expect(audio.reaches(source, bus.voice), `${source.kind} stays off the voice bus`).toBe(false);
    }
    expect(audio.violations).toEqual([]);
  });

  it("R655 an effect's gain is its recipe's times its own, and each oscillator and filter is detuned by its pitch", () => {
    const r = fxRig();
    const audio = unlocked(r);
    const bus = buses(audio);
    const before = audio.nodes.length;

    expect(r.engine.playEffect("core-066", "play")).toBe(true);

    const [cue] = cueGains(audio, bus.sfx, before);
    expect(must(cue, "the effect's gain").param("gain").settled()).toBeCloseTo(SFX.impact.gain * 0.5, 9);
    const tuned = audio.nodes.slice(before).filter((n) => n.kind === "oscillator" || n.kind === "biquad");
    expect(tuned.length, "impact builds oscillators and filters").toBeGreaterThan(0);
    // random() 0.5 is no variation: an octave down is -1200 cents exactly.
    for (const node of tuned) expect(node.param("detune").settled(), node.kind).toBeCloseTo(cents(0.5), 6);
    // The plain recipe is never detuned.
    const plain = audio.nodes.length;
    expect(r.engine.playSfx("impact", { amount: 8 })).toBe(true);
    for (const node of audio.nodes.slice(plain).filter((n) => n.kind === "oscillator" || n.kind === "biquad")) {
      expect(node.param("detune").settled()).toBe(0);
    }
    expect(audio.violations).toEqual([]);
  });

  it("R655 each play varies the pitch by at most EFFECT_PITCH_JITTER either way", () => {
    const draws = [0, 0.999_999];
    const r = fxRig({ random: () => draws.shift() ?? 0.5 });
    const audio = unlocked(r);
    const detunes: number[] = [];
    for (const _ of [0, 1]) {
      const before = audio.nodes.length;
      expect(r.engine.playEffect("core-066", "play")).toBe(true);
      const osc = must(audio.nodes.slice(before).find((n) => n.kind === "oscillator"), "an oscillator");
      detunes.push(osc.param("detune").settled());
      tick(r, PICKUP_MIN_GAP_MS);
    }
    expect(detunes[0]).toBeCloseTo(cents(0.5 * (1 - EFFECT_PITCH_JITTER)), 3);
    expect(detunes[1]).toBeCloseTo(cents(0.5 * (1 + EFFECT_PITCH_JITTER)), 3);
  });

  it("R655 an effect plays with voice lines off, and is refused while muted, hidden, for the sentinel or for a hook with none", () => {
    const r = fxRig();
    unlocked(r);
    writeAudioSettings({ voiceOn: false });
    expect(r.engine.playEffect("core-066", "play")).toBe(true);
    tick(r, SFX_RETRIGGER_MS);

    writeAudioSettings({ voiceOn: true, muted: true });
    expect(r.engine.playEffect("core-066", "play")).toBe(false);
    writeAudioSettings({ muted: false });
    r.page.visibility = "hidden";
    expect(r.engine.playEffect("core-066", "play")).toBe(false);
    r.page.visibility = "visible";
    expect(r.engine.playEffect(HIDDEN_DEF_ID, "play")).toBe(false);
    expect(r.engine.playEffect("core-008", "death")).toBe(false);
    expect(r.engine.playEffect("core-999", "play")).toBe(false);

    expect(effectEntries(r)).toHaveLength(1);
  });

  it("R655 an effect's retrigger guard is its own name's, so the plain sound of the same moment does not refuse it", () => {
    const r = fxRig();
    unlocked(r);

    expect(r.engine.playSfx("impact")).toBe(true);
    expect(r.engine.playEffect("core-066", "play")).toBe(true);
    expect(r.engine.playEffect("core-066", "death"), "the same effect again at once").toBe(false);
    tick(r, SFX_RETRIGGER_MS);
    expect(r.engine.playEffect("core-066", "death")).toBe(true);
    expect(r.engine.log().map((c) => c.kind)).toEqual(["sfx", "effect", "effect"]);
  });

  it("R655 an effect ducks the music like a line, whatever its recipe", () => {
    const r = fxRig();
    const audio = unlocked(r);
    writeAudioSettings({ duckMusic: true });
    const music = audio.nodeOf(must(r.engine.musicOutput(), "the music bus").input);
    const duck = must(music.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain"), "the duck");

    // `death` is not in MUSIC_DUCK_SFX: the plain sound leaves the music, the effect dips it.
    expect(r.engine.playSfx("death")).toBe(true);
    expect(duck.param("gain").targets()).toEqual([]);
    expect(r.engine.playEffect("core-066", "attack")).toBe(true);
    expect(duck.param("gain").targets().map((t) => t.value)).toEqual([MUSIC_DUCK_GAIN, 1]);
  });

  it("R2722000 the entrance sting plays beside an intro and no longer ducks the music; a trap's sting still does", () => {
    const r = fxRig();
    const audio = unlocked(r);
    writeAudioSettings({ duckMusic: true });
    const music = audio.nodeOf(must(r.engine.musicOutput(), "the music bus").input);
    const duck = must(music.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain"), "the duck");
    expect(MUSIC_DUCK_SFX).not.toContain("entrance");
    expect(r.engine.playSfx("entrance", { mythic: true })).toBe(true);
    expect(duck.param("gain").targets()).toEqual([]);
    expect(r.engine.playSfx("trapSting")).toBe(true);
    expect(duck.param("gain").targets().map((t) => t.value)).toEqual([MUSIC_DUCK_GAIN, 1]);
  });

  it("R655 a context that is not running logs the effect as suspended and builds nothing", () => {
    const r = rig({
      factory: fakeContextFactory({ state: "suspended", resumeMode: "stay" }),
      engine: { lines: FX_LINES, manifest: FX_MANIFEST },
    });
    const audio = unlocked(r);
    const before = audio.nodes.length;

    expect(r.engine.playEffect("core-066", "play")).toBe(true);
    expect(r.engine.log()).toEqual([{ kind: "effect", defId: "core-066", hook: "play", effect: "thud", delayMs: 0, atMs: 10_000, suspended: true }]);
    expect(audio.nodes.length).toBe(before);
  });

  it("R655 a pick-up plays the attack hook's effect at once and its line CARD_EFFECT_DELAY_MS later, at VOICE_PRIORITY.pickup", async () => {
    const r = fxRig();
    unlocked(r);

    expect(r.engine.playPickup("core-004")).toBe(true);
    await settle();

    expect(effectEntries(r)).toEqual([{ kind: "effect", defId: "core-004", hook: "attack", effect: "rumble", delayMs: 0, atMs: 10_000 }]);
    expect(voiceEntries(r)).toMatchObject([
      { defId: "core-004", line: "attack", delayMs: CARD_EFFECT_DELAY_MS, priority: VOICE_PRIORITY.pickup },
    ]);
    expect(r.fetch.urls()).toContain(url("core-004-attack"));
  });

  it("R655 a pick-up within PICKUP_MIN_GAP_MS of the last plays nothing; a later one fades the last one's effect and cuts its line", async () => {
    const r = fxRig();
    const audio = unlocked(r);
    const bus = buses(audio);
    const before = audio.nodes.length;

    expect(r.engine.playPickup("core-004")).toBe(true);
    const [firstEffect] = cueGains(audio, bus.sfx, before);
    await settle();
    await elapse(r, PICKUP_MIN_GAP_MS - 1);
    const logged = r.engine.log().length;
    expect(r.engine.playPickup("core-004"), "inside the gap").toBe(false);
    expect(r.engine.playPickup("core-066"), "inside the gap, another Unit").toBe(false);
    expect(r.engine.log()).toHaveLength(logged);

    const [line] = voiceSources(audio, bus.voice);
    const firstLine = must(line, "the first pick-up's line is playing");
    expect(firstLine.stopTime).toBeNull();
    await elapse(r, 1);
    expect(r.engine.playPickup("core-004")).toBe(true);
    await settle();

    const faded = must(firstEffect, "the first pick-up's effect").param("gain").targets();
    expect(faded.map((t) => t.value), "the first effect fades to silence").toEqual([0]);
    expect(firstLine.stopTime, "the first line is cut").not.toBeNull();
    expect(voiceEntries(r).map((e) => `${e.line}!${String(e.priority)}`)).toEqual([
      `attack!${String(VOICE_PRIORITY.pickup)}`,
      `attack!${String(VOICE_PRIORITY.pickup)}`,
    ]);
    expect(audio.violations).toEqual([]);
  });

  it("R655 a pick-up's line cuts in on any line, a death line included", async () => {
    const r = fxRig();
    const audio = unlocked(r);
    const bus = buses(audio);

    expect(r.engine.playVoice("core-008", "death", 0, VOICE_PRIORITY.react)).toBe(true);
    await settle();
    await elapse(r, 100);
    const [death] = voiceSources(audio, bus.voice);
    expect(r.engine.playPickup("core-004")).toBe(true);
    await settle();

    expect(must(death, "the death line").stopTime).not.toBeNull();
    expect(lastVoice(r)).toMatchObject({ defId: "core-004", line: "attack" });
  });

  it("R655 a pick-up whose attack hook is only an effect still cuts off the last pick-up's line, and frees the channel", async () => {
    const r = fxRig();
    const audio = unlocked(r);
    const bus = buses(audio);

    expect(r.engine.playPickup("core-004")).toBe(true);
    await settle();
    await elapse(r, PICKUP_MIN_GAP_MS);
    const [line] = voiceSources(audio, bus.voice);
    expect(r.engine.speaking()).toBe(true);

    expect(r.engine.playPickup("core-066")).toBe(true);
    expect(must(line, "the first pick-up's line").stopTime).not.toBeNull();
    expect(r.engine.speaking()).toBe(false);
    expect(effectEntries(r).map((e) => e.defId)).toEqual(["core-004", "core-066"]);
  });

  it("R655 a pick-up of a Unit with no attack hook, of the sentinel, or while muted plays nothing and does not start the gap", () => {
    const r = fxRig();
    unlocked(r);

    expect(r.engine.playPickup("core-008")).toBe(false);
    expect(r.engine.playPickup(HIDDEN_DEF_ID)).toBe(false);
    writeAudioSettings({ muted: true });
    expect(r.engine.playPickup("core-066")).toBe(false);
    writeAudioSettings({ muted: false });
    expect(r.engine.log()).toEqual([]);

    expect(r.engine.playPickup("core-066"), "no refused pick-up held the gap").toBe(true);
  });

  it("R655 with voice lines off a pick-up plays its effect alone", async () => {
    const r = fxRig();
    unlocked(r);
    writeAudioSettings({ voiceOn: false });

    expect(r.engine.playPickup("core-004")).toBe(true);
    await settle();
    expect(r.engine.log().map((c) => c.kind)).toEqual(["effect"]);
  });

  it("R5284000 a pick-up at voice 0 plays its effect and no line", async () => {
    const r = fxRig();
    unlocked(r);
    writeAudioSettings({ voice: 0 });

    expect(r.engine.playPickup("core-004")).toBe(true);
    await settle();
    expect(effectEntries(r)).toHaveLength(1);
    expect(voiceEntries(r)).toEqual([]);
  });

  it("R5284000 effects at 0 leave the music duck at 1 for a card effect, trapSting, victory and defeat; above 0 they duck", () => {
    const r = fxRig();
    const audio = unlocked(r);
    writeAudioSettings({ duckMusic: true, sfx: 0 });
    const music = audio.nodeOf(must(r.engine.musicOutput(), "the music bus").input);
    const duck = must(music.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain"), "the duck");

    expect(r.engine.playEffect("core-066", "attack")).toBe(true);
    expect(duck.param("gain").targets(), "card effect").toEqual([]);
    for (const id of ["trapSting", "victory", "defeat"] as const) {
      tick(r, SFX_RETRIGGER_MS);
      r.engine.playSfx(id);
      expect(duck.param("gain").targets(), id).toEqual([]);
    }

    writeAudioSettings({ sfx: 0.3, master: 0 });
    tick(r, SFX_RETRIGGER_MS);
    r.engine.playSfx("trapSting");
    expect(duck.param("gain").targets(), "master at 0").toEqual([]);

    writeAudioSettings({ master: 0.5 });
    tick(r, SFX_RETRIGGER_MS);
    r.engine.playSfx("trapSting");
    expect(duck.param("gain").targets().map((t) => t.value)).toEqual([MUSIC_DUCK_GAIN, 1]);
  });

  /** #91 with a list of effects on its Whenever, and a pool of attack lines. */
  const SEQ_LINES: CardAudioTable = {
    ...FX_LINES,
    cards: {
      ...FX_LINES.cards,
      "core-091": {
        kind: "unit",
        whenever: { effect: ["thud", "rumble"] },
        attack: { voice: "hustler", lines: ["One.", "Two.", "Three."] },
      },
    },
  };

  it("R5188000 an effect list plays in order, each after the last ends plus EFFECT_SEQUENCE_GAP_MS", () => {
    const r = rig({ engine: { lines: SEQ_LINES, manifest: FX_MANIFEST, random: () => 0.5 } });
    const audio = unlocked(r);
    const bus = buses(audio);
    audio.currentTime = 2;
    const before = audio.nodes.length;

    expect(r.engine.playEffect("core-091", "whenever", 100)).toBe(true);

    const entries = effectEntries(r);
    expect(entries.map((e) => e.effect)).toEqual(["thud", "rumble"]);
    const [first, second] = entries.map((e) => e.delayMs);
    expect(first).toBe(100);
    // The second starts once the first has ended, and the gap after it.
    expect(must(second, "the second's delay") - must(first, "the first's delay")).toBeGreaterThan(EFFECT_SEQUENCE_GAP_MS);
    // Each effect is its own cue on the sfx bus, its sources starting at or after its own moment.
    const cues = cueGains(audio, bus.sfx, before);
    expect(cues).toHaveLength(2);
    const sources = audio.nodes.slice(before).filter((n) => n.started);
    entries.forEach((entry, i) => {
      const own = sources.filter((source) => audio.reaches(source, must(cues[i], "its cue")));
      expect(own.length, `${entry.effect}'s sources`).toBeGreaterThan(0);
      for (const source of own) expect(must(source.startTime, "a start time")).toBeGreaterThanOrEqual(2 + entry.delayMs / 1000 - 1e-9);
    });
    expect(audio.violations).toEqual([]);

    // The list is guarded as one by its first: repeated at once, all is refused.
    expect(r.engine.playEffect("core-091", "whenever")).toBe(false);
    expect(effectEntries(r)).toHaveLength(2);
  });

  it("R5188000 a context that is not running logs each effect of a list as suspended, at its hook's moment", () => {
    const r = rig({
      factory: fakeContextFactory({ state: "suspended", resumeMode: "stay" }),
      engine: { lines: SEQ_LINES, manifest: FX_MANIFEST },
    });
    const audio = unlocked(r);
    const before = audio.nodes.length;
    expect(r.engine.playEffect("core-091", "whenever", 40)).toBe(true);
    expect(r.engine.log()).toEqual([
      { kind: "effect", defId: "core-091", hook: "whenever", effect: "thud", delayMs: 40, atMs: 10_000, suspended: true },
      { kind: "effect", defId: "core-091", hook: "whenever", effect: "rumble", delayMs: 40, atMs: 10_000, suspended: true },
    ]);
    expect(audio.nodes.length).toBe(before);
  });

  it("R5188000 a pick-up speaks one line of an attack pool by the engine's random", async () => {
    const draws = [0.5, 0.9];
    const r = rig({ engine: { lines: SEQ_LINES, manifest: FX_MANIFEST, random: () => draws.shift() ?? 0 } });
    unlocked(r);

    expect(r.engine.playPickup("core-091")).toBe(true);
    await settle();
    await elapse(r, PICKUP_MIN_GAP_MS);
    expect(r.engine.playPickup("core-091")).toBe(true);
    await settle();

    expect(voiceEntries(r).map((e) => `${e.line}!${String(e.priority)}`)).toEqual([
      `attack2!${String(VOICE_PRIORITY.pickup)}`,
      `attack3!${String(VOICE_PRIORITY.pickup)}`,
    ]);
    expect(draws, "one draw per pick-up, none for a pitch it has no effect to vary").toEqual([]);
    // A single line draws nothing: only #4's effect pitch draws.
    let calls = 0;
    const single = rig({
      engine: {
        lines: SEQ_LINES,
        manifest: FX_MANIFEST,
        random: () => {
          calls += 1;
          return 0.5;
        },
      },
    });
    unlocked(single);
    expect(single.engine.playPickup("core-004")).toBe(true);
    await settle();
    expect(voiceEntries(single).map((e) => e.line)).toEqual(["attack"]);
    expect(calls, "the effect's pitch alone").toBe(1);
  });

  /* What an effect asks of its recipe, and when each guard lets go */

  it("R655 an effect's recipe gets its bank entry's params, its own start and its pitch, and its cue is let go after its grace", () => {
    const { renderSfx } = flatRecipes();
    const r = rig({ engine: { lines: SEQ_LINES, manifest: FX_MANIFEST, random: () => 0.5 } });
    const audio = unlocked(r);
    const bus = buses(audio);
    writeAudioSettings({ duckMusic: true });
    audio.currentTime = 3;
    const before = audio.nodes.length;

    expect(r.engine.playEffect("core-091", "whenever", 250)).toBe(true);

    const second = 250 + 500 + EFFECT_SEQUENCE_GAP_MS;
    const cues = cueGains(audio, bus.sfx, before);
    expect(cues).toHaveLength(2);
    expect(effectEntries(r).map((e) => e.delayMs)).toEqual([250, second]);
    expect(renderSfx.mock.calls.map(([sfx, , , , params, pitch]) => [sfx, params, pitch])).toEqual([
      ["impact", { amount: 8 }, 0.5],
      ["death", {}, 2],
    ]);
    renderSfx.mock.calls.forEach(([, context, out, at], i) => {
      expect(context).toBe(audio.context);
      expect(audio.nodeOf(out)).toBe(cues[i]);
      expect(at).toBeCloseTo(3 + must([250, second][i], "its delay") / 1000, 9);
    });
    expect(scheduled(musicDuckOf(r, audio)).slice(0, 3)).toEqual([cancelled(3.25), dipped(3.25), lifted(3.75)]);
    expect(must(scheduled(musicDuckOf(r, audio)).at(-1), "the last lift")).toMatchObject({ value: 1, time: 3 + (second + 500) / 1000 });

    tick(r, 250 + 500 + DISCONNECT_GRACE_MS - 1);
    expect(cues.map((cue) => cue.disconnects)).toEqual([0, 0]);
    tick(r, 1);
    expect(cues.map((cue) => cue.disconnects)).toEqual([1, 0]);
    tick(r, second - 250);
    expect(cues.map((cue) => cue.disconnects)).toEqual([1, 1]);
    expect(audio.violations).toEqual([]);
  });

  it("R655 effects and sounds share SFX_MAX_VOICES, each effect counted until its own end", () => {
    flatRecipes();
    const names = Array.from({ length: SFX_MAX_VOICES }, (_, i) => `effect${String(i)}`);
    const lines: CardAudioTable = {
      ...FX_LINES,
      effects: { ...FX_LINES.effects, ...Object.fromEntries(names.map((name) => [name, { sfx: "impact" as const, pitch: 1, gain: 1 }])) },
      cards: { ...FX_LINES.cards, "core-091": { kind: "unit", whenever: { effect: names } } },
    };
    const r = fxRig({ lines });
    unlocked(r);

    expect(r.engine.playEffect("core-091", "whenever", 1_000)).toBe(true);
    expect(r.engine.playSfx("draw"), "no voice left for a sound").toBe(false);
    expect(r.engine.playEffect("core-066", "play"), "nor for an effect").toBe(false);
    tick(r, 1_499);
    expect(r.engine.playEffect("core-066", "play"), "the first ends at 1500 ms").toBe(false);
    tick(r, 1);
    expect(r.engine.playEffect("core-066", "play")).toBe(true);
    expect(effectEntries(r)).toHaveLength(SFX_MAX_VOICES + 1);
  });

  it("R5633000 a scope that closes leaves alone the sounds and effects that have already ended", () => {
    flatRecipes();
    const r = fxRig();
    const audio = unlocked(r);
    const bus = buses(audio);
    const before = audio.nodes.length;
    const board = r.engine.scope();
    expect(board.playSfx("draw")).toBe(true);
    expect(board.playEffect("core-066", "play")).toBe(true);
    const cues = cueGains(audio, bus.sfx, before);
    expect(cues).toHaveLength(2);

    tick(r, 500 + DISCONNECT_GRACE_MS);
    board.close();
    for (const cue of cues) expect(scheduled(cue)).toEqual([]);
  });

  it("B1 R655 before unlock() an effect and a pick-up are refused and log nothing", () => {
    const r = fxRig();
    expect(r.engine.playEffect("core-066", "play")).toBe(false);
    expect(r.engine.playPickup("core-066")).toBe(false);
    expect(r.engine.log()).toEqual([]);
  });

  it("R655 a hook with no effect is refused on a stopped context too", () => {
    const r = rig({
      factory: fakeContextFactory({ state: "suspended", resumeMode: "stay" }),
      engine: { lines: FX_LINES, manifest: FX_MANIFEST },
    });
    unlocked(r);
    expect(r.engine.playEffect("core-008", "play")).toBe(false);
    expect(r.engine.log()).toEqual([]);
  });

  it("R655 an effect whose recipe throws is refused, and so is a pick-up whose random does", () => {
    const { renderSfx } = flatRecipes();
    renderSfx.mockImplementation(() => {
      throw new Error("the recipe failed");
    });
    const r = rig({
      engine: {
        lines: SEQ_LINES,
        manifest: FX_MANIFEST,
        random: () => {
          throw new Error("no random");
        },
      },
    });
    unlocked(r);
    expect(r.engine.playPickup("core-091"), "its pool draws").toBe(false);
    const r2 = fxRig();
    unlocked(r2);
    expect(r2.engine.playEffect("core-066", "play")).toBe(false);
    expect([...r.engine.log(), ...r2.engine.log()]).toEqual([]);
  });

  it("#4428 an effect asked for after the recipes failed to load is refused, and fetches them again for the next", async () => {
    const deferred = deferSfxForTests();
    const r = fxRig();
    unlocked(r);
    deferred.reject(new Error("offline"));
    await settle();

    expect(r.engine.playEffect("core-066", "play")).toBe(false);
    await vi.dynamicImportSettled();
    await settle();
    expect(r.engine.playEffect("core-066", "play")).toBe(true);
  });

  it("R655 a later pick-up drops what the last one's effect had scheduled and fades it over VOICE_FADE_S", () => {
    flatRecipes();
    const r = fxRig();
    const audio = unlocked(r);
    const bus = buses(audio);
    audio.currentTime = 3;
    const before = audio.nodes.length;
    expect(r.engine.playPickup("core-066")).toBe(true);
    const [first] = cueGains(audio, bus.sfx, before);
    tick(r, 500);
    expect(r.engine.playPickup("core-066")).toBe(true);
    expect(scheduled(must(first, "the first pick-up's effect"))).toEqual([cancelled(3.5), toward(0, 3.5, VOICE_FADE_S / 3)]);
  });

  it("R655 a page's first pick-up plays however early it comes", () => {
    const r = fxRig({ now: () => PICKUP_MIN_GAP_MS / 2 });
    unlocked(r);
    expect(r.engine.playPickup("core-066")).toBe(true);
  });

  it("R655 a pick-up nobody would hear holds no gap: the sentinel with a file, a line alone with Voice lines off", () => {
    const manifest: VoiceManifest = { ...FX_MANIFEST, files: { ...FX_MANIFEST.files, [`${HIDDEN_DEF_ID}-attack`]: FILE } };
    const r = rig({ engine: { lines: SEQ_LINES, manifest, random: () => 0.5 } });
    unlocked(r);
    expect(r.engine.playPickup(HIDDEN_DEF_ID)).toBe(false);
    writeAudioSettings({ voiceOn: false });
    expect(r.engine.playPickup("core-091")).toBe(false);
    expect(r.engine.playPickup("core-066"), "no gap held").toBe(true);
  });

  it("#4130 a pick-up before the manifest lands is refused, its effect too", () => {
    deferSoundTablesForTests();
    const r = fxRig({ manifest: undefined });
    unlocked(r);
    writeAudioSettings({ voiceOn: false });
    expect(r.engine.playPickup("core-066")).toBe(false);
    expect(r.engine.log()).toEqual([]);
  });

  it("R655 a recording whose line the table does not name still plays on a pick-up", async () => {
    const manifest: VoiceManifest = { ...FX_MANIFEST, files: { ...FX_MANIFEST.files, "core-008-attack": FILE } };
    const r = fxRig({ manifest });
    unlocked(r);
    expect(r.engine.playPickup("core-008")).toBe(true);
    await settle();
    expect(voiceEntries(r)).toMatchObject([{ defId: "core-008", line: "attack", delayMs: 0, outcome: "file" }]);
  });

  it("R655 a pick-up that is only an effect leaves a play line speaking", async () => {
    const r = fxRig();
    const audio = unlocked(r);
    const bus = buses(audio);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(r.engine.playPickup("core-066")).toBe(true);
    expect(must(voiceSources(audio, bus.voice)[0], "the play line").stopTime).toBeNull();
    expect(r.engine.speaking()).toBe(true);
  });

  it("R655 a pick-up that is only an effect hands the last pick-up's channel to the waiting line, or tells its listeners it is free", async () => {
    const r = fxRig();
    unlocked(r);
    const heard = vi.fn();
    r.engine.subscribeSpeaking(heard);
    expect(r.engine.playPickup("core-004")).toBe(true);
    await settle();
    expect(r.engine.playVoice("core-008", "play", 0)).toBe(true);
    await elapse(r, PICKUP_MIN_GAP_MS);
    expect(r.engine.playPickup("core-066")).toBe(true);
    await settle();
    expect(lastVoice(r), "the waiting line took the channel").toMatchObject({ defId: "core-008", outcome: "file" });
    expect(heard, "no flicker").toHaveBeenCalledTimes(1);

    const alone = fxRig();
    unlocked(alone);
    const told = vi.fn();
    expect(alone.engine.playPickup("core-004")).toBe(true);
    await settle();
    await elapse(alone, PICKUP_MIN_GAP_MS);
    alone.engine.subscribeSpeaking(told);
    expect(alone.engine.playPickup("core-066")).toBe(true);
    expect(told).toHaveBeenCalledTimes(1);
  });

  it("R655 a pick-up whose effect was just heard, with no line, is refused", () => {
    const r = fxRig();
    unlocked(r);
    expect(r.engine.playEffect("core-066", "attack")).toBe(true);
    expect(r.engine.playPickup("core-066")).toBe(false);
    expect(effectEntries(r)).toHaveLength(1);
  });

  it("R5633000 a pick-up through a board's scope: its speaking line fades out on close and speaking() turns false", async () => {
    const r = fxRig();
    const audio = unlocked(r);
    const bus = buses(audio);
    const before = audio.nodes.length;
    const board = r.engine.scope();

    expect(board.playPickup("core-004")).toBe(true);
    await settle();
    await elapse(r, PICKUP_MIN_GAP_MS);
    expect(r.engine.speaking()).toBe(true);
    expect(voiceSources(audio, bus.voice)).toHaveLength(1);
    const trims = audio.nodes.slice(before).filter((n) => n.kind === "gain" && n.connections.includes(bus.voice));

    board.close();
    expect(r.engine.speaking()).toBe(false);
    expect(must(trims[0], "the line's trim gain").param("gain").targets().at(-1)).toMatchObject({
      value: 0,
      timeConstant: SCOPE_CLOSE_FADE_S / 3,
    });
    await elapse(r, 2_000);
    expect(r.engine.speaking()).toBe(false);
    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["file"]);
    expect(audio.violations).toEqual([]);
  });

  it("R5633000 a pick-up line delayed behind its effect never starts once the board's scope closes", async () => {
    const r = fxRig();
    const audio = unlocked(r);
    const bus = buses(audio);
    const board = r.engine.scope();

    expect(board.playPickup("core-004")).toBe(true);
    expect(r.engine.speaking()).toBe(true);
    board.close();
    expect(r.engine.speaking()).toBe(false);
    await elapse(r, 1_000);
    expect(voiceSources(audio, bus.voice)).toHaveLength(0);
    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["dropped"]);
    expect(audio.violations).toEqual([]);
  });

  it("R5633000 a pick-up's effect cue through a board's scope ramps to silence when the scope closes", () => {
    const r = fxRig();
    const audio = unlocked(r);
    const bus = buses(audio);
    const before = audio.nodes.length;
    const board = r.engine.scope();

    expect(board.playPickup("core-004")).toBe(true);
    const [cue] = cueGains(audio, bus.sfx, before);
    board.close();
    expect(must(cue, "the pick-up's effect cue").param("gain").targets().at(-1)).toMatchObject({
      value: 0,
      timeConstant: SCOPE_CLOSE_FADE_S / 3,
    });
    expect(audio.violations).toEqual([]);
  });

  it("R5633000 a pick-up through a closed scope is refused and holds no gap", () => {
    const r = fxRig();
    const audio = unlocked(r);
    const board = r.engine.scope();

    board.close();
    expect(board.playPickup("core-004")).toBe(false);
    expect(r.engine.log()).toEqual([]);
    expect(r.engine.speaking()).toBe(false);
    expect(r.engine.playPickup("core-004"), "the next board's pick-up is not inside a gap").toBe(true);
    expect(audio.violations).toEqual([]);
  });

  it("R655 R5633000 a scope's playEffect is true when its effect plays, keeps its delay, and false when refused or once the scope closes", () => {
    const r = fxRig();
    unlocked(r);
    const board = r.engine.scope();

    expect(board.playEffect("core-066", "play", 250)).toBe(true);
    expect(effectEntries(r).at(-1)).toMatchObject({ defId: "core-066", hook: "play", effect: "thud", delayMs: 250 });
    expect(board.playEffect("core-008", "play", 0), "core-008 has no effect").toBe(false);

    board.close();
    expect(board.playEffect("core-066", "death", 0)).toBe(false);
    expect(board.playSfx("draw")).toBe(false);
    expect(board.playVoice("core-004", "play", 0)).toBe(false);
    expect(board.playPickup("core-004")).toBe(false);
    expect(effectEntries(r)).toHaveLength(1);
    expect(r.engine.log().map((c) => c.kind)).toEqual(["effect"]);
  });
});

/* R669 (#259): lane panning, the effects' duck under voice, and the shared reverb */

describe("R669 the mix's panning, ducking and reverb", () => {
  it("R669 an sfx cue with a pan plays through a stereo panner into the sfx bus; a centered one does not", () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);

    expect(r.engine.playSfx("impact", { amount: 2, pan: -0.6 })).toBe(true);
    const panners = audio.nodesOf("stereoPanner");
    expect(panners).toHaveLength(1);
    const panner = must(panners[0], "the panner");
    expect(panner.param("pan").settled()).toBeCloseTo(-0.6, 6);
    expect(panner.connections).toContain(bus.sfx);
    expect(audio.inputsOf(panner).some((n) => n.kind === "gain")).toBe(true);

    expect(r.engine.playSfx("death")).toBe(true);
    expect(audio.nodesOf("stereoPanner"), "a centered cue adds no panner").toHaveLength(1);
    expect(audio.violations).toEqual([]);
  });

  it("R669 a voice line dips the effects' duck to SFX_VOICE_DUCK_GAIN for its span and lets it go after", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    audio.currentTime = 3;

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();

    const targets = bus.sfxDuck.param("gain").targets();
    expect(targets.some((t) => Math.abs(t.value - SFX_VOICE_DUCK_GAIN) < 1e-9 && t.timeConstant === SFX_DUCK_ATTACK_TC_S)).toBe(true);
    const release = targets.at(-1);
    expect(release?.value).toBe(1);
    expect(release?.timeConstant).toBe(SFX_DUCK_RELEASE_TC_S);
    expect(must(release, "the release").time).toBeGreaterThan(3);
    expect(audio.violations).toEqual([]);
  });

  describe("a voice line cut or ended early lifts the dips it booked", () => {
    type Target = { value: number; time: number };
    /** The targets still scheduled: a `cancelScheduledValues(t)` drops every earlier target at or after t. */
    const live = (node: FakeNode): Target[] => {
      let kept: Target[] = [];
      for (const e of node.param("gain").events) {
        if (e.method === "cancelScheduledValues") kept = kept.filter((k) => k.time < e.time);
        else if (e.method === "setTargetAtTime") kept.push({ value: e.value, time: e.time });
      }
      return kept;
    };
    const musicDuck = (audio: FakeAudio, r: Rig): FakeNode => {
      const music = audio.nodeOf(must(r.engine.musicOutput(), "the music bus").input);
      return must(
        music.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain"),
        "the music duck",
      );
    };
    const threeSeconds = (): Rig => {
      writeAudioSettings({ duckMusic: true });
      return rig({ factory: fakeContextFactory({ state: "suspended", resumeMode: "run", decodedSeconds: 3 }) });
    };

    it("R669 a file line cut by Voice lines off at 0.5 s lifts the music and effects dips from 0.5 s, not 3 s", async () => {
      const r = threeSeconds();
      const audio = unlocked(r);
      const bus = buses(audio);
      const duck = musicDuck(audio, r);

      expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
      await settle();
      expect(live(bus.sfxDuck).at(-1)?.time, "booked to the line's end").toBeGreaterThan(2.5);
      await elapse(r, 500);
      writeAudioSettings({ voiceOn: false });

      for (const node of [bus.sfxDuck, duck]) {
        const last = must(live(node).at(-1), "the release");
        expect(last.value).toBe(1);
        expect(last.time).toBeCloseTo(0.5, 6);
      }
      expect(audio.violations).toEqual([]);
    });

    it("R669 a board scope closing lifts both dips", async () => {
      const r = threeSeconds();
      const audio = unlocked(r);
      const bus = buses(audio);
      const duck = musicDuck(audio, r);
      const board = r.engine.scope();

      expect(board.playVoice("core-004", "play", 0)).toBe(true);
      await settle();
      await elapse(r, 500);
      board.close();

      for (const node of [bus.sfxDuck, duck]) {
        const last = must(live(node).at(-1), "the release");
        expect(last.value).toBe(1);
        expect(last.time).toBeCloseTo(0.5, 6);
      }
    });

    it("R669 speech ending early lifts both dips", async () => {
      writeAudioSettings({ duckMusic: true });
      const r = rig();
      const audio = unlocked(r);
      const bus = buses(audio);
      const duck = musicDuck(audio, r);

      expect(r.engine.playVoice("core-005", "cast", 0)).toBe(true);
      await elapse(r, 10);
      expect(live(bus.sfxDuck).at(-1)?.time, "booked for VOICE_SPEECH_MAX_MS").toBeGreaterThan(VOICE_SPEECH_MAX_MS / 1000 - 0.1);
      await elapse(r, 490);
      must(r.speech.spoken[0], "the spoken line").onEnd();

      for (const node of [bus.sfxDuck, duck]) {
        const last = must(live(node).at(-1), "the release");
        expect(last.value).toBe(1);
        expect(last.time).toBeCloseTo(0.5, 6);
      }
    });

    it("R655 a pick-up cut-in drops the cut line's music dip: the new line cut at 0.51 s lifts the music then, not at 4 s", async () => {
      writeAudioSettings({ duckMusic: true });
      const r = rig();
      const audio = unlocked(r);
      const bus = buses(audio);
      const duck = musicDuck(audio, r);

      expect(r.engine.playVoice("core-005", "cast", 0)).toBe(true);
      await elapse(r, 10);
      expect(r.engine.playVoice("core-004", "play", 0, VOICE_PRIORITY.pickup)).toBe(true);
      await settle();
      await elapse(r, 500);
      writeAudioSettings({ voiceOn: false });

      for (const node of [bus.sfxDuck, duck]) {
        const last = must(live(node).at(-1), "the release");
        expect(last.value).toBe(1);
        expect(last.time).toBeLessThan(1);
      }
    });

    it("R631 a line cut while a victory sting's music dip is due keeps the music dipped until the sting ends", async () => {
      const r = threeSeconds();
      const audio = unlocked(r);
      const bus = buses(audio);
      const duck = musicDuck(audio, r);

      expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
      await settle();
      expect(r.engine.playSfx("victory")).toBe(true);
      expect(must(live(duck).at(-1), "the booked release").time, "the line's end, before the cut").toBeGreaterThan(2.5);
      await elapse(r, 500);
      writeAudioSettings({ voiceOn: false });

      const music = must(live(duck).at(-1), "the music release");
      expect(music.value).toBe(1);
      expect(music.time, "at the sting's end, not the line's").toBeLessThan(2.5);
      expect(music.time).toBeGreaterThan(0.5);
      expect(Math.abs(music.time - SFX.victory.durationMs / 1000), "the sting's own length").toBeLessThan(0.1);
      expect(live(duck).filter((t) => t.value === MUSIC_DUCK_GAIN)).not.toEqual([]);
      const effects = must(live(bus.sfxDuck).at(-1), "the effects release");
      expect(effects.value).toBe(1);
      expect(effects.time, "the effects dip is the voice's alone").toBeCloseTo(0.5, 6);
    });

    it("R631 a sting delayed past a cut line keeps its dip: the music rises, then dips for it", async () => {
      const r = threeSeconds();
      const audio = unlocked(r);
      const duck = musicDuck(audio, r);

      expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
      await settle();
      expect(r.engine.playSfx("victory", {}, 2_000)).toBe(true);
      await elapse(r, 500);
      writeAudioSettings({ voiceOn: false });

      const targets = live(duck);
      expect(targets.map((t) => t.value)).toEqual([MUSIC_DUCK_GAIN, 1, MUSIC_DUCK_GAIN, 1]);
      expect(targets[1]?.time).toBeCloseTo(0.5, 6);
      expect(targets[2]?.time).toBeCloseTo(2, 6);
      expect(Math.abs(must(targets[3], "the release").time - (2 + SFX.victory.durationMs / 1000)), "the sting's own length").toBeLessThan(0.1);
    });
  });

  it("R2800000 Event Horizon's bed through the engine sounds both clockTick steps", () => {
    const r = rig();
    unlocked(r);
    const bed = setPieceBed({ setPiece: { key: "eventHorizon", holdMs: 2_000 } });
    for (const cue of bed) {
      if (cue.kind === "sfx") r.engine.playSfx(cue.id, cue.params, cue.delayMs, { guardWhenSounding: true });
    }
    const ticks = r.engine.log().filter((c) => c.kind === "sfx" && c.id === "clockTick");
    expect(ticks).toHaveLength(2);
    expect(ticks.map((c) => c.kind === "sfx" && c.delayMs)).toEqual([300, 1_100]);
  });

  it("R2800000 two plain clockTick sends 10 ms apart still give one", () => {
    const r = rig();
    unlocked(r);
    expect(r.engine.playSfx("clockTick", { amount: 5 }, 300)).toBe(true);
    tick(r, 10);
    expect(r.engine.playSfx("clockTick", { amount: 1 }, 1_100)).toBe(false);
    expect(r.engine.log().filter((c) => c.kind === "sfx" && c.id === "clockTick")).toHaveLength(1);
  });

  it("R669 an sfx cue alone leaves the effects' duck where it was", () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    r.engine.playSfx("impact", { amount: 3 });
    expect(bus.sfxDuck.param("gain").targets()).toEqual([]);
  });

  it("R669 the effects (after their duck) and the voice bus feed one convolver, which feeds master", () => {
    const audio = unlocked(rig());
    const bus = buses(audio);
    const reverbs = audio.nodesOf("convolver");
    expect(reverbs).toHaveLength(1);
    const reverb = must(reverbs[0], "the reverb");
    expect(reverb.connections).toContain(bus.master);
    expect(reverb.buffer?.numberOfChannels).toBe(REVERB_CHANNELS);
    const sends = audio.inputsOf(reverb);
    const levels = sends.map((n) => n.param("gain").settled()).sort();
    expect(levels).toEqual([REVERB_VOICE_SEND, REVERB_SFX_SEND].sort());
    expect(sends.some((n) => audio.inputsOf(n).includes(bus.sfxDuck))).toBe(true);
    expect(sends.some((n) => audio.inputsOf(n).includes(bus.voice))).toBe(true);
    expect(audio.violations).toEqual([]);
  });
});

/* Backgrounding: the page goes hidden mid-game and comes back (issue #2034) */

describe("background: the page hides mid-game and comes back", () => {
  it("background: unlock() after the OS closed the context builds a new context, mix and settings subscription", async () => {
    const r = rig();
    const closed = unlocked(r);
    expect(r.engine.contextsCreated()).toBe(1);

    closed.state = "closed";
    expect(r.engine.state()).toBe("closed");

    r.engine.unlock();
    expect(r.factory.create).toHaveBeenCalledTimes(2);
    expect(r.engine.contextsCreated()).toBe(2);
    expect(r.engine.state()).toBe("running");

    const audio = r.factory.last();
    expect(audio).not.toBe(closed);
    writeAudioSettings({ ...LEVELS, muted: false, voiceOn: true, master: 0.9 });
    expect(buses(audio).master.param("gain").targets().at(-1)?.value).toBeCloseTo(0.9, 9);
    expect(r.engine.playSfx("draw")).toBe(true);
    await settle();
    expect(r.engine.log().at(-1)).toMatchObject({ kind: "sfx", id: "draw" });
    expect(audio.startedSources().some((n) => audio.reaches(n, buses(audio).sfx))).toBe(true);
    expect(audio.violations).toEqual([]);
    expect(closed.violations).toEqual([]);
  });

  it("background: an interrupted context reads suspended and resumes on the next gesture", async () => {
    const r = rig();
    const audio = unlocked(r);
    expect(r.engine.state()).toBe("running");

    audio.state = "interrupted";
    expect(r.engine.state()).toBe("suspended");
    expect(r.engine.playSfx("draw")).toBe(true);
    expect(r.engine.log().at(-1)).toMatchObject({ kind: "sfx", suspended: true });

    r.engine.unlock();
    expect(r.engine.state()).toBe("running");
    expect(audio.violations).toEqual([]);
  });

  it("background: cues requested while hidden are refused and timers that fire while hidden never take the channel", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);

    // A line whose file never arrives holds the channel in loading …
    r.fetch.mode = "hang";
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);

    // … then the page hides: the line is cut and nothing new is accepted.
    r.life.visible = false;
    r.life.fire();
    r.engine.clearLog();
    expect(r.engine.playSfx("draw")).toBe(false);
    expect(r.engine.playVoice("core-004", "play")).toBe(false);
    await elapse(r, 500);
    expect(r.engine.log()).toEqual([]);

    // The hanging fetch resolving while hidden starts nothing and holds nothing.
    const startedBefore = audio.startedSources().length;
    r.fetch.release();
    await elapse(r, VOICE_LATE_MS + 500);
    expect(audio.startedSources()).toHaveLength(startedBefore);
    expect(audio.startedSources().filter((n) => audio.reaches(n, bus.voice))).toEqual([]);
    expect(r.engine.speaking()).toBe(false);
    expect(audio.violations).toEqual([]);
  });

  it("background: after visible again the next gesture resumes and playSfx plays through the sfx bus", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    expect(r.engine.state()).toBe("running");

    audio.state = "suspended";
    r.life.visible = false;
    r.life.fire();
    expect(r.engine.state()).toBe("suspended");

    r.life.visible = true;
    r.life.fire();
    r.engine.unlock();
    expect(r.engine.state()).toBe("running");

    expect(r.engine.playSfx("draw")).toBe(true);
    await settle();
    const heard = audio.startedSources().filter((n) => audio.reaches(n, bus.sfx));
    expect(heard.length).toBeGreaterThan(0);
    expect(audio.violations).toEqual([]);
  });
});

describe("R3348001 a quiet cue", () => {
  it("R3348001 a quiet cue's gain is its recipe's times QUIET_SFX_GAIN, and a plain one keeps the recipe's", () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    const cueGain = (from: number): number => {
      const [cue] = audio.nodes.slice(from).filter((n) => n.kind === "gain" && n.connections.includes(bus.sfx));
      return must(cue, "the cue's gain").param("gain").settled();
    };

    let before = audio.nodes.length;
    expect(r.engine.playSfx("tapStone", { sandBuild: 2 })).toBe(true);
    expect(cueGain(before)).toBeCloseTo(SFX.tapStone.gain, 9);

    before = audio.nodes.length;
    expect(r.engine.playSfx("tapStone", { sandBuild: 2, quiet: true })).toBe(true);
    expect(cueGain(before)).toBeCloseTo(SFX.tapStone.gain * QUIET_SFX_GAIN, 9);
    expect(audio.violations).toEqual([]);
  });
});

describe("R3346000 a play's impact on the effects bus", () => {
  const gainOf = (audio: FakeAudio, bus: Buses, from: number): number => {
    const [cue] = audio.nodes.slice(from).filter((n) => n.kind === "gain" && n.connections.includes(bus.sfx));
    return must(cue, "the cue's gain").param("gain").settled();
  };

  it("R3346000 a cue's own gain trims the impact: the recipe's gain times it, clamped to 0 to 1, and none leaves the recipe's", () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    const trimmed = (params: SfxParams): number => {
      tick(r, SFX_RETRIGGER_MS + 1); // the same id inside the retrigger window is refused
      const before = audio.nodes.length;
      expect(r.engine.playSfx("playImpact", params, 0)).toBe(true);
      return gainOf(audio, bus, before);
    };

    expect(trimmed({ playTier: "heavy", playType: "unit" })).toBeCloseTo(SFX.playImpact.gain, 9);
    expect(trimmed({ playTier: "heavy", playType: "unit", gain: 0.6 })).toBeCloseTo(SFX.playImpact.gain * 0.6, 9);
    expect(trimmed({ gain: 7 }), "above 1 is no louder than the recipe").toBeCloseTo(SFX.playImpact.gain, 9);
    expect(trimmed({ gain: -2 }), "below 0 is silent").toBeCloseTo(0, 9);
    expect(trimmed({ gain: Number.NaN }), "not a number is no trim").toBeCloseTo(SFX.playImpact.gain, 9);
    expect(audio.violations).toEqual([]);
  });

  it("R3346000 a trim applies to any effect that carries one, as the opponent's trap snap does", () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    const before = audio.nodes.length;
    expect(r.engine.playSfx("trapSnap", { gain: 0.6 })).toBe(true);
    expect(gainOf(audio, bus, before)).toBeCloseTo(SFX.trapSnap.gain * 0.6, 9);
  });

  it("R3346000 the impact sounds through the effects bus and its duck, which a voice line dips to SFX_VOICE_DUCK_GAIN", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    audio.currentTime = 3;

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    expect(r.engine.playSfx("playImpact", { playTier: "massive", playType: "unit" })).toBe(true);
    await settle();

    const heard = audio.startedSources().filter((n) => audio.reaches(n, bus.sfx));
    expect(heard.length, "the impact's sources sound on the effects bus").toBeGreaterThan(0);
    expect(bus.sfx.connections).toContain(bus.sfxDuck);
    expect(bus.sfxDuck.connections).toContain(bus.master);
    expect(audio.reaches(bus.sfx, bus.voice), "the effects never feed the voice bus").toBe(false);
    const targets = bus.sfxDuck.param("gain").targets();
    expect(targets.some((t) => Math.abs(t.value - SFX_VOICE_DUCK_GAIN) < 1e-9)).toBe(true);
    expect(SFX_VOICE_DUCK_GAIN).toBeLessThan(1);
    expect(audio.violations).toEqual([]);
  });

  it("R3346000 a Mythic's whoosh, impact, entrance and shimmer all sound at once with its voice, under SFX_MAX_VOICES", async () => {
    const r = rig();
    const audio = unlocked(r);
    expect(r.engine.playSfx("play", {}, 0)).toBe(true);
    expect(r.engine.playSfx("playImpact", { playTier: "massive", playType: "spell" }, 0)).toBe(true);
    expect(r.engine.playSfx("entrance", { mythic: true }, 40)).toBe(true);
    expect(r.engine.playSfx("spell", undefined, 60)).toBe(true);
    expect(r.engine.playVoice("core-004", "play", 150)).toBe(true);
    await settle();

    const log = r.engine.log();
    const sfxIds = log.flatMap((cue) => (cue.kind === "sfx" ? [cue.id] : []));
    expect(sfxIds).toEqual(["play", "playImpact", "entrance", "spell"]);
    expect(log.filter((cue) => cue.kind === "voice")).toHaveLength(1);
    expect(sfxIds.length).toBeLessThan(SFX_MAX_VOICES);
    expect(audio.violations).toEqual([]);
  });

  describe("#4130 lazy sound tables loading in engine", () => {
    it("#4130 a voice line requested before tables arrive queues and plays when tables load", async () => {
      const deferred = deferSoundTablesForTests();
      const r = rig({ engine: { lines: undefined, manifest: undefined } });
      const audio = unlocked(r);
      const bus = buses(audio);
      expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
      expect(voiceSources(audio, bus.voice)).toHaveLength(0);

      deferred.resolve({
        cardAudio: LINES,
        voiceManifest: MANIFEST,
        musicManifest: { version: 1, format: "", files: {} },
        musicCards: {},
      });
      await settle();

      expect(voiceSources(audio, bus.voice).length).toBeGreaterThan(0);
      expect(audio.violations).toEqual([]);
    });

    it("#4130 an effect or pickup requested before tables arrive returns false quietly and logs nothing", () => {
      setSoundTablesForTests(null);
      const r = rig({ engine: { lines: undefined, manifest: undefined } });
      unlocked(r);
      expect(r.engine.playEffect("core-004", "play", 0)).toBe(false);
      expect(r.engine.playPickup("core-004")).toBe(false);
      expect(r.engine.log()).toEqual([]);
    });
  });
});

describe("#4130 #4428 the tables and recipes as they land", () => {
  const TABLES: SoundTables = {
    cardAudio: LINES,
    voiceManifest: MANIFEST,
    musicManifest: { version: 1, format: "", files: {} },
    musicCards: {},
  };

  it("#4130 tables another caller loaded reach the engine as they land", () => {
    const deferred = deferSoundTablesForTests();
    const r = rig({ engine: { lines: undefined, manifest: undefined } });
    deferred.resolve(TABLES);
    unlocked(r);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    expect(voiceEntries(r)).toHaveLength(1);
  });

  it("#4130 a line queued for the tables takes its delay from when they land", async () => {
    const deferred = deferSoundTablesForTests();
    const r = rig({ engine: { lines: undefined, manifest: undefined } });
    const audio = unlocked(r);
    const bus = buses(audio);
    expect(r.engine.playVoice("core-004", "play", 500)).toBe(true);
    await elapse(r, 1_000);
    deferred.resolve(TABLES);
    await settle();
    const line = must(voiceSources(audio, bus.voice)[0], "the line");
    expect(line.startTime).toBeCloseTo(audio.currentTime + 500 / 1000, 6);
  });

  it("#4130 tables that land after dispose play nothing it queued", async () => {
    const deferred = deferSoundTablesForTests();
    const r = rig({ engine: { lines: undefined, manifest: undefined } });
    unlocked(r);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    r.engine.dispose();
    deferred.resolve(TABLES);
    await settle();
    expect(r.engine.log()).toEqual([]);
    expect(r.fetch.fetchBytes).not.toHaveBeenCalled();
  });

  it("B1 a preload held while locked is let go when the tables land again with voice lines off", async () => {
    const deferred = deferSoundTablesForTests();
    const r = rig({ engine: { lines: undefined, manifest: undefined } });
    deferred.resolve(TABLES);
    await settle();
    r.engine.preloadVoices(["core-004-play"]);
    writeAudioSettings({ ...LEVELS, muted: false, voiceOn: false });
    setSoundTablesForTests(TABLES);
    writeAudioSettings({ ...LEVELS, muted: false, voiceOn: true });
    unlocked(r);
    await settle();
    expect(r.fetch.fetchBytes).not.toHaveBeenCalled();
  });

  it("#4428 the first recipes to land stay when another load lands", () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    setSfxForTests({ ...sfxRecipes, SFX: { ...SFX, draw: { ...SFX.draw, gain: SFX.draw.gain / 2 } } });
    const before = audio.nodes.length;
    expect(r.engine.playSfx("draw")).toBe(true);
    const cue = audio.nodes.slice(before).find((n) => n.kind === "gain" && n.connections.includes(bus.sfx));
    expect(must(cue, "the cue").param("gain").settled()).toBeCloseTo(SFX.draw.gain, 9);
  });
});

// R5633000: a board's scope — a board that leaves cuts what it started
describe("R5633000 a board's scope cuts what it started", () => {
  it("R5633000 a scope's speaking file line fades out when it closes, and its speech line is cancelled", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    const before = audio.nodes.length;

    const board = r.engine.scope();
    expect(board.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(r.engine.speaking()).toBe(true);
    expect(lastVoice(r)?.outcome).toBe("file");
    const started = voiceSources(audio, bus.voice);
    expect(started).toHaveLength(1);
    // The trim gain between the source and the voice bus.
    const trims = audio.nodes.slice(before).filter((n) => n.kind === "gain" && n.connections.includes(bus.voice));
    expect(trims.length).toBeGreaterThan(0);

    board.close();
    expect(r.engine.speaking()).toBe(false);
    expect(must(trims[0], "the line's trim gain").param("gain").targets().at(-1)).toMatchObject({
      value: 0,
      timeConstant: SCOPE_CLOSE_FADE_S / 3,
    });
    await elapse(r, 2_000);
    expect(r.engine.speaking()).toBe(false);
    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["file"]);

    // The speech fallback: a line with no file holds the channel until the port ends it.
    const speechBoard = r.engine.scope();
    expect(speechBoard.playVoice("core-005", "cast", 0)).toBe(true);
    await elapse(r, 10);
    expect(r.speech.spoken).toHaveLength(1);
    expect(r.engine.speaking()).toBe(true);
    speechBoard.close();
    expect(r.speech.cancel).toHaveBeenCalled();
    expect(r.engine.speaking()).toBe(false);
    await elapse(r, VOICE_SPEECH_MAX_MS);
    expect(r.speech.spoken).toHaveLength(1);
    expect(audio.violations).toEqual([]);
  });

  it("R5633000 a scope's waiting and delayed lines never start; an unscoped line plays on", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);

    // Unscoped, as the Collection's voice preview plays: straight to the engine.
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(r.engine.speaking()).toBe(true);

    const board = r.engine.scope();
    expect(board.playVoice("core-008", "play", 0)).toBe(true);
    expect(board.playVoice("core-008", "death", 500)).toBe(true);
    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["file", "pending", "pending"]);

    board.close();
    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["file", "dropped", "dropped"]);
    expect(r.engine.speaking()).toBe(true);
    await elapse(r, 500);
    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["file", "dropped", "dropped"]);
    expect(voiceSources(audio, bus.voice)).toHaveLength(1);
    expect(audio.violations).toEqual([]);

    // A line booked with a delay on a free channel never starts once its scope closes.
    const r2 = rig();
    const audio2 = unlocked(r2);
    const bus2 = buses(audio2);
    const board2 = r2.engine.scope();
    expect(board2.playVoice("core-004", "play", 500)).toBe(true);
    expect(r2.engine.speaking()).toBe(true);
    board2.close();
    expect(r2.engine.speaking()).toBe(false);
    await elapse(r2, 1_000);
    expect(voiceSources(audio2, bus2.voice)).toHaveLength(0);
    expect(voiceEntries(r2).map((e) => e.outcome)).toEqual(["dropped"]);
    expect(audio2.violations).toEqual([]);
  });

  it("R5633000 a scope's booked effect cue is silenced on close; an unscoped effect is not", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    const before = audio.nodes.length;

    const board = r.engine.scope();
    // Booked ahead, as a set piece's bed is (director.ts): built on the context clock at once.
    expect(board.playSfx("impact", { amount: 4 }, 500)).toBe(true);
    expect(r.engine.playSfx("draw")).toBe(true);
    const cues = audio.nodes.slice(before).filter((n) => n.kind === "gain" && n.connections.includes(bus.sfx));
    expect(cues).toHaveLength(2);
    const [scoped, plain] = cues as [FakeNode, FakeNode];

    board.close();
    expect(must(scoped, "the scope's cue").param("gain").targets().at(-1)).toMatchObject({
      value: 0,
      timeConstant: SCOPE_CLOSE_FADE_S / 3,
    });
    expect(
      must(plain, "the unscoped cue").param("gain").targets().filter((t) => t.value === 0),
      "the unscoped cue is never ramped to silence",
    ).toEqual([]);
    await elapse(r, 1_000);
    expect(must(scoped, "the scope's cue").disconnects).toBeGreaterThan(0);
    expect(audio.violations).toEqual([]);
  });

  it("R5284000 R5633000 a scope's voice line nobody can hear is refused as an unscoped one is: locked, muted, Voice lines off or a hidden card", async () => {
    const locked = rig();
    expect(locked.engine.scope().playVoice("core-004", "play", 0), "no gesture yet").toBe(false);
    expect(locked.engine.log()).toEqual([]);

    const r = rig();
    unlocked(r);
    const board = r.engine.scope();
    writeAudioSettings({ muted: true });
    expect(board.playVoice("core-004", "play", 0)).toBe(false);
    writeAudioSettings({ muted: false, voiceOn: false });
    expect(board.playVoice("core-004", "play", 0)).toBe(false);
    writeAudioSettings({ voiceOn: true });
    expect(board.playVoice(HIDDEN_DEF_ID, "play", 0)).toBe(false);
    await elapse(r, 1_000);
    expect(voiceEntries(r)).toEqual([]);
    expect(r.engine.speaking()).toBe(false);
    expect(board.playVoice("core-004", "play", 0), "heard again, the scope's line plays").toBe(true);
  });

  it("R5633000 an unscoped line waiting behind the channel keeps its turn when a scope closes; the scope's waiting line never starts", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(r.engine.playVoice("core-008", "play", 0), "unscoped, behind the channel").toBe(true);
    const board = r.engine.scope();
    expect(board.playVoice("core-008", "death", 0)).toBe(true);
    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["file", "pending", "pending"]);

    board.close();
    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["file", "pending", "dropped"]);
    for (let i = 0; i < 3; i += 1) await elapse(r, 1_050);
    expect(voiceEntries(r).map((e) => e.outcome), "the unscoped line played once the channel freed").toEqual([
      "file",
      "file",
      "dropped",
    ]);
    expect(voiceSources(audio, bus.voice)).toHaveLength(2);
    expect(audio.violations).toEqual([]);
  });

  it("R5633000 a closed scope's line waiting for the sound tables never starts; an unscoped one plays once they land", async () => {
    const deferred = deferSoundTablesForTests();
    const r = rig({ engine: { lines: undefined, manifest: undefined } });
    unlocked(r);
    const board = r.engine.scope();
    expect(board.playVoice("core-008", "play", 0)).toBe(true);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    board.close();

    deferred.resolve({
      cardAudio: LINES,
      voiceManifest: MANIFEST,
      musicManifest: { version: 1, format: "", files: {} },
      musicCards: {},
    });
    await settle();
    expect(voiceEntries(r).map((e) => [e.defId, e.outcome])).toEqual([["core-004", "file"]]);
  });

  it("R5633000 a closed scope's booked cue drops what it had scheduled, fades, and is disconnected once the fade and its grace have run", () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    const before = audio.nodes.length;
    const board = r.engine.scope();
    // Booked far ahead, so its own disconnect comes long after the scope's.
    expect(board.playSfx("impact", { amount: 4 }, 5_000)).toBe(true);
    const cue = must(
      audio.nodes.slice(before).find((n) => n.kind === "gain" && n.connections.includes(bus.sfx)),
      "the scope's cue",
    );
    tick(r, 100);

    board.close();
    expect(cue.param("gain").events.slice(-2)).toEqual([
      { method: "cancelScheduledValues", time: 0.1 },
      { method: "setTargetAtTime", value: 0, time: 0.1, timeConstant: SCOPE_CLOSE_FADE_S / 3 },
    ]);
    const letGo = SCOPE_CLOSE_FADE_S * 1000 + DISCONNECT_GRACE_MS;
    tick(r, letGo - 1);
    expect(cue.disconnects, "connected until the fade and its grace have run").toBe(0);
    tick(r, 2);
    expect(cue.disconnects).toBe(1);
    expect(audio.violations).toEqual([]);
  });
});

// dispose: what the engine holds is let go
describe("dispose: the engine lets go of everything it holds", () => {
  it("dispose: closes its context once; a second dispose does nothing, and unlock() after it builds no context", () => {
    const r = rig();
    const audio = unlocked(r);

    r.engine.dispose();
    expect(audio.close).toHaveBeenCalledTimes(1);
    expect(r.engine.state()).toBe("closed");
    r.engine.dispose();
    expect(audio.close, "a second dispose").toHaveBeenCalledTimes(1);

    r.engine.unlock();
    expect(r.factory.create).toHaveBeenCalledTimes(1);
    expect(r.engine.contextsCreated()).toBe(1);
    expect(r.engine.playSfx("draw")).toBe(false);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(false);
  });

  it("R5633000 dispose closes every open scope: its waiting line is dropped and its booked cue fades", async () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    const before = audio.nodes.length;
    const board = r.engine.scope();
    expect(board.playVoice("core-008", "play", 0)).toBe(true);
    expect(board.playSfx("impact", { amount: 4 }, 500)).toBe(true);
    const cue = must(
      audio.nodes.slice(before).find((n) => n.kind === "gain" && n.connections.includes(bus.sfx)),
      "the scope's cue",
    );

    r.engine.dispose();
    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["file", "dropped"]);
    expect(cue.param("gain").targets().at(-1)).toMatchObject({ value: 0, timeConstant: SCOPE_CLOSE_FADE_S / 3 });
  });

  it("dispose: an engine never unlocked reads closed", () => {
    const r = rig();
    r.engine.dispose();
    expect(r.engine.state()).toBe("closed");
  });

  it("dispose: leaves no timer behind", async () => {
    const r = rig();
    unlocked(r);
    expect(r.engine.playSfx("draw")).toBe(true);
    expect(r.engine.playVoice("core-004", "play", 500)).toBe(true);
    await settle();
    expect(vi.getTimerCount(), "the cue's disconnect and the line's own timers").toBeGreaterThan(0);

    r.engine.dispose();
    expect(vi.getTimerCount()).toBe(0);
  });

  it("dispose: lets go of the page's lifecycle, and a resume that settles after it tells no state listener", async () => {
    const off = vi.fn();
    const r = rig({ engine: { lifecycle: { visible: () => true, subscribe: () => off } } });
    const heard = vi.fn();
    r.engine.subscribeState(heard);
    r.engine.unlock();
    expect(heard, "the context was made; its resume settles later").toHaveBeenCalledTimes(1);

    r.engine.dispose();
    expect(off).toHaveBeenCalledTimes(1);
    await settle();
    expect(heard).toHaveBeenCalledTimes(1);
  });

  it("dispose: cancels the speech line it is speaking, and no speech under a file line", async () => {
    const r = rig();
    unlocked(r);
    expect(r.engine.playVoice("core-005", "cast", 0)).toBe(true);
    await elapse(r, 10);
    expect(r.speech.spoken).toHaveLength(1);
    r.engine.dispose();
    expect(r.speech.cancel).toHaveBeenCalledTimes(1);
    expect(r.engine.speaking()).toBe(false);

    const file = rig();
    unlocked(file);
    expect(file.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(lastVoice(file)?.outcome).toBe("file");
    file.engine.dispose();
    expect(file.speech.cancel).not.toHaveBeenCalled();
    expect(file.engine.speaking()).toBe(false);
  });

  it("R631 R3332002 R4512000 the music, effects and crowd outputs are null before the first unlock, after dispose, and when the mix could not be built", () => {
    const r = rig();
    const outputs = (e: MatchFeelAudioEngine): unknown[] => [e.musicOutput(), e.sfxOutput(), e.crowdOutput()];
    expect(outputs(r.engine), "before the first unlock").toEqual([null, null, null]);
    unlocked(r);
    for (const output of outputs(r.engine)) expect(output).not.toBeNull();
    r.engine.dispose();
    expect(outputs(r.engine), "after dispose").toEqual([null, null, null]);

    // A context that refuses the reverb's buffer holds no mix.
    const broken = rig({ factory: fakeContextFactory({ state: "suspended", resumeMode: "run", sampleRate: 1_000 }) });
    try {
      broken.engine.unlock();
    } catch {
      // installAudioUnlock's gesture handler catches buildMix's error.
    }
    expect(broken.engine.contextsCreated()).toBe(1);
    expect(outputs(broken.engine), "no mix").toEqual([null, null, null]);
  });
});

// #9684: what each path schedules, exactly, and what the context's edges leave behind
describe("the graph's schedule, event by event", () => {
  it("B4 one settings write moves all five buses from now, over GAIN_SMOOTHING_S", () => {
    const r = rig();
    const audio = unlocked(r);
    const bus = buses(audio);
    const music = audio.nodeOf(must(r.engine.musicOutput(), "the music bus").input);
    const crowd = audio.nodeOf(must(r.engine.crowdOutput(), "the crowd bus").crowd);
    audio.currentTime = 3;
    writeAudioSettings({ master: 0.25, sfx: 0.5, crowd: 0.75, voice: 0.125, music: 0.625 });
    expect([bus.master, bus.sfx, crowd, bus.voice, music].map(scheduled)).toEqual(
      [0.25, 0.5, 0.75, 0.125, 0.625].map((level) => [toward(level, 3, GAIN_SMOOTHING_S)]),
    );
  });

  it("B4 an engine disposed while a settings change is told schedules nothing for it", () => {
    const r = rig();
    // Subscribed first, so told first.
    const off = subscribeAudioSettings(() => {
      r.engine.dispose();
    });
    const { master } = buses(unlocked(r));
    writeAudioSettings({ master: 0.2 });
    off();
    expect(scheduled(master)).toEqual([]);
  });

  it("B2 a gesture on a stopped context starts one silent frame at the destination, let go once it ends; on a running one nothing", () => {
    const r = rig();
    const audio = unlocked(r);
    const frames = (): FakeNode[] => audio.nodesOf("bufferSource");
    expect(frames()).toHaveLength(1);
    const frame = must(frames()[0], "the silent frame");
    expect(frame.connections).toEqual([audio.destination]);
    expect(frame.startTime).toBe(0);
    expect(frame.buffer?.length).toBe(1);
    expect(frame.disconnects).toBe(0);
    audio.advance(1);
    expect(frame.disconnects).toBe(1);

    r.engine.unlock();
    expect(frames()).toHaveLength(1);
    expect(audio.resume).toHaveBeenCalledTimes(1);
    expect(r.engine.contextsCreated()).toBe(1);
    expect(audio.violations).toEqual([]);
  });

  it("R631 a sting dips the music from its own start to its end, an overlapping one holds the later end, and duckMusic off dips nothing", () => {
    flatRecipes();
    const r = rig();
    const audio = unlocked(r);
    audio.currentTime = 3;
    const duck = musicDuckOf(r, audio);
    writeAudioSettings({ duckMusic: false });
    expect(r.engine.playSfx("defeat")).toBe(true);
    expect(scheduled(duck)).toEqual([]);

    writeAudioSettings({ duckMusic: true });
    expect(r.engine.playSfx("victory", undefined, 250)).toBe(true);
    expect(scheduled(duck)).toEqual([cancelled(3.25), dipped(3.25), lifted(3.75)]);
    expect(r.engine.playSfx("trapSting")).toBe(true);
    expect(scheduled(duck).slice(3)).toEqual([cancelled(3), dipped(3), lifted(3.75)]);
  });

  it("R669 a delayed line dips the effects over its own span, and a cut lifts them at once", async () => {
    const r = rig();
    const audio = unlocked(r);
    const { sfxDuck } = buses(audio);
    audio.currentTime = 3;
    expect(r.engine.playVoice("core-004", "play", 500)).toBe(true);
    await settle();
    expect(scheduled(sfxDuck)).toEqual([
      cancelled(3.5),
      toward(SFX_VOICE_DUCK_GAIN, 3.5, SFX_DUCK_ATTACK_TC_S),
      toward(1, 4.5, SFX_DUCK_RELEASE_TC_S),
    ]);
    await elapse(r, 750);
    writeAudioSettings({ voiceOn: false });
    expect(scheduled(sfxDuck).slice(3)).toEqual([cancelled(3.75), toward(1, 3.75, SFX_DUCK_RELEASE_TC_S)]);
  });

  it("R669 a line cut while it is still loading booked no dip, so it lifts none", async () => {
    const r = rig();
    const audio = unlocked(r);
    const { sfxDuck } = buses(audio);
    writeAudioSettings({ duckMusic: true });
    r.fetch.mode = "hang";
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    writeAudioSettings({ voiceOn: false });
    expect(lastVoice(r)?.outcome).toBe("dropped");
    expect(scheduled(sfxDuck)).toEqual([]);
    expect(scheduled(musicDuckOf(r, audio))).toEqual([]);
  });

  /** Plays a sting of `stingS`, then a one-second line over it, and cuts the line after `cutMs`: what the cut schedules. */
  async function cutOver(stingS: number, stingDelayMs: number, cutMs: number): Promise<ParamEvent[]> {
    flatRecipes(stingS);
    const r = rig();
    const audio = unlocked(r);
    writeAudioSettings({ duckMusic: true, voiceOn: true });
    audio.currentTime = 3;
    const duck = musicDuckOf(r, audio);
    expect(r.engine.playSfx("victory", undefined, stingDelayMs)).toBe(true);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    await elapse(r, cutMs);
    const before = scheduled(duck).length;
    writeAudioSettings({ voiceOn: false });
    return scheduled(duck).slice(before);
  }

  it("R631 a line cut under a sting due later lifts the music now and dips it again for the sting", async () => {
    expect(await cutOver(0.5, 2_000, 500)).toEqual([cancelled(3.5), lifted(3.5), dipped(5), lifted(5.5)]);
  });

  it("R631 a line cut under a sting still sounding holds the music down until the sting ends", async () => {
    expect(await cutOver(0.75, 0, 500)).toEqual([cancelled(3.5), dipped(3.5), lifted(3.75)]);
  });

  it("R631 a line cut once the sting has ended, at its very end or later, only lifts the music", async () => {
    expect(await cutOver(0.5, 0, 500), "at its end").toEqual([cancelled(3.5), lifted(3.5)]);
    expect(await cutOver(0.5, 0, 750), "after it").toEqual([cancelled(3.75), lifted(3.75)]);
  });

  it("R631 a cut-in's line lifts the music at its own end, not the replaced line's, or at the end of a sting due after it", async () => {
    for (const sting of [false, true]) {
      flatRecipes();
      const r = rig();
      const audio = unlocked(r);
      writeAudioSettings({ duckMusic: true });
      audio.currentTime = 3;
      if (sting) expect(r.engine.playSfx("victory", undefined, 2_000)).toBe(true);
      // Spoken, so it books VOICE_SPEECH_MAX_MS; the line that cuts in lasts one second.
      expect(r.engine.playVoice("core-005", "cast", 0)).toBe(true);
      expect(r.speech.spoken).toHaveLength(1);
      expect(r.engine.playVoice("core-008", "play", 0, VOICE_PRIORITY.react)).toBe(true);
      await settle();
      expect(scheduled(musicDuckOf(r, audio)).slice(-3)).toEqual([cancelled(3), dipped(3), lifted(sting ? 5.5 : 4)]);
    }
  });

  it("R669 a pan of 0 or no number adds no panner; one past the edge is held at the edge, and its panner goes with the cue", () => {
    flatRecipes();
    const r = rig();
    const audio = unlocked(r);
    expect(r.engine.playSfx("draw", { pan: 0 })).toBe(true);
    expect(r.engine.playSfx("play", { pan: Number.NaN })).toBe(true);
    expect(audio.nodesOf("stereoPanner")).toEqual([]);
    expect(r.engine.playSfx("impact", { pan: 5 })).toBe(true);
    expect(r.engine.playSfx("death", { pan: -5 })).toBe(true);
    const panners = audio.nodesOf("stereoPanner");
    expect(panners.map((n) => n.param("pan").settled())).toEqual([1, -1]);
    tick(r, 500 + DISCONNECT_GRACE_MS - 1);
    expect(panners.map((n) => n.disconnects)).toEqual([0, 0]);
    tick(r, 1);
    expect(panners.map((n) => n.disconnects)).toEqual([1, 1]);
    expect(audio.violations).toEqual([]);
  });

  it("B5 a sound's recipe gets the context, its cue, its start and its params, and the cue is let go after its grace", () => {
    const { recipe } = flatRecipes();
    const r = rig();
    const audio = unlocked(r);
    const { sfx } = buses(audio);
    audio.currentTime = 3;
    const before = audio.nodes.length;
    expect(r.engine.playSfx("impact", { amount: 4 }, 250)).toBe(true);
    expect(r.engine.playSfx("draw")).toBe(true);
    expect(r.engine.log()).toEqual([
      { kind: "sfx", id: "impact", params: { amount: 4 }, delayMs: 250, atMs: 10_000 },
      { kind: "sfx", id: "draw", delayMs: 0, atMs: 10_000 },
    ]);

    const cues = audio.nodes.slice(before);
    expect(cues.map((n) => n.connections)).toEqual([[sfx], [sfx]]);
    expect(recipe.mock.calls.map(([, , at, params]) => [at, params])).toEqual([[3.25, { amount: 4 }], [3, {}]]);
    recipe.mock.calls.forEach(([context, out], i) => {
      expect(context).toBe(audio.context);
      expect(audio.nodeOf(out)).toBe(cues[i]);
    });
    tick(r, 250 + 500 + DISCONNECT_GRACE_MS - 1);
    expect(cues.map((n) => n.disconnects)).toEqual([0, 1]);
    tick(r, 1);
    expect(cues.map((n) => n.disconnects)).toEqual([1, 1]);
  });

  it("B46 a sound on a stopped context is logged suspended, with its params only when it has them", () => {
    const r = rig({ factory: fakeContextFactory({ state: "suspended", resumeMode: "stay" }) });
    unlocked(r);
    expect(r.engine.playSfx("impact", { amount: 4 }, 250)).toBe(true);
    expect(r.engine.playSfx("draw")).toBe(true);
    expect(r.engine.log()).toEqual([
      { kind: "sfx", id: "impact", params: { amount: 4 }, delayMs: 250, atMs: 10_000, suspended: true },
      { kind: "sfx", id: "draw", delayMs: 0, atMs: 10_000, suspended: true },
    ]);
  });
});

describe("what a sound's guards read", () => {
  it("B6 a voice is free the moment its sound ends, and a rapid tap sounds with none free", () => {
    flatRecipes();
    const r = rig();
    unlocked(r);
    const ids = SFX_IDS.filter((id) => !RAPID_SFX.has(id));
    for (const id of ids.slice(0, SFX_MAX_VOICES)) expect(r.engine.playSfx(id), id).toBe(true);
    const extra = must(ids[SFX_MAX_VOICES], "one id beyond the cap");
    expect(r.engine.playSfx("sand"), "a rapid tap").toBe(true);
    tick(r, 499);
    expect(r.engine.playSfx(extra)).toBe(false);
    tick(r, 1);
    expect(r.engine.playSfx(extra)).toBe(true);
  });

  it("R3334000 a scheduled sound sent later for the same moment is refused", () => {
    const r = rig();
    unlocked(r);
    expect(r.engine.playSfx("starshipDock", { amount: 1 }, 100)).toBe(true);
    tick(r, 100);
    expect(r.engine.playSfx("starshipDock", { amount: 2 }, 0)).toBe(false);
  });

  it("R506 the alarm's beats sent together each sound at their own second; the same sounds sent plainly do not", () => {
    const r = rig();
    unlocked(r);
    expect(r.engine.playSfx("heartbeat", undefined, 0, { alarm: true })).toBe(true);
    expect(r.engine.playSfx("heartbeat", undefined, 1_000, { alarm: true })).toBe(true);
    expect(r.engine.playSfx("heartbeat", undefined, 1_000, { alarm: true }), "one beat, one sound").toBe(false);

    expect(r.engine.playSfx("clockTick", undefined, 0, { alarm: false })).toBe(true);
    expect(r.engine.playSfx("clockTick", undefined, 1_000, { alarm: false })).toBe(false);
  });

  it("B5 a sound whose recipe throws is refused and not logged", () => {
    const { recipe } = flatRecipes();
    recipe.mockImplementation(() => {
      throw new Error("the recipe failed");
    });
    const r = rig();
    unlocked(r);
    expect(r.engine.playSfx("draw")).toBe(false);
    expect(r.engine.log()).toEqual([]);
  });

  it("#4428 a sound asked for after the recipes failed to load is skipped, and fetches them again for the next", async () => {
    const deferred = deferSfxForTests();
    const r = rig();
    unlocked(r);
    deferred.reject(new Error("offline"));
    await settle();
    expect(r.engine.playSfx("draw")).toBe(false);
    await vi.dynamicImportSettled();
    await settle();
    expect(r.engine.playSfx("draw")).toBe(true);
  });

  it("dispose: a context still closing takes no sound", () => {
    const r = rig();
    const audio = unlocked(r);
    audio.close.mockImplementation(() => new Promise<void>(() => {}));
    r.engine.dispose();
    expect(audio.state).toBe("running");
    expect(r.engine.playSfx("draw")).toBe(false);
    expect(r.engine.log()).toEqual([]);
  });
});

describe("contexts that fail, close or come back", () => {
  it("B3 a page whose AudioContext constructor throws is unsupported, and no later gesture tries it again", () => {
    const create = vi.fn((): AudioContext => {
      throw new Error("no audio device");
    });
    const r = rig({ engine: { createContext: create } });
    expect(() => r.engine.unlock()).not.toThrow();
    expect(r.engine.state()).toBe("unsupported");
    r.engine.unlock();
    expect(create).toHaveBeenCalledTimes(1);
    expect(r.engine.contextsCreated()).toBe(0);
  });

  it("background: a context that closed before its mix was built is replaced on the next gesture", () => {
    // The first refuses the reverb's buffer, so it has no mix and no settings subscription.
    const contexts = [new FakeAudio({ sampleRate: 1_000 }), new FakeAudio()];
    const [first] = contexts;
    const r = rig({ engine: { createContext: () => must(contexts.shift(), "a context").context } });
    expect(() => r.engine.unlock()).toThrow();
    must(first, "the first context").state = "closed";
    r.engine.unlock();
    expect(r.engine.contextsCreated()).toBe(2);
    expect(r.engine.playSfx("draw")).toBe(true);
  });

  it("background: a context the OS closed takes its lines, dips, buffers and settings subscription with it", async () => {
    const r = rig();
    const old = unlocked(r);
    writeAudioSettings({ duckMusic: true });
    old.currentTime = 100;
    expect(r.engine.playSfx("victory")).toBe(true);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(r.engine.playVoice("core-008", "play", 0)).toBe(true);
    old.state = "closed";

    r.engine.unlock();
    expect(r.engine.speaking()).toBe(false);
    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["file", "dropped"]);
    const audio = r.factory.last();
    expect(audio).not.toBe(old);
    const oldMaster = scheduled(buses(old).master).length;
    writeAudioSettings({ master: 0.25 });
    expect(scheduled(buses(old).master)).toHaveLength(oldMaster);

    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    expect(audio.decodeCalls, "decoded again, for the new context").toHaveLength(1);
    expect(r.fetch.urls().filter((u) => u === url("core-004-play")), "from the bytes it kept").toHaveLength(1);
    expect(scheduled(musicDuckOf(r, audio))).toEqual([cancelled(0), dipped(0), lifted(1)]);
    expect(audio.violations).toEqual([]);
  });

  it("background: coming back to a context the OS closed builds a new one at once and tells the state listeners; a live one is kept", async () => {
    const r = rig();
    const heard = vi.fn();
    r.engine.subscribeState(heard);
    r.life.fire();
    expect(heard, "told while still locked").toHaveBeenCalledTimes(1);
    expect(r.factory.create).not.toHaveBeenCalled();

    const audio = unlocked(r);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    heard.mockClear();
    r.life.fire();
    expect(heard).toHaveBeenCalledTimes(1);
    expect(r.engine.contextsCreated()).toBe(1);
    expect(r.engine.speaking(), "its line plays on").toBe(true);

    audio.state = "closed";
    r.life.fire();
    expect(r.engine.contextsCreated()).toBe(2);
    expect(r.engine.state()).toBe("suspended");
    expect(r.engine.speaking(), "the dead context's line is gone").toBe(false);
  });

  it("background: a line left waiting when the channel freed under a hidden page starts when the page is back", async () => {
    const r = rig();
    unlocked(r);
    expect(r.engine.playVoice("core-004", "play", 0)).toBe(true);
    await settle();
    await elapse(r, 500);
    expect(r.engine.playVoice("core-008", "play", 0)).toBe(true);
    // Hidden without its event yet: the line ends, and nothing takes the channel.
    r.page.visibility = "hidden";
    await elapse(r, 600);
    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["file", "pending"]);
    r.page.visibility = "visible";
    r.life.fire();
    await settle();
    expect(voiceEntries(r).map((e) => e.outcome)).toEqual(["file", "file"]);
  });

  it("dispose: a page event that still arrives builds no context", () => {
    const listeners: (() => void)[] = [];
    const r = rig({
      engine: { lifecycle: { visible: () => true, subscribe: (listener) => { listeners.push(listener); return () => {}; } } },
    });
    unlocked(r);
    r.engine.dispose();
    for (const listener of listeners) listener();
    expect(listeners).toHaveLength(1);
    expect(r.factory.create).toHaveBeenCalledTimes(1);
  });

  it("a state listener that throws stops no other", () => {
    const r = rig();
    const heard = vi.fn();
    r.engine.subscribeState(() => {
      throw new Error("a listener failed");
    });
    r.engine.subscribeState(heard);
    r.life.fire();
    expect(heard).toHaveBeenCalledTimes(1);
  });
});
