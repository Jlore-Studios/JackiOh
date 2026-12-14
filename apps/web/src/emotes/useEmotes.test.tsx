// useEmotes: the React half of the emote session (R643, R644), the dealt hand's R1342 and R1343
// included; the pure half is proved in session.test.ts. The engine seam is SoundSink's two methods,
// so it is a pair of spies. `useEmotes` injects no clock of its own, so the faked `Date.now` drives
// both the session's `until` and the expiry timeout's delay.

import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";

import { EMOTE_COOLDOWN_MS, EMOTE_IDS, type EmoteId, type PortraitId } from "@jackioh/shared";

import { VOICE_PRIORITY } from "../audio/constants.ts";
import { loadSoundTables } from "../audio/soundTablesLoader.ts";
import type { SoundSink } from "../audio/types.ts";
import { EMOTE_EMOJI_MS } from "./config.ts";
import { DEFAULT_EMOTE_HAND, type EmoteHands } from "./hand.ts";
import { useEmotes } from "./useEmotes.ts";

/** Two dealt hands (the engine's for "seed-actor" holds p1's, R1341). */
const HANDS: EmoteHands = {
  p1: ["greetings", "thanks", "threaten", "laugh", "wahWah", "wave", "thumbsUp", "party"],
  p2: ["wellPlayed", "oops", "thanks", "sob", "clap", "skull", "cool", "gasp"],
};

type Sink = SoundSink & {
  playSfx: ReturnType<typeof vi.fn>;
  playVoice: ReturnType<typeof vi.fn>;
  playEffect: ReturnType<typeof vi.fn>;
};

function engineSpy(): Sink {
  return { playSfx: vi.fn(() => true), playVoice: vi.fn(() => true), playEffect: vi.fn(() => true) };
}

type Options = {
  portraits?: { p1: PortraitId; p2: PortraitId } | null;
  hands?: EmoteHands | null;
  emit?: (emote: EmoteId) => void;
  canSend?: boolean;
  engine?: SoundSink | null;
  globalMute?: boolean;
  you?: "p1" | "p2";
  match?: unknown;
};

function hook(initial: Options = {}) {
  return renderHook((opts: Options) => useEmotes(opts), { initialProps: initial });
}

