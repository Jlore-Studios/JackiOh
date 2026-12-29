// The Web Audio engine (docs/polish/2-sound.md, "engine.ts"; B1–B11, B46–B53), created in a user gesture
// for autoplay. Music ducks under voice and some effects (R631); voice ducks effects; lane cues pan (R669).
// Nothing is scheduled on an inactive context: its frozen clock would start every cue on resume.
// `setBusy(true)` holds background voice work during animation (B58), avoiding R82's delayed auto-ended
// turn; requested lines are never held. Card effects (R655) guard by bank name; a hook's list plays in order
// (R5188000). `playPickup` plays the effect, then a priority line after CARD_EFFECT_DELAY_MS; a nearby
// repeat does nothing, a later one fades the prior effect. Through a board's scope (R5633000) both are the board's.

import type { SetName } from "@jackioh/shared";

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
  SCHEDULED_SFX,
  SCOPE_CLOSE_FADE_S,
  SFX_DUCK_ATTACK_TC_S,
  SFX_DUCK_RELEASE_TC_S,
  SFX_MAX_VOICES,
  SFX_RETRIGGER_MS,
  SFX_VOICE_DUCK_GAIN,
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
} from "./constants.ts";
import { lookIdOf } from "../cards/lookOf.ts";
import { buildMix, mixLevels, type Mix } from "./mix.ts";
import { readAudioSettings, subscribeAudioSettings } from "./settings.ts";
import { loadSfx, onSfxLoaded, sfxNow, type SfxRecipes } from "./sfxLoader.ts";
import { fetchWithTimeout, readArriving } from "../net/fetchWithTimeout.ts";
import type {
  AudioEngine,
  AudioScope,
  AudioSettings,
  AudioState,
  CardAudioTable,
  CardHook,
  Persona,
  PlaySfxOptions,
  PlayedCue,
  SfxId,
  SfxParams,
  ShownCards,
  VoiceKey,
  PlayableLineKind,
  VoiceManifest,
  VoiceOutcome,
  VoicePriority,
} from "./types.ts";
import { cardVoiceKeys, effectsFor, lineFor, pickLine, unseenLines, voiceKey, voiceUrl, type UnseenLines } from "./voiceData.ts";
import { loadSoundTables, onSoundTablesLoaded, soundTablesNow, startSoundTables, type SoundTables } from "./soundTablesLoader.ts";
import { savingData } from "../net/saveData.ts";

export type SpeechPort = {
  speak(text: string, voice: { pitch: number; rate: number; volume: number }, onEnd: () => void): void;
  cancel(): void;
};

export function browserSpeechPort(): SpeechPort | null {
  const w = window as unknown as {
    speechSynthesis?: SpeechSynthesis;
    SpeechSynthesisUtterance?: typeof SpeechSynthesisUtterance;
  };
  const synth = w.speechSynthesis;
  const Utterance = w.SpeechSynthesisUtterance;
  if (synth === undefined || Utterance === undefined) return null;
  return {
    speak(text, voice, onEnd) {
      let ended = false;
      const end = (): void => {
        if (ended) return;
        ended = true;
        onEnd();
      };
      try {
        const utterance = new Utterance(text);
        utterance.lang = "en-US";
        utterance.pitch = voice.pitch;
        utterance.rate = voice.rate;
        utterance.volume = voice.volume;
        utterance.onend = end;
        utterance.onerror = end;
        synth.speak(utterance);
      } catch {
        end();
      }
    },
    cancel() {
      try {
        synth.cancel();
      } catch {
        // Nothing to stop.
      }
    },
  };
}

export type LifecyclePort = { visible(): boolean; subscribe(listener: () => void): () => void };

export function browserLifecycle(): LifecyclePort | null {
  if (typeof document === "undefined" || typeof window === "undefined") return null;
  return {
    visible: () => document.visibilityState !== "hidden",
    subscribe(listener) {
      document.addEventListener("visibilitychange", listener);
      window.addEventListener("pagehide", listener);
      window.addEventListener("pageshow", listener);
      return () => {
        document.removeEventListener("visibilitychange", listener);
        window.removeEventListener("pagehide", listener);
        window.removeEventListener("pageshow", listener);
      };
    },
  };
}

export type AudioEngineOptions = {
  /** null = unsupported. Default: window.AudioContext ?? window.webkitAudioContext, else null. */
  createContext?: (() => AudioContext) | null;
  /** null = no lifecycle tracking. Default: browserLifecycle(). */
  lifecycle?: LifecyclePort | null;
  speech?: SpeechPort | null;                          // default browserSpeechPort()
  fetchBytes?: (url: string) => Promise<ArrayBuffer>;  // default fetch; rejects on !ok
  now?: () => number;                                  // ms; default performance.now()
  visibility?: () => DocumentVisibilityState;          // default document.visibilityState ("visible" without a document)
  lines?: CardAudioTable;                              // default loaded tables
  manifest?: VoiceManifest;                            // default loaded tables
  saveData?: () => boolean;                            // default shared savingData() (R4316000); tests pass an explicit port
  random?: () => number;                               // [0, 1); an effect's pitch variation (R655); default Math.random
};

// Defaults

/** How long after a cue's last sample its gain node is disconnected. */
export const DISCONNECT_GRACE_MS = 250;

function defaultContextFactory(): (() => AudioContext) | null {
  const w = window as unknown as {
    AudioContext?: typeof AudioContext;
    webkitAudioContext?: typeof AudioContext;
  };
  const Ctor = w.AudioContext ?? w.webkitAudioContext;
  if (Ctor === undefined) return null;
  return () => new Ctor();
}

/**
 * A sound file's bytes; a refusal throws naming `what` ("audio" or "music"). #7680, R9520000: a
 * download silent for `timeoutMs`, before its headers or between chunks, aborts and rejects, and the
 * callers' `catch` drops it, so the next play or prefetch fetches again and the prefetch slot frees.
 */
export async function fetchAudioBytes(
  url: string,
  what: string = "audio",
  timeoutMs: number = AUDIO_FETCH_TIMEOUT_MS,
): Promise<ArrayBuffer> {
  const { response, body } = await fetchWithTimeout(url, {}, timeoutMs, readArriving);
  if (!response.ok) throw new Error(`${what}: GET ${url} answered ${response.status}`);
  return body;
}

function defaultNow(): number {
  return performance.now();
}

function defaultVisibility(): DocumentVisibilityState {
  return document.visibilityState;
}

/** R3346000: a cue's own trim (`SfxParams.gain`), clamped to [0, 1]; 1 when it has none. */
function trimOf(params: SfxParams | undefined): number {
  const gain = params?.gain ?? Number.NaN;
  return Number.isFinite(gain) ? Math.min(1, Math.max(0, gain)) : 1;
}

// A rendered line's audible span

type Span = { offsetS: number; lengthS: number };

const spans = new WeakMap<AudioBuffer, Span>();

/** Where a line's speech starts and ends: `say`'s padding and AAC priming would hold the channel for nothing. Silent buffers play whole. */
export function audibleSpan(buffer: AudioBuffer): Span {
  const cached = spans.get(buffer);
  if (cached !== undefined) return cached;
  const whole: Span = { offsetS: 0, lengthS: buffer.duration };
  let span: Span;
  try {
    const data = buffer.getChannelData(0);
    const audible = (sample: number): boolean => Math.abs(sample) > VOICE_TRIM_THRESHOLD;
    const first = data.findIndex(audible);
    const last = data.findLastIndex(audible);
    const rate = buffer.sampleRate;
    const offsetS = Math.max(0, first / rate - VOICE_TRIM_LEAD_S);
    const endS = Math.min(buffer.duration, (last + 1) / rate + VOICE_TRIM_TAIL_S);
    span = first >= 0 && endS > offsetS ? { offsetS, lengthS: endS - offsetS } : whole;
  } catch {
    span = whole;
  }
  spans.set(buffer, span);
  return span;
}

