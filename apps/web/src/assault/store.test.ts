// R4581000–R4581001: the Assault's two device values, their fold and bounded history.

import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { AssaultFile, AssaultRecord } from "@jackioh/run";

import { ASSAULT_ATTEMPT_KEY, ASSAULT_HELD_KEY, ASSAULT_RECORDS_KEY } from "./config.ts";
import { __resetAssaultForTests, useAssault, type Assault, type AssaultLooks } from "./store.ts";
import { CONSTANTS, DAY, RECORD, bindingFixtures, resetBindings, setupOf } from "./test/fixtures.ts";

vi.mock("../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  ...(await import("./test/fixtures.ts")).bindingFixtures,
  catalogVersion: (): string => "test-catalog",
}));

function mount(): { current: Assault } {
  const { result } = renderHook(() => useAssault());
  return { get current() { return result.current; } };
}

function reload(): { current: Assault } {
  cleanup();
  __resetAssaultForTests();
  return mount();
}

function press<T>(verb: () => T): T {
  let result: T | undefined;
  act(() => { result = verb(); });
  return result as T;
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date("2026-11-23T12:00:00Z"));
  window.localStorage.clear();
  __resetAssaultForTests();
  resetBindings();
});

afterEach(() => {
  cleanup();
  __resetAssaultForTests();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

it("R4581000 an attempt of an earlier day plays on its own day", () => {
  const setup = setupOf({ date: "2026-11-22" });
  const file: AssaultFile = { version: "test-catalog", setup, record: { ...RECORD, date: setup.date }, actions: [] };
  window.localStorage.setItem(ASSAULT_ATTEMPT_KEY, JSON.stringify({ v: 1, file }));

  const assault = mount();

  expect(assault.current.day.date).toBe("2026-11-22");
  expect(bindingFixtures.assaultDay).toHaveBeenCalledWith("2026-11-22", expect.anything());
  expect(bindingFixtures.assaultFold).toHaveBeenCalledWith(file, expect.objectContaining({ date: "2026-11-22" }));
});

it("R7047000 a persist the device refuses flags the attempt unkept and play continues", () => {
  const assault = mount();
  expect(assault.current.unkept).toBe(false);
  const spy = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new DOMException("full", "QuotaExceededError");
  });
  expect(press(() => assault.current.start({ date: DAY.date, deck: ["core-001"], source: "dayDeck", startLevel: 1 }))).toBeNull();
  expect(assault.current.state?.phase).toBe("briefing");
  expect(assault.current.unkept).toBe(true);

  // An action is refused the same way and still plays.
  expect(press(() => assault.current.act({ kind: "fight" }))).toBeNull();
  expect(assault.current.state?.phase).toBe("fight");
  expect(assault.current.unkept).toBe(true);

  // A write that lands clears it.
  spy.mockRestore();
  expect(press(() => assault.current.act({ kind: "fightOver", won: true, turns: 3 }))).toBeNull();
  expect(assault.current.unkept).toBe(false);

  // A reload with nothing kept finds no attempt, as the notice said.
  window.localStorage.clear();
  const again = reload();
  expect(again.current.state).toBeNull();
  expect(again.current.unkept).toBe(false);
});

it("R7047000 a refused records write alone raises no notice, and working storage none", () => {
  const assault = mount();
  press(() => assault.current.start({ date: DAY.date, deck: ["core-001"], source: "dayDeck", startLevel: 1 }));
  expect(assault.current.unkept).toBe(false);
  const real = Storage.prototype.setItem;
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (this: Storage, key: string, value: string) {
    if (key === ASSAULT_RECORDS_KEY) throw new DOMException("full", "QuotaExceededError");
    real.call(this, key, value);
  });
  expect(press(() => assault.current.act({ kind: "fight" }))).toBeNull();
  expect(assault.current.unkept).toBe(false);
});

