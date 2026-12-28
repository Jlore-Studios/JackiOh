// The music player (SPEC §10.11 "Music", R631): idempotent requests, track changes on bar lines,
// station tracks resume where they left off. The opponent's turn is a mix, not a track.
// Card intros (R1350, R1351) duck the bed and take precedence. No fetch or decode during animation (B58).
// R3332002: a card's sting is its intro's opening cut to MUSIC_STING_S, on the effects bus, never ducking.
// R9098000: a wanted track that failed is tried again on an event, or a few timed times.

import {
  MUSIC_BAR_WAIT_MAX_S,
  MUSIC_BYTES_MAX,
  MUSIC_DECODED_MAX,
  MUSIC_FADE_S,
  MUSIC_FOCUS_TC_S,
  MUSIC_HANDOFF_FADE_S,
  MUSIC_INTRO_BYTES_MAX,
  MUSIC_INTRO_CUT_FADE_S,
  MUSIC_INTRO_DECODED_MAX,
  MUSIC_INTRO_DUCK_ATTACK_TC_S,
  MUSIC_INTRO_DUCK_GAIN,
  MUSIC_INTRO_DUCK_RELEASE_TC_S,
  MUSIC_INTRO_GAIN,
  MUSIC_INTRO_LATE_S,
  MUSIC_JOIN_FADE_S,
  MUSIC_LEAD_S,
  MUSIC_OPEN_LOWPASS_HZ,
  MUSIC_OPPONENT_GAIN,
  MUSIC_OPPONENT_LOWPASS_HZ,
  MUSIC_RETRY_FIRST_MS,
  MUSIC_RETRY_MAX,
  MUSIC_STING_FADE_S,
  MUSIC_STING_GAIN,
  MUSIC_STING_S,
  MUSIC_STEM_IN_S,
  MUSIC_STEM_OUT_S,
  MUSIC_TURN_TC_S,
} from "./constants.ts";
import { fetchAudioBytes, getAudioEngine } from "./engine.ts";
import { isStationTrack, musicUrl, resumesTrack } from "./musicData.ts";
import { loadSoundTables, onSoundTablesLoaded, soundTablesNow, startSoundTables, type SoundTables } from "./soundTablesLoader.ts";
import { readAudioSettings, subscribeAudioSettings } from "./settings.ts";
import { savingData } from "../net/saveData.ts";
import type { AudioEngine, AudioSettings, MusicManifest, MusicTrack } from "./types.ts";

export type MusicRequest = {
  /** The track that should play; null for silence. */
  track: string | null;
  /** A sting to play first, when the request starts from silence or the menu (a match's start). */
  intro?: string | null;
  opponentTurn?: boolean;
  /** R9953000: comes in on the playing track's next beat, the old one gone at once, rather than on its bar line. */
  onBeat?: boolean;
  /** R9953001: each stem's gain, 0 for one left out; every stem plays where this is. A change lands on the beat. */
  stems?: Readonly<Record<string, number>>;
};

/** "sting": a card's intro cut to its opening (R3332002), started at `at`. */
export type MusicLogEntry = { kind: "start" | "stop" | "sting"; track: string; at: number };

export type MusicPlayer = {
  request(request: MusicRequest): void;
  /** R1350: a card's intro, ducking the music; a second cuts the first (R1351). Ignored muted, at zero or stopped. */
  playIntro(id: string): void;
  /** R1351: cuts the intro playing (or about to) short with MUSIC_INTRO_CUT_FADE_S, and lets the bed back up. */
  stopIntro(): void;
  /** R3332002: a card's sting on the effects bus; a second cuts the first. Ignored muted, at zero or stopped. */
  playSting(id: string): void;
  /** R3332002: fades the sting (MUSIC_INTRO_CUT_FADE_S) and cancels a loading one; R9799000 says when. */
  stopSting(): void;
  preloadIntros(ids: readonly string[]): void;
  intro(): string | null;
  /** Forgets where each station track left off (a new match). */
  resetResume(): void;
  preload(ids: readonly string[]): void;
  /** R9953000: fetched and decoded ahead of a change that can't wait, between animation bursts. */
  prepare(ids: readonly string[]): void;
  setBusy(busy: boolean): void;
  /** The track playing or about to take over, else null. */
  current(): string | null;
  wanted(): string | null;
  opponentTurn(): boolean;
  log(): readonly MusicLogEntry[];
  dispose(): void;
};

export type FocusPort = { focused(): boolean; subscribe(listener: () => void): () => void };
/** Calls its listeners when the network comes back (the browser's `online`). */
export type OnlinePort = { subscribe(listener: () => void): () => void };

export type MusicPlayerOptions = {
  engine?: () => AudioEngine;
  manifest?: MusicManifest;
  fetchBytes?: (url: string) => Promise<ArrayBuffer>;
  focus?: FocusPort | null;
  online?: OnlinePort | null;
  settings?: () => AudioSettings;
  subscribeSettings?: (listener: (s: AudioSettings) => void) => () => void;
  saveData?: () => boolean; // default shared savingData() (R4363000); tests pass an explicit port
};

const LOG_MAX = 100;
/** How long after a faded voice falls silent its source is stopped. */
const STOP_GRACE_S = 0.02;

