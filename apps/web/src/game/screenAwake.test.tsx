// R9562000: the screen wake lock's hook, over `test/wakeLock.ts`'s stub, and which screens call it.

import { readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { resetVisibility, setVisibility } from "../test/setup.ts";
import { files } from "../test/sourceFiles.ts";
import { restoreWakeLock, stubWakeLock } from "../test/wakeLock.ts";
import { useScreenAwake } from "./screenAwake.ts";

const SRC = join(dirname(fileURLToPath(import.meta.url)), "..");

/** Lets every answered request and rejected release run. */
async function answered(): Promise<void> {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

function show(state: "hidden" | "visible"): void {
  act(() => {
    setVisibility(state);
  });
}

function awake(on = true) {
  return renderHook((props: { on: boolean }) => useScreenAwake(props.on), { initialProps: { on } });
}

afterEach(() => {
  cleanup();
  restoreWakeLock();
  resetVisibility();
});

describe("R9562000 the screen wake lock", () => {
  it("R9562000 asks once while on, and releases when turned off or unmounted", async () => {
    const lock = stubWakeLock();
    const off = awake(false);
    await answered();
    expect(lock.requests()).toBe(0);

    off.rerender({ on: true });
    await answered();
    off.rerender({ on: true });
    expect(lock.requests()).toBe(1);
    expect(lock.live()).toBe(1);
    off.rerender({ on: false });
    expect(lock.live()).toBe(0);
    off.unmount();

    const gone = awake();
    await answered();
    expect(lock.live()).toBe(1);
    gone.unmount();
    expect(lock.live()).toBe(0);
    expect(lock.requests()).toBe(2);
  });

  it("R9562000 showing the page asks again while on, and not after it was turned off", async () => {
    const lock = stubWakeLock();
    const hook = awake();
    await answered();
    show("hidden");
    expect(lock.live()).toBe(0);
    expect(lock.requests()).toBe(1);
    show("visible");
    await answered();
    expect(lock.requests()).toBe(2);
    expect(lock.live()).toBe(1);

    hook.rerender({ on: false });
    show("hidden");
    show("visible");
    await answered();
    expect(lock.requests()).toBe(2);
    expect(lock.live()).toBe(0);
  });

  it("R9562000 a page shown while its lock is still held asks for no second one", async () => {
    const lock = stubWakeLock();
    awake();
    await answered();
    show("visible");
    await answered();
    expect(lock.requests()).toBe(1);
    expect(lock.live()).toBe(1);
  });

  it("R9562000 a page that opens hidden asks once it shows", async () => {
    const lock = stubWakeLock();
    show("hidden");
    awake();
    await answered();
    expect(lock.requests()).toBe(0);
    show("visible");
    await answered();
    expect(lock.requests()).toBe(1);
    expect(lock.live()).toBe(1);
  });

  it.each(["reject", "grant"] as const)(
    "R9562000 a request still out when the page hid and showed again leaves one lock held, whatever it answers (%s)",
    async (late) => {
      const lock = stubWakeLock();
      lock.answer("wait");
      const hook = awake();
      show("hidden");
      show("visible");
      expect(lock.requests()).toBe(2);
      lock[late]();
      await answered();
      // The first ask's answer neither ends the second nor keeps a lock of its own.
      show("visible");
      expect(lock.requests()).toBe(2);
      lock.grant();
      await answered();
      expect(lock.live()).toBe(1);
      hook.unmount();
      expect(lock.live()).toBe(0);
    },
  );

  it("R9562000 a lock granted after the screen was left is released at once", async () => {
    const lock = stubWakeLock();
    lock.answer("wait");
    const hook = awake();
    hook.unmount();
    lock.grant();
    await answered();
    expect(lock.live()).toBe(0);
  });

  it("R9562000 a missing wakeLock, a refused request and a failed release raise nothing", async () => {
    const unhandled = vi.fn();
    process.on("unhandledRejection", unhandled);
    window.addEventListener("unhandledrejection", unhandled);
    try {
      expect("wakeLock" in navigator).toBe(false);
      const none = awake();
      show("hidden");
      show("visible");
      none.unmount();

      const refused = stubWakeLock();
      refused.answer("refuse");
      const hook = awake();
      await answered();
      expect(refused.requests()).toBe(1);
      // Asked again only when the page next shows: no retry of its own.
      show("hidden");
      show("visible");
      await answered();
      expect(refused.requests()).toBe(2);
      hook.unmount();

      stubWakeLock({ failRelease: true });
      const failing = awake();
      await answered();
      failing.unmount();
      await answered();
      expect(unhandled).not.toHaveBeenCalled();
    } finally {
      process.off("unhandledRejection", unhandled);
      window.removeEventListener("unhandledrejection", unhandled);
    }
  });

  it("R9562000 only the match, co-op, Battlegrounds, Rush, battle, play and app files call it", () => {
    const sources = [".ts", ".tsx"].flatMap((ending) => files(SRC, ending, { excludeTests: true }));
    const naming = (word: string): string[] =>
      sources
        .filter((path) => readFileSync(path, "utf8").includes(word))
        .map((path) => relative(SRC, path).split("\\").join("/"))
        .sort();
    // Practice, daily games, replays and watching are absent: nothing is lost when a phone sleeps there.
    expect(naming("useScreenAwake(")).toEqual([
      "battlegrounds/BattlegroundsRoute.tsx",
      "duos/DuosRoute.tsx",
      "game/screenAwake.ts",
      "main.tsx",
      "puzzles/BattleScreen.tsx",
      "puzzles/RushScreen.tsx",
      "routes/match.tsx",
      "routes/play.tsx",
    ]);
    // Nothing asks the browser but the hook.
    expect(naming("wakeLock")).toEqual(["game/screenAwake.ts"]);
  });
});
