// The Web Audio engine (https://github.com/Jlore-Studios/JackiOh/blob/85d009a5d0428b477008b26f3477a0ed647e2488/docs/polish/2-sound.md, "engine.ts"; B1–B11, B46–B53), created inside a user
// gesture for autoplay. Music ducks under voice and selected effects (R631); voice ducks effects and lane
// cues pan (R669). Nothing is scheduled on an inactive context: its frozen clock would start every cue on
// resume. `setBusy(true)` holds background voice work outside animation bursts (B58), avoiding R82's
// delayed auto-ended turn; requested lines are never held.
// CARD EFFECTS (R655) guard by bank name; a hook's list of them plays in order (R5188000). `playPickup`
// plays the effect, then a priority line after CARD_EFFECT_DELAY_MS; a nearby repeat does nothing and a
// later one fades the prior effect. Through a board's scope (R5633000) its effect and line are the board's.

import {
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
  VOICE_PRELOAD_MAX,
  VOICE_PRIORITY,
  VOICE_QUEUE_MAX,
  VOICE_QUEUE_WAIT_MS,
  VOICE_SPEECH_MAX_MS,
  VOICE_TRIM_LEAD_S,
  VOICE_TRIM_TAIL_S,
  VOICE_TRIM_THRESHOLD,
} from "./constants.ts";
import { buildMix, mixLevels, type Mix } from "./mix.ts";
import { readAudioSettings, subscribeAudioSettings } from "./settings.ts";
import { loadSfx, onSfxLoaded, sfxNow, type SfxRecipes } from "./sfxLoader.ts";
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
  VoiceKey,
  PlayableLineKind,
  VoiceManifest,
  VoiceOutcome,
  VoicePriority,
} from "./types.ts";
import { effectsFor, lineFor, pickLine, voiceKey, voiceUrl } from "./voiceData.ts";
import { loadSoundTables, onSoundTablesLoaded, soundTablesNow, type SoundTables } from "./soundTablesLoader.ts";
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

/** A sound file's bytes; a refusal throws, its message naming `what` asked (the engine's "audio", the music's "music"). */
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

type Span = { offsetS: number; lengthS: number };

const spans = new WeakMap<AudioBuffer, Span>();

/**
 * Where the speech in a rendered line starts and ends: `say`'s padding and AAC's encoder priming would
 * hold the one voice channel for nothing. A buffer with no sample above the threshold plays whole.
 */