export function browserFocus(): FocusPort | null {
  if (typeof document === "undefined" || typeof window === "undefined") return null;
  return {
    focused: () => document.visibilityState !== "hidden" && document.hasFocus(),
    subscribe(listener) {
      document.addEventListener("visibilitychange", listener);
      window.addEventListener("blur", listener);
      window.addEventListener("focus", listener);
      return () => {
        document.removeEventListener("visibilitychange", listener);
        window.removeEventListener("blur", listener);
        window.removeEventListener("focus", listener);
      };
    },
  };
}

export function browserOnline(): OnlinePort | null {
  if (typeof window === "undefined") return null;
  return {
    subscribe(listener) {
      window.addEventListener("online", listener);
      return () => window.removeEventListener("online", listener);
    },
  };
}

type Fade = { t0: number; v0: number; t1: number; v1: number };

type Voice = {
  id: string;
  track: MusicTrack;
  /** One, or one a stem, all started at one instant. */
  sources: AudioBufferSourceNode[];
  gain: GainNode;
  stems: { name: string; gain: GainNode; fade: Fade }[];
  /** The context time at which the track's own time is 0 (its bar grid hangs off this). */
  origin: number;
  startAt: number;
  fade: Fade;
  stopping: boolean;
};

/** R1350: a card's intro, from its start until its source ends or it is cut. `end` is its music's end. */
type Clip = { id: string; source: AudioBufferSourceNode; gain: GainNode; startAt: number; end: number; stopping: boolean };

/** R3332002: a card's sting, from its start until its source ends or a newer one cuts it. `fade` is its fade-out. */
type Sting = { id: string; source: AudioBufferSourceNode; gain: GainNode; startAt: number; fade: Fade; stopping: boolean };

type Graph = { ctx: AudioContext; bed: GainNode; filter: BiquadFilterNode; turn: GainNode; focus: GainNode };

function barLength(track: MusicTrack): number {
  return (60 / track.bpm) * track.beatsPerBar;
}

function gainAt(fade: Fade, t: number): number {
  if (t <= fade.t0) return fade.v0;
  if (t >= fade.t1) return fade.v1;
  return fade.v0 + ((fade.v1 - fade.v0) * (t - fade.t0)) / (fade.t1 - fade.t0);
}

/** `u` seconds into a track, wrapped into its loop. */
function wrapped(u: number, { loop, loopStart, loopEnd }: Pick<MusicTrack, "loop" | "loopStart" | "loopEnd">): number {
  if (!loop || loopStart === null || loopEnd === null || u < loopEnd) return u;
  return loopStart + ((u - loopStart) % (loopEnd - loopStart));
}

/** The track's own time at context time `t`, wrapped into its loop. */
const trackTime = (voice: Voice, t: number): number => wrapped(t - voice.origin, voice.track);

/** Moves `param` from where `fade` has it at `at` to `to`, over `seconds`, and answers its new fade. */
function moveTo(param: AudioParam, fade: Fade, at: number, to: number, seconds: number): Fade {
  const v0 = gainAt(fade, at);
  param.cancelScheduledValues(at);
  if (fade.t1 > at && fade.t0 < at) param.linearRampToValueAtTime(v0, at);
  else param.setValueAtTime(v0, at);
  param.linearRampToValueAtTime(to, at + seconds);
  return { t0: at, v0, t1: at + seconds, v1: to };
}

