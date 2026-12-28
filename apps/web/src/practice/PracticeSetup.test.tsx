// R711000: the practice setup's counts print in the reader's digits. R7326001: its Start game stands in the screen's dock.
// R9143000: it keeps a saved deck by its id.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { AI_DIFFICULTY, DECK_SIZE, DIFFICULTIES } from "@jackioh/engine/config";

import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import type { PracticeSavedDeck } from "./decks.ts";
import { PracticeSetup, type SavedDecks } from "./PracticeSetup.tsx";
import { practiceTestid } from "./testids.ts";
import { expectOneLanguage } from "../test/oneLanguage.ts";

afterEach(() => {
  cleanup();
});

describe("R711000 the practice setup's counts", () => {
  it("R711000 the tier card counts print in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const difficulty = DIFFICULTIES[0];
      if (difficulty === undefined) throw new Error("no practice difficulty");
      render(
        <PracticeSetup
          saved={{ kind: "none" }}
          initial={{ difficulty, deck: "random" }}
          defs={null}
          defsFailed
          onStart={() => undefined}
        />,
      );
      const sizes = new Set(DIFFICULTIES.map((d) => AI_DIFFICULTY[d].deckSize));
      expect(sizes.size).toBeGreaterThan(0);
      for (const size of sizes) {
        expect(screen.getAllByText(`${arabicDigits(size)} cards`).length).toBeGreaterThan(0);
      }
    } finally {
      restore();
    }
  });

  it("R711000 the random deck's line names the engine's DECK_SIZE", () => {
    const restore = writeArabicDigits();
    try {
      const difficulty = DIFFICULTIES[0];
      if (difficulty === undefined) throw new Error("no practice difficulty");
      render(
        <PracticeSetup
          saved={{ kind: "none" }}
          initial={{ difficulty, deck: "random" }}
          defs={null}
          defsFailed
          onStart={() => undefined}
        />,
      );
      // In the reader's digits: a restated "25-card" would print Latin digits here and fail.
      expect(screen.getByTestId(practiceTestid.deckPreview)).toHaveTextContent(
        `A fresh ${arabicDigits(DECK_SIZE)}-card deck every game`,
      );
    } finally {
      restore();
    }
  });
});

describe("R7326001 Start game's dock", () => {
  it("R7326001 with no dock Start game ends the form; given the screen's dock it stands there and still submits the form", () => {
    const difficulty = DIFFICULTIES[0];
    if (difficulty === undefined) throw new Error("no practice difficulty");
    const setup = (dock: HTMLElement | null, onStart: () => void): ReturnType<typeof render> =>
      render(
        <PracticeSetup
          saved={{ kind: "none" }}
          initial={{ difficulty, deck: "random" }}
          defs={null}
          defsFailed
          onStart={onStart}
          dock={dock}
        />,
      );

    setup(null, () => undefined);
    expect(screen.getByTestId(practiceTestid.setup)).toContainElement(screen.getByTestId(practiceTestid.start));
    cleanup();

    const dock = document.createElement("div");
    document.body.append(dock);
    const onStart = vi.fn();
    setup(dock, onStart);
    const start = screen.getByTestId(practiceTestid.start) as HTMLButtonElement;
    expect(dock).toContainElement(start);
    expect(screen.getByTestId(practiceTestid.setup)).not.toContainElement(start);
    expect(start.type).toBe("submit");
    expect(start.form).toBe(screen.getByTestId(practiceTestid.setup));
    fireEvent.submit(screen.getByTestId(practiceTestid.setup));
    expect(onStart).toHaveBeenCalledWith(expect.objectContaining({ difficulty, deck: { kind: "random" } }));
    dock.remove();
  });
});

