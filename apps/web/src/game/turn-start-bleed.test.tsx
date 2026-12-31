// #37, Global Cosmetic: the mulligan (and a turn passing) bled into the start-turn animation. Game
// holds the previous view while a burst's entries play, which left two stale things on screen over
// the `turnStarted` entry: the banner and a prompt that had faded out.
// R3910000: the banner also says when a turn was cut short and when the AI takes it.

import type { GameEvent, PlayerView } from "@jackioh/shared";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { ANIMATIONS, type AnimationEntry } from "./animations.ts";
import Game from "./Game.tsx";
import { promptOver } from "./promptOver.ts";
import { FX_TEXT } from "../fx/constants.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { __resetSettingsForTests } from "../settings/store.ts";
import { baseView, card, emptySide, pendingFor, withEvents } from "../test/fixtures.ts";

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  localStorage.clear();
  __resetSettingsForTests();
  resetLocaleForTests();
});

const advance = (ms: number): void => {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
};

const banner = (): HTMLElement => screen.getByTestId("turn-banner");

describe("#37 the turn banner names the turn it announces", () => {
  const started: GameEvent = { type: "turnStarted", player: "p1", turn: 3 };
  const ended: GameEvent = { type: "turnEnded", player: "p1", turn: 3, unspentMana: 0 };
  const theirs: GameEvent = { type: "turnStarted", player: "p2", turn: 4 };
  const mana: GameEvent = { type: "manaChanged", player: "p2", current: 4, max: 4 };

  it("reads Opponent's turn while their turnStarted plays, though the board still shows your turn", () => {
    const before = withEvents(baseView({ active: "p1", turn: 3 }), [started]);
    const after = withEvents(baseView({ active: "p2", turn: 4 }), [started, ended, theirs, mana]);
    const { rerender } = render(<Game view={before} legal={[]} onAction={vi.fn()} />);
    rerender(<Game view={after} legal={[]} onAction={vi.fn()} />);

    expect(screen.getByTestId("animation-queue")).toHaveAttribute("data-animating", "turnEnded");
    expect(banner()).toHaveTextContent("Your turn");

    advance(ANIMATIONS.turnEnded.durationMs);
    expect(screen.getByTestId("animation-queue")).toHaveAttribute("data-animating", "turnStarted");
    expect(banner()).toHaveAttribute("data-animating", "turnStarted");
    expect(banner()).toHaveTextContent("Opponent's turn");

    // The banner's entry is over and the board has not caught up: it does not fall back to your turn.
    advance(ANIMATIONS.turnStarted.durationMs);
    expect(screen.getByTestId("animation-queue")).toHaveAttribute("data-animating", "manaChanged");
    expect(banner()).not.toHaveAttribute("data-animating");
    expect(banner()).toHaveTextContent("Opponent's turn");

    advance(ANIMATIONS.manaChanged.durationMs);
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    expect(banner()).toHaveTextContent("Opponent's turn");
  });

  it("reads Your turn while your turnStarted plays after the opponent's", () => {
    const before = withEvents(baseView({ active: "p2", turn: 4 }), [theirs]);
    const mine: GameEvent = { type: "turnStarted", player: "p1", turn: 5 };
    const after = withEvents(baseView({ active: "p1", turn: 5 }), [theirs, mine]);
    const { rerender } = render(<Game view={before} legal={[]} onAction={vi.fn()} />);
    expect(banner()).toHaveTextContent("Opponent's turn");
    rerender(<Game view={after} legal={[]} onAction={vi.fn()} />);

    expect(banner()).toHaveAttribute("data-animating", "turnStarted");
    expect(banner()).toHaveTextContent("Your turn");
  });
});

