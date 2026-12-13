// #7027: either seat's Heroic Power opens its rules (the inspect trigger a card has), the first power and each
// extra one (R43), used or not (R1639000). Tapping your live power still activates; holding it opens the rules and
// sends nothing; a power that cannot fire, the enemy's, and a replay's open them on a tap.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ClickTarget } from "./contract.ts";
import type { HeroPowerView, PlayerView } from "@jackioh/shared";

import { closeInspect } from "../cards/inspect/index.ts";
import { CLICK_SUPPRESS_MS, LONG_PRESS_MS } from "../cards/inspect/constants.ts";
import { INSPECT_PRINTED, INSPECT_SHEET } from "../cards/inspect/testids.ts";
import { withCatalog } from "../test/board.tsx";
import { baseView, emptySide, faceUpBackrow, heroPower } from "../test/fixtures.ts";
import Hero from "./Hero.tsx";

// Expedition Map (`recruit`) and Life Tap (`draw`): the titles §8 core-098 prints for them.
const FIRST: HeroPowerView = { ...heroPower, name: "recruit", title: "Expedition Map" };
const SECOND: HeroPowerView = { ...heroPower, instanceId: "power-2", name: "draw", title: "Life Tap", x: 1 };

function views(first: HeroPowerView, powers: HeroPowerView[]): { you: PlayerView; opponent: PlayerView } {
  const hero = { health: 30, armor: 0, power: first, powers };
  return {
    you: baseView({ you: emptySide("p1", { hero }) }),
    opponent: baseView({ opponent: emptySide("p2", { hand: { count: 4 }, hero }) }),
  };
}

function highlighted(testIds: string[]) {
  return { legal: new Set(testIds), selected: new Set<string>() };
}

const touch = { pointerType: "touch", pointerId: 1, isPrimary: true, button: 0, clientX: 10, clientY: 10 };

/**
 * The sheet's words for the power as it stands in play (R752), which prints only the rolled power. Its "Printed" part
 * lists all 14 (§10.10), so it is cut off: a check on the whole sheet could not tell one power's rules from another's.
 */
function sheetText(): string {
  const sheet = screen.getByTestId(INSPECT_SHEET);
  const printed = within(sheet).queryByTestId(INSPECT_PRINTED)?.textContent ?? "";
  return (sheet.textContent ?? "").replace(printed, "");
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  act(() => {
    closeInspect();
  });
  cleanup();
  vi.clearAllTimers();
  vi.useRealTimers();
});

