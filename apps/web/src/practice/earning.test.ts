// §14.8, R1303000.

import { describe, expect, it } from "vitest";

import { CATALOG_VERSION } from "@jackioh/cards";
import { LEAN_NEWEST } from "@jackioh/shared";

import { formatNumber } from "../i18n/i18n.ts";
import { earningText, seedRequestOf } from "./earning.ts";
import { PRACTICE_PRESETS } from "./decks.ts";
import type { PracticeStartConfig } from "./protocol.ts";

function config(over: Partial<PracticeStartConfig> = {}): PracticeStartConfig {
  return { seed: "earning-test", difficulty: "medium", humanSeat: "p2", deck: { kind: "random" }, ...over };
}

describe("R1303000 which practice games ask for a server seed", () => {
  it("R1303000 a lesson, a sandbox and aiBanned ask for no seed", () => {
    expect(seedRequestOf(config({ lesson: "basics" }))).toBeNull();
    expect(seedRequestOf(config({ sandbox: true }))).toBeNull();
    expect(seedRequestOf(config({ aiBanned: ["core-001"] }))).toBeNull();
    expect(seedRequestOf(config({ deck: { kind: "preset", id: "no-such-preset" } }))).toBeNull();
  });

  it("R6372000 a random deck asks with its Format pick, All sets leaves it off, and a preset sends none", () => {
    expect(seedRequestOf(config({ format: "classic" }))?.deck).toEqual({ kind: "random", lean: null, format: "classic" });
    expect(seedRequestOf(config({ format: "random", deck: { kind: "random", leanSet: "Classic" } }))?.deck).toEqual({
      kind: "random",
      lean: "Classic",
      format: "random",
    });
    expect(seedRequestOf(config({ format: "all" }))?.deck).toEqual({ kind: "random", lean: null });
    expect(seedRequestOf(config())?.deck).toEqual({ kind: "random", lean: null });
    const preset = PRACTICE_PRESETS[0];
    if (preset === undefined) throw new Error("there is no practice preset");
    expect(seedRequestOf(config({ format: "core", deck: { kind: "preset", id: preset.id } }))?.deck).toEqual({
      kind: "cards",
      cards: [...preset.cards],
    });
  });

  it("R2882000 today's deal asks for no seed: it plays its day's own", () => {
    expect(seedRequestOf(config({ seed: "daily-2026-11-03", dailyDeal: "2026-11-03" }))).toBeNull();
  });

  it("a random deck asks with the set it leans on, R1373's switch read as newest", () => {
    const base = { difficulty: "medium", humanSeat: "p2", catalog: CATALOG_VERSION };
    expect(seedRequestOf(config())).toEqual({ ...base, deck: { kind: "random", lean: null } });
    expect(seedRequestOf(config({ deck: { kind: "random", leanSet: "Classic+" } }))).toEqual({
      ...base,
      deck: { kind: "random", lean: "Classic+" },
    });
    expect(seedRequestOf(config({ deck: { kind: "random", leanNewest: true } }))).toEqual({
      ...base,
      deck: { kind: "random", lean: LEAN_NEWEST },
    });
  });

  it("a preset and a saved deck ask with their cards", () => {
    const preset = PRACTICE_PRESETS[0];
    if (preset === undefined) throw new Error("practice has presets");
    expect(seedRequestOf(config({ humanSeat: "p1", deck: { kind: "preset", id: preset.id } }))).toEqual({
      difficulty: "medium",
      humanSeat: "p1",
      deck: { kind: "cards", cards: [...preset.cards] },
      catalog: CATALOG_VERSION,
    });
    const cards = ["core-001", "core-002"];
    expect(seedRequestOf(config({ deck: { kind: "saved", index: 2, cards, portrait: null } }))?.deck).toEqual({
      kind: "cards",
      cards,
    });
  });
});

describe("what the result dialog says of a claim", () => {
  it("R10807001 a seed for Jlore Jlards is asked at the game's level, and the whole mode names none", () => {
    expect(seedRequestOf(config({ deck: { kind: "jlards", complexity: 1 } }))?.deck).toEqual({ kind: "jlards", complexity: 1 });
    expect(seedRequestOf(config({ deck: { kind: "jlards" } }))?.deck).toEqual({ kind: "jlards" });
  });

  it("earningText words each answer", () => {
    expect(earningText({ kind: "pending" })).toBe("Checking this game on the server…");
    expect(earningText({ kind: "paid", jlore: 10, xp: 42, jloreCapped: false })).toBe("+10 Jlore, +42 XP");
    expect(earningText({ kind: "refused", reason: "result_mismatch" })).toBe(
      "This game earned nothing (its result didn't check out).",
    );
    expect(earningText({ kind: "refused", reason: "a_reason_from_a_newer_server" })).toBe(
      "This game earned nothing (a_reason_from_a_newer_server).",
    );
    expect(earningText({ kind: "unreachable" })).toBe("The server couldn't check this game.");
  });

  it("R1303000 a retried already_claimed reads as already counted, with no amounts", () => {
    const text = earningText({ kind: "refused", reason: "already_claimed", retried: true });
    expect(text).toBe("This game was already counted.");
    expect(text).not.toMatch(/nothing|Jlore|XP|\d/);
    // The first attempt's own `already_claimed`, and every other retried refusal, keep the old words.
    expect(earningText({ kind: "refused", reason: "already_claimed" })).toBe("This game earned nothing (it was claimed already).");
    expect(earningText({ kind: "refused", reason: "expired", retried: true })).toBe(
      "This game earned nothing (it came in too late to count).",
    );
  });

  it("R1303000 paid practice game groups Jlore and XP", () => {
    expect(earningText({ kind: "paid", jlore: 2500, xp: 1234, jloreCapped: false })).toBe(
      `+${formatNumber(2500)} Jlore, +${formatNumber(1234)} XP`,
    );
  });

  it("R1483000 reports the daily cap without hiding the actual payout", () => {
    // The server's `jlore` is already what the cap left.
    expect(earningText({ kind: "paid", jlore: 3, xp: 42, jloreCapped: true })).toBe(
      "+3 Jlore, +42 XP · Daily Jlore reached",
    );
    expect(earningText({ kind: "paid", jlore: 0, xp: 42, jloreCapped: true })).toBe(
      "+0 Jlore, +42 XP · Daily Jlore reached",
    );
    expect(earningText({ kind: "paid", jlore: 5, xp: 42, jloreCapped: false })).not.toContain("Daily Jlore reached");
  });

  it("every refusal the server names (`economy::practice::ClaimRefusal`) is worded", () => {
    const reasons = [
      "economy_off",
      "unknown_seed",
      "already_claimed",
      "expired",
      "does_not_fold",
      "not_finished",
      "voided",
      "result_mismatch",
    ];
    for (const reason of reasons) {
      expect(earningText({ kind: "refused", reason }), reason).not.toBe(`This game earned nothing (${reason}).`);
    }
  });
});
