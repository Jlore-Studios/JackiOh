// #10444: on a phone held upright a table portrait's marks stand beside its face, plain and with no control among them.
// Where they stand is measured in a browser: e2e/cypress/component/battlegrounds-table-badges.cy.tsx.

import type { ReactElement } from "react";

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { BgCardView } from "@jackioh/run";

import { INSPECT_SHEET, LONG_PRESS_MS, closeInspect } from "../cards/inspect/index.ts";
import { KEYWORD_CHIPS_MAX } from "../cards/MinionFace.tsx";
import { formatNumber } from "../i18n/i18n.ts";
import { stubPhonePortrait } from "../test/phoneBar.ts";
import { HeldCard } from "./BgCard.tsx";
import BattlegroundsScreen from "./BattlegroundsScreen.tsx";
import { WatchedShop } from "./WatchedShop.tsx";
import { TableFace } from "./TableFace.tsx";
import { bgFace } from "./face.ts";
import { BattlegroundsContext } from "./store.ts";
import { card, shopView, testStore } from "./test/fixtures.ts";
import { bgTestid } from "./testids.ts";

const NAMED = ["First Strike", "Cleave", "Windfury", "Poisonous", "Lifesteal"] as const;
const DURABILITY = { kind: "Durability", n: 2 } as const;
const HAND_OVER = "[role='button'], button, a, input, [tabindex]";

/** More keywords than a face names, and Durability, on a Unit for sale, one in a lane, and one in the backrow. */
const unit = (): BgCardView => card("bg-knife-juggler", { attack: 4, health: 6, keywords: [...NAMED.map((kind) => ({ kind })), DURABILITY] });
const [SOLD, LANE, BACK] = [unit(), unit(), unit()];
const WELL = card("bg-mana-well");
const UNITS = [SOLD, LANE, BACK];

const SCREENS = { "the viewer's own shop": BattlegroundsScreen, "a watched shop": WatchedShop };

const inStore = (what: ReactElement): void => {
  const { own } = shopView();
  const board = [LANE, null, null, null, null];
  const view = shopView({ shop: { ...own.shop, units: [SOLD], spell: null, backrow: null }, board, backrow: [BACK, null, null, null, null], slots: 1, hand: [] });
  render(<BattlegroundsContext.Provider value={testStore(view)}>{what}</BattlegroundsContext.Provider>);
};
const cardOf = ({ uid }: BgCardView): HTMLElement => screen.getByTestId(bgTestid.card(uid));
const drawn = (root: Element | null, selector: string): Element[] => [...(root?.querySelectorAll(selector) ?? [])].filter((mark) => mark.getAttribute("data-chip") !== "hidden");
const faceOf = (root: Element): Element | null => root.querySelector(".cf");
const badgeOf = (root: Element): Element | null => root.querySelector(".table-badges");
/** A backrow card with keywords, as none of the mode's has yet. */
function BackrowCard(): ReactElement {
  const face = bgFace(WELL);
  if (face === null) throw new Error("no face");
  const keywords = [{ kind: "First Strike" } as const, DURABILITY];
  return <TableFace card={WELL} face={{ ...face, keywords, keywordWords: ["First Strike", "Durability 2"] }} sold={false} />;
}
const ANY_MARK = ".keyword, .cf-kw-more, .board-mark:not([data-mark='death'])";

let restore = (): void => undefined;

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  act(() => {
    closeInspect();
  });
  cleanup();
  restore();
  restore = () => undefined;
  vi.useRealTimers();
});

