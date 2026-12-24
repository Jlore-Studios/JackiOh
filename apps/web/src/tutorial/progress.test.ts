// tutorial/progress.ts: R294 and R321. It sends nothing (the account's copy is accountSync.ts's, tested there).

import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { TUTORIAL_PROGRESS_KEY, TUTORIAL_PROGRESS_VERSION } from "./config.ts";
import { TUTORIAL_LESSONS, type TutorialLesson } from "./lessons.ts";
import {
  __resetTutorialProgressForTests,
  accountLacks,
  adoptTutorialProgress,
  fieldGuideOf,
  isTutorialHidden,
  lessonLost,
  lessonStatus,
  markFound,
  markLessonComplete,
  markLessonLost,
  mergeTutorialProgress,
  nextLessonToPlay,
  parseTutorialProgress,
  readTutorialProgress,
  setTutorialHidden,
  subscribeTutorialProgress,
  useTutorialProgress,
} from "./progress.ts";
import { lesson } from "../test/lookups.ts";

function stored(): unknown {
  const raw = window.localStorage.getItem(TUTORIAL_PROGRESS_KEY);
  return raw === null ? null : (JSON.parse(raw) as unknown);
}

/** Another tab writes the record; no `storage` event reaches this one. */
function otherTabStores(record: Record<string, unknown>): void {
  window.localStorage.setItem(TUTORIAL_PROGRESS_KEY, JSON.stringify({ v: TUTORIAL_PROGRESS_VERSION, completed: [], ...record }));
}

beforeEach(() => {
  window.localStorage.clear();
  __resetTutorialProgressForTests();
});

afterEach(() => {
  // No vitest globals, so nothing else unmounts a hook, and a listener left on would hide a stale copy.
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  window.localStorage.clear();
  __resetTutorialProgressForTests();
});

