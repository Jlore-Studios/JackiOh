// The opponent's-play showcase as the player sees it (CardShowcase.tsx): from the redacted view
// alone, with a back for a card the view hides (R97, R227).

import { CATALOG } from "@jackioh/cards";
import type { GameEvent, PlayerView } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { resetFxSettingsForTests, setFxSettings } from "../../fx/settings.ts";
import { __resetSettingsForTests, writeSettings } from "../../settings/store.ts";
import { withCatalog } from "../../test/board.tsx";
import { baseView, unit, withEvents } from "../../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import { stubPhoneBar, stubPhonePortrait } from "../../test/phoneBar.ts";
import { createAnimationQueue } from "../animations.ts";
import { BoardModeContext } from "../boardMode.ts";
import Game from "../Game.tsx";
import CardShowcase from "./CardShowcase.tsx";
import {
  SHOWCASE_GATE_MAX_MS,
  SHOWCASE_HOLD_MS,
  SHOWCASE_LINGER_MS,
  SHOWCASE_MULTICAST_HOLD_MS,
  TRAP_REVEAL_TEXT,
  showcaseCastHoldMs,
  showcaseHoldMs,
  showcaseTestid as T,
} from "./constants.ts";

const PANTHER = "core-032";
const PANTHER_NAME = CATALOG[PANTHER]?.name ?? "";
const SHEEPISH = "core-041";
const SHEEPISH_NAME = CATALOG[SHEEPISH]?.name ?? "";
const TESLA = "classic-005";
const TESLA_NAME = CATALOG[TESLA]?.name ?? "";

const SMOOTHIE = "stinkyscapeplus-017";
const SMOOTHIE_NAME = CATALOG[SMOOTHIE]?.name ?? "";
const TWO_GRAPES = "classicplus-065";
const TWO_GRAPES_NAME = CATALOG[TWO_GRAPES]?.name ?? "";
const VINE = "classicplus-066";
const VINE_NAME = CATALOG[VINE]?.name ?? "";

/** R10186000: the whole time the opponent's play is up with nothing behind it. */
const WHOLE_MS = SHOWCASE_HOLD_MS + SHOWCASE_LINGER_MS;

/** Runs a play's hold out and then its linger: the second timer starts only once the first has rendered. */
function outlast(): void {
  advance(SHOWCASE_HOLD_MS);
  advance(SHOWCASE_LINGER_MS);
}

const TURN: GameEvent = { type: "turnStarted", player: "p2", turn: 4 };

function played(player: "p1" | "p2", instanceId: string, defId: string): GameEvent {
  return { type: "cardPlayed", player, instanceId, defId, costPaid: 2 };
}

function mountThen(events: GameEvent[], before: PlayerView = withEvents(baseView(), [TURN])): { next: (view: PlayerView) => void } {
  const { rerender } = render(withCatalog(<CardShowcase view={before} />));
  const next = (view: PlayerView): void => {
    rerender(withCatalog(<CardShowcase view={view} />));
  };
  next(withEvents(baseView(), [TURN, ...events]));
  return { next };
}