describe("#10444 a table portrait on a phone held upright", () => {
  it.each(Object.entries(SCREENS))("#10444 the marks beside a phone's portrait hold no control: %s", (_name, Screen) => {
    restore = stubPhonePortrait(true);
    inStore(<Screen />);
    const press = Screen === WatchedShop ? 0 : 1;
    for (const each of UNITS) {
      const controls = [...cardOf(each).querySelectorAll(HAND_OVER)];
      expect(badgeOf(cardOf(each))).not.toBeNull();
      expect(controls.map((control) => control.className)).toEqual(Array.from({ length: press }, () => "bg-card__press"));
      expect(badgeOf(cardOf(each))?.closest("[aria-hidden='true']"), "the card's own name says it all").not.toBeNull();
    }
  });

  it("#10444 the marks beside a phone's portrait hold no control: a lifted card", () => {
    restore = stubPhonePortrait(true);
    inStore(<HeldCard card={LANE} table own />);
    expect(document.querySelector(".table-badges .cf-kw-more")).not.toBeNull();
    expect(document.querySelectorAll(HAND_OVER)).toHaveLength(0);
  });

  it.each(Object.entries(SCREENS))("#10444 a phone's portrait keeps its tier, attack and health and draws no mark on its face: %s", (_name, Screen) => {
    restore = stubPhonePortrait(true);
    inStore(<Screen />);
    for (const each of UNITS) {
      const face = faceOf(cardOf(each));
      expect(drawn(face, ANY_MARK)).toEqual([]);
      expect(face?.querySelector(".cost-gem")?.textContent).toBe(formatNumber(2));
      expect(face?.querySelector(".stat-attack")?.getAttribute("data-attack")).toBe("4");
      expect(face?.querySelector(".stat-health")?.getAttribute("data-health")).toBe("6");
      // jsdom lays nothing out, so the face's own cap stands: the last place counts the rest, Durability not among them.
      const badge = badgeOf(cardOf(each));
      const named = drawn(badge, ".keyword");
      expect(named).toHaveLength(KEYWORD_CHIPS_MAX - 1);
      expect(badge?.querySelector(".cf-kw-more")?.textContent).toBe(`+${formatNumber(NAMED.length - named.length)}`);
      expect(badge?.querySelector("[data-mark='durability']")?.getAttribute("data-n")).toBe("2");
    }
  });

  it.each(Object.entries(SCREENS))("#10444 a hold on a phone's portrait reads every keyword: %s", (_name, Screen) => {
    restore = stubPhonePortrait(true);
    inStore(<Screen />);
    for (const each of UNITS) {
      const touch = { pointerType: "touch", pointerId: 1, isPrimary: true, button: 0 };
      fireEvent.pointerDown(cardOf(each), touch);
      act(() => {
        vi.advanceTimersByTime(LONG_PRESS_MS);
      });
      const sheet = screen.getByTestId(INSPECT_SHEET);
      for (const words of [...NAMED, "Durability"]) expect(sheet.textContent).toContain(words);
      fireEvent.pointerUp(cardOf(each), touch);
      act(() => {
        closeInspect();
      });
    }
  });

  it("#10444 a card that is no Unit gains no chip", () => {
    restore = stubPhonePortrait(true);
    render(<BackrowCard />);
    expect(faceOf(document.body)?.getAttribute("data-layout")).toBe("compact");
    expect(drawn(faceOf(document.body), ANY_MARK)).toEqual([]);
    expect(drawn(badgeOf(document.body), ANY_MARK).map((mark) => mark.getAttribute("data-mark"))).toEqual(["durability"]);
  });

  it("#10444 a card with no mark has no badge", () => {
    restore = stubPhonePortrait(true);
    const plain = card("bg-knife-juggler", { keywords: [{ kind: "Taunt" }, { kind: "Divine Shield" }] });
    inStore(<HeldCard card={plain} table own />);
    expect(faceOf(document.body)).not.toBeNull();
    expect(badgeOf(document.body)).toBeNull();
  });

  it.each(Object.entries(SCREENS))("#10444 every other layout draws the chips on the face and no badge: %s", (_name, Screen) => {
    restore = stubPhonePortrait(false);
    inStore(<Screen />);
    expect(document.querySelectorAll(".table-badges, .field-badges")).toHaveLength(0);
    for (const each of UNITS) {
      const face = faceOf(cardOf(each));
      expect(drawn(face, ".keywords > .keyword")).toHaveLength(KEYWORD_CHIPS_MAX - 1);
      expect(face?.querySelector(".cf-kw-more")?.textContent).toBe(`+${formatNumber(NAMED.length - KEYWORD_CHIPS_MAX + 1)}`);
      expect(face?.querySelector("[data-mark='durability']")).not.toBeNull();
    }
  });

  it("#10444 every other layout draws a backrow card's Durability on its face", () => {
    restore = stubPhonePortrait(false);
    render(<BackrowCard />);
    expect(faceOf(document.body)?.querySelector("[data-mark='durability']")).not.toBeNull();
    expect(badgeOf(document.body)).toBeNull();
  });
});