beforeAll(async () => {
  await loadSoundTables();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("R642 the dealt portraits", () => {
  it("R642 portraitOf reads the server's frame, and vanilla before one arrives", () => {
    const dealt = hook({ portraits: { p1: "gary", p2: "shredder" } });
    expect(dealt.result.current.portraitOf("p1")).toBe("gary");
    expect(dealt.result.current.portraitOf("p2")).toBe("shredder");

    const waiting = hook();
    expect(waiting.result.current.portraitOf("p1")).toBe("vanilla");
    expect(waiting.result.current.portraitOf("p2")).toBe("vanilla");
    waiting.unmount();
  });
});

describe("R643 a local send", () => {
  it("R643 an admitted send shows and sounds at once, then is emitted — no relay waited on", () => {
    const engine = engineSpy();
    const emit = vi.fn();
    const { result } = hook({
      portraits: { p1: "gary", p2: "shredder" },
      emit,
      engine,
      you: "p1",
    });

    let sent = false;
    act(() => {
      sent = result.current.send("p1", "greetings");
    });

    expect(sent).toBe(true);
    expect(result.current.visible("p1")).toMatchObject({
      emote: "greetings",
      text: "Hey there, friend! Feeling lucky?",
    });
    // The voice channel got the portrait's own defId before the wire ever could have relayed.
    expect(engine.playVoice).toHaveBeenCalledWith("emote-gary", "greetings", 0, VOICE_PRIORITY.react);
    expect(engine.playSfx).not.toHaveBeenCalled();
    expect(emit).toHaveBeenCalledTimes(1);
    expect(emit).toHaveBeenCalledWith("greetings");
  });

  it("R643 a send the gate drops emits nothing, plays nothing and leaves the menu's reading true", () => {
    const engine = engineSpy();
    const emit = vi.fn();
    const { result } = hook({ emit, engine, you: "p1" });

    act(() => {
      expect(result.current.send("p1", "laugh")).toBe(true);
    });
    expect(engine.playSfx).toHaveBeenCalledWith("emoteLaugh");

    let again = true;
    act(() => {
      again = result.current.send("p1", "laugh");
    });

    expect(again).toBe(false);
    const gate = result.current.gate("p1");
    expect(gate.ok).toBe(false);
    if (gate.ok === false) expect(gate.retryAfterMs).toBeGreaterThan(0);
    expect(result.current.visible("p1")).toMatchObject({ emote: "laugh" });
    expect(emit).toHaveBeenCalledTimes(1);
    expect(engine.playSfx).toHaveBeenCalledTimes(1);
  });

  it("R643 the gate the menu reads opens again once the cooldown has passed", () => {
    vi.useFakeTimers();
    const emit = vi.fn();
    const { result } = hook({ emit, engine: null, hands: HANDS });

    act(() => {
      expect(result.current.send("p1", "thanks")).toBe(true);
      expect(result.current.send("p1", "thanks")).toBe(false);
    });
    expect(result.current.gate("p1").ok).toBe(false);

    act(() => {
      vi.advanceTimersByTime(EMOTE_COOLDOWN_MS);
    });

    expect(result.current.gate("p1").ok).toBe(true);
    act(() => {
      expect(result.current.send("p1", "thanks")).toBe(true);
    });
    expect(emit).toHaveBeenCalledTimes(2);
  });
});

describe("R7097000 a send while the route cannot send", () => {
  it("R7097000 a send while canSend is false shows nothing, plays nothing, emits nothing and returns false", () => {
    const engine = engineSpy();
    const emit = vi.fn();
    const { result } = hook({ emit, engine, you: "p1", canSend: false });

    expect(result.current.canSend).toBe(false);
    for (const emote of ["greetings", "laugh"] as const) {
      let sent = true;
      act(() => {
        sent = result.current.send("p1", emote);
      });
      expect(sent, emote).toBe(false);
    }
    expect(result.current.visible("p1")).toBeNull();
    expect(emit).not.toHaveBeenCalled();
    expect(engine.playSfx).not.toHaveBeenCalled();
    expect(engine.playVoice).not.toHaveBeenCalled();
  });

  it("R7097000 an offline send spends none of the limit, and omitted canSend behaves exactly as today", () => {
    vi.useFakeTimers();
    const engine = engineSpy();
    const emit = vi.fn();
    const { result, rerender } = hook({ emit, engine, you: "p1", canSend: false });

    act(() => {
      expect(result.current.send("p1", "laugh")).toBe(false);
    });
    // The socket is back: the same emote goes out at once, the offline pick having spent nothing.
    rerender({ emit, engine, you: "p1", canSend: true });
    expect(result.current.canSend).toBe(true);
    expect(result.current.gate("p1").ok).toBe(true);
    act(() => {
      expect(result.current.send("p1", "laugh")).toBe(true);
    });
    expect(result.current.visible("p1")).toMatchObject({ emote: "laugh" });
    expect(emit).toHaveBeenCalledTimes(1);
    expect(engine.playSfx).toHaveBeenCalledTimes(1);

    // A route with no socket (practice, hotseat, the AI) passes none, and sends as it always did.
    const local = hook({ you: "p1" });
    expect(local.result.current.canSend).toBe(true);
    act(() => {
      expect(local.result.current.send("p1", "greetings")).toBe(true);
    });
    expect(local.result.current.visible("p1")).toMatchObject({ emote: "greetings" });
  });

  it("R7097000 a received emote still shows while canSend is false", () => {
    const { result } = hook({ canSend: false, you: "p1" });
    act(() => {
      expect(result.current.receive("p2", "laugh")).toBe(true);
    });
    expect(result.current.visible("p2")).toMatchObject({ emote: "laugh" });
  });
});

describe("R1342 R1343 the seat's dealt hand", () => {
  it("R1343 handOf reads each seat's dealt hand, and the default hand for a seat with none", () => {
    const dealt = hook({ hands: HANDS });
    expect(dealt.result.current.handOf("p1")).toEqual(HANDS.p1);
    expect(dealt.result.current.handOf("p2")).toEqual(HANDS.p2);
    dealt.unmount();

    // A match tells the client its own hand alone: the other seat reads the default.
    const own = hook({ hands: { p2: HANDS.p2 } });
    expect(own.result.current.handOf("p2")).toEqual(HANDS.p2);
    expect(own.result.current.handOf("p1")).toEqual(DEFAULT_EMOTE_HAND);
    own.unmount();

    const waiting = hook();
    expect(waiting.result.current.handOf("p1")).toEqual(DEFAULT_EMOTE_HAND);
    waiting.unmount();
  });

  it("R1342 a send outside the seat's hand shows nothing, sounds nothing, emits nothing and spends no limit", () => {
    vi.useFakeTimers();
    const engine = engineSpy();
    const emit = vi.fn();
    const { result } = hook({ hands: HANDS, emit, engine, you: "p1" });
    const outside = EMOTE_IDS.filter((id) => !(HANDS.p1 ?? []).includes(id));
    expect(outside.length).toBeGreaterThan(0);

    act(() => {
      for (const emote of outside) expect(result.current.send("p1", emote), emote).toBe(false);
    });
    expect(result.current.visible("p1")).toBeNull();
    expect(emit).not.toHaveBeenCalled();
    expect(engine.playSfx).not.toHaveBeenCalled();
    expect(engine.playVoice).not.toHaveBeenCalled();
    // …so the gate is as open as before the refusals, and a dealt emote goes out at once.
    expect(result.current.gate("p1").ok).toBe(true);
    act(() => {
      expect(result.current.send("p1", "party")).toBe(true);
    });
    expect(emit).toHaveBeenCalledWith("party");
  });

  it("R1342 each seat is held to its own hand: p2 may send what p1 may not", () => {
    const emit = vi.fn();
    const { result } = hook({ hands: HANDS, emit, engine: null });
    act(() => {
      expect(result.current.send("p1", "skull")).toBe(false);
      expect(result.current.send("p2", "skull")).toBe(true);
    });
    expect(emit).toHaveBeenCalledTimes(1);
  });
});

describe("R643 an opponent's emote", () => {
  it("R643 a received emote shows its sticker or bubble and plays its sound", () => {
    const engine = engineSpy();
    const { result } = hook({ portraits: { p1: "vanilla", p2: "shredder" }, engine, you: "p1" });

    act(() => {
      expect(result.current.receive("p2", "threaten")).toBe(true);
    });

    expect(result.current.visible("p2")).toMatchObject({
      emote: "threaten",
      text: "TARGET ACQUIRED. SHREDDING.",
    });
    expect(engine.playVoice).toHaveBeenCalledWith("emote-shredder", "threaten", 0, VOICE_PRIORITY.react);

    act(() => {
      expect(result.current.receive("p2", "sob")).toBe(true);
    });
    expect(result.current.visible("p2")).toMatchObject({ emote: "sob", text: null });
    expect(engine.playSfx).toHaveBeenCalledWith("emoteSob");
  });

  it("R643 a muted player's emote shows nothing and plays no sound", () => {
    const engine = engineSpy();
    const { result } = hook({ engine });

    act(() => {
      result.current.mute("p2");
    });
    expect(result.current.muted("p2")).toBe(true);

    let landed = true;
    act(() => {
      landed = result.current.receive("p2", "greetings");
    });

    expect(landed).toBe(false);
    expect(result.current.visible("p2")).toBeNull();
    expect(engine.playVoice).not.toHaveBeenCalled();
    expect(engine.playSfx).not.toHaveBeenCalled();
  });

  it("R643 mute takes the muted player's standing bubble down with it", () => {
    const { result } = hook({});

    act(() => {
      result.current.receive("p2", "laugh");
    });
    expect(result.current.visible("p2")).not.toBeNull();

    act(() => {
      result.current.mute("p2");
    });

    expect(result.current.visible("p2")).toBeNull();
    expect(result.current.muted("p2")).toBe(true);
  });

  it("R643 the device's muteOpponentEmotes setting silences every seat but you, live", () => {
    const engine = engineSpy();
    const { result, rerender } = hook({ engine, globalMute: false, you: "p1" });

    act(() => {
      result.current.receive("p2", "wellPlayed");
    });
    expect(result.current.visible("p2")).not.toBeNull();

    // The setting flips mid-match: the opponent's standing bubble leaves and they are muted.
    rerender({ engine, globalMute: true, you: "p1" });

    expect(result.current.muted("p2")).toBe(true);
    expect(result.current.muted("p1")).toBe(false);
    expect(result.current.visible("p2")).toBeNull();

    act(() => {
      expect(result.current.receive("p2", "angry")).toBe(false);
      expect(result.current.send("p1", "greetings")).toBe(true);
    });
    expect(result.current.visible("p1")?.emote).toBe("greetings");
    expect(engine.playVoice).toHaveBeenCalledTimes(2); // p2's own line, then yours — the muted one never played
  });

  it("R643 in a hotseat the seat on move is the one the setting spares", () => {
    // Hotseat hands `you` the seat whose turn it is; globalMute mutes only the other.
    const { result, rerender } = hook({ globalMute: true, you: "p1" });
    expect(result.current.muted("p2")).toBe(true);
    expect(result.current.muted("p1")).toBe(false);

    rerender({ globalMute: true, you: "p2" });

    expect(result.current.muted("p1")).toBe(true);
  });
});

describe("R643 one emote per player, expiring on its own span", () => {
  it("R643 a newer emote replaces the old, and the old show's timer cannot take it down", () => {
    vi.useFakeTimers();
    const { result } = hook({});

    act(() => {
      result.current.receive("p2", "sob");
    });
    act(() => {
      vi.advanceTimersByTime(EMOTE_EMOJI_MS / 2);
      result.current.receive("p2", "laugh");
    });
    const shown = result.current.visible("p2");
    expect(shown?.emote).toBe("laugh");

    act(() => {
      vi.advanceTimersByTime(EMOTE_EMOJI_MS / 2);
    });
    expect(result.current.visible("p2")).toBe(shown);

    act(() => {
      vi.advanceTimersByTime(EMOTE_EMOJI_MS / 2);
    });
    expect(result.current.visible("p2")).toBeNull();
  });

  it("R643 the bubble leaves when its span is up", () => {
    vi.useFakeTimers();
    const { result } = hook({});

    act(() => {
      result.current.receive("p2", "yawn");
    });
    expect(result.current.visible("p2")).not.toBeNull();

    act(() => {
      vi.advanceTimersByTime(EMOTE_EMOJI_MS - 1);
    });
    expect(result.current.visible("p2")).not.toBeNull();

    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(result.current.visible("p2")).toBeNull();
  });

  it("R643 a nulled engine still shows the emote — sound is cosmetic, the bubble is not", () => {
    const { result } = hook({ engine: null });

    act(() => {
      expect(result.current.receive("p2", "thanks")).toBe(true);
    });

    expect(result.current.visible("p2")).toMatchObject({ emote: "thanks", text: "Thanks. Simple as that." });
  });
});

describe("R643 one session per match", () => {
  // Stable identities: an inline `match: {}` in `rerender` would be a new match every render.
  const GAME_A = {};
  const GAME_B = {};
  const GAME_C = {};

  it("R643 a new match starts unmuted and bubble-free on every seat", () => {
    const { result, rerender } = hook({ match: GAME_A });

    act(() => {
      expect(result.current.receive("p1", "laugh")).toBe(true);
      result.current.mute("p2");
    });
    expect(result.current.visible("p1")).not.toBeNull();
    expect(result.current.muted("p2")).toBe(true);

    // The same identity keeps the session: the mute and the standing bubble survive.
    rerender({ match: GAME_A });
    expect(result.current.muted("p2")).toBe(true);
    expect(result.current.visible("p1")).not.toBeNull();

    // A new match drops the mute and the standing bubble, on every seat.
    rerender({ match: GAME_B });
    expect(result.current.muted("p1")).toBe(false);
    expect(result.current.muted("p2")).toBe(false);
    expect(result.current.visible("p1")).toBeNull();
    expect(result.current.visible("p2")).toBeNull();

    // And muting works again in the new game.
    act(() => {
      result.current.mute("p2");
      expect(result.current.receive("p2", "greetings")).toBe(false);
    });
    expect(result.current.muted("p2")).toBe(true);
  });

  it("R643 a new match re-applies the device mute, and dropping the setting frees the next game", () => {
    const { result, rerender } = hook({ globalMute: true, you: "p1", match: GAME_A });
    expect(result.current.muted("p2")).toBe(true);
    expect(result.current.muted("p1")).toBe(false);
    act(() => {
      expect(result.current.receive("p2", "greetings")).toBe(false);
    });

    rerender({ globalMute: true, you: "p1", match: GAME_B });
    expect(result.current.muted("p2")).toBe(true);
    act(() => {
      expect(result.current.receive("p2", "greetings")).toBe(false);
    });

    rerender({ globalMute: false, you: "p1", match: GAME_C });
    expect(result.current.muted("p2")).toBe(false);
    act(() => {
      expect(result.current.receive("p2", "greetings")).toBe(true);
    });
    expect(result.current.visible("p2")).not.toBeNull();
  });

  it("R643 a new match resets the shared limiter", () => {
    const { result, rerender } = hook({ match: GAME_A });

    act(() => {
      expect(result.current.send("p1", "greetings")).toBe(true);
    });
    expect(result.current.gate("p1").ok).toBe(false);

    rerender({ match: GAME_B });

    expect(result.current.gate("p1").ok).toBe(true);
  });
});
