// R711000: the dungeon deck builder's counts print in the reader's digits. R2617000: a picked card is read on a held
// touch.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { LONG_PRESS_MS } from "../../cards/inspect/constants.ts";
import { INSPECT_HOVER } from "../../cards/inspect/testids.ts";
import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import { dungeonTestid } from "../testids.ts";
import { DeckBuilder } from "./DeckBuilder.tsx";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("R711000 the deck builder's counts", () => {
  it("R711000 the chosen count and the slot meter print in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      render(
        <DeckBuilder
          offered={[]}
          picked={["traininggrounds-001", "traininggrounds-002", "traininggrounds-003"]}
          onToggle={() => undefined}
          slots={[2, 0, 0, 0, 0, 0]}
          filled={[1, 0, 0, 0, 0, 0]}
          starterSize={10}
        />,
      );
      expect(screen.getByTestId(dungeonTestid.chosenCount)).toHaveTextContent(
        `Cards: ${arabicDigits(3)} of ${arabicDigits(10)}`,
      );
      expect(screen.getByTestId(dungeonTestid.slotsMeter)).toHaveTextContent(
        `Common ${arabicDigits(1)} of ${arabicDigits(2)}`,
      );
    } finally {
      restore();
    }
  });
});

describe("R2617000 a picked card is read on a held touch", () => {
  it("R2617000 a touch held on a picked card shows its preview and keeps it in the deck", () => {
    vi.useFakeTimers();
    const onToggle = vi.fn((_id: string): void => {});
    render(
      <DeckBuilder
        offered={[
          { id: "core-001", name: "Big D-fender", rarity: "Common", set: "Core", cardType: "Unit", tags: [], immutable: false, immutableRadiant: false },
        ]}
        picked={["core-001"]}
        onToggle={onToggle}
        slots={[2, 0, 0, 0, 0, 0]}
        filled={[1, 0, 0, 0, 0, 0]}
        starterSize={10}
      />,
    );
    // The browser beside the deck draws the same card under the same id, so this takes the deck's own.
    const card = screen.getByTestId(dungeonTestid.deck).querySelector("button");
    if (card === null) throw new Error("no picked card");
    const touch = { pointerType: "touch", pointerId: 1, button: 0, clientX: 100, clientY: 100 };
    fireEvent.pointerDown(card, touch);
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS);
    });
    expect(screen.getByTestId(INSPECT_HOVER)).toBeInTheDocument();
    fireEvent.pointerUp(card, touch);
    fireEvent.click(card);
    expect(screen.queryByTestId(INSPECT_HOVER)).not.toBeInTheDocument();
    expect(onToggle).not.toHaveBeenCalled();
    fireEvent.click(card);
    expect(onToggle).toHaveBeenCalledExactlyOnceWith("core-001");
  });
});