describe("R294 tutorial progress is kept on this device", () => {
  it("R294 a won lesson is stored under jackioh.tutorial.v1 as { v: 1, completed } and read back after a reload", () => {
    expect(TUTORIAL_PROGRESS_KEY).toBe("jackioh.tutorial.v1");
    expect(TUTORIAL_PROGRESS_VERSION).toBe(1);
    const first = lesson(1);

    markLessonComplete(first.id);
    expect(stored()).toEqual({ v: 1, completed: [first.id] });

    __resetTutorialProgressForTests();
    expect(readTutorialProgress().completed).toEqual([first.id]);
  });

  it("R294 nothing is sent anywhere: no fetch and no socket while progress is read and written", () => {
    const fetchSpy = vi.fn(() => Promise.reject(new Error("progress needs no server")));
    vi.stubGlobal("fetch", fetchSpy);
    const socketSpy = vi.fn();
    vi.stubGlobal(
      "WebSocket",
      class {
        constructor() {
          socketSpy();
        }
      },
    );

    readTutorialProgress();
    markLessonComplete(lesson(1).id);

    expect(fetchSpy).not.toHaveBeenCalled();
    expect(socketSpy).not.toHaveBeenCalled();
  });

  it("R294 a localStorage that throws reads as no progress, and a refused write keeps the win for the session", () => {
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("site data is blocked");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("site data is blocked");
    });

    expect(readTutorialProgress().completed).toEqual([]);
    expect(() => markLessonComplete(lesson(1).id)).not.toThrow();
    expect(readTutorialProgress().completed).toEqual([lesson(1).id]);
    expect(lessonStatus(readTutorialProgress(), lesson(2))).toBe("unlocked");
  });

  it("R294 a window whose localStorage accessor itself throws still works in memory", () => {
    const descriptor = Object.getOwnPropertyDescriptor(window, "localStorage");
    Object.defineProperty(window, "localStorage", {
      configurable: true,
      get() {
        throw new Error("SecurityError");
      },
    });
    try {
      __resetTutorialProgressForTests();
      expect(readTutorialProgress().completed).toEqual([]);
      markLessonComplete(lesson(1).id);
      expect(readTutorialProgress().completed).toEqual([lesson(1).id]);
    } finally {
      if (descriptor !== undefined) Object.defineProperty(window, "localStorage", descriptor);
      else Reflect.deleteProperty(window, "localStorage");
    }
  });

  it("R294 the unlock order: lesson 1 always, lesson N once lesson N-1 is completed, completed stays completed", () => {
    const [one, two, three, four] = [lesson(1), lesson(2), lesson(3), lesson(4)];
    let progress = readTutorialProgress();
    expect(TUTORIAL_LESSONS.map((each) => lessonStatus(progress, each))).toEqual([
      "unlocked",
      "locked",
      "locked",
      "locked",
      "locked",
    ]);
    expect(nextLessonToPlay(progress)?.id).toBe(one.id);

    progress = markLessonComplete(one.id);
    expect([one, two, three, four].map((each) => lessonStatus(progress, each))).toEqual([
      "completed",
      "unlocked",
      "locked",
      "locked",
    ]);
    expect(nextLessonToPlay(progress)?.id).toBe(two.id);

    // Winning lesson 3 by URL (never unlocked) completes it and opens lesson 4; lesson 2 stays merely open.
    progress = markLessonComplete(three.id);
    expect([one, two, three, four].map((each) => lessonStatus(progress, each))).toEqual([
      "completed",
      "unlocked",
      "completed",
      "unlocked",
    ]);

    const again = markLessonComplete(one.id);
    expect(again).toBe(progress);
    expect(lessonStatus(again, one)).toBe("completed");
  });

  it("R294 the parse is tolerant: wrong shapes and versions are no progress, unknown ids are dropped", () => {
    const first = lesson(1).id;
    const second = lesson(2).id;
    expect(parseTutorialProgress("{not json").completed).toEqual([]);
    expect(parseTutorialProgress(null).completed).toEqual([]);
    expect(parseTutorialProgress([first]).completed).toEqual([]);
    expect(parseTutorialProgress({ completed: [first] }).completed).toEqual([]);
    expect(parseTutorialProgress({ v: 2, completed: [first] }).completed).toEqual([]);
    expect(parseTutorialProgress({ v: 1, completed: first }).completed).toEqual([]);
    expect(parseTutorialProgress({ v: 1, completed: [first, 7, null, "no-such-lesson", first] }).completed).toEqual([
      first,
    ]);
    expect(parseTutorialProgress(JSON.stringify({ v: 1, completed: [second, first] })).completed).toEqual([
      first,
      second,
    ]);

    window.localStorage.setItem(TUTORIAL_PROGRESS_KEY, JSON.stringify({ v: 1, completed: ["ghost", second] }));
    __resetTutorialProgressForTests();
    expect(readTutorialProgress().completed).toEqual([second]);
    expect(lessonStatus(readTutorialProgress(), lesson(3))).toBe("unlocked");
  });

  it("R294 a lesson won in another tab reaches this one through the storage event", () => {
    const { result } = renderHook(() => useTutorialProgress());
    expect(result.current.completed).toEqual([]);

    const value = JSON.stringify({ v: 1, completed: [lesson(1).id] });
    act(() => {
      window.localStorage.setItem(TUTORIAL_PROGRESS_KEY, value);
      window.dispatchEvent(new StorageEvent("storage", { key: TUTORIAL_PROGRESS_KEY, newValue: value }));
    });
    expect(result.current.completed).toEqual([lesson(1).id]);

    // Another key is not ours; a cleared storage (key null) is re-read.
    act(() => {
      window.dispatchEvent(new StorageEvent("storage", { key: "jackioh.settings", newValue: "{}" }));
    });
    expect(result.current.completed).toEqual([lesson(1).id]);
    act(() => {
      window.localStorage.clear();
      window.dispatchEvent(new StorageEvent("storage", { key: null }));
    });
    expect(result.current.completed).toEqual([]);
  });

  it("R294 a lesson won here survives another tab's write made without it", () => {
    const { result } = renderHook(() => useTutorialProgress());
    act(() => {
      markLessonComplete(lesson(1).id);
    });
    const theirs = JSON.stringify({ v: 1, completed: [lesson(2).id] });
    act(() => {
      window.localStorage.setItem(TUTORIAL_PROGRESS_KEY, theirs);
      window.dispatchEvent(new StorageEvent("storage", { key: TUTORIAL_PROGRESS_KEY, newValue: theirs }));
    });

    const both = [lesson(1).id, lesson(2).id];
    expect(result.current.completed).toEqual(both);
    expect(readTutorialProgress().completed).toEqual(both);
    expect(JSON.parse(window.localStorage.getItem(TUTORIAL_PROGRESS_KEY) ?? "null")).toMatchObject({ completed: both });
  });

  it("R294 the hook re-renders on this tab's own win and keeps its snapshot otherwise", () => {
    const { result } = renderHook(() => useTutorialProgress());
    const before = result.current;
    act(() => {
      markLessonComplete("no-such-lesson");
    });
    expect(result.current).toBe(before);
    act(() => {
      markLessonComplete(lesson(1).id);
    });
    expect(result.current.completed).toEqual([lesson(1).id]);
  });
});

