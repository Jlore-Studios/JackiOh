// The Web Audio engine (docs/polish/2-sound.md, "engine.ts"; B1–B11, B46–B53), created in a user gesture
// for autoplay. Music ducks under voice and some effects (R631); voice ducks effects; lane cues pan (R669).
// Nothing is scheduled on an inactive context: its frozen clock would start every cue on resume.
// `setBusy(true)` holds background voice work during animation (B58), avoiding R82's delayed auto-ended
// turn; requested lines are never held. Card effects (R655) guard by bank name; a hook's list plays in order
// (R5188000). `playPickup` plays the effect, then a priority line after CARD_EFFECT_DELAY_MS; a nearby
// repeat does nothing, a later one fades the prior effect. Through a board's scope (R5633000) both are the board's.
function stryNS_9fa48() {
  var g = typeof globalThis === 'object' && globalThis && globalThis.Math === Math && globalThis || new Function("return this")();
  var ns = g.__stryker__ || (g.__stryker__ = {});
  if (ns.activeMutant === undefined && g.process && g.process.env && g.process.env.__STRYKER_ACTIVE_MUTANT__) {
    ns.activeMutant = g.process.env.__STRYKER_ACTIVE_MUTANT__;
  }
  function retrieveNS() {
    return ns;
  }
  stryNS_9fa48 = retrieveNS;
  return retrieveNS();
}
stryNS_9fa48();
function stryCov_9fa48() {
  var ns = stryNS_9fa48();
  var cov = ns.mutantCoverage || (ns.mutantCoverage = {
    static: {},
    perTest: {}
  });
  function cover() {
    var c = cov.static;
    if (ns.currentTestId) {
      c = cov.perTest[ns.currentTestId] = cov.perTest[ns.currentTestId] || {};
    }
    var a = arguments;
    for (var i = 0; i < a.length; i++) {
      c[a[i]] = (c[a[i]] || 0) + 1;
    }
  }
  stryCov_9fa48 = cover;
  cover.apply(null, arguments);
}
function stryMutAct_9fa48(id) {
  var ns = stryNS_9fa48();
  function isActive(id) {
    if (ns.activeMutant === id) {
      if (ns.hitCount !== void 0 && ++ns.hitCount > ns.hitLimit) {
        throw new Error('Stryker: Hit count limit reached (' + ns.hitCount + ')');
      }
      return true;
    }
    return false;
  }
  stryMutAct_9fa48 = isActive;
  return isActive(id);
}
import { CARD_EFFECT_DELAY_MS, EFFECT_PITCH_JITTER, EFFECT_SEQUENCE_GAP_MS, GAIN_SMOOTHING_S, HIDDEN_DEF_ID, LOG_LIMIT, MUSIC_DUCK_ATTACK_TC_S, MUSIC_DUCK_GAIN, MUSIC_DUCK_RELEASE_TC_S, MUSIC_DUCK_SFX, PICKUP_MIN_GAP_MS, QUIET_SFX_GAIN, RAPID_SFX, SCHEDULED_SFX, SCOPE_CLOSE_FADE_S, SFX_DUCK_ATTACK_TC_S, SFX_DUCK_RELEASE_TC_S, SFX_MAX_VOICES, SFX_RETRIGGER_MS, SFX_VOICE_DUCK_GAIN, VOICE_DECODED_MAX, VOICE_FADE_S, VOICE_LATE_MS, VOICE_PREFETCH_CONCURRENCY, VOICE_PREFETCH_DELAY_MS, VOICE_PRELOAD_MAX, VOICE_PRIORITY, VOICE_QUEUE_MAX, VOICE_QUEUE_WAIT_MS, VOICE_SPEECH_MAX_MS, VOICE_TRIM_LEAD_S, VOICE_TRIM_TAIL_S, VOICE_TRIM_THRESHOLD } from "./constants.ts";
import { buildMix, mixLevels, type Mix } from "./mix.ts";
import { readAudioSettings, subscribeAudioSettings } from "./settings.ts";
import { loadSfx, onSfxLoaded, sfxNow, type SfxRecipes } from "./sfxLoader.ts";
import type { AudioEngine, AudioScope, AudioSettings, AudioState, CardAudioTable, CardHook, Persona, PlaySfxOptions, PlayedCue, SfxId, SfxParams, VoiceKey, PlayableLineKind, VoiceManifest, VoiceOutcome, VoicePriority } from "./types.ts";
import { effectsFor, lineFor, pickLine, voiceKey, voiceUrl } from "./voiceData.ts";
import { loadSoundTables, onSoundTablesLoaded, soundTablesNow, type SoundTables } from "./soundTablesLoader.ts";
import { savingData } from "../net/saveData.ts";
export type SpeechPort = {
  speak(text: string, voice: {
    pitch: number;
    rate: number;
    volume: number;
  }, onEnd: () => void): void;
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
    }
  };
}
export type LifecyclePort = {
  visible(): boolean;
  subscribe(listener: () => void): () => void;
};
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
    }
  };
}
export type AudioEngineOptions = {
  /** null = unsupported. Default: window.AudioContext ?? window.webkitAudioContext, else null. */
  createContext?: (() => AudioContext) | null;
  /** null = no lifecycle tracking. Default: browserLifecycle(). */
  lifecycle?: LifecyclePort | null;
  speech?: SpeechPort | null; // default browserSpeechPort()
  fetchBytes?: (url: string) => Promise<ArrayBuffer>; // default fetch; rejects on !ok
  now?: () => number; // ms; default performance.now()
  visibility?: () => DocumentVisibilityState; // default document.visibilityState ("visible" without a document)
  lines?: CardAudioTable; // default loaded tables
  manifest?: VoiceManifest; // default loaded tables
  saveData?: () => boolean; // default shared savingData() (R4316000); tests pass an explicit port
  random?: () => number; // [0, 1); an effect's pitch variation (R655); default Math.random
};

// Defaults

/** How long after a cue's last sample its gain node is disconnected. */
const DISCONNECT_GRACE_MS = 250;
function defaultContextFactory(): (() => AudioContext) | null {
  const w = window as unknown as {
    AudioContext?: typeof AudioContext;
    webkitAudioContext?: typeof AudioContext;
  };
  const Ctor = w.AudioContext ?? w.webkitAudioContext;
  if (Ctor === undefined) return null;
  return () => new Ctor();
}