function advance(ms: number): void {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

beforeEach(() => {
  vi.useFakeTimers();
  resetFxSettingsForTests();
  __resetSettingsForTests();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  resetFxSettingsForTests();
  __resetSettingsForTests();
  try {
    window.localStorage.clear();
  } catch {
    // Storage is optional.
  }
});

describe("the opponent's play is held up", () => {
  it("shows the opponent's played card face, click-through, and says so politely", () => {
    mountThen([played("p2", "c7", PANTHER)]);
    const showcase = screen.getByTestId(T.root);
    expect(showcase).toHaveAttribute("data-showcase", "played");
    expect(showcase).toHaveAttribute("data-showcase-def", PANTHER);
    expect(showcase).toHaveAttribute("aria-hidden", "true");
    expect(showcase.style.pointerEvents, "click-through").toBe("none");
    expect(screen.getByTestId(T.caption)).toHaveTextContent("Opponent played");
    expect(screen.getByTestId(T.face)).toHaveTextContent(PANTHER_NAME);
    expect(screen.getByTestId(T.live)).toHaveTextContent(`Opponent played ${PANTHER_NAME}`);
    expect(screen.getByTestId(T.live)).toHaveAttribute("aria-live", "polite");
    // A face in the showcase answers no board selector (B20).
    expect(showcase.querySelector("[data-testid^='card-'], [data-testid^='hand-card-']")).toBeNull();
  });

  it("goes by itself after its hold and its linger", () => {
    mountThen([played("p2", "c7", PANTHER)]);
    advance(SHOWCASE_HOLD_MS);
    advance(SHOWCASE_LINGER_MS - 1);
    expect(screen.getByTestId(T.root)).toBeInTheDocument();
    advance(1);
    expect(screen.queryByTestId(T.root)).toBeNull();
    expect(screen.getByTestId(T.live)).toHaveTextContent("");
  });

  it("Issue #10110 the showcase carries its play's instance, and none for a hidden play", () => {
    const { next } = mountThen([played("p2", "c7", PANTHER)]);
    expect(screen.getByTestId(T.root)).toHaveAttribute("data-showcase-instance", "c7");
    outlast();
    next(withEvents(baseView(), [TURN, played("p2", "c7", PANTHER), played("p2", "hidden", "hidden")]));
    expect(screen.getByTestId(T.root)).not.toHaveAttribute("data-showcase-instance");
  });

  it("R201 holds and lingers for their times divided by the effects speed", () => {
    setFxSettings({ speed: 2 });
    mountThen([played("p2", "c7", PANTHER)]);
    expect(showcaseHoldMs(2)).toBe(SHOWCASE_HOLD_MS / 2);
    advance(SHOWCASE_HOLD_MS / 2);
    expect(screen.getByTestId(T.root)).not.toHaveAttribute("data-showcase");
    advance(SHOWCASE_LINGER_MS / 2 - 1);
    expect(screen.getByTestId(T.root)).toBeInTheDocument();
    advance(1);
    expect(screen.queryByTestId(T.root)).toBeNull();
    expect(showcaseHoldMs(0.5)).toBe(SHOWCASE_HOLD_MS * 2);
  });

  it("never shows the viewer's own play", () => {
    mountThen([played("p1", "c3", "core-011")]);
    expect(screen.queryByTestId(T.root)).toBeNull();
    expect(screen.getByTestId(T.live)).toHaveTextContent("");
  });

  it("shows nothing for the first view it is given: that board has always been there", () => {
    render(withCatalog(<CardShowcase view={withEvents(baseView(), [TURN, played("p2", "c7", PANTHER)])} />));
    expect(screen.queryByTestId(T.root)).toBeNull();
  });

  it("R97 / R227 a card set face down is a back with a caption, and nothing names it", () => {
    mountThen([
      played("p2", "hidden", "hidden"),
      { type: "summoned", player: "p2", instanceId: "hidden", defId: "hidden", row: "backrow", lane: 3 },
    ]);
    const showcase = screen.getByTestId(T.root);
    expect(showcase).toHaveAttribute("data-showcase", "set");
    expect(showcase).not.toHaveAttribute("data-showcase-def");
    expect(screen.getByTestId(T.back)).toBeInTheDocument();
    expect(screen.queryByTestId(T.face)).toBeNull();
    expect(screen.getByTestId(T.caption)).toHaveTextContent("Opponent set a card");
    expect(screen.getByTestId(T.live)).toHaveTextContent("Opponent set a card");
    expect(document.body.innerHTML).not.toMatch(/core-\d+/);
    expect(document.body.textContent).not.toContain(CATALOG[SHEEPISH]?.name ?? "Sheepish");
  });

  it("#6937 a card set face down shows its cost and title in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const events: GameEvent[] = [
        TURN,
        played("p2", "hidden", "hidden"),
        { type: "summoned", player: "p2", instanceId: "hidden", defId: "hidden", row: "backrow", lane: 3 },
      ];
      const { rerender } = render(withCatalog(<CardShowcase view={withEvents(baseView(), [TURN])} />));
      const after = withEvents(
        baseView({ opponent: { ...baseView().opponent, backrow: [null, null, { faceDown: true, cost: 3 }, null, null] } }),
        events,
      );
      rerender(withCatalog(<CardShowcase view={after} />));
      const cost = screen.getByTestId(T.cost);
      expect(cost).toHaveTextContent(arabicDigits(3));
      expect(cost).toHaveAttribute("data-cost", "3");
      expect(cost).toHaveAttribute("title", `(${arabicDigits(3)}) Cost`);
    } finally {
      restore();
    }
  });

  it("R370 a card set face down shows the cost its back shows on the board, and still names nothing", () => {
    const events: GameEvent[] = [
      TURN,
      played("p2", "hidden", "hidden"),
      { type: "summoned", player: "p2", instanceId: "hidden", defId: "hidden", row: "backrow", lane: 3 },
    ];
    const before = withEvents(baseView(), [TURN]);
    const { rerender } = render(withCatalog(<CardShowcase view={before} />));
    const after = withEvents(
      baseView({ opponent: { ...baseView().opponent, backrow: [null, null, { faceDown: true, cost: 3 }, null, null] } }),
      events,
    );
    rerender(withCatalog(<CardShowcase view={after} />));
    const cost = screen.getByTestId(T.cost);
    expect(cost).toHaveTextContent("3");
    expect(cost).toHaveAttribute("title", "(3) Cost");
    expect(screen.getByTestId(T.back)).toContainElement(cost);
    expect(screen.getByTestId(T.caption)).toHaveTextContent("Opponent set a card");
    expect(document.body.innerHTML).not.toMatch(/core-\d+/);
  });

  it("plays one after another, newest SHOWCASE_QUEUE_MAX at most", () => {
    const many = ["core-001", "core-003", "core-005", "core-008", "core-011"].map((defId, at) => played("p2", `c${String(at + 10)}`, defId));
    mountThen(many);
    const shown: (string | null)[] = [];
    for (let i = 0; i < many.length; i += 1) {
      shown.push(document.querySelector(`[data-testid="${T.root}"][data-showcase]`)?.getAttribute("data-showcase-def") ?? null);
      advance(SHOWCASE_HOLD_MS);
    }
    expect(shown.filter((defId) => defId !== null)).toEqual(["core-005", "core-008", "core-011"]);
  });

  it("Escape, or a pointer down anywhere, puts it away with whatever was waiting", () => {
    const { next } = mountThen([played("p2", "c7", PANTHER), played("p2", "c8", "core-011")]);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByTestId(T.root)).toBeNull();
    advance(SHOWCASE_HOLD_MS * 3);
    expect(screen.queryByTestId(T.root)).toBeNull();

    next(withEvents(baseView(), [TURN, played("p2", "c7", PANTHER), played("p2", "c8", "core-011"), played("p2", "c9", "core-003")]));
    expect(screen.getByTestId(T.root)).toHaveAttribute("data-showcase-def", "core-003");
    fireEvent.pointerDown(document.body);
    expect(screen.queryByTestId(T.root)).toBeNull();
  });

  it("a game over takes it down", () => {
    const { next } = mountThen([played("p2", "c7", PANTHER)]);
    next({ ...withEvents(baseView(), [TURN, played("p2", "c7", PANTHER)]), result: { winner: "p2", reason: "concede" } });
    expect(screen.queryByTestId(T.root)).toBeNull();
  });

  it("reduced motion still shows it, for the same hold, without motion", () => {
    writeSettings({ reduceMotion: true });
    mountThen([played("p2", "c7", PANTHER)]);
    expect(screen.getByTestId(T.root)).toHaveAttribute("data-motion", "reduce");
    advance(SHOWCASE_HOLD_MS);
    expect(screen.queryByTestId(T.root)).toBeNull();
  });
});