// docs/implicit-states.md H29
it("R7047000 a Continue whose attempt save the device refuses, the hold taken, clears the hold, so a reload deals the won fight again", () => {
  const assault = mount();
  expect(press(() => assault.current.start({ date: DAY.date, deck: ["core-001"], source: "dayDeck", startLevel: 1 }))).toBeNull();
  expect(press(() => assault.current.act({ kind: "fight" }))).toBeNull();
  press(() => assault.current.hold({ kind: "fightOver", won: true, turns: 7 }));
  expect(window.localStorage.getItem(ASSAULT_HELD_KEY)).not.toBeNull();

  // The small hold and the records fit; the attempt's own save, one action longer, does not.
  const real = Storage.prototype.setItem;
  const spy = vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (this: Storage, key: string, value: string) {
    if (key === ASSAULT_ATTEMPT_KEY) throw new DOMException("full", "QuotaExceededError");
    real.call(this, key, value);
  });
  expect(press(() => assault.current.act({ kind: "fightOver", won: true, turns: 7 }))).toBeNull();
  expect(assault.current.state?.phase).toBe("briefing");
  expect(assault.current.state?.level).toBe(2);
  expect(assault.current.unkept).toBe(true);
  expect(window.localStorage.getItem(ASSAULT_HELD_KEY), "the hold is cleared although the save was refused").toBeNull();
  spy.mockRestore();

  // The device still holds the attempt on its fight, with nothing held: the won fight is dealt again.
  const again = reload();
  expect(again.current.state?.phase).toBe("fight");
  expect(again.current.state?.level).toBe(1);
  expect((JSON.parse(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY) ?? "null") as { file: AssaultFile }).file.actions).toEqual([
    { kind: "fight" },
  ]);
  expect(again.current.unkept).toBe(false);
});

// docs/implicit-states.md H30
it("R7047000 an unkept attempt is read again from the device when the Assault page opens again, and the notice stays", () => {
  const assault = mount();
  expect(press(() => assault.current.start({ date: DAY.date, deck: ["core-001"], source: "dayDeck", startLevel: 1 }))).toBeNull();
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new DOMException("full", "QuotaExceededError");
  });
  expect(press(() => assault.current.act({ kind: "fight" }))).toBeNull();
  expect(assault.current.state?.phase).toBe("fight");
  expect(assault.current.unkept).toBe(true);

  // Away from /assault and back, with no reload: the device's last kept attempt replaces the one in memory.
  cleanup();
  const back = mount();
  expect(back.current.state?.phase).toBe("briefing");
  expect(back.current.unkept).toBe(true);
});

it("R4581001 round trip: start, act and reload fold the kept file", () => {
  const assault = mount();
  expect(press(() => assault.current.start({ date: DAY.date, deck: ["core-001"], source: "dayDeck", startLevel: 1 }))).toBeNull();
  expect(press(() => assault.current.act({ kind: "fight" }))).toBeNull();

  const kept = JSON.parse(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY) ?? "null") as { file: AssaultFile };
  expect(kept.file.actions).toEqual([{ kind: "fight" }]);

  const again = reload();
  expect(bindingFixtures.assaultFold).toHaveBeenLastCalledWith(kept.file, expect.objectContaining({ date: DAY.date }));
  expect(again.current.state?.phase).toBe("fight");
});

it("R4581001 a corrupt attempt key and a corrupt records key are ignored", () => {
  window.localStorage.setItem(ASSAULT_ATTEMPT_KEY, "not json");
  window.localStorage.setItem(ASSAULT_RECORDS_KEY, JSON.stringify({ v: 1, days: { [DAY.date]: RECORD } }));

  const assault = mount();

  expect(assault.current.state).toBeNull();
  expect(assault.current.records).toEqual({ [DAY.date]: RECORD });
  expect(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY)).toBeNull();
  expect(window.localStorage.getItem(ASSAULT_RECORDS_KEY)).not.toBeNull();

  cleanup();
  __resetAssaultForTests();
  window.localStorage.clear();
  const setup = setupOf();
  const file: AssaultFile = { version: "test-catalog", setup, record: RECORD, actions: [] };
  window.localStorage.setItem(ASSAULT_ATTEMPT_KEY, JSON.stringify({ v: 1, file, fight: null }));
  window.localStorage.setItem(ASSAULT_RECORDS_KEY, JSON.stringify({ v: 999, days: {} }));

  const again = mount();
  expect(again.current.state?.phase).toBe("briefing");
  expect(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY)).not.toBeNull();
  expect(again.current.records).toEqual({ [DAY.date]: RECORD });
});

