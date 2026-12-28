// R10041003: the collected stickers. `ui.test.tsx` holds every emoji of the pool, these among them, to one inline
// drawing of its own with no words in it and a label of its own (R1345).

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { COLLECTED_EMOTE_IDS, type EmojiEmoteId } from "@jackioh/shared";

import { chaseRarityOf } from "./collected.ts";
import { CollectedArt } from "./CollectedArt.tsx";
import { CHASE_BURST_RAYS, EMOTE_EMOJI_MS } from "./config.ts";
import { EmoteShow } from "./ui.tsx";

const css = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "collected.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** The body of each `@media (prefers-reduced-motion: no-preference)` block, and the sheet without them. */
function splitMotion(sheet: string): { allowed: string; always: string } {
  const block = /@media \(prefers-reduced-motion: no-preference\) \{\n([\s\S]*?)\n\}\n/g;
  const allowed = [...sheet.matchAll(block)].map((match) => match[1] ?? "").join("\n");
  return { allowed, always: sheet.replace(block, "") };
}

function shown(emote: EmojiEmoteId): HTMLElement {
  render(<EmoteShow show={{ key: 1, emote, text: null, until: Date.now() + EMOTE_EMOJI_MS }} />);
  return screen.getByTestId("emote-bubble");
}

afterEach(cleanup);

describe("R10041003 the collected stickers", () => {
  it("R10041003 every part a sticker moves has its motion, and only where motion is allowed", () => {
    const { allowed, always } = splitMotion(css);
    const parts = new Set<string>();
    for (const emote of COLLECTED_EMOTE_IDS) {
      const { container, unmount } = render(<CollectedArt emote={emote} />);
      const moving = [...container.querySelectorAll("[class*='ec-']")].flatMap((part) => (part.getAttribute("class") ?? "").split(" "));
      expect(moving.length, `${emote} holds still`).toBeGreaterThan(0);
      for (const name of moving) parts.add(name);
      unmount();
    }
    for (const name of parts) {
      expect(allowed, name).toMatch(new RegExp(`:root:not\\(\\[data-reduce-motion="true"\\]\\) \\.emote-collected-svg \\.${name} \\{ animation`));
    }
    expect(always.replace(/@keyframes[^{\n]*\{[^\n]*\}\n|@keyframes[\s\S]*?\n\}\n/g, "")).not.toMatch(/animation/);
    for (const line of allowed.split("\n").filter((text) => /^ {2}\S.*\{/.test(text))) {
      expect(line, "the app's own Reduce motion").toContain(':root:not([data-reduce-motion="true"])');
    }
  });

  it("R10041003 a Legendary or Mythic one says so and bursts; an Epic or free one does neither", () => {
    for (const emote of ["sob", ...COLLECTED_EMOTE_IDS] as const) {
      const chase = emote === "sob" ? null : chaseRarityOf(emote);
      const sticker = shown(emote);
      expect(sticker.getAttribute("data-rarity"), emote).toBe(chase);
      expect(sticker.querySelectorAll(".emote-burst path"), emote).toHaveLength(chase === null ? 0 : CHASE_BURST_RAYS);
      cleanup();
    }
  });

  it("R10041003 a Legendary sticker is larger than a free one, and a Mythic one larger still", () => {
    const widthOf = (sheet: string, selector: string): number => Number(new RegExp(`${selector} \\{[^}]*width: (\\d+)px`).exec(sheet)?.[1]);
    const free = widthOf(readFileSync(join(dirname(fileURLToPath(import.meta.url)), "emotes.css"), "utf8"), "\\n\\.emote-sticker");
    const legendary = widthOf(css, '\\.emote-sticker\\[data-rarity="Legendary"\\]');
    const mythic = widthOf(css, '\\.emote-sticker\\[data-rarity="Mythic"\\]');
    expect(free).toBe(56);
    expect(legendary).toBeGreaterThan(free);
    expect(mythic).toBeGreaterThan(legendary);
  });
});