describe("R10186000 the opponent's play lingers", () => {
  const root = (): HTMLElement | null => screen.queryByTestId(T.root);

  it("R10186000 the opponent's play lingers past its hold and stops holding the AI", () => {
    mountThen([played("p2", "c7", PANTHER)]);
    const showcase = screen.getByTestId(T.root);
    const seq = showcase.getAttribute("data-seq");
    // One fade, at the end of the whole time (showcase.css reads --showcase-ms).
    expect(showcase.style.getPropertyValue("--showcase-ms")).toBe(`${String(WHOLE_MS)}ms`);
    advance(SHOWCASE_HOLD_MS - 1);
    expect(root()).toHaveAttribute("data-showcase", "played");
    advance(1);
    // The practice AI and the coach wait on `[data-showcase]`: nothing carries it now.
    expect(document.querySelector("[data-showcase]")).toBeNull();
    expect(root(), "the same element, not a second entrance").toBe(showcase);
    expect(root()).toHaveAttribute("data-seq", seq ?? "");
    expect(root()).toHaveAttribute("data-showcase-instance", "c7");
    expect(root()?.style.pointerEvents).toBe("none");
    expect(root()?.style.getPropertyValue("--showcase-ms")).toBe(`${String(WHOLE_MS)}ms`);
    advance(SHOWCASE_LINGER_MS - 1);
    expect(root()).not.toBeNull();
    advance(1);
    expect(root()).toBeNull();
  });

  it("R10186000 a set and a hidden play linger too, and a press or Escape ends a linger", () => {
    const hidden = played("p2", "hidden", "hidden");
    const set: GameEvent = { type: "summoned", player: "p2", instanceId: "hidden", defId: "hidden", row: "backrow", lane: 3 };
    for (const [events, end] of [
      [[hidden, set], () => fireEvent.keyDown(window, { key: "Escape" })],
      [[hidden], () => fireEvent.pointerDown(document.body)],
    ] as const) {
      mountThen([...events]);
      advance(SHOWCASE_HOLD_MS);
      expect(root()).not.toBeNull();
      expect(root()).not.toHaveAttribute("data-showcase");
      end();
      expect(root()).toBeNull();
      cleanup();
    }
  });

  it("R10186000 a waiting or arriving play ends the linger", () => {
    const first = played("p2", "c7", PANTHER);
    const second = played("p2", "c8", "core-011");
    const third = played("p2", "c9", "core-003");
    const { next } = mountThen([first, second]);
    // One already waits: the first makes way at the end of its hold.
    advance(SHOWCASE_HOLD_MS);
    expect(root()).toHaveAttribute("data-showcase-def", "core-011");
    expect(root()).toHaveAttribute("data-showcase", "played");
    // One arrives while the second lingers: it goes up at once, and holds in full.
    advance(SHOWCASE_HOLD_MS);
    advance(SHOWCASE_LINGER_MS / 2);
    expect(root()).not.toHaveAttribute("data-showcase");
    next(withEvents(baseView(), [TURN, first, second, third]));
    expect(root()).toHaveAttribute("data-showcase-def", "core-003");
    advance(SHOWCASE_HOLD_MS - 1);
    expect(root()).toHaveAttribute("data-showcase", "played");
    advance(1);
    advance(SHOWCASE_LINGER_MS);
    expect(root()).toBeNull();
  });

  it("R10186000 a phone, reduced motion, effects off and Low graphics never linger", () => {
    const gone = (why: string): void => {
      mountThen([played("p2", "c7", PANTHER)]);
      advance(SHOWCASE_HOLD_MS - 1);
      expect(root(), why).not.toBeNull();
      advance(1);
      expect(root(), why).toBeNull();
      cleanup();
      resetFxSettingsForTests();
      __resetSettingsForTests();
    };
    for (const stub of [stubPhonePortrait, stubPhoneBar]) {
      const restore = stub(true);
      try {
        gone("a phone");
      } finally {
        restore();
      }
    }
    writeSettings({ reduceMotion: true });
    gone("reduced motion");
    setFxSettings({ intensity: "off" });
    gone("effects off");
    writeSettings({ lowGraphics: true });
    gone("Low graphics");
  });

  it("R10186000 a cast and a Trap keep their holds", () => {
    mountThen([{ type: "trapFired", instanceId: "b1", defId: SHEEPISH, controller: "p2", row: "backrow", lane: 2 }]);
    expect(root()).toHaveAttribute("data-showcase", "trap");
    advance(SHOWCASE_MULTICAST_HOLD_MS - 1);
    expect(root()).toHaveAttribute("data-showcase", "trap");
    advance(1);
    expect(root()).toBeNull();
    cleanup();

    mountThen([
      { type: "drawn", player: "p2", instanceId: "c21", defId: "core-021" },
      played("p2", "c21", "core-021"),
    ]);
    expect(root()).toHaveAttribute("data-showcase", "cast");
    advance(showcaseCastHoldMs(1) - 1);
    expect(root()).toHaveAttribute("data-showcase", "cast");
    advance(1);
    expect(root()).toBeNull();
  });
});