it("R4733000 a held won report applies on load, once", () => {
  const assault = mount();
  expect(press(() => assault.current.start({ date: DAY.date, deck: ["core-001"], source: "dayDeck", startLevel: 1 }))).toBeNull();
  expect(press(() => assault.current.act({ kind: "fight" }))).toBeNull();
  expect(assault.current.state?.phase).toBe("fight");

  press(() => assault.current.hold({ kind: "fightOver", won: true, turns: 7 }));
  expect(JSON.parse(window.localStorage.getItem(ASSAULT_HELD_KEY) ?? "null")).toEqual({
    attempt: 1,
    level: 1,
    action: { kind: "fightOver", won: true, turns: 7 },
  });

  // A reload applies the held report as Continue would.
  const again = reload();
  expect(again.current.state?.phase).toBe("briefing");
  expect(again.current.state?.level).toBe(2);
  expect(window.localStorage.getItem(ASSAULT_HELD_KEY)).toBeNull();
  expect((JSON.parse(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY) ?? "null") as { file: AssaultFile }).file.actions).toEqual([
    { kind: "fight" },
    { kind: "fightOver", won: true, turns: 7 },
  ]);

  const third = reload();
  expect(third.current.state?.phase).toBe("briefing");
  expect((JSON.parse(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY) ?? "null") as { file: AssaultFile }).file.actions).toHaveLength(2);
});

it("R4733000 a held lost report ends the attempt as after Continue", () => {
  const assault = mount();
  expect(press(() => assault.current.start({ date: DAY.date, deck: ["core-001"], source: "dayDeck", startLevel: 1 }))).toBeNull();
  expect(press(() => assault.current.act({ kind: "fight" }))).toBeNull();
  press(() => assault.current.hold({ kind: "fightOver", won: false, turns: 3 }));

  const again = reload();
  expect(again.current.state?.phase).toBe("lost");
  expect(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY)).toBeNull();
  expect(window.localStorage.getItem(ASSAULT_HELD_KEY)).toBeNull();

  expect(reload().current.state).toBeNull();
});

it("R4733000 a held report the attempt refuses is dropped and the fight is dealt fresh", () => {
  const assault = mount();
  expect(press(() => assault.current.start({ date: DAY.date, deck: ["core-001"], source: "dayDeck", startLevel: 1 }))).toBeNull();
  expect(press(() => assault.current.act({ kind: "fight" }))).toBeNull();
  press(() => assault.current.hold({ kind: "fightOver", won: true, turns: 7 }));

  // A refused hold is dropped and the fight still stands.
  bindingFixtures.assaultReduce.mockReturnValueOnce({ error: "there is no fight to report" });
  const again = reload();
  expect(again.current.state?.phase).toBe("fight");
  expect(window.localStorage.getItem(ASSAULT_HELD_KEY)).toBeNull();
  expect((JSON.parse(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY) ?? "null") as { file: AssaultFile }).file.actions).toEqual([
    { kind: "fight" },
  ]);
});

it("R4733000 Continue clears the hold, so a reload after it applies nothing more", () => {
  const assault = mount();
  expect(press(() => assault.current.start({ date: DAY.date, deck: ["core-001"], source: "dayDeck", startLevel: 1 }))).toBeNull();
  expect(press(() => assault.current.act({ kind: "fight" }))).toBeNull();
  press(() => assault.current.hold({ kind: "fightOver", won: true, turns: 7 }));

  expect(press(() => assault.current.act({ kind: "fightOver", won: true, turns: 7 }))).toBeNull();
  expect(window.localStorage.getItem(ASSAULT_HELD_KEY)).toBeNull();

  const again = reload();
  expect(again.current.state?.phase).toBe("briefing");
  expect((JSON.parse(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY) ?? "null") as { file: AssaultFile }).file.actions).toHaveLength(2);
});

// A kept attempt from before the hold key: the R4581001 reload tests above still pass without it.

it("R4581001 the records keep the last history_weeks dates", () => {
  const days: Record<string, AssaultRecord> = {};
  for (let day = 1; day <= CONSTANTS.historyWeeks + 3; day += 1) {
    const date = `2026-11-${String(day).padStart(2, "0")}`;
    days[date] = { ...RECORD, date };
  }
  window.localStorage.setItem(ASSAULT_RECORDS_KEY, JSON.stringify({ v: 1, days }));

  const assault = mount();
  const kept = Object.keys(assault.current.records);

  expect(kept).toHaveLength(CONSTANTS.historyWeeks);
  expect(kept[0]).toBe("2026-11-04");
  expect(Object.keys((JSON.parse(window.localStorage.getItem(ASSAULT_RECORDS_KEY) ?? "null") as { days: object }).days)).toEqual(kept);
});

