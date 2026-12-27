import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import { DECK_SIZE } from "@jackioh/engine/config";

import { CHINESE } from "../../cards/chinese.ts";
import { INSPECT_HOVER, closeInspect } from "../../cards/index.ts";
import { HOVER_DELAY_MS } from "../../cards/inspect/constants.ts";
import { printedPrice } from "../../game/deckbuilder/filters.ts";
import { resetLocaleForTests, setLocale } from "../../i18n/i18n.ts";
import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import { PRACTICE_PRESETS, savedDeckRefusal } from "../../practice/decks.ts";
import type { SavedDecks } from "../../practice/PracticeSetup.tsx";
import { practiceTestid } from "../../practice/testids.ts";
import { registeredCatalog } from "../../wasm/index.ts";
import { assaultTestid } from "../testids.ts";
import { DAY, bindingFixtures } from "../test/fixtures.ts";
import { DeckPicker, dayDeckChoice, type AssaultDeckChoice } from "./DeckPicker.tsx";

vi.mock("../../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  ...(await import("../test/fixtures.ts")).bindingFixtures,
}));

/** Distinct card ids: a deck holds each card once, and the preview keys its rows by id. */
function distinctIds(count: number): string[] {
  return Object.keys(registeredCatalog()).slice(0, count);
}

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  bindingFixtures.assaultDayDeck.mockClear();
  resetLocaleForTests();
});