describe("R294 a write or a reopened list starts from what another tab stored, with no storage event", () => {
  it("R294 with nothing listening, a lesson won in another tab after this tab's first read survives a win here", () => {
    const [one, two, three] = [lesson(1).id, lesson(2).id, lesson(3).id];
    expect(readTutorialProgress().completed).toEqual([]);
    otherTabStores({ completed: [one, two] });

    expect(markLessonComplete(three).completed).toEqual([one, two, three]);
    expect(stored()).toEqual({ v: 1, completed: [one, two, three] });
  });

  it("R294 R2205002 R2434002 found entries and conceded lessons another tab stored survive a write here", () => {
    const [one, two, three] = [lesson(1).id, lesson(2).id, lesson(3).id];
    readTutorialProgress();

    otherTabStores({ completed: [one], found: ["mana"], lost: [two] });
    markFound(["cry"]);
    expect(stored()).toEqual({ v: 1, completed: [one], found: ["mana", "cry"], lost: [two] });

    otherTabStores({ completed: [one], found: ["mana", "cry", "trade"], lost: [two] });
    markLessonLost(three);
    expect(stored()).toMatchObject({ completed: [one], lost: [two, three] });
    expect(readTutorialProgress().found).toContain("trade");
  });

  it("R294 R321 a Hide/Show choice and the account's copy join what another tab stored", () => {
    const [one, two, three] = [lesson(1).id, lesson(2).id, lesson(3).id];
    readTutorialProgress();

    otherTabStores({ completed: [one], hiddenChoice: { hidden: true, at: 50_000 } });
    setTutorialHidden(false, 1_000);
    expect(stored()).toEqual({ v: 1, completed: [one], hiddenChoice: { hidden: false, at: 50_001 } });

    otherTabStores({ completed: [one, two] });
    adoptTutorialProgress({ completed: [three], hiddenChoice: null });
    expect(stored()).toEqual({ v: 1, completed: [one, two, three] });
  });

  it("R294 a lesson list opened again shows what another tab stored meanwhile", () => {
    const [one, two] = [lesson(1).id, lesson(2).id];
    renderHook(() => useTutorialProgress()).unmount();
    // A read or a win with no list open keeps a copy that no event updates.
    markLessonComplete(one);
    otherTabStores({ completed: [one, two] });

    const again = renderHook(() => useTutorialProgress());
    expect(again.result.current.completed).toEqual([one, two]);
  });

  it("R294 a write made between the first render and the subscription is seen once subscribed", () => {
    expect(readTutorialProgress().completed).toEqual([]);
    otherTabStores({ completed: [lesson(1).id] });

    const unsubscribe = subscribeTutorialProgress(() => {});
    expect(readTutorialProgress().completed).toEqual([lesson(1).id]);
    unsubscribe();
  });

  it("R294 a write that finds another tab's lesson already stored re-renders the hook", () => {
    const { result } = renderHook(() => useTutorialProgress());
    otherTabStores({ completed: [lesson(1).id] });
    act(() => {
      markLessonComplete(lesson(1).id);
    });
    expect(result.current.completed).toEqual([lesson(1).id]);
  });

  it("R294 progress cleared in another tab is not brought back by the next win", () => {
    markLessonComplete(lesson(1).id);
    window.localStorage.clear();

    markLessonComplete(lesson(2).id);
    expect(stored()).toEqual({ v: 1, completed: [lesson(2).id] });
  });

  it("R294 a win kept in memory by a refused save joins what another tab stored once saving works", () => {
    const [one, two, three] = [lesson(1).id, lesson(2).id, lesson(3).id];
    const refused = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("the quota is full");
    });
    markLessonComplete(one);
    refused.mockRestore();
    otherTabStores({ completed: [two] });

    expect(readTutorialProgress().completed).toEqual([one, two]);
    markLessonComplete(three);
    expect(stored()).toEqual({ v: 1, completed: [one, two, three] });
  });

  it("R294 once another tab's write holds a refused win, a later clear is not undone", () => {
    const [one, two, three] = [lesson(1).id, lesson(2).id, lesson(3).id];
    renderHook(() => useTutorialProgress());
    const refused = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("the quota is full");
    });
    act(() => {
      markLessonComplete(one);
    });
    refused.mockRestore();
    act(() => {
      otherTabStores({ completed: [one, two] });
      const newValue = window.localStorage.getItem(TUTORIAL_PROGRESS_KEY);
      window.dispatchEvent(new StorageEvent("storage", { key: TUTORIAL_PROGRESS_KEY, newValue }));
    });

    window.localStorage.clear();
    act(() => {
      markLessonComplete(three);
    });
    expect(stored()).toEqual({ v: 1, completed: [three] });
  });
});

