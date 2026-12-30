// Game.tsx's integration-QA findings: the moves of a view the board is not showing yet, the
// game-over state (Result.tsx), and animations that played twice.

import { CATALOG } from "@jackioh/cards";
import type { ActionBody, AttackForecast, GameEvent, PendingOption, PlayerView } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { StrictMode, useState, type ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { ANIMATIONS, HIDDEN_ID, MIN_ENTRY_MS } from "./animations.ts";
import { DAMAGE_FEEL, SLAM_LAND_AT, UNIT_CHARGE_MS, UNIT_SLAM } from "./damageFeel.ts";
import { DRAG_THRESHOLD_PX } from "./drag/model.ts";
import { CatalogContext, lookupFromDefs } from "./catalog.ts";
import { testid, type Highlight } from "./contract.ts";
import Game, { GAME_HOST_ATTRIBUTE, GAME_SCROLL_LOCK_ATTRIBUTE, sameHighlight } from "./Game.tsx";
import { resultReason } from "./Result.tsx";
import { NOT_CONNECTED_ERROR } from "./net.ts";
import { FX_LUNGE_CONTACT_AT } from "../fx/constants.ts";
import { resetFxSettingsForTests, setFxSettings } from "../fx/settings.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { baseView, card, emptySide, faceDownBackrow, faceUpBackrow, pendingFor, unit, waitingPending, withEvents } from "../test/fixtures.ts";
import { readSheet } from "../test/setup.ts";
import { foldedReplaySteps } from "../test/replay.ts";
import { readRootVar } from "./rootVars.ts";

const END_TURN: ActionBody = { type: "endTurn" };

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  window.localStorage.clear();
  __resetSettingsForTests();
  resetFxSettingsForTests();
});

const START: GameEvent[] = [{ type: "turnStarted", player: "p1", turn: 3 }];
/** A hit on the viewer's hero: an event the runner animates, so it holds the view back. */
const HIT: GameEvent = { type: "damage", sourceId: null, targetId: "hero-p1", amount: 3, combat: false };
const GIGA_HIT: GameEvent = { type: "damage", sourceId: null, targetId: "hero-p1", amount: 25, combat: false };

describe("a board played back against a clock", () => {
  const SLOT_MS = 300;
  const hits = (count: number): GameEvent[] => [...START, ...Array.from({ length: count }, (_, at): GameEvent => ({ ...HIT, amount: at + 1 }) as GameEvent)];
  const views = [0, 4, 8].map((count, index) => withEvents(baseView({ turn: index + 1 }), hits(count)));
  const [first, second, third] = views as [PlayerView, PlayerView, PlayerView];
  /** The view the board shows, by its turn. */
  const shown = (): string | undefined => screen.getByTestId(testid.board).dataset["turn"];
  const board = (view: PlayerView, maxViewMs?: number): ReactElement => <Game view={view} legal={[]} onAction={vi.fn()} replay maxViewMs={maxViewMs} />;

  it("R9261000 a view that arrives while the last still plays animates from the board before it", () => {
    const { rerender } = render(board(first, SLOT_MS));
    rerender(board(second, SLOT_MS));
    expect(shown()).toBe("1");
    expect(screen.getByTestId("animation-queue")).toBeInTheDocument();
    rerender(board(third, SLOT_MS));
    expect(shown()).toBe("2");
    expect(screen.getByTestId("animation-queue")).toBeInTheDocument();
    // Four hits at the shortest an entry may be, over the slot by little: nothing of the last view's is left to play.
    act(() => {
      vi.advanceTimersByTime(4 * MIN_ENTRY_MS);
    });
    expect(shown()).toBe("3");
    expect(screen.queryByTestId("animation-queue")).toBeNull();
  });

  it("R9261000 without a limit its animations wait their turn, as in any game", () => {
    const { rerender } = render(board(first));
    rerender(board(second));
    rerender(board(third));
    expect(shown()).toBe("1");
    act(() => {
      vi.advanceTimersByTime(4 * MIN_ENTRY_MS);
    });
    expect(shown()).toBe("1");
    act(() => {
      vi.advanceTimersByTime(20_000);
    });
    expect(shown()).toBe("3");
  });
});

describe("the board's moves wait for the board", () => {
  it("does not enable End turn for a view the runner is still holding back, and does once it drains", () => {
    const before = withEvents(baseView({ active: "p2" }), START);
    const onAction = vi.fn();
    const { rerender } = render(<Game view={before} legal={[]} onAction={onAction} />);
    expect(screen.getByTestId("end-turn")).toBeDisabled();

    // The opponent's last hit arrives with the viewer's turn: the board still shows the hit landing.
    const after = withEvents(baseView({ active: "p1" }), [...START, HIT]);
    rerender(<Game view={after} legal={[END_TURN]} onAction={onAction} />);
    expect(screen.getByTestId("animation-queue")).toBeInTheDocument();
    expect(screen.getByTestId("end-turn")).toBeDisabled();
    fireEvent.click(screen.getByTestId("end-turn"));
    expect(onAction).not.toHaveBeenCalled();

    // The runner drains; the board shows the new view, and its moves with it.
    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    expect(screen.getByTestId("end-turn")).not.toBeDisabled();
    fireEvent.click(screen.getByTestId("end-turn"));
    expect(onAction).toHaveBeenCalledWith(END_TURN);
  });

  it("offers the moves at once when nothing is animating", () => {
    render(<Game view={withEvents(baseView(), START)} legal={[END_TURN]} onAction={vi.fn()} />);
    expect(screen.getByTestId("end-turn")).not.toBeDisabled();
  });

  it("R10183000 holds the moves back for a played Unit's charge, offering them once its charged play settles", () => {
    const hand = [card({ instanceId: "c1", defId: "core-004" })];
    const before = withEvents(baseView({ you: emptySide("p1", { hand }) }), START);
    const played: GameEvent = { type: "cardPlayed", player: "p1", instanceId: "c1", defId: "core-004", costPaid: 2 };
    const summoned: GameEvent = { type: "summoned", player: "p1", instanceId: "c1", defId: "core-004", row: "units", lane: 3 };
    const standing = unit("p1", { instanceId: "c1", defId: "core-004" });
    const after = withEvents(baseView({ you: emptySide("p1", { hand: [], units: [null, null, standing, null, null] }) }), [
      ...START,
      played,
      summoned,
    ]);
    const onAction = vi.fn();
    const { rerender } = render(<Game view={before} legal={[]} onAction={onAction} />);
    rerender(<Game view={after} legal={[END_TURN]} onAction={onAction} />);
    const game = screen.getByTestId("game");
    expect(screen.getByTestId("animation-queue")).toBeInTheDocument();
    expect(readRootVar(game, "--slam-anticipation")).toBe("200ms");
    // #3633: written onto its readers, never onto the root's own style, which restyled the whole game.
    expect(game.style.getPropertyValue("--slam-anticipation")).toBe("");
    // The old 400 ms mark still holds the moves back: the charge is still flying.
    act(() => {
      vi.advanceTimersByTime(400);
    });
    expect(screen.getByTestId("animation-queue")).toBeInTheDocument();
    expect(screen.getByTestId("end-turn")).toBeDisabled();
    // The charged play settles 200 ms later, and its moves with it.
    act(() => {
      vi.advanceTimersByTime(200);
    });
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    expect(screen.getByTestId("end-turn")).not.toBeDisabled();
  });
});

describe("issue #57 damage feel", () => {
  it("keeps a GIGA damage number on the board for its full 1.2-second linger after the queue drains", () => {
    const before = withEvents(baseView(), START);
    const { rerender } = render(<Game view={before} legal={[]} onAction={vi.fn()} />);
    const after = withEvents(baseView(), [...START, GIGA_HIT]);
    rerender(<Game view={after} legal={[]} onAction={vi.fn()} />);

    expect(screen.getByTestId("game")).toHaveAttribute("data-impact-tier", "giga");
    expect(screen.getByTestId("game")).toHaveAttribute("data-hit-stop", "true");
    act(() => {
      vi.advanceTimersByTime(ANIMATIONS.damage.durationMs);
    });
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    expect(document.querySelector(".damage-pop")).toHaveTextContent("25");

    act(() => {
      vi.advanceTimersByTime(DAMAGE_FEEL.giga.numberLingerMs - ANIMATIONS.damage.durationMs);
    });
    expect(document.querySelector(".damage-pop")).toBeNull();
  });

  it("keeps hit-stop when Reduce motion drains damage entries synchronously", () => {
    writeSettings({ reduceMotion: true });
    const before = withEvents(baseView(), START);
    const { rerender } = render(<Game view={before} legal={[]} onAction={vi.fn()} />);
    rerender(<Game view={withEvents(baseView(), [...START, HIT])} legal={[]} onAction={vi.fn()} />);

    expect(screen.getByTestId("game")).toHaveAttribute("data-reduced-motion", "true");
    expect(screen.getByTestId("game")).toHaveAttribute("data-hit-stop", "true");
    act(() => {
      vi.advanceTimersByTime(DAMAGE_FEEL.normal.hitStopMs);
    });
    expect(screen.getByTestId("game")).not.toHaveAttribute("data-hit-stop");
  });

  it("#9421 a hit-stop marks the effects layer paused with the game, and lets both go together", () => {
    const { rerender } = render(<Game view={withEvents(baseView(), START)} legal={[]} onAction={vi.fn()} />);
    expect(screen.getByTestId("fx-layer")).not.toHaveAttribute("data-paused");
    rerender(<Game view={withEvents(baseView(), [...START, HIT])} legal={[]} onAction={vi.fn()} />);

    expect(screen.getByTestId("game")).toHaveAttribute("data-hit-stop", "true");
    expect(screen.getByTestId("fx-layer")).toHaveAttribute("data-paused", "true");
    act(() => {
      vi.advanceTimersByTime(DAMAGE_FEEL.normal.hitStopMs);
    });
    expect(screen.getByTestId("game")).not.toHaveAttribute("data-hit-stop");
    expect(screen.getByTestId("fx-layer")).not.toHaveAttribute("data-paused");
  });
});