describe("reopening the Assault page", () => {
  function begin(assault: { current: Assault }): void {
    expect(press(() => assault.current.start({ date: DAY.date, deck: ["core-001"], source: "dayDeck", startLevel: 1 }))).toBeNull();
  }

  function playToLost(assault: { current: Assault }): void {
    begin(assault);
    expect(press(() => assault.current.act({ kind: "fight" }))).toBeNull();
    expect(press(() => assault.current.act({ kind: "fightOver", won: false, turns: 3 }))).toBeNull();
    expect(assault.current.state?.phase).toBe("lost");
    expect(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY)).toBeNull();
  }

  function otherTabRecords(record: AssaultRecord): void {
    window.localStorage.setItem(ASSAULT_RECORDS_KEY, JSON.stringify({ v: 1, days: { [DAY.date]: record } }));
  }

  function storedRecord(): unknown {
    return (JSON.parse(window.localStorage.getItem(ASSAULT_RECORDS_KEY) ?? "null") as { days: Record<string, unknown> }).days[DAY.date];
  }

  function storedFile(): AssaultFile {
    return (JSON.parse(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY) ?? "null") as { file: AssaultFile }).file;
  }

  it("reads the device again, so another tab's attempts and checkpoints are not written over", () => {
    mount();
    cleanup();
    otherTabRecords({ ...RECORD, best: 3, attempts: 4 });

    const assault = mount();
    expect(assault.current.state).toBeNull();
    expect(assault.current.records[DAY.date]?.attempts).toBe(4);

    begin(assault);
    expect(storedRecord()).toEqual({ ...RECORD, best: 3, attempts: 5 });
    expect(storedFile().setup.attempt).toBe(5);
  });

  it("applies the held report of an attempt another tab left open, and refuses a start over it", () => {
    mount();
    cleanup();
    const file: AssaultFile = { version: "test-catalog", setup: setupOf(), record: RECORD, actions: [{ kind: "fight" }] };
    window.localStorage.setItem(ASSAULT_ATTEMPT_KEY, JSON.stringify({ v: 1, file }));
    window.localStorage.setItem(
      ASSAULT_HELD_KEY,
      JSON.stringify({ attempt: 1, level: 1, action: { kind: "fightOver", won: true, turns: 7 } }),
    );

    const assault = mount();
    expect(assault.current.state?.phase).toBe("briefing");
    expect(assault.current.state?.level).toBe(2);
    expect(window.localStorage.getItem(ASSAULT_HELD_KEY)).toBeNull();
    expect(storedFile().actions).toHaveLength(2);

    expect(press(() => assault.current.start({ date: DAY.date, deck: ["core-001"], source: "dayDeck", startLevel: 1 }))).not.toBeNull();
    expect(storedFile().actions).toHaveLength(2);
  });

  it("keeps a finished attempt this tab still shows, over another tab's newer records", () => {
    const assault = mount();
    playToLost(assault);
    cleanup();
    otherTabRecords({ ...RECORD, attempts: 4 });

    const again = mount();
    expect(again.current.state?.phase).toBe("lost");
    expect(again.current.record.attempts).toBe(4);

    expect(press(() => again.current.tryAgain())).toBeNull();
    expect(storedFile().setup.attempt).toBe(5);
    expect(storedFile().setup.startLevel).toBe(2);
    expect(storedRecord()).toEqual({ ...RECORD, attempts: 5 });
    expect(again.current.state?.phase).toBe("briefing");
  });

  it("shows an attempt another tab started instead of this tab's finished one", () => {
    const assault = mount();
    playToLost(assault);
    cleanup();
    const file: AssaultFile = { version: "test-catalog", setup: setupOf({ attempt: 5 }), record: RECORD, actions: [] };
    window.localStorage.setItem(ASSAULT_ATTEMPT_KEY, JSON.stringify({ v: 1, file }));

    const again = mount();
    expect(again.current.state?.phase).toBe("briefing");
    expect(again.current.state?.setup.attempt).toBe(5);
  });

  it("reads the device once on the first mount", () => {
    const file: AssaultFile = { version: "test-catalog", setup: setupOf(), record: RECORD, actions: [] };
    window.localStorage.setItem(ASSAULT_ATTEMPT_KEY, JSON.stringify({ v: 1, file }));

    mount();

    expect(bindingFixtures.assaultFold).toHaveBeenCalledTimes(1);
  });

  it("keeps a finished attempt when another tab's write fires a storage event", () => {
    const assault = mount();
    playToLost(assault);

    act(() => {
      window.dispatchEvent(new StorageEvent("storage", { key: ASSAULT_RECORDS_KEY }));
    });

    expect(assault.current.state?.phase).toBe("lost");
  });
});