describe("R9143000 the setup keeps a saved deck by its id", () => {
  const difficulty = DIFFICULTIES[0] ?? "easy";
  const cards = Array.from({ length: DECK_SIZE }, (_, i) => `core-${String(i + 1).padStart(3, "0")}`);
  const older: PracticeSavedDeck = { id: "older", name: "Older", cards };
  const kept: PracticeSavedDeck = { id: "kept", name: "Kept", cards };
  const ready = (...decks: PracticeSavedDeck[]): SavedDecks => ({ kind: "ready", decks });
  const setup = (saved: SavedDecks, onStart: () => void = () => undefined): ReactElement => (
    <PracticeSetup
      saved={saved}
      initial={{ difficulty, deck: "random", deckId: kept.id }}
      defs={null}
      defsFailed
      onStart={onStart}
    />
  );
  const select = (): HTMLSelectElement => screen.getByTestId(practiceTestid.deck) as HTMLSelectElement;
  const pick = (value: string): void => {
    fireEvent.change(select(), { target: { value } });
  };

  it("R9143000 a deck picked before the list loads is kept when it arrives", () => {
    for (const picks of [["preset:humans"], ["preset:humans", "random"]]) {
      const view = render(setup({ kind: "checking" }));
      for (const value of picks) pick(value);
      view.rerender(setup(ready(older, kept)));
      expect(select().value).toBe(picks.at(-1));
      cleanup();
    }
    // With nothing picked, the list's arrival selects the remembered deck.
    const view = render(setup({ kind: "checking" }));
    expect(select().value).toBe("random");
    view.rerender(setup(ready(older, kept)));
    expect(select().value).toBe("saved:2");
  });

  it("R9143000 a deck picked from the list stays picked when the list is read again without an older deck", () => {
    const view = render(setup(ready(older, kept, { ...kept, id: "newer", name: "Newer" })));
    pick("saved:3");
    view.rerender(setup(ready(kept, { ...kept, id: "newer", name: "Newer" })));
    expect(select().value).toBe("saved:2");
    expect(select().options[select().selectedIndex]?.textContent).toBe("Newer");
  });

  it("R9143000 today's deal remembers the picked saved deck by its id", () => {
    const onStart = vi.fn();
    render(setup(ready(older, kept), onStart));
    pick("saved:1");
    fireEvent.click(screen.getByTestId(practiceTestid.dailyDeal));
    expect(onStart).toHaveBeenCalledWith(expect.objectContaining({ dailyDeal: true, deckId: older.id }));
  });
});

describe("R9596000 the deck hint and its link", () => {
  const difficulty = DIFFICULTIES[0]!;
  const refused = (id: string): PracticeSavedDeck => ({ id, name: `Deck ${id}`, cards: Array.from({ length: DECK_SIZE }, () => "core-001") });
  const cases: [string, SavedDecks, Record<string, string>][] = [
    ["a guest", { kind: "anonymous" }, { "{signIn} and save a deck to play one of your own decks here.": "{signIn} y guarda un mazo para jugar con él.", "Sign in": "Iniciar sesión" }],
    ["no deck", { kind: "none" }, { "Save a deck in {decks} to play one of your own decks here.": "Guarda un mazo en {decks} para jugar con él.", Decks: "Mazos" }],
    ["one refused deck", { kind: "ready", decks: [refused("a")] }, { "Fix it in {decks} to play it here.": "Arréglalo en {decks} para usarlo.", Decks: "Mazos" }],
    ["two refused decks", { kind: "ready", decks: [refused("a"), refused("b")] }, { "Fix them in {decks} to play them here.": "Arréglalos en {decks} para usarlos.", Decks: "Mazos" }],
  ];
  it.each(cases)("R9596000 for %s the hint reads in one language", (_name, saved, words) => {
    expectOneLanguage(words, () => {
      cleanup();
      render(<PracticeSetup saved={saved} initial={{ difficulty, deck: "random" }} defs={null} defsFailed onStart={() => undefined} />);
      return screen.getByTestId(practiceTestid.deckHint).textContent;
    });
  });
});
