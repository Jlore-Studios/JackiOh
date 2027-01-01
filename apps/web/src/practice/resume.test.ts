// R668: the setup of the game left in progress, read as untrusted input, and R765: Save and leave.

import { afterEach, describe, expect, it, vi } from "vitest";

import {
  PRACTICE_RESUME_STORAGE_KEY,
  clearPracticeResume,
  readPracticeResumeState,
  writePracticeResume,
} from "./resume.ts";
import type { PracticeStartConfig } from "./protocol.ts";

afterEach(() => {
  vi.restoreAllMocks();
  window.localStorage.clear();
});

const CONFIG: PracticeStartConfig = {
  seed: "abc",
  difficulty: "medium",
  humanSeat: "p2",
  deck: { kind: "saved", index: 2, cards: ["core-001"] },
};

describe("R668 the practice game to resume, on the device", () => {
  it("R668 keeps the setup only (no last board), and clears", () => {
    expect(readPracticeResumeState()?.config ?? null).toBeNull();
    writePracticeResume({ ...CONFIG, lastBoard: [{ defId: "core-008", radiant: false }] });
    expect(readPracticeResumeState()?.config ?? null).toEqual(CONFIG);
    clearPracticeResume();
    expect(readPracticeResumeState()?.config ?? null).toBeNull();
  });

  it("R10041000 keeps the hand of emotes the game was dealt with, and reads one that is no hand as no game", () => {
    const emoteHand: PracticeStartConfig["emoteHand"] = ["greetings", "oops", "threaten", "sob", "fire", "popcorn", "crown", "void-stare"];
    writePracticeResume({ ...CONFIG, emoteHand });
    expect(readPracticeResumeState()?.config ?? null).toEqual({ ...CONFIG, emoteHand });
    window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, JSON.stringify({ ...CONFIG, emoteHand: ["sob"] }));
    expect(readPracticeResumeState()?.config ?? null).toBeNull();
  });

  it("R668 a lesson is never remembered: writing one forgets the free game", () => {
    writePracticeResume(CONFIG);
    writePracticeResume({ ...CONFIG, lesson: "basics" });
    expect(readPracticeResumeState()?.config ?? null).toBeNull();
  });

  it("R668 reads anything malformed as no game", () => {
    for (const raw of [
      "{not json",
      "null",
      JSON.stringify({ ...CONFIG, difficulty: "impossible" }),
      JSON.stringify({ ...CONFIG, humanSeat: "p3" }),
      JSON.stringify({ ...CONFIG, deck: { kind: "saved", index: 1 } }),
      JSON.stringify({ ...CONFIG, lesson: "basics" }),
    ]) {
      window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, raw);
      expect(readPracticeResumeState()?.config ?? null, raw).toBeNull();
    }
  });

  it("R10376000 a game of Jlore Jlards is kept by its choice alone, which names no card", () => {
    const jlards: PracticeStartConfig = { ...CONFIG, deck: { kind: "jlards" } };
    writePracticeResume(jlards);
    expect(readPracticeResumeState()?.config ?? null).toEqual(jlards);
    // R10807001: at its level; one no engine has is no save.
    const basic: PracticeStartConfig = { ...CONFIG, deck: { kind: "jlards", complexity: 1 } };
    writePracticeResume(basic);
    expect(readPracticeResumeState()?.config ?? null).toEqual(basic);
    writePracticeResume({ ...CONFIG, deck: { kind: "jlards", complexity: 9 } });
    expect(readPracticeResumeState()).toBeNull();
  });

  it("R924000 a random deck's pick is kept, a game kept before the picker reads as it was, and a bad pick is malformed", () => {
    const picked: PracticeStartConfig = { ...CONFIG, deck: { kind: "random", leanSet: "Classic" } };
    writePracticeResume(picked);
    expect(readPracticeResumeState()?.config ?? null).toEqual(picked);

    const kept = { ...CONFIG, deck: { kind: "random", leanNewest: true } };
    window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, JSON.stringify(kept));
    expect(readPracticeResumeState()?.config ?? null).toEqual(kept);

    for (const deck of [
      { kind: "random", leanSet: "Boss" },
      { kind: "random", leanSet: true },
      { kind: "random", leanNewest: "yes" },
    ]) {
      window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, JSON.stringify({ ...CONFIG, deck }));
      expect(readPracticeResumeState()?.config ?? null, JSON.stringify(deck)).toBeNull();
    }
  });

  it("R6372000 the format is kept with the setup, and a setup kept before it reads as All sets", () => {
    const picked: PracticeStartConfig = { ...CONFIG, deck: { kind: "random", leanSet: "Classic+" }, format: "classic" };
    writePracticeResume(picked);
    expect(readPracticeResumeState()?.config ?? null).toEqual(picked);
    writePracticeResume({ ...picked, format: "random" });
    expect(readPracticeResumeState()?.config.format).toBe("random");

    // Kept before formats: no field, which is All sets, and a game with none writes none.
    writePracticeResume(CONFIG);
    expect(JSON.parse(window.localStorage.getItem(PRACTICE_RESUME_STORAGE_KEY) ?? "null")).not.toHaveProperty("format");
    expect(readPracticeResumeState()?.config.format).toBeUndefined();

    for (const format of ["epic", 3, null, true]) {
      window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, JSON.stringify({ ...picked, format }));
      expect(readPracticeResumeState()?.config ?? null, JSON.stringify(format)).toBeNull();
    }
  });

  it("R923000 a sandbox game is kept as one, and a sandbox flag that is not true is malformed", () => {
    writePracticeResume({ ...CONFIG, sandbox: true });
    expect(readPracticeResumeState()?.config ?? null).toEqual({ ...CONFIG, sandbox: true });
    writePracticeResume(CONFIG);
    expect(readPracticeResumeState()?.config ?? null, "a game that is no sandbox keeps no flag").toEqual(CONFIG);
    window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, JSON.stringify({ ...CONFIG, sandbox: false }));
    expect(readPracticeResumeState()?.config ?? null).toBeNull();
  });

  it("R1303001 a game on a server seed is kept as one, so its end is claimed after a reload, and a flag that is not true is malformed", () => {
    writePracticeResume({ ...CONFIG, earning: true, lastBoard: [{ defId: "core-008", radiant: false }] });
    expect(readPracticeResumeState()?.config ?? null).toEqual({ ...CONFIG, earning: true });
    writePracticeResume(CONFIG);
    expect(readPracticeResumeState()?.config ?? null, "a game on no server seed keeps no flag").toEqual(CONFIG);
    window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, JSON.stringify({ ...CONFIG, earning: false }));
    expect(readPracticeResumeState()?.config ?? null).toBeNull();
  });

  it("R2882000 today's deal is kept as one, and a day that is not a string is malformed", () => {
    writePracticeResume({ ...CONFIG, dailyDeal: "2026-11-03" });
    expect(readPracticeResumeState()?.config ?? null).toEqual({ ...CONFIG, dailyDeal: "2026-11-03" });
    writePracticeResume(CONFIG);
    expect(readPracticeResumeState()?.config ?? null, "a game that is no daily deal keeps no day").toEqual(CONFIG);
    window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, JSON.stringify({ ...CONFIG, dailyDeal: 3 }));
    expect(readPracticeResumeState()?.config ?? null).toBeNull();
  });

  it("R3976000 a game is kept with its portraits, and portraits naming an unknown one are malformed", () => {
    writePracticeResume({ ...CONFIG, portraits: { p1: "gary", p2: "shredder" } });
    expect(readPracticeResumeState()?.config ?? null).toEqual({ ...CONFIG, portraits: { p1: "gary", p2: "shredder" } });
    writePracticeResume(CONFIG);
    expect(readPracticeResumeState()?.config ?? null, "a game kept before its portraits were dealt with it keeps none").toEqual(CONFIG);
    for (const portraits of [{ p1: "gary", p2: "nobody" }, { p1: "gary" }, ["gary", "shredder"], "gary", null]) {
      window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, JSON.stringify({ ...CONFIG, portraits }));
      expect(readPracticeResumeState()?.config ?? null, JSON.stringify(portraits)).toBeNull();
    }
  });

  it("R765 keeps where the player left the game: in it, or with Save and leave", () => {
    writePracticeResume(CONFIG);
    expect(readPracticeResumeState()).toEqual({ config: CONFIG, saved: false });
    writePracticeResume(CONFIG, { saved: true });
    expect(readPracticeResumeState()).toEqual({ config: CONFIG, saved: true });
    // A resume names the game, never where it was left.
    expect(readPracticeResumeState()?.config ?? null).toEqual(CONFIG);
    writePracticeResume(CONFIG);
    expect(readPracticeResumeState()).toEqual({ config: CONFIG, saved: false });
    writePracticeResume({ ...CONFIG, lesson: "basics" }, { saved: true });
    expect(readPracticeResumeState()).toBeNull();
  });

  it("R765 a game kept before R765 carries no flag and reads as one the player was in (R668)", () => {
    window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, JSON.stringify(CONFIG));
    expect(readPracticeResumeState()).toEqual({ config: CONFIG, saved: false });
  });

  it("R765 a flag that is not true or false is malformed: no game", () => {
    for (const saved of ["yes", 1, null]) {
      window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, JSON.stringify({ ...CONFIG, saved }));
      expect(readPracticeResumeState(), String(saved)).toBeNull();
    }
  });

  it("R6915000 writePracticeResume says whether the game was kept", () => {
    expect(writePracticeResume(CONFIG)).toBe(true);
    expect(writePracticeResume(CONFIG, { saved: true })).toBe(true);
    expect(readPracticeResumeState()).toEqual({ config: CONFIG, saved: true });

    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    expect(writePracticeResume(CONFIG, { saved: true })).toBe(false);
    vi.restoreAllMocks();

    const descriptor = Object.getOwnPropertyDescriptor(window, "localStorage");
    Object.defineProperty(window, "localStorage", {
      configurable: true,
      get() {
        throw new Error("SecurityError");
      },
    });
    try {
      expect(writePracticeResume(CONFIG, { saved: true })).toBe(false);
    } finally {
      if (descriptor !== undefined) Object.defineProperty(window, "localStorage", descriptor);
      else Reflect.deleteProperty(window, "localStorage");
    }

    // A lesson was never asked to be kept: clearing it is no failure.
    expect(writePracticeResume({ ...CONFIG, lesson: "basics" }, { saved: true })).toBe(true);
    expect(readPracticeResumeState()).toBeNull();
  });

  it("R6915000 a failed write leaves no older entry, so a reload reads null", () => {
    writePracticeResume(CONFIG, { saved: true });
    expect(readPracticeResumeState()).not.toBeNull();
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    expect(writePracticeResume(CONFIG, { saved: true })).toBe(false);
    expect(window.localStorage.getItem(PRACTICE_RESUME_STORAGE_KEY)).toBeNull();
    expect(readPracticeResumeState()).toBeNull();
  });

  it("#8252 JSON that is no object, or an object of no setup, is no game", () => {
    for (const raw of ["5", '"x"', "true", "[]", "{}", JSON.stringify([CONFIG])]) {
      window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, raw);
      expect(readPracticeResumeState(), raw).toBeNull();
    }
  });

  it("R668 storage that throws is no game, and a refused write throws nothing", () => {
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    expect(() => {
      writePracticeResume(CONFIG);
    }).not.toThrow();
    expect(readPracticeResumeState()?.config ?? null).toBeNull();
  });
});
