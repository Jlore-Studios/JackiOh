// The music player (SPEC §10.11 "Music", R631) keeps requests idempotent and changes tracks on bar
// lines; stings hand off there and station tracks resume where they left off. The opponent's turn is
// a mix, not a track; focus, mute or zero volume prevent new playback.
// Card intros (R1350, R1351) play above and duck the bed, take precedence over every track, and use their
// own cache. Nothing fetches or decodes during animation (B58); failures retry on a later request.
// R3332002: a card's sting is its intro's opening, cut to MUSIC_STING_S, on the effects bus beside the
// music, never ducking it; it shares the intros' cache, and a newer sting cuts the last.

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
  MUSIC_LEAD_S,
  MUSIC_OPEN_LOWPASS_HZ,
  MUSIC_OPPONENT_GAIN,
  MUSIC_OPPONENT_LOWPASS_HZ,
  MUSIC_STING_FADE_S,
  MUSIC_STING_GAIN,
  MUSIC_STING_S,
  MUSIC_TURN_TC_S,
} from "./constants.ts";
import { fetchAudioBytes, getAudioEngine } from "./engine.ts";
import { isStationTrack, musicUrl } from "./musicData.ts";
import { loadSoundTables, onSoundTablesLoaded, soundTablesNow, type SoundTables } from "./soundTablesLoader.ts";
import { readAudioSettings, subscribeAudioSettings } from "./settings.ts";
import { savingData } from "../net/saveData.ts";
import type { AudioEngine, AudioSettings, MusicManifest, MusicTrack } from "./types.ts";

export type MusicRequest = {
  /** The track that should play; null for silence. */
  track: string | null;
  /** A sting to play first, when the request starts from silence or the menu (a match's start). */
  intro?: string | null;
  opponentTurn?: boolean;
};

/** "sting": a card's intro cut to its opening (R3332002), started at `at`. */
export type MusicLogEntry = { kind: "start" | "stop" | "sting"; track: string; at: number };

export type MusicPlayer = {
  request(request: MusicRequest): void;
  /**
   * R1350: plays a card's intro over the music, ducking it until the intro's music ends; a second one
   * cuts the first (R1351). Ignored muted, at zero, or while the context is not running.
   */
  playIntro(id: string): void;
  /** R1351: cuts the intro playing (or about to) short with MUSIC_INTRO_CUT_FADE_S, and lets the bed back up. */
  stopIntro(): void;
  /**
   * R3332002: plays a card's intro cut to its first MUSIC_STING_S, the card's sting, on the effects bus;
   * a second one cuts the first. Ignored muted, with the effects at zero, or while the context is not running.
   */
  playSting(id: string): void;
  /** R3332002: fades a sting sounding out with MUSIC_INTRO_CUT_FADE_S and calls off one still loading; the board leaving asks for it. */
  stopSting(): void;
  preloadIntros(ids: readonly string[]): void;
  intro(): string | null;
  /** Forgets where each station track left off (a new match). */
  resetResume(): void;
  preload(ids: readonly string[]): void;
  setBusy(busy: boolean): void;
  /** The track playing or about to take over, else null. */
  current(): string | null;
  wanted(): string | null;
  opponentTurn(): boolean;
  log(): readonly MusicLogEntry[];
  dispose(): void;
};

export type FocusPort = { focused(): boolean; subscribe(listener: () => void): () => void };