describe("R7600000 a played Smoothie names its Fruits", () => {
  function smoothie(radiant: boolean, instanceId = "c40", defId = SMOOTHIE): GameEvent {
    const runs = [TWO_GRAPES, VINE].map((fruit) => ({ defId: fruit, radiant }));
    return { type: "cardPlayed", player: "p2", instanceId, defId, costPaid: 3, runs };
  }

  it("R7600000 the opponent's cast reveal of a Smoothie names its Fruits", () => {
    expect([SMOOTHIE_NAME, TWO_GRAPES_NAME, VINE_NAME]).not.toContain("");
    mountThen([smoothie(false)]);
    expect(screen.getByTestId(T.face)).toHaveTextContent(SMOOTHIE_NAME);
    expect(screen.getByTestId(T.runs)).toHaveTextContent(`${SMOOTHIE_NAME}: ${TWO_GRAPES_NAME}, ${VINE_NAME}`);
    expect(screen.getByTestId(T.live)).toHaveTextContent(`Opponent played ${SMOOTHIE_NAME}: ${TWO_GRAPES_NAME}, ${VINE_NAME}`);
  });

  it("R7600000 a Radiant Smoothie's reveal names its Fruits' Radiant faces", () => {
    mountThen([smoothie(true)]);
    expect(screen.getByTestId(T.runs)).toHaveTextContent(`${SMOOTHIE_NAME}: Radiant ${TWO_GRAPES_NAME}, Radiant ${VINE_NAME}`);
  });

  it("R7600000 a play with no Fruits, or one the view hides, names none", () => {
    mountThen([played("p2", "c7", PANTHER)]);
    expect(screen.queryByTestId(T.runs)).toBeNull();
    cleanup();
    mountThen([smoothie(false, "hidden", "hidden")]);
    expect(screen.getByTestId(T.back)).toBeInTheDocument();
    expect(screen.queryByTestId(T.runs)).toBeNull();
    expect(document.body.textContent).not.toContain(TWO_GRAPES_NAME);
  });
});