export function audibleSpan(buffer: AudioBuffer): Span {
  const cached = spans.get(buffer);
  if (cached !== undefined) return cached;
  const whole: Span = { offsetS: 0, lengthS: buffer.duration };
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
      if (endS > offsetS) span = { offsetS, lengthS: endS - offsetS };
    }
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
  phase: "loading" | "waiting" | "playing" | "speaking";
  /** now() when it took the channel, in ms. */
  since: number;
  /** now() at which the channel frees itself, once the line's length is known. */
  until: number | null;
  /** Cuts the line short (fades and stops its source, or cancels the speech). */
  stop: (() => void) | null;
  /** R5633000: the fade the stop closure uses; normally VOICE_FADE_S, SCOPE_CLOSE_FADE_S on scope close. */
  fadeS: number;
};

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
  // #4428: the sound-effect recipes arrive lazily (sfxLoader.ts), so a sound asked for before they
  // land is skipped, never built. `SFX` and `renderSfx` below read through this, never the module.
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
      queueOrPlayVoice(
        item.defId,
        item.lineKind,
        item.delayMs,
        item.priority,
        item.requestedAt,
        ctx !== null ? ctx.currentTime : item.requestCtxTime,
        item.scope,
      );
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
  /** R669: the context time the effects' duck under a voice line lets go at. */
  let sfxDuckUntil = 0;
  let waiting: VoiceLine[] = [];
  let prefetchScheduled = false;
  /** The keys the prefetch has still to fetch: null until VOICE_PREFETCH_DELAY_MS after it was scheduled. */
  let prefetchRest: VoiceKey[] | null = null;
  let prefetchInFlight = 0;
  /** The board is animating (setBusy): background voice work waits. */
  let busy = false;
  /** The newest preload asked for while busy, run when it clears. */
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
    // A line already speaking stops with the setting, speech fallback included: the bus gain
    // cannot reach the browser's speech synthesis. A voice or master level of 0 counts too (R5284000).
    if (!voiceAudible(s)) silenceVoice();
    // Voice lines back on, or the level back above 0: the prefetch picks up where it paused.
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
  function duck(startAt: number, lengthS: number): void {
    if (ctx === null || buses === null || !readAudioSettings().duckMusic) return;
    const gain = buses.musicDuck.gain;
    const t = Math.max(ctx.currentTime, startAt);
    duckUntil = Math.max(duckUntil, t + lengthS);
    gain.cancelScheduledValues(t);
    gain.setTargetAtTime(MUSIC_DUCK_GAIN, t, MUSIC_DUCK_ATTACK_TC_S);
    gain.setTargetAtTime(1, duckUntil, MUSIC_DUCK_RELEASE_TC_S);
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

  function sfxInput(c: AudioContext, b: Mix, pan: number | undefined): { input: AudioNode; extra: AudioNode | null } {
    if (pan === undefined || pan === 0 || !Number.isFinite(pan)) {
      return { input: b.sfx, extra: null };
    }
    const panner = c.createStereoPanner();
    panner.pan.value = Math.max(-1, Math.min(1, pan));
    panner.connect(b.sfx);
    return { input: panner, extra: panner };
  }

  /* log */

  function pushLog(entry: PlayedCue): void {
    entries.push(entry);
    if (entries.length > LOG_LIMIT) entries.splice(0, entries.length - LOG_LIMIT);
  }

  function setOutcome(line: VoiceLine, outcome: VoiceOutcome): void {
    const next: VoiceEntry = { ...line.entry, outcome };
    const index = entries.indexOf(line.entry);
    if (index >= 0) entries[index] = next;
    line.entry = next;
  }

  /* gate */

  // #4682: the hidden-tab carve-out is caller-scoped, not id-scoped: only the clock alarm's
  // own beats (`stepClockAlarm` passes `{ alarm: true }`) skip the hidden check, so a set-piece
  // bed's `clockTick` (eventHorizon) through the director stays silent while hidden.
  function accepting(alarm?: boolean): boolean {
    if (ctx === null || buses === null || disposed) return false;
    if (ctx.state === "closed") return false;
    if (readAudioSettings().muted) return false;
    if (visibility() === "hidden" && !alarm) return false;
    return true;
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
      if (!accepting(options?.alarm) || ctx === null || buses === null) return false;
      // #4428: before the recipes land the cue is skipped, never built or logged; the kick keeps
      // one tap behind the chunk, not behind silence. A late click is dropped, not queued: an sfx
      // is timed to an animation entry, so sounding late is worse than staying silent.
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

      // A field tap is a fidget surface: every physical tap gets its own crunch, even in a burst
      // faster than the retrigger guard.
      const rapid = RAPID_SFX.has(id);
      // R3334000: a run's scheduled sound is guarded at the time it sounds; every other at the time it is sent.
      // R506: the clock alarm's own beats (`stepClockAlarm` passes `{ alarm: true }`) are sent up to
      // two at once while hidden, each delayed to its own second, so they are guarded when each
      // sounds too; caller-scoped like #4682's hidden exemption, so other `heartbeat`/`clockTick`
      // callers keep the send-time guard.
      const sounds = SCHEDULED_SFX.has(id) || options?.alarm === true ? t + delay : t;
      const last = lastSfxAt.get(id);
      if (!rapid && last !== undefined && Math.abs(sounds - last) < SFX_RETRIGGER_MS) return false;
      sfxEnds = sfxEnds.filter((end) => end > t);
      if (!rapid && sfxEnds.length >= SFX_MAX_VOICES) return false;

      const cue = ctx.createGain();
      cue.gain.value = spec.gain * (params?.quiet === true ? QUIET_SFX_GAIN : 1) * trimOf(params);
      // R5633000: a scope's cues are tracked so close() can ramp the ones still sounding to silence.
      if (scope !== null) scope.cues.add(cue);
      const { input, extra } = sfxInput(ctx, buses, params?.pan);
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
   * Schedules a card's effect for a hook. false: refused (nothing logged). null: accepted while the
   * context is not running, so nothing was built. Otherwise each effect's own gain node: R5188000's list
   * plays in order, each EFFECT_SEQUENCE_GAP_MS after the one before ends, guarded as one by its first.
   */
  function startEffect(
    defId: string,
    hook: CardHook,
    delay: number,
    scope: ScopeRec | null = null,
  ): GainNode[] | null | false {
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
      const logged = (name: string, delayMs: number): EffectEntry => ({ kind: "effect", defId, hook, effect: name, delayMs, atMs: t });

      if (!running()) {
        for (const { name } of found) pushLog({ ...logged(name, delay), suspended: true });
        return null;
      }

      const last = lastEffectAt.get(first.name);
      if (last !== undefined && t - last < SFX_RETRIGGER_MS) return false;
      sfxEnds = sfxEnds.filter((end) => end > t);
      if (sfxEnds.length >= SFX_MAX_VOICES) return false;

      const cues: GainNode[] = [];
      let at = delay;
      for (const { name, effect } of found) {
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
      const hasLine =
        voiceWanted() &&
        (Object.hasOwn(loadedManifest.files, voiceKey(defId, line)) || lineFor(loadedLines, defId, line) !== null);
      if (!hasEffect && !hasLine) return false;
      const t = now();
      if (lastPickupAt !== null && t - lastPickupAt < PICKUP_MIN_GAP_MS) return false;
      lastPickupAt = t;

      // The last pick-up stops: its effect fades, and its line goes unless this one's line takes the
      // channel from it (`cutsIn`), which never flickers `speaking`.
      if (pickupEffect !== null) fadeEffect(pickupEffect);
      pickupEffect = null;
      if (!hasLine && channel !== null && channel.line.priority === VOICE_PRIORITY.pickup) {
        cut(channel);
        startNext();
        notifySpeaking();
      }

      const effect = hasEffect ? startEffect(defId, "attack", 0, scope) : false;
      if (effect !== false && effect !== null) pickupEffect = effect;
      const voiced =
        hasLine && requestVoice(defId, line, hasEffect ? CARD_EFFECT_DELAY_MS : 0, VOICE_PRIORITY.pickup, scope);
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

  /** Background loading (the prefetch and preloads) runs only between bursts, and only for voice that can be heard (B58). */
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

  /** After the first preload on a running context (never on tables landing alone, never while the browser asks to save data): every line's bytes, a few at a time, so no first line waits on the network. */
  function schedulePrefetch(): void {
    if (prefetchScheduled || loadedManifest === null || saveData()) return;
    prefetchScheduled = true;
    later(VOICE_PREFETCH_DELAY_MS, () => {
      if (loadedManifest === null || saveData()) return;
      prefetchRest = (Object.keys(loadedManifest.files) as VoiceKey[]).filter((key) => !bytes.has(key));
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
    // Held across the hand-over: the next waiting line takes the channel before anyone is told.
    channel = null;
    startNext();
    notifySpeaking();
  }

  function finish(ch: VoiceChannel, outcome: VoiceOutcome): void {
    setOutcome(ch.line, outcome);
    release(ch);
  }

  function cut(ch: VoiceChannel): void {
    if (channel !== ch) return;
    // Not `setChannel`: a cut is followed by the line that cut in (`begin`) or by `silenceVoice`,
    // which report the outcome, so a cut-in never flickers `speaking` off and on.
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
    // A timer that fires while the page is hidden must not take the channel; the visible pass
    // pumps the queue again.
    if (!accepting()) return;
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
    // The context stopped since the line was asked for: drop it instead of speaking or ducking
    // on a frozen clock.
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
      duck(ctx.currentTime, VOICE_SPEECH_MAX_MS / 1000);
      duckSfx(ctx.currentTime, VOICE_SPEECH_MAX_MS / 1000);
    }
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
    duck(startAt, span.lengthS);
    duckSfx(startAt, span.lengthS);
    setOutcome(line, "file");
    later(lengthMs, () => release(ch));
  }

  function onLoaded(ch: VoiceChannel, buffer: AudioBuffer | null): void {
    if (channel !== ch || ch.phase !== "loading" || disposed) return;
    // A fetch that resolves while the context is stopped never starts: its samples would play
    // as one backlog burst on resume.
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
        requestCtxTime,
        scope,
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
      cut(channel);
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

  /** R5284000, R5633000: a line asked for in a board's scope or outside one passes the same guards: accepted, heard and never a hidden card. */
  function requestVoice(
    defId: string,
    lineKind: PlayableLineKind,
    delayMs: number | undefined,
    priority: VoicePriority | undefined,
    scope: ScopeRec | null,
  ): boolean {
    try {
      if (!accepting() || ctx === null) return false;
      if (!voiceWanted()) return false;
      if (defId === HIDDEN_DEF_ID) return false;
      const delay = delayMs ?? 0;
      const rank = priority ?? VOICE_PRIORITY.play;
      return queueOrPlayVoice(defId, lineKind, delay, rank, now(), ctx.currentTime, scope);
    } catch {
      return false;
    }
  }

  function preloadVoices(keys: readonly VoiceKey[]): void {
    try {
      if (ctx === null || disposed) return;
      if (!voiceWanted()) return;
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
        if (!Object.hasOwn(loadedManifest.files, key)) continue;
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

  function setBusy(next: boolean): void {
    try {
      if (busy === next) return;
      busy = next;
      if (busy || disposed) return;
      const held = heldPreload;
      heldPreload = null;
      if (held !== null) preloadVoices(held);
      pumpPrefetch();
    } catch {
      // Background loading is best effort.
    }
  }

  /* board scopes (R5633000) */

  /**
   * A board that leaves cuts the voice lines and effects it started, as it cuts its music intro
   * and sting (R1351, R3332002). Fades the scope's speaking line, drops its waiting and delayed
   * lines as `dropped`, and ramps each cue the scope booked that has not finished to silence.
   * Lines and cues sent outside any scope are untouched. `silenceVoice` is unchanged.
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
    waitingForTables = waitingForTables.filter((item) => item.scope !== rec);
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
      try {
        if (rec.closed || disposed) return fallback;
        return run();
      } catch {
        return fallback;
      }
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
    timers.clear();
    unsubscribeLifecycle?.();
    unsubscribeSfx();
    unsubscribe?.();
    unsubscribe = null;
    if (channel?.phase === "speaking") {
      try {
        speech?.cancel();
      } catch {
        // Nothing to stop.
      }
    }
    setChannel(null);
    speakingListeners.clear();
    stateListeners.clear();
    waiting = [];
    waitingForTables = [];
    heldPreload = null;
    prefetchRest = null;
    if (ctx !== null) {
      try {
        void ctx.close().catch(() => {});
      } catch {
        // Already closed.
      }
    }
  }

  const unsubscribeLifecycle = lifecycle?.subscribe(onLifecycle) ?? null;

  return {
    state,
    unlock,
    playSfx,
    playVoice,
    playEffect,
    scope,
    playPickup,
    preloadVoices,
    setBusy,
    log: () => entries.slice(),
    clearLog: () => {
      entries = [];
    },
    contextsCreated: () => created,
    // The channel as it stands, with no side effect: a React snapshot reads it during render. A line
    // past its end is released by its own timer (startFile, speakNow), which reports the change.
    speaking: () => channel !== null,
    subscribeSpeaking: (listener) => {
      speakingListeners.add(listener);
      return () => {
        speakingListeners.delete(listener);
      };
    },
    musicOutput: () => (ctx === null || buses === null || disposed ? null : { context: ctx, input: buses.music }),
    // R3332002, R4512000: the effects bus is closed while the page is hidden, as every effect and voice is.
    sfxOutput: () =>
      ctx === null || buses === null || disposed || visibility() === "hidden"
        ? null
        : { context: ctx, input: buses.sfx },
    // R4512000: the crowd bus is closed while the page is hidden, as effects and voices are.
    crowdOutput: () =>
      ctx === null || buses === null || disposed || visibility() === "hidden"
        ? null
        : { context: ctx, crowd: buses.crowd },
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
