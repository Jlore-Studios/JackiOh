// The Play hub's Online cards, for the tests that queue from it.

import { fireEvent, screen } from "@testing-library/react";

import type { QueueMode } from "../net/api.ts";
import { playModeTestid } from "../routes/play.tsx";

/** R3729000, R9987000: opens `mode`'s panel from its card, whose first press picks it and whose next one opens it. */
export function openMode(mode: QueueMode): void {
  const card = screen.getByTestId(playModeTestid(mode));
  if (card.getAttribute("aria-current") !== "true") fireEvent.click(card);
  fireEvent.click(card);
}
