// The practice deck preview (#2115, R2115000): a skeleton of rows while the worker's catalog loads, and a
// plain sentence when it could not be read.

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { registeredCatalog } from "@jackioh/engine";

import { inLanguage } from "../i18n/i18n.ts";
import { skeletonTestid } from "../skeleton/Skeleton.tsx";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { DeckPreview } from "./DeckPreview.tsx";
import { practiceTestid } from "./testids.ts";

afterEach(() => {
  cleanup();
});

describe("#2115 the deck preview's card list", () => {
  it("#2115 the card list waits behind rows, then lists the deck", () => {
    const defs = registeredCatalog();
    const id = Object.keys(defs)[0];
    expect(id).toBeDefined();
    if (id === undefined) return;

    const { rerender } = render(<DeckPreview title="Test" identity="Test" cards={[id]} defs={null} defsFailed={false} />);
    expectSkeleton(screen.getByText("Loading the card list…"), "rows");
    expect(screen.queryByTestId(practiceTestid.deckCard(id))).toBeNull();

    rerender(<DeckPreview title="Test" identity="Test" cards={[id]} defs={defs} defsFailed={false} />);
    expect(screen.getByTestId(practiceTestid.deckCard(id))).toBeInTheDocument();
    expect(screen.queryByText("Loading the card list…")).toBeNull();
    expect(screen.queryByTestId(skeletonTestid.root)).toBeNull();
  });

  it("R711000 the title and the curve print their counts in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const defs = registeredCatalog();
      const ids = Object.keys(defs).slice(0, 12);
      expect(ids).toHaveLength(12);
      render(<DeckPreview title="Test" identity="Test" cards={ids} defs={defs} defsFailed={false} />);
      expect(screen.getByRole("list").getAttribute("aria-label")).toBe(`Test: ${arabicDigits(12)} cards`);
      // The bars carry the raw counts in data-count; the curve's sentence reads the same counts in the reader's digits.
      const curve = screen.getByTestId(practiceTestid.deckCurve);
      const bars = [...curve.querySelectorAll(".deck-preview__bar")];
      expect(bars.length).toBeGreaterThan(0);
      for (const bar of bars) {
        const count = Number(bar.getAttribute("data-count") ?? "0");
        // #7124: the cost reads in the reader's digits too; "X" is a letter and stays one, "5+" keeps its plus.
        const cost = (bar.getAttribute("data-cost") ?? "").replace(/\d+/, (digits) => arabicDigits(Number(digits)));
        if (count > 0) expect(curve.getAttribute("aria-label")).toContain(`${arabicDigits(count)} at ${cost}`);
      }
    } finally {
      restore();
    }
  });

  it("R9596000 cards of one cost stand in the reader's alphabet, where Spanish has ñ after n", () => {
    const [first, second] = Object.values(registeredCatalog());
    if (first === undefined || second === undefined) throw new Error("no cards");
    const defs = { a: { ...first, id: "a", name: "Ñandú", cost: 1 }, b: { ...second, id: "b", name: "Nube", cost: 1 } };
    const listed = (): (string | null)[] => {
      render(<DeckPreview title="Test" identity="Test" cards={["a", "b"]} defs={defs} defsFailed={false} />);
      const names = [...document.querySelectorAll(".deck-preview__name")].map((name) => name.textContent);
      cleanup();
      return names;
    };
    expect(listed()).toEqual(["Ñandú", "Nube"]);
    expect(inLanguage("es", {}, listed)).toEqual(["Nube", "Ñandú"]);
  });

  it("#2115 a failed card list stays a sentence", () => {
    render(<DeckPreview title="Test" identity="Test" cards={["core-001"]} defs={null} defsFailed onRetry={() => undefined} />);
    expect(screen.getByText("The card list didn't load; the deck still plays.")).toBeInTheDocument();
    expect(screen.getByTestId(practiceTestid.defsRetry)).toBeInTheDocument();
    expect(screen.queryByTestId(skeletonTestid.root)).toBeNull();
    expect(screen.queryByText("Loading the card list…")).toBeNull();
  });
});
