// R10443000: an empty shop hand keeps its place with one card-sized dashed "Hand empty" outline,
// as the duel's hands do (R504). jsdom lays nothing out, so the outline's size is proved here by
// structure and by the stylesheets' rules, and in pixels by
// e2e/cypress/component/battlegrounds-hand-empty.cy.tsx.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { resetFxSettingsForTests, setFxSettings } from "../../fx/settings.ts";
import { HAND_EMPTY_TEXT } from "../../game/Hand.tsx";
import { parseSheet } from "../../test/cssSheet.ts";
import BattlegroundsScreen from "../BattlegroundsScreen.tsx";
import { BattlegroundsContext } from "../store.ts";
import { card, shopView, testStore } from "../test/fixtures.ts";
import { bgTestid } from "../testids.ts";

const HERE = dirname(fileURLToPath(import.meta.url));

const handRules = (): ReturnType<typeof parseSheet>["rules"] =>
  parseSheet(readFileSync(join(HERE, "handRow.css"), "utf8")).rules;
const shopRules = (): ReturnType<typeof parseSheet>["rules"] =>
  parseSheet(readFileSync(join(HERE, "shop.css"), "utf8")).rules;

const animate = vi.fn(() => ({ finished: Promise.resolve() }) as unknown as Animation);

function openEmpty(): void {
  const store = testStore(shopView({ hand: [] }));
  render(
    <BattlegroundsContext.Provider value={store}>
      <BattlegroundsScreen />
    </BattlegroundsContext.Provider>,
  );
}

beforeEach(() => {
  animate.mockClear();
  Element.prototype.animate = animate as unknown as typeof Element.prototype.animate;
});

afterEach(() => {
  cleanup();
  Reflect.deleteProperty(Element.prototype, "animate");
  resetFxSettingsForTests();
  vi.restoreAllMocks();
});

describe("R10443000 an empty shop hand keeps its place", () => {
  it("R10443000 an empty shop hand shows one Hand empty outline that is no card", () => {
    openEmpty();
    const hand = screen.getByTestId(bgTestid.hand);
    const outline = within(hand).getByTestId(bgTestid.handEmpty);
    expect(outline.tagName).toBe("LI");
    expect(outline).toHaveClass("bg-hand-empty");
    expect(outline).not.toHaveClass("bg-heard");
    // The duel's exact words (R504), so the reader's language comes free.
    expect(outline).toHaveTextContent(HAND_EMPTY_TEXT);
    // The outline is seen and not heard twice: the heard-only line stays beside it.
    expect(outline).toHaveAttribute("aria-hidden", "true");
    expect(within(hand).getByText("Your hand is empty.")).toHaveClass("bg-heard");
    // An outline, not a card: nothing reads, plays, drags or targets it, but the row's own
    // `data-bg-drop="hand"` still takes a drop onto the empty hand.
    expect(outline.querySelector(".bg-card")).toBeNull();
    expect(outline.querySelector("button")).toBeNull();
    expect(outline.querySelector("[data-bg-drop]")).toBeNull();
    expect(outline).not.toHaveAttribute("draggable");
    expect(outline.closest(".bg-hand")).toHaveAttribute("data-bg-drop", "hand");
    // The row's sizing dresses the outline as a card: it is no `.bg-heard`.
    expect(outline.matches(".bg-hand > li:not(.bg-heard)")).toBe(true);
  });

  it("R10443000 the outline goes with the first card and comes back with the last", () => {
    const empty = shopView({ hand: [] });
    const store = testStore(empty);
    render(
      <BattlegroundsContext.Provider value={store}>
        <BattlegroundsScreen />
      </BattlegroundsContext.Provider>,
    );
    expect(screen.queryByTestId(bgTestid.handEmpty)).not.toBeNull();
    act(() => {
      store.set({ view: shopView({ hand: [card("bg-spikey-steven")] }) });
    });
    expect(screen.queryByTestId(bgTestid.handEmpty)).toBeNull();
    expect(screen.getByTestId(bgTestid.hand).querySelector(".bg-card")).not.toBeNull();
    act(() => {
      store.set({ view: empty });
    });
    expect(screen.queryByTestId(bgTestid.handEmpty)).not.toBeNull();
  });

  it("R10443000 handRow.css sizes the outline off the card width with a dashed border", () => {
    const outline = handRules().filter((rule) => rule.selectors.includes(".bg-hand > li.bg-hand-empty"));
    expect(outline.length).toBeGreaterThanOrEqual(1);
    const base = outline.find((rule) => rule.media === null);
    expect(base?.decls.get("border")).toContain("dashed");
    expect(base?.decls.get("pointer-events")).toBe("none");
    // Beside the hero the row is as wide as what it holds, so the outline states a card's width itself.
    expect(base?.decls.get("width")).toBe("var(--card)");
    // Like the last card, it never shrinks; the heard line after it is the row's `:last-child`.
    expect(base?.decls.get("flex-shrink")).toBe("0");
    // The sizing the outline shares with cards: `--card` off the row's height, upright and beside
    // the hero. The outline is no `.bg-heard`, so these rules dress it.
    const sized = handRules().filter(
      (rule) => rule.selectors.includes(".bg-hand > li:not(.bg-heard)") && rule.decls.has("--card"),
    );
    expect(sized.map((rule) => [rule.media ?? "", rule.decls.get("--card")])).toEqual([
      ["", "calc(100cqh * 5 / 7)"],
      ["@media (orientation: landscape)", "calc((var(--foot) - 2 * var(--space-1)) * 5 / 7)"],
    ]);
    // Upright the outline stands in the middle of its row, as cards do.
    const centered = outline.find((rule) => (rule.media ?? "").includes("orientation: portrait"));
    expect(centered?.decls.get("margin-inline-end")).toBe("auto");
  });

  it("R10443000 shop.css keeps the hand row whether or not the hand holds a card", () => {
    // The portrait row-swap is gone: no rule outside a landscape block keys rows off `data-hand`.
    const hooked = shopRules().filter((rule) => rule.selectors.includes('.bg-shop[data-hand="empty"]'));
    expect(hooked.length).toBeGreaterThanOrEqual(2);
    for (const rule of hooked) expect(rule.media ?? "", rule.selectors.join(", ")).toContain("orientation: landscape");
    // A phone on its side: no rule is kept for a hand that holds a card, so the columns stay too.
    const held = shopRules().filter((rule) => rule.selectors.some((it) => it.startsWith(".bg-shop") && it.includes(':not([data-hand="empty"])')));
    expect(held.map((rule) => rule.selectors)).toEqual([]);
    // Reduced motion changes nothing about the grid.
    setFxSettings({ motion: "reduce" });
    openEmpty();
    expect(screen.queryByTestId(bgTestid.handEmpty)).not.toBeNull();
  });
});
