// The one helper behind the turn banner's fallback words (turnBannerWords.ts): one
// case per banner cause, in English, plus that it reads the locale at call time.

import { afterEach, describe, expect, it } from "vitest";

import { FX_TEXT } from "../fx/constants.ts";
import { resetLocaleForTests, setLocale, t } from "../i18n/i18n.ts";
import { turnBannerWords } from "./turnBannerWords.ts";

afterEach(resetLocaleForTests);

describe("turnBannerWords", () => {
  it("says No moves left for an auto-ended turn", () => {
    expect(turnBannerWords({ kind: "autoEnded" })).toBe(FX_TEXT.autoEnded);
  });

  it("says Turn cut short for a cut-short turn", () => {
    expect(turnBannerWords({ kind: "turnCutShort" })).toBe(FX_TEXT.turnCutShort);
  });

  it("says The AI takes the turn for autopilot", () => {
    expect(turnBannerWords({ kind: "autopilot" })).toBe(FX_TEXT.autopilot);
  });

  it("says Loop stopped for a loop-capped turn", () => {
    expect(turnBannerWords({ kind: "loopCapped" })).toBe(FX_TEXT.loopCapped);
  });

  it("says Your turn and Opponent's turn for a starting turn", () => {
    expect(turnBannerWords({ kind: "started", mine: true, extra: false })).toBe(FX_TEXT.yourTurn);
    expect(turnBannerWords({ kind: "started", mine: false, extra: false })).toBe(FX_TEXT.opponentTurn);
  });

  it("R845 says Your extra turn and Opponent's extra turn for a starting extra turn", () => {
    expect(turnBannerWords({ kind: "started", mine: true, extra: true })).toBe(FX_TEXT.yourExtraTurn);
    expect(turnBannerWords({ kind: "started", mine: false, extra: true })).toBe(FX_TEXT.opponentExtraTurn);
  });

  it("reads the locale at call time", async () => {
    await setLocale("zh-CN");
    expect(turnBannerWords({ kind: "autoEnded" })).toBe(t(FX_TEXT.autoEnded));
    expect(t(FX_TEXT.autoEnded)).toBe("无事可做");
  });
});
