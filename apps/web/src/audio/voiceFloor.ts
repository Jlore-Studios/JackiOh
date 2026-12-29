// The floor of a mode where several speak (R9967001): whoever has something to say asks for it, and is told when it is
// theirs. One speaks at a time, on the engine's one voice channel, so whatever holds that channel holds the floor.
//
//   const withdraw = floor.ask({ priority, waitMs, speak: () => engine.playVoice(…), missed: () => {…} });
//
// Requests made together are heard together: the highest priority speaks, whoever asked first. A higher one also cuts
// in on a lower one that is speaking. The rest wait, each for as long as it said it would.

import type { AudioEngine, VoicePriority } from "./types.ts";

export type FloorRequest = {
  /** Its claim, as the engine ranks lines (VOICE_PRIORITY): hand the engine the same one. */
  priority: VoicePriority;
  /** The longest it waits for the floor, in ms. 0, the default: now or never. */
  waitMs?: number;
  /** The floor is its own: it starts its line now, on the engine. False when it said nothing after all. */
  speak: () => boolean;
  /** Its wait is over and it was never told to speak. Not called once it is withdrawn or cleared. */
  missed?: () => void;
};

export type VoiceFloor = {
  /** Asks to speak; the answer comes later, never within the call. Returns the way to withdraw. */
  ask(request: FloorRequest): () => void;
  /** Whether one asking with `priority` would speak at once, were nobody else waiting. */
  open(priority: VoicePriority): boolean;
  /** Drops everyone who waits. What is being said is left to end. */
  clear(): void;
};

export type FloorClock = {
  now(): number;
  /** Runs `run` in `ms`; returns the way to cancel it. */
  later(ms: number, run: () => void): () => void;
};

const PAGE_CLOCK: FloorClock = {
  now: () => performance.now(),
  later: (ms, run) => {
    const id = setTimeout(run, ms);
    return () => {
      clearTimeout(id);
    };
  },
};

type Waiting = FloorRequest & { until: number };

export function createVoiceFloor(
  channel: Pick<AudioEngine, "speaking" | "subscribeSpeaking">,
  clock: FloorClock = PAGE_CLOCK,
): VoiceFloor {
  let waiting: Waiting[] = [];
  /** The claim of the line the floor was last given to; null once it ended, and for a line that never asked. */
  let held: VoicePriority | null = null;
  let cancelNext: (() => void) | null = null;
  /** Listening to the channel, from a request until nobody waits or speaks. */
  let unsubscribe: (() => void) | null = null;

  function next(): Waiting | null {
    let best: Waiting | null = null;
    for (const request of waiting) if (best === null || request.priority > best.priority) best = request;
    if (best === null || !channel.speaking()) return best;
    return held !== null && best.priority > held ? best : null;
  }

  function hear(): void {
    cancelNext?.();
    cancelNext = null;
    for (let request = next(); request !== null; request = next()) {
      waiting = waiting.filter((other) => other !== request);
      const before = held;
      held = request.priority;
      if (!request.speak()) held = before;
    }
    const now = clock.now();
    const late = waiting.filter((request) => request.until <= now);
    waiting = waiting.filter((request) => request.until > now);
    if (waiting.length > 0) cancelNext = clock.later(Math.min(...waiting.map((request) => request.until)) - now, hear);
    rest();
    for (const request of late) request.missed?.();
  }

  function rest(): void {
    if (waiting.length > 0 || channel.speaking()) return;
    unsubscribe?.();
    unsubscribe = null;
  }

  function onSpeaking(): void {
    if (channel.speaking()) return;
    held = null;
    hearSoon();
    rest();
  }

  function hearSoon(): void {
    if (waiting.length === 0) return;
    cancelNext?.();
    cancelNext = clock.later(0, hear);
  }

  return {
    ask(request) {
      unsubscribe ??= channel.subscribeSpeaking(onSpeaking);
      const asked: Waiting = { ...request, until: clock.now() + (request.waitMs ?? 0) };
      waiting.push(asked);
      hearSoon();
      return () => {
        waiting = waiting.filter((other) => other !== asked);
      };
    },
    open: (priority) => !channel.speaking() || (held !== null && priority > held),
    clear() {
      waiting = [];
      cancelNext?.();
      cancelNext = null;
      rest();
    },
  };
}