export function createMusicPlayer(options: MusicPlayerOptions = {}): MusicPlayer {
  const engineOf = options.engine ?? getAudioEngine;
  let loadedManifest: MusicManifest | null = options.manifest ?? soundTablesNow()?.musicManifest ?? null;
  let pendingTableIntro: string | null = null;
  let pendingTableSting: string | null = null;

  function onTablesLoaded(tables: SoundTables): void {
    if (disposed) return;
    if (options.manifest === undefined) loadedManifest = tables.musicManifest;
    sync();
    pumpPreload();
    quietly(pumpPrepare);
    if (pendingTableIntro !== null) {
      const id = pendingTableIntro;
      pendingTableIntro = null;
      player.playIntro(id);
    }
    if (pendingTableSting !== null) {
      const id = pendingTableSting;
      pendingTableSting = null;
      player.playSting(id);
    }
  }

  if (loadedManifest === null) {
    onSoundTablesLoaded(onTablesLoaded);
    startSoundTables();
  }
  const fetchBytes = options.fetchBytes ?? ((url: string) => fetchAudioBytes(url, "music"));
  const focusPort = options.focus === undefined ? browserFocus() : options.focus;
  const onlinePort = options.online === undefined ? browserOnline() : options.online;
  const settings = options.settings ?? readAudioSettings;
  const subscribeSettings = options.subscribeSettings ?? subscribeAudioSettings;
  const saveData = options.saveData ?? savingData;

  let graph: Graph | null = null;
  let voices: Voice[] = [];
  type Want = { track: string | null; intro: string | null; onBeat: boolean; stems: MusicRequest["stems"] };
  let want: Want = { track: null, intro: null, onBeat: false, stems: undefined };
  let opponent = false;
  /** The turn mix and focus level the graph was last set to; null until the graph exists. */
  let appliedTurn: boolean | null = null;
  let appliedFocus: number | null = null;
  let busy = false;
  let disposed = false;
  let entries: MusicLogEntry[] = [];
  const resumeAt = new Map<string, number>();
  const bytes = new Map<string, Promise<ArrayBuffer | null>>();
  const decoded = new Map<string, AudioBuffer>();
  const decoding = new Map<string, Promise<AudioBuffer | null>>();
  /** Tracks whose file could not be fetched or decoded (retried below). */
  const failed = new Set<string>();
  /** Those whose bytes arrived and would not decode: no timed try, the same bytes would fail again. */
  const undecodable = new Set<string>();
  /** R9098000: the pending timed try, and how many the wanted track has had. */
  let retryTimer: ReturnType<typeof setTimeout> | null = null;
  let retries = 0;
  let heldPreload: string[] = [];
  let heldPrepare: string[] = [];
  /** R1350: the intro playing, the one being loaded (with the context time it was asked for), and their caches. */
  let clip: Clip | null = null;
  let pendingIntro: { id: string; asked: number } | null = null;
  const introBytes = new Map<string, Promise<ArrayBuffer | null>>();
  const introDecoded = new Map<string, AudioBuffer>();
  let heldIntroPreload: string[] = [];
  /** R3332002: the sting playing, and the one being loaded (with the context time it was asked for). */
  let sting: Sting | null = null;
  let pendingSting: { id: string; asked: number } | null = null;
  let watched: AudioEngine | null = null;
  let unwatch: (() => void) | null = null;
  const unsubscribeSettings = subscribeSettings(() => {
    forgetFailure();
    applyFocus();
    sync();
  });
  const unsubscribeFocus =
    focusPort?.subscribe(() => {
      // Blur and hiding call this too: only a return tries a failed track again.
      if (focusPort.focused() && forgetFailure()) sync();
      applyFocus();
    }) ?? null;
  const unsubscribeOnline =
    onlinePort?.subscribe(() => {
      if (forgetFailure()) sync();
    }) ?? null;

  function quietly(run: () => void): void {
    try {
      run();
    } catch {
      // Music is never worth an error: drop the change, keep the page.
    }
  }

  function push(entry: MusicLogEntry): void {
    entries.push(entry);
    if (entries.length > LOG_MAX) entries.splice(0, entries.length - LOG_MAX);
  }

  function engine(): AudioEngine {
    const e = engineOf();
    if (e !== watched) {
      unwatch?.();
      watched = e;
      unwatch = e.subscribeState(() => {
        quietly(sync);
        quietly(pumpPrepare);
      });
    }
    return e;
  }

  function audible(): boolean {
    const s = settings();
    return !s.muted && s.music > 0;
  }

  /** R3332002: a sting follows the effects' volume, not the music's. */
  function stingAudible(): boolean {
    const s = settings();
    return !s.muted && s.sfx > 0;
  }

  /* graph */

  function ensureGraph(): Graph | null {
    const out = engine().musicOutput();
    if (out === null) return null;
    if (graph !== null && graph.ctx === out.context) return graph;
    // A new context: buffers decoded by the dead one must be re-decoded.
    const rebuilt = graph !== null;
    voices = [];
    clip = null;
    pendingIntro = null;
    sting = null;
    pendingSting = null;
    introDecoded.clear();
    decoded.clear();
    const ctx = out.context;
    const bed = ctx.createGain();
    const filter = ctx.createBiquadFilter();
    filter.type = "lowpass";
    filter.frequency.value = opponent ? MUSIC_OPPONENT_LOWPASS_HZ : MUSIC_OPEN_LOWPASS_HZ;
    const turn = ctx.createGain();
    turn.gain.value = opponent ? MUSIC_OPPONENT_GAIN : 1;
    const focus = ctx.createGain();
    focus.gain.value = focusTarget();
    bed.connect(filter);
    filter.connect(turn);
    turn.connect(focus);
    focus.connect(out.input);
    graph = { ctx, bed, filter, turn, focus };
    appliedTurn = opponent;
    // A rebuilt graph re-issues the focus ramp on the next sync even at the cached level.
    appliedFocus = rebuilt ? null : focus.gain.value;
    return graph;
  }

  function running(): boolean {
    return graph !== null && graph.ctx.state === "running";
  }

  function focusTarget(): number {
    if (settings().playMusicInBackground || focusPort === null) return 1;
    return focusPort.focused() ? 1 : 0;
  }

  /** Ramps the focus level to where it should be, once the context runs (`sync` calls it again after a resume). */
  function applyFocus(): void {
    if (graph === null || !running()) return;
    const target = focusTarget();
    if (target === appliedFocus) return;
    appliedFocus = target;
    // Always ramp from silence: cancel first so nothing scheduled while hidden jumps or tears on return.
    const now = graph.ctx.currentTime;
    graph.focus.gain.cancelScheduledValues(now);
    graph.focus.gain.setTargetAtTime(target, now, MUSIC_FOCUS_TC_S);
  }

  function applyTurn(): void {
    if (graph === null || !running() || appliedTurn === opponent) return;
    appliedTurn = opponent;
    const t = graph.ctx.currentTime;
    graph.filter.frequency.setTargetAtTime(opponent ? MUSIC_OPPONENT_LOWPASS_HZ : MUSIC_OPEN_LOWPASS_HZ, t, MUSIC_TURN_TC_S);
    graph.turn.gain.setTargetAtTime(opponent ? MUSIC_OPPONENT_GAIN : 1, t, MUSIC_TURN_TC_S);
  }

  /* retries (R9098000) */

  function clearRetry(): void {
    if (retryTimer !== null) clearTimeout(retryTimer);
    retryTimer = null;
  }

  /** Forgets the wanted track's failure alone (a match's stings stay skipped); true if it had failed. */
  function forgetFailure(): boolean {
    if (want.track === null || !failed.delete(want.track)) return false;
    clearRetry();
    return true;
  }

  /** Schedules the next timed try of a failed download, if one is left. Safe to call again. */
  function armRetry(id: string): void {
    if (disposed || retryTimer !== null || id !== want.track || !failed.has(id) || undecodable.has(id)) return;
    if (retries >= MUSIC_RETRY_MAX || !audible() || saveData()) return;
    retryTimer = setTimeout(() => {
      retryTimer = null;
      // R4363000: asked to save data since it was armed, so only an event or a new want tries again.
      if (saveData() || !forgetFailure()) return;
      retries += 1;
      sync();
    }, MUSIC_RETRY_FIRST_MS * 2 ** retries);
  }

  /* loading */

  function fetchCached(id: string): Promise<ArrayBuffer | null> {
    const cached = bytes.get(id);
    if (cached !== undefined) {
      bytes.delete(id);
      bytes.set(id, cached);
      return cached;
    }
    const track = loadedManifest?.files[id];
    if (track === undefined) return Promise.resolve(null);
    const pending = (async (): Promise<ArrayBuffer | null> => {
      try {
        return await fetchBytes(musicUrl(id, track.hash));
      } catch {
        return null;
      }
    })();
    bytes.set(id, pending);
    // A failure is not kept: the next time the track is wanted, it is fetched again.
    void pending.then((raw) => {
      if (raw === null && bytes.get(id) === pending) bytes.delete(id);
    });
    while (bytes.size > MUSIC_BYTES_MAX) {
      const oldest = bytes.keys().next().value;
      if (oldest === undefined) break;
      bytes.delete(oldest);
    }
    return pending;
  }

  function decode(id: string): Promise<AudioBuffer | null> {
    const ready = decoded.get(id);
    if (ready !== undefined) {
      decoded.delete(id);
      decoded.set(id, ready);
      return Promise.resolve(ready);
    }
    const pending = decoding.get(id);
    if (pending !== undefined) return pending;
    const c = graph?.ctx ?? null;
    const job = (async (): Promise<AudioBuffer | null> => {
      try {
        const raw = await fetchCached(id);
        if (raw === null) undecodable.delete(id);
        if (raw === null || c === null) return null;
        const buffer = await c.decodeAudioData(raw.slice(0));
        decoded.delete(id);
        decoded.set(id, buffer);
        while (decoded.size > MUSIC_DECODED_MAX) {
          const oldest = decoded.keys().next().value;
          if (oldest === undefined) break;
          decoded.delete(oldest);
        }
        return buffer;
      } catch {
        undecodable.add(id);
        return null;
      } finally {
        decoding.delete(id);
      }
    })();
    decoding.set(id, job);
    return job;
  }

  /* voices */

  function top(): Voice | null {
    for (let i = voices.length - 1; i >= 0; i -= 1) {
      const v = voices[i];
      if (v !== undefined && !v.stopping) return v;
    }
    return null;
  }

  function startVoice(id: string, buffer: AudioBuffer, at: number, offset: number, fadeIn: number): Voice | null {
    const g = graph;
    const track = loadedManifest?.files[id];
    if (g === null || track === undefined) return null;
    const gain = g.ctx.createGain();
    gain.gain.setValueAtTime(0, at);
    gain.gain.linearRampToValueAtTime(1, at + fadeIn);
    gain.connect(g.bed);
    const voice: Voice = { id, track, sources: [], gain, stems: [], origin: at - offset, startAt: at, fade: { t0: at, v0: 0, t1: at + fadeIn, v1: 1 }, stopping: false };
    const play = (into: GainNode, from: number, loopEnd: number | null): void => {
      const source = g.ctx.createBufferSource();
      source.buffer = buffer;
      if (track.loop && track.loopStart !== null && loopEnd !== null) {
        source.loop = true;
        source.loopStart = from + track.loopStart;
        source.loopEnd = from + loopEnd;
      }
      source.connect(into);
      source.onended = () => {
        voices = voices.filter((v) => v !== voice);
        quietly(() => gain.disconnect());
      };
      source.start(at, from + wrapped(offset, { ...track, loopEnd }));
      voice.sources.push(source);
    };
    if (track.stems === undefined) play(gain, 0, track.loopEnd);
    for (const { name, at: from, loopEnd } of track.stems ?? []) {
      const level = g.ctx.createGain();
      const v = stemGain(name);
      level.gain.setValueAtTime(v, at);
      level.connect(gain);
      voice.stems.push({ name, gain: level, fade: { t0: at, v0: v, t1: at, v1: v } });
      play(level, from, loopEnd);
    }
    voices.push(voice);
    push({ kind: "start", track: id, at });
    return voice;
  }

  const stemGain = (name: string): number => (want.stems === undefined ? 1 : (want.stems[name] ?? 0));

  /** R9953001: brings the stems to the gains asked for on the next beat, one that opens already full on it. */
  function moveStems(voice: Voice, now: number): void {
    const beat = nextOf(60 / voice.track.bpm, voice, now + MUSIC_LEAD_S + MUSIC_STEM_IN_S);
    for (const stem of voice.stems) {
      const to = stemGain(stem.name);
      if (stem.fade.v1 === to) continue;
      const opens = to > stem.fade.v1;
      const at = Math.max(voice.startAt, opens ? beat - MUSIC_STEM_IN_S : beat);
      stem.fade = moveTo(stem.gain.gain, stem.fade, at, to, opens ? MUSIC_STEM_IN_S : MUSIC_STEM_OUT_S);
    }
  }

  function fadeOut(voice: Voice, at: number, fade: number): void {
    if (voice.stopping || graph === null) return;
    voice.stopping = true;
    push({ kind: "stop", track: voice.id, at });
    if (at <= voice.startAt) {
      // Never heard: it is called off before its start.
      voices = voices.filter((v) => v !== voice);
      for (const source of voice.sources) quietly(() => source.stop(graph?.ctx.currentTime ?? 0));
      quietly(() => voice.gain.disconnect());
      return;
    }
    if (voice.track.loop && resumesTrack(voice.id)) {
      const bar = barLength(voice.track);
      resumeAt.set(voice.id, Math.floor(trackTime(voice, at) / bar + 1e-6) * bar);
    }
    voice.fade = moveTo(voice.gain.gain, voice.fade, at, 0, fade);
    for (const source of voice.sources) source.stop(at + fade + STOP_GRACE_S);
  }

  /** Fades a track in at a sting's speed if it opens on one, else at a crossfade's. */
  function fadeInFor(id: string, offset: number): number {
    const track = loadedManifest?.files[id];
    if (track === undefined) return MUSIC_FADE_S;
    return offset === 0 && (!track.loop || track.intro > 0) ? MUSIC_HANDOFF_FADE_S : MUSIC_FADE_S;
  }

  /** The first line from `soon` of a grid of `span` seconds that hangs off the voice's start. */
  const nextOf = (span: number, voice: Voice, soon: number): number => voice.origin + Math.ceil((soon - voice.origin) / span - 1e-6) * span;

  /** The playing track's next bar line (or beat, where one is asked for) from `soon`, unless that is further off than MUSIC_BAR_WAIT_MAX_S. */
  function nextBar(voice: Voice, now: number, soon: number): number {
    const next = nextOf(want.onBeat ? 60 / voice.track.bpm : barLength(voice.track), voice, soon);
    return next - now > MUSIC_BAR_WAIT_MAX_S ? soon : next;
  }

  /** Brings the speakers to what is wanted, loading first if needed. Never throws. */
  function sync(): void {
    if (disposed) return;
    quietly(() => {
      if (ensureGraph() === null || !running() || graph === null || loadedManifest === null) return;
      // Whatever changed while the context was suspended lands now.
      applyTurn();
      applyFocus();
      const now = graph.ctx.currentTime;
      const soon = now + MUSIC_LEAD_S;
      const target = want.track;
      const active = voices.filter((v) => !v.stopping);
      if (target === null) {
        for (const v of active) fadeOut(v, now, MUSIC_FADE_S);
        return;
      }
      const playing = top();
      if (playing?.id === target) {
        moveStems(playing, now);
        return;
      }
      if (!audible() || loadedManifest.files[target] === undefined) return;

      // What is sounding now, and what waits to follow it (a sting's next track).
      const waiting = active.filter((v) => v.startAt > soon);
      const sounding = active.filter((v) => v.startAt <= soon);
      const lead = sounding[sounding.length - 1] ?? null;
      const sting = lead !== null && !lead.track.loop && lead.track.handoff !== null ? lead : null;
      // A sting leads in only from silence or a screen's music, never inside a match's own music.
      const intro = want.intro !== null && loadedManifest.files[want.intro] !== undefined && sting === null && (lead === null || !isStationTrack(lead.id, loadedManifest)) ? want.intro : null;

      const missing = (intro === null ? [target] : [intro, target]).filter((id) => !decoded.has(id));
      // A track that failed waits for a new want, a turn change or a retry (R9098000), not every idle (setBusy).
      if (missing.includes(target) && failed.has(target)) return;
      if (missing.length > 0) {
        // B58: nothing loads during an animation burst; setBusy(false) comes back here.
        if (busy) return;
        for (const id of missing) {
          void decode(id).then((buffer) => {
            // An unavailable sting is skipped; its track still plays.
            if (buffer === null) failed.add(id);
            if (buffer === null && id === want.intro) want = { ...want, intro: null };
            if (buffer !== null || id === intro) sync();
            if (buffer === null) armRetry(id);
            else if (id === want.track) retries = 0;
          });
        }
        return;
      }

      let at: number;
      let fadeIn: number;
      let offset = 0;
      if (sting !== null) {
        // A sting plays on: the new track takes the place of whatever was to follow it.
        at = waiting[0]?.startAt ?? Math.max(soon, sting.origin + (sting.track.handoff ?? 0));
        for (const v of waiting) fadeOut(v, at, MUSIC_FADE_S);
        fadeIn = MUSIC_HANDOFF_FADE_S;
      } else {
        if (waiting.length > 0) {
          // A change is already on its way to a bar line: this one takes its place there.
          at = waiting[0]?.startAt ?? soon;
          for (const v of waiting) fadeOut(v, at, MUSIC_FADE_S);
        } else {
          at = lead === null ? soon : nextBar(lead, now, soon);
          for (const v of sounding) fadeOut(v, at, want.onBeat ? MUSIC_JOIN_FADE_S : MUSIC_FADE_S);
        }
        const introBuffer = intro === null ? undefined : decoded.get(intro);
        const started = intro === null || introBuffer === undefined ? null : startVoice(intro, introBuffer, at, 0, MUSIC_HANDOFF_FADE_S);
        if (intro !== null) want = { ...want, intro: null };
        // The target may be the track fading out (a change undone): start where it is, so they crossfade as one.
        const fading = voices.find((v) => v.stopping && v.id === target && Math.abs(v.fade.t0 - at) < 1e-6 && v.startAt < at);
        if (started !== null && started.track.handoff !== null) {
          at += started.track.handoff;
          offset = resumeAt.get(target) ?? 0;
          fadeIn = offset === 0 ? MUSIC_HANDOFF_FADE_S : MUSIC_FADE_S;
        } else if (fading !== undefined) {
          offset = trackTime(fading, at);
          fadeIn = MUSIC_FADE_S;
        } else {
          offset = resumeAt.get(target) ?? 0;
          fadeIn = fadeInFor(target, offset);
        }
      }
      const buffer = decoded.get(target);
      if (buffer !== undefined) startVoice(target, buffer, at, offset, fadeIn);
    });
  }

  /** R9953000: held as a preload is, and until the context runs, since the decoding is its. */
  function pumpPrepare(): void {
    if (busy || disposed || loadedManifest === null || saveData() || !audible() || ensureGraph() === null || !running()) return;
    const ids = heldPrepare;
    heldPrepare = [];
    for (const id of ids) if (loadedManifest.files[id] !== undefined) void decode(id);
  }

  function pumpPreload(): void {
    if (busy || disposed || loadedManifest === null) return;
    // R4363000: while the browser asks to save data, held preloads stay held.
    if (saveData()) return;
    if (audible()) {
      const ids = heldPreload;
      heldPreload = [];
      for (const id of ids) if (loadedManifest.files[id] !== undefined) void fetchCached(id);
    }
    // R3332002: an intro is its card's sting too, so it is fetched ahead while either can be heard.
    if (!audible() && !stingAudible()) return;
    const intros = heldIntroPreload;
    heldIntroPreload = [];
    for (const id of intros) if (loadedManifest.files[id] !== undefined) void fetchIntro(id);
  }

  /* a card's intro (R1350, R1351) */

  /** A track that plays once, as every intro is. */
  function isClip(id: string): boolean {
    const track = loadedManifest?.files[id];
    return track !== undefined && !track.loop && track.handoff !== null;
  }

  function fetchIntro(id: string): Promise<ArrayBuffer | null> {
    const cached = introBytes.get(id);
    if (cached !== undefined) {
      introBytes.delete(id);
      introBytes.set(id, cached);
      return cached;
    }
    const track = loadedManifest?.files[id];
    if (track === undefined) return Promise.resolve(null);
    const pending = (async (): Promise<ArrayBuffer | null> => {
      try {
        return await fetchBytes(musicUrl(id, track.hash));
      } catch {
        return null;
      }
    })();
    introBytes.set(id, pending);
    void pending.then((raw) => {
      if (raw === null && introBytes.get(id) === pending) introBytes.delete(id);
    });
    while (introBytes.size > MUSIC_INTRO_BYTES_MAX) {
      const oldest = introBytes.keys().next().value;
      if (oldest === undefined) break;
      introBytes.delete(oldest);
    }
    return pending;
  }

  async function decodeIntro(id: string, c: AudioContext): Promise<AudioBuffer | null> {
    try {
      const raw = await fetchIntro(id);
      if (raw === null) return null;
      const buffer = await c.decodeAudioData(raw.slice(0));
      introDecoded.delete(id);
      introDecoded.set(id, buffer);
      while (introDecoded.size > MUSIC_INTRO_DECODED_MAX) {
        const oldest = introDecoded.keys().next().value;
        if (oldest === undefined) break;
        introDecoded.delete(oldest);
      }
      return buffer;
    } catch {
      return null;
    }
  }

  function duckBed(from: number, until: number): void {
    if (graph === null) return;
    const param = graph.bed.gain;
    param.cancelScheduledValues(from);
    param.setTargetAtTime(MUSIC_INTRO_DUCK_GAIN, from, MUSIC_INTRO_DUCK_ATTACK_TC_S);
    param.setTargetAtTime(1, until, MUSIC_INTRO_DUCK_RELEASE_TC_S);
  }

  function cutClip(c: Clip, at: number): void {
    if (c.stopping) return;
    c.stopping = true;
    if (clip === c) clip = null;
    push({ kind: "stop", track: c.id, at });
    const from = Math.max(at, c.startAt);
    const param = c.gain.gain;
    param.cancelScheduledValues(from);
    param.setValueAtTime(MUSIC_INTRO_GAIN, from);
    param.linearRampToValueAtTime(0, from + MUSIC_INTRO_CUT_FADE_S);
    c.source.stop(from + MUSIC_INTRO_CUT_FADE_S + STOP_GRACE_S);
  }

  function startClip(id: string, buffer: AudioBuffer): void {
    const g = graph;
    const track = loadedManifest?.files[id];
    if (g === null || track === undefined) return;
    const at = g.ctx.currentTime + MUSIC_LEAD_S;
    if (clip !== null) cutClip(clip, at);
    const source = g.ctx.createBufferSource();
    source.buffer = buffer;
    const gain = g.ctx.createGain();
    // R2722000: the intro sits above the effects around it, while the bed under it drops away.
    gain.gain.value = MUSIC_INTRO_GAIN;
    source.connect(gain);
    gain.connect(g.focus);
    const mine: Clip = { id, source, gain, startAt: at, end: at + (track.handoff ?? track.duration), stopping: false };
    source.onended = () => {
      if (clip === mine) clip = null;
      quietly(() => gain.disconnect());
    };
    source.start(at);
    clip = mine;
    push({ kind: "start", track: id, at });
    duckBed(at, mine.end);
  }

  /* a card's sting (R3332002) */

  /** A newer sting cuts the last with an intro's cut fade, unless its own fade-out ends it sooner. */
  function cutSting(s: Sting, at: number): void {
    if (s.stopping) return;
    s.stopping = true;
    if (sting === s) sting = null;
    const from = Math.max(at, s.startAt);
    if (from + MUSIC_INTRO_CUT_FADE_S >= s.fade.t1) return;
    const param = s.gain.gain;
    param.cancelScheduledValues(from);
    param.setValueAtTime(gainAt(s.fade, from), from);
    param.linearRampToValueAtTime(0, from + MUSIC_INTRO_CUT_FADE_S);
    s.source.stop(from + MUSIC_INTRO_CUT_FADE_S + STOP_GRACE_S);
  }

  /** The intro's first MUSIC_STING_S at MUSIC_STING_GAIN, faded over MUSIC_STING_FADE_S; it ducks nothing. */
  function startSting(id: string, buffer: AudioBuffer): void {
    const g = graph;
    const out = engine().sfxOutput();
    if (g === null || out === null || out.context !== g.ctx) return;
    const at = g.ctx.currentTime + MUSIC_LEAD_S;
    if (sting !== null) cutSting(sting, at);
    const source = g.ctx.createBufferSource();
    source.buffer = buffer;
    const gain = g.ctx.createGain();
    const fade: Fade = { t0: at + MUSIC_STING_S - MUSIC_STING_FADE_S, v0: MUSIC_STING_GAIN, t1: at + MUSIC_STING_S, v1: 0 };
    gain.gain.value = MUSIC_STING_GAIN;
    gain.gain.setValueAtTime(MUSIC_STING_GAIN, fade.t0);
    gain.gain.linearRampToValueAtTime(0, fade.t1);
    source.connect(gain);
    gain.connect(out.input);
    const mine: Sting = { id, source, gain, startAt: at, fade, stopping: false };
    source.onended = () => {
      if (sting === mine) sting = null;
      quietly(() => gain.disconnect());
    };
    source.start(at);
    source.stop(fade.t1 + STOP_GRACE_S);
    sting = mine;
    push({ kind: "sting", track: id, at });
  }

  const player: MusicPlayer = {
    request(request) {
      if (disposed) return;
      const intro = request.intro ?? null;
      const changed = request.track !== want.track;
      if (changed) {
        clearRetry();
        retries = 0;
        want = { track: request.track, intro, onBeat: request.onBeat ?? false, stems: request.stems };
        if (request.track !== null) failed.delete(request.track);
        if (intro !== null) failed.delete(intro);
      }
      const turn = request.opponentTurn ?? false;
      let retry = false;
      if (turn !== opponent) {
        opponent = turn;
        quietly(applyTurn);
        // Retry failed tracks at turn boundaries: often enough to recover, rarely enough to cost nothing.
        retry = failed.size > 0;
        failed.clear();
        clearRetry();
      }
      const mixed = !changed && request.stems !== want.stems;
      if (mixed) want = { ...want, stems: request.stems };
      if (changed || retry || mixed) sync();
    },
    resetResume() {
      resumeAt.clear();
    },
    playIntro(id) {
      if (disposed) return;
      if (loadedManifest === null) {
        pendingTableIntro = id;
        void loadSoundTables().catch(() => {});
        return;
      }
      quietly(() => {
        if (!isClip(id) || !audible() || pendingIntro?.id === id) return;
        // Nothing waits for a resume: an intro asked for on a stopped context is dropped.
        if (ensureGraph() === null || !running() || graph === null) return;
        const c = graph.ctx;
        // R1351: an intro whose music still runs is not restarted by its own card again.
        if (clip !== null && !clip.stopping && clip.id === id && c.currentTime < clip.end) return;
        const ready = introDecoded.get(id);
        if (ready !== undefined) {
          pendingIntro = null;
          introDecoded.delete(id);
          introDecoded.set(id, ready);
          startClip(id, ready);
          return;
        }
        const ask = { id, asked: c.currentTime };
        pendingIntro = ask;
        void decodeIntro(id, c).then((buffer) => {
          // A newer intro, a stop, or a new context since: this one is no longer wanted.
          if (pendingIntro !== ask || disposed) return;
          pendingIntro = null;
          quietly(() => {
            if (buffer === null || graph === null || graph.ctx !== c || !running() || !audible()) return;
            if (c.currentTime - ask.asked > MUSIC_INTRO_LATE_S) return;
            startClip(id, buffer);
          });
        });
      });
    },
    stopIntro() {
      pendingTableIntro = null;
      pendingIntro = null;
      if (disposed || clip === null || graph === null) return;
      quietly(() => {
        if (graph === null || clip === null) return;
        const now = graph.ctx.currentTime;
        cutClip(clip, now);
        const param = graph.bed.gain;
        param.cancelScheduledValues(now);
        param.setTargetAtTime(1, now, MUSIC_INTRO_DUCK_RELEASE_TC_S);
      });
    },
    playSting(id) {
      if (disposed) return;
      if (loadedManifest === null) {
        pendingTableSting = id;
        void loadSoundTables().catch(() => {});
        return;
      }
      quietly(() => {
        if (!isClip(id) || !stingAudible() || pendingSting?.id === id) return;
        // A sting on a stopped context is dropped, as an intro is.
        if (ensureGraph() === null || !running() || graph === null) return;
        const c = graph.ctx;
        // As R1351: a sounding sting is not restarted by its own card.
        if (sting !== null && !sting.stopping && sting.id === id && c.currentTime < sting.fade.t1) return;
        const ready = introDecoded.get(id);
        if (ready !== undefined) {
          pendingSting = null;
          introDecoded.delete(id);
          introDecoded.set(id, ready);
          startSting(id, ready);
          return;
        }
        const ask = { id, asked: c.currentTime };
        pendingSting = ask;
        void decodeIntro(id, c).then((buffer) => {
          // A newer sting, or a new context since: this one is no longer wanted.
          if (pendingSting !== ask || disposed) return;
          pendingSting = null;
          quietly(() => {
            if (buffer === null || graph === null || graph.ctx !== c || !running() || !stingAudible()) return;
            if (c.currentTime - ask.asked > MUSIC_INTRO_LATE_S) return;
            startSting(id, buffer);
          });
        });
      });
    },
    stopSting() {
      pendingTableSting = null;
      pendingSting = null;
      if (disposed || sting === null || graph === null) return;
      quietly(() => {
        if (graph === null || sting === null) return;
        cutSting(sting, graph.ctx.currentTime);
      });
    },
    preloadIntros(ids) {
      heldIntroPreload = [...new Set([...heldIntroPreload, ...ids.filter((id) => !introBytes.has(id))])];
      pumpPreload();
    },
    intro: () => (clip !== null && !clip.stopping ? clip.id : null),
    preload(ids) {
      heldPreload = [...new Set([...heldPreload, ...ids])];
      pumpPreload();
    },
    prepare(ids) {
      if (disposed) return;
      heldPrepare = [...ids];
      quietly(pumpPrepare);
    },
    setBusy(next) {
      busy = next;
      if (!busy) {
        pumpPreload();
        quietly(pumpPrepare);
        sync();
      }
    },
    current: () => top()?.id ?? null,
    wanted: () => want.track,
    opponentTurn: () => opponent,
    log: () => entries.slice(),
    dispose() {
      if (disposed) return;
      disposed = true;
      pendingTableIntro = null;
      pendingTableSting = null;
      unsubscribeSettings();
      unsubscribeFocus?.();
      unsubscribeOnline?.();
      clearRetry();
      unwatch?.();
      for (const v of voices) {
        for (const source of v.sources) quietly(() => source.stop());
        quietly(() => v.gain.disconnect());
      }
      const c = clip;
      if (c !== null) {
        quietly(() => c.source.stop());
        quietly(() => c.gain.disconnect());
      }
      const s = sting;
      if (s !== null) {
        quietly(() => s.source.stop());
        quietly(() => s.gain.disconnect());
      }
      clip = null;
      pendingIntro = null;
      sting = null;
      pendingSting = null;
      voices = [];
      entries = [];
    },
  };
  return player;
}

let singleton: MusicPlayer | null = null;

/** The page's one player, made on first use against whichever engine `getAudioEngine()` returns. */
export function getMusicPlayer(): MusicPlayer {
  singleton ??= createMusicPlayer();
  return singleton;
}

/** Replace (or with null, drop) the singleton. Tests only. */
export function setMusicPlayerForTests(player: MusicPlayer | null): void {
  singleton?.dispose();
  singleton = player;
}
