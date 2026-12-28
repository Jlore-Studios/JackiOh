import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { HeroPortrait } from "./HeroPortrait.tsx";
import { bgContent } from "./content.ts";
import { HERO_LOOKS } from "./heroLooks.ts";

afterEach(cleanup);

/** The six the card game draws already, by hero. */
const SHARED: Readonly<Record<string, string>> = {
  "bg-hero-mr-vanilla": "vanilla",
  "bg-hero-gary": "gary",
  "bg-hero-tempo-timmy": "timmy",
  "bg-hero-big-d-fender": "dfender",
  "bg-hero-the-felinors": "felinors",
  "bg-hero-jlockeed-shredder-10": "shredder",
};

describe("BG7 HeroPortrait", () => {
  it("every Battlegrounds hero has a portrait in the same frame", () => {
    const heroes = Object.values(bgContent().heroes);
    expect(heroes).toHaveLength(16);
    const styles = new Set<string>();
    for (const { id } of heroes) {
      const { container, unmount } = render(<HeroPortrait hero={id} />);
      const frame = container.querySelector(".bg-portrait > .portrait-art");
      expect(frame, id).toHaveAttribute("data-portrait-art", SHARED[id] ?? id);
      expect([...(frame?.children ?? [])].map((child) => child.className), id).toEqual([
        "cf-art cf-art--oval",
        "portrait-art-light",
        "portrait-art-breath",
        "portrait-art-motes",
        "portrait-art-rim",
      ]);
      styles.add(frame?.getAttribute("style") ?? "");
      unmount();
    }
    expect(styles.size, "each has colors of its own").toBe(16);
    expect(Object.keys(HERO_LOOKS).filter((id) => !(id in bgContent().heroes))).toEqual([]);
  });

  it("moves only where it is asked to, and an unknown hero draws an empty frame", () => {
    const held = render(<HeroPortrait hero="bg-hero-ky" />).container;
    expect(held.querySelector("[data-loop-motion='held']")).not.toBeNull();
    const idle = render(<HeroPortrait hero="bg-hero-ky" idle />).container;
    expect(idle.querySelector("[data-loop-motion]")).toBeNull();
    for (const hero of [undefined, "bg-hero-nobody"]) {
      const { container } = render(<HeroPortrait hero={hero} />);
      expect(container.querySelector(".bg-portrait")).toBeEmptyDOMElement();
    }
  });
});