describe("issue #1493 trap reveals are held up", () => {
  const fired = (controller: "p1" | "p2", instanceId: string, defId: string): GameEvent => ({
    type: "trapFired",
    instanceId,
    defId,
    controller,
    row: "backrow",
    lane: 2,
  });

  it("R10317004 in a Battlegrounds fight its name and words stand beside it, and in the card game they do not", () => {
    for (const mode of ["cards", "battlegrounds"] as const) {
      const shown = (events: GameEvent[]) => (
        <BoardModeContext.Provider value={mode}>{withCatalog(<CardShowcase view={withEvents(baseView(), events)} />)}</BoardModeContext.Provider>
      );
      const { rerender } = render(shown([TURN]));
      rerender(shown([TURN, fired("p2", "b1", SHEEPISH)]));
      expect(screen.getByTestId(T.face)).toBeInTheDocument();
      if (mode === "cards") expect(screen.queryByTestId(T.words)).toBeNull();
      else expect(screen.getByTestId(T.words)).toHaveTextContent(SHEEPISH_NAME);
      cleanup();
    }
  });

  it("#7058 the multicast badge reads in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const sheepish = fired("p2", "b1", SHEEPISH);
      const tesla = fired("p2", "t5", TESLA);
      const teslaUnit = unit("p2", { instanceId: "t5", defId: TESLA, keywords: [{ kind: "Animated" }] });
      const base = baseView({ opponent: { ...baseView().opponent, units: [teslaUnit, null, null, null, null] } });
      const { rerender } = render(withCatalog(<CardShowcase view={withEvents(base, [TURN])} />));
      rerender(withCatalog(<CardShowcase view={withEvents(base, [TURN, sheepish, tesla])} />));
      expect(screen.getByTestId(T.ordinal)).toHaveTextContent(`#${arabicDigits(1)}`);
      expect(screen.getByTestId(T.ordinal)).toHaveAttribute("data-ordinal", "1");
      advance(SHOWCASE_MULTICAST_HOLD_MS);
      expect(screen.getByTestId(T.ordinal)).toHaveTextContent(`#${arabicDigits(2)}`);
    } finally {
      restore();
    }
  });

  it("issue #1493 shows a Trap and an Animated Field Trap as numbered reveal close-ups", () => {
    const sheepish = fired("p2", "b1", SHEEPISH);
    const tesla = fired("p2", "t5", TESLA);
    // Tesla stands animated in its unit zone: the close-up draws the card as the view lists it now.
    const teslaUnit = unit("p2", { instanceId: "t5", defId: TESLA, keywords: [{ kind: "Animated" }] });
    const base = baseView({ opponent: { ...baseView().opponent, units: [teslaUnit, null, null, null, null] } });
    const { rerender } = render(withCatalog(<CardShowcase view={withEvents(base, [TURN])} />));
    rerender(withCatalog(<CardShowcase view={withEvents(base, [TURN, sheepish, tesla])} />));
    const showcase = screen.getByTestId(T.root);
    expect(showcase).toHaveAttribute("data-showcase", "trap");
    expect(showcase).toHaveAttribute("data-showcase-def", SHEEPISH);
    expect(screen.getByTestId(T.face)).toHaveTextContent(SHEEPISH_NAME);
    expect(screen.getByTestId(T.caption)).toHaveTextContent(TRAP_REVEAL_TEXT.caption);
    expect(screen.getByTestId(T.live)).toHaveTextContent(`the opponent's Trap ${SHEEPISH_NAME} fired (1)`);
    expect(screen.getByTestId(T.ordinal)).toHaveTextContent("#1");
    advance(SHOWCASE_MULTICAST_HOLD_MS);
    expect(screen.getByTestId(T.root)).toHaveAttribute("data-showcase-def", TESLA);
    expect(screen.getByTestId(T.face)).toHaveTextContent(TESLA_NAME);
    expect(screen.getByTestId(T.ordinal)).toHaveTextContent("#2");
  });

  it("R2734000 the other seat's reveal shows the trap's face and names it", () => {
    // p1 is the viewer: p2's trap, fired into its graveyard, is named on this seat as on its controller's.
    mountThen([fired("p2", "b1", SHEEPISH)]);
    const showcase = screen.getByTestId(T.root);
    expect(showcase).toHaveAttribute("data-showcase", "trap");
    expect(showcase).toHaveAttribute("data-showcase-def", SHEEPISH);
    expect(screen.getByTestId(T.face)).toHaveTextContent(SHEEPISH_NAME);
    expect(screen.queryByTestId(T.back)).toBeNull();
    expect(screen.getByTestId(T.caption)).toHaveTextContent(TRAP_REVEAL_TEXT.caption);
    expect(screen.getByTestId(T.live)).toHaveTextContent(`the opponent's Trap ${SHEEPISH_NAME} fired`);
  });

  it("issue #1493 a trap behind the sentinel (R763) reveals as a back without leaking it", () => {
    mountThen([fired("p2", "hidden", "hidden")]);
    const showcase = screen.getByTestId(T.root);
    expect(showcase).toHaveAttribute("data-showcase", "trap");
    expect(showcase).not.toHaveAttribute("data-showcase-def");
    expect(screen.getByTestId(T.back)).toBeInTheDocument();
    expect(screen.queryByTestId(T.face)).toBeNull();
    expect(screen.queryByTestId(T.ordinal), "a lone reveal gets no badge").toBeNull();
    expect(screen.getByTestId(T.caption)).toHaveTextContent(TRAP_REVEAL_TEXT.caption);
    expect(screen.getByTestId(T.live)).toHaveTextContent("the opponent's face-down Trap fired");
    expect(document.body.innerHTML).not.toMatch(/core-\d+/);
    expect(document.body.textContent).not.toContain(SHEEPISH_NAME);
    advance(SHOWCASE_MULTICAST_HOLD_MS);
    expect(screen.queryByTestId(T.root)).toBeNull();
  });
});