// The engine

type VoiceEntry = Extract<PlayedCue, { kind: "voice" }>;
type EffectEntry = Extract<PlayedCue, { kind: "effect" }>;
type Spoken = { text: string; persona: Persona } | null;

/** R5633000: one board's open handle. `cues` holds every effect cue it booked that has not finished. */
type ScopeRec = { id: number; closed: boolean; cues: Set<GainNode> };

/** One accepted line, from its request until it has finished or been given up on. */
type VoiceLine = {
  entry: VoiceEntry;
  key: VoiceKey;
  spoken: Spoken;
  hasFile: boolean;
  priority: VoicePriority;
  /** now() at the request, in ms. */
  requestedAt: number;
  /** The context's clock at the request, in seconds. */
  requestCtxTime: number;
  delayMs: number;
  /** R5633000: the board scope that started this line; null for unscoped lines (previews, menus). */
  scope: ScopeRec | null;
};

type VoiceChannel = {
  line: VoiceLine;
  /** The context and mix it plays on: teardownClosed frees the channel before it drops them. */
  graph: Graph;
  phase: "loading" | "waiting" | "playing" | "speaking";
  /** now() when it took the channel, in ms. */
  since: number;
  /** now() at which the channel frees itself, once the line's length is known. */
  until: number | null;
  /** Cuts the line short (fades and stops its source, or cancels the speech). */
  stop: (() => void) | null;
  /** R5633000: VOICE_FADE_S, or SCOPE_CLOSE_FADE_S on scope close. */
  fadeS: number;
  /** The music dip this line booked (R631), null until it books one. */
  musicDip: Dip | null;
  /** Whether this line holds the effects' dip (R669). */
  sfxDipped: boolean;
};

/**
 * A music dip's span in context seconds; `duck` keeps the live ones so a lift can rebuild the rest.
 * `orphan`: its line was replaced by a cut-in, so it holds only until the new line books its own.
 */
type Dip = { start: number; end: number; orphan: boolean };

/** A context and the mix built on it. */
type Graph = { ctx: AudioContext; buses: Mix };

/** The concrete browser engine exposes the crowd bus; generic test sinks remain plain AudioEngine. */
export type MatchFeelAudioEngine = AudioEngine & {
  crowdOutput(): { context: AudioContext; crowd: AudioNode } | null;
};

