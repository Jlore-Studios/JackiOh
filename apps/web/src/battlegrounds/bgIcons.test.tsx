// Every Battlegrounds augment and hero power has an icon of its own (#9963): each content icon renders, no
// two render alike, and hover, hold and keyboard focus open the text without using the power.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { HOVER_DELAY_MS, LONG_PRESS_MS } from "../cards/inspect/constants.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import zhCN from "../i18n/zh-CN.json";
import { AugmentIcon, HeroPowerIcon, Pictogram, PowerBadge, PowerLeft, powerWords, tierWords } from "./bgIcons.tsx";
import { bgContent } from "./content.ts";
import { bgTestid } from "./testids.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";

function pictogramOf(icon: string): string {
  const { container } = render(
    <svg viewBox="0 0 16 16">
      <Pictogram icon={icon} />
    </svg>,
  );
  const html = container.innerHTML;
  cleanup();
  return html;
}

function hover(element: Element): void {
  fireEvent.pointerEnter(element, { pointerType: "mouse", pointerId: 1 });
  act(() => {
    vi.advanceTimersByTime(HOVER_DELAY_MS);
  });
}

function hold(element: Element): void {
  fireEvent.pointerDown(element, { pointerType: "touch", pointerId: 1, isPrimary: true, button: 0, clientX: 100, clientY: 100 });
  act(() => {
    vi.advanceTimersByTime(LONG_PRESS_MS);
  });
  fireEvent.pointerUp(element, { pointerType: "touch", pointerId: 1, isPrimary: true, button: 0, clientX: 100, clientY: 100 });
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  window.localStorage.clear();
  resetLocaleForTests();
});

describe("every content icon", () => {
  it("R9964001 a power you press shows its price, 0 gold included, and one that always works shows none", () => {
    const prices = Object.values(bgContent().heroes).map(({ power }) => {
      const { container } = render(<PowerBadge icon={power.icon} price={power.price} state={power.price === undefined ? "passive" : "usable"} />);
      const shown = container.querySelector(".bg-power__coin")?.textContent;
      cleanup();
      expect(shown, power.name).toBe(power.price === undefined ? undefined : String(power.price));
      return power.price;
    });
    expect(prices).toContain(0);
    expect(prices).toContain(undefined);
  });

  it("renders, and distinct ids render distinctly", () => {
    const { augments, heroes } = bgContent();
    expect(Object.keys(augments)).toHaveLength(36);
    expect(Object.keys(heroes)).toHaveLength(16);
    const drawn = new Map<string, string>();
    for (const [id, augment] of Object.entries(augments)) {
      render(<AugmentIcon id={id} px={24} />);
      const icon = screen.getByTestId(bgTestid.augmentIcon(id));
      expect(icon.querySelector("svg")).not.toBeNull();
      expect(icon.getAttribute("aria-label")).toBe(`${augment.name}, ${augment.tier === "silver" ? "Silver" : augment.tier === "gold" ? "Gold" : "Prismatic"}`);
      cleanup();
      const html = pictogramOf(augment.icon);
      expect(html.length).toBeGreaterThan(0);
      expect(drawn.get(html)).toBeUndefined();
      drawn.set(html, `augment ${id}`);
    }
    for (const [id, hero] of Object.entries(heroes)) {
      render(<HeroPowerIcon hero={id} px={24} />);
      const icon = screen.getByTestId(bgTestid.powerIcon(id));
      expect(icon.querySelector("svg")).not.toBeNull();
      expect(icon.getAttribute("aria-label")).toContain(hero.power.name);
      cleanup();
      const html = pictogramOf(hero.power.icon);
      expect(html.length).toBeGreaterThan(0);
      expect(drawn.get(html)).toBeUndefined();
      drawn.set(html, `power ${id}`);
    }
    expect(drawn.size).toBe(52);
  });
});