describe("R321 the device's copy merges with the account's, and never steps backwards", () => {
  it("R321 the merge is the union of completed lessons, in path order, with unknown ids dropped", () => {
    const [one, two, three] = [lesson(1).id, lesson(2).id, lesson(3).id];
    const merged = mergeTutorialProgress(
      { completed: [three, one], hiddenChoice: null },
      { completed: [two, one, "a-lesson-from-a-newer-client"], hiddenChoice: null },
    );
    expect(merged.completed).toEqual([one, two, three]);
    // A copy that has fewer lessons takes none away, whichever side it is on.
    expect(mergeTutorialProgress({ completed: [one, two], hiddenChoice: null }, { completed: [], hiddenChoice: null }).completed).toEqual([one, two]);
    expect(mergeTutorialProgress({ completed: [], hiddenChoice: null }, { completed: [one, two], hiddenChoice: null }).completed).toEqual([one, two]);
  });

  it("R321 the newest Hide/Show choice wins, a tie keeping the device's, and no choice never erases one", () => {
    const hide = { hidden: true, at: 1_000 };
    const show = { hidden: false, at: 2_000 };
    const merge = (a: typeof hide | null, b: typeof hide | null) =>
      mergeTutorialProgress({ completed: [], hiddenChoice: a }, { completed: [], hiddenChoice: b }).hiddenChoice;
    expect(merge(hide, show)).toEqual(show);
    expect(merge(show, hide)).toEqual(show);
    expect(merge(hide, null)).toEqual(hide);
    expect(merge(null, hide)).toEqual(hide);
    expect(merge({ hidden: true, at: 5 }, { hidden: false, at: 5 })).toEqual({ hidden: true, at: 5 });
    // A malformed choice from the other copy is no choice.
    expect(
      mergeTutorialProgress(
        { completed: [], hiddenChoice: hide },
        { completed: [], hiddenChoice: { hidden: "no", at: 9_999 } as unknown as typeof hide },
      ).hiddenChoice,
    ).toEqual(hide);
  });

  it("R321 the account lacks a lesson it does not list, or a later choice that says otherwise — not a later one that agrees", () => {
    const one = lesson(1).id;
    const device = markLessonComplete(one);
    expect(accountLacks({ completed: [], hiddenChoice: null }, device)).toBe(true);
    expect(accountLacks({ completed: [one, "other"], hiddenChoice: null }, device)).toBe(false);

    const hidden = setTutorialHidden(true, 5_000);
    expect(accountLacks({ completed: [one], hiddenChoice: null }, hidden)).toBe(true);
    expect(accountLacks({ completed: [one], hiddenChoice: { hidden: false, at: 4_000 } }, hidden)).toBe(true);
    expect(accountLacks({ completed: [one], hiddenChoice: { hidden: false, at: 6_000 } }, hidden)).toBe(false);
    // Same choice, stamped earlier by a server whose clock is behind this device's: nothing to send.
    expect(accountLacks({ completed: [one], hiddenChoice: { hidden: true, at: 1 } }, hidden)).toBe(false);
  });

  it("R321 adopting the account's copy unions it in, stores it, and a copy with nothing new changes nothing", () => {
    const [one, two] = [lesson(1).id, lesson(2).id];
    const before = markLessonComplete(two);
    const same = adoptTutorialProgress({ completed: [two], hiddenChoice: null });
    expect(same).toBe(before);

    const after = adoptTutorialProgress({ completed: [one], hiddenChoice: { hidden: true, at: 3_000 } });
    expect(after.completed).toEqual([one, two]);
    expect(isTutorialHidden(after)).toBe(true);
    expect(stored()).toEqual({ v: 1, completed: [one, two], hiddenChoice: { hidden: true, at: 3_000 } });

    expect(adoptTutorialProgress({ completed: [], hiddenChoice: { hidden: false, at: 1_000 } })).toBe(after);
  });

  it("R321 a Hide/Show choice is stored with its time, always later than the one it replaces, and read back tolerantly", () => {
    const first = setTutorialHidden(true, 10_000);
    expect(first.hiddenChoice).toEqual({ hidden: true, at: 10_000 });
    expect(stored()).toEqual({ v: 1, completed: [], hiddenChoice: { hidden: true, at: 10_000 } });

    // The clock stepped back: the new choice is still the newer one.
    const second = setTutorialHidden(false, 4_000);
    expect(second.hiddenChoice).toEqual({ hidden: false, at: 10_001 });

    __resetTutorialProgressForTests();
    expect(readTutorialProgress().hiddenChoice).toEqual({ hidden: false, at: 10_001 });
    for (const hiddenChoice of [true, { hidden: 1, at: 2 }, { hidden: true, at: -1 }, { hidden: true, at: 1.5 }, { hidden: true }]) {
      expect(parseTutorialProgress({ v: 1, completed: [], hiddenChoice }).hiddenChoice).toBeNull();
    }
  });
});