describe("per viewer, as a hotseat device is handed over", () => {
  const asP2 = (events: GameEvent[]): PlayerView =>
    withEvents(baseView({ viewer: "p2", you: baseView().opponent, opponent: baseView().you }), events);

  it("the arriving seat catches up on the plays made since it last held the device, and only those", () => {
    const log: GameEvent[] = [TURN];
    const { rerender } = render(withCatalog(<CardShowcase view={withEvents(baseView(), [...log])} />));
    const show = (view: PlayerView): void => {
      rerender(withCatalog(<CardShowcase view={view} />));
    };
    // p2 takes the device and plays; its own play is not shown to it.
    show(asP2([...log]));
    log.push(played("p2", "c7", PANTHER), { type: "turnEnded", player: "p2", turn: 4, unspentMana: 0 });
    show(asP2([...log]));
    expect(screen.queryByTestId(T.root)).toBeNull();
    // Back to p1: p2's play is new to p1.
    show(withEvents(baseView(), [...log]));
    expect(screen.getByTestId(T.root)).toHaveAttribute("data-showcase-def", PANTHER);
    outlast();
    // p1 plays: its own. Back to p2, whose last view already had its own play: p1's is the only new one.
    log.push(played("p1", "c3", "core-011"));
    show(withEvents(baseView(), [...log]));
    expect(screen.queryByTestId(T.root)).toBeNull();
    show(asP2([...log]));
    expect(screen.getByTestId(T.root)).toHaveAttribute("data-showcase-def", "core-011");
    outlast();
    expect(screen.queryByTestId(T.root)).toBeNull();
  });

  // R2652000: a face-down Ace in the Hole's tails is its controller's alone, so p1's view holds it and
  // p2's never does; the words said to p1 must not stay on the device, or arrive, once p2 holds it.
  const ACE = "classic-065";
  const tails: GameEvent = {
    type: "rolled",
    player: "p1",
    instanceId: "c65",
    defId: ACE,
    kind: "coin",
    sides: 2,
    rolls: [{ faces: [2], kept: 0 }],
  };
  const ended: GameEvent = { type: "turnEnded", player: "p1", turn: 4, unspentMana: 0 };
  const said = (): string => screen.getByTestId(T.rollLive).textContent ?? "";

  it("R2652000 a roll said to one seat is gone from the live region once the device is handed over", () => {
    const { rerender } = render(withCatalog(<CardShowcase view={withEvents(baseView(), [TURN])} />));
    rerender(withCatalog(<CardShowcase view={withEvents(baseView(), [TURN, tails, ended])} />));
    expect(said()).toMatch(/flipped a coin: tails/);
    rerender(withCatalog(<CardShowcase view={asP2([TURN, ended])} />));
    expect(said()).toBe("");
    // Nor does it come back to p1, whose window has nothing new.
    rerender(withCatalog(<CardShowcase view={withEvents(baseView(), [TURN, tails, ended])} />));
    expect(said()).toBe("");
  });

  it("R2652000 a roll still waiting on its runner entry is never said to the seat that took the device", () => {
    const queue = createAnimationQueue({ schedule: () => undefined, reducedMotion: false });
    const tree = (view: PlayerView) => withCatalog(<CardShowcase view={view} queue={queue} />);
    const { rerender } = render(tree(withEvents(baseView(), [TURN])));
    rerender(tree(withEvents(baseView(), [TURN, tails, ended])));
    // Gated: nothing is said until the runner reaches it.
    expect(said()).toBe("");
    rerender(tree(asP2([TURN, ended])));
    // The gate lets go with p2 holding the device: the words were p1's.
    advance(SHOWCASE_GATE_MAX_MS);
    expect(said()).toBe("");
  });
});

