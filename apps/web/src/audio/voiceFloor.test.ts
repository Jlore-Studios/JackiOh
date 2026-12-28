// R9967001: one floor for everybody who speaks in a mode, held to with a channel and a clock of the test's own.

import { beforeEach, describe, expect, it, vi } from "vitest";

import { createVoiceFloor, type VoiceFloor } from "./voiceFloor.ts";

const BARTENDER = -1;
const CARD = 1;
const TRAP = 2;

/** The engine's voice channel, by its rule: a higher rank cuts in, and whatever else it was given at once would queue. */
function fakeChannel() {
  const listeners = new Set<() => void>();
  let speaker: { name: string; rank: number; ends: ReturnType<typeof setTimeout> } | null = null;
  const said: string[] = [];
  const overlaps: string[] = [];
  const tell = (): void => {
    for (const listener of [...listeners]) listener();
  };
  return {
    said,
    overlaps,
    listeners,
    speaking: () => speaker !== null,
    subscribeSpeaking(listener: () => void) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    /** A line of `ms`, as `playVoice` starts it. */
    play(name: string, rank: number, ms: number): boolean {
      if (speaker !== null) {
        if (rank <= speaker.rank) overlaps.push(`${name} over ${speaker.name}`);
        clearTimeout(speaker.ends);
      }
      said.push(name);
      const ends = setTimeout(() => {
        speaker = null;
        tell();
      }, ms);
      speaker = { name, rank, ends };
      tell();
      return true;
    },
  };
}

let channel: ReturnType<typeof fakeChannel>;
let floor: VoiceFloor;

beforeEach(() => {
  vi.useFakeTimers();
  channel = fakeChannel();
  floor = createVoiceFloor(channel, {
    now: () => Date.now(),
    later: (ms, run) => {
      const id = setTimeout(run, ms);
      return () => {
        clearTimeout(id);
      };
    },
  });
  return () => {
    vi.useRealTimers();
  };
});

const ask = (name: string, priority: number, { ms = 1000, waitMs }: { ms?: number; waitMs?: number } = {}) => {
  const missed = vi.fn();
  const withdraw = floor.ask({ priority, ...(waitMs === undefined ? {} : { waitMs }), speak: () => channel.play(name, priority, ms), missed });
  return { missed, withdraw };
};

describe("R9967001 the floor", () => {
  it("R9967001 is told of a free floor after the call, never within it", () => {
    ask("card", CARD);
    expect(channel.said).toEqual([]);
    vi.advanceTimersByTime(0);
    expect(channel.said).toEqual(["card"]);
    expect([BARTENDER, CARD, TRAP].map((rank) => floor.open(rank))).toEqual([false, false, true]);
  });

  it("R9967001 of two that ask together the card speaks, though the bartender asked first, who then has their turn", () => {
    ask("bartender", BARTENDER, { waitMs: 2000 });
    ask("card", CARD);
    vi.advanceTimersByTime(999);
    expect(channel.said).toEqual(["card"]);
    vi.advanceTimersByTime(1);
    // Told a moment after the line ends.
    vi.advanceTimersByTime(1);
    expect(channel.said).toEqual(["card", "bartender"]);
    expect(channel.overlaps).toEqual([]);
  });

  it("R9967001 the bartender stays quiet once their wait is over, and is told so once", () => {
    ask("card", CARD, { ms: 1500 });
    const { missed } = ask("bartender", BARTENDER, { waitMs: 800 });
    vi.advanceTimersByTime(799);
    expect(missed).not.toHaveBeenCalled();
    vi.advanceTimersByTime(5000);
    expect(missed).toHaveBeenCalledTimes(1);
    expect(channel.said).toEqual(["card"]);
  });

  it("R9967001 a card cuts in on the bartender, and never on a card", () => {
    ask("bartender", BARTENDER, { ms: 3000 });
    vi.advanceTimersByTime(500);
    ask("first card", CARD);
    vi.advanceTimersByTime(100);
    const second = ask("second card", CARD);
    ask("trap", TRAP);
    vi.advanceTimersByTime(5000);
    expect(channel.said).toEqual(["bartender", "first card", "trap"]);
    expect(second.missed).toHaveBeenCalledTimes(1);
    expect(channel.overlaps).toEqual([]);
  });

  it("R9967001 cuts in on no line that did not ask", () => {
    channel.play("emote", BARTENDER, 1000);
    ask("card", CARD, { waitMs: 1500 });
    vi.advanceTimersByTime(900);
    expect(channel.said).toEqual(["emote"]);
    vi.advanceTimersByTime(200);
    expect(channel.said).toEqual(["emote", "card"]);
  });

  it("R9967001 passes to the next when one says nothing after all", () => {
    floor.ask({ priority: CARD, speak: () => false });
    ask("bartender", BARTENDER);
    vi.advanceTimersByTime(0);
    expect(channel.said).toEqual(["bartender"]);
  });

  it("R9967001 forgets one that withdraws and all that wait when it is cleared, and then stops listening", () => {
    ask("card", CARD);
    vi.advanceTimersByTime(0);
    const gone = ask("withdrawn", CARD, { waitMs: 5000 });
    gone.withdraw();
    const dropped = ask("cleared", CARD, { waitMs: 5000 });
    floor.clear();
    vi.advanceTimersByTime(10_000);
    expect(channel.said).toEqual(["card"]);
    expect(gone.missed).not.toHaveBeenCalled();
    expect(dropped.missed).not.toHaveBeenCalled();
    expect(channel.listeners.size).toBe(0);
  });

  it("R9967001 whoever asks, and however often, no two lines overlap", () => {
    for (let n = 0; n < 200; n += 1) {
      const rank = [BARTENDER, CARD, CARD, TRAP][n % 4] ?? CARD;
      ask(`${String(n)}`, rank, { ms: 400 + (n % 7) * 200, waitMs: (n % 5) * 300 });
      vi.advanceTimersByTime((n % 3) * 350);
    }
    vi.advanceTimersByTime(20_000);
    expect(channel.said.length).toBeGreaterThan(30);
    expect(channel.overlaps).toEqual([]);
  });
});
