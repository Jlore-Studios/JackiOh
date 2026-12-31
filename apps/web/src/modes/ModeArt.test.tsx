import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { paths } from "../net/navigate.ts";
import { PLAY_CARD_TESTID, type PlayCardId } from "../routes/playModes.ts";
import { ModeArt, ModeScene } from "./ModeArt.tsx";
import { sceneOf } from "./scenes.ts";

const MODES = Object.keys(PLAY_CARD_TESTID) as PlayCardId[];

describe("R10049000 the modes' art", () => {
  it("R10049000 every way to play has a picture of its own, and a screen reader is told none", () => {
    const sources = MODES.map((mode) => {
      const { container, unmount } = render(<ModeArt mode={mode} />);
      const art = container.querySelector("[data-mode-art]");
      expect(art, mode).toHaveAttribute("aria-hidden", "true");
      const image = art?.querySelector("img");
      expect(image, mode).toHaveAttribute("alt", "");
      const src = image?.getAttribute("src") ?? "";
      expect(src, mode).toContain(`${mode}.webp`);
      unmount();
      return src;
    });
    expect(new Set(sources).size).toBe(MODES.length);
  });

  it("R10049000 a mode's screen and the pages under it have its scene, and no other screen has one", () => {
    expect(sceneOf(paths.tower)).toBe("assault");
    expect(sceneOf(paths.puzzlesDaily)).toBe("puzzles");
    expect(sceneOf(paths.battlegroundsHowTo)).toBe("battlegrounds");
    expect(sceneOf(paths.jlardsHowTo)).toBe("jlards");
    for (const path of [paths.landing, paths.play, paths.decks, paths.almanac, `${paths.daily}-other`]) expect(sceneOf(path), path).toBeNull();
    render(<ModeScene mode="assault" />);
    expect(screen.getByTestId("mode-scene").querySelector("[data-mode-art]")).toHaveAttribute("data-mode-art", "assault");
  });
});