// #5005: the Assault's attempt as docs/implicit-states.md §16 maps it.

// R9498000: the week, Monday to Sunday, is what the store deals. 2026-11-23 is a Monday.

const WEDNESDAY = "2026-11-25";
const SUNDAY_NOON = "2026-11-29T12:00:00Z";
const NEXT_MONDAY = "2026-11-30";

function beginOn(assault: { current: Assault }, date: string, startLevel = 1): void {
  expect(press(() => assault.current.start({ date, deck: ["core-001"], source: "dayDeck", startLevel }))).toBeNull();
}

function winFight(assault: { current: Assault }): void {
  expect(press(() => assault.current.act({ kind: "fight" }))).toBeNull();
  expect(press(() => assault.current.act({ kind: "fightOver", won: true, turns: 3 }))).toBeNull();
}

it("R9498000 two days of one week share the tower, the deck's date and the record, and the next Monday starts empty", () => {
  const assault = mount();
  beginOn(assault, DAY.date);
  expect(press(() => assault.current.act({ kind: "abandon" }))).toBeNull();

  vi.setSystemTime(new Date("2026-11-26T12:00:00Z"));
  const thursday = reload();
  expect(thursday.current.day.date).toBe(DAY.date);
  expect(thursday.current.record).toEqual({ date: DAY.date, best: 0, checkpoints: [], attempts: 1, repelledOn: null });
  beginOn(thursday, DAY.date);
  expect(thursday.current.record.attempts).toBe(2);
  expect(press(() => thursday.current.act({ kind: "abandon" }))).toBeNull();
  expect(press(() => thursday.current.tryAgain())).toBeNull();
  expect(bindingFixtures.assaultDayDeck).toHaveBeenLastCalledWith(DAY.date);
  expect(thursday.current.state?.setup).toMatchObject({ date: DAY.date, attempt: 3 });
  expect(press(() => thursday.current.act({ kind: "abandon" }))).toBeNull();

  vi.setSystemTime(new Date(`${NEXT_MONDAY}T00:00:00Z`));
  const next = reload();
  expect(next.current.day.date).toBe(NEXT_MONDAY);
  expect(next.current.record).toEqual({ date: NEXT_MONDAY, best: 0, checkpoints: [], attempts: 0, repelledOn: null });
  expect(next.current.records[DAY.date]?.attempts).toBe(3);
});

it("R9498000 a checkpoint reached on Monday starts an attempt on Sunday, and not in the next week", () => {
  const assault = mount();
  beginOn(assault, DAY.date);
  winFight(assault);
  winFight(assault);
  expect(assault.current.record.checkpoints).toEqual([2]);

  vi.setSystemTime(new Date(SUNDAY_NOON));
  const sunday = reload();
  expect(sunday.current.record.checkpoints).toEqual([2]);
  beginOn(sunday, DAY.date, 2);
  expect(bindingFixtures.assaultCreate).toHaveBeenLastCalledWith(
    expect.objectContaining({ date: DAY.date, startLevel: 2 }),
    expect.objectContaining({ date: DAY.date, checkpoints: [2] }),
    expect.objectContaining({ date: DAY.date }),
  );
  expect(press(() => sunday.current.act({ kind: "abandon" }))).toBeNull();

  vi.setSystemTime(new Date(`${NEXT_MONDAY}T12:00:00Z`));
  const next = reload();
  expect(next.current.record.checkpoints).toEqual([]);
  expect(press(() => next.current.start({ date: NEXT_MONDAY, deck: ["core-001"], source: "dayDeck", startLevel: 1 }))).toBeNull();
  expect(bindingFixtures.assaultCreate).toHaveBeenLastCalledWith(
    expect.objectContaining({ date: NEXT_MONDAY, startLevel: 1, attempt: 1 }),
    expect.objectContaining({ date: NEXT_MONDAY, checkpoints: [] }),
    expect.objectContaining({ date: NEXT_MONDAY }),
  );
});

