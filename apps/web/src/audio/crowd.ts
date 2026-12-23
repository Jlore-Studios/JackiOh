// The crowd's reactions to public events, and the patrons' murmurs between them. It owns no game
// data: callers pass damage amounts and landing tiers already present in the rendered event stream.

import { CROWD_FEEL, damageFeel, UNIT_SLAM, type SlamTier } from "../game/damageFeel.ts";
import { SCOPE_CLOSE_FADE_S, SFX_RETRIGGER_MS } from "./constants.ts";
import { noiseBuffer } from "./noise.ts";
import type { AudioEngine } from "./types.ts";

type CrowdOutput = { context: AudioContext; crowd: AudioNode };
type CrowdCapableEngine = AudioEngine & { crowdOutput(): CrowdOutput | null };
type Cancel = () => void;
/** R5633000: a reaction still sounding, so a board that leaves can cut it. */
type Sounding = { context: AudioContext; source: AudioBufferSourceNode; gain: GainNode };

export type CrowdDirector = {
  start(): void;
  observeDamage(amount: number): void;
  /** #185: a landing Unit's tier; a Large one murmurs, a Huge one stirs, a MASSIVE one excites. */
  observeSlam(tier: SlamTier): void;
  /** R8890000: the patrons stop and no new hit is heard; a reaction already waiting plays out with its tail. */
  end(): void;
  dispose(): void;
};

export type CrowdDirectorOptions = {
  engine: AudioEngine;
  later?: (ms: number, run: () => void) => Cancel;
};

const PATRON_VARIANTS = [0.82, 0.94, 1.06, 1.18] as const;
type ReactionKind = keyof typeof CROWD_FEEL.reactionMs;
/** The reactions an event can start; cheer and applause only ever follow one. */
type CrowdReaction = "ooh" | "gasp" | "roar";
const REACTION_RANK: Readonly<Record<CrowdReaction, number>> = { ooh: 1, gasp: 2, roar: 3 };
const SLAM_CROWD: Readonly<Record<"none" | "murmur" | "anticipation" | "excited", CrowdReaction | null>> = {
  none: null,
  murmur: "ooh",
  anticipation: "gasp",
  excited: "roar",
};

function defaultLater(ms: number, run: () => void): Cancel {
  const timer = window.setTimeout(run, ms);
  return () => window.clearTimeout(timer);
}

/** Small deterministic stream; the soundscape varies without affecting gameplay RNG. */
function sequence(seed: number): () => number {
  let value = seed;
  return () => {
    value = (value * 1664525 + 1013904223) >>> 0;
    return value / 0x1_0000_0000;
  };
}

function spatialGain(output: CrowdOutput, gain: GainNode, pan: number): StereoPannerNode {
  const panner = output.context.createStereoPanner();
  panner.pan.value = pan;
  gain.connect(panner);
  panner.connect(output.crowd);
  return panner;
}

function patron(output: CrowdOutput, variant: number, pan: number): void {
  const { context } = output;
  const length = 0.34;
  const source = context.createBufferSource();
  const filter = context.createBiquadFilter();
  const gain = context.createGain();
  source.buffer = noiseBuffer(context);
  filter.type = "bandpass";
  filter.frequency.value = 800 * variant;
  filter.Q.value = 1.5;
  gain.gain.setValueAtTime(0.0001, context.currentTime);
  gain.gain.linearRampToValueAtTime(0.08, context.currentTime + 0.03);
  gain.gain.exponentialRampToValueAtTime(0.0001, context.currentTime + length);
  source.connect(filter);
  filter.connect(gain);
  const panner = spatialGain(output, gain, pan);
  source.start();
  source.stop(context.currentTime + length);
  source.onended = () => {
    source.disconnect();
    filter.disconnect();
    gain.disconnect();
    panner.disconnect();
  };
}

/** The tick's last sound, per engine: `playSfx`'s own retrigger clock does not see a crowd sound. */
const lastTickAt = new WeakMap<object, number>();

/**
 * B54: the Crowd slider's answer, one centred patron murmur on the crowd bus, so it sounds at the level the
 * slider sets (the master still scales it, R669). Nothing sounds while the crowd bus is closed (R4512000) or
 * its context is not running (§10.11 Autoplay), and a tick within SFX_RETRIGGER_MS of the last one is refused,
 * so a drag does not rattle. Returns whether a murmur was started.
 */
export function crowdTick(engine: AudioEngine, nowMs: number = performance.now()): boolean {
  const output = (engine as Partial<CrowdCapableEngine>).crowdOutput?.() ?? null;
  if (output === null || output.context.state !== "running") return false;
  const last = lastTickAt.get(engine);
  if (last !== undefined && nowMs - last < SFX_RETRIGGER_MS) return false;
  lastTickAt.set(engine, nowMs);
  patron(output, PATRON_VARIANTS[0], 0);
  return true;
}