describe("inspecting an icon", () => {
  it("hover opens an augment's name, tier and text, and a hold sheets it", () => {
    render(<AugmentIcon id="bg-aug-rainy-day-jar" size="sm" numbers={{ "bg-aug-rainy-day-jar": 4 }} />);
    const icon = screen.getByTestId(bgTestid.augmentIcon("bg-aug-rainy-day-jar"));
    hover(icon);
    const preview = screen.getByTestId(bgTestid.iconPreview);
    expect(preview.textContent).toContain("Rainy Day Jar");
    expect(preview.textContent).toContain("Gold");
    expect(preview.textContent).toContain("Keep up to 4 unspent gold");
    fireEvent.pointerLeave(icon, { pointerType: "mouse" });
    expect(screen.queryByTestId(bgTestid.iconPreview)).toBeNull();
    cleanup();
    render(<AugmentIcon id="bg-aug-rainy-day-jar" size="sm" />);
    hold(screen.getByTestId(bgTestid.augmentIcon("bg-aug-rainy-day-jar")));
    const sheet = screen.getByTestId(bgTestid.iconSheet);
    expect(sheet.textContent).toContain("Rainy Day Jar");
    expect(sheet.textContent, "no seat holds it here").toContain("Keep up to 3–8 unspent gold");
  });

  it("hover, hold and keyboard focus open a power's text without using it", () => {
    const onUse = vi.fn();
    render(<HeroPowerIcon hero="bg-hero-gary" size="sm" onUse={onUse} testId={bgTestid.powerIcon("bg-hero-gary")} />);
    const icon = screen.getByTestId(bgTestid.powerIcon("bg-hero-gary"));
    hover(icon);
    expect(screen.getByTestId(bgTestid.iconPreview).textContent).toContain("Flip 4 coins");
    expect(onUse).not.toHaveBeenCalled();
    fireEvent.pointerLeave(icon, { pointerType: "mouse" });
    cleanup();

    render(<HeroPowerIcon hero="bg-hero-gary" size="sm" onUse={onUse} testId={bgTestid.powerIcon("bg-hero-gary")} />);
    hold(screen.getByTestId(bgTestid.powerIcon("bg-hero-gary")));
    expect(screen.getByTestId(bgTestid.iconSheet).textContent).toContain("Flip 4 coins");
    expect(onUse).not.toHaveBeenCalled();
    cleanup();

    render(<HeroPowerIcon hero="bg-hero-gary" size="sm" onUse={onUse} testId={bgTestid.powerIcon("bg-hero-gary")} />);
    const focused = screen.getByTestId(bgTestid.powerIcon("bg-hero-gary"));
    fireEvent.focus(focused);
    expect(screen.getByTestId(bgTestid.iconPreview).textContent).toContain("Flip 4 coins");
    expect(onUse).not.toHaveBeenCalled();
    fireEvent.blur(focused);
    fireEvent.keyDown(focused, { key: "i" });
    expect(screen.getByTestId(bgTestid.iconSheet).textContent).toContain("Four Flips");
    expect(onUse).not.toHaveBeenCalled();
    fireEvent.click(focused);
    expect(onUse).toHaveBeenCalledOnce();
  });

  it("a passive power wears no coin and says it is passive", () => {
    render(<HeroPowerIcon hero="bg-hero-big-d-fender" size="sm" />);
    const icon = screen.getByTestId(bgTestid.powerIcon("bg-hero-big-d-fender"));
    expect(icon.dataset["state"]).toBe("passive");
    expect(icon.querySelector(".bg-power__coin")).toBeNull();
    expect(icon.getAttribute("aria-label")).toContain("Passive");
  });
});

describe("the power's countdown badge", () => {
  it("#10556 the badge counts down to the power's next round, then says its uses left", () => {
    const badge = (usesLeft: number | null, roundsLeft: number): string | null => {
      render(<PowerLeft usesLeft={usesLeft} roundsLeft={roundsLeft} />);
      const found = document.querySelector<HTMLElement>(".bg-power__left");
      if (found !== null) expect(found.getAttribute("aria-hidden")).toBe("true");
      const text = found?.textContent ?? null;
      cleanup();
      return text;
    };
    expect(badge(null, 1)).toBe("Next round");
    // The rounds say it even when uses are left too: rounds come first.
    expect(badge(2, 2)).toBe("In 2 rounds");
    expect(badge(null, 2)).toBe("In 2 rounds");
    expect(badge(2, 0)).toBe("2 left");
    expect(badge(0, 0)).toBe("0 left");
    expect(badge(null, 0)).toBeNull();
  });
});