describe("mounted by the board", () => {
  it("Game holds the opponent's play up as its view arrives, and never takes the board's moves away", () => {
    const before = withEvents(baseView({ active: "p2" }), [TURN]);
    const onAction = vi.fn();
    const { rerender } = render(withCatalog(<Game view={before} legal={[]} onAction={onAction} />));
    const after = withEvents(baseView({ active: "p2" }), [TURN, played("p2", "c7", PANTHER)]);
    rerender(withCatalog(<Game view={after} legal={[]} onAction={onAction} />));
    expect(screen.getByTestId(T.root)).toHaveAttribute("data-showcase-def", PANTHER);
    // The showcase carries no data-animating: it holds no view back and cy.settled() never waits on it.
    expect(screen.getByTestId(T.root)).not.toHaveAttribute("data-animating");
    expect(screen.getByTestId(T.root).querySelector("[data-animating]")).toBeNull();
  });

  it("issue #1146 Game holds up each card a winning Jogg's Box casts, before the result covers the board", () => {
    const BOX = "classicplus-047";
    const SPELL = "core-010";
    const ours: GameEvent = { type: "turnStarted", player: "p1", turn: 5 };
    const cast = (id: string): GameEvent[] => [
      { type: "cardPlayed", player: "p1", instanceId: id, defId: SPELL, costPaid: 0 },
      { type: "damage", sourceId: id, targetId: "hero-p2", amount: 3, combat: false },
      { type: "cardResolved", player: "p1", instanceId: id, defId: SPELL, permanent: false, costPaid: 0 },
    ];
    const { rerender } = render(withCatalog(<Game view={withEvents(baseView(), [ours])} legal={[]} onAction={vi.fn()} />));
    const won: PlayerView = {
      ...withEvents(baseView(), [
        ours,
        { type: "cardPlayed", player: "p1", instanceId: "box", defId: BOX, costPaid: 4 },
        ...cast("c1"),
        ...cast("c2"),
        { type: "gameOver", winner: "p1", reason: "hero-death" },
      ]),
      result: { winner: "p1", reason: "hero-death" },
    };
    rerender(withCatalog(<Game view={won} legal={[]} onAction={vi.fn()} />));
    const ordinals = new Set<string>();
    for (let ms = 0; ms < 20_000 && screen.queryByTestId("result-overlay") === null; ms += 50) {
      const ordinal = screen.queryByTestId(T.ordinal)?.getAttribute("data-ordinal");
      if (ordinal != null) ordinals.add(ordinal);
      advance(50);
    }
    expect([...ordinals]).toEqual(["1", "2"]);
    expect(screen.getByTestId("result-overlay")).toBeInTheDocument();
    expect(screen.queryByTestId(T.root), "the game over takes it down as the result comes up").toBeNull();
  });
});