describe("R10182000 a hit-stop under a lunge in flight", () => {
  /** The selectors board.css pauses while the game holds its hit-stop. */
  function paused(): string[] {
    const css = readFileSync(join(import.meta.dirname, "board.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, " ");
    return css
      .split("}")
      .filter((block) => block.includes("animation-play-state: paused;"))
      .flatMap((block) => (block.split("{").at(-2) ?? "").split(",").map((selector) => selector.trim()))
      .filter((selector) => !selector.includes("::"));
  }

  it.each([10, 20])("R10182000 a hit for %i at speed 2 freezes the Unit it hits and never the attacker going home", (amount) => {
    setFxSettings({ speed: 2 });
    const attacker = unit("p1", { instanceId: "u1" });
    const target = unit("p2", { instanceId: "u6", health: 30, maxHealth: 30 });
    const view = baseView({
      you: emptySide("p1", { units: [attacker, null, null, null, null] }),
      opponent: emptySide("p2", { units: [target, null, null, null, null] }),
    });
    const events: GameEvent[] = [
      { type: "attackDeclared", attackerId: "u1", targetId: "u6", forced: false },
      { type: "damage", sourceId: "u1", targetId: "u6", amount, combat: true },
    ];
    const { rerender } = render(<Game view={withEvents(view, START)} legal={[]} onAction={vi.fn()} />);
    rerender(<Game view={withEvents(view, [...START, ...events])} legal={[]} onAction={vi.fn()} />);
    // To the contact, where the hit starts.
    act(() => {
      vi.advanceTimersByTime(Math.round(FX_LUNGE_CONTACT_AT * (ANIMATIONS.attackDeclared.durationMs / 2)));
    });

    expect(screen.getByTestId("game")).toHaveAttribute("data-hit-stop", "true");
    const card = (id: string): Element => screen.getByTestId(testid.card(id));
    expect(card("u1")).toHaveAttribute("data-animating", "attackDeclared");
    const frozen = (element: Element): boolean => paused().some((selector) => element.matches(selector));
    expect(frozen(card("u6"))).toBe(true);
    expect(frozen(card("u1"))).toBe(false);
  });
});

describe("issue #185 unit slam on the board", () => {
  /** A MASSIVE Unit (20/20) landing in the opponent's lane 3: the newest view has it standing there. */
  function landing(): { before: PlayerView; after: PlayerView } {
    const giant = unit("p2", { instanceId: "giant", attack: 20, health: 20, maxHealth: 20 });
    const before = withEvents(baseView(), START);
    const event: GameEvent = { type: "summoned", player: "p2", instanceId: "giant", defId: giant.defId, row: "units", lane: 3 };
    const after = withEvents(
      baseView({ opponent: emptySide("p2", { hand: { count: 4 }, units: [null, null, giant, null, null] }) }),
      [...START, event],
    );
    return { before, after };
  }

  it("R701 marks the board with the landing's tier and side, hangs for its anticipation, then hit-stops on the landing", () => {
    const { before, after } = landing();
    const { rerender } = render(<Game view={before} legal={[]} onAction={vi.fn()} />);
    rerender(<Game view={after} legal={[]} onAction={vi.fn()} />);
    const game = screen.getByTestId("game");
    expect(game).toHaveAttribute("data-slam-tier", "massive");
    expect(game).toHaveAttribute("data-slam-side", "opponent");
    expect(readRootVar(game, "--slam-anticipation")).toBe(`${String(UNIT_SLAM.massive.anticipationMs)}ms`);
    // #3633: written onto its readers, never onto the root's own style, which restyled the whole game.
    expect(game.style.getPropertyValue("--slam-anticipation")).toBe("");
    expect(game).not.toHaveAttribute("data-hit-stop");
    act(() => {
      vi.advanceTimersByTime(UNIT_SLAM.massive.anticipationMs + ANIMATIONS.summoned.durationMs * SLAM_LAND_AT);
    });
    expect(game).toHaveAttribute("data-hit-stop", "true");
    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    expect(game).not.toHaveAttribute("data-slam-tier");
    expect(game).not.toHaveAttribute("data-hit-stop");
  });

  it("R701 under Reduce motion the landing still hit-stops, with no anticipation", () => {
    writeSettings({ reduceMotion: true });
    const { before, after } = landing();
    const { rerender } = render(<Game view={before} legal={[]} onAction={vi.fn()} />);
    rerender(<Game view={after} legal={[]} onAction={vi.fn()} />);
    const game = screen.getByTestId("game");
    expect(game).toHaveAttribute("data-hit-stop", "true");
    expect(game).not.toHaveAttribute("data-slam-tier");
  });
});

describe("issue #57 board-mounted match chrome", () => {
  it("mounts route chrome and action refusals inside the physical board rail", () => {
    render(
      <Game
        view={withEvents(baseView(), START)}
        legal={[]}
        onAction={vi.fn()}
        error="That action is no longer legal."
        boardRail={<a href="/">Back to lobby</a>}
        boardNotice={<p>Read-only replay</p>}
      />,
    );

    expect(screen.getByText("Back to lobby").closest(".board")).not.toBeNull();
    expect(screen.getByText("Read-only replay").closest(".board")).not.toBeNull();
    expect(screen.getByTestId("action-error").closest(".board")).not.toBeNull();
    expect(document.querySelector(".game > .game-error")).toBeNull();
  });
});

describe("#3633 the game screen's host", () => {
  it("#3633 Game marks its parent as a game host while mounted", () => {
    const shell = (showGame: boolean): ReactElement => (
      <div className="app-shell app-shell--wide" data-testid="shell">
        <nav className="screen-nav" />
        {showGame ? <Game view={withEvents(baseView(), START)} legal={[]} onAction={vi.fn()} /> : null}
      </div>
    );
    const { rerender, unmount } = render(shell(true));
    const host = screen.getByTestId("shell");
    expect(host).toHaveAttribute(GAME_HOST_ATTRIBUTE, "true");
    expect(document.querySelector(`.app-shell--wide[${GAME_HOST_ATTRIBUTE}] > .game`)).not.toBeNull();
    // The route takes the game down and keeps its shell: the shell is no game's host any more.
    rerender(shell(false));
    expect(host).not.toHaveAttribute(GAME_HOST_ATTRIBUTE);
    rerender(shell(true));
    expect(host).toHaveAttribute(GAME_HOST_ATTRIBUTE, "true");
    unmount();
    expect(host).not.toHaveAttribute(GAME_HOST_ATTRIBUTE);
  });

  it("R4773000 Game locks the document against scroll while mounted and restores it on unmount", () => {
    const shell = (showGame: boolean): ReactElement => (
      <div className="app-shell app-shell--wide" data-testid="shell">
        <nav className="screen-nav" />
        {showGame ? <Game view={withEvents(baseView(), START)} legal={[]} onAction={vi.fn()} /> : null}
      </div>
    );
    const { rerender, unmount } = render(shell(true));
    const host = screen.getByTestId("shell");
    expect(document.documentElement).toHaveAttribute(GAME_SCROLL_LOCK_ATTRIBUTE, "true");
    // The route takes the game down and keeps its shell: the lock goes with the game.
    rerender(shell(false));
    expect(host).not.toHaveAttribute(GAME_HOST_ATTRIBUTE);
    expect(document.documentElement).not.toHaveAttribute(GAME_SCROLL_LOCK_ATTRIBUTE);
    rerender(shell(true));
    expect(document.documentElement).toHaveAttribute(GAME_SCROLL_LOCK_ATTRIBUTE, "true");
    unmount();
    expect(document.documentElement).not.toHaveAttribute(GAME_SCROLL_LOCK_ATTRIBUTE);
  });
});

describe("#3633 the highlight the cards keep", () => {
  it("#3633 sameHighlight keeps a highlight that lights the same things and drops one that does not", () => {
    const outcome: AttackForecast = { attackerId: "u1", targetId: "u2", dealt: 2, taken: 1, kills: false, survives: true, pops: false, attackerSize: 3, targetSize: 3 };
    const outcomes = new Map([[testid.card("u2"), outcome]]);
    const hovered = { attacker: testid.card("u1"), target: testid.card("u2"), strikesBack: true };
    const base: Highlight = { legal: new Set(["a", "b"]), selected: new Set(["a"]), outcomes, hoveredAttack: hovered };
    // Built again from the same facts: kept.
    expect(sameHighlight(base, { ...base, legal: new Set(["b", "a"]), outcomes: new Map(outcomes), hoveredAttack: { ...hovered } })).toBe(true);
    expect(sameHighlight(base, { ...base, legal: new Set(["a"]) })).toBe(false);
    expect(sameHighlight(base, { ...base, glow: new Set(["a"]) })).toBe(false);
    // R8750000: a pile named as a drop pile draws its area, so the board must take the change.
    expect(sameHighlight(base, { ...base, dropPiles: new Set(["a"]) })).toBe(false);
    expect(sameHighlight({ ...base, dropPiles: new Set(["a"]) }, { ...base, dropPiles: new Set(["a"]) })).toBe(true);
    expect(sameHighlight(base, { ...base, outcomes: undefined })).toBe(false);
    // R3615000: the pointer moves to another target, or off it, under the same outcomes.
    expect(sameHighlight(base, { ...base, hoveredAttack: { ...hovered, target: testid.card("u3") } })).toBe(false);
    expect(sameHighlight(base, { ...base, hoveredAttack: { ...hovered, strikesBack: false } })).toBe(false);
    expect(sameHighlight(base, { ...base, hoveredAttack: undefined })).toBe(false);
  });
});

describe("#3633 the game root's marks", () => {
  it("#3633 Game marks its root where the stylesheets read a :has() on it: a play animating, the drag setting and the end", () => {
    const before = withEvents(baseView({ you: emptySide("p1", { hand: [card({ instanceId: "c9", defId: "core-002", cost: 1 })] }) }), START);
    const played: GameEvent = { type: "cardPlayed", player: "p1", instanceId: "c9", defId: "core-002", costPaid: 1 };
    const after = withEvents(before, [...START, played]);
    const { rerender } = render(<Game view={before} legal={[]} onAction={vi.fn()} />);
    const game = screen.getByTestId("game");
    expect(game).not.toHaveAttribute("data-card-played");
    // The drag setting, as the board draws it (Board's `data-drag`).
    expect(game).toHaveAttribute("data-drag", screen.getByTestId(testid.board).getAttribute("data-drag") ?? "");
    rerender(<Game view={after} legal={[]} onAction={vi.fn()} />);
    expect(game).toHaveAttribute("data-card-played", "true");
    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    expect(game).not.toHaveAttribute("data-card-played");
    act(() => {
      writeSettings({ dragToPlay: false });
    });
    expect(game).toHaveAttribute("data-drag", "off");
    expect(game).not.toHaveAttribute("data-game-over");
    rerender(<Game view={{ ...after, result: { winner: "p2", reason: "hero-death" } }} legal={[]} onAction={vi.fn()} />);
    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    expect(game).toHaveAttribute("data-game-over", "true");
    expect(document.querySelector('.game[data-game-over] > [data-testid="result-overlay"]')).not.toBeNull();
  });
});

function finished(over: Partial<PlayerView> = {}): PlayerView {
  return baseView({ result: { winner: "p2", reason: "hero-death" }, ...over });
}

describe("the result overlay", () => {
  it("says why in words, keeps Win / Loss / Draw and the engine's reason in data-reason", () => {
    render(<Game view={finished()} legal={[]} onAction={vi.fn()} />);
    const overlay = screen.getByTestId("result-overlay");
    expect(overlay).toHaveTextContent("Loss");
    expect(overlay).toHaveTextContent("Your hero has fallen.");
    expect(overlay).not.toHaveTextContent("hero-death");
    expect(overlay).toHaveAttribute("data-reason", "hero-death");
    expect(overlay).toHaveAttribute("data-outcome", "loss");
  });

  it("has a sentence for every reason, from either side", () => {
    const reasons = ["hero-death", "both-heroes-dead", "concede", "draw-accepted", "turn-cap", "disconnect", "match-ceiling", "alt-win", "won-by-effect", "voted-out", "both-voted-out", "fled", "fled-decisive"] as const;
    for (const reason of reasons) {
      for (const outcome of ["win", "loss", "draw"] as const) {
        const text = resultReason(outcome, reason);
        // A sentence, never the slug.
        expect(text, `${outcome} ${reason}`).toMatch(/^[A-Z].*\.$/);
        expect(text).not.toContain("-");
      }
    }
    expect(resultReason("win", "concede")).toBe("Your opponent conceded.");
    expect(resultReason("loss", "concede")).toBe("You conceded.");
  });

  it("R1843004 the other player's flight reads as a draw for the viewer, from viewFor alone", () => {
    // The view's p1 is the viewer: p2 fled, which is p2's win and the viewer's draw.
    render(<Game view={finished({ result: { winner: "p2", reason: "fled" } })} legal={[]} onAction={vi.fn()} />);
    const overlay = screen.getByTestId("result-overlay");
    expect(overlay).toHaveAttribute("data-outcome", "draw");
    expect(overlay).toHaveAttribute("data-reason", "fled");
    expect(overlay).toHaveTextContent("Draw");
    expect(overlay).toHaveTextContent("Your opponent escaped the universe. You draw.");
    cleanup();
    // A decisive flight is a loss, a removal by vote the removed player's loss, and two fleers a draw.
    render(<Game view={finished({ result: { winner: "p2", reason: "fled-decisive" } })} legal={[]} onAction={vi.fn()} />);
    expect(screen.getByTestId("result-overlay")).toHaveAttribute("data-outcome", "loss");
    cleanup();
    render(<Game view={finished({ result: { winner: "p2", reason: "voted-out" } })} legal={[]} onAction={vi.fn()} />);
    expect(screen.getByTestId("result-overlay")).toHaveAttribute("data-outcome", "loss");
    expect(screen.getByTestId("result-overlay")).toHaveTextContent("You were voted out of the game.");
    expect(resultReason("draw", "fled", "draw")).toBe("Both players escaped the universe.");
    expect(resultReason("win", "fled", "p1")).toBe("You escaped the universe. Your opponent draws.");
  });

  it("offers the route's actions in a panel over a dimmed board, and folds to a chip to view the board", () => {
    const onBack = vi.fn();
    render(
      <Game
        view={finished()}
        legal={[]}
        onAction={vi.fn()}
        resultActions={
          <button type="button" data-testid="route-back" onClick={onBack}>
            Back
          </button>
        }
      />,
    );
    expect(screen.getByTestId("result-overlay")).toHaveAttribute("data-form", "panel");
    expect(document.querySelector(".result-scrim")).not.toBeNull();
    // Once it has come in, the route's first way on has the focus.
    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    expect(document.activeElement).toBe(screen.getByTestId("route-back"));
    fireEvent.click(screen.getByTestId("route-back"));
    expect(onBack).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByTestId("result-view-board"));
    expect(screen.getByTestId("result-overlay")).toHaveAttribute("data-form", "chip");
    expect(screen.getByTestId("result-overlay")).toHaveTextContent("Loss");
    expect(document.querySelector(".result-scrim")).toBeNull();

    fireEvent.click(screen.getByTestId("result-reopen"));
    expect(screen.getByTestId("result-overlay")).toHaveAttribute("data-form", "panel");
  });

  it("R10186000 a win shows the viewer's own portrait, and a loss or a draw none", () => {
    const portraits = { p1: { art: <i data-testid="own-art" /> }, p2: { art: <i data-testid="their-art" /> } };
    const over = (winner: "p1" | "p2" | "draw") => (
      <Game view={finished({ result: { winner, reason: winner === "draw" ? "draw-accepted" : "hero-death" } })} legal={[]} onAction={vi.fn()} portraits={portraits} />
    );
    render(over("p1"));
    const winner = screen.getByTestId("result-winner");
    expect(screen.getByTestId("result-overlay")).toContainElement(winner);
    expect(winner).toHaveAttribute("aria-hidden", "true");
    expect(winner.querySelector('[data-testid="own-art"]')).not.toBeNull();
    expect(winner.querySelector('[data-testid="their-art"]')).toBeNull();
    expect(winner.querySelector(".result-winner__laurel")).not.toBeNull();
    for (const other of ["p2", "draw"] as const) {
      cleanup();
      render(over(other));
      expect(screen.getByTestId("result-overlay")).toHaveAttribute("data-form", "panel");
      expect(screen.queryByTestId("result-winner"), other).toBeNull();
    }
    // With no portrait handed over, the default one, as the hero draws it; the chip form never holds one.
    cleanup();
    const won = finished({ result: { winner: "p1", reason: "hero-death" } });
    render(<Game view={won} legal={[]} onAction={vi.fn()} />);
    expect(screen.getByTestId("result-winner").querySelector(".result-winner__art")).not.toBeNull();
    cleanup();
    render(<Game view={won} legal={[]} onAction={vi.fn()} resultForm="chip" />);
    expect(screen.queryByTestId("result-winner")).toBeNull();
  });

  it("R10186000 View the board takes the gray scrim away", () => {
    render(<Game view={finished({ result: { winner: "p1", reason: "hero-death" } })} legal={[]} onAction={vi.fn()} />);
    expect(document.querySelector(".result-scrim")).toHaveAttribute("data-outcome", "win");
    fireEvent.click(screen.getByTestId("result-view-board"));
    expect(document.querySelector(".result-scrim")).toBeNull();
    // The gray is the scrim's own, and a win's alone: a filter on the board would re-place its fixed children.
    const sheet = readSheet("src/game/animations.css");
    expect(sheet).toMatch(/\.result-scrim\[data-outcome="win"\] \{[^}]*backdrop-filter: grayscale/);
  });

  it("waits out the effects layer's Victory / Defeat before it takes the pointer", () => {
    const { rerender } = render(<Game view={baseView()} legal={[]} onAction={vi.fn()} />);
    rerender(<Game view={finished()} legal={[]} onAction={vi.fn()} />);
    const overlay = screen.getByTestId("result-overlay");
    expect(overlay).toHaveAttribute("data-revealed", "false");
    expect(overlay.style.animationDelay).not.toBe("");
    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    expect(screen.getByTestId("result-overlay")).toHaveAttribute("data-revealed", "true");
  });

  it("R4734000 a board mounted on a finished game shows its result at once, with no animation delay", () => {
    render(<Game view={finished()} legal={[]} onAction={vi.fn()} />);
    const overlay = screen.getByTestId("result-overlay");
    expect(overlay).toHaveAttribute("data-revealed", "true");
    expect(overlay.style.animationDelay).toBe("");
    expect(document.querySelector<HTMLElement>(".result-scrim")?.style.animationDelay).toBe("");
  });

  it("R4734000 a silent board's result waits for nothing: no effects layer plays on it", () => {
    const { rerender } = render(<Game view={baseView()} legal={[]} onAction={vi.fn()} silent />);
    rerender(<Game view={finished()} legal={[]} onAction={vi.fn()} silent />);
    const overlay = screen.getByTestId("result-overlay");
    expect(overlay).toHaveAttribute("data-revealed", "true");
    expect(overlay.style.animationDelay).toBe("");
  });

  it("stays a chip when the route draws its own result dialog", () => {
    render(<Game view={finished()} legal={[]} onAction={vi.fn()} resultForm="chip" />);
    expect(screen.getByTestId("result-overlay")).toHaveAttribute("data-form", "chip");
    expect(screen.queryByTestId("result-view-board")).toBeNull();
    expect(screen.queryByTestId("result-reopen")).toBeNull();
    expect(document.querySelector(".result-scrim")).toBeNull();
  });

  it("#7906 the chip is drawn into the board's out-of-flow layer, so it takes no height from the board", () => {
    render(<Game view={finished()} legal={[]} onAction={vi.fn()} resultForm="chip" />);
    const chip = screen.getByTestId("result-overlay");
    expect(chip.closest(".board")).not.toBeNull();
    expect(chip.parentElement).toHaveClass("turn-over");
    expect(chip.closest(".game")?.contains(chip)).toBe(true);
    expect(chip.parentElement?.parentElement).not.toHaveClass("game");
  });

  it("says Game over where the turn was, and a hero past lethal reads 0", () => {
    const view = finished({
      you: { ...baseView().you, hero: { ...baseView().you.hero, health: -6 } },
    });
    render(<Game view={view} legal={[]} onAction={vi.fn()} />);
    expect(screen.getByTestId("turn-banner")).toHaveTextContent("Game over");
    expect(document.querySelector(".turn-plate")).toHaveTextContent("Game over");
    const health = document.querySelector('[data-testid="hero-you"] .hero-health, .hero .hero-health[data-health="-6"]');
    expect(health).not.toBeNull();
    expect(health).toHaveTextContent("0");
    expect(health).toHaveAttribute("data-health", "-6");
  });

  it("waits for the lethal burst, so the player sees how the game ended", () => {
    const before = withEvents(baseView({ active: "p2" }), START);
    const { rerender } = render(<Game view={before} legal={[]} onAction={vi.fn()} />);
    expect(screen.queryByTestId("result-overlay")).toBeNull();

    // The killing blow and the game over arrive together: the blow plays before the result covers it.
    const after = withEvents(finished(), [...START, HIT, { type: "gameOver", winner: "p2", reason: "hero-death" }]);
    rerender(<Game view={after} legal={[]} onAction={vi.fn()} />);
    expect(screen.getByTestId("animation-queue")).toBeInTheDocument();
    expect(screen.queryByTestId("result-overlay")).toBeNull();

    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    expect(screen.getByTestId("result-overlay")).toBeInTheDocument();
  });
});

describe("each event animates once", () => {
  // p2's turn as p1 watches it: p2 drew a card face-down, then plays it. R97 judges a card by where
  // it sits now, so the second view's copy of that `drawn` names the card the first view's hid.
  const ended: GameEvent = { type: "turnEnded", player: "p1", turn: 3, unspentMana: 0 };
  const started: GameEvent = { type: "turnStarted", player: "p2", turn: 4 };
  const mana: GameEvent = { type: "manaChanged", player: "p2", current: 4, max: 4 };
  const hiddenDraw: GameEvent = { type: "drawn", player: "p2", instanceId: HIDDEN_ID, defId: HIDDEN_ID };
  const namedDraw: GameEvent = { type: "drawn", player: "p2", instanceId: "c26", defId: "core-004" };
  const play: GameEvent = { type: "cardPlayed", player: "p2", instanceId: "c26", defId: "core-004", costPaid: 3 };
  const land: GameEvent = { type: "summoned", player: "p2", instanceId: "c26", defId: "core-004", row: "units", lane: 1 };

  const drawnView = withEvents(baseView({ active: "p2", turn: 4 }), [ended, started, mana, hiddenDraw]);
  const playedView = withEvents(
    baseView({
      active: "p2",
      turn: 4,
      opponent: emptySide("p2", {
        hand: { count: 3 },
        units: [unit("p2", { instanceId: "c26", defId: "core-004" }), null, null, null, null],
      }),
    }),
    [{ ...ended }, { ...started }, { ...mana }, namedDraw, play, land],
  );

  /** The one entry the play is: in flight at once, and nothing after it. */
  function expectOnlyThePlay(): void {
    expect(screen.getByTestId("animation-queue")).toHaveAttribute("data-animating", "cardPlayed");
    // The replay started with the turn banner and the opponent's library, which already played.
    expect(screen.getByTestId("turn-banner")).not.toHaveAttribute("data-animating");
    expect(screen.getByTestId("library-opponent")).not.toHaveAttribute("data-animating");
    // R10183000: the play lands with its charge (UNIT_CHARGE_MS on the row's own time).
    act(() => {
      vi.advanceTimersByTime(ANIMATIONS.cardPlayed.durationMs + UNIT_CHARGE_MS);
    });
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    expect(screen.getByTestId("turn-banner")).not.toHaveAttribute("data-animating");
  }

  it("R97 naming a card the last window drew face-down replays none of the window", () => {
    const { rerender } = render(<Game view={drawnView} legal={[]} onAction={vi.fn()} />);
    rerender(<Game view={playedView} legal={[]} onAction={vi.fn()} />);
    expectOnlyThePlay();
  });

  it("and not under StrictMode's doubled effects either", () => {
    const strict = (view: PlayerView): ReactElement => (
      <StrictMode>
        <Game view={view} legal={[]} onAction={vi.fn()} />
      </StrictMode>
    );
    const { rerender } = render(strict(drawnView));
    expect(screen.queryByTestId("animation-queue"), "the first view is the board as it has always been").toBeNull();
    rerender(strict(playedView));
    expectOnlyThePlay();
  });

  it("a runner rebuilt for Reduce motion mid-burst replays nothing when motion comes back", () => {
    const hit: GameEvent = { type: "damage", sourceId: null, targetId: "hero-p1", amount: 3, combat: false };
    const again: GameEvent = { type: "damage", sourceId: null, targetId: "hero-p1", amount: 2, combat: false };
    const first = withEvents(baseView(), START);
    const { rerender } = render(<Game view={first} legal={[]} onAction={vi.fn()} />);
    rerender(<Game view={withEvents(baseView(), [...START, hit])} legal={[]} onAction={vi.fn()} />);
    expect(screen.getByTestId("animation-queue")).toHaveAttribute("data-animating", "damage");

    act(() => {
      writeSettings({ reduceMotion: true });
    });
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    act(() => {
      writeSettings({ reduceMotion: false });
    });
    expect(screen.queryByTestId("animation-queue"), "the rebuilt runner does not replay the hit").toBeNull();

    rerender(<Game view={withEvents(baseView(), [...START, hit, again])} legal={[]} onAction={vi.fn()} />);
    expect(screen.getByTestId("animation-queue")).toHaveAttribute("data-animating", "damage");
    expect(screen.getByTestId("hero-you")).toHaveAttribute("data-animating", "damage");
    act(() => {
      vi.advanceTimersByTime(ANIMATIONS.damage.durationMs);
    });
    expect(screen.queryByTestId("animation-queue"), "one hit, one entry").toBeNull();
  });
});

describe("a replay board (#511)", () => {
  /** The first step of a folded game: the mulligan, a prompt a live board opens and lights its hand for. */
  const mulligan = (): PlayerView => {
    const view = foldedReplaySteps()[0]?.view;
    if (view?.pending === null || view === undefined) throw new Error("the folded game does not open on a prompt");
    return view;
  };

  it("a replay board opens no prompt where the same view live does", () => {
    const { unmount } = render(<Game view={mulligan()} legal={[]} onAction={vi.fn()} />);
    expect(screen.getByTestId("prompt-scrim")).toBeInTheDocument();
    expect(document.querySelector("[data-glow]"), "live, the open prompt's cards glow").not.toBeNull();
    expect(screen.getByTestId("game")).not.toHaveAttribute("data-replay");
    unmount();

    render(<Game view={mulligan()} legal={[]} onAction={vi.fn()} replay />);
    expect(screen.queryByTestId("prompt-scrim")).toBeNull();
    expect(document.querySelector("[data-glow]")).toBeNull();
    expect(document.querySelector('[data-legal="true"]')).toBeNull();
    expect(screen.getByTestId("game")).toHaveAttribute("data-replay", "true");
  });

  it("R2211000 a replay board with replayPrompt draws the open mulligan read-only and folded, and no click sends anything", () => {
    const onAction = vi.fn();
    render(<Game view={mulligan()} legal={[]} onAction={onAction} replay replayPrompt />);

    const modal = screen.getByTestId("prompt-modal");
    expect(modal).toHaveAttribute("data-prompt-kind", "mulligan");
    expect(modal).toHaveAttribute("data-read-only", "true");
    expect(modal).toHaveAttribute("data-collapsed", "true");
    expect(document.querySelector("[data-glow]")).toBeNull();
    expect(screen.queryByTestId("prompt-submit")).toBeNull();

    fireEvent.click(screen.getByTestId("prompt-peek"));
    const options = [...document.querySelectorAll<HTMLElement>("[data-testid^='prompt-option-']")];
    expect(options.length).toBeGreaterThan(0);
    for (const option of options) {
      expect(option).toHaveAttribute("aria-disabled", "true");
      fireEvent.click(option);
    }
    expect(screen.queryByTestId("prompt-submit")).toBeNull();
    expect(onAction).not.toHaveBeenCalled();
  });

  it("a replay board sends no \"End turn automatically\" preference where a live one does", () => {
    // The step's view says the engine ends turns automatically; the player's setting says not to.
    act(() => {
      writeSettings({ autoEndTurn: false });
    });
    const live = vi.fn();
    const { unmount } = render(<Game view={mulligan()} legal={[]} onAction={live} />);
    expect(live).toHaveBeenCalledWith({ type: "setAutoEndTurn", enabled: false });
    unmount();

    const replay = vi.fn();
    render(<Game view={mulligan()} legal={[]} onAction={replay} replay />);
    expect(replay).not.toHaveBeenCalled();
  });
});

describe("R821000 a Plague Counter placement is answered by a click on the board", () => {
  const view = baseView({
    you: emptySide("p1", { units: [unit("p1", { instanceId: "u1" }), null, null, null, null] }),
    opponent: emptySide("p2", {
      hand: { count: 0 },
      units: [unit("p2", { instanceId: "e1" }), null, null, null, null],
      backrow: [null, null, faceDownBackrow, null, null],
    }),
    pending: pendingFor(
      "target",
      [
        { key: "instance:u1", label: "Mine", instanceId: "u1", defId: "core-002" },
        { key: "instance:e1", label: "Theirs", instanceId: "e1", defId: "core-002" },
        { key: "instance:t1", label: "Face-down card", instanceId: "t1", player: "p2", row: "backrow", lane: 3 },
      ],
      { prompt: "Place 2 Plague Counters on a permanent" },
    ),
  });
  const answer = (instanceId: string): ActionBody => ({
    type: "answer",
    choiceId: "ch1",
    selection: [{ pick: "instance", instanceId }],
  });

  it("answers with the card clicked, or with the face-down card whose zone is clicked, and opens no list", () => {
    const onAction = vi.fn();
    render(<Game view={view} legal={[]} onAction={onAction} />);

    expect(screen.getByTestId("prompt-modal").getAttribute("data-board-only")).toBe("true");
    expect(screen.queryByTestId("prompt-option-instance:e1")).toBeNull();

    fireEvent.click(screen.getByTestId(testid.card("e1")));
    expect(onAction).toHaveBeenLastCalledWith(answer("e1"));

    fireEvent.click(screen.getByTestId(testid.zone("opponent", "backrow", 3)));
    expect(onAction).toHaveBeenLastCalledWith(answer("t1"));
    expect(onAction).toHaveBeenCalledTimes(2);
  });

  it("answers nothing for a zone or a hero the prompt did not offer", () => {
    const onAction = vi.fn();
    render(<Game view={view} legal={[]} onAction={onAction} />);

    fireEvent.click(screen.getByTestId(testid.zone("opponent", "backrow", 4)));
    fireEvent.click(screen.getByTestId(testid.zone("opponent", "units", 2)));
    fireEvent.click(screen.getByTestId(testid.hero("opponent")));
    expect(onAction).not.toHaveBeenCalled();
  });
});

describe("R4781000 a target prompt is answered by a click on the board", () => {
  const NO_ATTACK = "It cannot attack.";
  const options: PendingOption[] = [
    { key: "instance:e1", label: "Theirs", instanceId: "e1", defId: "core-002" },
    { key: "instance:u1", label: "Mine", instanceId: "u1", defId: "core-002" },
    { key: "instance:t1", label: "Face-down card", instanceId: "t1", player: "p2", row: "backrow", lane: 3 },
    { key: "hero:p2", label: "Enemy hero", player: "p2" },
  ];
  const singleView = (): PlayerView =>
    baseView({
      you: emptySide("p1", {
        units: [unit("p1", { instanceId: "u1", attackReason: NO_ATTACK }), null, null, null, null],
      }),
      opponent: emptySide("p2", {
        hand: { count: 0 },
        units: [unit("p2", { instanceId: "e1" }), null, null, null, null],
        backrow: [null, null, faceDownBackrow, null, null],
      }),
      pending: pendingFor("target", options, { prompt: "Choose a target" }),
    });
  const answer = (instanceId: string): ActionBody => ({
    type: "answer",
    choiceId: "ch1",
    selection: [{ pick: "instance", instanceId }],
  });
  const heroAnswer: ActionBody = {
    type: "answer",
    choiceId: "ch1",
    selection: [{ pick: "hero", player: "p2" }],
  };
  const legal: ActionBody[] = [answer("e1"), answer("u1"), answer("t1"), heroAnswer];

  it("sends the engine's answer for a click on a lit enemy unit", () => {
    const onAction = vi.fn();
    render(<Game view={singleView()} legal={legal} onAction={onAction} />);

    fireEvent.click(screen.getByTestId(testid.card("e1")));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenLastCalledWith(answer("e1"));
  });

  it("sends the engine's answer for a click on a lit own unit, with no attack notice", () => {
    const onAction = vi.fn();
    render(<Game view={singleView()} legal={legal} onAction={onAction} />);

    fireEvent.click(screen.getByTestId(testid.card("u1")));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenLastCalledWith(answer("u1"));
    expect(screen.queryByTestId("attack-reason")).toBeNull();
  });

  it("sends the engine's answer for a click on a lit hero", () => {
    const onAction = vi.fn();
    render(<Game view={singleView()} legal={legal} onAction={onAction} />);

    fireEvent.click(screen.getByTestId(testid.hero("opponent")));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenLastCalledWith(heroAnswer);
  });

  it("sends the engine's answer for a click on the zone of a lit face-down card", () => {
    const onAction = vi.fn();
    render(<Game view={singleView()} legal={legal} onAction={onAction} />);

    fireEvent.click(screen.getByTestId(testid.zone("opponent", "backrow", 3)));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenLastCalledWith(answer("t1"));
  });

  it("toggles a several-pick option from the board and sends nothing until Confirm", () => {
    const multi: ActionBody = {
      type: "answer",
      choiceId: "ch1",
      selection: [
        { pick: "instance", instanceId: "e1" },
        { pick: "instance", instanceId: "u1" },
      ],
    };
    const onAction = vi.fn();
    render(
      <Game
        view={{ ...singleView(), pending: pendingFor("target", options, { prompt: "Choose two targets", min: 1, max: 2 }) }}
        legal={[multi]}
        onAction={onAction}
      />,
    );

    // One board click presses the list option, and sends nothing.
    fireEvent.click(screen.getByTestId(testid.card("e1")));
    expect(onAction).not.toHaveBeenCalled();
    expect(screen.getByTestId("prompt-option-instance:e1")).toHaveAttribute("aria-pressed", "true");

    // A second board click unpresses it again, still sending nothing.
    fireEvent.click(screen.getByTestId(testid.card("e1")));
    expect(onAction).not.toHaveBeenCalled();
    expect(screen.getByTestId("prompt-option-instance:e1")).toHaveAttribute("aria-pressed", "false");

    // Two picks plus Confirm send one two-selection answer.
    fireEvent.click(screen.getByTestId(testid.card("e1")));
    fireEvent.click(screen.getByTestId(testid.card("u1")));
    expect(onAction).not.toHaveBeenCalled();
    fireEvent.click(screen.getByTestId("prompt-submit"));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenLastCalledWith(multi);
  });

  it("answers nothing for the opponent's prompt, showing the notice instead", () => {
    const onAction = vi.fn();
    render(<Game view={{ ...singleView(), pending: waitingPending }} legal={[]} onAction={onAction} />);

    fireEvent.click(screen.getByTestId(testid.card("u1")));
    expect(onAction).not.toHaveBeenCalled();
    expect(screen.getByTestId("attack-reason")).toHaveTextContent(NO_ATTACK);
  });

  it("answers nothing from a board click for a prompt of another kind", () => {
    const onAction = vi.fn();
    render(
      <Game
        view={{
          ...singleView(),
          pending: pendingFor(
            "mode",
            [
              { key: "mode:one", label: "One" },
              { key: "mode:two", label: "Two" },
            ],
            { prompt: "Choose one" },
          ),
        }}
        legal={[]}
        onAction={onAction}
      />,
    );

    fireEvent.click(screen.getByTestId(testid.card("e1")));
    expect(onAction).not.toHaveBeenCalled();
  });

  it("answers nothing from a board click on a replay", () => {
    const onAction = vi.fn();
    render(<Game view={singleView()} legal={legal} onAction={onAction} replay />);

    fireEvent.click(screen.getByTestId(testid.card("e1")));
    expect(onAction).not.toHaveBeenCalled();
  });
});

describe("R3777001 a play aimed at a face-down enemy backrow card is built by a click on its zone", () => {
  const view = baseView({
    you: emptySide("p1", { hand: [card({ instanceId: "h1" })] }),
    opponent: emptySide("p2", {
      hand: { count: 0 },
      backrow: [null, faceDownBackrow, null, faceUpBackrow("p2", { instanceId: "b1" }), null],
    }),
    hiddenTargets: [{ instanceId: "t1", zone: { player: "p2", row: "backrow", lane: 2 } }],
  });
  const aimed = (instanceId: string): ActionBody => ({
    type: "play",
    instanceId: "h1",
    targets: [{ pick: "instance", instanceId }],
  });
  const legal: ActionBody[] = [aimed("t1"), aimed("b1")];

  it("R3777001 lights the back's zone once the card is picked up, and its click sends the play naming the hidden id", () => {
    const onAction = vi.fn();
    render(<Game view={view} legal={legal} onAction={onAction} />);
    const zone = screen.getByTestId(testid.zone("opponent", "backrow", 2));
    expect(zone).not.toHaveAttribute("data-legal", "true");

    fireEvent.click(screen.getByTestId(testid.handCard("h1")));
    expect(zone).toHaveAttribute("data-legal", "true");
    expect(screen.getByTestId(testid.zone("opponent", "backrow", 3))).not.toHaveAttribute("data-legal", "true");

    fireEvent.click(zone);
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenLastCalledWith(aimed("t1"));
  });
});

describe("a half-built play or attack is dropped at the turn change (#2924)", () => {
  const attacker = (): PlayerView =>
    baseView({
      you: emptySide("p1", { units: [unit("p1", { instanceId: "u1" }), null, null, null, null] }),
      opponent: emptySide("p2", { units: [unit("p2", { instanceId: "e1" }), null, null, null, null] }),
    });
  const attack: ActionBody = { type: "attack", attackerId: "u1", targetId: "e1" };

  it("drops the selected attacker when the turn changes and keeps it dropped next turn", () => {
    const onAction = vi.fn();
    const first = attacker();
    const { rerender } = render(<Game view={first} legal={[attack]} onAction={onAction} />);

    fireEvent.click(screen.getByTestId(testid.card("u1")));
    expect(screen.getByTestId(testid.card("u1"))).toHaveAttribute("data-selected", "true");
    expect(screen.getByTestId(testid.card("e1"))).toHaveAttribute("data-glow");

    rerender(<Game view={{ ...attacker(), active: "p2", turn: 4 }} legal={[]} onAction={onAction} />);
    expect(screen.getByTestId(testid.card("u1"))).not.toHaveAttribute("data-selected");

    rerender(<Game view={{ ...attacker(), turn: 5 }} legal={[attack]} onAction={onAction} />);
    expect(screen.getByTestId(testid.card("u1"))).not.toHaveAttribute("data-selected");
    expect(screen.getByTestId(testid.card("e1"))).not.toHaveAttribute("data-glow");

    fireEvent.click(screen.getByTestId(testid.card("e1")));
    expect(onAction).not.toHaveBeenCalled();
  });

  it("closes a play's own picker when the view moves to the opponent's turn", () => {
    const onAction = vi.fn();
    const mine = baseView({ you: emptySide("p1", { hand: [card({ instanceId: "h1" })] }) });
    const plays: ActionBody[] = [
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 } },
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 2 } },
    ];
    const { rerender } = render(<Game view={mine} legal={plays} onAction={onAction} />);

    fireEvent.click(screen.getByTestId(testid.handCard("h1")));
    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-prompt-source", "play");

    rerender(<Game view={{ ...mine, active: "p2", turn: 4 }} legal={[]} onAction={onAction} />);
    expect(screen.queryByTestId("prompt-scrim")).toBeNull();
  });

  it("closes a play's own picker when the game ends on the same turn (#4743)", () => {
    const onAction = vi.fn();
    const mine = baseView({ you: emptySide("p1", { hand: [card({ instanceId: "h1" })] }) });
    const plays: ActionBody[] = [
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 } },
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 2 } },
    ];
    const { rerender } = render(<Game view={mine} legal={plays} onAction={onAction} />);

    fireEvent.click(screen.getByTestId(testid.handCard("h1")));
    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-prompt-source", "play");

    rerender(
      <Game view={{ ...mine, result: { winner: "p2", reason: "concede" } }} legal={[]} onAction={onAction} />,
    );
    expect(screen.queryByTestId("prompt-scrim")).toBeNull();
  });

  it("drops the selected attacker when the game ends on the same turn (#4743)", () => {
    const onAction = vi.fn();
    const first = attacker();
    const { rerender } = render(<Game view={first} legal={[attack]} onAction={onAction} />);

    fireEvent.click(screen.getByTestId(testid.card("u1")));
    expect(screen.getByTestId(testid.card("u1"))).toHaveAttribute("data-selected", "true");

    // The finished view still lists the attack: only the #4743 drop clears the selection, since
    // `highlightFor` already hides it (and refuses the click) whenever `legal` is empty.
    rerender(
      <Game view={{ ...first, result: { winner: "p2", reason: "concede" } }} legal={[attack]} onAction={onAction} />,
    );
    expect(screen.getByTestId(testid.card("u1"))).not.toHaveAttribute("data-selected");

    fireEvent.click(screen.getByTestId(testid.card("e1")));
    expect(onAction).not.toHaveBeenCalled();
  });

  it("keeps the selected attacker through view updates within the same turn", () => {
    const onAction = vi.fn();
    const first = attacker();
    const { rerender } = render(<Game view={first} legal={[attack]} onAction={onAction} />);

    fireEvent.click(screen.getByTestId(testid.card("u1")));
    expect(screen.getByTestId(testid.card("u1"))).toHaveAttribute("data-selected", "true");

    rerender(<Game view={{ ...first, clockMs: 59000 }} legal={[attack]} onAction={onAction} />);
    expect(screen.getByTestId(testid.card("u1"))).toHaveAttribute("data-selected", "true");

    rerender(<Game view={{ ...first, clockMs: 59000, pending: waitingPending }} legal={[attack]} onAction={onAction} />);
    expect(screen.getByTestId(testid.card("u1"))).toHaveAttribute("data-selected", "true");

    rerender(<Game view={{ ...first, clockMs: 59000, pending: null }} legal={[attack]} onAction={onAction} />);
    expect(screen.getByTestId(testid.card("u1"))).toHaveAttribute("data-selected", "true");
  });
});

