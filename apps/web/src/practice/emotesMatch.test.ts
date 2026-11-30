// R643: a practice game's mutes belong to that game. Play again hands `usePracticeEmotes`
// a new config object on the same mount, which the hook passes as `useEmotes`' `match`, so
// every seat starts unmuted — or muted only while the device setting is on. The persona is
// stubbed silent through `bots`, so every bubble here is one the test received itself; unlike
// `emotes.test.ts` this file must not mock `../emotes/useEmotes`, since the real session is
// what is under test.

import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { PlayerId } from "@jackioh/shared";

import { resetSettings, writeSettings } from "../settings/store.ts";
import { baseView, withEvents } from "../test/fixtures.ts";
import type { BotAnswer } from "../wire/generated/BotAnswer.ts";
import type { BotCall } from "../wire/generated/BotCall.ts";
import type { PersonaStream } from "../wire/generated/PersonaStream.ts";
import { usePracticeEmotes } from "./emotes.ts";
import type { PracticeSnapshot, PracticeStartConfig } from "./protocol.ts";

vi.mock("../wasm/index.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../wasm/index.ts")>();
  return {
    ...actual,
    bots: (request: BotCall): BotAnswer => {
      if (request.call === "dealPersona") {
        return {
          answer: "persona",
          persona: { seed: request.seed, cursor: 0 } as unknown as PersonaStream,
          emotes: [],
        };
      }
      if (
        request.call === "personaEvents" ||
        request.call === "personaPlayerEmote" ||
        request.call === "personaTurnLong"
      ) {
        return { answer: "persona", persona: request.persona, emotes: [] };
      }
      return actual.bots(request);
    },
  };
});

type HookProps = {
  config: PracticeStartConfig | null;
  snapshot: PracticeSnapshot | null;
  aiSeat: PlayerId | null;
};

function configFor(seed: string, humanSeat: PlayerId): PracticeStartConfig {
  return { seed, difficulty: "easy", humanSeat, deck: { kind: "random" } };
}

function snapshotFor(viewer: PlayerId): PracticeSnapshot {
  return { view: withEvents(baseView({ viewer }), []), legal: [], aiToAct: false, error: null };
}

function renderPractice(initial: HookProps) {
  return renderHook((props: HookProps) => usePracticeEmotes(props.config, props.snapshot, props.aiSeat, null), {
    initialProps: initial,
  });
}

describe("R643 a practice game's mutes belong to that game", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    resetSettings();
  });

  afterEach(() => {
    cleanup();
    vi.useRealTimers();
    resetSettings();
  });

  it("R643 muting the AI silences it for the rest of that game, and Play again starts it unmuted", () => {
    const hooked = renderPractice({ config: configFor("match-a", "p1"), snapshot: snapshotFor("p1"), aiSeat: "p2" });

    act(() => {
      hooked.result.current.mute("p2");
    });
    expect(hooked.result.current.muted("p2")).toBe(true);
    act(() => {
      expect(hooked.result.current.receive("p2", "greetings")).toBe(false);
    });
    expect(hooked.result.current.visible("p2")).toBeNull();

    // Play again: a new config object, the same mount and the same seats.
    act(() => {
      hooked.rerender({ config: configFor("match-b", "p1"), snapshot: snapshotFor("p1"), aiSeat: "p2" });
    });
    expect(hooked.result.current.muted("p2")).toBe(false);
    expect(hooked.result.current.visible("p2")).toBeNull();
    act(() => {
      expect(hooked.result.current.receive("p2", "greetings")).toBe(true);
    });
    expect(hooked.result.current.visible("p2")).not.toBeNull();
  });

  it("R643 a mute from one game marks neither seat of the next when the seats swap", () => {
    const hooked = renderPractice({ config: configFor("match-a", "p1"), snapshot: snapshotFor("p1"), aiSeat: "p2" });

    act(() => {
      hooked.result.current.mute("p2");
    });
    expect(hooked.result.current.muted("p2")).toBe(true);

    // The next game swaps the seats: the old mute marks neither the new AI seat nor the human's.
    act(() => {
      hooked.rerender({ config: configFor("match-c", "p2"), snapshot: snapshotFor("p2"), aiSeat: "p1" });
    });
    expect(hooked.result.current.muted("p1")).toBe(false);
    expect(hooked.result.current.muted("p2")).toBe(false);
  });

  it("R643 the device setting mutes each new game's AI, and turning it off frees the next game", () => {
    const hooked = renderPractice({ config: configFor("match-a", "p1"), snapshot: snapshotFor("p1"), aiSeat: "p2" });
    expect(hooked.result.current.muted("p2")).toBe(false);

    act(() => {
      writeSettings({ muteOpponentEmotes: true });
    });
    expect(hooked.result.current.muted("p2")).toBe(true);

    act(() => {
      hooked.rerender({ config: configFor("match-b", "p1"), snapshot: snapshotFor("p1"), aiSeat: "p2" });
    });
    expect(hooked.result.current.muted("p2")).toBe(true);
    act(() => {
      expect(hooked.result.current.receive("p2", "greetings")).toBe(false);
    });

    act(() => {
      writeSettings({ muteOpponentEmotes: false });
      hooked.rerender({ config: configFor("match-c", "p1"), snapshot: snapshotFor("p1"), aiSeat: "p2" });
    });
    expect(hooked.result.current.muted("p2")).toBe(false);
    act(() => {
      expect(hooked.result.current.receive("p2", "greetings")).toBe(true);
    });
  });
});
