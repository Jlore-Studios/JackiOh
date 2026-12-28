import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { HeroPortrait } from "./HeroPortrait.tsx";
import { bgContent } from "./content.ts";
import { HERO_LOOKS } from "./heroLooks.ts";
import { HERO_ART } from "./portraits/index.ts";
import { HERO_STATES } from "./portraits/ink.ts";

afterEach(cleanup);

const HEROES = Object.keys(bgContent().heroes);

/** The drawing itself, without the frame's colors. */
function bust(hero: string, state?: (typeof HERO_STATES)[number]): string {
  const { container, unmount } = render(<HeroPortrait hero={hero} state={state} />);
  const drawn = container.querySelector(".bg-portrait > .portrait-art > svg.bg-bust")?.innerHTML ?? "";
  expect(container.querySelector(".cf-art"), `${hero} draws a card's picture`).toBeNull();
  unmount();
  return drawn;
}

/** Whether a color is a gold or an amber: bright, yellow to orange, with little blue in it. */
function isGold(hex: string): boolean {
  const [r, g, b] = [1, 3, 5].map((at) => Number.parseInt(hex.slice(at, at + 2), 16)) as [number, number, number];
  return r > 0x90 && g > r * 0.5 && b < r * 0.6;
}

describe("BG7 HeroPortrait", () => {
  it("#9951 every hero has a portrait of their own, and none draws the card's picture", () => {
    expect(HEROES).toHaveLength(16);
    expect(Object.keys(HERO_ART).sort()).toEqual([...HEROES].sort());
    expect(Object.keys(HERO_LOOKS).sort()).toEqual([...HEROES].sort());
    const drawings = HEROES.map((hero) => bust(hero));
    for (const [index, drawing] of drawings.entries()) expect(drawing, HEROES[index]).toMatch(/<path /);
    expect(new Set(drawings).size, "each is a drawing of its own").toBe(HEROES.length);
    expect(new Set(HEROES.map((hero) => JSON.stringify(HERO_LOOKS[hero]))).size, "each has colors of its own").toBe(HEROES.length);
  });

  it("#9951 each hero draws four different states", () => {
    for (const hero of HEROES) expect(new Set(HERO_STATES.map((state) => bust(hero, state))).size, hero).toBe(HERO_STATES.length);
  });

  it("#9951 no portrait holds an id, so eight on a page never share one", () => {
    for (const hero of HEROES) for (const state of HERO_STATES) expect(bust(hero, state), hero).not.toMatch(/\sid=|url\(/);
  });

  it("#9951 Zephrys wears no gold in any state, as his character sheet says, and Gary's coin is silver, as his brief does", () => {
    for (const state of HERO_STATES) {
      const colors = bust("bg-hero-zephrys", state).match(/#[0-9a-f]{6}/g) ?? [];
      expect(colors.length).toBeGreaterThan(0);
      expect(colors.filter(isGold), state).toEqual([]);
    }
    const coin = [...bust("bg-hero-gary").matchAll(/<circle cx="50" cy="49"[^>]*>/g)].flatMap(([circle]) => circle.match(/#[0-9a-f]{6}/g) ?? []);
    expect(coin.length).toBeGreaterThan(0);
    expect(coin.filter(isGold)).toEqual([]);
  });

  it("moves only where it is asked to, and an unknown hero draws an empty frame", () => {
    const held = render(<HeroPortrait hero="bg-hero-ky" />).container;
    expect(held.querySelector("[data-loop-motion='held']")).not.toBeNull();
    const moving = render(<HeroPortrait hero="bg-hero-ky" moving />).container;
    expect(moving.querySelector("[data-loop-motion]")).toBeNull();
    for (const hero of [undefined, "bg-hero-nobody"]) {
      const { container } = render(<HeroPortrait hero={hero} />);
      expect(container.querySelector(".bg-portrait")).toBeEmptyDOMElement();
    }
  });
});