describe("R2205003 R2434000 a lesson id from before keeps what the player won", () => {
  it("R2205003 R2434000 a player who won the four lessons before #2434 sees the first four won and the fifth open", () => {
    window.localStorage.setItem(
      TUTORIAL_PROGRESS_KEY,
      JSON.stringify({ v: TUTORIAL_PROGRESS_VERSION, completed: ["basics", "spells", "traps", "advanced"] }),
    );
    const progress = readTutorialProgress();
    expect(progress.completed).toEqual(["basics", "keywords", "casting", "backrow"]);
    expect(TUTORIAL_LESSONS.map((each) => lessonStatus(progress, each))).toEqual(["completed", "completed", "completed", "completed", "unlocked"]);
    expect(nextLessonToPlay(progress)?.id).toBe("finale");
  });

  it("R2434000 each earlier id reads as the lesson in its place on the path, so nothing won is un-won", () => {
    const places: [string[], string[]][] = [
      [["basics", "spells"], ["basics", "keywords"]],
      [["basics", "spells", "traps"], ["basics", "keywords", "casting"]],
      [["advanced"], ["backrow"]],
    ];
    for (const [old, now] of places) {
      expect(parseTutorialProgress({ v: TUTORIAL_PROGRESS_VERSION, completed: old }).completed, old.join()).toEqual(now);
    }
    // A won lesson stays won whatever the account sends back, in either spelling.
    markLessonComplete("keywords");
    adoptTutorialProgress({ completed: ["basics", "spells"], hiddenChoice: null });
    expect(readTutorialProgress().completed).toEqual(["basics", "keywords"]);
  });

  it("R2434000 an account that lists a lesson under its earlier id lacks nothing the device would upload for it", () => {
    const device = mergeTutorialProgress({ completed: ["basics", "keywords"], hiddenChoice: null }, { completed: [], hiddenChoice: null });
    expect(accountLacks({ completed: ["basics", "spells"], hiddenChoice: null }, device)).toBe(false);
    expect(accountLacks({ completed: ["basics"], hiddenChoice: null }, device)).toBe(true);
  });
});