// #3899 (`docs/implicit-states.md`, state 6): the board's layers at once — a burst holding the newest
// view back, a selection, a prompt and a hotseat hand-over. Each burst is built as "the board's moves
// wait for the board" builds one: a view whose window adds an event the runner animates.
describe("layer states 3899", () => {
  const AGAIN: GameEvent = { type: "damage", sourceId: null, targetId: "hero-p1", amount: 2, combat: false };
  const attacker = (over: Partial<PlayerView> = {}): PlayerView =>
    baseView({
      you: emptySide("p1", { units: [unit("p1", { instanceId: "u1" }), null, null, null, null] }),
      opponent: emptySide("p2", { units: [unit("p2", { instanceId: "e1" }), null, null, null, null] }),
      ...over,
    });
  const attack: ActionBody = { type: "attack", attackerId: "u1", targetId: "e1" };
  const asking = (): PlayerView =>
    baseView({
      pending: pendingFor(
        "answer",
        ["A", "B"].map((label) => ({ key: `mode:${label}`, label })),
        { prompt: "Pick one" },
      ),
    });
  const answerB: ActionBody = { type: "answer", choiceId: "ch1", selection: [{ pick: "mode", option: "B" }] };
  const drain = (): void => {
    act(() => {
      vi.advanceTimersByTime(10_000);
    });
  };

  it("a second burst queues behind the first and a fresh copy of the newest view adds nothing", () => {
    const onAction = vi.fn();
    const { rerender } = render(<Game view={withEvents(baseView(), START)} legal={[END_TURN]} onAction={onAction} />);
    rerender(<Game view={withEvents(baseView(), [...START, HIT])} legal={[END_TURN]} onAction={onAction} />);
    const newest = withEvents(baseView(), [...START, HIT, AGAIN]);
    rerender(<Game view={newest} legal={[END_TURN]} onAction={onAction} />);
    expect(screen.getByTestId("animation-queue")).toHaveAttribute("data-animating", "damage");

    act(() => {
      vi.advanceTimersByTime(ANIMATIONS.damage.durationMs);
    });
    expect(screen.getByTestId("animation-queue"), "the second burst plays after the first").toHaveAttribute(
      "data-animating",
      "damage",
    );
    expect(screen.getByTestId("end-turn")).toBeDisabled();

    // The same view again, as fresh JSON (a reconnect's resend, a second poll): nothing new to play.
    rerender(<Game view={structuredClone(newest)} legal={[END_TURN]} onAction={onAction} />);
    act(() => {
      vi.advanceTimersByTime(ANIMATIONS.damage.durationMs);
    });
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    expect(screen.getByTestId("end-turn")).not.toBeDisabled();
  });

  it("an animated turn change keeps a selection through the burst and drops it once the board shows the turn", () => {
    const onAction = vi.fn();
    const u1 = () => screen.getByTestId(testid.card("u1"));
    const { rerender } = render(<Game view={withEvents(attacker(), START)} legal={[attack]} onAction={onAction} />);
    fireEvent.click(u1());
    expect(u1()).toHaveAttribute("data-selected", "true");

    // A burst of the same turn: the board lights nothing while it plays, and the selection is back after it.
    rerender(<Game view={withEvents(attacker(), [...START, HIT])} legal={[attack]} onAction={onAction} />);
    expect(screen.getByTestId("animation-queue")).toBeInTheDocument();
    expect(u1()).not.toHaveAttribute("data-selected");
    drain();
    expect(u1()).toHaveAttribute("data-selected", "true");

    // A burst that carries the board on to the viewer's next turn: the selection goes once it shows it.
    rerender(<Game view={withEvents(attacker({ turn: 5 }), [...START, HIT, AGAIN])} legal={[attack]} onAction={onAction} />);
    expect(screen.getByTestId("animation-queue")).toBeInTheDocument();
    drain();
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    expect(u1()).not.toHaveAttribute("data-selected");
    expect(screen.getByTestId(testid.card("e1"))).not.toHaveAttribute("data-glow");
    fireEvent.click(screen.getByTestId(testid.card("e1")));
    expect(onAction).not.toHaveBeenCalled();
  });

  it("a prompt inside a burst opens once the board shows it and one tap answers once", () => {
    const onAction = vi.fn();
    const board = (view: PlayerView) => (
      <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
        <Game view={view} legal={[]} onAction={onAction} />
      </CatalogContext.Provider>
    );
    const { rerender } = render(board(withEvents(baseView(), START)));
    rerender(board(withEvents(asking(), [...START, HIT])));
    expect(screen.getByTestId("animation-queue")).toBeInTheDocument();
    expect(screen.queryByTestId("prompt-modal"), "the board still shows the view before the question").toBeNull();

    drain();
    expect(screen.getByTestId("prompt-modal")).toBeInTheDocument();
    fireEvent.click(screen.getByTestId("prompt-option-mode:B"));
    fireEvent.click(screen.getByTestId("prompt-option-mode:B"));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(answerB);
  });

  it("a hotseat hand-over mid-burst drains it and replays nothing", () => {
    const { rerender } = render(<Game view={withEvents(baseView(), START)} legal={[]} onAction={vi.fn()} />);
    rerender(<Game view={withEvents(baseView(), [...START, HIT])} legal={[]} onAction={vi.fn()} />);
    expect(screen.getByTestId("animation-queue")).toBeInTheDocument();

    const theirs = withEvents(
      baseView({ viewer: "p2", active: "p2", turn: 4, you: emptySide("p2"), opponent: emptySide("p1", { hand: { count: 4 } }) }),
      [...START, HIT, { type: "turnStarted", player: "p2", turn: 4 }],
    );
    rerender(<Game view={theirs} legal={[END_TURN]} onAction={vi.fn()} />);
    expect(screen.queryByTestId("animation-queue"), "the arriving seat sees no history").toBeNull();
    expect(screen.getByTestId("end-turn")).not.toBeDisabled();
    act(() => {
      vi.advanceTimersByTime(ANIMATIONS.damage.durationMs);
    });
    expect(screen.queryByTestId("animation-queue")).toBeNull();
  });

  // Unspecified (named for a person): R3060000 drops a repeat against the view it was sent against, and
  // the answer's own view is newer, so a second tap while the answered prompt fades out sends again.
  it("a second tap while the answered prompt fades sends the answer again", () => {
    const onAction = vi.fn();
    const board = (view: PlayerView) => (
      <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
        <Game view={view} legal={[]} onAction={onAction} />
      </CatalogContext.Provider>
    );
    const { rerender } = render(board(withEvents(asking(), START)));
    fireEvent.click(screen.getByTestId("prompt-option-mode:B"));
    expect(onAction).toHaveBeenCalledTimes(1);

    rerender(board(withEvents(baseView(), [...START, { type: "promptAnswered", player: "p1", choiceId: "ch1" }])));
    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-animating", "promptAnswered");
    fireEvent.click(screen.getByTestId("prompt-option-mode:B"));
    expect(onAction).toHaveBeenCalledTimes(2);
    expect(onAction).toHaveBeenLastCalledWith(answerB);

    act(() => {
      vi.advanceTimersByTime(ANIMATIONS.promptAnswered.durationMs);
    });
    expect(screen.queryByTestId("prompt-modal")).toBeNull();
  });
});