it("R9498000 an attempt and records the daily version kept on a Wednesday load, finish and stay in the history", () => {
  const setup = setupOf({ date: WEDNESDAY, attempt: 3 });
  const kept = { ...RECORD, date: WEDNESDAY };
  const file: AssaultFile = { version: "test-catalog", setup, record: kept, actions: [] };
  const earlier = { ...RECORD, date: "2026-11-24" };
  window.localStorage.setItem(ASSAULT_ATTEMPT_KEY, JSON.stringify({ v: 1, file }));
  window.localStorage.setItem(ASSAULT_RECORDS_KEY, JSON.stringify({ v: 1, days: { [earlier.date]: earlier, [WEDNESDAY]: kept } }));
  vi.setSystemTime(new Date("2026-11-26T12:00:00Z"));

  const assault = mount();
  expect(assault.current.day.date).toBe(WEDNESDAY);
  expect(assault.current.state?.phase).toBe("briefing");
  winFight(assault);
  expect(press(() => assault.current.act({ kind: "abandon" }))).toBeNull();
  expect(assault.current.record).toMatchObject({ date: WEDNESDAY, attempts: 3 });

  press(() => assault.current.dismiss());
  expect(assault.current.day.date).toBe(DAY.date);
  expect(assault.current.record.attempts).toBe(0);
  expect(Object.keys(assault.current.records).sort()).toEqual([earlier.date, WEDNESDAY]);
});

it("R4581000 a start sent from a screen left open past the week's turn is refused and shows the new week", () => {
  vi.setSystemTime(new Date("2026-11-29T23:59:00Z"));
  const assault = mount();
  expect(assault.current.day.date).toBe(DAY.date);

  // The open screen's Start still names last week.
  vi.setSystemTime(new Date(`${NEXT_MONDAY}T00:01:00Z`));
  const refused = press(() => assault.current.start({ date: DAY.date, deck: ["core-001"], source: "dayDeck", startLevel: 1 }));

  expect(refused?.say()).toBe("A new week's Assault has begun. Look it over and start again.");
  expect(assault.current.day.date).toBe(NEXT_MONDAY);
  expect(assault.current.state).toBeNull();
  expect(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY)).toBeNull();
  expect(bindingFixtures.assaultCreate).not.toHaveBeenCalled();

  beginOn(assault, NEXT_MONDAY);
  expect(assault.current.state?.setup.date).toBe(NEXT_MONDAY);
});

it("R4581000 an attempt left open over Sunday midnight plays on its own week and counts in its record", () => {
  vi.setSystemTime(new Date("2026-11-29T23:59:00Z"));
  const assault = mount();
  beginOn(assault, DAY.date);

  vi.setSystemTime(new Date(`${NEXT_MONDAY}T00:01:00Z`));
  const after = reload();
  expect(after.current.day.date).toBe(DAY.date);
  winFight(after);
  expect(press(() => after.current.act({ kind: "abandon" }))).toBeNull();
  expect(after.current.records[DAY.date]).toMatchObject({ attempts: 1, best: 1 });
  expect(after.current.records[NEXT_MONDAY]).toBeUndefined();

  press(() => after.current.dismiss());
  expect(after.current.day.date).toBe(NEXT_MONDAY);
  expect(after.current.record).toEqual({ date: NEXT_MONDAY, best: 0, checkpoints: [], attempts: 0, repelledOn: null });
});

it("R4581001 a record no attempt could make, a best past the last level or a checkpoint that is none, reads as absent", () => {
  const recordsWith = (record: AssaultRecord): string => JSON.stringify({ v: 1, days: { [DAY.date]: record } });

  // A best above the last level, a checkpoint past it, or one in range that is no checkpoint, is no record an
  // attempt could have made.
  const notACheckpoint = CONSTANTS.levels - 1;
  expect(CONSTANTS.checkpoints).not.toContain(notACheckpoint);
  for (const record of [
    { ...RECORD, best: CONSTANTS.levels + 1 },
    { ...RECORD, checkpoints: [CONSTANTS.levels + 1] },
    { ...RECORD, checkpoints: [notACheckpoint] },
  ]) {
    window.localStorage.setItem(ASSAULT_RECORDS_KEY, recordsWith(record));
    const assault = reload();
    expect(assault.current.records).toEqual({});
    expect(window.localStorage.getItem(ASSAULT_RECORDS_KEY)).toBeNull();
  }

  // An attempt file whose record is out of range is malformed too, and goes on its own.
  const setup = setupOf();
  const file: AssaultFile = { version: "test-catalog", setup, record: { ...RECORD, best: CONSTANTS.levels + 1 }, actions: [] };
  window.localStorage.setItem(ASSAULT_ATTEMPT_KEY, JSON.stringify({ v: 1, file }));
  window.localStorage.setItem(ASSAULT_RECORDS_KEY, recordsWith(RECORD));
  const assault = reload();
  expect(assault.current.state).toBeNull();
  expect(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY)).toBeNull();
  expect(assault.current.records).toEqual({ [DAY.date]: RECORD });

  const top = { ...RECORD, best: CONSTANTS.levels, checkpoints: [...CONSTANTS.checkpoints] };
  window.localStorage.setItem(ASSAULT_RECORDS_KEY, recordsWith(top));
  expect(reload().current.records).toEqual({ [DAY.date]: top });
});