describe("tierWords", () => {
  it("says a tavern tier in English and Chinese, tier 0 included", async () => {
    expect([tierWords(0), tierWords(3)]).toEqual(["Tier 0", "Tier 3"]);
    await setLocale("zh-CN");
    expect([tierWords(0), tierWords(3)]).toEqual(["第 0 阶", "第 3 阶"]);
  });

  it("writes the tier in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      expect(tierWords(3)).toBe(`Tier ${arabicDigits(3)}`);
    } finally {
      restore();
    }
  });
});

describe("a power's words", () => {
  const showing = { refusal: "Not enough gold: this costs 1.", usesLeft: 2, roundsLeft: 2 };

  it("powerWords says the price, the refusal, the uses and the rounds in that order", () => {
    expect(powerWords("bg-hero-big-d-fender")).toBe("Hold the Line, Passive");
    expect(powerWords("bg-hero-zephrys")).toBe("Three Wishes, 1 gold");
    expect(powerWords("bg-hero-zephrys", showing)).toBe("Three Wishes, 1 gold, Not enough gold: this costs 1., 2 uses left, Usable again in 2 rounds");
    expect(powerWords("bg-hero-zephrys", { usesLeft: 1, roundsLeft: 1 })).toBe("Three Wishes, 1 gold, 1 use left, Usable again next round");
    expect(powerWords("bg-hero-zephrys", { usesLeft: 2, roundsLeft: 0 })).toBe("Three Wishes, 1 gold, 2 uses left");
    // A spent power is said once, by its refusal (#10318).
    expect(powerWords("bg-hero-zephrys", { refusal: "Used up.", usesLeft: 0, roundsLeft: 0 })).toBe("Three Wishes, 1 gold, Used up.");
  });

  it("powerWords counts the rounds in the reader's language and digits", async () => {
    const restore = writeArabicDigits();
    try {
      expect(powerWords("bg-hero-zephrys", { roundsLeft: 2 })).toContain(`Usable again in ${arabicDigits(2)} rounds`);
    } finally {
      restore();
    }
    await setLocale("zh-CN");
    expect(powerWords("bg-hero-zephrys", { roundsLeft: 1 })).toContain(zhCN["Usable again next round"]);
    expect(powerWords("bg-hero-zephrys", { roundsLeft: 2 })).toContain(zhCN["Usable again in {count} rounds"].replace("{count}", "2"));
  });

  it("the inspected power lists its uses, its rounds and then its refusal", () => {
    render(<HeroPowerIcon hero="bg-hero-zephrys" showing={showing} testId="power" />);
    hover(screen.getByTestId("power"));
    expect(screen.getByTestId(bgTestid.iconPreview).querySelector(".bg-iconpreview__extra")?.textContent).toBe(
      "2 uses left\nUsable again in 2 rounds\nNot enough gold: this costs 1.",
    );
  });

  it("an augment's and a power's label join with the reader's comma", async () => {
    await setLocale("zh-CN");
    render(<AugmentIcon id="bg-aug-rainy-day-jar" />);
    expect(screen.getByTestId(bgTestid.augmentIcon("bg-aug-rainy-day-jar")).getAttribute("aria-label")).toBe("应急存钱罐，黄金");
    cleanup();
    expect(powerWords("bg-hero-zephrys")).toBe("三个愿望，1金币");
    render(<HeroPowerIcon hero="bg-hero-zephrys" testId="power" />);
    expect(screen.getByTestId("power").getAttribute("aria-label")).toBe("三个愿望，1金币");
  });
});