describe("R3060000 a repeat of one intent against one view is sent once", () => {
  const clickEndTurn = () => fireEvent.click(screen.getByTestId("end-turn"));

  it("R3060000 two End turn clicks against one view send one endTurn, and a new view lets the next through", () => {
    const onAction = vi.fn();
    const { rerender } = render(<Game view={baseView()} legal={[END_TURN]} onAction={onAction} />);

    clickEndTurn();
    clickEndTurn();
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(END_TURN);

    rerender(<Game view={baseView()} legal={[END_TURN]} onAction={onAction} />);
    clickEndTurn();
    expect(onAction).toHaveBeenCalledTimes(2);

    clickEndTurn();
    expect(onAction).toHaveBeenCalledTimes(2);
  });

  it("R3060000 a refusal or an offline send releases the guard, and the error line clearing does not", () => {
    const onAction = vi.fn();
    const view = baseView();
    const board = (error: string | null) => <Game view={view} legal={[END_TURN]} onAction={onAction} error={error} />;
    const { rerender } = render(board(null));

    clickEndTurn();
    clickEndTurn();
    expect(onAction).toHaveBeenCalledTimes(1);

    // A refusal arrives against the same view: the retry goes through, and its double click is one send.
    rerender(board("It is not your turn"));
    clickEndTurn();
    clickEndTurn();
    expect(onAction).toHaveBeenCalledTimes(2);

    // net.ts clears the line on every send; that is no refusal, so the repeat stays dropped.
    rerender(board(null));
    clickEndTurn();
    expect(onAction).toHaveBeenCalledTimes(2);

    // An offline send is an error too.
    rerender(board(NOT_CONNECTED_ERROR));
    clickEndTurn();
    expect(onAction).toHaveBeenCalledTimes(3);
  });

  it("R3060000 a double-tapped one-tap choice sends one answer, a different answer still goes, and a new view lets the same one go again", () => {
    const onAction = vi.fn();
    const asking = () =>
      baseView({
        pending: pendingFor(
          "answer",
          ["A", "B", "C", "D"].map((label) => ({ key: `mode:${label}`, label })),
          { prompt: "482 − 197 = ?" },
        ),
      });
    const answer = (option: string): ActionBody => ({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "mode", option }],
    });
    const board = (view: PlayerView) => (
      <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
        <Game view={view} legal={[]} onAction={onAction} />
      </CatalogContext.Provider>
    );
    const tap = (option: string) => fireEvent.click(screen.getByTestId(`prompt-option-mode:${option}`));
    const first = asking();
    const { rerender } = render(board(first));

    tap("B");
    tap("B");
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenLastCalledWith(answer("B"));

    tap("C");
    expect(onAction).toHaveBeenCalledTimes(2);
    expect(onAction).toHaveBeenLastCalledWith(answer("C"));

    rerender(board(asking()));
    tap("B");
    expect(onAction).toHaveBeenCalledTimes(3);
    expect(onAction).toHaveBeenLastCalledWith(answer("B"));
  });

  it("R3060000 a double-pressed mulligan Ready sends one mulligan", () => {
    const onAction = vi.fn();
    const hand = [
      card({ instanceId: "h1", defId: "core-002" }),
      card({ instanceId: "h2", defId: "core-019" }),
      card({ instanceId: "h3", defId: "core-004" }),
    ];
    const view = baseView({
      turn: 0,
      phase: "mulligan",
      you: emptySide("p1", { hand }),
      opponent: emptySide("p2", { hand: { count: 4 } }),
      pending: pendingFor(
        "mulligan",
        hand.map((c) => ({ key: c.instanceId, label: c.defId, instanceId: c.instanceId })),
        { min: 0, max: hand.length, prompt: "Choose the cards to keep; the rest are returned and redrawn" },
      ),
      mulligan: { youReady: false, opponentReady: false },
    });
    render(
      <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
        <Game view={view} legal={[]} onAction={onAction} />
      </CatalogContext.Provider>,
    );

    fireEvent.click(screen.getByTestId("prompt-submit"));
    fireEvent.click(screen.getByTestId("prompt-submit"));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith({ type: "mulligan", keep: ["h1", "h2", "h3"] });
  });

  it("R3060000 Concede and attacks are never dropped", () => {
    const concede: ActionBody = { type: "concede" };
    const onConcede = vi.fn();
    render(<Game view={baseView()} legal={[END_TURN, concede]} onAction={onConcede} />);
    for (let times = 0; times < 2; times += 1) {
      fireEvent.click(screen.getByTestId("concede"));
      fireEvent.click(screen.getByTestId("concede-confirm"));
    }
    expect(onConcede.mock.calls).toEqual([[concede], [concede]]);
    cleanup();

    const attack: ActionBody = { type: "attack", attackerId: "u1", targetId: "e1" };
    const view = baseView({
      you: emptySide("p1", { units: [unit("p1", { instanceId: "u1" }), null, null, null, null] }),
      opponent: emptySide("p2", { units: [unit("p2", { instanceId: "e1" }), null, null, null, null] }),
    });
    const onAttack = vi.fn();
    render(<Game view={view} legal={[attack]} onAction={onAttack} />);
    for (let times = 0; times < 2; times += 1) {
      fireEvent.click(screen.getByTestId(testid.card("u1")));
      fireEvent.click(screen.getByTestId(testid.card("e1")));
    }
    expect(onAttack.mock.calls).toEqual([[attack], [attack]]);
  });

  it("R3060000 a board whose views arrive at once (hotseat) never blocks", () => {
    const spy = vi.fn();
    function Seat() {
      const [, tick] = useState(0);
      return (
        <Game
          view={baseView()}
          legal={[END_TURN]}
          onAction={(body) => {
            spy(body);
            tick((n) => n + 1);
          }}
        />
      );
    }
    render(<Seat />);

    clickEndTurn();
    clickEndTurn();
    expect(spy).toHaveBeenCalledTimes(2);
  });
});