describe("R3910000 the turn banner says when a turn was cut short or the AI took it", () => {
  const started: GameEvent = { type: "turnStarted", player: "p1", turn: 3 };
  const auto: GameEvent = { type: "turnAutoEnded", player: "p1", turn: 3 };
  const cut: GameEvent = { type: "turnCutShort", player: "p1", byInstanceId: null };
  const engaged: GameEvent = { type: "autopilotEngaged", player: "p1", turn: 3 };
  const mana: GameEvent = { type: "manaChanged", player: "p1", current: 2, max: 4 };
  const ended: GameEvent = { type: "turnEnded", player: "p1", turn: 3, unspentMana: 0 };
  const theirs: GameEvent = { type: "turnStarted", player: "p2", turn: 4 };
  const queue = (): string | null => screen.queryByTestId("animation-queue")?.getAttribute("data-animating") ?? null;

  it("R3910000 reads Turn cut short while its entry plays and the next turn's words after the last", () => {
    const before = withEvents(baseView({ active: "p1", turn: 3 }), [started]);
    const after = withEvents(baseView({ active: "p2", turn: 4 }), [started, cut, ended, theirs]);
    const { rerender } = render(<Game view={before} legal={[]} onAction={vi.fn()} />);
    expect(banner()).toHaveTextContent("Your turn");
    rerender(<Game view={after} legal={[]} onAction={vi.fn()} />);

    expect(queue()).toBe("turnCutShort");
    expect(banner()).toHaveAttribute("data-animating", "turnCutShort");
    expect(banner()).toHaveTextContent(FX_TEXT.turnCutShort);

    // The words stay while the turn's end plays, since no later turn event has started.
    advance(ANIMATIONS.turnCutShort.durationMs);
    expect(queue()).toBe("turnEnded");
    expect(banner()).not.toHaveAttribute("data-animating");
    expect(banner()).toHaveTextContent(FX_TEXT.turnCutShort);

    advance(ANIMATIONS.turnEnded.durationMs);
    expect(queue()).toBe("turnStarted");
    expect(banner()).toHaveTextContent("Opponent's turn");

    advance(ANIMATIONS.turnStarted.durationMs);
    expect(queue()).toBeNull();
    expect(banner()).toHaveTextContent("Opponent's turn");
  });

  it("R3910000 reads No moves left while its entry plays and after the burst", () => {
    const before = withEvents(baseView({ active: "p1", turn: 3 }), [started]);
    const after = withEvents(baseView({ active: "p2", turn: 4 }), [started, auto, ended, theirs]);
    const { rerender } = render(<Game view={before} legal={[]} onAction={vi.fn()} />);
    expect(banner()).toHaveTextContent("Your turn");
    rerender(<Game view={after} legal={[]} onAction={vi.fn()} />);

    expect(queue()).toBe("turnAutoEnded");
    expect(banner()).toHaveAttribute("data-animating", "turnAutoEnded");
    expect(banner()).toHaveTextContent(FX_TEXT.autoEnded);

    // The words stay while the turn's end plays, since no later turn event has started.
    advance(ANIMATIONS.turnAutoEnded.durationMs);
    expect(queue()).toBe("turnEnded");
    expect(banner()).not.toHaveAttribute("data-animating");
    expect(banner()).toHaveTextContent(FX_TEXT.autoEnded);

    advance(ANIMATIONS.turnEnded.durationMs);
    expect(queue()).toBe("turnStarted");
    expect(banner()).toHaveTextContent("Opponent's turn");

    advance(ANIMATIONS.turnStarted.durationMs);
    expect(queue()).toBeNull();
    expect(banner()).toHaveTextContent("Opponent's turn");
  });

  it("R3910000 says No moves left in Chinese with effects off", async () => {
    await act(async () => {
      await setLocale("zh-CN");
    });
    const view = withEvents(baseView({ active: "p1", turn: 3 }), [started, auto]);
    render(<Game view={view} legal={[]} onAction={vi.fn()} />);
    expect(banner()).toHaveTextContent("无事可做");
  });

  it("R3910000 reads The AI takes the turn from its entry until the next turnStarted", () => {
    const before = withEvents(baseView({ active: "p1", turn: 3 }), [started]);
    const after = withEvents(baseView({ active: "p2", turn: 4 }), [started, engaged, mana, ended, theirs]);
    const { rerender } = render(<Game view={before} legal={[]} onAction={vi.fn()} />);
    rerender(<Game view={after} legal={[]} onAction={vi.fn()} />);

    expect(queue()).toBe("autopilotEngaged");
    expect(banner()).toHaveAttribute("data-animating", "autopilotEngaged");
    expect(banner()).toHaveTextContent(FX_TEXT.autopilot);

    advance(ANIMATIONS.autopilotEngaged.durationMs);
    expect(queue()).toBe("manaChanged");
    expect(banner()).toHaveTextContent(FX_TEXT.autopilot);

    advance(ANIMATIONS.manaChanged.durationMs);
    expect(queue()).toBe("turnEnded");
    expect(banner()).toHaveTextContent(FX_TEXT.autopilot);

    advance(ANIMATIONS.turnEnded.durationMs);
    expect(queue()).toBe("turnStarted");
    expect(banner()).toHaveTextContent("Opponent's turn");

    advance(ANIMATIONS.turnStarted.durationMs);
    expect(queue()).toBeNull();
    expect(banner()).toHaveTextContent("Opponent's turn");
  });

  it("R3910000 reads The AI takes the turn until the next turnStarted, though a step shows the board past it", () => {
    const before = withEvents(baseView({ active: "p1", turn: 3 }), [started]);
    const played = withEvents(baseView({ active: "p2", turn: 4 }), [started, engaged, mana, ended, theirs]);
    const mine = { active: "p1", turn: 3 } as const;
    const after: PlayerView = { ...played, trail: [{ at: 2, undo: {} }, { at: 3, undo: { set: mine } }] };
    const { rerender } = render(<Game view={before} legal={[]} onAction={vi.fn()} />);
    rerender(<Game view={after} legal={[]} onAction={vi.fn()} />);

    expect(queue()).toBe("autopilotEngaged");
    expect(banner()).toHaveTextContent(FX_TEXT.autopilot);
    for (const [over, next] of [["autopilotEngaged", "manaChanged"], ["manaChanged", "turnEnded"]] as const) {
      advance(ANIMATIONS[over].durationMs);
      expect(queue()).toBe(next);
      expect(banner(), next).toHaveTextContent(FX_TEXT.autopilot);
    }

    advance(ANIMATIONS.turnEnded.durationMs);
    expect(queue()).toBe("turnStarted");
    expect(banner()).toHaveTextContent("Opponent's turn");

    advance(ANIMATIONS.turnStarted.durationMs);
    expect(queue()).toBeNull();
    expect(banner()).toHaveTextContent("Opponent's turn");
  });

  it("R3925000 reads Loop stopped until the burst ends, though a step shows the board past it", () => {
    const capped: GameEvent = { type: "loopCapped", player: "p1" };
    const before = withEvents(baseView({ active: "p1", turn: 3 }), [started]);
    const after: PlayerView = { ...withEvents(baseView({ active: "p1", turn: 3 }), [started, capped, mana]), trail: [{ at: 2, undo: {} }] };
    const { rerender } = render(<Game view={before} legal={[]} onAction={vi.fn()} />);
    rerender(<Game view={after} legal={[]} onAction={vi.fn()} />);
    expect(queue()).toBe("loopCapped");

    advance(ANIMATIONS.loopCapped.durationMs);
    expect(queue()).toBe("manaChanged");
    expect(banner()).toHaveTextContent(FX_TEXT.loopCapped);

    advance(ANIMATIONS.manaChanged.durationMs);
    expect(queue()).toBeNull();
    expect(banner()).toHaveTextContent("Your turn");
  });

  it("R3925000 reads Loop stopped while its entry plays and the turn's words after the burst", () => {
    const capped: GameEvent = { type: "loopCapped", player: "p1" };
    const before = withEvents(baseView({ active: "p1", turn: 3 }), [started]);
    const after = withEvents(baseView({ active: "p1", turn: 3 }), [started, capped, mana]);
    const { rerender } = render(<Game view={before} legal={[]} onAction={vi.fn()} />);
    expect(banner()).toHaveTextContent("Your turn");
    rerender(<Game view={after} legal={[]} onAction={vi.fn()} />);

    expect(queue()).toBe("loopCapped");
    expect(banner()).toHaveAttribute("data-animating", "loopCapped");
    expect(banner()).toHaveTextContent(FX_TEXT.loopCapped);

    advance(ANIMATIONS.loopCapped.durationMs);
    expect(queue()).toBe("manaChanged");
    expect(banner()).toHaveTextContent(FX_TEXT.loopCapped);

    // Once the burst has played, the standing view's turn speaks again: the game goes on.
    advance(ANIMATIONS.manaChanged.durationMs);
    expect(queue()).toBeNull();
    expect(banner()).toHaveTextContent("Your turn");
  });

  it("R3910000 the AI's words do not outlast the entries that play them", () => {
    // An aura hands the turn back (R1844000): the engagement stays in the view's event window while its player acts again.
    const view = withEvents(baseView({ active: "p1", turn: 3 }), [started, engaged, mana]);
    const { rerender } = render(<Game view={withEvents(baseView({ active: "p1", turn: 3 }), [started])} legal={[]} onAction={vi.fn()} />);
    rerender(<Game view={view} legal={[]} onAction={vi.fn()} />);

    expect(queue()).toBe("autopilotEngaged");
    expect(banner()).toHaveTextContent(FX_TEXT.autopilot);

    advance(ANIMATIONS.autopilotEngaged.durationMs + ANIMATIONS.manaChanged.durationMs);
    expect(queue()).toBeNull();
    expect(banner()).toHaveTextContent("Your turn");

    // A game opened on that same view has no burst at all: the window alone does not say the AI plays now.
    cleanup();
    render(<Game view={view} legal={[]} onAction={vi.fn()} />);
    expect(banner()).toHaveTextContent("Your turn");
  });
});