/** A sound file's bytes; a refusal throws naming `what` ("audio" or "music"). */
export async function fetchAudioBytes(url: string, what: string = "audio"): Promise<ArrayBuffer> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${what}: GET ${url} answered ${response.status}`);
  return response.arrayBuffer();
}
function defaultNow(): number {
  return performance.now();
}
function defaultVisibility(): DocumentVisibilityState {
  return document.visibilityState;
}

/** R3346000: a cue's own trim (`SfxParams.gain`), clamped to [0, 1]; 1 when it has none. */
function trimOf(params: SfxParams | undefined): number {
  const gain = params?.gain;
  return gain !== undefined && Number.isFinite(gain) ? Math.min(1, Math.max(0, gain)) : 1;
}

// A rendered line's audible span

type Span = {
  offsetS: number;
  lengthS: number;
};
const spans = new WeakMap<AudioBuffer, Span>();

/** Where a line's speech starts and ends: `say`'s padding and AAC priming would hold the channel for nothing. Silent buffers play whole. */
export function audibleSpan(buffer: AudioBuffer): Span {
  const cached = spans.get(buffer);
  if (cached !== undefined) return cached;
  const whole: Span = {
    offsetS: 0,
    lengthS: buffer.duration
  };
  let span = whole;
  try {
    const data = buffer.getChannelData(0);
    let first = -1;
    let last = -1;
    for (let i = 0; i < data.length; i += 1) {
      if (Math.abs(data[i] ?? 0) > VOICE_TRIM_THRESHOLD) {
        if (first < 0) first = i;
        last = i;
      }
    }
    if (first >= 0) {
      const rate = buffer.sampleRate;
      const offsetS = Math.max(0, first / rate - VOICE_TRIM_LEAD_S);
      const endS = Math.min(buffer.duration, (last + 1) / rate + VOICE_TRIM_TAIL_S);
      if (endS > offsetS) span = {
        offsetS,
        lengthS: endS - offsetS
      };
    }
  } catch {
    span = whole;
  }
  spans.set(buffer, span);
  return span;
}

// The engine

type VoiceEntry = Extract<PlayedCue, {
  kind: "voice";
}>;
type EffectEntry = Extract<PlayedCue, {
  kind: "effect";
}>;
type Spoken = {
  text: string;
  persona: Persona;
} | null;

/** R5633000: one board's open handle. `cues` holds every effect cue it booked that has not finished. */
type ScopeRec = {
  id: number;
  closed: boolean;
  cues: Set<GainNode>;
};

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
  phase: "loading" | "waiting" | "playing" | "speaking";
  /** now() when it took the channel, in ms. */
  since: number;
  /** now() at which the channel frees itself, once the line's length is known. */
  until: number | null;
  /** Cuts the line short (fades and stops its source, or cancels the speech). */
  stop: (() => void) | null;
  /** R5633000: VOICE_FADE_S, or SCOPE_CLOSE_FADE_S on scope close. */
  fadeS: number;
  /** The music dip this line booked (R631), null until it books one or once it is lifted. */
  musicDip: Dip | null;
  /** Whether this line holds the effects' dip (R669); cleared once it is lifted. */
  sfxDipped: boolean;
};

/** A music dip's span in context seconds; `duck` keeps the live ones so a lift can rebuild the rest. */
type Dip = {
  start: number;
  end: number;
};

/** The concrete browser engine exposes the crowd bus; generic test sinks remain plain AudioEngine. */
export type MatchFeelAudioEngine = AudioEngine & {
  crowdOutput(): {
    context: AudioContext;
    crowd: AudioNode;
  } | null;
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
    requestCtxTime: number;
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
      queueOrPlayVoice(item.defId, item.lineKind, item.delayMs, item.priority, item.requestedAt, ctx !== null ? ctx.currentTime : item.requestCtxTime, item.scope);
    }
    if (heldPreload !== null) {
      const held = heldPreload;
      heldPreload = null;
      preloadVoices(held);
    }
  }
  function setSfx(recipes: SfxRecipes): void {
    if (disposed) return;
    if (loadedSfx === null) loadedSfx = recipes;
  }
  onSoundTablesLoaded(onTablesLoaded);
  void loadSoundTables().catch(() => {});
  const unsubscribeSfx = onSfxLoaded(setSfx);
  void loadSfx().catch(() => {});
  let ctx: AudioContext | null = null;
  let buses: Mix | null = null;
  let created = 0;
  let broken = false;
  let disposed = false;
  let unsubscribe: (() => void) | null = null;
  let entries: PlayedCue[] = [];
  const lastSfxAt = new Map<SfxId, number>();
  const lastEffectAt = new Map<string, number>();
  let sfxEnds: number[] = [];
  let lastPickupAt: number | null = null;
  let pickupEffect: GainNode[] | null = null;
  /** Compressed bytes per key, for the page's lifetime (a failed fetch is kept as null). */
  const bytes = new Map<VoiceKey, Promise<ArrayBuffer | null>>();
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
  let musicDips: Dip[] = [];
  /** Music dips of lines a cut-in replaced: kept until the new line books its own, then dropped. */
  let orphanDips: Dip[] = [];
  /** R669: the context time the effects' duck under a voice line lets go at. */
  let sfxDuckUntil = 0;
  let waiting: VoiceLine[] = [];
  let prefetchScheduled = false;
  /** Keys left to prefetch; null until VOICE_PREFETCH_DELAY_MS after scheduling. */
  let prefetchRest: VoiceKey[] | null = null;
  let prefetchInFlight = 0;
  /** The board is animating (setBusy): background voice work waits. */
  let busy = false;
  /** The newest preload asked for while busy. */
  let heldPreload: VoiceKey[] | null = null;
  const timers = new Set<ReturnType<typeof setTimeout>>();
  function later(ms: number, fn: () => void): void {
    const id = setTimeout(() => {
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
    if (factory === null || broken) return "unsupported";
    if (disposed) return "closed";
    if (ctx === null) return "locked";
    const s: string = ctx.state;
    if (s === "running" || s === "suspended" || s === "closed") return s;
    // Safari's "interrupted", or anything newer: not playing, and a gesture may resume it.
    return "suspended";
  }

  /** Only a running context advances its clock, so only then may anything be scheduled on it. */
  function running(): boolean {
    return ctx !== null && ctx.state === "running";
  }

  /* graph */

  function applySettings(s: AudioSettings): void {
    if (ctx === null || buses === null || disposed) return;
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
    const make = factory;
    if (make === null) return;
    try {
      ctx = make();
    } catch {
      broken = true;
      ctx = null;
      return;
    }
    created += 1;
    buses = buildMix(ctx, readAudioSettings());
    unsubscribe = subscribeAudioSettings(applySettings);
    notifyState();
  }

  /** Tears down a context the OS closed while the page was hidden, ready for a rebuild. */
  function teardownClosed(): void {
    unsubscribe?.();
    unsubscribe = null;
    silenceVoice();
    duckUntil = 0;
    musicDips = [];
    orphanDips = [];
    sfxDuckUntil = 0;
    sfxEnds = [];
    // The decoded voice buffers belong to the dead context; the compressed bytes stay cached.
    decoded.clear();
    ctx = null;
    buses = null;
  }
  function unlock(): void {
    if (factory === null || broken || disposed) return;
    void loadSoundTables().then(onTablesLoaded).catch(() => {});
    // #4428: the first gesture is the backstop that starts the recipes no earlier kick did.
    void loadSfx().then(setSfx).catch(() => {});
    if (ctx !== null && ctx.state === "closed") teardownClosed();
    if (ctx === null) createFresh();
    if (ctx === null || ctx.state === "running") return;
    try {
      void ctx.resume().then(notifyState, () => {});
    } catch {
      // resume() on a closed context throws in some browsers; the gesture carries on.
    }
    playSilentFrame(ctx);
  }
  function onLifecycle(): void {
    try {
      if (disposed) return;
      if (lifecycle === null || !lifecycle.visible()) {
        silenceVoice();
        return;
      }
      if (factory !== null && ctx !== null && ctx.state === "closed") {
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
  function duck(startAt: number, lengthS: number): Dip | null {
    if (ctx === null || buses === null || !readAudioSettings().duckMusic) return null;
    const gain = buses.musicDuck.gain;
    const now0 = ctx.currentTime;
    const t = Math.max(now0, startAt);
    const dip: Dip = {
      start: t,
      end: t + lengthS
    };
    musicDips = musicDips.filter(d => d.end > now0);
    musicDips.push(dip);
    duckUntil = Math.max(duckUntil, dip.end);
    gain.cancelScheduledValues(t);
    gain.setTargetAtTime(MUSIC_DUCK_GAIN, t, MUSIC_DUCK_ATTACK_TC_S);
    gain.setTargetAtTime(1, duckUntil, MUSIC_DUCK_RELEASE_TC_S);
    return dip;
  }

  /** R631: the new line of a cut-in has booked its own dip, so the cut line's no longer holds the music down. */
  function dropOrphanDips(): void {
    if (orphanDips.length === 0) return;
    const gone = orphanDips;
    orphanDips = [];
    musicDips = musicDips.filter(d => !gone.includes(d));
    duckUntil = musicDips.reduce((m, d) => Math.max(m, d.end), 0);
  }

  /**
   * R631, R669: a line cut or ended before its planned end lets go of the dips it booked. The effects'
   * dip is the voice's alone, so it lifts at once; the music's lifts at the latest end another sound
   * (a sting, a card effect) still needs, and not at all while one is due.
   */
  function liftDips(ch: VoiceChannel): void {
    const c = ctx;
    const b = buses;
    const own = ch.musicDip;
    const hadSfx = ch.sfxDipped;
    ch.musicDip = null;
    ch.sfxDipped = false;
    if (c === null || b === null) return;
    const t = c.currentTime;
    if (hadSfx) {
      const gain = b.sfxDuck.gain;
      gain.cancelScheduledValues(t);
      gain.setTargetAtTime(1, t, SFX_DUCK_RELEASE_TC_S);
      sfxDuckUntil = t;
    }
    if (own === null) return;
    musicDips = musicDips.filter(d => d !== own && d.end > t);
    const gain = b.musicDuck.gain;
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
  function duckSfx(startAt: number, lengthS: number): void {
    if (ctx === null || buses === null) return;
    const gain = buses.sfxDuck.gain;
    const t = Math.max(ctx.currentTime, startAt);
    sfxDuckUntil = Math.max(sfxDuckUntil, t + lengthS);
    gain.cancelScheduledValues(t);
    gain.setTargetAtTime(SFX_VOICE_DUCK_GAIN, t, SFX_DUCK_ATTACK_TC_S);
    gain.setTargetAtTime(1, sfxDuckUntil, SFX_DUCK_RELEASE_TC_S);
  }
  function sfxInput(c: AudioContext, b: Mix, pan: number | undefined): {
    input: AudioNode;
    extra: AudioNode | null;
  } {
    if (pan === undefined || pan === 0 || !Number.isFinite(pan)) {
      return {
        input: b.sfx,
        extra: null
      };
    }
    const panner = c.createStereoPanner();
    panner.pan.value = Math.max(-1, Math.min(1, pan));
    panner.connect(b.sfx);
    return {
      input: panner,
      extra: panner
    };
  }

  /* log */

  function pushLog(entry: PlayedCue): void {
    entries.push(entry);
    if (entries.length > LOG_LIMIT) entries.splice(0, entries.length - LOG_LIMIT);
  }
  function setOutcome(line: VoiceLine, outcome: VoiceOutcome): void {
    const next: VoiceEntry = {
      ...line.entry,
      outcome
    };
    const index = entries.indexOf(line.entry);
    if (index >= 0) entries[index] = next;
    line.entry = next;
  }

  /* gate */

  // #4682: the hidden-tab carve-out is caller-scoped, not id-scoped, so a set-piece bed's
  // `clockTick` through the director stays silent while hidden.
  function accepting(alarm?: boolean): boolean {
    if (ctx === null || buses === null || disposed) return false;
    if (ctx.state === "closed") return false;
    if (readAudioSettings().muted) return false;
    if (visibility() === "hidden" && !alarm) return false;
    return true;
  }

  /* sfx */

  function playSfx(id: SfxId, params?: SfxParams, delayMs?: number, options?: PlaySfxOptions, scope: ScopeRec | null = null): boolean {
    try {
      if (!accepting(options?.alarm) || ctx === null || buses === null) return false;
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
      const logged = (): Extract<PlayedCue, {
        kind: "sfx";
      }> => params === undefined ? {
        kind: "sfx",
        id,
        delayMs: delay,
        atMs: t
      } : {
        kind: "sfx",
        id,
        params: {
          ...params
        },
        delayMs: delay,
        atMs: t
      };
      if (!running()) {
        pushLog({
          ...logged(),
          suspended: true
        });
        return true;
      }

      // A field tap is a fidget surface: every tap sounds, even faster than the retrigger guard.
      const rapid = RAPID_SFX.has(id);
      // R3334000: a run's scheduled sound is guarded at the time it sounds; every other at the time it is sent.
      // R506: the alarm's beats may be sent two at once while hidden, each delayed to its second, so
      // they are guarded when each sounds; caller-scoped like #4682, others keep the send-time guard.
      const sounds = SCHEDULED_SFX.has(id) || options?.alarm === true || options?.guardWhenSounding === true ? t + delay : t;
      const last = lastSfxAt.get(id);
      if (!rapid && last !== undefined && Math.abs(sounds - last) < SFX_RETRIGGER_MS) return false;
      sfxEnds = sfxEnds.filter(end => end > t);
      if (!rapid && sfxEnds.length >= SFX_MAX_VOICES) return false;
      const cue = ctx.createGain();
      cue.gain.value = spec.gain * (params?.quiet === true ? QUIET_SFX_GAIN : 1) * trimOf(params);
      // R5633000: a scope's cues are tracked so close() can ramp the ones still sounding to silence.
      if (scope !== null) scope.cues.add(cue);
      const {
        input,
        extra
      } = sfxInput(ctx, buses, params?.pan);
      cue.connect(input);
      const lengthMs = spec.recipe(ctx, cue, ctx.currentTime + delay / 1000, params ?? {}) * 1000;
      if (!rapid) {
        lastSfxAt.set(id, sounds);
        // A field tap's short voices stay out of the gameplay polyphony budget.
        sfxEnds.push(t + delay + lengthMs);
      }
      if (MUSIC_DUCK_SFX.includes(id) && sfxHeard()) duck(ctx.currentTime + delay / 1000, lengthMs / 1000);
      later(delay + lengthMs + DISCONNECT_GRACE_MS, () => {
        cue.disconnect();
        extra?.disconnect();
        scope?.cues.delete(cue);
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
  function startEffect(defId: string, hook: CardHook, delay: number, scope: ScopeRec | null = null): GainNode[] | null | false {
    try {
      if (!accepting() || ctx === null || buses === null) return false;
      if (defId === HIDDEN_DEF_ID) return false;
      const recipes = loadedSfx;
      if (loadedLines === null || recipes === null) {
        if (recipes === null) void loadSfx().then(setSfx).catch(() => {});
        return false;
      }
      const found = effectsFor(loadedLines, defId, hook);
      const first = found[0];
      if (first === undefined) return false;
      const t = now();
      const logged = (name: string, delayMs: number): EffectEntry => ({
        kind: "effect",
        defId,
        hook,
        effect: name,
        delayMs,
        atMs: t
      });
      if (!running()) {
        for (const {
          name
        } of found) pushLog({
          ...logged(name, delay),
          suspended: true
        });
        return null;
      }
      const last = lastEffectAt.get(first.name);
      if (last !== undefined && t - last < SFX_RETRIGGER_MS) return false;
      sfxEnds = sfxEnds.filter(end => end > t);
      if (sfxEnds.length >= SFX_MAX_VOICES) return false;
      const cues: GainNode[] = [];
      let at = delay;
      for (const {
        name,
        effect
      } of found) {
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
        if (sfxHeard()) duck(startAt, lengthMs / 1000);
        later(at + lengthMs + DISCONNECT_GRACE_MS, () => {
          cue.disconnect();
          scope?.cues.delete(cue);
        });
        pushLog(logged(name, at));
        cues.push(cue);
        at += Math.round(lengthMs) + EFFECT_SEQUENCE_GAP_MS;
      }
      return cues;
    } catch {
      return false;
    }
  }
  function playEffect(defId: string, hook: CardHook, delayMs?: number): boolean {
    return startEffect(defId, hook, delayMs ?? 0) !== false;
  }

  /** Fades out a pick-up's effects (their sources run on, silent, to their own ends). */
  function fadeEffect(cues: readonly GainNode[]): void {
    if (ctx === null) return;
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
      if (!accepting() || ctx === null) return false;
      if (defId === HIDDEN_DEF_ID) return false;
      if (loadedLines === null || loadedManifest === null) return false;
      const hasEffect = effectsFor(loadedLines, defId, "attack").length > 0;
      // R5188000: one line of an attack pool, by the engine's own cosmetic random (a single line draws nothing).
      const line = pickLine(loadedLines, defId, "attack", random) ?? "attack";
      const hasLine = voiceWanted() && (Object.hasOwn(loadedManifest.files, voiceKey(defId, line)) || lineFor(loadedLines, defId, line) !== null);
      if (!hasEffect && !hasLine) return false;
      const t = now();
      if (lastPickupAt !== null && t - lastPickupAt < PICKUP_MIN_GAP_MS) return false;
      lastPickupAt = t;

      // The last pick-up's effect fades; its line goes unless this one's cuts in (no `speaking` flicker).
      if (pickupEffect !== null) fadeEffect(pickupEffect);
      pickupEffect = null;
      if (!hasLine && channel !== null && channel.line.priority === VOICE_PRIORITY.pickup) {
        cut(channel);
        startNext();
        notifySpeaking();
      }
      const effect = hasEffect ? startEffect(defId, "attack", 0, scope) : false;
      if (effect !== false && effect !== null) pickupEffect = effect;
      const voiced = hasLine && requestVoice(defId, line, hasEffect ? CARD_EFFECT_DELAY_MS : 0, VOICE_PRIORITY.pickup, scope);
      return effect !== false || voiced;
    } catch {
      return false;
    }
  }

  /* voice files */

  function fetchCached(key: VoiceKey): Promise<ArrayBuffer | null> {
    const cached = bytes.get(key);
    if (cached !== undefined) return cached;
    const hash = loadedManifest?.files[key]?.hash;
    if (hash === undefined) return Promise.resolve(null);
    const pending = (async (): Promise<ArrayBuffer | null> => {
      try {
        return await fetchBytes(voiceUrl(key, hash));
      } catch {
        return null;
      }
    })();
    bytes.set(key, pending);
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
    const pending = (async (): Promise<AudioBuffer | null> => {
      try {
        const raw = await fetchCached(key);
        if (c === null || raw === null) return null;
        // decodeAudioData detaches what it is given, and the bytes stay cached for a re-decode.
        return await c.decodeAudioData(raw.slice(0));
      } catch {
        return null;
      }
    })();
    decoded.set(key, pending);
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
  function pumpPrefetch(): void {
    const rest = prefetchRest;
    if (rest === null) return;
    while (prefetchInFlight < VOICE_PREFETCH_CONCURRENCY && !saveData() && backgroundFree()) {
      const key = rest.shift();
      if (key === undefined) return;
      if (bytes.has(key)) continue;
      prefetchInFlight += 1;
      // fetchCached never rejects (a failed fetch is cached as null).
      void fetchCached(key).then(() => {
        prefetchInFlight -= 1;
        pumpPrefetch();
      });
    }
  }

  /** After the first preload (not under save-data): fetch every line, a few at a time, so none waits. */
  function schedulePrefetch(): void {
    if (prefetchScheduled || loadedManifest === null || saveData()) return;
    prefetchScheduled = true;
    later(VOICE_PREFETCH_DELAY_MS, () => {
      if (loadedManifest === null || saveData()) return;
      prefetchRest = (Object.keys(loadedManifest.files) as VoiceKey[]).filter(key => !bytes.has(key));
      pumpPrefetch();
    });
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
    if (!keepDips) liftDips(ch);else if (ch.musicDip !== null) {
      orphanDips.push(ch.musicDip);
      ch.musicDip = null;
    }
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
    if (!accepting()) return;
    if (channel !== null || waiting.length === 0) return;
    const t = now();
    const fresh: VoiceLine[] = [];
    for (const line of waiting) {
      if (t - line.requestedAt > VOICE_QUEUE_WAIT_MS) setOutcome(line, "late");else fresh.push(line);
    }
    let best: VoiceLine | undefined;
    for (const line of fresh) if (best === undefined || line.priority > best.priority) best = line;
    waiting = fresh.filter(line => line !== best);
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
    if (ctx !== null) {
      dropOrphanDips();
      ch.musicDip = duck(ctx.currentTime, VOICE_SPEECH_MAX_MS / 1000);
      duckSfx(ctx.currentTime, VOICE_SPEECH_MAX_MS / 1000);
      ch.sfxDipped = true;
    }
    later(VOICE_SPEECH_MAX_MS, () => release(ch));
    const volume = Math.min(1, Math.max(0, settings.master * settings.voice));
    try {
      speech.speak(spoken.text, {
        pitch: spoken.persona.web.pitch,
        rate: spoken.persona.web.rate,
        volume
      }, () => release(ch));
    } catch {
      finish(ch, "failed");
    }
  }
  function speakAfter(ch: VoiceChannel, waitMs: number): void {
    ch.phase = "waiting";
    if (waitMs <= 0) speakNow(ch);else later(waitMs, () => speakNow(ch));
  }
  function startFile(ch: VoiceChannel, buffer: AudioBuffer): void {
    const c = ctx;
    const b = buses;
    if (c === null || b === null) {
      finish(ch, "failed");
      return;
    }
    const line = ch.line;
    const source = c.createBufferSource();
    source.buffer = buffer;
    const trim = c.createGain();
    trim.gain.value = line.spoken?.persona.gain ?? 1;
    source.connect(trim);
    trim.connect(b.voice);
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
    ch.musicDip = duck(startAt, span.lengthS);
    duckSfx(startAt, span.lengthS);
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
    if (!accepting()) return;
    const ch: VoiceChannel = {
      line,
      phase: line.hasFile ? "loading" : "waiting",
      since: now(),
      until: null,
      stop: null,
      fadeS: VOICE_FADE_S,
      musicDip: null,
      sfxDipped: false
    };
    setChannel(ch);
    if (line.hasFile) {
      later(VOICE_LATE_MS, () => {
        if (channel === ch && ch.phase === "loading") finish(ch, "late");
      });
      void load(line.key).then(buffer => onLoaded(ch, buffer));
    } else {
      speakAfter(ch, line.requestedAt + line.delayMs - now());
    }
  }
  function queueOrPlayVoice(defId: string, lineKind: PlayableLineKind, delay: number, rank: VoicePriority, t: number, requestCtxTime: number, scope: ScopeRec | null = null): boolean {
    if (scope !== null && scope.closed) return false;
    if (loadedLines === null || loadedManifest === null) {
      waitingForTables.push({
        defId,
        lineKind,
        delayMs: delay,
        priority: rank,
        requestedAt: t,
        requestCtxTime,
        scope
      });
      void loadSoundTables().then(onTablesLoaded).catch(() => {});
      return true;
    }
    const key = voiceKey(defId, lineKind);
    const hasFile = Object.hasOwn(loadedManifest.files, key);
    const spoken = lineFor(loadedLines, defId, lineKind);
    if (!hasFile && spoken === null) return false;
    const entry = (outcome: VoiceOutcome): VoiceEntry => ({
      kind: "voice",
      defId,
      line: lineKind,
      delayMs: delay,
      atMs: t,
      outcome,
      priority: rank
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
      scope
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
        waiting = waiting.filter(w => w !== displaced);
      }
      waiting.push(line);
    }
    return true;
  }
  function playVoice(defId: string, lineKind: PlayableLineKind, delayMs?: number, priority?: VoicePriority): boolean {
    return requestVoice(defId, lineKind, delayMs, priority, null);
  }

  /** R5284000, R5633000: scoped and unscoped lines pass the same guards. */
  function requestVoice(defId: string, lineKind: PlayableLineKind, delayMs: number | undefined, priority: VoicePriority | undefined, scope: ScopeRec | null): boolean {
    if (stryMutAct_9fa48("0")) {
      {}
    } else {
      stryCov_9fa48("0");
      try {
        if (stryMutAct_9fa48("1")) {
          {}
        } else {
          stryCov_9fa48("1");
          if (stryMutAct_9fa48("4") ? !accepting() && ctx === null : stryMutAct_9fa48("3") ? false : stryMutAct_9fa48("2") ? true : (stryCov_9fa48("2", "3", "4"), (stryMutAct_9fa48("5") ? accepting() : (stryCov_9fa48("5"), !accepting())) || (stryMutAct_9fa48("7") ? ctx !== null : stryMutAct_9fa48("6") ? false : (stryCov_9fa48("6", "7"), ctx === null)))) return stryMutAct_9fa48("8") ? true : (stryCov_9fa48("8"), false);
          if (stryMutAct_9fa48("11") ? false : stryMutAct_9fa48("10") ? true : stryMutAct_9fa48("9") ? voiceWanted() : (stryCov_9fa48("9", "10", "11"), !voiceWanted())) return stryMutAct_9fa48("12") ? true : (stryCov_9fa48("12"), false);
          if (stryMutAct_9fa48("15") ? defId !== HIDDEN_DEF_ID : stryMutAct_9fa48("14") ? false : stryMutAct_9fa48("13") ? true : (stryCov_9fa48("13", "14", "15"), defId === HIDDEN_DEF_ID)) return stryMutAct_9fa48("16") ? true : (stryCov_9fa48("16"), false);
          const delay = stryMutAct_9fa48("17") ? delayMs && 0 : (stryCov_9fa48("17"), delayMs ?? 0);
          const rank = stryMutAct_9fa48("18") ? priority && VOICE_PRIORITY.play : (stryCov_9fa48("18"), priority ?? VOICE_PRIORITY.play);
          return queueOrPlayVoice(defId, lineKind, delay, rank, now(), ctx.currentTime, scope);
        }
      } catch {
        if (stryMutAct_9fa48("19")) {
          {}
        } else {
          stryCov_9fa48("19");
          return stryMutAct_9fa48("20") ? true : (stryCov_9fa48("20"), false);
        }
      }
    }
  }
  function preloadVoices(keys: readonly VoiceKey[]): void {
    if (stryMutAct_9fa48("21")) {
      {}
    } else {
      stryCov_9fa48("21");
      try {
        if (stryMutAct_9fa48("22")) {
          {}
        } else {
          stryCov_9fa48("22");
          if (stryMutAct_9fa48("25") ? ctx === null && disposed : stryMutAct_9fa48("24") ? false : stryMutAct_9fa48("23") ? true : (stryCov_9fa48("23", "24", "25"), (stryMutAct_9fa48("27") ? ctx !== null : stryMutAct_9fa48("26") ? false : (stryCov_9fa48("26", "27"), ctx === null)) || disposed)) return;
          if (stryMutAct_9fa48("30") ? false : stryMutAct_9fa48("29") ? true : stryMutAct_9fa48("28") ? voiceWanted() : (stryCov_9fa48("28", "29", "30"), !voiceWanted())) return;
          if (stryMutAct_9fa48("33") ? loadedManifest !== null : stryMutAct_9fa48("32") ? false : stryMutAct_9fa48("31") ? true : (stryCov_9fa48("31", "32", "33"), loadedManifest === null)) {
            if (stryMutAct_9fa48("34")) {
              {}
            } else {
              stryCov_9fa48("34");
              heldPreload = stryMutAct_9fa48("35") ? [] : (stryCov_9fa48("35"), [...keys]);
              void loadSoundTables().then(onTablesLoaded).catch(() => {});
              return;
            }
          }
          if (stryMutAct_9fa48("37") ? false : stryMutAct_9fa48("36") ? true : (stryCov_9fa48("36", "37"), busy)) {
            if (stryMutAct_9fa48("38")) {
              {}
            } else {
              stryCov_9fa48("38");
              heldPreload = stryMutAct_9fa48("39") ? [] : (stryCov_9fa48("39"), [...keys]);
              return;
            }
          }
          let started = 0;
          for (const key of keys) {
            if (stryMutAct_9fa48("40")) {
              {}
            } else {
              stryCov_9fa48("40");
              if (stryMutAct_9fa48("43") ? false : stryMutAct_9fa48("42") ? true : stryMutAct_9fa48("41") ? Object.hasOwn(loadedManifest.files, key) : (stryCov_9fa48("41", "42", "43"), !Object.hasOwn(loadedManifest.files, key))) continue;
              if (stryMutAct_9fa48("45") ? false : stryMutAct_9fa48("44") ? true : (stryCov_9fa48("44", "45"), decoded.has(key))) {
                if (stryMutAct_9fa48("46")) {
                  {}
                } else {
                  stryCov_9fa48("46");
                  if (stryMutAct_9fa48("47")) {
                    ;
                  } else {
                    stryCov_9fa48("47");
                    load(key);
                  } // a cache hit: only marks it recently used
                  continue;
                }
              }
              if (stryMutAct_9fa48("51") ? started < VOICE_PRELOAD_MAX : stryMutAct_9fa48("50") ? started > VOICE_PRELOAD_MAX : stryMutAct_9fa48("49") ? false : stryMutAct_9fa48("48") ? true : (stryCov_9fa48("48", "49", "50", "51"), started >= VOICE_PRELOAD_MAX)) continue;
              void load(key);
              stryMutAct_9fa48("52") ? started -= 1 : (stryCov_9fa48("52"), started += 1);
            }
          }
          if (stryMutAct_9fa48("54") ? false : stryMutAct_9fa48("53") ? true : (stryCov_9fa48("53", "54"), running())) if (stryMutAct_9fa48("55")) {
            ;
          } else {
            stryCov_9fa48("55");
            schedulePrefetch();
          }
        }
      } catch {
        // Preloading is best effort.
      }
    }
  }
  function setBusy(next: boolean): void {
    if (stryMutAct_9fa48("56")) {
      {}
    } else {
      stryCov_9fa48("56");
      try {
        if (stryMutAct_9fa48("57")) {
          {}
        } else {
          stryCov_9fa48("57");
          if (stryMutAct_9fa48("60") ? busy !== next : stryMutAct_9fa48("59") ? false : stryMutAct_9fa48("58") ? true : (stryCov_9fa48("58", "59", "60"), busy === next)) return;
          busy = next;
          if (stryMutAct_9fa48("63") ? busy && disposed : stryMutAct_9fa48("62") ? false : stryMutAct_9fa48("61") ? true : (stryCov_9fa48("61", "62", "63"), busy || disposed)) return;
          const held = heldPreload;
          heldPreload = null;
          if (stryMutAct_9fa48("66") ? held === null : stryMutAct_9fa48("65") ? false : stryMutAct_9fa48("64") ? true : (stryCov_9fa48("64", "65", "66"), held !== null)) if (stryMutAct_9fa48("67")) {
            ;
          } else {
            stryCov_9fa48("67");
            preloadVoices(held);
          }
          if (stryMutAct_9fa48("68")) {
            ;
          } else {
            stryCov_9fa48("68");
            pumpPrefetch();
          }
        }
      } catch {
        // Background loading is best effort.
      }
    }
  }

  /* board scopes (R5633000) */

  /**
   * A leaving board cuts the lines and effects it started, as it cuts its intro and sting (R1351,
   * R3332002): fades its speaking line, drops the rest as `dropped`, silences its cues. Unscoped ones stay.
   */
  function closeScope(rec: ScopeRec): void {
    if (stryMutAct_9fa48("69")) {
      {}
    } else {
      stryCov_9fa48("69");
      if (stryMutAct_9fa48("71") ? false : stryMutAct_9fa48("70") ? true : (stryCov_9fa48("70", "71"), rec.closed)) return;
      rec.closed = stryMutAct_9fa48("72") ? false : (stryCov_9fa48("72"), true);
      if (stryMutAct_9fa48("73")) {
        ;
      } else {
        stryCov_9fa48("73");
        scopes.delete(rec);
      }
      if (stryMutAct_9fa48("76") ? channel !== null || channel.line.scope === rec : stryMutAct_9fa48("75") ? false : stryMutAct_9fa48("74") ? true : (stryCov_9fa48("74", "75", "76"), (stryMutAct_9fa48("78") ? channel === null : stryMutAct_9fa48("77") ? true : (stryCov_9fa48("77", "78"), channel !== null)) && (stryMutAct_9fa48("80") ? channel.line.scope !== rec : stryMutAct_9fa48("79") ? true : (stryCov_9fa48("79", "80"), channel.line.scope === rec)))) {
        if (stryMutAct_9fa48("81")) {
          {}
        } else {
          stryCov_9fa48("81");
          channel.fadeS = SCOPE_CLOSE_FADE_S;
          if (stryMutAct_9fa48("82")) {
            ;
          } else {
            stryCov_9fa48("82");
            cut(channel);
          }
        }
      }
      for (const line of waiting) if (stryMutAct_9fa48("85") ? line.scope !== rec : stryMutAct_9fa48("84") ? false : stryMutAct_9fa48("83") ? true : (stryCov_9fa48("83", "84", "85"), line.scope === rec)) setOutcome(line, stryMutAct_9fa48("87") ? "" : (stryCov_9fa48("87"), "dropped"));
      waiting = stryMutAct_9fa48("88") ? waiting : (stryCov_9fa48("88"), waiting.filter(stryMutAct_9fa48("89") ? () => undefined : (stryCov_9fa48("89"), line => stryMutAct_9fa48("92") ? line.scope === rec : stryMutAct_9fa48("91") ? false : stryMutAct_9fa48("90") ? true : (stryCov_9fa48("90", "91", "92"), line.scope !== rec))));
      waitingForTables = stryMutAct_9fa48("93") ? waitingForTables : (stryCov_9fa48("93"), waitingForTables.filter(stryMutAct_9fa48("94") ? () => undefined : (stryCov_9fa48("94"), item => stryMutAct_9fa48("97") ? item.scope === rec : stryMutAct_9fa48("96") ? false : stryMutAct_9fa48("95") ? true : (stryCov_9fa48("95", "96", "97"), item.scope !== rec))));
      if (stryMutAct_9fa48("100") ? ctx === null : stryMutAct_9fa48("99") ? false : stryMutAct_9fa48("98") ? true : (stryCov_9fa48("98", "99", "100"), ctx !== null)) {
        if (stryMutAct_9fa48("101")) {
          {}
        } else {
          stryCov_9fa48("101");
          const t = ctx.currentTime;
          for (const cue of stryMutAct_9fa48("102") ? [] : (stryCov_9fa48("102"), [...rec.cues])) {
            if (stryMutAct_9fa48("103")) {
              {}
            } else {
              stryCov_9fa48("103");
              try {
                if (stryMutAct_9fa48("104")) {
                  {}
                } else {
                  stryCov_9fa48("104");
                  if (stryMutAct_9fa48("105")) {
                    ;
                  } else {
                    stryCov_9fa48("105");
                    cue.gain.cancelScheduledValues(t);
                  }
                  cue.gain.setTargetAtTime(0, t, stryMutAct_9fa48("107") ? SCOPE_CLOSE_FADE_S * 3 : (stryCov_9fa48("107"), SCOPE_CLOSE_FADE_S / 3));
                }
              } catch {
                // Already gone.
              }
            }
          }
          const cues = stryMutAct_9fa48("108") ? [] : (stryCov_9fa48("108"), [...rec.cues]);
          later(stryMutAct_9fa48("110") ? SCOPE_CLOSE_FADE_S * 1000 - DISCONNECT_GRACE_MS : (stryCov_9fa48("110"), (stryMutAct_9fa48("111") ? SCOPE_CLOSE_FADE_S / 1000 : (stryCov_9fa48("111"), SCOPE_CLOSE_FADE_S * 1000)) + DISCONNECT_GRACE_MS), () => {
            if (stryMutAct_9fa48("112")) {
              {}
            } else {
              stryCov_9fa48("112");
              for (const cue of cues) {
                if (stryMutAct_9fa48("113")) {
                  {}
                } else {
                  stryCov_9fa48("113");
                  try {
                    if (stryMutAct_9fa48("114")) {
                      {}
                    } else {
                      stryCov_9fa48("114");
                      if (stryMutAct_9fa48("115")) {
                        ;
                      } else {
                        stryCov_9fa48("115");
                        cue.disconnect();
                      }
                    }
                  } catch {
                    // Already gone.
                  }
                  if (stryMutAct_9fa48("116")) {
                    ;
                  } else {
                    stryCov_9fa48("116");
                    rec.cues.delete(cue);
                  }
                }
              }
            }
          });
        }
      } else {
        if (stryMutAct_9fa48("117")) {
          {}
        } else {
          stryCov_9fa48("117");
          if (stryMutAct_9fa48("118")) {
            ;
          } else {
            stryCov_9fa48("118");
            rec.cues.clear();
          }
        }
      }
      if (stryMutAct_9fa48("119")) {
        ;
      } else {
        stryCov_9fa48("119");
        startNext();
      }
      if (stryMutAct_9fa48("120")) {
        ;
      } else {
        stryCov_9fa48("120");
        notifySpeaking();
      }
    }
  }
  function scope(): AudioScope {
    if (stryMutAct_9fa48("121")) {
      {}
    } else {
      stryCov_9fa48("121");
      const rec: ScopeRec = stryMutAct_9fa48("122") ? {} : (stryCov_9fa48("122"), {
        id: stryMutAct_9fa48("123") ? nextScopeId-- : (stryCov_9fa48("123"), nextScopeId++),
        closed: stryMutAct_9fa48("124") ? true : (stryCov_9fa48("124"), false),
        cues: new Set<GainNode>()
      });
      if (stryMutAct_9fa48("125")) {
        ;
      } else {
        stryCov_9fa48("125");
        scopes.add(rec);
      }
      const guarded = <T,>(run: () => T, fallback: T): T => {
        if (stryMutAct_9fa48("126")) {
          {}
        } else {
          stryCov_9fa48("126");
          try {
            if (stryMutAct_9fa48("127")) {
              {}
            } else {
              stryCov_9fa48("127");
              if (stryMutAct_9fa48("130") ? rec.closed && disposed : stryMutAct_9fa48("129") ? false : stryMutAct_9fa48("128") ? true : (stryCov_9fa48("128", "129", "130"), rec.closed || disposed)) return fallback;
              return run();
            }
          } catch {
            if (stryMutAct_9fa48("131")) {
              {}
            } else {
              stryCov_9fa48("131");
              return fallback;
            }
          }
        }
      };
      return stryMutAct_9fa48("132") ? {} : (stryCov_9fa48("132"), {
        playSfx: stryMutAct_9fa48("133") ? () => undefined : (stryCov_9fa48("133"), (id, params, delayMs, options) => guarded(stryMutAct_9fa48("134") ? () => undefined : (stryCov_9fa48("134"), () => playSfx(id, params, delayMs, options, rec)), stryMutAct_9fa48("135") ? true : (stryCov_9fa48("135"), false))),
        playVoice: stryMutAct_9fa48("136") ? () => undefined : (stryCov_9fa48("136"), (defId, line, delayMs, priority) => guarded(stryMutAct_9fa48("137") ? () => undefined : (stryCov_9fa48("137"), () => requestVoice(defId, line, delayMs, priority, rec)), stryMutAct_9fa48("138") ? true : (stryCov_9fa48("138"), false))),
        playEffect: stryMutAct_9fa48("139") ? () => undefined : (stryCov_9fa48("139"), (defId, hook, delayMs) => guarded(stryMutAct_9fa48("140") ? () => undefined : (stryCov_9fa48("140"), () => stryMutAct_9fa48("143") ? startEffect(defId, hook, delayMs ?? 0, rec) === false : stryMutAct_9fa48("142") ? false : stryMutAct_9fa48("141") ? true : (stryCov_9fa48("141", "142", "143"), startEffect(defId, hook, stryMutAct_9fa48("144") ? delayMs && 0 : (stryCov_9fa48("144"), delayMs ?? 0), rec) !== (stryMutAct_9fa48("145") ? true : (stryCov_9fa48("145"), false)))), stryMutAct_9fa48("146") ? true : (stryCov_9fa48("146"), false))),
        playPickup: stryMutAct_9fa48("147") ? () => undefined : (stryCov_9fa48("147"), defId => guarded(stryMutAct_9fa48("148") ? () => undefined : (stryCov_9fa48("148"), () => playPickup(defId, rec)), stryMutAct_9fa48("149") ? true : (stryCov_9fa48("149"), false))),
        state: stryMutAct_9fa48("150") ? () => undefined : (stryCov_9fa48("150"), () => state()),
        close: () => {
          if (stryMutAct_9fa48("151")) {
            {}
          } else {
            stryCov_9fa48("151");
            try {
              if (stryMutAct_9fa48("152")) {
                {}
              } else {
                stryCov_9fa48("152");
                if (stryMutAct_9fa48("153")) {
                  ;
                } else {
                  stryCov_9fa48("153");
                  closeScope(rec);
                }
              }
            } catch {
              // Sound is never worth an error boundary.
            }
          }
        }
      });
    }
  }

  /* lifetime */

  function dispose(): void {
    if (stryMutAct_9fa48("154")) {
      {}
    } else {
      stryCov_9fa48("154");
      if (stryMutAct_9fa48("156") ? false : stryMutAct_9fa48("155") ? true : (stryCov_9fa48("155", "156"), disposed)) return;
      disposed = stryMutAct_9fa48("157") ? false : (stryCov_9fa48("157"), true);
      for (const rec of stryMutAct_9fa48("158") ? [] : (stryCov_9fa48("158"), [...scopes])) {
        if (stryMutAct_9fa48("159")) {
          {}
        } else {
          stryCov_9fa48("159");
          try {
            if (stryMutAct_9fa48("160")) {
              {}
            } else {
              stryCov_9fa48("160");
              if (stryMutAct_9fa48("161")) {
                ;
              } else {
                stryCov_9fa48("161");
                closeScope(rec);
              }
            }
          } catch {
            // A scope that cannot close is not what dispose is about.
          }
        }
      }
      for (const id of timers) if (stryMutAct_9fa48("162")) {
        ;
      } else {
        stryCov_9fa48("162");
        clearTimeout(id);
      }
      if (stryMutAct_9fa48("163")) {
        ;
      } else {
        stryCov_9fa48("163");
        timers.clear();
      }
      stryMutAct_9fa48("164") ? unsubscribeLifecycle() : (stryCov_9fa48("164"), unsubscribeLifecycle?.());
      if (stryMutAct_9fa48("165")) {
        ;
      } else {
        stryCov_9fa48("165");
        unsubscribeSfx();
      }
      stryMutAct_9fa48("166") ? unsubscribe() : (stryCov_9fa48("166"), unsubscribe?.());
      unsubscribe = null;
      if (stryMutAct_9fa48("169") ? channel?.phase !== "speaking" : stryMutAct_9fa48("168") ? false : stryMutAct_9fa48("167") ? true : (stryCov_9fa48("167", "168", "169"), (stryMutAct_9fa48("170") ? channel.phase : (stryCov_9fa48("170"), channel?.phase)) === (stryMutAct_9fa48("171") ? "" : (stryCov_9fa48("171"), "speaking")))) {
        if (stryMutAct_9fa48("172")) {
          {}
        } else {
          stryCov_9fa48("172");
          try {
            if (stryMutAct_9fa48("173")) {
              {}
            } else {
              stryCov_9fa48("173");
              stryMutAct_9fa48("174") ? speech.cancel() : (stryCov_9fa48("174"), speech?.cancel());
            }
          } catch {
            // Nothing to stop.
          }
        }
      }
      if (stryMutAct_9fa48("175")) {
        ;
      } else {
        stryCov_9fa48("175");
        setChannel(null);
      }
      if (stryMutAct_9fa48("176")) {
        ;
      } else {
        stryCov_9fa48("176");
        speakingListeners.clear();
      }
      if (stryMutAct_9fa48("177")) {
        ;
      } else {
        stryCov_9fa48("177");
        stateListeners.clear();
      }
      waiting = stryMutAct_9fa48("178") ? ["Stryker was here"] : (stryCov_9fa48("178"), []);
      waitingForTables = stryMutAct_9fa48("179") ? ["Stryker was here"] : (stryCov_9fa48("179"), []);
      heldPreload = null;
      prefetchRest = null;
      if (stryMutAct_9fa48("182") ? ctx === null : stryMutAct_9fa48("181") ? false : stryMutAct_9fa48("180") ? true : (stryCov_9fa48("180", "181", "182"), ctx !== null)) {
        if (stryMutAct_9fa48("183")) {
          {}
        } else {
          stryCov_9fa48("183");
          try {
            if (stryMutAct_9fa48("184")) {
              {}
            } else {
              stryCov_9fa48("184");
              void ctx.close().catch(() => {});
            }
          } catch {
            // Already closed.
          }
        }
      }
    }
  }
  const unsubscribeLifecycle = stryMutAct_9fa48("185") ? lifecycle?.subscribe(onLifecycle) && null : (stryCov_9fa48("185"), (stryMutAct_9fa48("186") ? lifecycle.subscribe(onLifecycle) : (stryCov_9fa48("186"), lifecycle?.subscribe(onLifecycle))) ?? null);
  return stryMutAct_9fa48("187") ? {} : (stryCov_9fa48("187"), {
    state,
    unlock,
    playSfx,
    playVoice,
    playEffect,
    scope,
    playPickup,
    preloadVoices,
    setBusy,
    log: stryMutAct_9fa48("188") ? () => undefined : (stryCov_9fa48("188"), () => stryMutAct_9fa48("189") ? entries : (stryCov_9fa48("189"), entries.slice())),
    clearLog: () => {
      if (stryMutAct_9fa48("190")) {
        {}
      } else {
        stryCov_9fa48("190");
        entries = stryMutAct_9fa48("191") ? ["Stryker was here"] : (stryCov_9fa48("191"), []);
      }
    },
    contextsCreated: stryMutAct_9fa48("192") ? () => undefined : (stryCov_9fa48("192"), () => created),
    // No side effect: a React snapshot reads it during render. A finished line's own timer releases it.
    speaking: stryMutAct_9fa48("193") ? () => undefined : (stryCov_9fa48("193"), () => stryMutAct_9fa48("196") ? channel === null : stryMutAct_9fa48("195") ? false : stryMutAct_9fa48("194") ? true : (stryCov_9fa48("194", "195", "196"), channel !== null)),
    subscribeSpeaking: listener => {
      if (stryMutAct_9fa48("197")) {
        {}
      } else {
        stryCov_9fa48("197");
        if (stryMutAct_9fa48("198")) {
          ;
        } else {
          stryCov_9fa48("198");
          speakingListeners.add(listener);
        }
        return () => {
          if (stryMutAct_9fa48("199")) {
            {}
          } else {
            stryCov_9fa48("199");
            if (stryMutAct_9fa48("200")) {
              ;
            } else {
              stryCov_9fa48("200");
              speakingListeners.delete(listener);
            }
          }
        };
      }
    },
    musicOutput: stryMutAct_9fa48("201") ? () => undefined : (stryCov_9fa48("201"), () => (stryMutAct_9fa48("204") ? (ctx === null || buses === null) && disposed : stryMutAct_9fa48("203") ? false : stryMutAct_9fa48("202") ? true : (stryCov_9fa48("202", "203", "204"), (stryMutAct_9fa48("206") ? ctx === null && buses === null : stryMutAct_9fa48("205") ? false : (stryCov_9fa48("205", "206"), (stryMutAct_9fa48("208") ? ctx !== null : stryMutAct_9fa48("207") ? false : (stryCov_9fa48("207", "208"), ctx === null)) || (stryMutAct_9fa48("210") ? buses !== null : stryMutAct_9fa48("209") ? false : (stryCov_9fa48("209", "210"), buses === null)))) || disposed)) ? null : stryMutAct_9fa48("211") ? {} : (stryCov_9fa48("211"), {
      context: ctx,
      input: buses.music
    })),
    // R3332002, R4512000: closed while the page is hidden.
    sfxOutput: stryMutAct_9fa48("212") ? () => undefined : (stryCov_9fa48("212"), () => (stryMutAct_9fa48("215") ? (ctx === null || buses === null || disposed) && visibility() === "hidden" : stryMutAct_9fa48("214") ? false : stryMutAct_9fa48("213") ? true : (stryCov_9fa48("213", "214", "215"), (stryMutAct_9fa48("217") ? (ctx === null || buses === null) && disposed : stryMutAct_9fa48("216") ? false : (stryCov_9fa48("216", "217"), (stryMutAct_9fa48("219") ? ctx === null && buses === null : stryMutAct_9fa48("218") ? false : (stryCov_9fa48("218", "219"), (stryMutAct_9fa48("221") ? ctx !== null : stryMutAct_9fa48("220") ? false : (stryCov_9fa48("220", "221"), ctx === null)) || (stryMutAct_9fa48("223") ? buses !== null : stryMutAct_9fa48("222") ? false : (stryCov_9fa48("222", "223"), buses === null)))) || disposed)) || (stryMutAct_9fa48("225") ? visibility() !== "hidden" : stryMutAct_9fa48("224") ? false : (stryCov_9fa48("224", "225"), visibility() === (stryMutAct_9fa48("226") ? "" : (stryCov_9fa48("226"), "hidden")))))) ? null : stryMutAct_9fa48("227") ? {} : (stryCov_9fa48("227"), {
      context: ctx,
      input: buses.sfx
    })),
    // R4512000: closed while the page is hidden.
    crowdOutput: stryMutAct_9fa48("228") ? () => undefined : (stryCov_9fa48("228"), () => (stryMutAct_9fa48("231") ? (ctx === null || buses === null || disposed) && visibility() === "hidden" : stryMutAct_9fa48("230") ? false : stryMutAct_9fa48("229") ? true : (stryCov_9fa48("229", "230", "231"), (stryMutAct_9fa48("233") ? (ctx === null || buses === null) && disposed : stryMutAct_9fa48("232") ? false : (stryCov_9fa48("232", "233"), (stryMutAct_9fa48("235") ? ctx === null && buses === null : stryMutAct_9fa48("234") ? false : (stryCov_9fa48("234", "235"), (stryMutAct_9fa48("237") ? ctx !== null : stryMutAct_9fa48("236") ? false : (stryCov_9fa48("236", "237"), ctx === null)) || (stryMutAct_9fa48("239") ? buses !== null : stryMutAct_9fa48("238") ? false : (stryCov_9fa48("238", "239"), buses === null)))) || disposed)) || (stryMutAct_9fa48("241") ? visibility() !== "hidden" : stryMutAct_9fa48("240") ? false : (stryCov_9fa48("240", "241"), visibility() === (stryMutAct_9fa48("242") ? "" : (stryCov_9fa48("242"), "hidden")))))) ? null : stryMutAct_9fa48("243") ? {} : (stryCov_9fa48("243"), {
      context: ctx,
      crowd: buses.crowd
    })),
    subscribeState: listener => {
      if (stryMutAct_9fa48("244")) {
        {}
      } else {
        stryCov_9fa48("244");
        if (stryMutAct_9fa48("245")) {
          ;
        } else {
          stryCov_9fa48("245");
          stateListeners.add(listener);
        }
        return () => {
          if (stryMutAct_9fa48("246")) {
            {}
          } else {
            stryCov_9fa48("246");
            if (stryMutAct_9fa48("247")) {
              ;
            } else {
              stryCov_9fa48("247");
              stateListeners.delete(listener);
            }
          }
        };
      }
    },
    dispose
  });
}

// The singleton

let singleton: AudioEngine | null = null;

/** The module singleton every hook and component uses; created on first call with default options. */
export function getAudioEngine(): AudioEngine {
  if (stryMutAct_9fa48("248")) {
    {}
  } else {
    stryCov_9fa48("248");
    if (stryMutAct_9fa48("251") ? singleton !== null : stryMutAct_9fa48("250") ? false : stryMutAct_9fa48("249") ? true : (stryCov_9fa48("249", "250", "251"), singleton === null)) singleton = createAudioEngine();
    return singleton;
  }
}

/** Replace (or with null, drop) the singleton. Tests only. */
export function setAudioEngineForTests(engine: AudioEngine | null): void {
  if (stryMutAct_9fa48("252")) {
    {}
  } else {
    stryCov_9fa48("252");
    singleton = engine;
  }
}