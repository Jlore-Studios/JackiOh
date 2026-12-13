// R711000: the dungeon run's shared faces print their counts in the reader's digits.

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import type { RunContent } from "@jackioh/run";

import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import { CurseChoice, PassiveChoice, RunCardFace } from "./RunDisplay.tsx";

const CONTENT: RunContent = {
  pool: [],
  starterAccess: [],
  enemies: [],
  passives: [
    {
      id: "test-relic",
      name: "Test Relic",
      kind: "economic",
      text: "Test words.",
      tier: "bronze",
      effect: null,
      starter: true,
      unobtainable: false,
      god: null,
    },
  ],
  events: [],
  curses: [{ id: "test-curse", name: "Test Curse", text: "Test words.", points: 3 }],
};

afterEach(() => {
  cleanup();
});

describe("R711000 the run faces' counts", () => {
  it("R711000 buffs, levels and points print in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const { unmount } = render(<RunCardFace id="missing-id" radiant={false} buffs={12} content={CONTENT} />);
      expect(screen.getByText(`Buffs: ${arabicDigits(12)}`)).toBeInTheDocument();
      unmount();

      render(<PassiveChoice id="test-relic" level={3} content={CONTENT} />);
      expect(screen.getByText(`Level ${arabicDigits(3)}`)).toBeInTheDocument();
      cleanup();

      render(<CurseChoice id="test-curse" content={CONTENT} />);
      expect(screen.getByText(`Points: ${arabicDigits(3)}`)).toBeInTheDocument();
    } finally {
      restore();
    }
  });
});