describe("#7027 a Heroic Power's rules", () => {
  it("#7027 touching the enemy power opens its rules sheet, first power and extra, used and unused", () => {
    const { opponent } = views(FIRST, [FIRST, { ...SECOND, usedThisTurn: true }]);
    const { container } = render(withCatalog(<Hero view={opponent} side="opponent" />));
    const tags = container.querySelectorAll<HTMLElement>(".power-tag");
    expect(tags).toHaveLength(2);

    fireEvent.click(tags[0]!);
    expect(screen.getByTestId(INSPECT_SHEET)).toBeInTheDocument();
    expect(sheetText()).toContain("Expedition Map");
    expect(sheetText()).not.toContain("Life Tap");
    act(() => {
      closeInspect();
    });
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();

    // The extra, a used one: its own rules, not the first's, and the chip's text is unchanged.
    fireEvent.click(tags[1]!);
    expect(sheetText()).toContain("Life Tap");
    expect(sheetText()).not.toContain("Expedition Map");
    expect(tags[1]).toHaveTextContent(/^Used Life Tap1$/);
  });

  it("#7027 touching your power that cannot fire opens the sheet and sends nothing", () => {
    const onClick = vi.fn<(target: ClickTarget) => void>();
    const { you } = views(FIRST, [FIRST, SECOND]);
    render(withCatalog(<Hero view={you} side="you" onClick={onClick} highlight={highlighted([])} />));
    const button = screen.getByTestId("power");
    expect(button).toBeDisabled();
    expect(button).toHaveAttribute("aria-disabled", "true");

    // A disabled button takes no pointer event in a browser (board.css), so the touch lands on its wrapper.
    fireEvent.click(button.parentElement!);
    expect(sheetText()).toContain("Expedition Map");
    expect(onClick).not.toHaveBeenCalled();
  });

  it("#7027 holding your live power opens the sheet and does not activate; the click after the lift is swallowed", () => {
    const onClick = vi.fn<(target: ClickTarget) => void>();
    const { you } = views(FIRST, [FIRST]);
    render(withCatalog(<Hero view={you} side="you" onClick={onClick} highlight={highlighted(["power"])} />));
    const button = screen.getByTestId("power");
    expect(button).toBeEnabled();

    fireEvent.pointerDown(button, touch);
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS);
    });
    expect(sheetText()).toContain("Expedition Map");
    fireEvent.pointerUp(button, touch);
    fireEvent.click(button);
    expect(onClick).not.toHaveBeenCalled();

    // The swallow is spent: a later tap activates.
    act(() => {
      vi.advanceTimersByTime(CLICK_SUPPRESS_MS);
    });
    fireEvent.click(button);
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it("#7027 a mouse hold on your live power opens the sheet without activating as well", () => {
    const onClick = vi.fn<(target: ClickTarget) => void>();
    const { you } = views(FIRST, [FIRST]);
    render(withCatalog(<Hero view={you} side="you" onClick={onClick} highlight={highlighted(["power"])} />));
    const button = screen.getByTestId("power");
    const mouse = { ...touch, pointerType: "mouse" };
    fireEvent.pointerDown(button, mouse);
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS);
    });
    expect(sheetText()).toContain("Expedition Map");
    fireEvent.pointerUp(button, mouse);
    fireEvent.click(button);
    expect(onClick).not.toHaveBeenCalled();
  });

  it("#7027 tapping your live power still activates, and opens no sheet", () => {
    const onClick = vi.fn<(target: ClickTarget) => void>();
    const { you } = views(FIRST, [FIRST]);
    render(withCatalog(<Hero view={you} side="you" onClick={onClick} highlight={highlighted(["power"])} />));
    const button = screen.getByTestId("power");

    fireEvent.pointerDown(button, touch);
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS - 1);
    });
    fireEvent.pointerUp(button, touch);
    fireEvent.click(button);
    expect(onClick).toHaveBeenCalledTimes(1);
    expect(onClick).toHaveBeenCalledWith({ on: "activate", instanceId: "power-1" });
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
  });

  it("#7027 your extra power (R43) opens its own rules, not the first's", () => {
    const onClick = vi.fn<(target: ClickTarget) => void>();
    const { you } = views(FIRST, [FIRST, SECOND]);
    render(withCatalog(<Hero view={you} side="you" onClick={onClick} highlight={highlighted(["power"])} />));
    const extra = screen.getByTestId("power-power-2");
    expect(extra).toBeDisabled();
    fireEvent.click(extra.parentElement!);
    expect(sheetText()).toContain("Life Tap");
    expect(sheetText()).not.toContain("Expedition Map");
    expect(onClick).not.toHaveBeenCalled();
  });

  it("#7027 a hero with no onClick (a replay's) opens the sheet and sends nothing", () => {
    const { you } = views(FIRST, [FIRST]);
    render(withCatalog(<Hero view={you} side="you" />));
    const button = screen.getByTestId("power");
    expect(button).toBeDisabled();
    fireEvent.click(button.parentElement!);
    expect(sheetText()).toContain("Expedition Map");
  });

  it("#7027 a Radiant power opens its Radiant words, from the view's own radiant flag, even when its title is its base's", () => {
    // Life Tap's title is the same Radiant or not; the backrow card the power is says which (view_for).
    const tap: HeroPowerView = { ...SECOND, instanceId: "power-tap" };
    const open = (radiant: boolean): string => {
      const hero = { health: 30, armor: 0, power: tap, powers: [tap] };
      const card = faceUpBackrow("p1", { instanceId: tap.instanceId, defId: tap.defId, radiant, power: tap.name });
      const you = baseView({ you: emptySide("p1", { hero, backrow: [card, null, null, null, null] }) });
      const { unmount } = render(withCatalog(<Hero view={you} side="you" />));
      fireEvent.click(screen.getByTestId("power").parentElement!);
      const text = sheetText();
      act(() => {
        closeInspect();
      });
      unmount();
      return text;
    };
    expect(open(false)).not.toContain("from each player's deck");
    expect(open(true)).toContain("from each player's deck");
  });

  it("#7027 a power's hover preview promises no key that does not open it (R2126000)", () => {
    const { you } = views(FIRST, [FIRST]);
    render(withCatalog(<Hero view={you} side="you" />));
    fireEvent.pointerEnter(screen.getByTestId("power").parentElement!, { pointerType: "mouse", pointerId: 2 });
    act(() => {
      vi.advanceTimersByTime(2000);
    });
    expect(document.body.textContent).not.toMatch(/press I|to inspect/i);
  });
  it("#7027 a tap on a power of a legal hero is the hero's target (R1449), the enemy's tag and your own cannot-fire power alike", () => {
    const opp = views(FIRST, [FIRST, SECOND]).opponent;
    const onOpp = vi.fn<(target: ClickTarget) => void>();
    const { container, unmount } = render(
      withCatalog(<Hero view={opp} side="opponent" onClick={onOpp} highlight={highlighted(["hero-opponent"])} />),
    );
    for (const tag of container.querySelectorAll<HTMLElement>(".power-tag")) fireEvent.click(tag);
    expect(onOpp.mock.calls).toEqual([[{ on: "hero", side: "opponent" }], [{ on: "hero", side: "opponent" }]]);
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
    unmount();

    const { you } = views(FIRST, [FIRST]);
    const onYou = vi.fn<(target: ClickTarget) => void>();
    render(withCatalog(<Hero view={you} side="you" onClick={onYou} highlight={highlighted(["hero-you"])} />));
    fireEvent.click(screen.getByTestId("power").parentElement!);
    expect(onYou).toHaveBeenCalledExactlyOnceWith({ on: "hero", side: "you" });
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
  });

  it("#7027 a hold on the power of a legal hero opens nothing (R1449)", () => {
    const opp = views(FIRST, [FIRST]).opponent;
    const { container } = render(
      withCatalog(<Hero view={opp} side="opponent" onClick={() => undefined} highlight={highlighted(["hero-opponent"])} />),
    );
    const tag = container.querySelector<HTMLElement>(".power-tag")!;
    fireEvent.pointerDown(tag, touch);
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS);
    });
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
  });
});
