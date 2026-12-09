// Pointer, key and almanac reads the component tests share.

import { act, fireEvent, screen, within } from "@testing-library/react";
import { vi } from "vitest";

import { HOVER_DELAY_MS } from "../cards/inspect/constants.ts";
import { INSPECT_HOVER } from "../cards/inspect/testids.ts";
import { CARD_POOL, DB_FILTERS } from "../game/deckbuilder/testids.ts";

export function hover(element: HTMLElement): HTMLElement {
  fireEvent.pointerEnter(element, { pointerType: "mouse" });
  act(() => {
    vi.advanceTimersByTime(HOVER_DELAY_MS * 2);
  });
  return screen.getByTestId(INSPECT_HOVER);
}

export function press(key: string, options: { shiftKey?: boolean } = {}): void {
  fireEvent.keyDown(document.activeElement ?? document.body, { key, ...options });
}

export function chips(group: string): string[] {
  return within(within(screen.getByTestId(DB_FILTERS)).getByRole("group", { name: group }))
    .getAllByRole("button")
    .map((chip) => chip.textContent ?? "");
}

export function shownIds(): string[] {
  return [...screen.getByTestId(CARD_POOL).querySelectorAll<HTMLElement>(".db-card")].map((card) => card.dataset.card ?? "");
}