it("a refused saved deck is disabled with its reason, and the chosen deck shows its cards and curve", () => {
  const refused = Array.from({ length: DECK_SIZE }, () => "core-001");
  const refusedDeck = { id: "needs-work", name: "Needs work", cards: refused };
  const saved: SavedDecks = { kind: "ready", decks: [refusedDeck] };
  const onChange = vi.fn();
  const choice = dayDeckChoice(DAY.date);
  render(<DeckPicker date={DAY.date} saved={saved} choice={choice} onChange={onChange} />);

  const option = screen.getByTestId(assaultTestid.option("saved", 0));
  expect(option).toBeDisabled();
  expect(option.closest("label")).toHaveTextContent("Needs work");
  expect(option.closest("label")).toHaveTextContent(savedDeckRefusal(refusedDeck) ?? "missing refusal");
  expect(screen.getByTestId(practiceTestid.deckCurve)).toBeInTheDocument();
  expect(screen.getByRole("list", { name: /This week's Assault deck/ })).toHaveTextContent("Big D-fender");
});

it("the three named presets and the day's deck are offered", () => {
  const choice: AssaultDeckChoice = dayDeckChoice(DAY.date);
  const onChange = vi.fn();
  render(<DeckPicker date={DAY.date} saved={{ kind: "anonymous" }} choice={choice} onChange={onChange} />);

  const presets = screen.getByTestId(assaultTestid.deckPreset);
  for (const preset of PRACTICE_PRESETS) expect(within(presets).getByText(preset.name)).toBeInTheDocument();
  expect(screen.getByTestId(assaultTestid.deckDay)).toHaveTextContent("This week's Assault deck");
  expect(screen.getByTestId(assaultTestid.option("day", 0))).toBeChecked();

  fireEvent.click(screen.getByTestId(assaultTestid.option("preset", 0)));
  expect(onChange).toHaveBeenCalledWith(expect.objectContaining({ source: "preset" }));
});

/** The saved-decks box's line, drawn for `saved`. */
function savedLine(saved: SavedDecks): HTMLElement {
  render(<DeckPicker date={DAY.date} saved={saved} choice={dayDeckChoice(DAY.date)} onChange={vi.fn()} />);
  const line = screen.getByTestId(assaultTestid.deckSaved).querySelector("p");
  if (line === null) throw new Error("the saved-decks box has no line");
  return line;
}

/** A plain click moves inside the app, without a page load. */
function followsTo(link: HTMLElement, path: string): void {
  expect(link).toHaveAttribute("href", path);
  expect(fireEvent.click(link, { button: 0 })).toBe(false);
  expect(window.location.pathname).toBe(path);
}

it("#9339 a signed-out player's saved-decks line links to sign-in", () => {
  const line = savedLine({ kind: "anonymous" });
  expect(line).toHaveTextContent("Sign in and save a deck to bring one of your own decks.");
  followsTo(within(line).getByRole("link", { name: "Sign in" }), "/login");
});

it("#9339 a player with no saved decks is linked to Decks", () => {
  const line = savedLine({ kind: "none" });
  expect(line).toHaveTextContent("Save a deck in Decks to play one of your own decks here.");
  expect(screen.queryByRole("link", { name: "Sign in" })).toBeNull();
  followsTo(within(line).getByRole("link", { name: "Decks" }), "/decks");
});

it("#9339 the saved-decks lines read whole in Chinese with the link on its words", async () => {
  await setLocale("zh-CN");
  const signedOut = savedLine({ kind: "anonymous" });
  expect(signedOut).toHaveTextContent("登录并保存牌组，即可带上自己的牌组。");
  expect(within(signedOut).getByRole("link", { name: "登录" })).toHaveAttribute("href", "/login");
  cleanup();

  const none = savedLine({ kind: "none" });
  expect(none).toHaveTextContent("在卡组中保存一副卡组，即可在这里使用自己的卡组游玩。");
  expect(within(none).getByRole("link", { name: "卡组" })).toHaveAttribute("href", "/decks");
});

it("R711000 the deck and curve counts print in the reader's digits", () => {
  const restore = writeArabicDigits();
  try {
    const choice: AssaultDeckChoice = { key: "day:2026-11-23", cards: distinctIds(12), source: "dayDeck" };
    render(<DeckPicker date={DAY.date} saved={{ kind: "none" }} choice={choice} onChange={vi.fn()} />);
    expect(screen.getByRole("list", { name: `This week's Assault deck: ${arabicDigits(12)} cards` })).toBeInTheDocument();
    const curve = screen.getByTestId(practiceTestid.deckCurve);
    const bars = [...curve.querySelectorAll(".deck-preview__bar")];
    expect(bars.length).toBeGreaterThan(0);
    let total = 0;
    for (const bar of bars) {
      const count = Number(bar.getAttribute("data-count") ?? "0");
      total += count;
      const cost = (bar.getAttribute("data-cost") ?? "").replace(/\d+/, (digits) => arabicDigits(Number(digits)));
      expect(curve.getAttribute("aria-label")).toContain(`${arabicDigits(count)} at ${cost}`);
    }
    expect(total).toBe(12);
  } finally {
    restore();
  }
});

it("the Tower renders practice's preview for a saved deck, a preset and the day's deck", () => {
  const first = PRACTICE_PRESETS[0];
  if (first === undefined) throw new Error("a practice preset is missing");
  const saved: SavedDecks = { kind: "ready", decks: [{ id: "mine", name: "My Deck", cards: distinctIds(DECK_SIZE) }] };
  const choices: AssaultDeckChoice[] = [
    { key: "saved:0", cards: distinctIds(DECK_SIZE), source: "saved" },
    { key: `preset:${first.id}`, cards: first.cards, source: "preset" },
    dayDeckChoice(DAY.date),
  ];
  for (const choice of choices) {
    const { unmount } = render(<DeckPicker date={DAY.date} saved={saved} choice={choice} onChange={vi.fn()} />);
    expect(screen.getByTestId(practiceTestid.deckPreview)).toBeInTheDocument();
    expect(screen.getByTestId(practiceTestid.deckCurve)).toBeInTheDocument();
    const id = choice.cards[0] ?? "";
    expect(screen.getByTestId(practiceTestid.deckCard(id))).toBeInTheDocument();
    unmount();
  }
  render(<DeckPicker date={DAY.date} saved={saved} choice={choices[0] as AssaultDeckChoice} onChange={vi.fn()} />);
  expect(screen.getByTestId(practiceTestid.deckPreview)).toHaveTextContent("My Deck");
});

it("the list is in cost order, in the reader's digits, and an X-cost card has its own X column", () => {
  const defs = registeredCatalog();
  const xId = Object.keys(defs).find((id) => {
    const def = defs[id];
    return def !== undefined && printedPrice(def.cost) === "X";
  });
  if (xId === undefined) throw new Error("the catalog has no X-cost card");
  const ids = [xId, ...distinctIds(8).filter((id) => id !== xId)];
  const choice: AssaultDeckChoice = { key: "day:2026-11-23", cards: ids, source: "dayDeck" };
  render(<DeckPicker date={DAY.date} saved={{ kind: "none" }} choice={choice} onChange={vi.fn()} />);

  const rows = within(screen.getByRole("list", { name: /This week's Assault deck/ })).getAllByRole("listitem");
  const costs = rows.map((row) => row.querySelector(".deck-preview__cost")?.textContent ?? "");
  expect(rows).toHaveLength(ids.length);
  expect(costs.at(-1)).toBe("X");
  const numeric = costs.slice(0, -1).map(Number);
  expect(numeric).toEqual([...numeric].sort((a, b) => a - b));

  const curve = screen.getByTestId(practiceTestid.deckCurve);
  const columns = [...curve.querySelectorAll(".deck-preview__bar")].map((bar) => bar.getAttribute("data-cost"));
  expect(columns).toEqual(["0", "1", "2", "3", "4", "5+", "X"]);
  expect(curve.querySelector('[data-cost="X"]')).toHaveAttribute("data-count", "1");
});

it("resting the pointer on a row opens the card", () => {
  const ids = distinctIds(6);
  const choice: AssaultDeckChoice = { key: "day:2026-11-23", cards: ids, source: "dayDeck" };
  render(<DeckPicker date={DAY.date} saved={{ kind: "none" }} choice={choice} onChange={vi.fn()} />);
  const id = ids[0] ?? "";
  vi.useFakeTimers();
  try {
    fireEvent.pointerEnter(screen.getByTestId(practiceTestid.deckCard(id)), { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(HOVER_DELAY_MS);
    });
    expect(screen.getByTestId(INSPECT_HOVER).querySelector(".card-name")).toBeInTheDocument();
  } finally {
    act(() => {
      closeInspect();
    });
    vi.useRealTimers();
  }
});

it("#7890 unavailable saved decks with a retry offer Try again, which re-reads them", () => {
  const retry = vi.fn();
  const choice = dayDeckChoice(DAY.date);
  const onChange = vi.fn();
  const { rerender } = render(
    <DeckPicker date={DAY.date} saved={{ kind: "unavailable", retry }} choice={choice} onChange={onChange} />,
  );

  expect(screen.getByTestId(assaultTestid.deckSaved)).toHaveTextContent(/didn't load/);
  const button = screen.getByTestId(assaultTestid.savedRetry);
  expect(button).toHaveTextContent(/^Try again$/);
  fireEvent.click(button);
  expect(retry).toHaveBeenCalledTimes(1);

  const first = PRACTICE_PRESETS[0];
  if (first === undefined) throw new Error("a practice preset is missing");
  rerender(
    <DeckPicker
      date={DAY.date}
      saved={{ kind: "ready", decks: [{ id: "mine", name: "My Deck", cards: [...first.cards] }] }}
      choice={choice}
      onChange={onChange}
    />,
  );
  expect(screen.getByTestId(assaultTestid.option("saved", 0)).closest("label")).toHaveTextContent("My Deck");
  expect(screen.queryByText(/didn't load/)).toBeNull();
});

it("#7890 unavailable saved decks without a retry show the message alone", () => {
  render(
    <DeckPicker date={DAY.date} saved={{ kind: "unavailable" }} choice={dayDeckChoice(DAY.date)} onChange={vi.fn()} />,
  );

  expect(screen.getByTestId(assaultTestid.deckSaved)).toHaveTextContent(/didn't load/);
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
  const saved: SavedDecks = { kind: "ready", decks: [{ id: "mine", name: "My Deck", cards: [...first.cards] }] };
  const onChange = vi.fn();
  const { rerender } = render(<DeckPicker date={DAY.date} saved={saved} choice={dayDeckChoice(DAY.date)} onChange={onChange} />);

  expect(screen.getByTestId(assaultTestid.deckDay)).toHaveTextContent("This week's Assault deck");
  expect(screen.getByRole("list", { name: /This week's Assault deck/ })).toHaveTextContent("Big D-fender");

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
  expect(screen.getByTestId(assaultTestid.deckDay)).toHaveTextContent("本周突袭牌组");
  expect(screen.getByRole("list", { name: /人类先锋/ })).toHaveTextContent(CHINESE["core-001"]?.name ?? "missing core-001 name");
  // A saved deck keeps its owner's own name, never translated.
  expect(screen.getByTestId(assaultTestid.option("saved", 0)).closest("label")).toHaveTextContent("My Deck");

  await act(async () => {
    await setLocale("en");
  });
  expect(screen.getByTestId(assaultTestid.option("preset", 0))).toBeChecked();
  expect(screen.getByTestId(assaultTestid.deckPreset)).toHaveTextContent("Human Vanguard");
  expect(screen.getByTestId(assaultTestid.deckDay)).toHaveTextContent("This week's Assault deck");
  expect(screen.getByRole("list", { name: /Human Vanguard/ })).toHaveTextContent("Big D-fender");
});