export function createAudioEngine(options: AudioEngineOptions = {}): MatchFeelAudioEngine {
  const factory = options.createContext === undefined ? defaultContextFactory() : options.createContext;
  const lifecycle = options.lifecycle === undefined ? browserLifecycle() : options.lifecycle;
  const speech = options.speech === undefined ? browserSpeechPort() : options.speech;
  const fetchBytes = options.fetchBytes ?? ((url: string) => fetchAudioBytes(url));
  const now = options.now ?? defaultNow;
  const visibility = options.visibility ?? defaultVisibility;
  const saveData = options.saveData ?? savingData;
  let loadedLines: CardAudioTable | null = options.lines ?? soundTablesNow()?.cardAudio ?? null;
  let loadedManifest: VoiceManifest | null = options.manifest ?? soundTablesNow()?.voiceManifest ?? null;
  // #4428: recipes load lazily (sfxLoader.ts); a sound before they land is skipped. Read through this.
  let loadedSfx: SfxRecipes | null = sfxNow();
  const random = options.random ?? Math.random;

  type WaitingVoice = {
    defId: string;
    lineKind: PlayableLineKind;
    delayMs: number;
    priority: VoicePriority;
    requestedAt: number;
    scope: ScopeRec | null;
  };
  let waitingForTables: WaitingVoice[] = [];
  let nextScopeId = 1;
  const scopes = new Set<ScopeRec>();

  function onTablesLoaded(tables: SoundTables): void {
    if (disposed) return;
    if (loadedLines === null) loadedLines = tables.cardAudio;
    if (loadedManifest === null) loadedManifest = tables.voiceManifest;
    const queued = waitingForTables;
    waitingForTables = [];
    for (const item of queued) {
      queueOrPlayVoice(
        item.defId,
        item.lineKind,
        item.delayMs,
        item.priority,
        item.requestedAt,
        // A queued line implies a context: teardownClosed empties the queue (silenceVoice) as it drops ctx.
        ctx!.currentTime,
        item.scope,
      );
    }
    runHeldPreload();
  }

  function setSfx(recipes: SfxRecipes): void {
    if (loadedSfx === null) loadedSfx = recipes;
  }

  onSoundTablesLoaded(onTablesLoaded);
  startSoundTables();
  const unsubscribeSfx = onSfxLoaded(setSfx);
  void loadSfx().catch(() => {});

  let ctx: AudioContext | null = null;
  /** `ctx` and its mix; null while there is no context, or its mix could not be built. */
  let graph: Graph | null = null;
  let created = 0;
  /** No Web Audio on this page, or its constructor threw. */
  let broken = factory === null;
  let disposed = false;
  let unsubscribe: (() => void) | null = null;

  let entries: PlayedCue[] = [];
  const lastSfxAt = new Map<SfxId, number>();
  const lastEffectAt = new Map<string, number>();
  // Stryker disable next-line ArrayDeclaration: filtered before every count
  let sfxEnds: number[] = [];
  let lastPickupAt: number | null = null;
  let pickupEffect: GainNode[] | null = null;
  /**
   * Compressed bytes per key, for the page's lifetime; a failed fetch is dropped, so the next play or
   * preload tries again. R9521000: an unseen card's swept line is not among them.
   */
  const bytes = new Map<VoiceKey, Promise<ArrayBuffer | null>>();
  /** `addVoices`: key to address. */
  const added = new Map<VoiceKey, string>();
  /** Decoded buffers per key, least recently used first, at most VOICE_DECODED_MAX. */
  const decoded = new Map<VoiceKey, Promise<AudioBuffer | null>>();
  let channel: VoiceChannel | null = null;
  /** What `speaking()` last reported to its subscribers. */
  let spoke = false;
  const speakingListeners = new Set<() => void>();
  const stateListeners = new Set<() => void>();
  /** The context time the music's current duck lets go at. */
  let duckUntil = 0;
  /** The live music dips: a voice line's, a sting's, a card effect's. */
  // Stryker disable next-line ArrayDeclaration: duck() filters it before any read
  let musicDips: Dip[] = [];
  /** R669: the context time the effects' duck under a voice line lets go at. */
  let sfxDuckUntil = 0;
  let waiting: VoiceLine[] = [];
  let prefetchScheduled = false;
  /** True once VOICE_PREFETCH_DELAY_MS has passed since scheduling; the sweep runs from then on. */
  let sweeping = false;
  let prefetchInFlight = 0;
  // R9521000: what the views have named, for the page.
  const shownCards = new Set<string>();
  /** Shown cards not yet turned into keys (the tables may still be loading). */
  let shownPending: string[] = [];
  /** Every key ever queued as a shown card's: each is tried once. */
  const shownKeys = new Set<VoiceKey>();
  const shownQueue: VoiceKey[] = [];
  const nextCards = new Set<string>();
  const setsSeen = new Set<SetName>();
  /** The unseen cards' opening lines, built when the sweep first wants one; consumed from the head. */
  let unseen: UnseenLines | null = null;
  /** Unseen lines already fetched, which `bytes` does not record. */
  const unseenTried = new Set<VoiceKey>();
  /** The manifest's bytes of every unseen line fetched this page. */
  let unseenBytes = 0;
  let unseenSpent = false;
  /** R9967003: false while the newest `showCards` says no unseen card may come. */
  let sweepUnseen = true;
  /** Unseen lines in flight, not to be kept unless one is asked for meanwhile. */
  const dropping = new Map<VoiceKey, Promise<ArrayBuffer | null>>();
  /** The board is animating (setBusy): background voice work waits. */
  let busy = false;
  /** The newest preload asked for while busy. */
  let heldPreload: VoiceKey[] | null = null;
  const timers = new Set<ReturnType<typeof setTimeout>>();

  function later(ms: number, fn: () => void): void {
    const id = setTimeout(() => {
      // Stryker disable next-line CallExpression: dispose's clearTimeout of a fired id does nothing
      timers.delete(id);
      try {
        fn();
      } catch {
        // A timer callback must never surface an error into the page.
      }
    }, Math.max(0, ms));
    timers.add(id);
  }

  /* state */

  function state(): AudioState {
    if (broken) return "unsupported";
    if (disposed) return "closed";
    if (ctx === null) return "locked";
    const s: string = ctx.state;
    if (s === "running" || s === "closed") return s;
    // "suspended", Safari's "interrupted", or anything newer: not playing, and a gesture may resume it.
    return "suspended";
  }

  /** Only a running context advances its clock, so only then may anything be scheduled on it. */
  function running(): boolean {
    return state() === "running";
  }

  /* graph */

  function applySettings({ ctx, buses }: Graph, s: AudioSettings): void {
    // The store tells a copy of its subscribers, so one told earlier may have disposed the engine.
    if (disposed) return;
    const levels = mixLevels(s);
    const t = ctx.currentTime;
    buses.master.gain.setTargetAtTime(levels.master, t, GAIN_SMOOTHING_S);
    buses.sfx.gain.setTargetAtTime(levels.sfx, t, GAIN_SMOOTHING_S);
    buses.crowd.gain.setTargetAtTime(levels.crowd, t, GAIN_SMOOTHING_S);
    buses.voice.gain.setTargetAtTime(levels.voice, t, GAIN_SMOOTHING_S);
    buses.music.gain.setTargetAtTime(levels.music, t, GAIN_SMOOTHING_S);
    // Stop a speaking line too: the bus gain cannot reach speech synthesis. Level 0 counts (R5284000).
    if (!voiceAudible(s)) silenceVoice();
    // Back on: the prefetch resumes.
    else pumpPrefetch();
  }

  /** iOS only counts a context as unlocked once a sound has started inside the gesture. */
  function playSilentFrame(c: AudioContext): void {
    const buffer = c.createBuffer(1, 1, c.sampleRate);
    const source = c.createBufferSource();
    source.buffer = buffer;
    source.connect(c.destination);
    source.onended = () => {
      try {
        source.disconnect();
      } catch {
        // Already gone.
      }
    };
    source.start(0);
  }

  /** Tells the music player the context was made or may have changed state. */
  function notifyState(): void {
    for (const listener of [...stateListeners]) {
      try {
        listener();
      } catch {
        // One listener's failure must not stop the others.
      }
    }
  }

  function createFresh(): void {
    try {
      // unlock() stops at `broken` without a factory, and a closed context came from one.
      ctx = factory!();
    } catch {
      broken = true;
      ctx = null;
      return;
    }
    created += 1;
    const fresh: Graph = { ctx, buses: buildMix(ctx, readAudioSettings()) };
    graph = fresh;
    unsubscribe = subscribeAudioSettings((s) => applySettings(fresh, s));
    notifyState();
  }

  /** Tears down a context the OS closed while the page was hidden, ready for a rebuild. */
  function teardownClosed(): void {
    unsubscribe?.();
    unsubscribe = null;
    silenceVoice();
    duckUntil = 0;
    // Stryker disable next-line ArrayDeclaration: duck() filters it before any read
    musicDips = [];
    sfxDuckUntil = 0;
    // Stryker disable next-line ArrayDeclaration: filtered before every count
    sfxEnds = [];
    // The decoded voice buffers belong to the dead context; the compressed bytes stay cached.
    decoded.clear();
    ctx = null;
    graph = null;
  }

  function unlock(): void {
    if (broken || disposed) return;
    void loadSoundTables().then(onTablesLoaded).catch(() => {});
    // #4428: the first gesture is the backstop that starts the recipes no earlier kick did.
    void loadSfx().then(setSfx).catch(() => {});
    if (ctx !== null && ctx.state === "closed") teardownClosed();
    if (ctx === null) createFresh();
    // The constructor threw.
    if (ctx === null) return;
    // A view that arrived while locked held its voice keys (B1); fetch them now a context exists.
    runHeldPreload();
    if (ctx.state === "running") return;
    try {
      void ctx.resume().then(notifyState, () => {});
    } catch {
      // resume() on a closed context throws in some browsers; the gesture carries on.
    }
    playSilentFrame(ctx);
  }

  function onLifecycle(page: LifecyclePort): void {
    try {
      if (disposed) return;
      if (!page.visible()) {
        silenceVoice();
        return;
      }
      if (ctx !== null && ctx.state === "closed") {
        teardownClosed();
        createFresh();
      }
      startNext();
      notifyState();
    } catch {
      // A lifecycle callback must never throw into the page.
    }
  }

  /** R631: dips the music bus for `lengthS` from `startAt`; overlapping ducks hold until the last ends. */
  function duck({ ctx, buses }: Graph, startAt: number, lengthS: number): Dip | null {
    if (!readAudioSettings().duckMusic) return null;
    const gain = buses.musicDuck.gain;
    const now0 = ctx.currentTime;
    const t = Math.max(now0, startAt);
    const dip: Dip = { start: t, end: t + lengthS, orphan: false };
    // Stryker disable next-line MethodExpression,ConditionalExpression,EqualityOperator: this only bounds the list, as an ended dip left in it is filtered by liftDips and outbid in duckUntil's max (a live one dropped: the ArrowFunction mutant, which the R631 sting tests kill)
    musicDips = musicDips.filter((d) => d.end > now0);
    musicDips.push(dip);
    duckUntil = Math.max(duckUntil, dip.end);
    gain.cancelScheduledValues(t);
    gain.setTargetAtTime(MUSIC_DUCK_GAIN, t, MUSIC_DUCK_ATTACK_TC_S);
    gain.setTargetAtTime(1, duckUntil, MUSIC_DUCK_RELEASE_TC_S);
    return dip;
  }

  /** R631: the new line of a cut-in has booked its own dip, so the cut line's no longer holds the music down. */
  function dropOrphanDips(): void {
    musicDips = musicDips.filter((d) => !d.orphan);
    duckUntil = musicDips.reduce((m, d) => Math.max(m, d.end), 0);
  }

  /**
   * R631, R669: a line cut or ended before its planned end lets go of the dips it booked. The effects'
   * dip is the voice's alone, so it lifts at once; the music's lifts at the latest end another sound
   * (a sting, a card effect) still needs, and not at all while one is due.
   */
  function liftDips(ch: VoiceChannel): void {
    const { ctx, buses } = ch.graph;
    const own = ch.musicDip;
    const t = ctx.currentTime;
    if (ch.sfxDipped) {
      const gain = buses.sfxDuck.gain;
      gain.cancelScheduledValues(t);
      gain.setTargetAtTime(1, t, SFX_DUCK_RELEASE_TC_S);
      sfxDuckUntil = t;
    }
    if (own === null) return;
    musicDips = musicDips.filter((d) => d !== own && d.end > t);
    const gain = buses.musicDuck.gain;
    gain.cancelScheduledValues(t);
    const first = musicDips.reduce((m, d) => Math.min(m, d.start), Infinity);
    if (musicDips.length === 0) {
      gain.setTargetAtTime(1, t, MUSIC_DUCK_RELEASE_TC_S);
      duckUntil = t;
      return;
    }
    const last = musicDips.reduce((m, d) => Math.max(m, d.end), 0);
    const attackAt = Math.max(t, first);
    // A due dip that has not begun leaves the music up until it does.
    if (attackAt > t) gain.setTargetAtTime(1, t, MUSIC_DUCK_RELEASE_TC_S);
    gain.setTargetAtTime(MUSIC_DUCK_GAIN, attackAt, MUSIC_DUCK_ATTACK_TC_S);
    gain.setTargetAtTime(1, last, MUSIC_DUCK_RELEASE_TC_S);
    duckUntil = last;
  }

  /** R669: dips the effects for a voice line's `lengthS` from `startAt`, held as `duck` holds. */
  function duckSfx({ ctx, buses }: Graph, startAt: number, lengthS: number): void {
    const gain = buses.sfxDuck.gain;
    const t = Math.max(ctx.currentTime, startAt);
    sfxDuckUntil = Math.max(sfxDuckUntil, t + lengthS);
    gain.cancelScheduledValues(t);
    gain.setTargetAtTime(SFX_VOICE_DUCK_GAIN, t, SFX_DUCK_ATTACK_TC_S);
    gain.setTargetAtTime(1, sfxDuckUntil, SFX_DUCK_RELEASE_TC_S);
  }

  function sfxInput({ ctx, buses }: Graph, pan: number): { input: AudioNode; extra: AudioNode | null } {
    if (pan === 0 || !Number.isFinite(pan)) {
      return { input: buses.sfx, extra: null };
    }
    const panner = ctx.createStereoPanner();
    panner.pan.value = Math.max(-1, Math.min(1, pan));
    panner.connect(buses.sfx);
    return { input: panner, extra: panner };
  }

  /* log */

  function pushLog(entry: PlayedCue): void {
    entries.push(entry);
    // Below the limit the count is negative, which removes nothing.
    entries.splice(0, entries.length - LOG_LIMIT);
  }

  function setOutcome(line: VoiceLine, outcome: VoiceOutcome): void {
    const next: VoiceEntry = { ...line.entry, outcome };
    entries = entries.map((entry) => (entry === line.entry ? next : entry));
    line.entry = next;
  }

  /* gate */

  // #4682: the hidden-tab carve-out is caller-scoped, not id-scoped, so a set-piece bed's
  // `clockTick` through the director stays silent while hidden.
  /** The live context and mix while cues are accepted, else null. */
  function accepting(alarm?: boolean): Graph | null {
    if (graph === null || disposed) return null;
    if (graph.ctx.state === "closed") return null;
    if (readAudioSettings().muted) return null;
    if (visibility() === "hidden" && !alarm) return null;
    return graph;
  }

  /* sfx */

  function playSfx(
    id: SfxId,
    params?: SfxParams,
    delayMs?: number,
    options?: PlaySfxOptions,
    scope: ScopeRec | null = null,
  ): boolean {
    try {
      const live = accepting(options?.alarm);
      if (live === null) return false;
      // #4428: before the recipes land the cue is skipped, not queued: an sfx is timed to an
      // animation, so sounding late is worse than silence.
      const recipes = loadedSfx;
      if (recipes === null) {
        void loadSfx().then(setSfx).catch(() => {});
        return false;
      }
      const spec = recipes.SFX[id];
      const t = now();
      const delay = delayMs ?? 0;
      const logged = (): Extract<PlayedCue, { kind: "sfx" }> =>
        params === undefined
          ? { kind: "sfx", id, delayMs: delay, atMs: t }
          : { kind: "sfx", id, params: { ...params }, delayMs: delay, atMs: t };

      if (!running()) {
        pushLog({ ...logged(), suspended: true });
        return true;
      }

      const rapid = RAPID_SFX.has(id);
      // R3334000: a run's scheduled sound is guarded at the time it sounds; every other at the time it is sent.
      // R506: the alarm's beats may be sent two at once while hidden, each delayed to its second, so
      // they are guarded when each sounds; caller-scoped like #4682, others keep the send-time guard.
      const sounds = SCHEDULED_SFX.has(id) || options?.alarm === true || options?.guardWhenSounding === true ? t + delay : t;
      // NaN, for an id never guarded, is within no window.
      const last = lastSfxAt.get(id) ?? Number.NaN;
      if (Math.abs(sounds - last) < SFX_RETRIGGER_MS) return false;
      sfxEnds = sfxEnds.filter((end) => end > t);
      if (!rapid && sfxEnds.length >= SFX_MAX_VOICES) return false;

      const { ctx } = live;
      const cue = ctx.createGain();
      cue.gain.value = spec.gain * (params?.quiet === true ? QUIET_SFX_GAIN : 1) * trimOf(params);
      // R5633000: a scope's cues are tracked so close() can ramp the ones still sounding to silence.
      if (scope !== null) scope.cues.add(cue);
      const { input, extra } = sfxInput(live, params?.pan ?? 0);
      cue.connect(input);
      const lengthMs = spec.recipe(ctx, cue, ctx.currentTime + delay / 1000, params ?? {}) * 1000;

      // A field tap is a fidget surface: every tap sounds, even faster than the retrigger guard, and
      // its short voices stay out of the gameplay polyphony budget.
      if (!rapid) {
        lastSfxAt.set(id, sounds);
        sfxEnds.push(t + delay + lengthMs);
      }
      if (MUSIC_DUCK_SFX.includes(id) && sfxHeard()) duck(live, ctx.currentTime + delay / 1000, lengthMs / 1000);
      later(delay + lengthMs + DISCONNECT_GRACE_MS, () => {
        scope?.cues.delete(cue);
        extra?.disconnect();
        cue.disconnect();
      });
      pushLog(logged());
      return true;
    } catch {
      return false;
    }
  }

  /* card effects (R655) */

  /**
   * A card's effect for a hook. false: refused. null: accepted on a stopped context, nothing built.
   * Else each effect's gain node; R5188000's list plays EFFECT_SEQUENCE_GAP_MS apart, guarded by its first.
   */
  function startEffect(
    defId: string,
    hook: CardHook,
    delay: number,
    scope: ScopeRec | null = null,
  ): GainNode[] | null | false {
    try {
      const live = accepting();
      if (live === null) return false;
      const recipes = loadedSfx;
      if (
        recipes === null ||
        // Stryker disable next-line ConditionalExpression: false is equivalent, as effectsFor(null) throws into the catch, which refuses it too
        loadedLines === null
      ) {
        void loadSfx().then(setSfx).catch(() => {});
        return false;
      }
      // None for the hidden sentinel (voiceData.ts's entryFor).
      const found = effectsFor(loadedLines, defId, hook);
      const first = found[0];
      if (first === undefined) return false;
      const t = now();
      const logged = (name: string, delayMs: number): EffectEntry => ({ kind: "effect", defId, hook, effect: name, delayMs, atMs: t });

      if (!running()) {
        for (const { name } of found) pushLog({ ...logged(name, delay), suspended: true });
        return null;
      }

      const last = lastEffectAt.get(first.name) ?? Number.NaN;
      if (t - last < SFX_RETRIGGER_MS) return false;
      sfxEnds = sfxEnds.filter((end) => end > t);
      if (sfxEnds.length >= SFX_MAX_VOICES) return false;

      const { ctx, buses } = live;
      let at = delay;
      return found.map(({ name, effect }) => {
        const cue = ctx.createGain();
        cue.gain.value = recipes.SFX[effect.sfx].gain * effect.gain;
        // R5633000: tracked like playSfx's cues, so the scope that booked them can silence them.
        if (scope !== null) scope.cues.add(cue);
        cue.connect(buses.sfx);
        const startAt = ctx.currentTime + at / 1000;
        const pitch = effect.pitch * (1 + (random() * 2 - 1) * EFFECT_PITCH_JITTER);
        const lengthMs = recipes.renderSfx(effect.sfx, ctx, cue, startAt, effect.params ?? {}, pitch) * 1000;

        lastEffectAt.set(name, t);
        sfxEnds.push(t + at + lengthMs);
        if (sfxHeard()) duck(live, startAt, lengthMs / 1000);
        later(at + lengthMs + DISCONNECT_GRACE_MS, () => {
          scope?.cues.delete(cue);
          cue.disconnect();
        });
        pushLog(logged(name, at));
        at += Math.round(lengthMs) + EFFECT_SEQUENCE_GAP_MS;
        return cue;
      });
    } catch {
      return false;
    }
  }

  function playEffect(defId: string, hook: CardHook, delayMs?: number): boolean {
    return startEffect(defId, hook, delayMs ?? 0) !== false;
  }

  /** Fades out a pick-up's effects (their sources run on, silent, to their own ends). */
  function fadeEffect({ ctx }: Graph, cues: readonly GainNode[]): void {
    const t = ctx.currentTime;
    for (const cue of cues) {
      try {
        cue.gain.cancelScheduledValues(t);
        cue.gain.setTargetAtTime(0, t, VOICE_FADE_S / 3);
      } catch {
        // Already gone.
      }
    }
  }

  function playPickup(defId: string, scope: ScopeRec | null = null): boolean {
    try {
      const live = accepting();
      if (live === null) return false;
      if (defId === HIDDEN_DEF_ID) return false;
      if (
        loadedManifest === null ||
        // Stryker disable next-line ConditionalExpression: false is equivalent, as effectsFor(null) throws into the catch, which refuses it too
        loadedLines === null
      ) {
        return false;
      }
      const hasEffect = effectsFor(loadedLines, defId, "attack").length > 0;
      // R5188000: one line of an attack pool, by the engine's own cosmetic random (a single line draws nothing).
      const line = pickLine(loadedLines, defId, "attack", random) ?? "attack";
      const hasLine =
        voiceWanted() &&
        (Object.hasOwn(loadedManifest.files, voiceKey(defId, line)) || lineFor(loadedLines, defId, line) !== null);
      if (!hasEffect && !hasLine) return false;
      const t = now();
      if (lastPickupAt !== null && t - lastPickupAt < PICKUP_MIN_GAP_MS) return false;
      lastPickupAt = t;

      // The last pick-up's effect fades; its line goes unless this one's cuts in (no `speaking` flicker).
      if (pickupEffect !== null) fadeEffect(live, pickupEffect);
      pickupEffect = null;
      if (!hasLine && channel !== null && channel.line.priority === VOICE_PRIORITY.pickup) {
        cut(channel);
        startNext();
        notifySpeaking();
      }

      const effect = hasEffect ? startEffect(defId, "attack", 0, scope) : false;
      if (effect !== false) pickupEffect = effect;
      const voiced =
        hasLine && requestVoice(defId, line, hasEffect ? CARD_EFFECT_DELAY_MS : 0, VOICE_PRIORITY.pickup, scope);
      return effect !== false || voiced;
    } catch {
      return false;
    }
  }

  /* voice files */

  /** Where `key`'s recording is, or null for a line with none: the manifest's, or one that `addVoices` gave. */
  function fileOf(key: VoiceKey): string | null {
    const file = loadedManifest !== null && Object.hasOwn(loadedManifest.files, key) ? loadedManifest.files[key] : undefined;
    return file === undefined ? (added.get(key) ?? null) : voiceUrl(key, file.hash);
  }

  /** One request for a file; resolves null when it fails. */
  async function request(url: string): Promise<ArrayBuffer | null> {
    try {
      return await fetchBytes(url);
    } catch {
      return null;
    }
  }

  function fetchCached(key: VoiceKey): Promise<ArrayBuffer | null> {
    const cached = bytes.get(key);
    if (cached !== undefined) return cached;
    const url = fileOf(key);
    if (url === null) return Promise.resolve(null);
    // R9521000: a line the sweep is already downloading is joined, and its bytes are kept after all.
    const pending = dropping.get(key) ?? request(url);
    bytes.set(key, pending);
    // B51: a failed fetch is not kept (a flaky connection must not silence the line for the page).
    void pending.then((raw) => {
      if (raw === null && bytes.get(key) === pending) bytes.delete(key);
    });
    return pending;
  }

  function load(key: VoiceKey): Promise<AudioBuffer | null> {
    const cached = decoded.get(key);
    if (cached !== undefined) {
      decoded.delete(key);
      decoded.set(key, cached);
      return cached;
    }
    const c = ctx;
    let fetchFailed = false;
    const pending = (async (): Promise<AudioBuffer | null> => {
      try {
        const raw = await fetchCached(key);
        if (raw === null) fetchFailed = true;
        if (c === null || raw === null) return null;
        // decodeAudioData detaches what it is given, and the bytes stay cached for a re-decode.
        return await c.decodeAudioData(raw.slice(0));
      } catch {
        return null;
      }
    })();
    decoded.set(key, pending);
    // B51: a failed fetch is not kept here either, or the next load would return this null without fetching.
    void pending.then(() => {
      if (fetchFailed && decoded.get(key) === pending) decoded.delete(key);
    });
    while (decoded.size > VOICE_DECODED_MAX) {
      const oldest = decoded.keys().next().value;
      if (oldest === undefined) break;
      decoded.delete(oldest);
    }
    return pending;
  }

  /** R5284000: a line is heard only unmuted, with Voice lines on and master × voice above 0. */
  function voiceAudible(s: AudioSettings): boolean {
    return !s.muted && s.voiceOn && s.master * s.voice > 0;
  }

  function voiceWanted(): boolean {
    return voiceAudible(readAudioSettings());
  }

  /** R5284000: an effects-bus sound is heard only unmuted, with master × sfx above 0. */
  function sfxHeard(): boolean {
    const s = readAudioSettings();
    return !s.muted && s.master * s.sfx > 0;
  }

  /** Background loading runs only between bursts, and only for audible voice (B58). */
  function backgroundFree(): boolean {
    return !busy && !disposed && voiceWanted();
  }

  /** R9521000: shown cards become keys once the tables are in: every line of every hook, each pool's. */
  function queueShown(): void {
    if (loadedLines === null || loadedManifest === null) return;
    for (const defId of shownPending) {
      for (const key of cardVoiceKeys(loadedLines, defId)) {
        if (shownKeys.has(key) || !Object.hasOwn(loadedManifest.files, key)) continue;
        shownKeys.add(key);
        shownQueue.push(key);
      }
    }
    shownPending = [];
  }

  /**
   * R9521000: the next unseen line to sweep, left at its queue's head: a card the library names, then one
   * of a set in play, then any. Lines already asked for are taken off as they are met.
   */
  function peekUnseen(lines: UnseenLines): VoiceKey | undefined {
    const head = (queue: VoiceKey[] | undefined): VoiceKey | undefined => {
      if (queue === undefined) return undefined;
      let key = queue[0];
      while (key !== undefined && (unseenTried.has(key) || shownKeys.has(key) || bytes.has(key))) {
        queue.shift();
        key = queue[0];
      }
      return key;
    };
    for (const defId of nextCards) {
      const key = head(lines.byCard.get(lookIdOf(defId)));
      if (key !== undefined) return key;
      nextCards.delete(defId);
    }
    for (const set of setsSeen) {
      const key = head(lines.bySet.get(set));
      if (key !== undefined) return key;
    }
    return head(lines.all);
  }

  /** Holds one of the sweep's slots until `pending` settles (it never rejects), then fills it again. */
  function occupy(pending: Promise<unknown>): void {
    prefetchInFlight += 1;
    void pending.then(() => {
      prefetchInFlight -= 1;
      pumpPrefetch();
    });
  }

  /** R9521000: a shown card's next line, kept like a played one. false once none is queued. */
  function fetchShown(): boolean {
    let key = shownQueue.shift();
    while (key !== undefined) {
      const joined = dropping.has(key);
      if (!bytes.has(key)) {
        const pending = fetchCached(key);
        // One already downloading holds its slot; joining it only marks it kept.
        if (!joined) {
          occupy(pending);
          return true;
        }
      }
      key = shownQueue.shift();
    }
    return false;
  }

  /** R9521000: one unseen line, downloaded for the browser's cache and then let go. false when the sweep is done. */
  function fetchUnseen(manifest: VoiceManifest): boolean {
    if (unseenSpent || !sweepUnseen) return false;
    unseen ??= unseenLines(manifest);
    const key = peekUnseen(unseen);
    const file = key === undefined ? undefined : manifest.files[key];
    if (key === undefined || file === undefined) return false;
    if (unseenBytes + file.bytes > VOICE_PREFETCH_MAX_BYTES) {
      unseenSpent = true;
      return false;
    }
    unseenBytes += file.bytes;
    unseenTried.add(key);
    const pending = request(voiceUrl(key, file.hash));
    dropping.set(key, pending);
    occupy(pending.then(() => dropping.delete(key)));
    return true;
  }

  function pumpPrefetch(): void {
    if (!sweeping || loadedManifest === null) return;
    queueShown();
    while (prefetchInFlight < VOICE_PREFETCH_CONCURRENCY && !saveData() && backgroundFree()) {
      if (!fetchShown() && !fetchUnseen(loadedManifest)) return;
    }
  }

  /** After the first preload (not under save-data): fetch the lines that may be needed, a few at a time (R9521000). */
  function schedulePrefetch(): void {
    if (prefetchScheduled || loadedManifest === null || saveData()) return;
    prefetchScheduled = true;
    later(VOICE_PREFETCH_DELAY_MS, () => {
      sweeping = true;
      pumpPrefetch();
    });
  }

  function showCards(cards: ShownCards): void {
    try {
      if (disposed) return;
      for (const defId of cards.shown) {
        if (defId === HIDDEN_DEF_ID || shownCards.has(defId)) continue;
        shownCards.add(defId);
        shownPending.push(defId);
      }
      for (const defId of cards.next) nextCards.add(defId);
      for (const set of cards.sets) setsSeen.add(set);
      sweepUnseen = cards.unseen !== false;
      pumpPrefetch();
    } catch {
      // Background loading is best effort.
    }
  }

  /* voice channel */

  function notifySpeaking(): void {
    const held = channel !== null;
    if (held === spoke) return;
    spoke = held;
    for (const listener of [...speakingListeners]) {
      try {
        listener();
      } catch {
        // A throwing subscriber must not stop the others, or the engine.
      }
    }
  }

  /** Every write to the channel goes through here, so `speaking` never misses a change. */
  function setChannel(next: VoiceChannel | null): void {
    channel = next;
    notifySpeaking();
  }

  function voiceBusy(): boolean {
    if (channel === null) return false;
    if (channel.until !== null && now() >= channel.until) {
      setChannel(null);
      return false;
    }
    return true;
  }

  function release(ch: VoiceChannel): void {
    if (channel !== ch) return;
    // Before the next line starts, so its own dip is not the one lifted.
    liftDips(ch);
    // Held across the hand-over: the next waiting line takes the channel before anyone is told.
    channel = null;
    startNext();
    notifySpeaking();
  }

  function finish(ch: VoiceChannel, outcome: VoiceOutcome): void {
    setOutcome(ch.line, outcome);
    release(ch);
  }

  /** `keepDips`: a cut-in's new line books its own dips, so the music does not rise in between. */
  function cut(ch: VoiceChannel, keepDips = false): void {
    if (channel !== ch) return;
    if (!keepDips) liftDips(ch);
    else if (ch.musicDip !== null) ch.musicDip.orphan = true;
    // Not `setChannel`: `begin` or `silenceVoice` reports next, so a cut-in never flickers `speaking`.
    channel = null;
    if (ch.phase === "loading" || ch.phase === "waiting") setOutcome(ch.line, "dropped");
    try {
      ch.stop?.();
    } catch {
      // Already stopped.
    }
  }

  function silenceVoice(): void {
    if (channel !== null) cut(channel);
    for (const line of waiting) setOutcome(line, "dropped");
    waiting = [];
    waitingForTables = [];
    notifySpeaking();
  }

  function cutsIn(rank: VoicePriority, held: VoicePriority): boolean {
    // R655: a pick-up answers the viewer's own hand, so it also cuts off the last pick-up's line.
    return rank > held || rank === VOICE_PRIORITY.pickup;
  }

  /** The waiting line to start next: the most important, then the oldest; stale ones are dropped. */
  function startNext(): void {
    // A hidden-page timer must not take the channel; the visible pass pumps the queue.
    if (accepting() === null) return;
    if (channel !== null || waiting.length === 0) return;
    const t = now();
    const fresh: VoiceLine[] = [];
    for (const line of waiting) {
      if (t - line.requestedAt > VOICE_QUEUE_WAIT_MS) setOutcome(line, "late");
      else fresh.push(line);
    }
    let best: VoiceLine | undefined;
    for (const line of fresh) if (best === undefined || line.priority > best.priority) best = line;
    waiting = fresh.filter((line) => line !== best);
    if (best !== undefined) begin(best);
  }

  function speakNow(ch: VoiceChannel): void {
    if (channel !== ch || disposed) return;
    // The context stopped since: drop it rather than act on a frozen clock.
    if (!running()) {
      finish(ch, "suspended");
      return;
    }
    const settings = readAudioSettings();
    const spoken = ch.line.spoken;
    if (spoken === null || speech === null || !voiceAudible(settings)) {
      finish(ch, "failed");
      return;
    }
    ch.phase = "speaking";
    ch.until = now() + VOICE_SPEECH_MAX_MS;
    ch.stop = () => {
      speech.cancel();
    };
    setOutcome(ch.line, "speech");
    const startAt = ch.graph.ctx.currentTime;
    dropOrphanDips();
    ch.musicDip = duck(ch.graph, startAt, VOICE_SPEECH_MAX_MS / 1000);
    duckSfx(ch.graph, startAt, VOICE_SPEECH_MAX_MS / 1000);
    ch.sfxDipped = true;
    later(VOICE_SPEECH_MAX_MS, () => release(ch));
    const volume = Math.min(1, Math.max(0, settings.master * settings.voice));
    try {
      speech.speak(
        spoken.text,
        { pitch: spoken.persona.web.pitch, rate: spoken.persona.web.rate, volume },
        () => release(ch),
      );
    } catch {
      finish(ch, "failed");
    }
  }

  function speakAfter(ch: VoiceChannel, waitMs: number): void {
    ch.phase = "waiting";
    if (waitMs <= 0) speakNow(ch);
    else later(waitMs, () => speakNow(ch));
  }

  function startFile(ch: VoiceChannel, buffer: AudioBuffer): void {
    const { ctx: c, buses } = ch.graph;
    const line = ch.line;
    const source = c.createBufferSource();
    source.buffer = buffer;
    const trim = c.createGain();
    trim.gain.value = line.spoken?.persona.gain ?? 1;
    source.connect(trim);
    trim.connect(buses.voice);
    const span = audibleSpan(buffer);
    const startAt = Math.max(c.currentTime, line.requestCtxTime + line.delayMs / 1000);
    const lengthMs = Math.max(0, (startAt - c.currentTime) * 1000) + span.lengthS * 1000;
    ch.phase = "playing";
    ch.until = now() + lengthMs;
    ch.stop = () => {
      const t = c.currentTime;
      trim.gain.cancelScheduledValues(t);
      trim.gain.setTargetAtTime(0, t, ch.fadeS / 3);
      source.stop(Math.max(startAt, t) + ch.fadeS);
    };
    source.onended = () => {
      release(ch);
      try {
        trim.disconnect();
      } catch {
        // Already gone.
      }
    };
    source.start(startAt, span.offsetS, span.lengthS);
    dropOrphanDips();
    ch.musicDip = duck(ch.graph, startAt, span.lengthS);
    duckSfx(ch.graph, startAt, span.lengthS);
    ch.sfxDipped = true;
    setOutcome(line, "file");
    later(lengthMs, () => release(ch));
  }

  function onLoaded(ch: VoiceChannel, buffer: AudioBuffer | null): void {
    if (channel !== ch || ch.phase !== "loading" || disposed) return;
    // Never start on a stopped context: it would play as a backlog burst on resume.
    if (!running()) {
      finish(ch, "suspended");
      return;
    }
    const elapsed = now() - ch.since;
    if (elapsed > VOICE_LATE_MS) {
      finish(ch, "late");
      return;
    }
    if (buffer === null) {
      speakAfter(ch, ch.line.requestedAt + ch.line.delayMs - now());
      return;
    }
    startFile(ch, buffer);
  }

  function begin(line: VoiceLine): void {
    const live = accepting();
    if (live === null) return;
    const ch: VoiceChannel = {
      line,
      graph: live,
      phase: line.hasFile ? "loading" : "waiting",
      since: now(),
      until: null,
      stop: null,
      fadeS: VOICE_FADE_S,
      musicDip: null,
      sfxDipped: false,
    };
    setChannel(ch);
    if (line.hasFile) {
      later(VOICE_LATE_MS, () => {
        if (channel === ch && ch.phase === "loading") finish(ch, "late");
      });
      void load(line.key).then((buffer) => onLoaded(ch, buffer));
    } else {
      speakAfter(ch, line.requestedAt + line.delayMs - now());
    }
  }

  function queueOrPlayVoice(
    defId: string,
    lineKind: PlayableLineKind,
    delay: number,
    rank: VoicePriority,
    t: number,
    requestCtxTime: number,
    scope: ScopeRec | null = null,
  ): boolean {
    if (scope !== null && scope.closed) return false;
    if (loadedLines === null || loadedManifest === null) {
      waitingForTables.push({
        defId,
        lineKind,
        delayMs: delay,
        priority: rank,
        requestedAt: t,
        scope,
      });
      void loadSoundTables().then(onTablesLoaded).catch(() => {});
      return true;
    }
    const key = voiceKey(defId, lineKind);
    const hasFile = fileOf(key) !== null;
    const spoken = lineFor(loadedLines, defId, lineKind);
    if (!hasFile && spoken === null) return false;

    const entry = (outcome: VoiceOutcome): VoiceEntry => ({
      kind: "voice",
      defId,
      line: lineKind,
      delayMs: delay,
      atMs: t,
      outcome,
      priority: rank,
    });

    if (!running()) {
      pushLog(entry("suspended"));
      return true;
    }

    // Where the line goes: the free channel, over a less important line, or into the queue.
    const busy = voiceBusy();
    let displaced: VoiceLine | undefined;
    if (busy && channel !== null && !cutsIn(rank, channel.line.priority) && waiting.length >= VOICE_QUEUE_MAX) {
      for (const w of waiting) if (displaced === undefined || w.priority < displaced.priority) displaced = w;
      if (displaced === undefined || displaced.priority >= rank) return false;
    }

    const line: VoiceLine = {
      entry: entry("pending"),
      key,
      spoken,
      hasFile,
      priority: rank,
      requestedAt: t,
      requestCtxTime,
      delayMs: delay,
      scope,
    };
    pushLog(line.entry);
    // Start fetching now, so a line that waits in the queue is decoded by its turn.
    if (hasFile) void load(key);

    if (!busy) {
      begin(line);
    } else if (channel !== null && cutsIn(rank, channel.line.priority)) {
      cut(channel, true);
      begin(line);
    } else {
      if (displaced !== undefined) {
        setOutcome(displaced, "dropped");
        waiting = waiting.filter((w) => w !== displaced);
      }
      waiting.push(line);
    }
    return true;
  }

  function playVoice(defId: string, lineKind: PlayableLineKind, delayMs?: number, priority?: VoicePriority): boolean {
    return requestVoice(defId, lineKind, delayMs, priority, null);
  }

  /** R5284000, R5633000: scoped and unscoped lines pass the same guards. */
  function requestVoice(
    defId: string,
    lineKind: PlayableLineKind,
    delayMs: number | undefined,
    priority: VoicePriority | undefined,
    scope: ScopeRec | null,
  ): boolean {
    try {
      if (accepting() === null) return false;
      if (!voiceWanted()) return false;
      if (defId === HIDDEN_DEF_ID) return false;
      const delay = delayMs ?? 0;
      const rank = priority ?? VOICE_PRIORITY.play;
      // accepting() holds a context.
      return queueOrPlayVoice(defId, lineKind, delay, rank, now(), ctx!.currentTime, scope);
    } catch {
      return false;
    }
  }

  function preloadVoices(keys: readonly VoiceKey[]): void {
    try {
      if (disposed) return;
      if (!voiceWanted()) return;
      if (ctx === null) {
        // Locked (B1): hold the keys in memory without fetching, so unlock() fetches them.
        heldPreload = [...keys];
        return;
      }
      if (loadedManifest === null) {
        heldPreload = [...keys];
        void loadSoundTables().then(onTablesLoaded).catch(() => {});
        return;
      }
      if (busy) {
        heldPreload = [...keys];
        return;
      }
      let started = 0;
      for (const key of keys) {
        if (fileOf(key) === null) continue;
        if (decoded.has(key)) {
          load(key); // a cache hit: only marks it recently used
          continue;
        }
        if (started >= VOICE_PRELOAD_MAX) continue;
        void load(key);
        started += 1;
      }
      if (running()) schedulePrefetch();
    } catch {
      // Preloading is best effort.
    }
  }

  function addVoices(files: ReadonlyMap<VoiceKey, string>): void {
    for (const [key, url] of files) added.set(key, url);
  }

  /** Runs the preload that was held, if any; preloadVoices holds it again while it still cannot run. */
  function runHeldPreload(): void {
    const held = heldPreload;
    heldPreload = null;
    // Stryker disable next-line ConditionalExpression: true is equivalent, as preloadVoices(null) throws inside its own try before it changes anything (false: the B58 held-preload tests)
    if (held !== null) preloadVoices(held);
  }

  function setBusy(next: boolean): void {
    try {
      if (busy === next) return;
      busy = next;
      if (busy || disposed) return;
      runHeldPreload();
      pumpPrefetch();
    } catch {
      // Background loading is best effort.
    }
  }

  /* board scopes (R5633000) */

  /**
   * A leaving board cuts the lines and effects it started, as it cuts its intro and sting (R1351,
   * R3332002): fades its speaking line, drops the rest as `dropped`, silences its cues. Unscoped ones stay.
   */
  function closeScope(rec: ScopeRec): void {
    if (rec.closed) return;
    rec.closed = true;
    scopes.delete(rec);
    if (channel !== null && channel.line.scope === rec) {
      channel.fadeS = SCOPE_CLOSE_FADE_S;
      cut(channel);
    }
    for (const line of waiting) if (line.scope === rec) setOutcome(line, "dropped");
    waiting = waiting.filter((line) => line.scope !== rec);
    // queueOrPlayVoice refuses a closed scope's waiting lines when the tables land.
    if (ctx !== null) {
      const t = ctx.currentTime;
      for (const cue of [...rec.cues]) {
        try {
          cue.gain.cancelScheduledValues(t);
          cue.gain.setTargetAtTime(0, t, SCOPE_CLOSE_FADE_S / 3);
        } catch {
          // Already gone.
        }
      }
      const cues = [...rec.cues];
      later(SCOPE_CLOSE_FADE_S * 1000 + DISCONNECT_GRACE_MS, () => {
        for (const cue of cues) {
          try {
            cue.disconnect();
          } catch {
            // Already gone.
          }
          // Stryker disable next-line CallExpression: only frees the node; a closed scope's set is never read again (closeScope returns at rec.closed, guarded refuses every play)
          rec.cues.delete(cue);
        }
      });
    } else {
      rec.cues.clear();
    }
    startNext();
    notifySpeaking();
  }

  function scope(): AudioScope {
    const rec: ScopeRec = { id: nextScopeId++, closed: false, cues: new Set<GainNode>() };
    scopes.add(rec);
    const guarded = <T>(run: () => T, fallback: T): T => {
      if (rec.closed || disposed) return fallback;
      return run();
    };
    return {
      playSfx: (id, params, delayMs, options) =>
        guarded(() => playSfx(id, params, delayMs, options, rec), false),
      playVoice: (defId, line, delayMs, priority) => guarded(() => requestVoice(defId, line, delayMs, priority, rec), false),
      playEffect: (defId, hook, delayMs) => guarded(() => startEffect(defId, hook, delayMs ?? 0, rec) !== false, false),
      playPickup: (defId) => guarded(() => playPickup(defId, rec), false),
      state: () => state(),
      close: () => {
        try {
          closeScope(rec);
        } catch {
          // Sound is never worth an error boundary.
        }
      },
    };
  }

  /* lifetime */

  function dispose(): void {
    if (disposed) return;
    disposed = true;
    for (const rec of [...scopes]) {
      try {
        closeScope(rec);
      } catch {
        // A scope that cannot close is not what dispose is about.
      }
    }
    for (const id of timers) clearTimeout(id);
    // Stryker disable next-line CallExpression: only frees the ids, each cleared above; dispose returns at `disposed` before it could read them again
    timers.clear();
    unsubscribeLifecycle?.();
    // Stryker disable next-line CallExpression: only frees the listener; one left behind only sets loadedSfx, which nothing reads after dispose (accepting())
    unsubscribeSfx();
    unsubscribe?.();
    unsubscribe = null;
    if (channel?.phase === "speaking") {
      try {
        // Stryker disable next-line OptionalChaining: a line is "speaking" only through speakNow, which fails it when speech is null
        speech?.cancel();
      } catch {
        // Nothing to stop.
      }
    }
    setChannel(null);
    // Stryker disable next-line CallExpression: setChannel(null) told them last, and after dispose begin() refuses (accepting()), so the channel never changes again
    speakingListeners.clear();
    stateListeners.clear();
    // Stryker disable next-line ArrayDeclaration: after dispose no line leaves the queue (startNext returns at accepting()), and a scope made later matches none
    waiting = [];
    heldPreload = null;
    // Stryker disable next-line ConditionalExpression: true is equivalent, as a null ctx's close() throws into the catch below, which drops it as it drops a closed one (false: the dispose tests)
    if (ctx !== null) {
      try {
        void ctx.close().catch(() => {});
      } catch {
        // Already closed.
      }
    }
  }

  const unsubscribeLifecycle = lifecycle?.subscribe(() => onLifecycle(lifecycle)) ?? null;

  return {
    state,
    unlock,
    playSfx,
    playVoice,
    playEffect,
    scope,
    playPickup,
    preloadVoices,
    addVoices,
    showCards,
    setBusy,
    log: () => entries.slice(),
    clearLog: () => {
      entries = [];
    },
    contextsCreated: () => created,
    // No side effect: a React snapshot reads it during render. A finished line's own timer releases it.
    speaking: () => channel !== null,
    subscribeSpeaking: (listener) => {
      speakingListeners.add(listener);
      return () => {
        speakingListeners.delete(listener);
      };
    },
    musicOutput: () =>
      graph === null || disposed ? null : { context: graph.ctx, input: graph.buses.music },
    // R3332002, R4512000: closed while the page is hidden.
    sfxOutput: () =>
      graph === null || disposed || visibility() === "hidden" ? null : { context: graph.ctx, input: graph.buses.sfx },
    // R4512000: closed while the page is hidden.
    crowdOutput: () =>
      graph === null || disposed || visibility() === "hidden" ? null : { context: graph.ctx, crowd: graph.buses.crowd },
    subscribeState: (listener) => {
      stateListeners.add(listener);
      return () => {
        stateListeners.delete(listener);
      };
    },
    dispose,
  };
}

// The singleton

let singleton: AudioEngine | null = null;

/** The module singleton every hook and component uses; created on first call with default options. */
export function getAudioEngine(): AudioEngine {
  if (singleton === null) singleton = createAudioEngine();
  return singleton;
}

/** Replace (or with null, drop) the singleton. Tests only. */
export function setAudioEngineForTests(engine: AudioEngine | null): void {
  singleton = engine;
}
