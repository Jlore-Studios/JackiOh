import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import { DECK_SIZE } from "@jackioh/engine/config";

import { CHINESE } from "../../cards/chinese.ts";
import { resetLocaleForTests, setLocale } from "../../i18n/i18n.ts";
import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import { PRACTICE_PRESETS, savedDeckRefusal } from "../../practice/decks.ts";
import type { SavedDecks } from "../../practice/PracticeSetup.tsx";
import { assaultTestid } from "../testids.ts";
import { DAY, bindingFixtures } from "../test/fixtures.ts";
import { DeckPicker, dayDeckChoice, type AssaultDeckChoice } from "./DeckPicker.tsx";

vi.mock("../../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  ...(await import("../test/fixtures.ts")).bindingFixtures,
}));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  bindingFixtures.assaultDayDeck.mockClear();
  resetLocaleForTests();
});

it("a refused saved deck is disabled with its reason, and the chosen deck shows its cards and curve", () => {
  const refused = Array.from({ length: DECK_SIZE }, () => "core-001");
  const refusedDeck = { name: "Needs work", cards: refused };
  const saved: SavedDecks = { kind: "ready", decks: [refusedDeck] };
  const onChange = vi.fn();
  const choice = dayDeckChoice(DAY.date);
  render(<DeckPicker date={DAY.date} saved={saved} choice={choice} onChange={onChange} />);

  const option = screen.getByTestId(assaultTestid.option("saved", 0));
  expect(option).toBeDisabled();
  expect(option.closest("label")).toHaveTextContent("Needs work");
  expect(option.closest("label")).toHaveTextContent(savedDeckRefusal(refusedDeck) ?? "missing refusal");
  expect(screen.getByTestId(assaultTestid.curve)).toHaveAttribute("data-testid", assaultTestid.curve);
  expect(screen.getByRole("list", { name: /Today's Assault deck/ })).toHaveTextContent("Big D-fender");
});

it("the three named presets and the day's deck are offered", () => {
  const choice: AssaultDeckChoice = dayDeckChoice(DAY.date);
  const onChange = vi.fn();
  render(<DeckPicker date={DAY.date} saved={{ kind: "anonymous" }} choice={choice} onChange={onChange} />);

  const presets = screen.getByTestId(assaultTestid.deckPreset);
  for (const preset of PRACTICE_PRESETS) expect(within(presets).getByText(preset.name)).toBeInTheDocument();
  expect(screen.getByTestId(assaultTestid.deckDay)).toHaveTextContent("Today's Assault deck");
  expect(screen.getByTestId(assaultTestid.option("day", 0))).toBeChecked();

  fireEvent.click(screen.getByTestId(assaultTestid.option("preset", 0)));
  expect(onChange).toHaveBeenCalledWith(expect.objectContaining({ source: "preset" }));
});

it("R711000 the deck and curve counts print in the reader's digits", () => {
  const restore = writeArabicDigits();
  try {
    const choice: AssaultDeckChoice = { key: "day:2026-11-23", cards: Array.from({ length: 12 }, () => "core-001"), source: "dayDeck" };
    render(<DeckPicker date={DAY.date} saved={{ kind: "none" }} choice={choice} onChange={vi.fn()} />);
    expect(screen.getByRole("list", { name: `Today's Assault deck: ${arabicDigits(12)} cards` })).toBeInTheDocument();
    expect(screen.getByTestId(assaultTestid.curve)).toHaveTextContent(`${arabicDigits(12)}`);
  } finally {
    restore();
  }
});

it("#7890 unavailable saved decks with a retry offer Try again, which re-reads them", () => {
  const retry = vi.fn();
  const choice = dayDeckChoice(DAY.date);
  const onChange = vi.fn();
  const { rerender } = render(
    <DeckPicker date={DAY.date} saved={{ kind: "unavailable", retry }} choice={choice} onChange={onChange} />,
  );

  expect(screen.getByTestId(assaultTestid.deckSaved)).toHaveTextContent(/could not be loaded/);
  const button = screen.getByTestId(assaultTestid.savedRetry);
  expect(button).toHaveTextContent(/^Try again$/);
  fireEvent.click(button);
  expect(retry).toHaveBeenCalledTimes(1);

  const first = PRACTICE_PRESETS[0];
  if (first === undefined) throw new Error("a practice preset is missing");
  rerender(
    <DeckPicker
      date={DAY.date}
      saved={{ kind: "ready", decks: [{ name: "My Deck", cards: [...first.cards] }] }}
      choice={choice}
      onChange={onChange}
    />,
  );
  expect(screen.getByTestId(assaultTestid.option("saved", 0)).closest("label")).toHaveTextContent("My Deck");
  expect(screen.queryByText(/could not be loaded/)).toBeNull();
});

it("#7890 unavailable saved decks without a retry show the message alone", () => {
  render(
    <DeckPicker date={DAY.date} saved={{ kind: "unavailable" }} choice={dayDeckChoice(DAY.date)} onChange={vi.fn()} />,
  );

  expect(screen.getByTestId(assaultTestid.deckSaved)).toHaveTextContent(/could not be loaded/);
  expect(screen.queryByTestId(assaultTestid.savedRetry)).toBeNull();
});

it("#7890 a stated wait holds the saved-decks Try again until it has passed", () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
  try {
    const retry = vi.fn();
    render(
      <DeckPicker
        date={DAY.date}
        saved={{ kind: "unavailable", retry, retryAfterMs: 5_000 }}
        choice={dayDeckChoice(DAY.date)}
        onChange={vi.fn()}
      />,
    );

    const button = screen.getByTestId(assaultTestid.savedRetry);
    expect(button).toBeDisabled();
    expect(button).toHaveTextContent(/Try again in \d+ s/);
    act(() => {
      vi.advanceTimersByTime(5_000);
    });
    expect(button).toBeEnabled();
    expect(button).toHaveTextContent(/^Try again$/);
    fireEvent.click(button);
    expect(retry).toHaveBeenCalledTimes(1);
  } finally {
    vi.useRealTimers();
  }
});

it("R711000 a language switch redraws the preview cards and the deck headings, keeping the pick", async () => {
  const first = PRACTICE_PRESETS[0];
  if (first === undefined) throw new Error("a practice preset is missing");
  const saved: SavedDecks = { kind: "ready", decks: [{ name: "My Deck", cards: [...first.cards] }] };
  const onChange = vi.fn();
  const { rerender } = render(<DeckPicker date={DAY.date} saved={saved} choice={dayDeckChoice(DAY.date)} onChange={onChange} />);

  expect(screen.getByTestId(assaultTestid.deckDay)).toHaveTextContent("Today's Assault deck");
  expect(screen.getByRole("list", { name: /Today's Assault deck/ })).toHaveTextContent("Big D-fender");

  // No stored translated name.
  fireEvent.click(screen.getByTestId(assaultTestid.option("preset", 0)));
  expect(onChange).toHaveBeenCalledWith({ key: `preset:${first.id}`, cards: first.cards, source: "preset" });
  const picked = onChange.mock.calls[0]?.[0] as AssaultDeckChoice;
  rerender(<DeckPicker date={DAY.date} saved={saved} choice={picked} onChange={onChange} />);
  expect(screen.getByTestId(assaultTestid.option("preset", 0))).toBeChecked();

  await act(async () => {
    await setLocale("zh-CN");
  });
  expect(screen.getByTestId(assaultTestid.option("preset", 0))).toBeChecked();
  expect(screen.getByTestId(assaultTestid.deckPreset)).toHaveTextContent("人类先锋");
  expect(screen.getByTestId(assaultTestid.deckDay)).toHaveTextContent("今日突袭牌组");
  expect(screen.getByRole("list", { name: /人类先锋/ })).toHaveTextContent(CHINESE["core-001"]?.name ?? "missing core-001 name");
  // A saved deck keeps its owner's own name, never translated.
  expect(screen.getByTestId(assaultTestid.option("saved", 0)).closest("label")).toHaveTextContent("My Deck");

  await act(async () => {
    await setLocale("en");
  });
  expect(screen.getByTestId(assaultTestid.option("preset", 0))).toBeChecked();
  expect(screen.getByTestId(assaultTestid.deckPreset)).toHaveTextContent("Human Vanguard");
  expect(screen.getByTestId(assaultTestid.deckDay)).toHaveTextContent("Today's Assault deck");
  expect(screen.getByRole("list", { name: /Human Vanguard/ })).toHaveTextContent("Big D-fender");
});