it("an attempt whose catalog version the build no longer carries is dropped and its day's record kept", () => {
  const setup = setupOf();
  const file: AssaultFile = { version: "a-catalog-gone", setup, record: RECORD, actions: [{ kind: "fight" }] };
  window.localStorage.setItem(ASSAULT_ATTEMPT_KEY, JSON.stringify({ v: 1, file }));
  window.localStorage.setItem(ASSAULT_RECORDS_KEY, JSON.stringify({ v: 1, days: { [DAY.date]: RECORD } }));
  window.localStorage.setItem(ASSAULT_HELD_KEY, JSON.stringify({ attempt: 1, level: 1, action: { kind: "fightOver", won: true, turns: 7 } }));
  bindingFixtures.assaultContentAt.mockReturnValue(null);

  const assault = mount();

  expect(bindingFixtures.assaultContentAt).toHaveBeenCalledWith("a-catalog-gone");
  expect(bindingFixtures.assaultFold).not.toHaveBeenCalled();
  expect(assault.current.state).toBeNull();
  expect(assault.current.day.date).toBe(DAY.date);
  expect(assault.current.records).toEqual({ [DAY.date]: RECORD });
  expect(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY)).toBeNull();
  expect(window.localStorage.getItem(ASSAULT_HELD_KEY)).toBeNull();
  expect(window.localStorage.getItem(ASSAULT_RECORDS_KEY)).not.toBeNull();
});

it("another tab's start, action or hold reloads this tab, and a held report is applied once", () => {
  const assault = mount();
  expect(assault.current.state).toBeNull();
  const fromAnotherTab = (key: string, value: unknown): void => {
    window.localStorage.setItem(key, JSON.stringify(value));
    act(() => { window.dispatchEvent(new StorageEvent("storage", { key })); });
  };
  const setup = setupOf();
  const keptActions = (): unknown =>
    (JSON.parse(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY) ?? "null") as { file: AssaultFile }).file.actions;

  fromAnotherTab(ASSAULT_ATTEMPT_KEY, { v: 1, file: { version: "test-catalog", setup, record: RECORD, actions: [] } });
  expect(assault.current.state?.phase).toBe("briefing");
  fromAnotherTab(ASSAULT_ATTEMPT_KEY, { v: 1, file: { version: "test-catalog", setup, record: RECORD, actions: [{ kind: "fight" }] } });
  expect(assault.current.state?.phase).toBe("fight");

  // Another tab holds the report and closes: this tab applies it and clears the hold.
  fromAnotherTab(ASSAULT_HELD_KEY, { attempt: setup.attempt, level: 1, action: { kind: "fightOver", won: true, turns: 7 } });
  expect(assault.current.state?.phase).toBe("briefing");
  expect(assault.current.state?.level).toBe(2);
  expect(window.localStorage.getItem(ASSAULT_HELD_KEY)).toBeNull();
  expect(keptActions()).toEqual([{ kind: "fight" }, { kind: "fightOver", won: true, turns: 7 }]);

  act(() => { window.dispatchEvent(new StorageEvent("storage", { key: ASSAULT_ATTEMPT_KEY })); });
  expect(assault.current.state?.level).toBe(2);
  expect(keptActions()).toHaveLength(2);

  const folds = bindingFixtures.assaultFold.mock.calls.length;
  act(() => { window.dispatchEvent(new StorageEvent("storage", { key: "jackioh.something-else" })); });
  expect(bindingFixtures.assaultFold.mock.calls.length).toBe(folds);
});