describe("#5230 End turn reads the turn's moves, not the selection's", () => {
  const END: ActionBody = { type: "endTurn" };
  const handView = (): PlayerView => baseView({ you: emptySide("p1", { hand: [card({ instanceId: "h1" })] }) });
  const PLAYS: ActionBody[] = [
    { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 } },
    { type: "play", instanceId: "h1", zone: { row: "units", lane: 2 } },
    END,
  ];
  const attackView = (): PlayerView =>
    baseView({
      you: emptySide("p1", { units: [unit("p1", { instanceId: "u1" }), unit("p1", { instanceId: "u3" }), null, null, null] }),
      opponent: emptySide("p2", { hand: { count: 3 }, units: [unit("p2", { instanceId: "e1" }), null, null, null, null] }),
    });
  const ATTACKS: ActionBody[] = [
    { type: "attack", attackerId: "u1", targetId: "e1" },
    { type: "attack", attackerId: "u1", targetId: "hero-p2" },
    { type: "attack", attackerId: "u3", targetId: "hero-p2" },
    END,
  ];
  const endTurnButton = (): HTMLElement => screen.getByTestId(testid.endTurn);

  // The pointer helpers of test/ux/drag-continue.test.tsx.
  const POINTER = 1;
  const PRESS = { x: 200, y: 400 };
  let under: Element[] = [];
  const over = (...stack: Element[]): void => {
    under = stack;
  };
  const move = (x: number, y: number): void => {
    fireEvent.pointerMove(window, { pointerId: POINTER, clientX: x, clientY: y });
  };
  const lift = (source: Element): void => {
    over(source);
    fireEvent.pointerDown(source, { pointerId: POINTER, button: 0, clientX: PRESS.x, clientY: PRESS.y });
    move(PRESS.x, PRESS.y - 2 * DRAG_THRESHOLD_PX);
  };

  beforeEach(() => {
    under = [];
    document.elementsFromPoint = (() => under) as Document["elementsFromPoint"];
  });

  afterEach(() => {
    delete (document as Partial<Document>).elementsFromPoint;
    document.documentElement.removeAttribute("data-dragging");
  });

  it("#5230 a card picked up with a click leaves End turn reading ready", () => {
    writeSettings({ dragToPlay: false });
    render(<Game view={handView()} legal={PLAYS} onAction={vi.fn()} />);
    expect(endTurnButton()).toHaveAttribute("data-turn-state", "ready");

    fireEvent.click(screen.getByTestId(testid.handCard("h1")));

    expect(screen.getByTestId(testid.handCard("h1"))).toHaveAttribute("data-selected", "true");
    expect(endTurnButton()).toHaveAttribute("data-turn-state", "ready");
  });

  it("#5230 a card lifted by a drag leaves End turn reading ready", () => {
    render(<Game view={handView()} legal={PLAYS} onAction={vi.fn()} />);

    lift(screen.getByTestId(testid.handCard("h1")));

    expect(document.documentElement).toHaveAttribute("data-dragging", "play");
    expect(endTurnButton()).toHaveAttribute("data-turn-state", "ready");
  });

  it.each(["u1", "u3"])("#5230 attacker %s selected leaves End turn reading ready", (id) => {
    render(<Game view={attackView()} legal={ATTACKS} onAction={vi.fn()} />);

    fireEvent.click(screen.getByTestId(testid.card(id)));

    expect(screen.getByTestId(testid.card(id))).toHaveAttribute("data-selected", "true");
    expect(screen.getByTestId(testid.hero("opponent"))).toHaveAttribute("data-glow");
    // u3 can only hit the hero, so an enemy unit's id is no glow and no move; u1 can hit both.
    if (id === "u3") expect(screen.getByTestId(testid.card("e1"))).not.toHaveAttribute("data-glow");
    expect(endTurnButton()).toHaveAttribute("data-turn-state", "ready");
  });

  it("#5230 aiming a dragged attacker between an enemy unit and the hero does not change End turn", () => {
    render(<Game view={attackView()} legal={ATTACKS} onAction={vi.fn()} />);

    lift(screen.getByTestId(testid.card("u1")));
    expect(document.documentElement).toHaveAttribute("data-dragging", "attack");
    expect(endTurnButton()).toHaveAttribute("data-turn-state", "ready");

    over(screen.getByTestId(testid.hero("opponent")));
    move(600, 60);
    expect(endTurnButton()).toHaveAttribute("data-turn-state", "ready");

    over(screen.getByTestId(testid.card("e1")));
    move(500, 120);
    expect(endTurnButton()).toHaveAttribute("data-turn-state", "ready");

    over(screen.getByTestId(testid.hero("opponent")));
    move(600, 60);
    expect(endTurnButton()).toHaveAttribute("data-turn-state", "ready");
  });

  it("#5230 with Confirm end turn on and a Unit picked up, the first press arms and the second sends", () => {
    writeSettings({ confirmEndTurn: true, dragToPlay: false });
    const onAction = vi.fn();
    render(<Game view={handView()} legal={PLAYS} onAction={onAction} />);

    fireEvent.click(screen.getByTestId(testid.handCard("h1")));
    expect(screen.getByTestId(testid.handCard("h1"))).toHaveAttribute("data-selected", "true");

    fireEvent.click(endTurnButton());
    expect(onAction).not.toHaveBeenCalled();
    expect(endTurnButton()).toHaveAttribute("data-confirm", "armed");
    expect(endTurnButton()).toHaveTextContent("Confirm end turn");

    fireEvent.click(endTurnButton());
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(END);
  });

  it("#5230 with no move left but End turn, the state is waiting and one press ends the turn", () => {
    writeSettings({ confirmEndTurn: true });
    const onAction = vi.fn();
    render(<Game view={baseView()} legal={[END]} onAction={onAction} />);
    expect(endTurnButton()).toHaveAttribute("data-turn-state", "waiting");

    fireEvent.click(endTurnButton());

    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(END);
    expect(endTurnButton()).not.toHaveAttribute("data-confirm");
  });
});