describe("#37 an answered mulligan does not come back over the first turn", () => {
  const HAND = [card({ instanceId: "h1", defId: "core-002" }), card({ instanceId: "h2", defId: "core-019" })];

  function mulliganOpen(): PlayerView {
    return baseView({
      turn: 0,
      phase: "mulligan",
      active: "p1",
      you: emptySide("p1", { hand: HAND }),
      opponent: emptySide("p2", { hand: { count: 4 } }),
      pending: pendingFor(
        "mulligan",
        HAND.map((c) => ({ key: c.instanceId, label: c.defId, instanceId: c.instanceId })),
        { min: 0, max: HAND.length, prompt: "Choose the cards to keep" },
      ),
      mulligan: { youReady: false, opponentReady: true },
    });
  }

  function firstTurn(): PlayerView {
    return withEvents(baseView({ turn: 1, phase: "main", active: "p1", you: emptySide("p1", { hand: HAND }) }), [
      { type: "promptAnswered", player: "p1", choiceId: "mulligan" },
      { type: "turnStarted", player: "p1", turn: 1 },
      { type: "manaChanged", player: "p1", current: 1, max: 1 },
    ]);
  }

  it("fades the modal out, then takes it down for the turn's banner, which names the turn", () => {
    const { rerender } = render(<Game view={mulliganOpen()} legal={[]} onAction={vi.fn()} />);
    expect(screen.getByTestId("prompt-modal")).toBeInTheDocument();
    expect(banner()).toHaveTextContent("Mulligan");

    rerender(<Game view={firstTurn()} legal={[]} onAction={vi.fn()} />);
    // Its own fade-out: still on the board, animating.
    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-animating", "promptAnswered");

    advance(ANIMATIONS.promptAnswered.durationMs);
    expect(screen.getByTestId("animation-queue")).toHaveAttribute("data-animating", "turnStarted");
    expect(screen.queryByTestId("prompt-modal")).toBeNull();
    expect(banner()).toHaveTextContent("Your turn");

    // And it stays the first turn's banner, not the mulligan's, until the board catches up.
    advance(ANIMATIONS.turnStarted.durationMs);
    expect(screen.getByTestId("animation-queue")).toHaveAttribute("data-animating", "manaChanged");
    expect(banner()).toHaveTextContent("Your turn");

    advance(ANIMATIONS.manaChanged.durationMs);
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    expect(screen.queryByTestId("prompt-modal")).toBeNull();
    expect(screen.getByTestId("board")).toHaveAttribute("data-phase", "main");
  });
});