describe("R9486000 a saved deck's looks stay with its attempt", () => {
  const LOOKS: AssaultLooks = {
    portrait: "gary",
    cosmetics: { table: "table-neon-grid", field: null, cardBack: "card-back-gold" },
  };
  const saved = { date: DAY.date, deck: ["core-001"], source: "saved" as const, startLevel: 1, looks: LOOKS };
  const dayDeck = { date: DAY.date, deck: ["core-001"], source: "dayDeck" as const, startLevel: 1 };

  const kept = (): { looks?: unknown } =>
    JSON.parse(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY) ?? "null") as { looks?: unknown };

  it("R9486000 a saved deck's looks last through an action, a reload, a held report and Try again", () => {
    const assault = mount();
    expect(assault.current.looks).toBeNull();
    expect(press(() => assault.current.start(saved))).toBeNull();
    expect(assault.current.looks).toEqual(LOOKS);
    expect(kept().looks).toEqual(LOOKS);

    expect(press(() => assault.current.act({ kind: "fight" }))).toBeNull();
    expect(kept().looks).toEqual(LOOKS);

    const again = reload();
    expect(again.current.looks).toEqual(LOOKS);

    // R4733000: a held won report applies on load, and its write keeps them.
    press(() => again.current.hold({ kind: "fightOver", won: true, turns: 7 }));
    const applied = reload();
    expect(applied.current.state?.level).toBe(2);
    expect(applied.current.looks).toEqual(LOOKS);
    expect(kept().looks).toEqual(LOOKS);

    // A lost attempt keeps none on the device, and another tab's write does not take them from this one.
    expect(press(() => applied.current.act({ kind: "fight" }))).toBeNull();
    expect(press(() => applied.current.act({ kind: "fightOver", won: false, turns: 3 }))).toBeNull();
    expect(applied.current.state?.phase).toBe("lost");
    press(() => window.dispatchEvent(new StorageEvent("storage", { key: ASSAULT_RECORDS_KEY })));
    expect(applied.current.looks).toEqual(LOOKS);
    expect(press(() => applied.current.tryAgain())).toBeNull();
    expect(applied.current.state?.phase).toBe("briefing");
    expect(applied.current.looks).toEqual(LOOKS);
    expect(kept().looks).toEqual(LOOKS);
  });

  it("R9486000 a day-deck attempt after a saved one has no looks", () => {
    const assault = mount();
    expect(press(() => assault.current.start(saved))).toBeNull();
    expect(press(() => assault.current.act({ kind: "abandon" }))).toBeNull();
    // Straight over the finished attempt, and again after leaving its result.
    expect(press(() => assault.current.start(dayDeck))).toBeNull();
    expect(assault.current.looks).toBeNull();
    expect(kept()).not.toHaveProperty("looks");

    expect(press(() => assault.current.act({ kind: "abandon" }))).toBeNull();
    press(() => assault.current.dismiss());
    expect(assault.current.looks).toBeNull();
    expect(press(() => assault.current.start(saved))).toBeNull();
    expect(press(() => assault.current.act({ kind: "abandon" }))).toBeNull();
    press(() => assault.current.dismiss());
    expect(assault.current.looks).toBeNull();
  });

  it("R9486000 an attempt kept with no looks, or damaged ones, still loads and plays on", () => {
    const file: AssaultFile = { version: "test-catalog", setup: setupOf({ source: "saved" }), record: RECORD, actions: [] };
    const damaged: unknown[] = [
      undefined,
      null,
      "gary",
      { portrait: 5, cosmetics: null },
      { portrait: null },
      { portrait: null, cosmetics: "table-neon-grid" },
      { portrait: null, cosmetics: { table: 1, field: null, cardBack: null } },
      { portrait: null, cosmetics: { table: null, field: null } },
    ];
    for (const looks of damaged) {
      cleanup();
      __resetAssaultForTests();
      window.localStorage.clear();
      window.localStorage.setItem(ASSAULT_ATTEMPT_KEY, JSON.stringify({ v: 1, file, looks }));

      const assault = mount();

      expect(assault.current.state?.phase, JSON.stringify(looks)).toBe("briefing");
      expect(assault.current.looks, JSON.stringify(looks)).toBeNull();
      expect(press(() => assault.current.act({ kind: "fight" }))).toBeNull();
      expect(assault.current.state?.phase).toBe("fight");
      expect(kept()).not.toHaveProperty("looks");
    }
  });
});