export type MusicPlayerOptions = {
  engine?: () => AudioEngine;
  manifest?: MusicManifest;
  fetchBytes?: (url: string) => Promise<ArrayBuffer>;
  focus?: FocusPort | null;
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

type Fade = { t0: number; v0: number; t1: number; v1: number };

type Voice = {
  id: string;
  track: MusicTrack;
  source: AudioBufferSourceNode;
  gain: GainNode;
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

/** The track's own time at context time `t`, wrapped into its loop. */
function trackTime(voice: Voice, t: number): number {
  let u = t - voice.origin;
  const { loop, loopStart, loopEnd } = voice.track;
  if (loop && loopStart !== null && loopEnd !== null && u >= loopEnd) u = loopStart + ((u - loopStart) % (loopEnd - loopStart));
  return u;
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
    void loadSoundTables().catch(() => {});
  }
  const fetchBytes = options.fetchBytes ?? ((url: string) => fetchAudioBytes(url, "music"));
  const focusPort = options.focus === undefined ? browserFocus() : options.focus;
  const settings = options.settings ?? readAudioSettings;
  const subscribeSettings = options.subscribeSettings ?? subscribeAudioSettings;
  const saveData = options.saveData ?? savingData;

  let graph: Graph | null = null;
  let voices: Voice[] = [];
  let want: { track: string | null; intro: string | null } = { track: null, intro: null };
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
  let heldPreload: string[] = [];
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
    applyFocus();
    sync();
  });
  const unsubscribeFocus = focusPort?.subscribe(() => applyFocus()) ?? null;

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
      unwatch = e.subscribeState(() => quietly(sync));
    }
    return e;
  }

  function audible(): boolean {
    const s = settings();
    return !s.muted && s.music > 0;
  }

  /** R3332002: a sting plays on the effects bus, so it follows the effects' volume, not the music's. */
  function stingAudible(): boolean {
    const s = settings();
    return !s.muted && s.sfx > 0;
  }

  /* graph */

  function ensureGraph(): Graph | null {
    const out = engine().musicOutput();
    if (out === null) return null;
    if (graph !== null && graph.ctx === out.context) return graph;
    // A new context (a test swapped the engine): the old one's voices went with it, and buffers
    // decoded by the dead context must be re-decoded on the new one.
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
    // A rebuilt graph re-issues the focus ramp on the next sync even when the wanted level equals
    // the cached one; a first graph starts at its level with no ramp to issue.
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
    // The resume is always a ramp from silence over MUSIC_FOCUS_TC_S: cancel first so nothing
    // scheduled while hidden jumps or tears on return, and never jump straight to the target.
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
    const source = g.ctx.createBufferSource();
    source.buffer = buffer;
    if (track.loop && track.loopStart !== null && track.loopEnd !== null) {
      source.loop = true;
      source.loopStart = track.loopStart;
      source.loopEnd = track.loopEnd;
    }
    const gain = g.ctx.createGain();
    gain.gain.setValueAtTime(0, at);
    gain.gain.linearRampToValueAtTime(1, at + fadeIn);
    source.connect(gain);
    gain.connect(g.bed);
    const voice: Voice = { id, track, source, gain, origin: at - offset, startAt: at, fade: { t0: at, v0: 0, t1: at + fadeIn, v1: 1 }, stopping: false };
    source.onended = () => {
      voices = voices.filter((v) => v !== voice);
      quietly(() => gain.disconnect());
    };
    source.start(at, offset);
    voices.push(voice);
    push({ kind: "start", track: id, at });
    return voice;
  }

  function fadeOut(voice: Voice, at: number, fade: number): void {
    if (voice.stopping || graph === null) return;
    voice.stopping = true;
    push({ kind: "stop", track: voice.id, at });
    if (at <= voice.startAt) {
      // Never heard: it is called off before its start.
      voices = voices.filter((v) => v !== voice);
      quietly(() => voice.source.stop(graph?.ctx.currentTime ?? 0));
      quietly(() => voice.gain.disconnect());
      return;
    }
    if (voice.track.loop && isStationTrack(voice.id)) {
      const bar = barLength(voice.track);
      resumeAt.set(voice.id, Math.floor(trackTime(voice, at) / bar + 1e-6) * bar);
    }
    const g = gainAt(voice.fade, at);
    const param = voice.gain.gain;
    param.cancelScheduledValues(at);
    if (voice.fade.t1 > at && voice.fade.t0 < at) param.linearRampToValueAtTime(g, at);
    else param.setValueAtTime(g, at);
    param.linearRampToValueAtTime(0, at + fade);
    voice.fade = { t0: at, v0: g, t1: at + fade, v1: 0 };
    voice.source.stop(at + fade + STOP_GRACE_S);
  }

  /** Fades a track in at a sting's speed if it opens on one, else at a crossfade's. */
  function fadeInFor(id: string, offset: number): number {
    const track = loadedManifest?.files[id];
    if (track === undefined) return MUSIC_FADE_S;
    return offset === 0 && (!track.loop || track.intro > 0) ? MUSIC_HANDOFF_FADE_S : MUSIC_FADE_S;
  }

  /** The playing track's next bar line from `soon`, unless that is further off than MUSIC_BAR_WAIT_MAX_S. */
  function nextBar(voice: Voice, now: number, soon: number): number {
    const bar = barLength(voice.track);
    const next = voice.origin + Math.ceil((soon - voice.origin) / bar - 1e-6) * bar;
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
      if (top()?.id === target) return;
      if (!audible() || loadedManifest.files[target] === undefined) return;

      // What is sounding now, and what waits to follow it (a sting's next track).
      const waiting = active.filter((v) => v.startAt > soon);
      const sounding = active.filter((v) => v.startAt <= soon);
      const lead = sounding[sounding.length - 1] ?? null;
      const sting = lead !== null && !lead.track.loop && lead.track.handoff !== null ? lead : null;
      // A sting leads in only from silence or a screen's music, never inside a match's own music.
      const intro = want.intro !== null && loadedManifest.files[want.intro] !== undefined && sting === null && (lead === null || !isStationTrack(lead.id, loadedManifest)) ? want.intro : null;

      const missing = (intro === null ? [target] : [intro, target]).filter((id) => !decoded.has(id));
      // A track that failed waits for the next request that names it, not every idle (setBusy).
      if (missing.includes(target) && failed.has(target)) return;
      if (missing.length > 0) {
        // B58: nothing loads during an animation burst; setBusy(false) comes back here.
        if (busy) return;
        for (const id of missing) {
          void decode(id).then((buffer) => {
            // A sting that cannot be had is skipped, so the track it leads into still plays.
            if (buffer === null) failed.add(id);
            if (buffer === null && id === want.intro) want = { ...want, intro: null };
            if (buffer !== null || id === intro) sync();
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
          for (const v of sounding) fadeOut(v, at, MUSIC_FADE_S);
        }
        const introBuffer = intro === null ? undefined : decoded.get(intro);
        const started = intro === null || introBuffer === undefined ? null : startVoice(intro, introBuffer, at, 0, MUSIC_HANDOFF_FADE_S);
        if (intro !== null) want = { ...want, intro: null };
        // The target may be the very track fading out from `at` (a change undone before it landed):
        // the new copy then starts exactly where the old one is, so the two crossfade into one.
        const fading = voices.find((v) => v.stopping && v.id === target && Math.abs(v.fade.t0 - at) < 1e-6 && v.startAt < at);
        if (started !== null && started.track.handoff !== null) {
          at += started.track.handoff;
          fadeIn = MUSIC_HANDOFF_FADE_S;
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

  /**
   * The intro's first MUSIC_STING_S on the effects bus: held at MUSIC_STING_GAIN, faded out over the
   * last MUSIC_STING_FADE_S and stopped. Unlike an intro it ducks nothing: it is an effect among effects.
   */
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
        want = { track: request.track, intro };
        if (request.track !== null) failed.delete(request.track);
        if (intro !== null) failed.delete(intro);
      }
      const turn = request.opponentTurn ?? false;
      let retry = false;
      if (turn !== opponent) {
        opponent = turn;
        quietly(applyTurn);
        // A turn boundary is when a track that failed to load (a passing network error) is tried
        // again: often enough to recover within a match, rarely enough to cost nothing.
        retry = failed.size > 0;
        failed.clear();
      }
      if (changed || retry) sync();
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
        // Nothing waits for a resume, as no intro does: a sting asked for on a stopped context is dropped.
        if (ensureGraph() === null || !running() || graph === null) return;
        const c = graph.ctx;
        // As R1351 keeps an intro: a sting still sounding is not restarted by its own card again.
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
    setBusy(next) {
      busy = next;
      if (!busy) {
        pumpPreload();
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
      unwatch?.();
      for (const v of voices) {
        quietly(() => v.source.stop());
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