describe("#37 promptOver", () => {
  const entry = (...events: GameEvent[]): AnimationEntry =>
    ({ events, type: events[0]?.type, durationMs: 0, frames: new Map(), view: baseView() }) as unknown as AnimationEntry;
  const answered = entry({ type: "promptAnswered", player: "p1", choiceId: "c" });
  const theirAnswer = entry({ type: "promptAnswered", player: "p2", choiceId: "c" });
  const turn = entry({ type: "turnStarted", player: "p1", turn: 1 });
  const mulligan = baseView({ phase: "mulligan" });
  const main = baseView({ phase: "main" });

  it("is false for a quiet burst, and while the answer's own entry is still in flight", () => {
    expect(promptOver(main, [], null)).toBe(false);
    expect(promptOver(main, [answered], answered)).toBe(false);
  });

  it("is true once the viewer's answered entry is behind the one in flight", () => {
    expect(promptOver(main, [answered, turn], turn)).toBe(true);
  });

  it("ignores the other seat's answer", () => {
    expect(promptOver(main, [theirAnswer, turn], turn)).toBe(false);
  });

  it("ends a mulligan view (the seat that answered first, still waiting) when the first turn starts", () => {
    expect(promptOver(mulligan, [turn], turn)).toBe(true);
    expect(promptOver(mulligan, [theirAnswer], theirAnswer)).toBe(false);
    expect(promptOver(main, [turn], turn)).toBe(false);
  });
});