describe("R2434002 a conceded lesson is kept as lost on this device until it is won", () => {
  it("R2434002 a loss is stored beside the lessons, read back, and shown as lost while the lesson stays open", () => {
    markLessonComplete(lesson(1).id);
    markLessonLost(lesson(2).id);
    expect(readTutorialProgress().lost).toEqual([lesson(2).id]);
    expect(stored()).toEqual({ v: TUTORIAL_PROGRESS_VERSION, completed: [lesson(1).id], lost: [lesson(2).id] });
    __resetTutorialProgressForTests();
    const progress = readTutorialProgress();
    expect(lessonLost(progress, lesson(2))).toBe(true);
    expect(lessonStatus(progress, lesson(2))).toBe("unlocked");
    expect(lessonLost(progress, lesson(1))).toBe(false);
  });

  it("R2434002 a win clears the loss, and a loss never un-wins a lesson", () => {
    markLessonLost(lesson(1).id);
    markLessonComplete(lesson(1).id);
    expect(readTutorialProgress().lost).toEqual([]);
    markLessonLost(lesson(1).id);
    expect(readTutorialProgress().lost).toEqual([]);
    expect(readTutorialProgress().completed).toEqual([lesson(1).id]);
  });

  it("R2434002 the account's copy never carries it: adopting the account's keeps the device's loss", () => {
    markLessonLost(lesson(1).id);
    adoptTutorialProgress({ completed: [], hiddenChoice: null });
    expect(readTutorialProgress().lost).toEqual([lesson(1).id]);
  });
});

describe("R2205002 the Field guide is kept on this device", () => {
  it("R2205002 found entries are stored beside the lessons, in the guide's order, unknown ones dropped, and read back", () => {
    markFound(["cry", "mana", "no-such-entry"]);
    markFound(["mana"]);
    expect(readTutorialProgress().found).toEqual(["mana", "cry"]);
    expect(stored()).toEqual({ v: TUTORIAL_PROGRESS_VERSION, completed: [], found: ["mana", "cry"] });
    __resetTutorialProgressForTests();
    expect(readTutorialProgress().found).toEqual(["mana", "cry"]);
  });

  it("R2205002 a record with no found list reads as none, and a lesson won or a choice made keeps what was found", () => {
    window.localStorage.setItem(TUTORIAL_PROGRESS_KEY, JSON.stringify({ v: TUTORIAL_PROGRESS_VERSION, completed: [lesson(1).id] }));
    expect(readTutorialProgress().found).toEqual([]);
    markFound(["mana"]);
    markLessonComplete(lesson(2).id);
    setTutorialHidden(true, 1000);
    expect(readTutorialProgress()).toMatchObject({ completed: [lesson(1).id, lesson(2).id], found: ["mana"] });
  });

  it("R2205002 the account's copy never carries it: adopting the account's keeps the device's found entries", () => {
    markFound(["trade"]);
    adoptTutorialProgress({ completed: [lesson(1).id], hiddenChoice: null });
    expect(readTutorialProgress()).toMatchObject({ completed: [lesson(1).id], found: ["trade"] });
    expect(accountLacks({ completed: [lesson(1).id], hiddenChoice: null }, readTutorialProgress()), "found entries are never sent up").toBe(false);
    expect(mergeTutorialProgress({ completed: [], hiddenChoice: null, found: ["mana"] }, { completed: [], hiddenChoice: null, found: ["cry"] }).found).toEqual([
      "mana",
      "cry",
    ]);
  });

  it("R2205002 the guide shows what was found here and every entry of a lesson won anywhere", () => {
    const won: TutorialLesson = { ...lesson(1), discoveries: ["mana", "trade"] };
    const other: TutorialLesson = { ...lesson(2), discoveries: ["cry"] };
    const lessons = [won, other];
    expect(fieldGuideOf({ completed: [], hiddenChoice: null, found: ["cry"] }, lessons)).toEqual(["cry"]);
    expect(fieldGuideOf({ completed: [won.id], hiddenChoice: null }, lessons)).toEqual(["mana", "trade"]);
    expect(fieldGuideOf({ completed: [won.id], hiddenChoice: null, found: ["cry", "mana"] }, lessons)).toEqual(["mana", "trade", "cry"]);
  });
});
