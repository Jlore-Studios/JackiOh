// The Duos card bar's place on the board (#7049): centered on its card, kept inside the container.

import { useState } from "react";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { testid } from "../game/contract.ts";
import { baseView, card, emptySide } from "../test/fixtures.ts";
import { CardActions } from "./CardActions.tsx";
import { duosTestid } from "./testids.ts";

const CONTAINER_LEFT = 50;
const CONTAINER_WIDTH = 390;
const BAR_WIDTH = 160;
/** Hand cards by their left edge inside the container, 100px wide. */
const CARD_LEFT: Record<string, number> = { h1: 0, h2: 145, h3: 290 };

const view = baseView({
  you: emptySide("p1", {
    hand: ["h1", "h2", "h3"].map((instanceId) => card({ instanceId, defId: "core-005", cost: 1 })),
  }),
});

function Host() {
  const [container, setContainer] = useState<HTMLDivElement | null>(null);
  return (
    <div ref={setContainer} data-testid="duos-test-board">
      {Object.keys(CARD_LEFT).map((id) => (
        <div key={id} data-testid={testid.handCard(id)} />
      ))}
      <CardActions
        container={container}
        view={view}
        duel={0}
        enabled={true}
        pass={{ legal: new Set(["h1", "h2", "h3"]), cost: 1, left: 1 }}
        onPass={vi.fn()}
        onPing={vi.fn()}
        markers={[]}
      />
    </div>
  );
}

/** The layout: the container at CONTAINER_LEFT on the page, its cards inside it, the bar BAR_WIDTH wide. */
function stubLayout(): void {
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    const id = this.getAttribute("data-testid") ?? "";
    const owner = Object.keys(CARD_LEFT).find((key) => id === testid.handCard(key));
    const [left, width] =
      id === "duos-test-board" ? [CONTAINER_LEFT, CONTAINER_WIDTH]
        : owner !== undefined ? [CONTAINER_LEFT + (CARD_LEFT[owner] ?? 0), 100]
          : id === duosTestid.cardActions ? [0, BAR_WIDTH] : [0, 0];
    return { left, right: left + width, width, top: 0, bottom: 0, height: 0, x: left, y: 0, toJSON: () => ({}) } as DOMRect;
  });
}

function pointAt(instanceId: string): void {
  fireEvent.pointerOver(screen.getByTestId(testid.handCard(instanceId)), { pointerType: "mouse" });
  act(() => {
    vi.advanceTimersByTime(0);
  });
}

function barCenter(): number {
  return Number.parseFloat(screen.getByTestId(duosTestid.cardActions).style.left);
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("#7049 the Duos card bar stays inside its board container", () => {
  it("#7049 on an edge card the bar with pass and ping lies inside the container", () => {
    stubLayout();
    render(<Host />);
    pointAt("h1");
    expect(screen.getByTestId(duosTestid.pass)).toBeTruthy();
    expect(barCenter() - BAR_WIDTH / 2).toBe(0);
    pointAt("h3");
    expect(barCenter() + BAR_WIDTH / 2).toBe(CONTAINER_WIDTH);
  });

  it("#7049 on a middle card the bar is still centered on the card", () => {
    stubLayout();
    render(<Host />);
    pointAt("h2");
    expect(barCenter()).toBe(195);
  });
});
