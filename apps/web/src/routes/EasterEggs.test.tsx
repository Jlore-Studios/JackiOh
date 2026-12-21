// R8656000: the Almanac's Easter eggs list, a dev account's alone. The list covers every card only a rule makes and
// reads each chance from the engine's constants; the button shows only when the server says `isDev` (rule 7).

import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
  COSMIC_JADE_ODDS_DENOMINATOR,
  FELINOR_COMPANION_ODDS_DENOMINATOR,
  FELINOR_COMPANION_RARE_DEF_IDS,
  GIGA_RUSH_ODDS_DENOMINATOR,
  GLITCH_ODDS_DENOMINATOR,
  GLITCH_ODDS_PER_SYSTEM_PLAY,
  MARKET_GLITCH_ODDS_DENOMINATOR,
  RULE_MADE_DEF_IDS,
  WARDRUM_ESCAPE_ODDS_DENOMINATOR,
  WARHERO_TAG_ODDS_DENOMINATOR,
} from "@jackioh/engine/config";

import { currentCatalog } from "../game/currentCatalog.ts";
import { resetLocaleForTests } from "../i18n/i18n.ts";
import type { Account } from "../net/gate.ts";
import { meBody } from "../test/stubServer.ts";
import { EasterEggsButton, eggOddsWords, easterEggsTestid, isDevAccount } from "./EasterEggs.tsx";
import { EASTER_EGGS } from "./easterEggs.ts";

const CARDS = currentCatalog().cards;

function ready(isDev: boolean | undefined): Account {
  return { kind: "ready", token: "tok", me: meBody(isDev === undefined ? {} : { isDev }) };
}

function eggOf(key: string): (typeof EASTER_EGGS)[number] {
  const egg = EASTER_EGGS.find((candidate) => candidate.key === key);
  if (egg === undefined) throw new Error(`no ${key} egg`);
  return egg;
}

afterEach(() => {
  cleanup();
  resetLocaleForTests();
});

describe("R8656000 the Almanac's Easter eggs", () => {
  it("R8656000 every rule-made card has an entry, and every entry's card is in the catalog", () => {
    const listed = new Set(EASTER_EGGS.flatMap((egg) => egg.defIds));
    for (const defId of RULE_MADE_DEF_IDS) expect(listed.has(defId), defId).toBe(true);
    for (const egg of EASTER_EGGS) {
      expect(egg.defIds.length, egg.key).toBeGreaterThan(0);
      for (const defId of egg.defIds) expect(Object.hasOwn(CARDS, defId), `${egg.key}: ${defId}`).toBe(true);
      expect(egg.how().length, egg.key).toBeGreaterThan(0);
      for (const ruling of egg.rulings) expect(ruling, egg.key).toMatch(/^R\d+$/);
    }
    expect(new Set(EASTER_EGGS.map((egg) => egg.key)).size).toBe(EASTER_EGGS.length);
  });

  it("R8656000 each chance is the engine's constant", () => {
    expect(eggOf("glitch").odds).toEqual({ chances: GLITCH_ODDS_PER_SYSTEM_PLAY, outOf: GLITCH_ODDS_DENOMINATOR });
    expect(eggOf("cosmic-jade").odds).toEqual({ chances: 1, outOf: COSMIC_JADE_ODDS_DENOMINATOR });
    expect(eggOf("warhero-token-tag").odds).toEqual({ chances: 1, outOf: WARHERO_TAG_ODDS_DENOMINATOR });
    expect(eggOf("felinor-companion").odds).toEqual({ chances: 1, outOf: FELINOR_COMPANION_ODDS_DENOMINATOR });
    expect(eggOf("wardrum-escape").odds).toEqual({ chances: 1, outOf: WARDRUM_ESCAPE_ODDS_DENOMINATOR });
    expect(eggOf("giga-rush").odds).toEqual({ chances: 1, outOf: GIGA_RUSH_ODDS_DENOMINATOR });
    expect(eggOf("market-glitch").odds).toEqual({ chances: 1, outOf: MARKET_GLITCH_ODDS_DENOMINATOR });
    expect(eggOf("felinor-companion").defIds).toEqual(FELINOR_COMPANION_RARE_DEF_IDS);
    // A card a rule always makes has no chance.
    expect(eggOf("dormant-starship").odds).toBeNull();
    expect(eggOddsWords(null)).toBe("Always, by its rule");
    expect(eggOddsWords({ chances: 1, outOf: 1000 })).toBe("1 in 1,000");
  });

  it("R8656000 only a dev account sees the button: signed out, loading and a player's account see none", () => {
    expect(isDevAccount(ready(true))).toBe(true);
    for (const account of [ready(false), ready(undefined), { kind: "anonymous" } as const, { kind: "loading" } as const]) {
      expect(isDevAccount(account)).toBe(false);
      const { unmount } = render(<EasterEggsButton account={account} cards={CARDS} onOpenCard={() => undefined} />);
      expect(screen.queryByTestId(easterEggsTestid.button)).toBeNull();
      unmount();
    }
  });

  it("R8656000 a dev account's button opens the list, each entry with its card, its words, its chance and its rulings", () => {
    render(<EasterEggsButton account={ready(true)} cards={CARDS} onOpenCard={() => undefined} />);
    const button = screen.getByTestId(easterEggsTestid.button);
    expect(button.textContent).toBe("Easter eggs");
    expect(screen.queryByTestId(easterEggsTestid.panel)).toBeNull();
    fireEvent.click(button);
    const panel = screen.getByTestId(easterEggsTestid.panel);
    for (const egg of EASTER_EGGS) {
      const entry = within(panel).getByTestId(easterEggsTestid.entry(egg.key));
      for (const defId of egg.defIds) {
        expect(within(entry).getByTestId(easterEggsTestid.card(egg.key, defId)).textContent).toBe(CARDS[defId]?.name);
      }
      expect(entry.textContent).toContain(egg.how());
      expect(entry.textContent).toContain(eggOddsWords(egg.odds));
      for (const ruling of egg.rulings) expect(entry.textContent).toContain(ruling);
    }
    fireEvent.click(screen.getByTestId(easterEggsTestid.close));
    expect(screen.queryByTestId(easterEggsTestid.panel)).toBeNull();
  });

  it("R8656000 a card in the list opens its Almanac detail and closes the list", () => {
    const onOpenCard = vi.fn<(defId: string) => void>();
    render(<EasterEggsButton account={ready(true)} cards={CARDS} onOpenCard={onOpenCard} />);
    fireEvent.click(screen.getByTestId(easterEggsTestid.button));
    const [defId = ""] = eggOf("cosmic-jade").defIds;
    fireEvent.click(screen.getByTestId(easterEggsTestid.card("cosmic-jade", defId)));
    expect(onOpenCard).toHaveBeenCalledWith(defId);
    expect(screen.queryByTestId(easterEggsTestid.panel)).toBeNull();
  });
});
