// #8852: the board draws again on every step of the animation queue, and a step names one or two elements: only the region
// that holds them (a zone, a seat, a hand) may draw again. Counted through what each region draws once per render: a zone's
// `TileAura`, a seat's `Hero`, a hand's `useHandSpring`. The other half is that nothing goes stale: each element the board
// can animate or light shows it when a board already drawn is handed that step alone.

import { act, cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { GameEvent, GameEventType, PlayerView } from "@jackioh/shared";

import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { withCatalog } from "../test/board.tsx";
import { fullBoardView } from "../test/fixtures.ts";
import Board from "./Board.tsx";
import { NO_HIGHLIGHT, testid, type AnimatingMap, type AnimationFrames, type Highlight } from "./contract.ts";

const drawn = vi.hoisted(() => ({ zones: 0, seats: 0, hands: 0 }));

vi.mock("../fx/aura/TileAura.tsx", async (importOriginal) => {
  const real = await importOriginal<typeof import("../fx/aura/TileAura.tsx")>();
  return {
    ...real,
    TileAura: (props: Parameters<typeof real.TileAura>[0]) => {
      drawn.zones += 1;
      return <real.TileAura {...props} />;
    },
  };
});

vi.mock("./Hero.tsx", async (importOriginal) => {
  const real = await importOriginal<typeof import("./Hero.tsx")>();
  return {
    ...real,
    default: (props: Parameters<typeof real.default>[0]) => {
      drawn.seats += 1;
      return <real.default {...props} />;
    },
  };
});

vi.mock("./handSpring.ts", async (importOriginal) => {
  const real = await importOriginal<typeof import("./handSpring.ts")>();
  return {
    ...real,
    useHandSpring: (...args: Parameters<typeof real.useHandSpring>) => {
      drawn.hands += 1;
      real.useHandSpring(...args);
    },
  };
});

const NOOP = (): void => undefined;

/** One queue step: `type` plays on `id`, with `events` behind it. */
function step(id: string, type: GameEventType, events: GameEvent[] = []): { animating: AnimatingMap; animated: readonly AnimationFrames[] } {
  const animating: AnimatingMap = new Map([[id, type]]);
  return { animating, animated: [{ frames: animating, events }] };
}

const REST: { animating: AnimatingMap; animated: readonly AnimationFrames[] } = { animating: new Map(), animated: [] };

function reset(): void {
  drawn.zones = 0;
  drawn.seats = 0;
  drawn.hands = 0;
}

function idsIn(container: HTMLElement): string[] {
  return [...new Set([...container.querySelectorAll("[data-testid]")].map((element) => element.getAttribute("data-testid") ?? ""))];
}

/** `[testid, value]` of every element wearing `attribute`. */
function worn(container: HTMLElement, attribute: string): string[] {
  return [...container.querySelectorAll(`[data-testid][${attribute}]`)]
    .map((element) => `${element.getAttribute("data-testid") ?? ""}=${element.getAttribute(attribute) ?? ""}`)
    .sort();
}

function unitOf(view: PlayerView): string {
  const unit = view.opponent.units.find((each) => each !== null);
  if (unit === null || unit === undefined) throw new Error("the fixture's opponent holds a unit");
  return unit.instanceId;
}

afterEach(() => {
  cleanup();
  resetLocaleForTests();
});

describe("#8852 a queue step draws only the region it plays on", () => {
  it("a unit's step draws its zone, a hero's its seat, a hand card's its hand, and a step elsewhere none of them", () => {
    const view = fullBoardView();
    const board = (at: typeof REST): ReturnType<typeof withCatalog> => withCatalog(<Board view={view} highlight={NO_HIGHLIGHT} onClick={NOOP} {...at} />);
    const { rerender } = render(board(REST));
    const hand = view.you.hand;
    const held = Array.isArray(hand) ? hand[0]?.instanceId : undefined;
    if (held === undefined) throw new Error("the fixture's own hand has a card");
    const cases: [string, GameEventType, typeof drawn][] = [
      [testid.card(unitOf(view)), "damage", { zones: 1, seats: 0, hands: 0 }],
      [testid.hero("you"), "damage", { zones: 0, seats: 2, hands: 0 }],
      [testid.handCard(held), "drawn" as GameEventType, { zones: 0, seats: 0, hands: 1 }],
      [testid.endTurn, "turnEnded", { zones: 0, seats: 0, hands: 0 }],
    ];
    for (const [id, type, want] of cases) {
      reset();
      rerender(board(step(id, type)));
      expect(drawn, `${type} on ${id}`).toEqual(want);
      reset();
      rerender(board(REST));
      expect(drawn, `the end of ${type} on ${id}`).toEqual(want);
    }
  });

  it("a highlight that lights one card draws one zone, and one that lights End turn draws none", () => {
    const view = fullBoardView();
    const board = (highlight: Highlight): ReturnType<typeof withCatalog> => withCatalog(<Board view={view} highlight={highlight} onClick={NOOP} />);
    const lit = (id: string): Highlight => ({ legal: new Set([id]), selected: new Set(), glow: new Set([id]) });
    const { rerender } = render(board(NO_HIGHLIGHT));
    reset();
    rerender(board(lit(testid.card(unitOf(view)))));
    expect(drawn).toEqual({ zones: 1, seats: 0, hands: 0 });
    rerender(board(NO_HIGHLIGHT));
    reset();
    rerender(board(lit(testid.endTurn)));
    expect(drawn).toEqual({ zones: 0, seats: 0, hands: 0 });
  });
});

describe("#8852 no region keeps a look a step or a highlight changed", () => {
  it("every element the board animates does so when its step comes alone", () => {
    const view = fullBoardView();
    const board = (at: typeof REST): ReturnType<typeof withCatalog> => withCatalog(<Board view={view} onClick={NOOP} {...at} />);
    const { container, rerender } = render(board(REST));
    const ids = idsIn(container);
    for (const type of ["attackCancelled", "countered"] as const) {
      const all: AnimatingMap = new Map(ids.map((id) => [id, type]));
      const fresh = render(board({ animating: all, animated: [] }));
      const animated = worn(fresh.container, "data-animating");
      const tags = idsIn(fresh.container).filter((id) => id.startsWith("event-tag-")).sort();
      fresh.unmount();
      expect(animated.length).toBeGreaterThan(view.you.units.length);
      const alone: string[] = [];
      const tagged: string[] = [];
      for (const id of ids) {
        rerender(board({ animating: new Map([[id, type]]), animated: [] }));
        alone.push(...worn(container, "data-animating"));
        tagged.push(...idsIn(container).filter((each) => each.startsWith("event-tag-")));
      }
      // The match menu plays for the controls it holds, so it answers more than one step.
      expect([...new Set(alone)].sort()).toEqual(animated);
      expect([...new Set(tagged)].sort()).toEqual(tags);
    }
  });

  it("every element the board lights does so when it is lit alone", () => {
    const view = fullBoardView();
    const board = (highlight: Highlight): ReturnType<typeof withCatalog> => withCatalog(<Board view={view} highlight={highlight} onClick={NOOP} />);
    const { container, rerender } = render(board(NO_HIGHLIGHT));
    const ids = idsIn(container);
    const ATTRIBUTES = ["data-legal", "data-glow", "data-selected"] as const;
    const lighting = (lit: readonly string[]): Highlight => ({ legal: new Set(lit), glow: new Set(lit), selected: new Set(lit) });
    const lights = (on: HTMLElement): string[] =>
      ATTRIBUTES.flatMap((attribute) => worn(on, attribute).filter((each) => !each.endsWith("=false")).map((each) => `${attribute} ${each}`));
    const fresh = render(board(lighting(ids)));
    const all = lights(fresh.container);
    fresh.unmount();
    for (const attribute of ATTRIBUTES) {
      expect(all.filter((each) => each.startsWith(attribute)).length, attribute).toBeGreaterThan(view.you.units.length);
    }
    const alone = new Set<string>();
    for (const id of ids) {
      rerender(board(lighting([id])));
      for (const each of lights(container)) alone.add(each);
    }
    expect([...alone].sort()).toEqual([...new Set(all)].sort());
  });

  it("the number of a hit pops on the unit and the hero it lands on, and goes with its step", () => {
    const view = fullBoardView();
    const board = (at: typeof REST): ReturnType<typeof withCatalog> => withCatalog(<Board view={view} onClick={NOOP} {...at} />);
    const { container, rerender } = render(board(REST));
    for (const [id, targetId] of [
      [testid.card(unitOf(view)), unitOf(view)],
      [testid.hero("opponent"), `hero-${view.opponent.player}`],
    ] as const) {
      rerender(board(step(id, "damage", [{ type: "damage", targetId, amount: 7 } as GameEvent])));
      expect(container.querySelector(`[data-testid="${id}"] .damage-pop`)?.textContent, id).toContain("7");
      rerender(board(REST));
      expect(container.querySelector(".damage-pop"), id).toBeNull();
    }
  });

  it("a language change draws the seats' and the hands' words again, with every prop as it was (R711000)", async () => {
    const view = fullBoardView();
    const element = withCatalog(<Board view={view} onClick={NOOP} />);
    const { container } = render(element);
    const words = (): string => [...container.querySelectorAll(".pile-label")].map((label) => label.textContent).join("|");
    const english = words();
    await act(async () => {
      await setLocale("zh-CN");
    });
    expect(words()).not.toBe(english);
    expect(words()).not.toContain("Deck");
    expect(words()).not.toContain("Hand");
  });
});
