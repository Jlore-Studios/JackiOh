// The one helper behind the turn words (turnWords.ts): one case per state, in English,
// plus precedence and that it reads the locale at call time.

import { afterEach, describe, expect, it } from "vitest";

import type { PlayerView } from "@jackioh/shared";

import { resetLocaleForTests, setLocale, t } from "../i18n/i18n.ts";
import { baseView } from "../test/fixtures.ts";
import { turnWords } from "./turnWords.ts";

afterEach(resetLocaleForTests);

function view(over: Partial<PlayerView> = {}): PlayerView {
  return baseView(over);
}

describe("turnWords", () => {
  it("says Game over once the game has a result", () => {
    expect(turnWords(view({ result: { winner: "p2", reason: "concede" } }))).toBe("Game over");
  });

  it("a result wins over the mulligan phase", () => {
    expect(turnWords(view({ result: { winner: "p1", reason: "concede" }, phase: "mulligan" }))).toBe("Game over");
  });

  it("says Mulligan in the mulligan phase", () => {
    expect(turnWords(view({ phase: "mulligan" }))).toBe("Mulligan");
  });

  it("says Your turn when the viewer is active", () => {
    expect(turnWords(view({ viewer: "p1", active: "p1" }))).toBe("Your turn");
  });

  it("says Opponent's turn when the other seat is active", () => {
    expect(turnWords(view({ viewer: "p1", active: "p2" }))).toBe("Opponent's turn");
  });

  it("reads the locale at call time", async () => {
    await setLocale("zh-CN");
    expect(turnWords(view({ viewer: "p1", active: "p1" }))).toBe(t("Your turn"));
    expect(t("Your turn")).toBe("你的回合");
  });
});
