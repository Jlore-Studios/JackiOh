// #10475: one wording for how far behind a live game a watcher sits: the compact badge, the loading
// line and the note on the account and together pages all read the one delay from `SPECTATE_DELAY_MS`.

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { SPECTATE_DELAY_MS } from "@jackioh/server-config";

import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { MS_PER_SECOND } from "./clockConstants.ts";
import { watchDelayBadge, watchDelayHint, watchedNote } from "./watchDelay.ts";

const SECONDS = String(Math.round(SPECTATE_DELAY_MS / MS_PER_SECOND));

describe("watchDelay (#10475)", () => {
  it("#10475 the three wordings read SPECTATE_DELAY_MS in seconds", () => {
    expect(watchDelayBadge()).toBe(`${SECONDS} s behind`);
    expect(watchDelayHint()).toBe(`What you watch runs ${SECONDS} seconds behind the game.`);
    expect(watchedNote()).toBe(
      `Your friends can always watch your online games, ${SECONDS} seconds behind. To stop someone watching, remove them as a friend or block them.`,
    );
  });

  it("#10475 the three wordings read in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const seconds = arabicDigits(SECONDS);
      expect(watchDelayBadge()).toBe(`${seconds} s behind`);
      expect(watchDelayHint()).toBe(`What you watch runs ${seconds} seconds behind the game.`);
      expect(watchedNote()).toBe(
        `Your friends can always watch your online games, ${seconds} seconds behind. To stop someone watching, remove them as a friend or block them.`,
      );
    } finally {
      restore();
    }
  });

  it("#10475 every language words the note with the number", () => {
    const dir = join(dirname(fileURLToPath(import.meta.url)), "..", "i18n");
    const files = readdirSync(dir).filter((name) => name.endsWith(".json"));
    expect(files.length).toBeGreaterThan(10);
    const fresh =
      "Your friends can always watch your online games, {seconds} seconds behind. To stop someone watching, remove them as a friend or block them.";
    const stale =
      "Your friends can always watch your online games, a few seconds behind. To stop someone watching, remove them as a friend or block them.";
    for (const file of files) {
      const dictionary = JSON.parse(readFileSync(join(dir, file), "utf8")) as Record<string, unknown>;
      expect(Object.hasOwn(dictionary, stale), `${file} still holds the vague note`).toBe(false);
      expect(typeof dictionary[fresh], `${file} misses the note`).toBe("string");
      expect(dictionary[fresh], `${file} words the note with no number`).toContain("{seconds}");
    }
  });
});