function reaction(output: CrowdOutput, kind: ReactionKind, pan: number, sounding: Set<Sounding>): void {
  const { context } = output;
  const durationMs = kind === "applause" ? CROWD_FEEL.applauseTailMs : CROWD_FEEL.reactionMs[kind];
  const seconds = durationMs / 1000;
  const source = context.createBufferSource();
  const filter = context.createBiquadFilter();
  const gain = context.createGain();
  const baseHz = kind === "ooh" ? 620 : kind === "gasp" ? 430 : kind === "cheer" ? 510 : kind === "roar" ? 270 : 360;
  source.buffer = noiseBuffer(context);
  filter.type = "bandpass";
  filter.frequency.value = baseHz;
  filter.Q.value = 0.8;
  gain.gain.setValueAtTime(0.0001, context.currentTime);
  gain.gain.linearRampToValueAtTime(kind === "roar" ? 0.42 : kind === "applause" ? 0.3 : 0.24, context.currentTime + 0.06);
  gain.gain.exponentialRampToValueAtTime(0.0001, context.currentTime + seconds);
  source.connect(filter);
  filter.connect(gain);
  const panner = spatialGain(output, gain, pan);
  source.start();
  source.stop(context.currentTime + seconds);
  const record: Sounding = { context, source, gain };
  sounding.add(record);
  source.onended = () => {
    sounding.delete(record);
    source.disconnect();
    filter.disconnect();
    gain.disconnect();
    panner.disconnect();
  };
}

/** R5633000: each reaction still sounding ramps to silence over SCOPE_CLOSE_FADE_S and stops. */
function silence(sounding: Set<Sounding>): void {
  for (const { context, source, gain } of sounding) {
    try {
      const t = context.currentTime;
      gain.gain.cancelScheduledValues(t);
      gain.gain.setTargetAtTime(0, t, SCOPE_CLOSE_FADE_S / 3);
      source.stop(t + SCOPE_CLOSE_FADE_S);
    } catch {
      // Already gone.
    }
  }
  sounding.clear();
}

export function createCrowdDirector(options: CrowdDirectorOptions): CrowdDirector {
  const later = options.later ?? defaultLater;
  const next = sequence(0x43524f57); // "CROW"
  let running = false;
  let ending = false;
  let connected = false;
  let timer: Cancel | null = null;
  let debounce: Cancel | null = null;
  const reactionTimers = new Set<Cancel>();
  const sounding = new Set<Sounding>();
  let pending: { kind: CrowdReaction; tails: boolean } | null = null;

  const clearTimers = (): void => {
    timer?.();
    timer = null;
    debounce?.();
    debounce = null;
  };

  const clearReactionTimers = (): void => {
    for (const cancel of reactionTimers) cancel();
    reactionTimers.clear();
  };

  // §10.11 Autoplay: read the crowd bus afresh per sound (the engine may rebuild it); a sound due on a
  // stopped context is dropped, never saved to burst out on resume.
  const live = (): CrowdOutput | null => {
    const output = (options.engine as Partial<CrowdCapableEngine>).crowdOutput?.() ?? null;
    return output !== null && output.context.state === "running" ? output : null;
  };

  const connect = (): void => {
    if (!running || ending || connected || live() === null) return;
    connected = true;
    const schedulePatron = (): void => {
      if (!running || ending || !connected) return;
      const span = CROWD_FEEL.patronMaxMs - CROWD_FEEL.patronMinMs;
      const wait = CROWD_FEEL.patronMinMs + Math.round(next() * span);
      timer = later(wait, () => {
        const output = live();
        if (output !== null) {
          patron(
            output,
            PATRON_VARIANTS[Math.floor(next() * PATRON_VARIANTS.length)] ?? PATRON_VARIANTS[0],
            next() * 2 - 1,
          );
        }
        schedulePatron();
      });
    };
    schedulePatron();
  };

  // Resetting this quiet period per reaction makes a resolution settle on its strongest moment.
  const observe = (kind: CrowdReaction, tails: boolean): void => {
    if (!running || ending || live() === null) return;
    if (pending === null || REACTION_RANK[kind] > REACTION_RANK[pending.kind] || (REACTION_RANK[kind] === REACTION_RANK[pending.kind] && tails)) {
      pending = { kind, tails };
    }
    debounce?.();
    debounce = later(CROWD_FEEL.reactionDebounceMs, () => {
      debounce = null;
      const due = pending;
      pending = null;
      const output = live();
      if (output === null || due === null) return;
      reaction(output, due.kind, next() * 2 - 1, sounding);
      const addTail = (delayMs: number, tail: ReactionKind): void => {
        let cancel: Cancel = () => undefined;
        cancel = later(delayMs, () => {
          reactionTimers.delete(cancel);
          const tailOutput = live();
          if (running && tailOutput !== null) reaction(tailOutput, tail, next() * 2 - 1, sounding);
        });
        reactionTimers.add(cancel);
      };
      if (due.tails && due.kind === "gasp") addTail(CROWD_FEEL.cheerDelayMs, "cheer");
      if (due.tails && due.kind === "roar") addTail(CROWD_FEEL.applauseDelayMs, "applause");
    });
  };

  const stateOff = options.engine.subscribeState(() => connect());

  return {
    start() {
      running = true;
      connect();
    },
    observeDamage(amount) {
      const kind = damageFeel(amount).crowd;
      if (kind !== "none") observe(kind, true);
    },
    observeSlam(tier) {
      const kind = SLAM_CROWD[UNIT_SLAM[tier].crowd];
      // #185: the crowd is neutral, so a landing draws no cheer or applause after it.
      if (kind !== null) observe(kind, false);
    },
    end() {
      if (ending) return;
      ending = true;
      timer?.();
      timer = null;
    },
    dispose() {
      silence(sounding);
      running = false;
      clearTimers();
      clearReactionTimers();
      stateOff();
      connected = false;
    },
  };
}
